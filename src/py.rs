//! Python for longer work, in the same helper process as JavaScript (see js.rs). The language
//! part has no files, no network and no other programs; it can only ask the project's tools.
//! It knows the language and the common modules (math, json, re, datetime, random, itertools,
//! collections, statistics ...), but not packages installed on a computer.
use monty::{MontyRepl, ReplProgress, ReplStartError};
use monty_types::{CompileOptions, ExcType, ExtFunctionResult, MontyException, MontyObject, NameLookupResult, PrintWriter, ResourceLimits, ResourceTracker};
use serde_json::{json, Value};
use std::time::Duration;

/// How long Python may think by itself, without the time the project's tools take.
const THINK_MOST: Duration = Duration::from_secs(18);
const SAID_BYTES: usize = 4 << 20;

/// Does this script say that it is Python? (Its first line does.)
pub fn is_py(text: &str) -> bool {
    let t = text.trim_start().trim_start_matches('\u{feff}').to_lowercase();
    t.strip_prefix('#').is_some_and(|r| r.trim_start().starts_with("python"))
}

/// What stands ready for a script: `bim` with every tool as a function, and `input`.
fn ready(names: &str) -> String {
    let mut t = String::from(
        "import json as __json\n\
         class __Bim:\n\
         \x20   def call(self, __name, __args=None, **more):\n\
         \x20       a = dict(__args) if __args else {}\n\
         \x20       a.update(more)\n\
         \x20       r = __json.loads(__ask(__name, __json.dumps(a)))\n\
         \x20       if 'err' in r:\n\
         \x20           raise RuntimeError(r['err'])\n\
         \x20       return r['ok']\n",
    );
    for n in names.split(' ').filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) {
        t += &format!("    def {n}(self, __args=None, **more):\n        return self.call('{n}', __args, **more)\n");
    }
    t + "class __Input:\n\
         \x20   def __init__(self, given):\n\
         \x20       self.given = given\n\
         \x20   def __getitem__(self, name):\n\
         \x20       return self.given[name]\n\
         \x20   def get(self, name, other=None):\n\
         \x20       return self.given.get(name, other)\n\
         bim = __Bim()\n\
         input = __Input(__json.loads(__given))\n\
         for __k in input.given:\n\
         \x20   if __k != 'given' and __k != 'get':\n\
         \x20       setattr(input, __k, input.given[__k])\n"
}

/// A mistake in a few words, with the line of the script it happened in.
fn words(e: &MontyException, script: &str) -> String {
    let line = e.traceback().iter().rev().find(|f| f.filename == script).map(|f| format!("Line {}: ", f.start.line)).unwrap_or_default();
    let said = e.summary();
    if said.contains("time limit") {
        return format!("{line}The code was stopped, because it runs on and on");
    }
    format!("{line}{said}")
}

/// The same words with the line counted one lower: for code that got a line put before it.
pub fn line_before(e: &str) -> String {
    match e.strip_prefix("Line ").and_then(|r| r.split_once(':')).and_then(|(n, r)| Some((n.parse::<usize>().ok()?, r))) {
        Some((n, r)) => format!("Line {}:{r}", n.max(2) - 1),
        None => e.to_string(),
    }
}
/// One piece of code, with what it asks and says going out through `ask` and `say`.
/// Gives the value of its last line as plain data.
pub fn run(code: &str, names: &str, given: &Value, ask: &mut dyn FnMut(&str, Value) -> Option<Value>, say: &mut dyn FnMut(String)) -> Result<Value, String> {
    let limits = ResourceLimits { max_feed_duration: Some(THINK_MOST), max_recursion_depth: 400, ..Default::default() };
    let mut repl = MontyRepl::new("script", ResourceTracker::new(limits), CompileOptions::default());
    let start = vec![("__ask".to_string(), MontyObject::function("__ask", None)), ("__given".to_string(), MontyObject::string(given.to_string()))];
    repl.feed_run(&ready(names), start, PrintWriter::Disabled).map_err(|e| format!("Python did not start: {}", e.summary()))?;
    let (mut heard, mut script) = (String::new(), String::new());
    // whole lines go out as soon as there are some
    let mut tell = |heard: &mut String, all: bool| {
        while let Some(i) = heard.find('\n') {
            say(heard[..i].to_string());
            heard.drain(..=i);
        }
        if all && !heard.is_empty() {
            say(std::mem::take(heard));
        }
    };
    let fail = |e: Box<ReplStartError>, script: &str| words(&e.error, script);
    let mut now = repl.feed_start(code, vec![], PrintWriter::CollectString(&mut heard, Some(SAID_BYTES)));
    loop {
        tell(&mut heard, false);
        let at = match now {
            Ok(p) => p,
            Err(e) => {
                tell(&mut heard, true);
                // (the name the language gave this piece is that of the outermost place in it)
                if script.is_empty() {
                    script = e.error.traceback().first().map(|f| f.filename.clone()).unwrap_or_default();
                }
                return Err(fail(e, &script));
            }
        };
        let print = PrintWriter::CollectString(&mut heard, Some(SAID_BYTES));
        now = match at {
            ReplProgress::FunctionCall(c) => {
                let word = |i: usize| c.args.arg(i).and_then(|a| a.as_str().map(String::from)).unwrap_or_default();
                let (name, args) = (word(0), serde_json::from_str(&word(1)).unwrap_or(Value::Null));
                let back = if c.function_name == "__ask" { ask(&name, args) } else { None };
                let back: ExtFunctionResult = match back {
                    Some(v) => MontyObject::string(v.to_string()).into(),
                    None => MontyException::new(ExcType::RuntimeError, Some("The project is not there any more".into())).into(),
                };
                c.resume(back, print)
            }
            // nothing of the computer is within reach
            ReplProgress::OsCall(c) => c.resume_with(print, |f| f.no_handler_result()),
            ReplProgress::NameLookup(c) => c.resume(NameLookupResult::Undefined, print),
            ReplProgress::ResolveFutures(_) => return Err("This code waits for something that never comes".into()),
            ReplProgress::Complete { mut repl, value } => {
                tell(&mut heard, true);
                // whatever it is, it goes back as plain data
                let back = repl.feed_run("__json.dumps(__end, default=str)", vec![("__end".to_string(), value)], PrintWriter::Disabled);
                return Ok(back.ok().and_then(|v| v.as_ref().as_str().and_then(|t| serde_json::from_str(t).ok())).unwrap_or(json!(null)));
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use crate::agent::Snap;
    use crate::js::run;
    use crate::model::*;
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn python_works_on_the_project() {
        let mut s = Snap::of(Doc::sample());
        let n = s.doc.elems.len();
        let code = "# Python\n\
            import math\n\
            from dataclasses import dataclass\n\
            @dataclass\n\
            class Place:\n\
            \x20   x: float\n\
            \x20   y: float = 0.0\n\
            places = [Place(20000 + i * input.Step) for i in range(5)]\n\
            made = bim.create_elements(elements=[{'category': 'Structural Columns', 'points': [[p.x, p.y]], 'mark': f'C{i + 1}'} for i, p in enumerate(places)])['ids']\n\
            print('made', len(made), round(math.pi, 2))\n\
            try:\n\
            \x20   bim.get_elements({'ids': [999999]})\n\
            except RuntimeError as e:\n\
            \x20   err = str(e)\n\
            rows = bim.find_elements(category='Structural Columns', fields=['Mark', 'Box'])['rows']\n\
            {'made': made, 'err': err, 'marks': ','.join(r[2] for r in rows), 'über': 'ü', 'step': input['Step']}";
        let r = run(&mut s, code, &[("Step".to_string(), 2500.0)].into()).unwrap();
        assert_eq!(s.doc.elems.len(), n + 5);
        assert_eq!(r.said, ["made 5 3.14"]);
        assert!(r.value["err"].as_str().unwrap().contains("no element 999999"), "{r:?}");
        assert_eq!((r.value["marks"].clone(), r.value["über"].clone(), r.value["step"].clone()), (json!("C1,C2,C3,C4,C5"), json!("ü"), json!(2500.0)));
    }
    #[test]
    fn python_gone_wrong_is_stopped_and_names_its_line() {
        let mut s = Snap::of(Doc::sample());
        let mut e = |c: &str| run(&mut s, &format!("# python\n{c}"), &BTreeMap::new()).unwrap_err();
        assert_eq!(e("x = 1\ny = x + nothing"), "Line 3: NameError: name 'nothing' is not defined");
        assert!(e("x = (1,").starts_with("Line "), "{}", e("x = (1,"));
        assert!(e("def f():\n    return f()\nf()").contains("recursion"));
        assert!(e("bim.call('save_project')").contains("no tool"));
        assert!(e("a = 2\nbim.delete_elements(ids=['x'])").starts_with("Line 3: "));
        // nothing of the computer is within reach
        for c in ["open('C:/Windows/win.ini').read()", "import os\nos.listdir('.')", "import subprocess", "import socket", "from pathlib import Path\nPath('a').write_text('x')"] {
            let w = e(c);
            assert!(w.contains("Error"), "{c}: {w}");
        }
    }
    #[test]
    fn scripts_say_that_they_are_python() {
        assert!(super::is_py("# Python: something\nprint(1)") && super::is_py("\n#python") && !super::is_py("# Says what every door is\nselect Doors"));
        let t = "# Python\n# input Step = 5 from 1 to 9 step 2\n# when added Doors\nprint(input.Step)\n{'Steps': input.Step}";
        assert_eq!(crate::run::inputs(t).first().map(|i| (i.name.clone(), i.to)), Some(("Step".into(), 9.0)));
        assert_eq!(crate::run::waits_for(t), [("added".to_string(), "Doors".to_string())]);
        let mut d = Doc::sample();
        let l = d.levels[0].id;
        let r = crate::run::run(&mut d, l, &[], t, &BTreeMap::new()).unwrap();
        assert_eq!((r.said, r.results), (vec!["5.0".to_string()], vec![("Steps".to_string(), 5.0)]));
    }
}
