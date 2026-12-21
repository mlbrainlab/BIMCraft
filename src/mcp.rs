//! The door for assistants: the Model Context Protocol over standard input and output
//! (`--mcp`). With a file it works on that file; without one it passes every request on to
//! the BIMCraft window that is open, where the person sees and allows what happens.

use crate::agent::{self, Alone, Answer, Desk, Host};
use crate::model::to_base64;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The versions of the protocol this was written for, newest first.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// The longest request taken in, and how long the window may take to answer (the person may
/// have to be asked).
const LINE_MOST: u64 = 4 << 20;
const WAIT: Duration = Duration::from_secs(15 * 60);
pub const GUIDE: &str = "BIMCraft is a building design program. Begin with project_summary. All lengths are millimetres with x to the east and y to the north. Look before you change: check_space shows what is in the way, dry_run shows what a change would do, try_start opens a copy for longer work, render_view shows the result as a picture. Whatever has no tool of its own is done with list_buttons and press_button. A change may have to be allowed by the person, so group what belongs together into one request.";

/// Answers one message; nothing for those that want no answer.
pub fn reply(m: &Value, ask: &mut dyn FnMut(&str, &Value) -> Result<Answer, String>) -> Option<Value> {
    let id = m.get("id").filter(|i| !i.is_null()).cloned();
    let Some(method) = m["method"].as_str() else {
        // (an answer to something this side never asked, or nonsense)
        return id.filter(|_| m.get("result").is_none() && m.get("error").is_none()).map(|i| json!({"jsonrpc": "2.0", "id": i, "error": {"code": -32600, "message": "Not a request"}}));
    };
    let id = id?;
    let p = &m["params"];
    let r = match method {
        "initialize" => {
            let want = p["protocolVersion"].as_str().unwrap_or("");
            let v = VERSIONS.iter().find(|v| **v == want).unwrap_or(&VERSIONS[0]);
            Ok(json!({"protocolVersion": v, "capabilities": {"tools": {}}, "serverInfo": {"name": "bimcraft", "title": "BIMCraft", "version": env!("CARGO_PKG_VERSION")}, "instructions": GUIDE}))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": agent::tools().iter().map(|t| json!({"name": t.name, "description": format!("{}: {}", t.group, t.about), "inputSchema": t.schema,
            "annotations": {"readOnlyHint": !t.changes && !matches!(t.name, "try_keep" | "undo_last" | "save_project"), "destructiveHint": matches!(t.name, "delete_elements" | "run_script" | "run_javascript" | "run_python" | "press_button" | "try_keep" | "undo_last"), "openWorldHint": false}})).collect::<Vec<_>>()})),
        "tools/call" => match p["name"].as_str() {
            Some(n) if agent::tools().iter().any(|t| t.name == n) => Ok(match ask(n, p.get("arguments").unwrap_or(&Value::Null)) {
                Ok(a) => {
                    let mut l = vec![json!({"type": "text", "text": a.value.to_string()})];
                    if let Some(png) = &a.png {
                        l.push(json!({"type": "image", "data": to_base64(png), "mimeType": "image/png"}));
                    }
                    json!({"content": l, "isError": false})
                }
                Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
            }),
            n => Err((-32602, format!("There is no tool \"{}\"", n.unwrap_or("")))),
        },
        _ => Err((-32601, format!("\"{method}\" is not known here"))),
    };
    Some(match r {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err((c, t)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": c, "message": t}}),
    })
}
/// One message on each line until the other side closes.
pub fn serve(inp: impl BufRead, mut out: impl Write, ask: &mut dyn FnMut(&str, &Value) -> Result<Answer, String>) {
    for l in inp.lines() {
        let Ok(l) = l else { break };
        if l.trim().is_empty() {
            continue;
        }
        let r = match serde_json::from_str::<Value>(&l) {
            Ok(m) => reply(&m, ask),
            Err(_) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "That line is not JSON"}})),
        };
        if let Some(r) = r {
            if writeln!(out, "{r}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
}

/// `--mcp [file] [--allow look|values|all]`
pub fn run(file: Option<PathBuf>, allow: Option<String>) -> Result<(), String> {
    let (inp, out) = (std::io::stdin().lock(), std::io::stdout());
    let Some(p) = file else {
        serve(inp, out, &mut |n, a| to_window(n, a));
        return Ok(());
    };
    let allow = match allow.as_deref() {
        None => agent::Allow::Look,
        Some(a) => agent::Allow::named(a).ok_or("--allow takes look, values or all")?,
    };
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let own = !["rvt", "rte"].contains(&ext.as_str());
    let doc = crate::links::read_project(&p)?;
    let desk = Arc::new(Mutex::new(Desk { allow, ask: agent::Ask::Never, file: record(), ..Default::default() }));
    let mut h = Alone { doc, path: own.then_some(p), desk, undo: vec![] };
    serve(inp, out, &mut |n, a| agent::call(&mut h, n, a));
    Ok(())
}
/// The file everything assistants do is written down in.
pub fn record() -> Option<PathBuf> {
    crate::panels::own_folder().map(|f| f.join("assistant-record.jsonl"))
}

// ---------- between this and the open window ----------

/// Where the open window listens is kept in the person's own settings folder, together with
/// a number drawn anew each time: only programs that can read that folder are let in.
fn spot() -> Option<PathBuf> {
    crate::panels::own_folder().map(|f| f.join("assistant-door.json"))
}
fn draw() -> String {
    let mut b = [0u8; 32];
    if getrandom::fill(&mut b).is_err() {
        // (no random source: the hashing keys the system gives each program)
        use std::hash::{BuildHasher, Hasher};
        return (0..4).map(|i| {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(i);
            format!("{:016x}", h.finish())
        }).collect();
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}
/// Passes a request on to the window.
fn to_window(name: &str, args: &Value) -> Result<Answer, String> {
    const SHUT: &str = "BIMCraft's window does not listen. Ask the person to open BIMCraft and switch on AI Assistant on the Manage tab (Macros and Scripts).";
    let at: Value = spot().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).ok_or(SHUT)?;
    let port = at["port"].as_u64().and_then(|p| u16::try_from(p).ok()).ok_or(SHUT)?;
    ask_at(port, at["key"].as_str().unwrap_or(""), name, args).map_err(|e| if e.is_empty() { SHUT.into() } else { e })
}
/// (an empty message: nobody is there)
pub fn ask_at(port: u16, key: &str, name: &str, args: &Value) -> Result<Answer, String> {
    let mut c = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(3)).map_err(|_| String::new())?;
    let _ = c.set_read_timeout(Some(WAIT));
    writeln!(c, "{}", json!({"key": key, "name": name, "args": args})).map_err(|_| String::new())?;
    let mut l = String::new();
    BufReader::new(&c).read_line(&mut l).map_err(|_| "The window did not answer in time".to_string())?;
    let r: Value = serde_json::from_str(&l).map_err(|_| String::new())?;
    match r["err"].as_str() {
        Some(e) => Err(e.into()),
        None => Ok(Answer { value: r["ok"].clone(), png: r["png"].as_str().map(crate::model::from_base64) }),
    }
}
/// The listening side of a window; it stops when this is dropped.
pub struct Door {
    pub port: u16,
    pub key: String,
    open: Arc<std::sync::atomic::AtomicBool>,
    told: bool,
}
impl Door {
    /// Listens on this computer only. `host` makes the side that talks to the window, one for
    /// each request; `tell`: write where it is into the settings folder.
    pub fn open(tell: bool, host: impl Fn() -> Box<dyn Host> + Send + Sync + 'static) -> Result<Door, String> {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| format!("Assistants cannot be let in: {e}"))?;
        let port = l.local_addr().map_err(|e| e.to_string())?.port();
        let key = draw();
        let open = Arc::new(std::sync::atomic::AtomicBool::new(true));
        if tell {
            let p = spot().ok_or("There is no settings folder to write to")?;
            let _ = p.parent().map(std::fs::create_dir_all);
            crate::files_out::write_private(&p, json!({"port": port, "key": key}).to_string().as_bytes()).map_err(|e| format!("Assistants cannot be let in: {e}"))?;
        }
        let (k, o, host) = (key.clone(), open.clone(), Arc::new(host));
        std::thread::spawn(move || {
            for c in l.incoming() {
                if !o.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                let Ok(c) = c else { continue };
                let (k, host) = (k.clone(), host.clone());
                std::thread::spawn(move || visit(c, &k, &*host));
            }
        });
        Ok(Door { port, key, open, told: tell })
    }
}
impl Drop for Door {
    fn drop(&mut self) {
        self.open.store(false, std::sync::atomic::Ordering::Relaxed);
        // (a last visit wakes the listener, so that it sees it is over)
        let _ = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, self.port).into(), Duration::from_millis(300));
        if let Some(p) = spot().filter(|_| self.told) {
            // another window may have put its own place there since
            let ours = std::fs::read_to_string(&p).map(|t| t.contains(&self.key)).unwrap_or(false);
            if ours {
                let _ = std::fs::write(&p, "{}");
            }
        }
    }
}
fn visit(c: TcpStream, key: &str, host: &dyn Fn() -> Box<dyn Host>) {
    let _ = c.set_read_timeout(Some(Duration::from_secs(10)));
    let mut l = String::new();
    if BufReader::new((&c).take(LINE_MOST)).read_line(&mut l).is_err() {
        return;
    }
    // whoever does not know the number gets no answer at all
    let Some(m) = serde_json::from_str::<Value>(&l).ok().filter(|m| m["key"].as_str() == Some(key)) else { return };
    let r = agent::call(&mut *host(), m["name"].as_str().unwrap_or(""), &m["args"]);
    let v = match r {
        Ok(a) => json!({"ok": a.value, "png": a.png.map(|p| to_base64(&p))}),
        Err(e) => json!({"err": if e.is_empty() { "It did not work".into() } else { e }}),
    };
    let _ = writeln!(&c, "{v}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Doc;

    #[test]
    fn it_speaks_the_protocol() {
        let mut h = Alone { doc: Doc::sample(), path: None, desk: Default::default(), undo: vec![] };
        let text = [
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}).to_string(),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
            json!({"jsonrpc": "2.0", "id": "a", "method": "tools/list"}).to_string(),
            "not json".into(),
            json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "render_view", "arguments": {"width": 300}}}).to_string(),
            json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "find_elements", "arguments": {"category": "Whales"}}}).to_string(),
            json!({"jsonrpc": "2.0", "id": 5, "method": "nothing/here"}).to_string(),
            json!({"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {"name": "no_tool"}}).to_string(),
        ]
        .join("\n");
        let mut out = vec![];
        serve(text.as_bytes(), &mut out, &mut |n, a| agent::call(&mut h, n, a));
        let l: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(l.len(), 7);
        assert_eq!((l[0]["id"].clone(), l[0]["result"]["protocolVersion"].clone()), (json!(1), json!("2025-06-18")));
        assert!(l[1]["result"]["tools"].as_array().unwrap().iter().all(|t| t["inputSchema"]["type"] == "object"));
        assert_eq!(l[2]["error"]["code"], json!(-32700));
        assert!(l[3]["result"]["content"][1]["data"].as_str().unwrap().starts_with("iVBOR"));
        assert_eq!(l[4]["result"]["isError"], json!(true));
        assert_eq!((l[5]["error"]["code"].clone(), l[6]["error"]["code"].clone()), (json!(-32601), json!(-32602)));
    }

    #[test]
    fn the_door_lets_in_only_who_knows_the_number() {
        let d = Door::open(false, || Box::new(Alone { doc: Doc::sample(), path: None, desk: Default::default(), undo: vec![] })).unwrap();
        assert!(ask_at(d.port, &d.key, "project_summary", &json!({})).unwrap().value["levels"].is_array());
        assert!(ask_at(d.port, "wrong", "project_summary", &json!({})).is_err());
        assert!(ask_at(d.port, &d.key, "render_view", &json!({"width": 200})).unwrap().png.is_some());
        let port = d.port;
        let key = d.key.clone();
        drop(d);
        std::thread::sleep(Duration::from_millis(200));
        assert!(ask_at(port, &key, "project_summary", &json!({})).is_err());
    }
}
