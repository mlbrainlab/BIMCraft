//! Working on one project with several people through a shared folder: a central copy that
//! everyone's changes are brought together in, its history, requests between people, and
//! watching what another project does with the levels, grids and walls taken from it.

use crate::app::*;
use crate::geom::*;
use crate::kit::*;
use crate::links::read_project;
use crate::model::*;
use crate::panels::Report;
use crate::units::*;
use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Every copy of a shared project numbers its new elements from a range of its own, so two
/// people never give the same number to different things.
const RANGE: u64 = 1_000_000_000;
/// How many earlier states of the central project are kept (and those somebody still works from).
const KEPT: usize = 40;

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: String,
    pub slot: u64,
    pub rev: usize,
    pub seen: String,
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub rev: usize,
    pub time: String,
    pub user: String,
    pub note: String,
    pub ids: Vec<Id>,
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Request {
    pub from: String,
    pub to: String,
    pub workset: String,
    pub state: String,
}
/// What the shared folder knows about the team.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Team {
    pub rev: usize,
    pub slots: u64,
    pub people: Vec<Person>,
    pub history: Vec<Entry>,
    pub requests: Vec<Request>,
}
/// Something copied from another project and watched for changes.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Watched {
    /// the other project's file, and how far it is moved here
    pub path: String,
    pub by: P2,
    pub kind: String,
    pub mine: Id,
    pub theirs: Id,
    pub mine_was: String,
    pub theirs_was: String,
}
#[derive(Default)]
pub struct TeamState {
    pub note: String,
    pub free: bool,
    pub kinds: [bool; 5],
    pub link: usize,
    pub diffs: Vec<Diff>,
    pub looked: bool,
}
#[derive(Clone)]
pub struct Diff {
    pub at: usize,
    pub what: String,
    pub found: String,
    /// 0 moved there, 1 gone there, 2 changed here, 3 gone here
    pub case: u8,
}

// ---------- bringing changes together ----------

/// The names the items of a list go by, when every item has one of its own.
fn keys(list: &[Value]) -> Option<Vec<String>> {
    let by = |deep: usize| -> Option<Vec<String>> {
        let mut seen = HashSet::new();
        let mut out = vec![];
        for v in list {
            let k = match v {
                Value::Object(o) => match (o.get("id"), o.get("name")) {
                    (Some(Value::Number(n)), _) => n.to_string(),
                    (_, Some(Value::String(s))) => format!("{} {}", o.get("kind").map(|k| k.to_string()).unwrap_or_default(), s),
                    _ => return None,
                },
                Value::Array(a) => match (a.first(), a.get(1)) {
                    (Some(Value::String(s)), _) if deep == 0 => s.clone(),
                    (Some(Value::String(s)), Some(Value::String(t))) => format!("{}|{}", s, t),
                    _ => return None,
                },
                _ => return None,
            };
            if !seen.insert(k.clone()) {
                return None;
            }
            out.push(k);
        }
        Some(out)
    };
    by(0).or_else(|| by(1))
}
/// Two changed copies of one thing, and what both came from, made into one. Where both
/// changed the same value, mine stays and its name goes on the list.
fn merge(b: Option<&Value>, m: Option<&Value>, t: Option<&Value>, at: &str, clash: &mut Vec<String>) -> Option<Value> {
    if m == t || t == b {
        return m.cloned();
    }
    if m == b {
        return t.cloned();
    }
    match (m, t) {
        (Some(Value::Object(mo)), Some(Value::Object(to))) => {
            let bo = b.and_then(|b| b.as_object());
            let mut out = serde_json::Map::new();
            for k in mo.keys().chain(to.keys().filter(|k| !mo.contains_key(*k))) {
                if let Some(v) = merge(bo.and_then(|b| b.get(k)), mo.get(k), to.get(k), &format!("{}/{}", at, k), clash) {
                    out.insert(k.clone(), v);
                }
            }
            return Some(Value::Object(out));
        }
        (Some(Value::Array(ma)), Some(Value::Array(ta))) => {
            let empty = vec![];
            let ba = b.and_then(|b| b.as_array()).unwrap_or(&empty);
            if let (Some(bk), Some(mk), Some(tk)) = (keys(ba), keys(ma), keys(ta)) {
                let find = |ks: &[String], l: &'_ [Value], k: &str| -> Option<Value> { ks.iter().position(|x| x == k).map(|i| l[i].clone()) };
                let mut out = vec![];
                for k in tk.iter().chain(mk.iter().filter(|k| !tk.contains(k))) {
                    let (x, y, z) = (find(&bk, ba, k), find(&mk, ma, k), find(&tk, ta, k));
                    out.extend(merge(x.as_ref(), y.as_ref(), z.as_ref(), &format!("{}/{}", at, k), clash));
                }
                return Some(Value::Array(out));
            }
        }
        _ => {}
    }
    clash.push(at.to_string());
    // something taken away on one side and changed on the other stays
    m.or(t).cloned()
}
#[derive(Default, Debug)]
pub struct Merged {
    /// elements I changed, elements others changed
    pub mine: Vec<Id>,
    pub theirs: Vec<Id>,
    pub clashes: Vec<String>,
}
/// Brings my changes and everybody else's since a common state into one project.
pub fn merge_docs(base: &Doc, mine: &Doc, theirs: &Doc) -> Result<(Doc, Merged), String> {
    let mut r = Merged::default();
    let by = |d: &'_ Doc| -> HashMap<Id, usize> { d.elems.iter().enumerate().map(|(i, e)| (e.id, i)).collect() };
    let (bi, ti, mi) = (by(base), by(theirs), by(mine));
    let mut elems = vec![];
    for m in &mine.elems {
        let b = bi.get(&m.id).map(|i| &base.elems[*i]);
        let t = ti.get(&m.id).map(|i| &theirs.elems[*i]);
        let (me, they) = (b != Some(m), b != t);
        if me {
            r.mine.push(m.id);
        }
        if they {
            r.theirs.push(m.id);
        }
        match (me, they, t) {
            (_, false, _) => elems.push(m.clone()),
            (false, true, None) => {}
            (false, true, Some(t)) => elems.push(t.clone()),
            (true, true, None) => {
                r.clashes.push(format!("{} {} was deleted by someone else but changed by you: it stays", m.kind.label(), m.id));
                elems.push(m.clone());
            }
            (true, true, Some(t)) => {
                let v = |e: &Element| serde_json::to_value(e).map_err(|e| e.to_string());
                let mut c = vec![];
                let b = match b {
                    Some(b) => Some(v(b)?),
                    None => None,
                };
                let x = merge(b.as_ref(), Some(&v(m)?), Some(&v(t)?), "", &mut c).unwrap_or_default();
                if !c.is_empty() {
                    r.clashes.push(format!("{} {}: both changed {}; yours stays", m.kind.label(), m.id, c.iter().map(|s| s.trim_start_matches('/')).collect::<Vec<_>>().join(", ")));
                }
                elems.push(serde_json::from_value(x).map_err(|e| e.to_string())?);
            }
        }
    }
    for t in theirs.elems.iter().filter(|t| !mi.contains_key(&t.id)) {
        match bi.get(&t.id).map(|i| &base.elems[*i]) {
            None => {
                r.theirs.push(t.id);
                elems.push(t.clone());
            }
            Some(b) if b != t => {
                r.mine.push(t.id);
                r.theirs.push(t.id);
                r.clashes.push(format!("{} {} was deleted by you but changed by someone else: it stays", t.kind.label(), t.id));
                elems.push(t.clone());
            }
            Some(_) => r.mine.push(t.id),
        }
    }
    r.theirs.extend(base.elems.iter().filter(|b| mi.contains_key(&b.id) && !ti.contains_key(&b.id)).map(|b| b.id));
    r.theirs.sort();
    r.theirs.dedup();
    // everything that is not an element, value by value
    let light = |d: &Doc| -> Result<Value, String> {
        let d = Doc { elems: vec![], shapes: Default::default(), pictures: vec![], kit: DocKit { clouds: vec![], family_shapes: Default::default(), rev: 0, slot: 0, ..d.kit.clone() }, next_id: 0, ..d.clone() };
        serde_json::to_value(&d).map_err(|e| e.to_string())
    };
    let mut c = vec![];
    let v = merge(Some(&light(base)?), Some(&light(mine)?), Some(&light(theirs)?), "", &mut c).unwrap_or_default();
    r.clashes.extend(c.iter().map(|s| format!("Both changed {}; yours stays", s.trim_start_matches('/').replace('/', ", "))));
    let mut d: Doc = serde_json::from_value(v).map_err(|e| e.to_string())?;
    // in everybody else's order, what is new here at the end
    elems.sort_by_key(|e: &Element| ti.get(&e.id).copied().unwrap_or(usize::MAX));
    d.elems = elems;
    d.levels.sort_by(|a, b| a.elev.total_cmp(&b.elev));
    d.shapes = mine.shapes.clone();
    d.kit.family_shapes = mine.kit.family_shapes.clone();
    if theirs.kit.family_shapes != mine.kit.family_shapes {
        let s = std::sync::Arc::make_mut(&mut d.kit.family_shapes.0);
        for (k, v) in theirs.kit.family_shapes.0.iter() {
            s.entry(*k).or_insert_with(|| v.clone());
        }
    }
    if theirs.shapes != mine.shapes {
        let s = std::sync::Arc::make_mut(&mut d.shapes.0);
        for (k, v) in theirs.shapes.0.iter() {
            s.entry(*k).or_insert_with(|| v.clone());
        }
    }
    let used: HashSet<Id> = d.elems.iter().flat_map(|e| e.host.into_iter().chain(e.host_pic())).chain(d.kit.gallery.iter().copied()).collect();
    let keep = |id: Id, there: bool, here: bool, before: bool| (there && here) || used.contains(&id) || ((there || here) && !before);
    let has = |d: &Doc, id: Id| d.pictures.iter().any(|p| p.id == id);
    d.pictures = theirs.pictures.iter().chain(mine.pictures.iter().filter(|p| !has(theirs, p.id))).filter(|p| keep(p.id, has(theirs, p.id), has(mine, p.id), has(base, p.id))).cloned().collect();
    // (names given to pictures here)
    for p in &mut d.pictures {
        if let Some(m) = mine.pictures.iter().find(|m| m.id == p.id && base.pictures.iter().any(|b| b.id == m.id && b.name != m.name)) {
            p.name = m.name.clone();
        }
    }
    d.kit.clouds = theirs.kit.clouds.iter().chain(mine.kit.clouds.iter().filter(|m| !theirs.kit.clouds.iter().any(|p| m.id == p.id))).filter(|c| used.contains(&c.id)).cloned().collect();
    (d.next_id, d.kit.rev, d.kit.slot) = (mine.next_id, mine.kit.rev, mine.kit.slot);
    Ok((d, r))
}

// ---------- the shared folder ----------

pub(crate) fn folder(central: &Path) -> PathBuf {
    central.with_file_name(format!("{} team", central.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()))
}
fn version(central: &Path, rev: usize) -> PathBuf {
    folder(central).join("versions").join(format!("{:05}.bimcraft", rev))
}
/// Holds the folder while one copy writes to it.
struct Lock(PathBuf);
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
fn lock(central: &Path) -> Result<Lock, String> {
    if crate::buttons::quiet() {
        return Err("Only the person can share and synchronize.".into());
    }
    let p = folder(central).join("lock");
    for _ in 0..2 {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(_) => return Ok(Lock(p)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                // one left behind by a program that stopped half way
                let old = std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs() > 120).unwrap_or(false);
                if !old {
                    return Err("Someone else is synchronizing right now. Try again in a moment.".into());
                }
                let _ = std::fs::remove_file(&p);
            }
            Err(e) => return Err(format!("The shared folder cannot be written to: {}", e)),
        }
    }
    Err("The shared folder is busy.".into())
}
/// Writes beside the file first, so a stop half way never leaves half a file.
fn put(path: &Path, text: &str) -> Result<(), String> {
    crate::files_out::write_beside(path, text.as_ref()).and_then(|t| std::fs::rename(&t, path)).map_err(|e| format!("Could not write {}: {}", path.display(), e))
}
pub fn team_of(central: &Path) -> Result<Team, String> {
    let s = std::fs::read_to_string(folder(central).join("team.json")).map_err(|e| format!("The team's folder beside the central project cannot be read: {}", e))?;
    let t: Team = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    // (a list damaged or written by hand could ask for endless work or numbers past the end)
    if t.rev > 1_000_000 || t.slots > 1_000_000 {
        return Err("The team's list beside the central project holds numbers far too large: it is damaged. Repair the Central Project can mend it.".into());
    }
    Ok(t)
}
fn put_team(central: &Path, t: &Team) -> Result<(), String> {
    put(&folder(central).join("team.json"), &serde_json::to_string(t).map_err(|e| e.to_string())?)
}
fn now() -> String {
    crate::files_out::now_text().replace('T', " ")
}
impl Team {
    fn saw(&mut self, name: &str, slot: u64, rev: usize) {
        let seen = now();
        match self.people.iter_mut().find(|p| p.slot == slot) {
            Some(p) => (p.name, p.rev, p.seen) = (name.into(), rev, seen),
            None => self.people.push(Person { name: name.into(), slot, rev, seen }),
        }
    }
}
impl Doc {
    /// Makes this project the first state of a new central one.
    pub fn share(&mut self, central: &Path, user: &str) -> Result<(), String> {
        std::fs::create_dir_all(folder(central).join("versions")).map_err(|e| e.to_string())?;
        let _l = lock(central)?;
        (self.kit.central, self.kit.rev, self.kit.slot) = (central.display().to_string(), 1, 0);
        let text = serde_json::to_string(self).map_err(|e| e.to_string())?;
        put(&version(central, 1), &text)?;
        put(central, &text)?;
        let mut t = Team { rev: 1, slots: 1, ..Default::default() };
        t.saw(user, 0, 1);
        t.history.push(Entry { rev: 1, time: now(), user: user.into(), note: "Shared the project".into(), ids: vec![] });
        put_team(central, &t)
    }
    /// A copy of the central project for one more person (or computer) to work in.
    pub fn join(central: &Path, user: &str) -> Result<Doc, String> {
        let _l = lock(central)?;
        let mut t = team_of(central)?;
        let mut d = read_project(central)?;
        let slot = t.slots.max(1);
        t.slots = slot + 1;
        t.saw(user, slot, t.rev);
        put_team(central, &t)?;
        (d.kit.central, d.kit.rev, d.kit.slot, d.next_id) = (central.display().to_string(), t.rev, slot, slot * RANGE + 1);
        Ok(d)
    }
    /// Takes in what others did; with `write` also hands over what was done here.
    pub fn sync_with(&mut self, user: &str, note: &str, write: bool) -> Result<Merged, String> {
        if self.kit.central.is_empty() {
            return Err("This project is not shared yet. Use Collaborate on the Collaborate tab first.".into());
        }
        let central = PathBuf::from(&self.kit.central);
        let _l = lock(&central)?;
        let mut t = team_of(&central)?;
        let theirs = read_project(&central).map_err(|e| format!("The central project cannot be read ({}). Repair Central Model can mend it.", e))?;
        // a cloud drive carries the files one by one: the project may be here before the
        // team's list is, or the other way round
        if theirs.kit.rev != t.rev {
            return Err("The shared folder is not up to date yet: your drive's program is still carrying files. Try again in a moment.".into());
        }
        let base = if self.kit.rev == t.rev { theirs.clone() } else { read_project(&version(&central, self.kit.rev)).map_err(|_| "The state this copy started from is no longer kept. Join the shared project again and copy your work over.".to_string())? };
        let (mut d, r) = merge_docs(&base, self, &theirs)?;
        d.kit.central = self.kit.central.clone();
        d.kit.rev = t.rev;
        let same = |a: &Doc, b: &Doc| {
            let plain = |d: &Doc| Doc { next_id: 0, kit: DocKit { rev: 0, slot: 0, central: String::new(), ..d.kit.clone() }, ..d.clone() };
            plain(a) == plain(b)
        };
        if write && !same(&d, &theirs) {
            t.rev += 1;
            d.kit.rev = t.rev;
            let text = serde_json::to_string(&d).map_err(|e| e.to_string())?;
            put(&version(&central, t.rev), &text)?;
            put(&central, &text)?;
            t.history.push(Entry { rev: t.rev, time: now(), user: user.into(), note: note.into(), ids: r.mine.clone() });
        }
        t.saw(user, d.kit.slot, t.rev);
        put_team(&central, &t)?;
        // old states nobody works from any more
        for old in t.rev.saturating_sub(KEPT + 100).max(1)..t.rev.saturating_sub(KEPT) {
            if !t.people.iter().any(|p| p.rev == old) {
                let _ = std::fs::remove_file(version(&central, old));
            }
        }
        *self = d;
        Ok(r)
    }
    /// Puts right what would not hold together; says what was done.
    pub fn mend(&mut self) -> Vec<String> {
        let mut out = vec![];
        if self.levels.is_empty() {
            self.add_level("Level 1", 0.0, true);
            out.push("Added a level: there was none.".into());
        }
        let most = self.elems.iter().map(|e| e.id).chain(self.views.iter().map(|v| v.id)).chain(self.levels.iter().map(|l| l.id)).chain(self.grids.iter().map(|g| g.id)).chain(self.pictures.iter().map(|p| p.id)).max().unwrap_or(0);
        if self.kit.slot == 0 && self.next_id <= most && most < RANGE {
            self.next_id = most + 1;
            out.push("New elements would have had numbers already in use.".into());
        }
        let mut seen = HashSet::new();
        let twice: Vec<usize> = self.elems.iter().enumerate().filter(|(_, e)| !seen.insert(e.id)).map(|(i, _)| i).collect();
        for i in &twice {
            self.elems[*i].id = self.new_id();
        }
        if !twice.is_empty() {
            out.push(format!("Gave {} element(s) a number of their own.", twice.len()));
        }
        let first = self.levels[0].id;
        let levels: HashSet<Id> = self.levels.iter().map(|l| l.id).collect();
        let views: HashSet<Id> = self.views.iter().map(|v| v.id).collect();
        let shapes: HashSet<u64> = self.shapes.0.keys().copied().collect();
        let (mut a, mut b) = (0, 0);
        for e in self.elems.iter_mut().filter(|e| !e.kind.is_anno()) {
            if !levels.contains(&e.level) {
                e.level = first;
                a += 1;
            }
            if e.top.map(|t| !levels.contains(&t)).unwrap_or(false) {
                e.top = None;
                a += 1;
            }
            if e.shape.as_ref().map(|s| !s.family && !shapes.contains(&s.def)).unwrap_or(false) {
                e.shape = None;
                b += 1;
            }
        }
        if a > 0 {
            out.push(format!("Moved {} level reference(s) to levels that exist.", a));
        }
        if b > 0 {
            out.push(format!("{} element(s) had lost their shape and are drawn from their sizes.", b));
        }
        let n = self.elems.len();
        self.elems.retain(|e| !e.kind.is_anno() || e.view.map(|v| views.contains(&v)).unwrap_or(true));
        if self.elems.len() < n {
            out.push(format!("Took out {} note(s) of views that are gone.", n - self.elems.len()));
        }
        let n: usize = self.views.iter().map(|v| v.placed.len()).sum();
        self.views.iter_mut().for_each(|v| v.placed.retain(|p| views.contains(&p.view)));
        if self.views.iter().map(|v| v.placed.len()).sum::<usize>() < n {
            out.push("Took views that are gone off their sheets.".into());
        }
        let lost: Vec<(Kind, String, f64, f64, f64)> = self.elems.iter().filter(|e| !e.ty.is_empty() && !e.linked && e.shape.is_none() && self.find_type(e.kind, &e.ty).is_none()).map(|e| (e.kind, e.ty.clone(), e.w, e.h, e.d)).collect();
        let mut k = 0;
        for (kind, name, w, h, d) in lost {
            if self.types_of(kind).is_empty() || self.find_type(kind, &name).is_some() {
                continue;
            }
            self.types.push(ElemType { kind, name, w, h, d, material: String::new() });
            k += 1;
        }
        if k > 0 {
            out.push(format!("Wrote down {} type(s) that elements use but the project did not list.", k));
        }
        out
    }
    /// Elements whose host is gone.
    pub fn orphans(&self) -> Vec<Id> {
        let all: HashSet<Id> = self.elems.iter().map(|e| e.id).chain(self.grids.iter().map(|g| g.id)).chain(self.levels.iter().map(|l| l.id)).chain(self.views.iter().map(|v| v.id)).collect();
        self.elems.iter().filter(|e| e.kind != Kind::Image && e.host.map(|h| !all.contains(&h)).unwrap_or(e.kind.geo() == Geo::Hosted)).map(|e| e.id).collect()
    }
}

// ---------- watching another project ----------

const WATCH: [(&str, Option<Kind>); 5] = [("Levels", None), ("Grids", None), ("Walls", Some(Kind::Wall)), ("Columns", Some(Kind::Column)), ("Floors", Some(Kind::Floor))];
fn fits(i: usize, k: Kind) -> bool {
    WATCH[i].1 == Some(k) || (i == 3 && k == Kind::StructColumn)
}
fn looks(d: &Doc, kind: &str, id: Id) -> Option<String> {
    let p = |p: &P2| format!("{:.3} {:.3}", p.x, p.y);
    match kind {
        "Levels" => d.levels.iter().find(|l| l.id == id).map(|l| format!("{:.4}", l.elev)),
        "Grids" => d.grids.iter().find(|g| g.id == id).map(|g| format!("{} {}", p(&g.a), p(&g.b))),
        _ => d.get(id).map(|e| {
            let (a, b) = d.z_range(e);
            format!("{} | {} | {:.3} {:.3} | {:.3} {:.3}", e.ty, e.pts.iter().map(p).collect::<Vec<_>>().join(" "), a, b, e.w, e.rot)
        }),
    }
}
impl Doc {
    /// Copies things from another project and keeps an eye on both; gives how many.
    pub fn copy_watch(&mut self, path: &str, o: &Doc, by: P2, kinds: &[bool; 5]) -> usize {
        let known: HashSet<Id> = self.kit.watched.iter().filter(|w| w.path == path).map(|w| w.theirs).collect();
        let mut pairs: Vec<(usize, Id, Id)> = vec![];
        if kinds[0] {
            for l in o.levels.iter().filter(|l| !known.contains(&l.id)) {
                let here = self.levels.iter().find(|m| (m.elev - l.elev).abs() < 0.01).map(|m| m.id);
                let id = here.unwrap_or_else(|| self.add_level(&l.name, l.elev, true));
                pairs.push((0, id, l.id));
            }
        }
        if kinds[1] {
            for g in o.grids.iter().filter(|g| !known.contains(&g.id)) {
                let here = self.grids.iter().find(|m| m.name == g.name && m.a.dist(g.a + by) < 0.01 && m.b.dist(g.b + by) < 0.01).map(|m| m.id);
                let id = here.unwrap_or_else(|| {
                    let id = self.new_id();
                    let mut name = g.name.clone();
                    while self.grids.iter().any(|m| m.name == name) {
                        name = next_name(&name);
                    }
                    self.grids.push(Grid { id, name, file_id: 0, a: g.a + by, b: g.b + by, mid: g.mid.map(|m| m + by), words: vec![] });
                    id
                });
                pairs.push((1, id, g.id));
            }
        }
        for i in 2..5 {
            if kinds[i] {
                let want = |e: &Element| fits(i, e.kind) && !e.linked && e.host.is_none() && !known.contains(&e.id);
                let from: Vec<Id> = o.elems.iter().filter(|e| want(e)).map(|e| e.id).collect();
                let to = self.merge_elements(o, &want);
                self.bring_families(o, Some(&to));
                self.shift(&to, by);
                pairs.extend(to.into_iter().zip(from).map(|(m, t)| (i, m, t)));
            }
        }
        let n = pairs.len();
        for (i, mine, theirs) in pairs {
            let kind = WATCH[i].0;
            let w = Watched { path: path.into(), by, kind: kind.into(), mine, theirs, mine_was: looks(self, kind, mine).unwrap_or_default(), theirs_was: looks(o, kind, theirs).unwrap_or_default() };
            self.kit.watched.push(w);
        }
        n
    }
    pub fn differences(&self, read: &mut dyn FnMut(&str) -> Option<Doc>) -> Vec<Diff> {
        let mut docs: BTreeMap<String, Option<Doc>> = BTreeMap::new();
        let mut out = vec![];
        for (at, w) in self.kit.watched.iter().enumerate() {
            let o = docs.entry(w.path.clone()).or_insert_with(|| read(&w.path));
            let Some(o) = o else { continue };
            let what = format!("{} {}", w.kind.trim_end_matches('s'), match w.kind.as_str() {
                "Levels" => o.level_name(w.theirs),
                "Grids" => o.grids.iter().find(|g| g.id == w.theirs).map(|g| g.name.clone()).unwrap_or_default(),
                _ => o.get(w.theirs).or(self.get(w.mine)).map(|e| format!("{} {}", e.ty, e.mark)).unwrap_or_default(),
            });
            let mut add = |case: u8, found: &str| out.push(Diff { at, what: what.trim().to_string(), found: found.into(), case });
            match looks(o, &w.kind, w.theirs) {
                None => add(1, "was deleted in the other project"),
                Some(s) if s != w.theirs_was => add(0, "was changed in the other project"),
                _ => {}
            }
            match looks(self, &w.kind, w.mine) {
                None => add(3, "was deleted here"),
                Some(s) if s != w.mine_was => add(2, "was changed here"),
                _ => {}
            }
        }
        out
    }
    /// Makes the watched thing here like the one in the other project.
    pub fn follow(&mut self, at: usize, o: &Doc) -> bool {
        let Some(w) = self.kit.watched.get(at).cloned() else { return false };
        match w.kind.as_str() {
            "Levels" => {
                let (Some(t), Some(m)) = (o.levels.iter().find(|l| l.id == w.theirs), self.levels.iter_mut().find(|l| l.id == w.mine)) else { return false };
                m.elev = t.elev;
                self.levels.sort_by(|a, b| a.elev.total_cmp(&b.elev));
            }
            "Grids" => {
                let (Some(t), Some(m)) = (o.grids.iter().find(|l| l.id == w.theirs), self.grids.iter_mut().find(|l| l.id == w.mine)) else { return false };
                (m.a, m.b) = (t.a + w.by, t.b + w.by);
            }
            _ => {
                if o.get(w.theirs).is_none() || self.get(w.mine).is_none() {
                    return false;
                }
                let new = self.merge_elements(o, &|e| e.id == w.theirs);
                self.bring_families(o, Some(&new));
                self.shift(&new, w.by);
                let Some(i) = self.elems.iter().position(|e| Some(&e.id) == new.first()) else { return false };
                let t = self.elems.remove(i);
                let m = self.get_mut(w.mine).unwrap();
                *m = Element { id: m.id, mark: std::mem::take(&mut m.mark), comments: std::mem::take(&mut m.comments), group: m.group, props: std::mem::take(&mut m.props), ..t };
            }
        }
        self.settle(at, o);
        true
    }
    /// Takes the present state on both sides as the right one.
    pub fn settle(&mut self, at: usize, o: &Doc) {
        let Some(w) = self.kit.watched.get(at).cloned() else { return };
        let (a, b) = (looks(self, &w.kind, w.mine), looks(o, &w.kind, w.theirs));
        match (a, b) {
            (Some(a), Some(b)) => {
                let w = &mut self.kit.watched[at];
                (w.mine_was, w.theirs_was) = (a, b);
            }
            // one of the two is gone: there is nothing left to watch
            _ => self.kit.watched[at].path.clear(),
        }
    }
}

// ---------- a page anyone can open ----------

/// The model in 3D as a web page that needs nothing else.
pub fn viewer_page(doc: &Doc, title: &str) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let k = 0.3048;
    let mut names: Vec<String> = vec![];
    let mut at: HashMap<Id, usize> = HashMap::new();
    let mut faces = String::new();
    for f in crate::render::all_faces(doc) {
        if f.pts.len() < 3 {
            continue;
        }
        let i = *at.entry(f.id).or_insert_with(|| {
            let e = doc.get(f.id);
            names.push(e.map(|e| format!("{}: {} {} ({})", e.kind.label(), e.ty, e.mark, doc.value_of(e, "Level"))).unwrap_or_default());
            names.len() - 1
        });
        if !faces.is_empty() {
            faces.push(',');
        }
        faces += &format!("[{},{},{},{},{}", i, f.color[0], f.color[1], f.color[2], f.alpha);
        for p in &f.pts {
            faces += &format!(",{:.3},{:.3},{:.3}", p[0] * k, p[1] * k, p[2] * k);
        }
        faces.push(']');
    }
    // (an @ in what is put in could make a mark of its own: they are written another way)
    let names = serde_json::to_string(&names).unwrap_or("[]".into()).replace("</", "<\\/").replace('@', "\\u0040");
    PAGE.replace("@FACES@", &faces).replace("@NAMES@", &names).replace("@TITLE@", &esc(title).replace('@', "&#64;"))
}
const PAGE: &str = r##"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>@TITLE@</title>
<style>
html,body{margin:0;height:100%;font:14px system-ui,sans-serif;background:#eef1f4;color:#223}
canvas{position:absolute;inset:0;width:100%;height:100%;touch-action:none}
header{position:absolute;left:12px;top:12px;background:#fffd;padding:10px 14px;border-radius:8px;max-width:340px}
h1{font-size:16px;margin:0 0 6px}label{display:block;margin-top:6px}input{width:180px;vertical-align:middle}
#what{margin-top:8px;font-weight:600;min-height:1.2em}
</style></head><body>
<canvas id="c"></canvas>
<header><h1>@TITLE@</h1>Drag to turn, right-drag to move, wheel to come closer, click a thing to see what it is.
<label>Cut at height <input id="cut" type="range" min="0" max="1" step="0.005" value="1"></label>
<div id="what"></div></header>
<script>
const names=@NAMES@,faces=[@FACES@];
const cv=document.getElementById('c'),gl=cv.getContext('webgl',{antialias:true});
const lo=[1e9,1e9,1e9],hi=[-1e9,-1e9,-1e9];
const tris=[[],[]],lines=[],tri3=[];
for(const f of faces){
  const p=[];for(let i=5;i<f.length;i+=3){const q=[f[i],f[i+1],f[i+2]];p.push(q);for(let k=0;k<3;k++){lo[k]=Math.min(lo[k],q[k]);hi[k]=Math.max(hi[k],q[k]);}}
  let n=[0,0,0];for(let i=0;i<p.length;i++){const a=p[i],b=p[(i+1)%p.length];n[0]+=(a[1]-b[1])*(a[2]+b[2]);n[1]+=(a[2]-b[2])*(a[0]+b[0]);n[2]+=(a[0]-b[0])*(a[1]+b[1]);}
  const l=Math.hypot(...n)||1;n=n.map(x=>x/l);
  const s=0.62+0.38*Math.abs(n[0]*0.35+n[1]*-0.5+n[2]*0.8),c=[f[1]/255*s,f[2]/255*s,f[3]/255*s,f[4]/255];
  const out=tris[f[4]<255?1:0];
  for(const t of ears(p,n)){for(const q of t)out.push(...q,...c);tri3.push([f[0],...t]);}
  for(let i=0;i<p.length;i++)lines.push(...p[i],0.2,0.22,0.26,0.55,...p[(i+1)%p.length],0.2,0.22,0.26,0.55);
}
function ears(p,n){
  const ax=Math.abs(n[0])>Math.abs(n[1])&&Math.abs(n[0])>Math.abs(n[2])?0:Math.abs(n[1])>Math.abs(n[2])?1:2;
  const u=(ax+1)%3,v=(ax+2)%3,sg=n[ax]<0?-1:1,id=p.map((_,i)=>i),out=[];
  const cr=(a,b,c)=>sg*((p[b][u]-p[a][u])*(p[c][v]-p[a][v])-(p[b][v]-p[a][v])*(p[c][u]-p[a][u]));
  let guard=0;
  while(id.length>3&&guard++<5000){
    let done=false;
    for(let i=0;i<id.length;i++){
      const a=id[(i+id.length-1)%id.length],b=id[i],c=id[(i+1)%id.length];
      if(cr(a,b,c)<=1e-9)continue;
      if(id.some(q=>q!==a&&q!==b&&q!==c&&cr(a,b,q)>1e-9&&cr(b,c,q)>1e-9&&cr(c,a,q)>1e-9))continue;
      out.push([p[a],p[b],p[c]]);id.splice(i,1);done=true;break;
    }
    if(!done)id.splice(0,1);
  }
  if(id.length===3)out.push([p[id[0]],p[id[1]],p[id[2]]]);
  return out;
}
const sh=(t,s)=>{const x=gl.createShader(t);gl.shaderSource(x,s);gl.compileShader(x);return x;};
const pr=gl.createProgram();
gl.attachShader(pr,sh(gl.VERTEX_SHADER,'attribute vec3 p;attribute vec4 c;uniform mat4 m;uniform float z;varying vec4 v;varying float h;void main(){gl_Position=m*vec4(p,1.);gl_Position.z-=z*gl_Position.w;v=c;h=p.z;}'));
gl.attachShader(pr,sh(gl.FRAGMENT_SHADER,'precision mediump float;varying vec4 v;varying float h;uniform float top;void main(){if(h>top)discard;gl_FragColor=v;}'));
gl.linkProgram(pr);gl.useProgram(pr);
const buf=a=>{const b=gl.createBuffer();gl.bindBuffer(gl.ARRAY_BUFFER,b);gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(a),gl.STATIC_DRAW);return[b,a.length/7];};
const B=[buf(tris[0]),buf(tris[1]),buf(lines)],P=gl.getAttribLocation(pr,'p'),C=gl.getAttribLocation(pr,'c');
gl.enableVertexAttribArray(P);gl.enableVertexAttribArray(C);
const mid=lo.map((x,i)=>(x+hi[i])/2),size=Math.hypot(hi[0]-lo[0],hi[1]-lo[1],hi[2]-lo[2])||10;
let turn=-0.8,tilt=0.5,far=size*1.5,aim=mid.slice(),top=1e9;
function eye(){const c=Math.cos(tilt);return[aim[0]+far*c*Math.cos(turn),aim[1]+far*c*Math.sin(turn),aim[2]+far*Math.sin(tilt)];}
const sub=(a,b)=>[a[0]-b[0],a[1]-b[1],a[2]-b[2]],dot=(a,b)=>a[0]*b[0]+a[1]*b[1]+a[2]*b[2],cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]],unit=a=>{const l=Math.hypot(...a)||1;return a.map(x=>x/l);};
function axes(){const e=eye(),f=unit(sub(aim,e)),r=unit(cross(f,[0,0,1])),u=cross(r,f);return{e,f,r,u};}
const open=Math.tan(0.4);
function draw(){
  const w=cv.width=cv.clientWidth*devicePixelRatio,h=cv.height=cv.clientHeight*devicePixelRatio;
  gl.viewport(0,0,w,h);gl.clearColor(0.933,0.945,0.957,1);gl.clear(16640);gl.enable(gl.DEPTH_TEST);gl.enable(gl.BLEND);gl.blendFunc(770,771);
  const{e,f,r,u}=axes(),n=far/200,z=far*4+size*4,y=1/open,x=y*h/w,a=(z+n)/(n-z),b=2*z*n/(n-z);
  const v=[r,u,f.map(q=>-q)],m=new Float32Array(16),s=[x,y,a];
  for(let i=0;i<3;i++){for(let k=0;k<3;k++)m[k*4+i]=v[i][k]*s[i];m[12+i]=-dot(v[i],e)*s[i];}
  m[14]+=b;for(let k=0;k<3;k++)m[k*4+3]=f[k];m[15]=-dot(f,e);
  gl.uniformMatrix4fv(gl.getUniformLocation(pr,'m'),false,m);gl.uniform1f(gl.getUniformLocation(pr,'top'),top);
  const put=(q,kind,off)=>{gl.uniform1f(gl.getUniformLocation(pr,'z'),off);gl.bindBuffer(gl.ARRAY_BUFFER,q[0]);gl.vertexAttribPointer(P,3,5126,false,28,0);gl.vertexAttribPointer(C,4,5126,false,28,12);gl.drawArrays(kind,0,q[1]);};
  put(B[0],4,0);put(B[2],1,0.0004);gl.depthMask(false);put(B[1],4,0);gl.depthMask(true);
}
let hold=null,moved=0;
cv.oncontextmenu=e=>e.preventDefault();
cv.onpointerdown=e=>{hold=[e.clientX,e.clientY,e.button];moved=0;cv.setPointerCapture(e.pointerId);};
cv.onpointermove=e=>{if(!hold)return;const dx=e.clientX-hold[0],dy=e.clientY-hold[1];moved+=Math.abs(dx)+Math.abs(dy);hold[0]=e.clientX;hold[1]=e.clientY;
  if(hold[2]===0&&!e.shiftKey){turn-=dx*0.006;tilt=Math.max(-1.5,Math.min(1.5,tilt+dy*0.006));}
  else{const{r,u}=axes(),k=2*far*open/cv.clientHeight;for(let i=0;i<3;i++)aim[i]+=(-r[i]*dx+u[i]*dy)*k;}draw();};
cv.onpointerup=e=>{if(hold&&moved<5&&hold[2]===0)pick(e);hold=null;};
cv.onwheel=e=>{e.preventDefault();far=Math.max(size/500,far*Math.exp(e.deltaY*0.001));draw();};
function pick(ev){const{e,f,r,u}=axes(),y=(1-2*ev.clientY/cv.clientHeight)*open,x=(2*ev.clientX/cv.clientWidth-1)*open*cv.clientWidth/cv.clientHeight;
  const d=unit(f.map((q,i)=>q+r[i]*x+u[i]*y));let best=1e18,hit=-1;
  for(const[i,a,b,c]of tri3){const g=sub(b,a),h=sub(c,a),p=cross(d,h),q=dot(g,p);if(Math.abs(q)<1e-12)continue;const s=sub(e,a),m=dot(s,p)/q;if(m<0||m>1)continue;const w=cross(s,g),n=dot(d,w)/q;if(n<0||m+n>1)continue;const t=dot(h,w)/q;if(t>1e-4&&t<best&&e[2]+d[2]*t<=top){best=t;hit=i;}}
  document.getElementById('what').textContent=hit<0?'':names[hit];}
document.getElementById('cut').oninput=e=>{const v=+e.target.value;top=v>=1?1e9:lo[2]+(hi[2]-lo[2])*v;draw();};
onresize=draw;draw();
</script></body></html>
"##;

// ---------- commands and windows ----------

impl App {
    pub fn team_cmd(&mut self, id: &str) -> bool {
        self.dlg = Dlg::Kit(match id {
            "worksharing" => "Collaborate",
            "sync" => "Synchronize with Central",
            "edit_requests" => "Editing Requests",
            "restore_backup" => "Restore Backup",
            "repair_central" => "Repair Central Model",
            "reconcile" => "Reconcile Hosting",
            "copy_monitor" => {
                for (i, (n, _)) in WATCH.iter().enumerate() {
                    self.kit.team.kinds[i] = self.doc.setting("Coordination Settings", n, 1).eq_ignore_ascii_case("yes");
                }
                "Copy/Monitor"
            }
            "coord_review" => {
                (self.kit.team.looked, self.kit.team.diffs) = (false, vec![]);
                "Coordination Review"
            }
            "shared_views" => "Shared Views",
            "reload_latest" => {
                self.team_sync("", false);
                return true;
            }
            "relinquish" => {
                let n = self.free_mine();
                if n > 0 && !self.doc.kit.central.is_empty() {
                    self.team_sync("Gave back worksets", true);
                }
                self.status = format!("Gave back {} workset(s).", n);
                return true;
            }
            "history" => {
                match self.history() {
                    Ok(r) => self.show_report(r),
                    Err(e) => self.status = e,
                }
                return true;
            }
            "ws_monitor" => {
                match self.monitor() {
                    Ok(r) => self.show_report(r),
                    Err(e) => self.status = e,
                }
                return true;
            }
            _ => return false,
        });
        true
    }
    fn free_mine(&mut self) -> usize {
        let me = self.kit.opts.user.clone();
        let mut t = self.doc.table("Worksets");
        let n = t.iter().filter(|r| r[1] == me).count();
        if n > 0 {
            self.push_undo();
            t.iter_mut().filter(|r| r[1] == me).for_each(|r| r[1].clear());
            self.doc.kit.tables.insert("Worksets".into(), t);
        }
        n
    }
    /// True when this computer has worked with that shared project or watched file: only then
    /// is it read or written (a project from someone else may name any place, even another
    /// computer's, which Windows would then reach out to with the person's sign-in).
    pub fn known_place(&self, p: &str) -> bool {
        self.kit.opts.known.iter().any(|k| k == p)
    }
    /// Remembers that the person works with that place.
    pub fn learn_place(&mut self, p: &str) {
        if !p.is_empty() && !self.known_place(p) {
            self.kit.opts.known.push(p.to_string());
            if self.shot.is_none() {
                self.kit.opts.save();
            }
        }
    }
    /// What marks this copy of a shared project as made on this computer (by Share or Join).
    fn copy_mark(&self) -> String {
        format!("copy {} {}", self.doc.kit.slot, self.doc.kit.central)
    }
    /// The shared project is known here, and so is this copy of it.
    pub fn own_copy(&self) -> bool {
        self.known_place(&self.doc.kit.central) && self.known_place(&self.copy_mark())
    }
    /// Remembers the shared project and this copy of it as the person's own.
    pub fn learn_copy(&mut self) {
        self.learn_place(&self.doc.kit.central.clone());
        self.learn_place(&self.copy_mark());
    }
    /// For a shared project this computer has not worked with, or a copy of one not made here:
    /// what it is, and a button to let it be used. True once it may be.
    pub fn ask_place(&mut self, ui: &mut egui::Ui) -> bool {
        let p = self.doc.kit.central.clone();
        if p.is_empty() || self.own_copy() {
            return true;
        }
        let red = crate::ui::pick(0xB43C28, 0xF58A78);
        if !self.known_place(&p) {
            ui.colored_label(red, format!("This project says it belongs to a shared project at {p}, which this computer has not worked with. It may have come from someone else. BIMCraft does not look there until you say so."));
        } else {
            ui.colored_label(red, "This copy of the shared project was not made on this computer (with Share or Join). It may have come from someone else: synchronizing would bring what it holds into the shared project.");
        }
        if ui.button("This Is My Copy of This Shared Project").clicked() {
            self.learn_copy();
            return true;
        }
        false
    }
    /// Synchronizes and says what happened. Earlier steps can no longer be undone afterwards:
    /// they would take other people's work back too.
    pub fn team_sync(&mut self, note: &str, write: bool) {
        // what comes from the others is not made here: it keeps the worksets and options it has
        self.ws_mark = None;
        let user = self.kit.opts.user.clone();
        let before = self.doc.kit.rev;
        if !self.own_copy() {
            self.status = "This copy of a shared project was not made on this computer: confirm it under Collaborate first.".into();
            return;
        }
        match self.doc.sync_with(&user, note, write) {
            Ok(r) => {
                self.last_edit = f64::INFINITY;
                self.undo.clear();
                self.redo.clear();
                let keep: Vec<Id> = self.sel.iter().copied().filter(|i| self.exists(*i)).collect();
                self.sel = keep;
                self.fix_views();
                self.pic_tex = Default::default();
                self.dirty = true;
                if self.path.is_some() {
                    self.save(false);
                }
                let foreign: BTreeSet<String> = {
                    let t = self.doc.table("Worksets");
                    let of = |w: &str| t.iter().find(|r| r[0] == w && !r[1].is_empty() && r[1] != user).map(|r| format!("{} ({})", r[0], r[1]));
                    r.mine.iter().filter_map(|i| self.doc.get(*i)).filter_map(|e| of(e.prop("Workset"))).collect()
                };
                self.status = format!("{}: {} element(s) of yours{}, {} from others.", if write { "Synchronized" } else { "Loaded the latest" }, r.mine.len(), if write { "" } else { " kept" }, r.theirs.len());
                let odd = crate::cloud::conflict_copies(Path::new(&self.doc.kit.central));
                if !r.clashes.is_empty() || !foreign.is_empty() || !odd.is_empty() {
                    let mut rep = Report::new("Synchronize: Please Check", &["Finding"]);
                    rep.note(self.status.clone());
                    rep.note(format!("The state before is kept in the history (revision {}).", before));
                    for c in r.clashes {
                        rep.row(&[c]);
                    }
                    for f in foreign {
                        rep.row(&[format!("You changed elements of somebody else's workset: {}", f)]);
                    }
                    for f in odd {
                        rep.row(&[format!("The drive's program kept a second copy because two computers wrote at the same moment: {}", f.display())]);
                    }
                    self.show_report(rep);
                }
            }
            Err(e) => self.status = e,
        }
    }
    fn team(&self) -> Result<(PathBuf, Team), String> {
        if self.doc.kit.central.is_empty() {
            return Err("This project is not shared yet. Use Collaborate first.".into());
        }
        if !self.known_place(&self.doc.kit.central) {
            return Err("This computer has not worked with this shared project yet.".into());
        }
        let p = PathBuf::from(&self.doc.kit.central);
        team_of(&p).map(|t| (p, t))
    }
    fn history(&self) -> Result<Report, String> {
        let (_, t) = self.team()?;
        let mut r = Report::new("History", &["Revision", "When (UTC)", "Who", "Comment", "Elements"]);
        let asked = !self.sel.is_empty();
        for h in t.history.iter().rev().filter(|h| !asked || h.ids.iter().any(|i| self.sel.contains(i))) {
            r.row_of(&h.ids, &[h.rev.to_string(), h.time.clone(), h.user.clone(), h.note.clone(), h.ids.len().to_string()]);
        }
        r.note(if asked { "Synchronizations that changed the chosen elements." } else { "Every synchronization with the central project. Choose elements first to see only theirs." });
        Ok(r)
    }
    fn monitor(&self) -> Result<Report, String> {
        let (p, t) = self.team()?;
        let mut r = Report::new("Worksharing Monitor", &["Who", "Last seen (UTC)", "Works from revision", "Behind", "Worksets", "Open requests"]);
        let w = self.doc.table("Worksets");
        for x in &t.people {
            let own: Vec<&str> = w.iter().filter(|r| r[1] == x.name).map(|r| r[0].as_str()).collect();
            let asks = t.requests.iter().filter(|q| q.to == x.name && q.state == "open").count();
            r.row(&[x.name.clone(), x.seen.clone(), x.rev.to_string(), (t.rev - x.rev.min(t.rev)).to_string(), own.join(", "), asks.to_string()]);
        }
        r.note(format!("{}, revision {}. This copy works from revision {}.", p.display(), t.rev, self.doc.kit.rev));
        Ok(r)
    }
    /// Once every frame: copies kept by the clock, and the central project is never worked in
    /// directly.
    pub fn team_tick(&mut self, now: f64) {
        if self.shot.is_some() {
            return;
        }
        if let Some(p) = self.path.clone().filter(|p| !self.doc.kit.central.is_empty() && p.as_path() == Path::new(&self.doc.kit.central)) {
            self.path = None;
            self.join_team(&p);
        }
        let every = self.kit.opts.backup_minutes * 60.0;
        if self.kit.last_backup <= 0.0 || self.kit.last_backup > now {
            self.kit.last_backup = now.max(0.001);
        }
        if every > 0.0 && now - self.kit.last_backup > every {
            self.kit.last_backup = now;
            if let Some(p) = self.path.clone().filter(|_| self.dirty) {
                if let Err(e) = keep_copy(&p, &self.doc) {
                    self.status = format!("Could not keep a safety copy: {}", e);
                }
            }
        }
    }
    pub(crate) fn join_team(&mut self, p: &Path) {
        match Doc::join(p, &self.kit.opts.user.clone()) {
            Ok(d) => {
                self.load_doc(d, None);
                self.learn_copy();
                self.dirty = true;
                self.status = "You work in a copy of your own. Save it on this computer, and use Synchronize to share changes.".into();
            }
            Err(e) => self.status = e,
        }
    }
    pub fn team_dialog(&mut self, ui: &mut egui::Ui, which: &'static str, close: &mut bool) -> bool {
        ui.set_max_width(640.0);
        match which {
            "Collaborate" => self.share_dialog(ui, close),
            "Synchronize with Central" => {
                if self.doc.kit.central.is_empty() {
                    ui.label("This project is not shared yet. Use Collaborate first.");
                    return true;
                }
                ui.label(format!("Central project: {}", self.doc.kit.central));
                if !self.ask_place(ui) {
                    return true;
                }
                ui.horizontal(|ui| {
                    ui.label("Comment:");
                    ui.text_edit_singleline(&mut self.kit.team.note);
                });
                ui.checkbox(&mut self.kit.team.free, "Give back my worksets");
                ui.label("Other people's changes come in and yours go out. Steps before this can no longer be undone.");
                if ui.button("Synchronize").clicked() {
                    if self.kit.team.free {
                        self.free_mine();
                    }
                    let note = std::mem::take(&mut self.kit.team.note);
                    *close = true;
                    self.dlg = Dlg::None;
                    self.team_sync(&note, true);
                    // findings open a window of their own
                    if self.dlg != Dlg::None {
                        *close = false;
                    }
                }
            }
            "Editing Requests" => self.requests_dialog(ui),
            "Restore Backup" => self.restore_dialog(ui, close),
            "Repair Central Model" => {
                ui.label("Looks for what does not hold together (missing levels, numbers used twice, lost shapes, notes of views that are gone) and puts it right.");
                if ui.button("Repair This Project").clicked() {
                    self.push_undo();
                    let l = self.doc.mend();
                    self.mended(l);
                }
                if !self.doc.kit.central.is_empty() && self.own_copy() && ui.button("Repair the Central Project").clicked() {
                    match repair_central(Path::new(&self.doc.kit.central), &self.kit.opts.user) {
                        Ok(l) => self.mended(l),
                        Err(e) => self.status = e,
                    }
                }
            }
            "Reconcile Hosting" => self.hosting_dialog(ui),
            "Copy/Monitor" => self.watch_dialog(ui, close),
            "Coordination Review" => self.review_dialog(ui),
            "Shared Views" => {
                ui.label("Writes the model in 3D as one web page. Anyone can open it in a browser, turn it, cut it at a height and click things to see what they are. Nothing is uploaded: you send the file yourself.");
                if ui.button("Save the Page...").clicked() && self.shot.is_none() {
                    if let Some(p) = crate::buttons::FileDialog::new().add_filter("Web page", &["html"]).set_file_name("shared view.html").save_file() {
                        self.status = match std::fs::write(&p, viewer_page(&self.doc, &self.doc.info.name)) {
                            Ok(_) => format!("Saved {}", p.display()),
                            Err(e) => format!("Could not save it: {}", e),
                        };
                        *close = true;
                    }
                }
            }
            _ => return false,
        }
        true
    }
    fn mended(&mut self, l: Vec<String>) {
        let mut r = Report::new("Repair", &["Done"]);
        r.note(if l.is_empty() { "Everything holds together; nothing had to be changed.".to_string() } else { format!("Put {} thing(s) right.", l.len()) });
        l.into_iter().for_each(|x| r.row(&[x]));
        self.show_report(r);
    }
    fn share_dialog(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        ui.label("Several people work on one project through a folder they can all reach (a network drive, for example). Each works in a copy of their own; Synchronize brings the changes together.");
        ui.horizontal(|ui| {
            ui.label("Your name:");
            if ui.text_edit_singleline(&mut self.kit.opts.user).lost_focus() && self.shot.is_none() {
                self.kit.opts.save();
            }
        });
        let named = !self.kit.opts.user.trim().is_empty();
        if self.doc.kit.central.is_empty() {
            if ui.add_enabled(named, egui::Button::new("Share This Project...")).clicked() && self.shot.is_none() {
                if let Some(p) = crate::buttons::FileDialog::new().add_filter("BIMCraft project", &["bimcraft"]).set_file_name("central.bimcraft").save_file() {
                    let user = self.kit.opts.user.clone();
                    self.push_undo();
                    self.status = match self.doc.share(&p, &user) {
                        Ok(_) => {
                            self.learn_copy();
                            "Shared. This is now your copy: save it on this computer, and use Synchronize to share changes.".into()
                        }
                        Err(e) => {
                            self.undo.pop();
                            (self.doc.kit.central, self.doc.kit.rev) = (String::new(), 0);
                            e
                        }
                    };
                    if self.path.as_deref() == Some(p.as_path()) {
                        self.path = None;
                    }
                    *close = true;
                }
            }
        } else {
            ui.label(format!("Central project: {}", self.doc.kit.central));
            if !self.ask_place(ui) {
                return;
            }
            let t = self.team();
            match t {
                Ok((_, t)) => ui.label(format!("{} person(s); this copy is {} revision(s) behind.", t.people.len(), t.rev - self.doc.kit.rev.min(t.rev))),
                Err(e) => ui.colored_label(crate::ui::pick(0xB43C28, 0xF58A78), e),
            };
            if ui.button("Leave the Team").on_hover_text("Keeps everything as a project of its own").clicked() {
                self.push_undo();
                self.doc.kit.central.clear();
                self.doc.kit.rev = 0;
                self.status = "This project is on its own again.".into();
            }
        }
        if ui.add_enabled(named, egui::Button::new("Join a Shared Project...")).clicked() {
            if let Some(p) = self.ask_file("BIMCraft project", &["bimcraft"]) {
                if self.dirty {
                    self.status = "Save the open project first: joining opens the shared one in its place.".into();
                } else {
                    self.join_team(&p);
                    *close = true;
                }
            }
        }
    }
    fn requests_dialog(&mut self, ui: &mut egui::Ui) {
        let (p, t) = match self.team() {
            Ok(x) => x,
            Err(e) => {
                ui.label(e);
                return;
            }
        };
        let me = self.kit.opts.user.clone();
        let mut new: Option<Team> = None;
        let sets = self.doc.table("Worksets");
        ui.strong("Ask for a workset");
        for r in sets.iter().filter(|r| !r[1].is_empty() && r[1] != me) {
            ui.horizontal(|ui| {
                ui.label(format!("{} belongs to {}", r[0], r[1]));
                let open = t.requests.iter().any(|q| q.from == me && q.workset == r[0] && q.state == "open");
                if ui.add_enabled(!open, egui::Button::new(if open { "Asked" } else { "Ask" })).clicked() {
                    let mut x = t.clone();
                    x.requests.push(Request { from: me.clone(), to: r[1].clone(), workset: r[0].clone(), state: "open".into() });
                    new = Some(x);
                }
            });
        }
        ui.separator();
        ui.strong("Requests");
        let mut give = None;
        for (i, q) in t.requests.iter().enumerate().rev().take(40) {
            ui.horizontal(|ui| {
                ui.label(format!("{} asks {} for {}: {}", q.from, q.to, q.workset, q.state));
                if q.to == me && q.state == "open" {
                    for (b, s) in [("Grant", "granted"), ("Deny", "denied")] {
                        if ui.button(b).clicked() {
                            let mut x = t.clone();
                            x.requests[i].state = s.into();
                            new = Some(x);
                            if s == "granted" {
                                give = Some((q.workset.clone(), q.from.clone()));
                            }
                        }
                    }
                }
            });
        }
        if let Some(x) = new {
            let done = lock(&p).and_then(|_l| {
                // what others wrote meanwhile stays
                let mut now = team_of(&p)?;
                for (i, q) in x.requests.iter().enumerate() {
                    match now.requests.get_mut(i) {
                        Some(o) => *o = q.clone(),
                        None => now.requests.push(q.clone()),
                    }
                }
                put_team(&p, &now)
            });
            if let Err(e) = done {
                self.status = e;
            } else if let Some((w, who)) = give {
                self.push_undo();
                let mut s = sets;
                s.iter_mut().filter(|r| r[0] == w).for_each(|r| r[1] = who.clone());
                self.doc.kit.tables.insert("Worksets".into(), s);
                self.team_sync(&format!("Gave {} to {}", w, who), true);
            }
        }
    }
    fn restore_dialog(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        let mut go: Option<PathBuf> = None;
        if let Ok((p, t)) = self.team() {
            ui.strong("States of the central project");
            egui::ScrollArea::vertical().id_salt("versions").max_height(240.0).show(ui, |ui| {
                for h in t.history.iter().rev() {
                    let f = version(&p, h.rev);
                    if f.exists() {
                        ui.horizontal(|ui| {
                            if ui.button("Restore").clicked() {
                                go = Some(f);
                            }
                            ui.label(format!("{}  {}  {}  {}", h.rev, h.time, h.user, h.note));
                        });
                    }
                }
            });
        }
        if let Some(p) = &self.path {
            ui.strong("Safety copies of this project");
            let l = copies(p);
            if l.is_empty() {
                ui.label("None yet. Options sets how often one is kept.");
            }
            for f in l.iter().rev() {
                ui.horizontal(|ui| {
                    if ui.button("Restore").clicked() {
                        go = Some(f.clone());
                    }
                    ui.label(f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
                });
            }
        } else if self.doc.kit.central.is_empty() {
            ui.label("Save the project first; then safety copies are kept beside it.");
        }
        if let Some(f) = go {
            match read_project(&f) {
                Ok(d) => {
                    self.push_undo();
                    let k = self.doc.kit.clone();
                    let next = self.doc.next_id.max(d.next_id.min(if k.slot == 0 { u64::MAX } else { 0 }));
                    self.doc = d;
                    (self.doc.kit.central, self.doc.kit.rev, self.doc.kit.slot, self.doc.next_id) = (k.central, k.rev, k.slot, next);
                    self.sel.clear();
                    self.fix_views();
                    self.pic_tex = Default::default();
                    self.status = "Restored. Undo brings back what was there; Synchronize or Save keeps the restored state.".into();
                    *close = true;
                }
                Err(e) => self.status = format!("Could not read it: {}", e),
            }
        }
    }
    fn hosting_dialog(&mut self, ui: &mut egui::Ui) {
        let l = self.doc.orphans();
        ui.label(if l.is_empty() { "Every door, window, tag and fitting still has the element it belongs to." } else { "These lost the element they belong to:" });
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            for id in l {
                let Some(e) = self.doc.get(id).cloned() else { continue };
                ui.horizontal(|ui| {
                    ui.label(format!("{} {} {}", e.kind.label(), e.ty, e.mark));
                    let to = self.sel.iter().copied().find(|s| *s != id && self.doc.get(*s).is_some());
                    if ui.add_enabled(to.is_some(), egui::Button::new("Give it to the chosen element")).clicked() {
                        self.push_undo();
                        self.doc.get_mut(id).unwrap().host = to;
                    }
                    if ui.button("Delete").clicked() {
                        self.push_undo();
                        self.doc.remove(&[id]);
                    }
                });
            }
        });
    }
    fn watch_dialog(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        ui.label("Copies levels, grids, walls, columns or floors from another project and watches both: Coordination Review shows what has changed since.");
        let links: Vec<Link> = self.doc.kit.links.iter().filter(|l| l.what == "Building Model").cloned().collect();
        if links.is_empty() {
            ui.label("Link a building model first (Insert, Link).");
            return;
        }
        let s = &mut self.kit.team;
        s.link = s.link.min(links.len() - 1);
        egui::ComboBox::from_label("From").selected_text(links[s.link].name.clone()).show_ui(ui, |ui| {
            for (i, l) in links.iter().enumerate() {
                ui.selectable_value(&mut s.link, i, &l.name);
            }
        });
        for (i, (n, _)) in WATCH.iter().enumerate() {
            ui.checkbox(&mut s.kinds[i], *n);
        }
        let (l, kinds) = (links[s.link].clone(), s.kinds);
        if ui.button("Copy and Watch").clicked() {
            match read_project(Path::new(&l.path)) {
                Ok(o) => {
                    self.push_undo();
                    self.learn_place(&l.path);
                    let n = self.doc.copy_watch(&l.path, &o, l.by, &kinds);
                    if n == 0 {
                        self.undo.pop();
                    }
                    self.status = format!("Copied {} thing(s) from {} and watches them.", n, l.name);
                    *close = n > 0;
                }
                Err(e) => self.status = format!("Could not read it: {}", e),
            }
        }
        ui.label(format!("Watched now: {}", self.doc.kit.watched.len()));
    }
    fn review_dialog(&mut self, ui: &mut egui::Ui) {
        let strange: Vec<String> = self.doc.kit.watched.iter().map(|w| w.path.clone()).filter(|p| !p.is_empty() && !self.known_place(p)).collect::<BTreeSet<_>>().into_iter().collect();
        if !strange.is_empty() {
            ui.colored_label(crate::ui::pick(0xB43C28, 0xF58A78), format!("This project watches things in files this computer has not worked with; it may have come from someone else. BIMCraft does not read them until you say so:\n{}", strange.join("\n")));
            if ui.button("Compare with These Files").clicked() {
                strange.iter().for_each(|p| self.learn_place(p));
            }
            return;
        }
        if !self.kit.team.looked {
            self.kit.team.looked = true;
            self.kit.team.diffs = self.doc.differences(&mut |p| read_project(Path::new(p)).ok());
        }
        let d = self.kit.team.diffs.clone();
        ui.label(if self.doc.kit.watched.is_empty() { "Nothing is watched yet. Use Copy/Monitor first.".to_string() } else if d.is_empty() { format!("All {} watched things are as they were.", self.doc.kit.watched.len()) } else { format!("{} difference(s):", d.len()) });
        let mut act: Option<(usize, u8)> = None;
        egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
            for x in &d {
                ui.horizontal(|ui| {
                    if ui.link(&x.what).clicked() {
                        self.sel = vec![self.doc.kit.watched[x.at].mine];
                    }
                    ui.label(&x.found);
                    if matches!(x.case, 0 | 2) && ui.button("Make Mine the Same").clicked() {
                        act = Some((x.at, 0));
                    }
                    if ui.button("Accept as It Is").clicked() {
                        act = Some((x.at, 1));
                    }
                    if x.case == 1 && ui.button("Delete Mine Too").clicked() {
                        act = Some((x.at, 2));
                    }
                });
            }
        });
        if let Some((at, what)) = act {
            let w = self.doc.kit.watched[at].clone();
            match read_project(Path::new(&w.path)) {
                Ok(o) => {
                    self.push_undo();
                    match what {
                        0 => drop(self.doc.follow(at, &o)),
                        1 => self.doc.settle(at, &o),
                        _ => {
                            self.doc.remove(&[w.mine]);
                            self.doc.kit.watched[at].path.clear();
                        }
                    }
                    self.doc.kit.watched.retain(|w| !w.path.is_empty());
                    self.kit.team.looked = false;
                }
                Err(e) => self.status = format!("Could not read it: {}", e),
            }
        }
    }
}
/// Mends the central project, or puts back its newest state that can still be read.
pub fn repair_central(central: &Path, user: &str) -> Result<Vec<String>, String> {
    let _l = lock(central)?;
    let mut t = team_of(central)?;
    let mut out = vec![];
    let mut d = match read_project(central) {
        Ok(d) => d,
        Err(_) => {
            let (rev, d) = (1..=t.rev).rev().find_map(|r| read_project(&version(central, r)).ok().map(|d| (r, d))).ok_or("Neither the central project nor any kept state of it can be read.")?;
            out.push(format!("The central project could not be read; its state of revision {} took its place.", rev));
            d
        }
    };
    out.extend(d.mend());
    if !out.is_empty() {
        t.rev += 1;
        d.kit.rev = t.rev;
        let text = serde_json::to_string(&d).map_err(|e| e.to_string())?;
        put(&version(central, t.rev), &text)?;
        put(central, &text)?;
        t.history.push(Entry { rev: t.rev, time: now(), user: user.into(), note: "Repaired".into(), ids: vec![] });
        put_team(central, &t)?;
    }
    Ok(out)
}
fn copies_folder(p: &Path) -> PathBuf {
    p.with_file_name(format!("{} safety copies", p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()))
}
/// The safety copies beside a project, oldest first.
pub fn copies(p: &Path) -> Vec<PathBuf> {
    let mut l: Vec<PathBuf> = std::fs::read_dir(copies_folder(p)).map(|d| d.flatten().map(|f| f.path()).filter(|f| f.extension().map(|e| e == "bimcraft").unwrap_or(false)).collect()).unwrap_or_default();
    l.sort();
    l
}
pub fn keep_copy(p: &Path, d: &Doc) -> Result<(), String> {
    let dir = copies_folder(p);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    put(&dir.join(format!("{}.bimcraft", now().replace(':', "."))), &serde_json::to_string(d).map_err(|e| e.to_string())?)?;
    let l = copies(p);
    for old in l.iter().take(l.len().saturating_sub(10)) {
        let _ = std::fs::remove_file(old);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_copy_not_made_here_is_not_synchronized() {
        let mut d = Doc::sample();
        (d.kit.central, d.kit.slot) = ("/far/central.bimcraft".into(), 3);
        let mut app = crate::app::App::with(Doc::sample(), Some("none.png".into()));
        app.load_doc(d, None);
        assert!(!app.own_copy());
        // a shared project worked in here, but this copy came from elsewhere
        app.learn_place("/far/central.bimcraft");
        assert!(!app.own_copy());
        app.team_sync("", true);
        assert!(app.status.contains("not made on this computer"), "{}", app.status);
        app.learn_copy();
        assert!(app.own_copy());
    }
    #[test]
    fn nothing_put_in_the_page_makes_a_mark() {
        let mut d = Doc::sample();
        let id = d.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().id;
        d.get_mut(id).unwrap().ty = "<img src=x onerror=alert(1)>".into();
        let page = viewer_page(&d, "@NAMES@ @FACES@");
        // (the names stand only as words in the page's code, never as part of the page)
        let title = &page[page.find("<title>").unwrap()..page.find("</title>").unwrap()];
        assert_eq!(title, "<title>&#64;NAMES&#64; &#64;FACES&#64;");
        assert!(!page.split("<script").next().unwrap().contains("<img"));
    }
    #[test]
    fn a_team_list_with_numbers_past_reason_is_refused() {
        let dir = place("huge");
        let central = dir.join("c.bimcraft");
        let mut d = Doc::sample();
        d.share(&central, "Ana").unwrap();
        let p = folder(&central).join("team.json");
        let t = std::fs::read_to_string(&p).unwrap();
        let v: serde_json::Value = serde_json::from_str(&t).unwrap();
        let mut v = v;
        v["rev"] = serde_json::json!(u64::MAX);
        std::fs::write(&p, v.to_string()).unwrap();
        assert!(team_of(&central).unwrap_err().contains("damaged"));
        assert!(d.sync_with("Ana", "", true).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
    fn place(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bimcraft-team-{}-{}", name, std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn wall(d: &mut Doc, y: f64) -> Id {
        let l = d.levels[0].id;
        let mut e = d.make(Kind::Wall, l, None);
        e.pts = vec![p2(0.0, y), p2(10.0, y)];
        let id = e.id;
        d.elems.push(e);
        id
    }
    #[test]
    fn two_people_work_on_one_project() {
        let dir = place("two");
        let c = dir.join("central.bimcraft");
        let mut a = Doc::sample();
        a.share(&c, "Ana").unwrap();
        let mut b = Doc::join(&c, "Ben").unwrap();
        let first = a.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().id;
        let door = a.elems.iter().find(|e| e.kind == Kind::Door).unwrap().id;
        // each adds a wall, and they change different things about the same wall
        let (wa, wb) = (wall(&mut a, 90.0), wall(&mut b, 95.0));
        assert_ne!(wa, wb);
        a.get_mut(first).unwrap().mark = "A".into();
        b.get_mut(first).unwrap().comments = "B".into();
        a.info.name = "House".into();
        b.remove(&[door]);
        a.sync_with("Ana", "one", true).unwrap();
        let r = b.sync_with("Ben", "two", true).unwrap();
        assert!(r.clashes.is_empty(), "{:?}", r.clashes);
        assert!(r.mine.contains(&wb) && r.mine.contains(&door) && r.theirs.contains(&wa));
        a.sync_with("Ana", "", false).unwrap();
        for d in [&a, &b] {
            let w = d.get(first).unwrap();
            assert!(w.mark == "A" && w.comments == "B" && d.get(wa).is_some() && d.get(wb).is_some() && d.get(door).is_none() && d.info.name == "House");
        }
        // both change the same value: the last one to synchronize is told
        a.get_mut(first).unwrap().mark = "X".into();
        b.get_mut(first).unwrap().mark = "Y".into();
        a.sync_with("Ana", "", true).unwrap();
        let r = b.sync_with("Ben", "", true).unwrap();
        assert!(r.clashes.len() == 1 && r.clashes[0].contains("mark"), "{:?}", r.clashes);
        // nothing new: no new state
        let t = team_of(&c).unwrap();
        a.sync_with("Ana", "", true).unwrap();
        a.sync_with("Ana", "", true).unwrap();
        assert_eq!(team_of(&c).unwrap().rev, t.rev);
        assert_eq!(t.people.len(), 2);
        assert_eq!(a.get(first).unwrap().mark, "Y");
        // a broken central file comes back from its last good state
        std::fs::write(&c, "{ broken").unwrap();
        assert!(a.sync_with("Ana", "", true).is_err());
        assert!(!repair_central(&c, "Ana").unwrap().is_empty());
        a.sync_with("Ana", "", true).unwrap();
        assert_eq!(a.get(first).unwrap().mark, "Y");
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn levels_and_walls_of_another_project_are_watched() {
        let mut o = Doc::sample();
        let mut d = Doc::new(UnitSys::Metric);
        let n = d.copy_watch("other", &o, p2(3.0, 0.0), &[true, true, true, false, false]);
        assert!(n > 4 && d.differences(&mut |_| Some(o.clone())).is_empty());
        let w = d.kit.watched.iter().find(|w| w.kind == "Walls").unwrap().clone();
        o.get_mut(w.theirs).unwrap().pts[0] = p2(-7.0, 0.0);
        let top = o.levels.len() - 1;
        o.levels[top].elev += 2.0;
        let diffs = d.differences(&mut |_| Some(o.clone()));
        assert!(diffs.iter().any(|x| d.kit.watched[x.at].mine == w.mine) && diffs.len() >= 2);
        for x in diffs {
            assert!(d.follow(x.at, &o));
        }
        assert!(d.differences(&mut |_| Some(o.clone())).is_empty());
        assert!(d.get(w.mine).unwrap().pts[0].dist(p2(-4.0, 0.0)) < 1e-9);
        assert!(d.levels.iter().any(|l| (l.elev - o.levels[top].elev).abs() < 1e-9));
    }
    #[test]
    fn a_damaged_project_is_mended() {
        let mut d = Doc::sample();
        assert!(d.mend().is_empty(), "{:?}", d.mend());
        let twin = d.elems[0].clone();
        d.elems.push(twin);
        d.elems[1].level = 999_999;
        assert_eq!(d.mend().len(), 2);
        assert!(d.mend().is_empty());
        let wall = d.elems.iter().find(|e| e.kind == Kind::Door).unwrap().host.unwrap();
        d.elems.retain(|e| e.id != wall);
        assert!(!d.orphans().is_empty());
    }
    #[test]
    fn the_shared_page_holds_the_model() {
        let d = Doc::sample();
        let s = viewer_page(&d, "A < B");
        assert!(s.contains("A &lt; B") && !s.contains("@FACES@") && s.len() > 20_000);
        if let Ok(f) = std::env::var("BIMCRAFT_WRITE") {
            std::fs::write(Path::new(&f).join("viewer.html"), s).unwrap();
        }
    }
    #[test]
    fn safety_copies_are_kept_and_old_ones_go() {
        let dir = place("copies");
        let p = dir.join("a.bimcraft");
        for i in 0..12 {
            std::fs::create_dir_all(copies_folder(&p)).unwrap();
            std::fs::write(copies_folder(&p).join(format!("2020-01-{:02}.bimcraft", i + 1)), "x").unwrap();
        }
        keep_copy(&p, &Doc::sample()).unwrap();
        let l = copies(&p);
        assert!(l.len() == 10 && read_project(l.last().unwrap()).is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
