//! The small language scripts are written in, the boxes-and-wires programs, and trying a
//! script with many different inputs.

use crate::geom::*;
use crate::kit::*;
use crate::model::*;
use crate::script::number;
use crate::units::*;
use std::collections::{BTreeMap, BTreeSet, HashSet};

type Names = BTreeMap<String, f64>;
/// The most lines a run works through and the most things it makes, so a mistake ends.
const STEPS_MOST: usize = 300_000;
const MADE_MOST: usize = 20_000;

/// A value a script asks for: name, usual value, and the range studies try.
#[derive(Clone, PartialEq, Debug)]
pub struct Input {
    pub name: String,
    pub value: f64,
    pub from: f64,
    pub to: f64,
    pub step: f64,
}
/// The `input` lines of a script.
pub fn inputs(text: &str) -> Vec<Input> {
    let none = Names::new();
    let note = if crate::py::is_py(text) { "#" } else { "//" };
    text.lines()
        // (JavaScript and Python have them in their notes)
        .filter_map(|l| l.trim().trim_start_matches(note).trim_start().strip_prefix("input "))
        .filter_map(|l| {
            let (name, rest) = l.split_once('=')?;
            let after = |w: &str| -> Option<f64> {
                let i = rest.find(&format!(" {} ", w))?;
                number(rest[i + w.len() + 2..].split_whitespace().next()?, &none)
            };
            let value = number(rest.split(" from ").next()?.trim(), &none)?;
            let (a, b) = (after("from").unwrap_or(value), after("to").unwrap_or(value));
            Some(Input { name: name.trim().into(), value, from: a.min(b), to: a.max(b), step: after("step").unwrap_or(0.0).abs() })
        })
        .collect()
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ran {
    pub said: Vec<String>,
    pub results: Vec<(String, f64)>,
    pub made: Vec<Id>,
    pub sel: Vec<Id>,
}

/// What one category is called in a script line that makes something.
const MAKES: &[(&str, Kind)] = &[
    ("wall", Kind::Wall), ("curtain_wall", Kind::CurtainWall), ("column", Kind::Column), ("struct_column", Kind::StructColumn), ("beam", Kind::Beam), ("floor", Kind::Floor),
    ("roof", Kind::Roof), ("ceiling", Kind::Ceiling), ("railing", Kind::Railing), ("furniture", Kind::Furniture), ("room", Kind::Room), ("light", Kind::Light),
    ("mass", Kind::Mass), ("duct", Kind::Duct), ("pipe", Kind::Pipe), ("footing", Kind::Foundation), ("line", Kind::ModelLine), ("plant", Kind::SiteComp), ("in_place", Kind::InPlace),
];

/// Numbers to calculate with about the whole project ("Walls Length", "Rooms Area" ...).
pub fn totals(doc: &Doc, n: &mut Names) {
    let mut t: BTreeMap<&str, [f64; 4]> = BTreeMap::new();
    for e in doc.elems.iter().filter(|e| !e.linked) {
        let x = t.entry(e.kind.label()).or_default();
        x[0] += 1.0;
        x[1] += doc.length(e) / MM / 1000.0;
        x[2] += doc.area(e) * 0.09290304;
        x[3] += doc.volume(e) * 0.028316846592;
    }
    // a category nobody used yet counts as nothing
    for (_, k) in MAKES {
        t.entry(k.label()).or_default();
    }
    t.entry(Kind::Door.label()).or_default();
    t.entry(Kind::Window.label()).or_default();
    for (k, x) in t {
        for (w, x) in ["Count", "Length", "Area", "Volume"].iter().zip(x) {
            n.insert(format!("{} {}", k, w), x);
        }
    }
}
fn about(doc: &Doc, e: &Element, n: &mut Names) {
    for f in ["Length", "Width", "Height", "Offset", "Area", "Volume"] {
        if let Ok(x) = doc.value_of(e, f).parse::<f64>() {
            n.insert(f.into(), x);
        }
    }
    for (k, v) in &e.props {
        if let Ok(x) = v.trim().parse::<f64>() {
            n.insert(k.clone(), x);
        }
    }
    if let Some(p) = e.pts.first().filter(|_| e.kind.geo() != Geo::Hosted) {
        n.insert("X".into(), p.x / MM);
        n.insert("Y".into(), p.y / MM);
    }
    if let Ok(m) = e.mark.parse::<f64>() {
        n.insert("Mark".into(), m);
    }
}
/// Writes one value of an element by its name; false when it cannot take it.
pub fn set_value(doc: &mut Doc, id: Id, field: &str, v: &str) -> bool {
    let num = v.trim().parse::<f64>().ok().map(|x| x * MM);
    if field == "Type" {
        let kind = doc.get(id).map(|e| e.kind);
        let Some(k) = kind.filter(|k| doc.find_type(*k, v).is_some()) else { return false };
        let _ = k;
        doc.set_type(id, v);
        return true;
    }
    if field == "Level" {
        let Some(l) = doc.levels.iter().find(|l| l.name == v).map(|l| l.id) else { return false };
        doc.get_mut(id).map(|e| e.level = l);
        return true;
    }
    let Some(e) = doc.get_mut(id) else { return false };
    match field {
        "Mark" | "Number" => e.mark = v.into(),
        "Name" | "Text" => e.text = v.into(),
        "Comments" => e.comments = v.into(),
        "Width" | "Height" | "Offset" => {
            let Some(x) = num else { return false };
            match field {
                "Width" if x > 0.0 => e.w = x,
                "Height" if x > 0.0 => {
                    e.h = x;
                    if matches!(e.kind, Kind::Wall | Kind::CurtainWall | Kind::Column | Kind::StructColumn) {
                        e.top = None;
                    }
                }
                "Offset" => e.off = x,
                _ => return false,
            }
        }
        "Category" | "Length" | "Area" | "Volume" | "Material" | "Family" | "Phase" | "" => return false,
        f => e.set_prop(f, v),
    }
    true
}
pub fn kind_named(doc: &Doc, name: &str) -> Option<Kind> {
    let all = doc.elems.iter().map(|e| e.kind).chain(MAKES.iter().map(|m| m.1)).chain(KIT_KINDS.iter().copied()).chain([Kind::Door, Kind::Window, Kind::Stair, Kind::Ramp, Kind::Topo]);
    all.into_iter().find(|k| k.label().eq_ignore_ascii_case(name)).or_else(|| MAKES.iter().find(|m| m.0.eq_ignore_ascii_case(name)).map(|m| m.1))
}

struct Run<'a> {
    doc: &'a mut Doc,
    level: Id,
    names: Names,
    types: BTreeMap<Kind, String>,
    out: Ran,
    left: usize,
    given: Names,
}
/// What a script waits for, when it runs by itself: "when added Doors", "when changed Walls",
/// "when deleted Rooms", "when added anything". JavaScript has these lines in its notes.
pub fn waits_for(text: &str) -> Vec<(String, String)> {
    let js = crate::js::is_js(text);
    let note = if crate::py::is_py(text) { "#" } else { "//" };
    text.lines()
        .filter_map(|l| if js { l.trim().strip_prefix(note) } else { Some(l) })
        .filter_map(|l| l.trim().strip_prefix("when "))
        .filter_map(|l| l.trim().split_once(' '))
        .filter(|(w, _)| ["added", "changed", "deleted"].contains(w))
        .map(|(w, k)| (w.to_string(), k.trim().to_string()))
        .collect()
}
impl Doc {
    /// Runs the scripts that wait for what happened since these were the elements. Each runs
    /// once, with the new and changed things chosen; what they do starts no other script.
    pub fn on_change(&mut self, before: &[Element]) -> Vec<String> {
        let waiting: Vec<(String, String, Vec<(String, String)>)> = self.kit.scripts.iter().map(|s| (s.0.clone(), s.1.clone(), waits_for(&s.1))).filter(|s| !s.2.is_empty()).collect();
        if waiting.is_empty() {
            return vec![];
        }
        let old: BTreeMap<Id, &Element> = before.iter().map(|e| (e.id, e)).collect();
        let now: HashSet<Id> = self.elems.iter().map(|e| e.id).collect();
        let added: Vec<(Id, Kind)> = self.elems.iter().filter(|e| !e.linked && !old.contains_key(&e.id)).map(|e| (e.id, e.kind)).collect();
        let changed: Vec<(Id, Kind)> = self.elems.iter().filter(|e| !e.linked && old.get(&e.id).is_some_and(|o| **o != **e)).map(|e| (e.id, e.kind)).collect();
        let gone: Vec<(Id, Kind)> = before.iter().filter(|e| !e.linked && !now.contains(&e.id)).map(|e| (e.id, e.kind)).collect();
        let mut out = vec![];
        for (name, text, waits) in waiting {
            let mut sel: Vec<Id> = vec![];
            let mut called = false;
            for (what, kind) in &waits {
                let k = kind_named(self, kind);
                if k.is_none() && !kind.eq_ignore_ascii_case("anything") {
                    out.push(format!("{name}: \"{kind}\" is not a category"));
                    continue;
                }
                let list = match what.as_str() {
                    "added" => &added,
                    "changed" => &changed,
                    _ => &gone,
                };
                let hit: Vec<Id> = list.iter().filter(|x| k.map(|k| k == x.1).unwrap_or(!x.1.is_anno())).map(|x| x.0).collect();
                called |= !hit.is_empty();
                sel.extend(hit.into_iter().filter(|i| now.contains(i)));
            }
            if !called {
                continue;
            }
            sel.sort();
            sel.dedup();
            let keep = self.clone();
            let level = sel.first().and_then(|i| self.get(*i)).map(|e| e.level).filter(|l| self.level(*l).is_some()).unwrap_or(self.levels[0].id);
            match run(self, level, &sel, &text, &Names::new()) {
                Ok(r) => out.extend(r.said.into_iter().map(|s| format!("{name}: {s}"))),
                Err(e) => {
                    *self = keep;
                    out.push(format!("{name} did not run. {e}"));
                }
            }
        }
        out
    }
}
/// Runs a script on a project. A mistake stops it and names its line.
pub fn run(doc: &mut Doc, level: Id, sel: &[Id], text: &str, given: &Names) -> Result<Ran, String> {
    if crate::js::is_js(text) {
        let mut s = crate::agent::Snap { level, sel: sel.to_vec(), ..crate::agent::Snap::of(doc.clone()) };
        let mut all: Names = inputs(text).into_iter().map(|i| (i.name, i.value)).collect();
        all.extend(given.clone());
        let r = crate::js::run(&mut s, text, &all)?;
        let old: HashSet<Id> = doc.elems.iter().map(|e| e.id).collect();
        let made: Vec<Id> = s.doc.elems.iter().map(|e| e.id).filter(|i| !old.contains(i)).collect();
        *doc = s.doc;
        // the numbers in the object it ends with are its results
        let results = r.value.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))).collect();
        return Ok(Ran { said: r.said, results, sel: if made.is_empty() { sel.to_vec() } else { made.clone() }, made });
    }
    let lines: Vec<&str> = text.lines().map(|l| l.split('#').next().unwrap_or("").trim()).collect();
    let mut names = crate::panels::globals(doc);
    names.insert("pi".into(), std::f64::consts::PI);
    let mut r = Run { doc, level, names, types: BTreeMap::new(), out: Ran { sel: sel.to_vec(), ..Default::default() }, left: STEPS_MOST, given: given.clone() };
    r.block(&lines, 0, lines.len(), None)?;
    Ok(r.out)
}
/// Where the block that starts at a line ends, and its `else` if it has one.
fn end_of(lines: &[&str], from: usize, to: usize) -> Option<(Option<usize>, usize)> {
    let (mut deep, mut other) = (0, None);
    for (i, l) in lines.iter().enumerate().take(to).skip(from + 1) {
        match l.split_whitespace().next().unwrap_or("") {
            "repeat" | "if" | "each" => deep += 1,
            "else" if deep == 0 => other = Some(i),
            "end" if deep == 0 => return Some((other, i)),
            "end" => deep -= 1,
            _ => {}
        }
    }
    None
}
/// "repeat i from 1 to 10 step 2": the text after a word, up to the next of these words.
fn part<'s>(s: &'s str, word: &str, ends: &[&str]) -> Option<&'s str> {
    let i = s.find(&format!(" {} ", word))? + word.len() + 2;
    let rest = &s[i..];
    let j = ends.iter().filter_map(|e| rest.find(&format!(" {} ", e))).min().unwrap_or(rest.len());
    Some(rest[..j].trim())
}
impl Run<'_> {
    fn names_for(&self, text: &str, one: Option<Id>) -> Names {
        let mut n = self.names.clone();
        if [" Count", " Length", " Area", " Volume"].iter().any(|w| text.contains(w)) {
            totals(self.doc, &mut n);
        }
        if let Some(e) = one.and_then(|i| self.doc.get(i)) {
            about(self.doc, e, &mut n);
        }
        n
    }
    fn num(&self, text: &str, one: Option<Id>) -> Result<f64, String> {
        number(text.trim(), &self.names_for(text, one)).ok_or_else(|| format!("cannot work out \"{}\"", text.trim()))
    }
    fn nums(&self, text: &str, one: Option<Id>) -> Result<Vec<f64>, String> {
        // commas inside brackets belong to functions
        let (mut deep, mut part, mut out) = (0, String::new(), vec![]);
        for c in text.chars().chain([',']) {
            match c {
                '(' => deep += 1,
                ')' => deep -= 1,
                _ => {}
            }
            if c == ',' && deep == 0 {
                if !part.trim().is_empty() {
                    out.push(self.num(&part, one)?);
                }
                part.clear();
            } else {
                part.push(c);
            }
        }
        Ok(out)
    }
    /// Words with {formulas} in them; "{Width:0}" rounds to so many places.
    fn words(&self, text: &str, one: Option<Id>) -> Result<String, String> {
        let mut out = String::new();
        let mut rest = text;
        while let Some(i) = rest.find('{') {
            out += &rest[..i];
            let j = rest[i..].find('}').ok_or("a { without its }")? + i;
            let inside = &rest[i + 1..j];
            let (f, places) = match inside.rsplit_once(':') {
                Some((f, p)) if p.trim().parse::<usize>().is_ok() => (f, p.trim().parse().ok()),
                _ => (inside, None),
            };
            // a value that is words: {Type}, {Level} ...
            let word = one.and_then(|i| self.doc.get(i)).map(|e| self.doc.value_of(e, f.trim())).filter(|w| !w.is_empty() && w.parse::<f64>().is_err());
            out += &match (word, self.num(f, one)) {
                (Some(w), _) => w,
                (_, Ok(x)) => match places {
                    Some(p) => format!("{:.*}", usize::min(p, 9), x),
                    None => format!("{}", (x * 1000.0).round() / 1000.0),
                },
                (_, Err(_)) if one.is_some() => String::new(),
                (_, Err(e)) => return Err(e),
            };
            rest = &rest[j + 1..];
        }
        Ok(out + rest)
    }
    fn block(&mut self, lines: &[&str], from: usize, to: usize, one: Option<Id>) -> Result<(), String> {
        let mut i = from;
        while i < to {
            let l = lines[i];
            let first = l.split_whitespace().next().unwrap_or("");
            self.left = self.left.saturating_sub(1);
            if self.left == 0 {
                return Err(format!("Line {}: stopped, because it runs on and on", i + 1));
            }
            let err = |e: String| format!("Line {}: {}", i + 1, e);
            match first {
                "repeat" | "if" | "each" => {
                    let (other, end) = end_of(lines, i, to).ok_or_else(|| err(format!("\"{}\" without its \"end\"", first)))?;
                    let stop = other.unwrap_or(end);
                    match first {
                        "repeat" => {
                            let a = self.num(part(l, "from", &["to", "step"]).ok_or_else(|| err("write it like: repeat i from 1 to 10".into()))?, one).map_err(err)?;
                            let b = self.num(part(l, "to", &["step"]).ok_or_else(|| err("write it like: repeat i from 1 to 10".into()))?, one).map_err(err)?;
                            let s = part(l, "step", &[]).map(|s| self.num(s, one)).transpose().map_err(err)?.unwrap_or(1.0);
                            if s == 0.0 {
                                return Err(err("a step of nothing never ends".into()));
                            }
                            let name = l.split_whitespace().nth(1).unwrap_or("i").to_string();
                            let mut k = 0;
                            while (a + s * k as f64 - b) * s.signum() <= 1e-9 {
                                self.names.insert(name.clone(), a + s * k as f64);
                                self.block(lines, i + 1, stop, one)?;
                                self.left = self.left.saturating_sub(1);
                                if self.left == 0 {
                                    return Err(err("stopped, because it runs on and on".into()));
                                }
                                k += 1;
                            }
                        }
                        "each" => {
                            for (k, id) in self.out.sel.clone().into_iter().enumerate() {
                                self.names.insert("Index".into(), k as f64 + 1.0);
                                self.block(lines, i + 1, stop, Some(id))?;
                            }
                        }
                        _ => {
                            if self.num(l[2..].trim(), one).map_err(err)? != 0.0 {
                                self.block(lines, i + 1, stop, one)?;
                            } else if let Some(o) = other {
                                self.block(lines, o + 1, end, one)?;
                            }
                        }
                    }
                    i = end + 1;
                    continue;
                }
                "" | "when" => {}
                _ => self.line(first, l[first.len()..].trim(), one).map_err(err)?,
            }
            i += 1;
        }
        Ok(())
    }
    /// The thing an `each` is at, or everything chosen.
    fn about(&self, one: Option<Id>) -> Vec<Id> {
        one.map(|i| vec![i]).unwrap_or_else(|| self.out.sel.clone())
    }
    fn about_to(&self, one: Option<Id>) -> Vec<Id> {
        one.map(|i| vec![i]).unwrap_or_else(|| self.out.sel.clone()).into_iter().filter(|i| self.doc.get(*i).map(|e| !e.pinned && !e.linked).unwrap_or(false)).collect()
    }
    fn line(&mut self, what: &str, rest: &str, one: Option<Id>) -> Result<(), String> {
        let pair = || rest.split_once('=').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).ok_or_else(|| format!("write it like: {} Name = value", what));
        match what {
            "input" => {
                let (name, v) = pair()?;
                let x = match self.given.get(&name) {
                    Some(x) => *x,
                    None => self.num(v.split(" from ").next().unwrap_or(""), one)?,
                };
                self.names.insert(name, x);
            }
            "let" => {
                let (name, v) = pair()?;
                let x = self.num(&v, one)?;
                self.names.insert(name, x);
            }
            "result" => {
                let (name, v) = pair()?;
                let x = self.num(&v, one)?;
                self.names.insert(name.clone(), x);
                self.out.results.retain(|r| r.0 != name);
                self.out.results.push((name, x));
            }
            "say" => {
                let w = self.words(rest.trim_matches('"'), one)?;
                if self.out.said.len() < 2000 {
                    self.out.said.push(w);
                }
            }
            "use" => {
                let (a, b) = rest.split_once(' ').ok_or("write it like: use level Level 2, or use wall Type Name")?;
                let b = b.trim().trim_matches('"');
                if a == "level" {
                    self.level = self.doc.levels.iter().find(|l| l.name.eq_ignore_ascii_case(b)).map(|l| l.id).ok_or_else(|| format!("there is no level \"{}\"", b))?;
                } else {
                    let k = MAKES.iter().find(|m| m.0 == a).map(|m| m.1).or(match a {
                        "door" => Some(Kind::Door),
                        "window" => Some(Kind::Window),
                        _ => None,
                    });
                    let k = k.ok_or_else(|| format!("\"{}\" is not something a script can make", a))?;
                    let t = self.doc.types_of(k).iter().find(|t| t.name.eq_ignore_ascii_case(b)).map(|t| t.name.clone()).ok_or_else(|| format!("there is no {} type \"{}\"", a, b))?;
                    self.types.insert(k, t);
                }
            }
            "level" => {
                let (name, z) = rest.rsplit_once(',').ok_or("write it like: level \"Level 3\", 6000")?;
                let z = self.num(z, one)? * MM;
                let name = self.words(name.trim().trim_matches('"'), one)?;
                self.level = match self.doc.levels.iter().find(|l| (l.elev - z).abs() < 0.01) {
                    Some(l) => l.id,
                    None => {
                        if self.doc.levels.len() > 500 {
                            return Err("that makes too many levels".into());
                        }
                        self.doc.add_level(&name, z, true)
                    }
                };
            }
            "select" => self.select(rest, one)?,
            "measure" => {
                let (name, v) = pair()?;
                let n = self.nums(&v, one)?;
                let [x, y, z, dx, dy, dz] = n[..] else { return Err("write it like: measure Clear = x, y, z, 1, 0, 0 (a point and a direction)".into()) };
                let hit = crate::space::Scene::of(self.doc).ray([x, y, z].map(|v| v * MM), [dx, dy, dz], mm(1.0e6), &|_, _| true);
                self.names.insert(name, hit.first().map(|h| (h.dist / MM * 1000.0).round() / 1000.0).unwrap_or(-1.0));
            }
            "store" => {
                let (name, v) = pair()?;
                let (kind, field) = name.split_once('.').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).ok_or("write it like: store Order.Price = 310")?;
                for id in self.about_to(one) {
                    let v = if v.starts_with('"') { serde_json::json!(self.words(v.trim_matches('"'), Some(id))?) } else { serde_json::json!(self.num(&v, Some(id))?) };
                    let is = if v.is_string() { "text" } else { "number" };
                    let was = self.doc.kit.schemas.entry(kind.clone()).or_default().entry(field.clone()).or_insert_with(|| is.into()).clone();
                    if was != is {
                        return Err(format!("{name} holds: {was}"));
                    }
                    if let Some(e) = self.doc.get_mut(id) {
                        let d = e.data.entry(kind.clone()).or_insert_with(|| serde_json::json!({}));
                        if let Some(m) = d.as_object_mut() {
                            m.insert(field.clone(), v);
                        }
                    }
                }
            }
            "set" => {
                let (name, v) = pair()?;
                for id in self.about_to(one) {
                    let v = if v.starts_with('"') {
                        self.words(v.trim_matches('"'), Some(id))?
                    } else {
                        let x = self.num(&v, Some(id))?;
                        format!("{}", (x * 1.0e4).round() / 1.0e4)
                    };
                    if !set_value(self.doc, id, &name, &v) {
                        return Err(format!("{} cannot be set to \"{}\"", name, v));
                    }
                }
            }
            "move" | "copy" => {
                let mut ids = self.about_to(one);
                let n = self.nums(rest, one)?;
                if n.len() < 2 {
                    return Err(format!("write it like: {} 1000, 0", what));
                }
                if what == "copy" {
                    if self.out.made.len() + ids.len() > MADE_MOST {
                        return Err("that makes too many things".into());
                    }
                    let set: HashSet<Id> = ids.iter().copied().collect();
                    let from: Vec<Element> = self.doc.elems.iter().filter(|e| set.contains(&e.id) || e.host.map(|h| set.contains(&h) && e.kind.geo() == Geo::Hosted).unwrap_or(false)).cloned().collect();
                    let new: BTreeMap<Id, Id> = from.iter().map(|e| (e.id, self.doc.new_id())).collect();
                    ids = from.iter().map(|e| new[&e.id]).collect();
                    for mut e in from {
                        e.id = new[&e.id];
                        e.host = e.host.map(|h| new.get(&h).copied().unwrap_or(h));
                        e.group = 0;
                        self.doc.elems.push(e);
                    }
                    self.out.made.extend(&ids);
                    self.out.sel = ids.clone();
                }
                self.doc.shift(&ids, p2(n[0], n[1]) * MM);
                if let Some(z) = n.get(2) {
                    for id in &ids {
                        if let Some(e) = self.doc.get_mut(*id).filter(|e| e.kind.geo() != Geo::Hosted) {
                            e.off += z * MM;
                        }
                    }
                }
            }
            "rotate" => {
                let n = self.nums(rest, one)?;
                let a = n.first().ok_or("write it like: rotate 90")?.to_radians();
                for id in self.about_to(one) {
                    let Some(e) = self.doc.get_mut(id).filter(|e| e.kind.geo() != Geo::Hosted && !e.pts.is_empty()) else { continue };
                    let c = if n.len() >= 3 {
                        p2(n[1], n[2]) * MM
                    } else {
                        let (lo, hi) = bounds(&e.pts);
                        lo.lerp(hi, 0.5)
                    };
                    e.pts.iter_mut().for_each(|p| *p = p.rot_about(c, a));
                    e.rot += a;
                }
            }
            "delete" => {
                let ids = self.about_to(one);
                self.doc.remove(&ids);
                self.out.sel.retain(|i| !ids.contains(i));
            }
            "door" | "window" => {
                let n = self.nums(rest, one)?;
                let k = if what == "door" { Kind::Door } else { Kind::Window };
                let host = one.or(self.out.made.last().copied()).into_iter().chain(self.out.made.iter().rev().copied()).find(|i| self.doc.get(*i).map(|e| e.kind == Kind::Wall).unwrap_or(false)).ok_or("make a wall first: doors and windows stand in the wall made last")?;
                let len = self.doc.get(host).map(|e| self.doc.length(e)).unwrap_or(0.0);
                let at = *n.first().ok_or("say how far along the wall")? * MM;
                let t = self.types.get(&k).cloned();
                let lv = self.doc.get(host).unwrap().level;
                let mut e = self.doc.make(k, lv, t.as_deref());
                if at < e.w * 0.5 || at > len - e.w * 0.5 {
                    return Err(format!("a {} at {} does not fit in that wall", what, n[0]));
                }
                if let Some(s) = n.get(1) {
                    e.off = s * MM;
                    if k == Kind::Window {
                        e.d = s * MM;
                        e.off = 0.0;
                    }
                }
                (e.host, e.pts) = (Some(host), vec![p2(at, 0.0)]);
                self.doc.elems.push(e);
            }
            _ => {
                let Some(k) = MAKES.iter().find(|m| m.0 == what).map(|m| m.1) else { return Err(format!("\"{}\" is not a command", what)) };
                let n = self.nums(rest, one)?;
                let pts: Vec<P2> = n.chunks_exact(2).map(|c| p2(c[0], c[1]) * MM).collect();
                if self.out.made.len() >= MADE_MOST {
                    return Err("that makes too many things".into());
                }
                let t = self.types.get(&k).cloned();
                let mut e = self.doc.make(k, self.level, t.as_deref());
                let extra = match k.geo() {
                    Geo::Line => {
                        if pts.len() < 2 || pts[0].dist(pts[1]) < 1e-6 {
                            return Err(format!("write it like: {} x1, y1, x2, y2", what));
                        }
                        e.pts = pts[..2].to_vec();
                        n.get(4).copied()
                    }
                    Geo::Poly => {
                        if pts.len() < 3 || poly_area(&pts).abs() < 1e-6 {
                            return Err(format!("a {} needs three corners or more", what));
                        }
                        e.pts = ccw(pts);
                        None
                    }
                    _ => {
                        e.pts = vec![*pts.first().ok_or_else(|| format!("write it like: {} x, y", what))?];
                        e.rot = n.get(2).map(|a| a.to_radians()).unwrap_or(0.0);
                        None
                    }
                };
                if let Some(h) = extra.filter(|h| *h > 0.0) {
                    if matches!(k, Kind::Wall | Kind::CurtainWall) {
                        (e.h, e.top) = (h * MM, None);
                    } else {
                        e.off = h * MM;
                    }
                }
                self.out.made.push(e.id);
                self.doc.elems.push(e);
            }
        }
        Ok(())
    }
    /// "select Walls where Length > 3000", "select all", "select made", "select level Level 2"
    fn select(&mut self, rest: &str, one: Option<Id>) -> Result<(), String> {
        let (what, test) = match rest.split_once(" where ") {
            Some((a, b)) => (a.trim(), Some(b.trim())),
            None => (rest, None),
        };
        let mut ids: Vec<Id> = match what {
            "all" => self.doc.elems.iter().filter(|e| !e.kind.is_anno() && !e.linked).map(|e| e.id).collect(),
            "made" => self.out.made.clone(),
            "same" => self.out.sel.clone(),
            "touching" => {
                let s = crate::space::Scene::of(self.doc);
                let l: BTreeSet<Id> = self.about(one).iter().flat_map(|i| s.hits_with(self.doc, *i, mm(5.0))).collect();
                l.into_iter().collect()
            }
            "carried" => {
                let on = self.about(one);
                self.doc.elems.iter().filter(|e| !e.kind.is_anno() && e.host.is_some_and(|h| on.contains(&h))).map(|e| e.id).collect()
            }
            "neighbours" => {
                let on = self.about(one);
                let levels: BTreeSet<Id> = on.iter().filter_map(|i| self.doc.get(*i)).filter(|e| e.kind == Kind::Room).map(|e| e.level).collect();
                let l: BTreeSet<Id> = levels.into_iter().flat_map(|l| crate::space::beside(self.doc, l).into_keys()).flat_map(|(a, b)| [(a, b), (b, a)]).filter(|(a, b)| on.contains(a) && *b != 0 && !on.contains(b)).map(|x| x.1).collect();
                l.into_iter().collect()
            }
            w if w.starts_with("near ") => {
                let n = self.nums(&w[5..], one)?;
                let [x, y, far] = n[..] else { return Err("write it like: select near x, y, distance".into()) };
                let p = p2(x, y) * MM;
                self.doc.elems.iter().filter(|e| !e.kind.is_anno() && !e.linked && self.doc.spot_of(e).dist(p) <= far * MM).map(|e| e.id).collect()
            }
            w if w.starts_with("level ") => {
                let l = self.doc.levels.iter().find(|l| l.name.eq_ignore_ascii_case(w[6..].trim())).map(|l| l.id).ok_or_else(|| format!("there is no level \"{}\"", &w[6..]))?;
                self.doc.elems.iter().filter(|e| e.level == l && !e.kind.is_anno() && !e.linked).map(|e| e.id).collect()
            }
            w => {
                let k = kind_named(self.doc, w).ok_or_else(|| format!("\"{}\" is not a category", w))?;
                self.doc.elems.iter().filter(|e| e.kind == k && !e.linked).map(|e| e.id).collect()
            }
        };
        if let Some(t) = test {
            let mut keep = vec![];
            for id in ids {
                let e = self.doc.get(id).ok_or("it is gone")?;
                if meets(self.doc, e, t, &self.names)? {
                    keep.push(id);
                }
            }
            ids = keep;
        }
        let _ = one;
        self.out.sel = ids;
        Ok(())
    }
}
/// Whether an element passes a test such as `Length > 3000` or `Type contains "Brick"`.
pub fn meets(doc: &Doc, e: &Element, test: &str, names: &Names) -> Result<bool, String> {
    if let Some((f, w)) = test.split_once(" contains ") {
        return Ok(doc.value_of(e, f.trim()).to_lowercase().contains(&w.trim().trim_matches('"').to_lowercase()));
    }
    if let Some((f, w)) = test.split_once('=').filter(|(_, w)| w.trim().starts_with('"')) {
        return Ok(doc.value_of(e, f.trim()).eq_ignore_ascii_case(w.trim().trim_matches('"')));
    }
    let mut n = names.clone();
    about(doc, e, &mut n);
    // a value an element does not have makes the test fail, not the script
    let known = test.split(|c: char| "<>=+-*/()".contains(c)).map(|s| s.trim()).filter(|s| !s.is_empty() && s.chars().next().unwrap().is_alphabetic()).all(|s| n.contains_key(s) || s == "pi");
    match number(test, &n) {
        Some(x) => Ok(x != 0.0),
        None if !known => Ok(false),
        None => Err(format!("cannot work out \"{}\"", test)),
    }
}

/// Scripts to start from.
pub const EXAMPLES: &[(&str, &str)] = &[
    ("Column grid", "# Columns in rows, with a floor under them\ninput Across = 4 from 2 to 8 step 1\ninput Deep = 3 from 2 to 8 step 1\ninput Spacing = 6000 from 4000 to 9000 step 500\nrepeat i from 0 to Across - 1\n  repeat j from 0 to Deep - 1\n    struct_column i * Spacing, j * Spacing\n  end\nend\nlet W = (Across - 1) * Spacing\nlet D = (Deep - 1) * Spacing\nfloor 0, 0, W, 0, W, D, 0, D\nresult Floor area = W * D / 1000000\nresult Area per column = W * D / 1000000 / (Across * Deep)\nsay Made {Across * Deep} columns\n"),
    ("Simple tower", "# A stack of floors with glass around them\ninput Floors = 8 from 3 to 20 step 1\ninput Width = 24000 from 12000 to 40000 step 2000\ninput Depth = 16000 from 10000 to 30000 step 2000\ninput Storey = 3600 from 3000 to 4500 step 100\nrepeat n from 0 to Floors - 1\n  level \"Storey {n + 1}\", n * Storey\n  floor 0, 0, Width, 0, Width, Depth, 0, Depth\n  curtain_wall 0, 0, Width, 0, Storey\n  curtain_wall Width, 0, Width, Depth, Storey\n  curtain_wall Width, Depth, 0, Depth, Storey\n  curtain_wall 0, Depth, 0, 0, Storey\nend\nresult Floor area = Floors * Width * Depth / 1000000\nresult Facade area = 2 * (Width + Depth) * Floors * Storey / 1000000\nresult Facade per floor area = 2 * (Width + Depth) * Storey / (Width * Depth)\n"),
    ("Row of rooms", "# Rooms side by side, each with a door and a window\ninput Rooms = 4 from 2 to 10 step 1\ninput Width = 3500 from 2500 to 6000 step 250\ninput Depth = 4500 from 3000 to 7000 step 250\nlet L = Rooms * Width\nwall 0, 0, L, 0\nrepeat i from 1 to Rooms\n  door (i - 0.5) * Width\nend\nwall L, 0, L, Depth\nwall L, Depth, 0, Depth\nrepeat i from 1 to Rooms\n  window (i - 0.5) * Width\nend\nwall 0, Depth, 0, 0\nrepeat i from 1 to Rooms - 1\n  wall i * Width, 0, i * Width, Depth\nend\nrepeat i from 1 to Rooms\n  room (i - 0.5) * Width, Depth / 2\nend\nresult Walls per room = (2 * (L + Depth) + (Rooms - 1) * Depth) / 1000 / Rooms\n"),
    ("Mark long walls", "# Writes a comment on every wall longer than the limit\ninput Limit = 6000 from 2000 to 12000 step 1000\nselect Walls where Length > Limit\nset Comments = \"Long wall: {Length:0} mm\"\nsay Marked the walls longer than {Limit:0} mm\n"),
    ("Number new doors", "# Runs by itself: new doors get the next number\nwhen added Doors\neach\n  set Mark = \"D-{Doors Count + Index - 1:0}\"\n  say Numbered a new door\nend\n"),
    ("Doors in a row (JavaScript)", "// JavaScript: numbers the first fifty doors from left to right\n// input Start = 100 from 1 to 900 step 1\nconst all = bim.find_elements({category: 'Doors', limit: 50}).rows.map(r => r[0]);\nconst doors = all.length ? bim.get_elements({ids: all}).elements : [];\ndoors.sort((a, b) => a.middle[0] - b.middle[0] || a.middle[1] - b.middle[1]);\nif (doors.length) bim.set_values({changes: doors.map((d, i) => ({ids: [d.id], values: {Mark: String(input.Start + i)}}))});\nprint('Numbered', doors.length, 'doors');\n({Doors: doors.length})\n"),
    ("Columns on a circle (TypeScript)", "// TypeScript: columns evenly round a circle\n// input Columns = 12 from 3 to 60 step 1\n// input Radius = 6000 from 2000 to 30000 step 500\ninterface Column { category: string; points: number[][]; mark: string }\nconst round = (i: number): number[] => {\n  const a = (2 * Math.PI * i) / input.Columns;\n  return [input.Radius * Math.cos(a), input.Radius * Math.sin(a)];\n};\nconst elements: Column[] = [];\nfor (let i = 0; i < input.Columns; i++) elements.push({ category: 'Structural Columns', points: [round(i)], mark: `R${i + 1}` });\nbim.create_elements({ elements });\nprint(`Made ${elements.length} columns`);\n"),
    ("Door numbers by level (Python)", "# Python: numbers the doors level by level, and says how many each level has\n# input First = 1 from 1 to 100 step 1\nfrom collections import defaultdict\n\ndoors = defaultdict(list)\nfor row in bim.find_elements(category='Doors', fields=['Level'], limit=200)['rows']:\n    doors[row[2]].append(row[0])\n\nchanges = []\nfor floor, (level, ids) in enumerate(sorted(doors.items())):\n    for i, door in enumerate(ids):\n        changes.append({'ids': [door], 'values': {'Mark': f'{floor + 1}{int(input.First) + i:02d}'}})\n    print(level, 'has', len(ids), 'doors')\nif changes:\n    bim.set_values(changes=changes)\n{'Doors': len(changes)}\n"),
    ("List of doors", "# Says what every door is\nselect Doors\neach\n  say Door {Index}: {Type} on {Level}, {Width:0} x {Height:0} mm\nend\n"),
];
pub const HELP: &str = "One command on each line; lengths in mm, angles in degrees, areas in m². Text after # is a note.\n\
input Name = 5 from 1 to 9 step 1      asks for a number\n\
let Name = formula        result Name = formula        say words {formula}\n\
repeat i from 1 to 10 step 2 ... end        if formula ... else ... end        each ... end (every chosen element)\n\
use level Level 2        use wall Type Name        level \"Level 3\", 6000\n\
wall x1, y1, x2, y2, height      also curtain_wall, beam, railing, duct, pipe, line\n\
floor x, y, x, y, x, y ...      also roof, ceiling, mass, in_place\n\
column x, y, angle      also struct_column, furniture, room, light, footing, plant\n\
door distance      window distance, sill      in the wall made last\n\
select all / made / Walls / level Level 2 ... where Length > 3000 (or Type contains \"Brick\")\n\
set Mark = \"W-{Index}\"      set Width = Width + 50      move x, y, z      copy x, y, z      rotate angle      delete\n\
select near x, y, distance      select touching / carried / neighbours (of what is chosen)\n\
measure Clear = x, y, z, 0, 0, 1      how far to the next thing from a point in a direction (-1: nothing)\n\
store Order.Price = 310      keeps data of your own on the chosen things\n\
when added Doors      (or changed, deleted; or anything) runs the script by itself after such a change\n\
// JavaScript      (or // TypeScript, or # Python) as the first line: the rest is in that language, with bim.find_elements({...}) and the assistant's other tools\n\
Formulas know + - * / ^ ( ), if(a > b, x, y), min, max, round, roundup, rounddown, sqrt, abs, sin, cos, tan, and totals such as Walls Length or Rooms Area.";

// ---------- boxes and wires ----------

#[derive(Clone, PartialEq, Debug)]
pub enum Val {
    Nums(Vec<f64>),
    Words(Vec<String>),
    Pts(Vec<P2>),
    Lines(Vec<(P2, P2)>),
    Ids(Vec<Id>),
}
impl Val {
    pub fn show(&self) -> String {
        let l: Vec<String> = match self {
            Val::Nums(n) => n.iter().take(5).map(|x| format!("{}", (x * 100.0).round() / 100.0)).collect(),
            Val::Words(w) => w.iter().take(3).cloned().collect(),
            Val::Pts(p) => return format!("{} point(s)", p.len()),
            Val::Lines(p) => return format!("{} line(s)", p.len()),
            Val::Ids(p) => return format!("{} element(s)", p.len()),
        };
        let n = match self {
            Val::Nums(n) => n.len(),
            Val::Words(w) => w.len(),
            _ => 0,
        };
        format!("{}{}", l.join(", "), if n > l.len() { format!(" ... ({})", n) } else { String::new() })
    }
}
/// The boxes there are: name, inputs, what its text is, a word about it.
pub const BOXES: &[(&str, &[&str], &str, &str)] = &[
    ("Number", &[], "10", "One or more numbers, with commas between them"),
    ("Text", &[], "words", "Words"),
    ("Series", &["start", "count", "step"], "", "Evenly spaced numbers"),
    ("Formula", &["a", "b", "c"], "a + b", "Works something out from a, b and c, for every item"),
    ("Elements", &[], "Walls", "Every element of a category"),
    ("Chosen Elements", &[], "", "What was selected when the program started"),
    ("Where", &["elements"], "Length > 3000", "Only the elements that pass a test"),
    ("Value Of", &["elements"], "Length", "A value of each element"),
    ("Set Value", &["elements", "values"], "Comments", "Writes a value on each element"),
    ("Count", &["list"], "", "How many there are"),
    ("Sum", &["numbers"], "", "All numbers added up"),
    ("Point", &["x", "y"], "", "Points from pairs of numbers (mm)"),
    ("Grid of Points", &["x", "y"], "", "A point for every x with every y (mm)"),
    ("Points of", &["elements"], "", "Where the elements stand"),
    ("Line", &["from", "to"], "", "Lines between pairs of points"),
    ("Chain of Lines", &["points"], "", "Lines from each point to the next"),
    ("Make Walls", &["lines"], "", "A wall on every line; the text names a type"),
    ("Make Beams", &["lines"], "", "A beam on every line; the text names a type"),
    ("Make Columns", &["points"], "", "A column on every point; the text names a type"),
    ("Make Furniture", &["points"], "", "Furniture on every point; the text names a type"),
    ("Make Floor", &["points"], "", "A floor with these corners; the text names a type"),
    ("Move", &["elements", "x", "y"], "", "Moves the elements (mm)"),
    ("Watch", &["anything"], "", "Shows what arrives"),
];
/// Runs a boxes-and-wires program; gives what came out of every box.
pub fn run_boxes(doc: &mut Doc, level: Id, sel: &[Id]) -> Vec<Result<Val, String>> {
    let nodes = doc.kit.nodes.clone();
    let mut done: Vec<Option<Result<Val, String>>> = vec![None; nodes.len()];
    let mut busy = BTreeSet::new();
    for i in 0..nodes.len() {
        work(doc, level, sel, &nodes, i, &mut done, &mut busy);
    }
    done.into_iter().map(|d| d.unwrap_or(Err("Not reached".into()))).collect()
}
fn work(doc: &mut Doc, level: Id, sel: &[Id], nodes: &[Node], i: usize, done: &mut Vec<Option<Result<Val, String>>>, busy: &mut BTreeSet<usize>) {
    if done[i].is_some() {
        return;
    }
    if !busy.insert(i) {
        done[i] = Some(Err("Its wires go round in a circle".into()));
        return;
    }
    let n = &nodes[i];
    let Some(b) = BOXES.iter().find(|b| b.0 == n.what) else {
        done[i] = Some(Err("Unknown box".into()));
        return;
    };
    let mut ins: Vec<Option<Val>> = vec![];
    for k in 0..b.1.len() {
        let from = n.from.get(k).copied().unwrap_or(0);
        if from == 0 || from > nodes.len() {
            ins.push(None);
            continue;
        }
        work(doc, level, sel, nodes, from - 1, done, busy);
        if done[i].is_some() {
            return;
        }
        match &done[from - 1] {
            Some(Ok(v)) => ins.push(Some(v.clone())),
            _ => {
                done[i] = Some(Err(format!("Nothing arrives at \"{}\"", b.1[k])));
                return;
            }
        }
    }
    done[i] = Some(one_box(doc, level, sel, n, b.1, &ins));
    busy.remove(&i);
}
fn one_box(doc: &mut Doc, level: Id, sel: &[Id], n: &Node, names: &[&str], ins: &[Option<Val>]) -> Result<Val, String> {
    let miss = |k: usize| format!("\"{}\" needs a wire", names[k]);
    let nums = |k: usize| match &ins[k] {
        Some(Val::Nums(v)) => Ok(v.clone()),
        Some(Val::Words(v)) => v.iter().map(|w| w.trim().parse().map_err(|_| format!("\"{}\" is not a number", w))).collect(),
        Some(_) => Err(format!("\"{}\" wants numbers", names[k])),
        None => Err(miss(k)),
    };
    let ids = |k: usize| match &ins[k] {
        Some(Val::Ids(v)) => Ok(v.clone()),
        Some(_) => Err(format!("\"{}\" wants elements", names[k])),
        None => Err(miss(k)),
    };
    let pts = |k: usize| match &ins[k] {
        Some(Val::Pts(v)) => Ok(v.clone()),
        Some(_) => Err(format!("\"{}\" wants points", names[k])),
        None => Err(miss(k)),
    };
    // a shorter list goes on with its last item
    fn at<T: Clone>(v: &[T], i: usize) -> Option<T> {
        v.get(i).or(v.last()).cloned()
    }
    let text = n.text.trim();
    let none = Names::new();
    let ty = |doc: &mut Doc, k: Kind| -> Result<Option<String>, String> {
        if text.is_empty() {
            return Ok(None);
        }
        doc.types_of(k).iter().find(|t| t.name.eq_ignore_ascii_case(text)).map(|t| Some(t.name.clone())).ok_or_else(|| format!("There is no type \"{}\"", text))
    };
    let put = |doc: &mut Doc, k: Kind, all: Vec<Vec<P2>>| -> Result<Val, String> {
        if all.len() > MADE_MOST {
            return Err("That makes too many things".into());
        }
        let t = ty(doc, k)?;
        Ok(Val::Ids(
            all.into_iter()
                .map(|p| {
                    let mut e = doc.make(k, level, t.as_deref());
                    e.pts = p;
                    let id = e.id;
                    doc.elems.push(e);
                    id
                })
                .collect(),
        ))
    };
    Ok(match n.what.as_str() {
        "Number" => Val::Nums(text.split(',').map(|s| number(s, &none).ok_or_else(|| format!("\"{}\" is not a number", s.trim()))).collect::<Result<_, _>>()?),
        "Text" => Val::Words(text.split(',').map(|s| s.trim().to_string()).collect()),
        "Series" => {
            let one = |k: usize, usual: f64| if ins[k].is_none() { Ok(usual) } else { nums(k).map(|v| v.first().copied().unwrap_or(usual)) };
            let (a, c, s) = (one(0, 0.0)?, one(1, 5.0)?, one(2, 1000.0)?);
            Val::Nums((0..(c.max(0.0) as usize).min(10_000)).map(|i| a + s * i as f64).collect())
        }
        "Formula" => {
            let v: Vec<Option<Vec<f64>>> = (0..3).map(|k| if ins[k].is_none() { Ok(None) } else { nums(k).map(Some) }).collect::<Result<_, _>>()?;
            let len = v.iter().flatten().map(|x| x.len()).max().unwrap_or(1);
            let mut out = vec![];
            for i in 0..len {
                let m: Names = ["a", "b", "c"].iter().zip(&v).filter_map(|(k, x)| Some((k.to_string(), at(x.as_ref()?, i)?))).collect();
                out.push(number(text, &m).ok_or_else(|| format!("Cannot work out \"{}\"", text))?);
            }
            Val::Nums(out)
        }
        "Elements" => {
            let k = kind_named(doc, text).ok_or_else(|| format!("\"{}\" is not a category", text))?;
            Val::Ids(doc.elems.iter().filter(|e| e.kind == k && !e.linked).map(|e| e.id).collect())
        }
        "Chosen Elements" => Val::Ids(sel.iter().copied().filter(|i| doc.get(*i).is_some()).collect()),
        "Where" => {
            let mut keep = vec![];
            for id in ids(0)? {
                if let Some(e) = doc.get(id) {
                    if meets(doc, e, text, &none)? {
                        keep.push(id);
                    }
                }
            }
            Val::Ids(keep)
        }
        "Value Of" => {
            let w: Vec<String> = ids(0)?.iter().filter_map(|i| doc.get(*i)).map(|e| doc.value_of(e, text)).collect();
            let n: Vec<f64> = w.iter().filter_map(|s| s.trim().parse().ok()).collect();
            if n.len() == w.len() { Val::Nums(n) } else { Val::Words(w) }
        }
        "Set Value" => {
            let v: Vec<String> = match &ins[1] {
                Some(Val::Nums(v)) => v.iter().map(|x| format!("{}", (x * 1.0e4).round() / 1.0e4)).collect(),
                Some(Val::Words(v)) => v.clone(),
                Some(_) => return Err("\"values\" wants numbers or words".into()),
                None => return Err(miss(1)),
            };
            let l = ids(0)?;
            for (i, id) in l.iter().enumerate() {
                let Some(x) = at(&v, i) else { break };
                if !set_value(doc, *id, text, &x) {
                    return Err(format!("{} cannot be set to \"{}\"", text, x));
                }
            }
            Val::Ids(l)
        }
        "Count" => Val::Nums(vec![match ins[0].as_ref().ok_or_else(|| miss(0))? {
            Val::Nums(v) => v.len(),
            Val::Words(v) => v.len(),
            Val::Pts(v) => v.len(),
            Val::Lines(v) => v.len(),
            Val::Ids(v) => v.len(),
        } as f64]),
        "Sum" => Val::Nums(vec![nums(0)?.iter().sum()]),
        "Point" => {
            let (x, y) = (nums(0)?, nums(1)?);
            Val::Pts((0..x.len().max(y.len())).filter_map(|i| Some(p2(at(&x, i)?, at(&y, i)?) * MM)).collect())
        }
        "Grid of Points" => {
            let (x, y) = (nums(0)?, nums(1)?);
            if x.len() * y.len() > MADE_MOST {
                return Err("That makes too many points".into());
            }
            Val::Pts(y.iter().flat_map(|y| x.iter().map(move |x| p2(*x, *y) * MM)).collect())
        }
        "Points of" => Val::Pts(ids(0)?.iter().filter_map(|i| doc.get(*i)).filter_map(|e| if e.kind.geo() == Geo::Hosted { doc.hosted_frame(e).map(|f| f.0) } else { e.pts.first().copied() }).collect()),
        "Line" => {
            let (a, b) = (pts(0)?, pts(1)?);
            Val::Lines((0..a.len().max(b.len())).filter_map(|i| Some((at(&a, i)?, at(&b, i)?))).filter(|l| l.0.dist(l.1) > 1e-6).collect())
        }
        "Chain of Lines" => Val::Lines(pts(0)?.windows(2).map(|w| (w[0], w[1])).filter(|l| l.0.dist(l.1) > 1e-6).collect()),
        "Make Walls" | "Make Beams" => {
            let Some(Val::Lines(l)) = &ins[0] else { return Err("\"lines\" needs lines".into()) };
            put(doc, if n.what == "Make Walls" { Kind::Wall } else { Kind::Beam }, l.iter().map(|l| vec![l.0, l.1]).collect())?
        }
        "Make Columns" => put(doc, Kind::StructColumn, pts(0)?.into_iter().map(|p| vec![p]).collect())?,
        "Make Furniture" => put(doc, Kind::Furniture, pts(0)?.into_iter().map(|p| vec![p]).collect())?,
        "Make Floor" => {
            let p = pts(0)?;
            if p.len() < 3 || poly_area(&p).abs() < 1e-6 {
                return Err("A floor needs three corners or more".into());
            }
            put(doc, Kind::Floor, vec![ccw(p)])?
        }
        "Move" => {
            let l = ids(0)?;
            let one = |k: usize| if ins[k].is_none() { Ok(0.0) } else { nums(k).map(|v| v.first().copied().unwrap_or(0.0)) };
            let by = p2(one(1)?, one(2)?) * MM;
            let free: Vec<Id> = l.iter().copied().filter(|i| doc.get(*i).map(|e| !e.pinned && !e.linked).unwrap_or(false)).collect();
            doc.shift(&free, by);
            Val::Ids(l)
        }
        _ => ins[0].clone().ok_or_else(|| miss(0))?,
    })
}
/// A program to start from: a grid of columns with a count of them.
pub fn example_boxes() -> Vec<Node> {
    let n = |what: &str, text: &str, x: f32, y: f32, from: &[usize]| Node { what: what.into(), text: text.into(), at: [x, y], from: from.to_vec() };
    vec![
        n("Number", "5", 20.0, 20.0, &[]),
        n("Number", "6000", 20.0, 120.0, &[]),
        n("Series", "", 230.0, 20.0, &[0, 1, 2]),
        n("Number", "0, 7000", 230.0, 170.0, &[]),
        n("Grid of Points", "", 440.0, 60.0, &[3, 4]),
        n("Make Columns", "", 650.0, 60.0, &[5]),
        n("Count", "", 650.0, 180.0, &[6]),
    ]
}

// ---------- many tries ----------

#[derive(Clone, PartialEq, Debug)]
pub struct Try {
    pub given: Names,
    pub results: Vec<(String, f64)>,
}
fn dice(seed: &mut u64) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % 1_000_000) as f64 / 1_000_000.0
}
/// Tries a script with many inputs on copies of the project. `goal`: a result to make as
/// small (false) or as large (true) as can be, else the tries are spread evenly.
pub fn study(doc: &Doc, level: Id, text: &str, tries: usize, goal: Option<(&str, bool)>, seconds: f64) -> Result<Vec<Try>, String> {
    let ins: Vec<Input> = inputs(text).into_iter().filter(|i| i.to > i.from).collect();
    if ins.is_empty() {
        return Err("This script has no input with a range. Write one like: input Width = 6000 from 3000 to 9000 step 500".into());
    }
    let start = std::time::Instant::now();
    let snap = |i: &Input, x: f64| {
        let x = if i.step > 0.0 { i.from + ((x - i.from) / i.step).round() * i.step } else { x };
        x.clamp(i.from, i.to)
    };
    let mut out: Vec<Try> = vec![];
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut seed = 0x9E37_79B9_7F4A_7C15;
    let score = |t: &Try| goal.and_then(|(g, up)| t.results.iter().find(|r| r.0 == g).map(|r| if up { -r.1 } else { r.1 })).unwrap_or(f64::MAX);
    // the stops of each input when every combination fits in the number of tries
    let stops: Vec<usize> = ins.iter().map(|i| if i.step > 0.0 { ((i.to - i.from) / i.step + 1.0 + 1e-9) as usize } else { usize::MAX }).collect();
    let all = stops.iter().try_fold(1usize, |a, b| a.checked_mul(*b)).filter(|n| *n <= tries);
    let mut k = 0;
    let mut misses = 0;
    while out.len() < tries && misses < 200 && start.elapsed().as_secs_f64() < seconds {
        let given: Names = if let Some(n) = all {
            if k >= n {
                break;
            }
            let mut r = k;
            ins.iter().zip(&stops).map(|(i, s)| { let x = i.from + i.step * (r % s) as f64; r /= s; (i.name.clone(), x) }).collect()
        } else if goal.is_some() && out.len() > tries / 3 {
            // near one of the best so far
            let mut best: Vec<&Try> = out.iter().collect();
            best.sort_by(|a, b| score(a).total_cmp(&score(b)));
            let from = best[(dice(&mut seed) * 4.0) as usize % best.len()].given.clone();
            let reach = 0.35 * (1.0 - out.len() as f64 / tries as f64) + 0.05;
            ins.iter().map(|i| (i.name.clone(), snap(i, from[&i.name] + (dice(&mut seed) - 0.5) * 2.0 * reach.max(i.step * 1.2 / (i.to - i.from)) * (i.to - i.from)))).collect()
        } else {
            // spread evenly: each input goes by its own odd step through its range
            let odd = [0.754_877_666, 0.569_840_291, 0.430_159_709, 0.324_717_957, 0.245_122_334, 0.185_037_5];
            ins.iter().enumerate().map(|(j, i)| (i.name.clone(), snap(i, i.from + (i.to - i.from) * ((k + 1) as f64 * odd[j % 6]).fract()))).collect()
        };
        k += 1;
        if !seen.insert(format!("{:?}", given)) {
            misses += 1;
            continue;
        }
        let mut d = doc.clone();
        let r = run(&mut d, level, &[], text, &given)?;
        if r.results.is_empty() {
            return Err("This script has no result to compare. Write one like: result Area = Floors Area".into());
        }
        out.push(Try { given, results: r.results });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn go(text: &str) -> (Doc, Result<Ran, String>) {
        let mut d = Doc::new(UnitSys::Metric);
        let l = d.levels[0].id;
        let r = run(&mut d, l, &[], text, &Names::new());
        (d, r)
    }
    #[test]
    fn examples_run_and_make_what_they_say() {
        for (name, text) in EXAMPLES {
            let (d, r) = go(text);
            let r = r.unwrap_or_else(|e| panic!("{name}: {e}"));
            println!("{name}: {:?} {:?}", r.said, r.results);
            crate::render::all_faces(&d);
            match *name {
                "Column grid" => assert!(d.elems.iter().filter(|e| e.kind == Kind::StructColumn).count() == 12 && r.results[0].1 == 216.0),
                "Simple tower" => assert!(d.elems.iter().filter(|e| e.kind == Kind::Floor).count() == 8 && d.levels.len() >= 8),
                "Row of rooms" => {
                    let a: Vec<f64> = d.elems.iter().filter(|e| e.kind == Kind::Room).map(|e| d.area(e) * 0.0929).collect();
                    assert!(a.len() == 4 && a.iter().all(|a| *a > 13.0 && *a < 16.0), "{:?}", a);
                    assert!(d.elems.iter().filter(|e| e.kind == Kind::Door).count() == 4 && d.elems.iter().filter(|e| e.kind == Kind::Window).count() == 4);
                }
                _ => {}
            }
        }
    }
    #[test]
    fn scripts_choose_change_and_stop_at_mistakes() {
        let (d, r) = go("wall 0,0,5000,0\nwall 0,1000,9000,1000\nselect Walls where Length > 6000\nset Comments = \"L {Length:0}\"\nset Width = Width * 2\ncopy 0, 3000\nlet n = Walls Count\nif n = 3\nsay three {n}\nelse\nsay no\nend\nselect Walls where Type contains \"nothing\"\ndelete");
        let r = r.unwrap();
        assert_eq!(r.said, ["three 3"]);
        let c: Vec<&Element> = d.elems.iter().filter(|e| e.comments == "L 9000").collect();
        assert!(c.len() == 2 && (c[1].pts[0].y - c[0].pts[0].y - mm(3000.0)).abs() < 1e-6);
        assert!(go("wall 1, 2").1.unwrap_err().starts_with("Line 1"));
        assert!(go("\nfly 1").1.unwrap_err().contains("Line 2"));
        assert!(go("repeat i from 1 to 2").1.unwrap_err().contains("end"));
        assert!(go("repeat i from 1 to 1e9\nlet a = i\nend").1.is_err());
        assert!(go("repeat i from 1 to 9\nend").1.is_ok());
    }
    #[test]
    fn boxes_pass_values_along() {
        let mut d = Doc::new(UnitSys::Metric);
        let l = d.levels[0].id;
        d.kit.nodes = example_boxes();
        let r = run_boxes(&mut d, l, &[]);
        assert_eq!(r[6], Ok(Val::Nums(vec![10.0])), "{:?}", r);
        if let Ok(f) = std::env::var("BIMCRAFT_WRITE") {
            let mut d = d.clone();
            d.kit.scripts = EXAMPLES.iter().map(|e| (e.0.to_string(), e.1.to_string())).collect();
            run(&mut d, l, &[], EXAMPLES[1].1, &Names::new()).unwrap();
            std::fs::write(std::path::Path::new(&f).join("nodes.bimcraft"), serde_json::to_string(&d).unwrap()).unwrap();
        }
        d.kit.nodes = vec![Node { what: "Formula".into(), text: "a".into(), from: vec![1], ..Default::default() }, Node { what: "Elements".into(), text: "Structural Columns".into(), ..Default::default() }, Node { what: "Value Of".into(), text: "Type".into(), from: vec![2], ..Default::default() }];
        let r = run_boxes(&mut d, l, &[]);
        assert!(r[0].is_err() && matches!(&r[2], Ok(Val::Words(w)) if w.len() == 10), "{:?}", r);
        // every box can stand alone without harm
        for b in BOXES {
            d.kit.nodes = vec![Node { what: b.0.into(), text: b.2.into(), ..Default::default() }];
            run_boxes(&mut d, l, &[]);
        }
    }
    #[test]
    fn a_study_finds_the_best_inputs() {
        let d = Doc::new(UnitSys::Metric);
        let l = d.levels[0].id;
        let text = "input A = 5 from 0 to 100\ninput B = 5 from 0 to 100\nresult Off = abs(A - 30) + abs(B - 70)";
        let t = study(&d, l, text, 150, Some(("Off", false)), 20.0).unwrap();
        let best = t.iter().map(|t| t.results[0].1).fold(f64::MAX, f64::min);
        assert!(t.len() == 150 && best < 6.0, "{}", best);
        // few combinations: each once
        let t = study(&d, l, "input A = 1 from 1 to 4 step 1\ninput B = 1 from 0 to 1 step 0.5\nresult S = A * B", 100, None, 20.0).unwrap();
        assert_eq!(t.len(), 12);
        assert!(study(&d, l, "result S = 1", 10, None, 5.0).is_err());
    }
}
