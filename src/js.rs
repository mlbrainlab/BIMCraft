//! JavaScript for longer work. The code runs in a helper process of its own (this program
//! started again with `--js-worker`): it has no files and no network, it can only ask the
//! project's tools, and when it runs wild or eats memory only the helper ends.

use crate::agent::Snap;
use serde_json::{json, Value};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// How long code may think without asking anything, and altogether; how much memory it gets.
const QUIET_MOST: Duration = Duration::from_secs(20);
const TIME_MOST: Duration = Duration::from_secs(120);
const MEMORY_MOST: usize = 600 << 20;
const ROUNDS_MOST: u64 = 20_000_000;
const SAID_MOST: usize = 2000;
/// The longest line the helper may send (a call or the answer), in bytes.
const LINE_MOST: u64 = 32 << 20;

// ---------- a limit on memory, for the helper only ----------

pub struct Capped;
static MOST: AtomicUsize = AtomicUsize::new(usize::MAX);
static USED: AtomicUsize = AtomicUsize::new(0);
// SAFETY: every call goes on to the system's own allocator with the same layout; the count
// beside it only decides whether to refuse (by giving no memory, which is allowed).
#[allow(deprecated)] // (the new name of `fetch_update` is not in every compiler yet)
unsafe impl GlobalAlloc for Capped {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if MOST.load(Relaxed) != usize::MAX && USED.fetch_add(l.size(), Relaxed) + l.size() > MOST.load(Relaxed) {
            USED.fetch_sub(l.size(), Relaxed);
            return std::ptr::null_mut();
        }
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if MOST.load(Relaxed) != usize::MAX {
            let _ = USED.fetch_update(Relaxed, Relaxed, |u| Some(u.saturating_sub(l.size())));
        }
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        if MOST.load(Relaxed) != usize::MAX {
            if size > l.size() && USED.load(Relaxed) + (size - l.size()) > MOST.load(Relaxed) {
                return std::ptr::null_mut();
            }
            let _ = USED.fetch_update(Relaxed, Relaxed, |u| Some((u + size).saturating_sub(l.size())));
        }
        System.realloc(p, l, size)
    }
}

// ---------- the helper ----------

type Pipes = (Box<dyn BufRead>, Box<dyn Write>);
thread_local! {
    static PIPES: RefCell<Option<Pipes>> = const { RefCell::new(None) };
}
fn tell(v: &Value) -> Option<()> {
    PIPES.with_borrow_mut(|p| {
        let (_, out) = p.as_mut()?;
        writeln!(out, "{v}").and_then(|_| out.flush()).ok()
    })
}
fn hear() -> Option<Value> {
    PIPES.with_borrow_mut(|p| {
        let (inp, _) = p.as_mut()?;
        let mut l = String::new();
        (inp.read_line(&mut l).ok()? > 0).then(|| serde_json::from_str(&l).ok())?
    })
}
const PRELUDE: &str = r#"
const bim = { call: (n, a) => { const r = JSON.parse(__ask(n, JSON.stringify(a ?? {}))); if (r.err !== undefined) throw new Error(r.err); return r.ok; } };
for (const n of __names.split(' ')) bim[n] = a => bim.call(n, a);
const print = (...a) => { __say(a.map(x => typeof x === 'string' ? x : (JSON.stringify(x) ?? String(x))).join(' ')); };
const console = { log: print, info: print, warn: print, error: print };
const input = JSON.parse(__given);
"#;
/// Runs one piece of code that comes in as the first line.
pub fn work(inp: Box<dyn BufRead>, out: Box<dyn Write>) {
    use boa_engine::{js_string, property::Attribute, Context, JsArgs, JsError, JsNativeError, JsResult, JsString, JsValue, NativeFunction, Source};
    PIPES.set(Some((inp, out)));
    let Some(job) = hear() else { return };
    if crate::py::is_py(job["code"].as_str().unwrap_or("")) {
        let mut ask = |n: &str, a: Value| {
            tell(&json!({"call": n, "args": a}))?;
            hear()
        };
        let mut say = |t: String| drop(tell(&json!({"say": t})));
        let end = crate::py::run(job["code"].as_str().unwrap_or(""), job["names"].as_str().unwrap_or(""), &job["given"], &mut ask, &mut say);
        tell(&match end {
            Ok(v) => json!({"done": v}),
            Err(e) => json!({"fail": e}),
        });
        PIPES.set(None);
        return;
    }
    let code = match crate::ts::plain(job["code"].as_str().unwrap_or("")) {
        Ok(p) => p,
        Err(e) => {
            tell(&json!({"fail": e}));
            PIPES.set(None);
            return;
        }
    };
    let mut c = Context::default();
    c.runtime_limits_mut().set_loop_iteration_limit(ROUNDS_MOST);
    c.runtime_limits_mut().set_recursion_limit(400);
    fn words(a: &[JsValue], i: usize, c: &mut Context) -> JsResult<String> {
        Ok(a.get_or_undefined(i).to_string(c)?.to_std_string_lossy())
    }
    fn ask(_: &JsValue, a: &[JsValue], c: &mut Context) -> JsResult<JsValue> {
        let (n, v) = (words(a, 0, c)?, words(a, 1, c)?);
        tell(&json!({"call": n, "args": serde_json::from_str::<Value>(&v).unwrap_or(Value::Null)}));
        let r = hear().ok_or_else(|| JsError::from(JsNativeError::error().with_message("The project is not there any more")))?;
        Ok(JsValue::from(JsString::from(r.to_string().as_str())))
    }
    fn say(_: &JsValue, a: &[JsValue], c: &mut Context) -> JsResult<JsValue> {
        tell(&json!({"say": words(a, 0, c)?}));
        Ok(JsValue::undefined())
    }
    let ready = c
        .register_global_callable(js_string!("__ask"), 2, NativeFunction::from_fn_ptr(ask))
        .and_then(|_| c.register_global_callable(js_string!("__say"), 1, NativeFunction::from_fn_ptr(say)))
        .and_then(|_| c.register_global_property(js_string!("__names"), JsString::from(job["names"].as_str().unwrap_or("")), Attribute::all()))
        .and_then(|_| c.register_global_property(js_string!("__given"), JsString::from(job["given"].to_string().as_str()), Attribute::all()))
        .and_then(|_| c.eval(Source::from_bytes(PRELUDE)));
    let end = ready.and_then(|_| c.eval(Source::from_bytes(&code.code))).and_then(|v| {
        if v.is_undefined() {
            return Ok(Value::Null);
        }
        // whatever it is, it goes back as plain data
        let j = c.global_object().get(js_string!("JSON"), &mut c)?.as_object().map(|o| o.get(js_string!("stringify"), &mut c)).transpose()?.unwrap_or_default();
        let t = match j.as_callable() {
            Some(f) => f.call(&JsValue::undefined(), &[v.clone()], &mut c)?,
            None => JsValue::undefined(),
        };
        Ok(if t.is_undefined() { Value::Null } else { serde_json::from_str(&t.to_string(&mut c)?.to_std_string_lossy()).unwrap_or(Value::Null) })
    });
    match end {
        Ok(v) => tell(&json!({"done": v})),
        Err(e) if e.to_string().contains("iteration loops") => tell(&json!({"fail": "The code was stopped, because it runs on and on"})),
        Err(e) => tell(&json!({"fail": code.say(&e.to_string()).lines().filter(|l| !l.contains("unknown at :?")).take(6).collect::<Vec<_>>().join("\n")})),
    };
    PIPES.set(None);
}
/// The helper process: limits itself and works on its input and output.
pub fn helper() {
    USED.store(0, Relaxed);
    MOST.store(MEMORY_MOST, Relaxed);
    // (deep calls need more room than a main thread has)
    let t = std::thread::Builder::new().stack_size(128 << 20).spawn(|| work(Box::new(BufReader::new(std::io::stdin())), Box::new(std::io::stdout())));
    if let Ok(t) = t {
        let _ = t.join();
    }
}

// ---------- the side of the project ----------

struct Worker {
    to: Box<dyn Write>,
    from: Box<dyn Read + Send>,
    child: Option<std::process::Child>,
}
#[cfg(not(test))]
fn start() -> Result<Worker, String> {
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut c = Command::new(exe);
    c.arg("--js-worker").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // (no console window)
        c.creation_flags(0x0800_0000);
    }
    let mut child = c.spawn().map_err(|e| format!("Could not start the helper for JavaScript: {e}"))?;
    let (Some(to), Some(from)) = (child.stdin.take(), child.stdout.take()) else { return Err("The helper for JavaScript did not answer".into()) };
    Ok(Worker { to: Box::new(to), from: Box::new(from), child: Some(child) })
}
/// (tests run the helper's work in a thread: the test program is not BIMCraft)
#[cfg(test)]
fn start() -> Result<Worker, String> {
    let (their, to) = std::io::pipe().map_err(|e| e.to_string())?;
    let (from, mine) = std::io::pipe().map_err(|e| e.to_string())?;
    std::thread::Builder::new().stack_size(128 << 20).spawn(move || work(Box::new(BufReader::new(their)), Box::new(mine))).map_err(|e| e.to_string())?;
    Ok(Worker { to: Box::new(to), from: Box::new(from), child: None })
}
impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(c) = &mut self.child {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[derive(Debug, Default)]
pub struct Said {
    pub said: Vec<String>,
    pub value: Value,
}
/// Is this script written in JavaScript, TypeScript or Python? (Its first line says so.)
pub fn is_js(text: &str) -> bool {
    text.trim_start().to_lowercase().starts_with("// javascript") || crate::ts::is_ts(text) || crate::py::is_py(text)
}
/// Runs code on the project of a snapshot. A mistake gives its message; what was done until
/// then stays in the snapshot, so the caller throws that away.
pub fn run(s: &mut Snap, code: &str, given: &BTreeMap<String, f64>) -> Result<Said, String> {
    // (code that started more code, which started more, would fill the computer with helpers)
    thread_local!(static RUNNING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if RUNNING.with(|r| r.replace(true)) {
        return Err("Code cannot start other JavaScript, TypeScript or Python code while it runs".into());
    }
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            RUNNING.with(|r| r.set(false));
        }
    }
    let _done = Done;
    let mut w = start()?;
    let (send, get) = std::sync::mpsc::channel::<Option<Value>>();
    let from = std::mem::replace(&mut w.from, Box::new(std::io::empty()));
    std::thread::spawn(move || {
        let mut from = BufReader::new(from);
        loop {
            // (no line is let in longer than this: the helper could otherwise fill the window's memory)
            let mut l = String::new();
            match (&mut from).take(LINE_MOST).read_line(&mut l) {
                Ok(0) | Err(_) => break,
                Ok(_) if !l.ends_with('\n') && l.len() as u64 >= LINE_MOST => break,
                Ok(_) => {}
            }
            if send.send(serde_json::from_str(l.trim_end()).ok()).is_err() {
                return;
            }
        }
        let _ = send.send(None);
    });
    // what is about the sitting, not the project, stays outside
    let names: Vec<&str> = crate::agent::tools().iter().filter(|t| !matches!(t.group, "Try out" | "Project") && !matches!(t.name, "run_javascript" | "run_python" | "render_view" | "press_button")).map(|t| t.name).collect();
    let mut tell = |v: Value| writeln!(w.to, "{v}").and_then(|_| w.to.flush()).map_err(|_| "The helper for JavaScript ended early".to_string());
    tell(json!({"code": code, "names": names.join(" "), "given": given}))?;
    let (begun, mut out) = (Instant::now(), Said::default());
    let list = crate::agent::tools();
    loop {
        let left = TIME_MOST.saturating_sub(begun.elapsed()).min(QUIET_MOST);
        let m = match get.recv_timeout(left) {
            Ok(Some(m)) => m,
            Ok(None) => return Err("The code was stopped: it used too much memory, or the helper ended".into()),
            Err(_) => return Err("The code was stopped, because it runs on and on".into()),
        };
        if let Some(t) = m["say"].as_str() {
            if out.said.len() < SAID_MOST {
                out.said.push(t.chars().take(2000).collect());
            }
        } else if let Some(n) = m["call"].as_str() {
            let r = match list.iter().find(|t| t.name == n && names.contains(&n)) {
                None => Err(format!("There is no tool \"{n}\" for scripts")),
                Some(t) => crate::agent::fits(&t.schema, &m["args"], "").and_then(|_| {
                    // a step that fails leaves nothing half done, so code can catch the mistake
                    let before = t.changes.then(|| s.doc.clone());
                    crate::agent::act(s, n, &m["args"]).inspect_err(|_| {
                        if let Some(b) = before {
                            s.doc = b;
                        }
                    })
                }),
            };
            tell(match r {
                Ok(a) => json!({"ok": a.value}),
                Err(e) => json!({"err": e}),
            })?;
        } else if let Some(e) = m["fail"].as_str() {
            return Err(e.to_string());
        } else {
            out.value = m["done"].clone();
            return Ok(out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn code_works_on_the_project() {
        let mut s = Snap::of(Doc::sample());
        let n = s.doc.elems.len();
        let code = "// javascript\n\
            const ids = [];\n\
            for (let i = 0; i < 5; i++) ids.push({category: 'Structural Columns', points: [[20000 + i * input.Step, 0]], mark: `C${i + 1}`});\n\
            const made = bim.create_elements({elements: ids}).ids;\n\
            print('made', made.length, {ok: true});\n\
            let err = ''; try { bim.get_elements({ids: [999999]}); } catch (e) { err = e.message; }\n\
            const l = bim.find_elements({category: 'Structural Columns', fields: ['Mark', 'Box']});\n\
            ({made, err, marks: l.rows.map(r => r[2]).join(), über: 'ü'})";
        let r = run(&mut s, code, &[("Step".to_string(), 2500.0)].into()).unwrap();
        assert_eq!(s.doc.elems.len(), n + 5);
        assert_eq!(r.said, ["made 5 {\"ok\":true}"]);
        assert!(r.value["err"].as_str().unwrap().contains("no element 999999"), "{r:?}");
        assert_eq!((r.value["marks"].clone(), r.value["über"].clone()), (json!("C1,C2,C3,C4,C5"), json!("ü")));
    }

    #[test]
    fn code_gone_wrong_is_stopped() {
        let mut s = Snap::of(Doc::sample());
        let mut e = |c: &str| run(&mut s, c, &BTreeMap::new()).unwrap_err();
        let w = e("while (true) {}");
        assert!(w.contains("runs on and on"), "{w}");
        assert!(e("let x = ;").contains("Syntax"));
        assert!(e("const f = () => f(); f()").contains("recursi"));
        assert!(e("bim.run_javascript({code: '1'})").contains("not a callable"));
        assert!(e("bim.call('save_project')").contains("no tool"));
        // code cannot start more code (which could start more again)
        let nest = e("bim.run_script({code: '// javascript\\nprint(1)'}); throw new Error('went on')");
        assert!(nest.contains("cannot start other"), "{nest}");
        // and code runs again once the first has ended
        assert!(run(&mut s, "// javascript\nprint(2)", &BTreeMap::new()).is_ok());
        // nothing of the computer is within reach
        let mut s = Snap::of(Doc::sample());
        assert_eq!(run(&mut s, "[typeof require, typeof fetch, typeof process, typeof Deno].join()", &BTreeMap::new()).unwrap().value, json!("undefined,undefined,undefined,undefined"));
    }
}
