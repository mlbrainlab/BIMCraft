//! What an assistant (or a program) can ask of a project: a list of tools with strict inputs,
//! each change tried on a copy first, described, and only then kept if that is allowed.
//! Lengths are millimetres, angles degrees, areas square metres, volumes cubic metres.

use crate::geom::*;
use crate::kit::bounds;
use crate::model::*;
use crate::paint;
use crate::render::{interference, view_prims, Hide};
use crate::space::{self, Scene};
use crate::units::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// Most rows one answer gives, and most things one request makes.
const ROWS_MOST: usize = 500;
const MAKE_MOST: usize = 2000;
/// More things than this changed at once counts as a big change.
const MANY: usize = 25;

// ---------- what is allowed ----------

/// How far an assistant may go.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
pub enum Allow {
    #[default]
    Look,
    Values,
    All,
}
impl Allow {
    pub const EACH: [(Allow, &'static str, &'static str); 3] = [
        (Allow::Look, "Look Only", "It can read the project, measure and make pictures."),
        (Allow::Values, "Names and Values", "It can also write names, numbers, comments and other values."),
        (Allow::All, "Everything", "It can also draw, move, resize and delete."),
    ];
    pub fn named(s: &str) -> Option<Allow> {
        Some(match s {
            "look" | "read" => Allow::Look,
            "values" => Allow::Values,
            "all" => Allow::All,
            _ => return None,
        })
    }
}
/// When the person is asked before a change is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Ask {
    #[default]
    Always,
    Big,
    Never,
}
impl Ask {
    pub const EACH: [(Ask, &'static str); 3] = [(Ask::Always, "Before Every Change"), (Ask::Big, "Before Deleting and Big Changes"), (Ask::Never, "Never")];
}

/// One line of the record of what an assistant did.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    /// world time, in words and in seconds
    pub time: String,
    #[serde(default)]
    pub at: u64,
    pub tool: String,
    pub with: String,
    pub came: String,
    pub kept: bool,
}
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
impl Entry {
    /// How long ago it was, in words.
    pub fn ago(&self) -> String {
        match now().saturating_sub(self.at) / 60 {
            0 => "just now".into(),
            m @ 1..=59 => format!("{m} min ago"),
            m => format!("{} h ago", m / 60),
        }
    }
}
/// What lasts between the requests of an assistant.
#[derive(Default)]
pub struct Desk {
    pub allow: Allow,
    pub ask: Ask,
    /// a copy to try things on: the project it began from and how it stands
    pub trial: Option<Box<(Doc, Doc)>>,
    pub log: Vec<Entry>,
    /// the file the record is also written to
    pub file: Option<std::path::PathBuf>,
}
impl Desk {
    pub fn note(&mut self, tool: &str, with: &Value, came: &str, kept: bool) {
        let short = |s: String, n: usize| if s.chars().count() > n { s.chars().take(n).collect::<String>() + " ..." } else { s };
        let e = Entry { time: crate::files_out::now_text(), at: now(), tool: tool.into(), with: short(with.to_string(), 300), came: short(came.into(), 300), kept };
        if let Some(p) = &self.file {
            // (a record that has grown long starts anew; the last one stays beside it)
            if std::fs::metadata(p).map(|m| m.len() > 4_000_000).unwrap_or(false) {
                let _ = std::fs::rename(p, p.with_extension("old.jsonl"));
            }
            use std::io::Write;
            let _ = p.parent().map(std::fs::create_dir_all);
            let mut o = std::fs::OpenOptions::new();
            o.create(true).append(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
            if let Ok(mut f) = o.open(p) {
                let _ = writeln!(f, "{}", serde_json::to_string(&e).unwrap_or_default());
            }
        }
        self.log.push(e);
        if self.log.len() > 2000 {
            self.log.drain(..500);
        }
    }
    /// Whether a change goes through: straight away (false), after asking (true), or not at all.
    pub fn judge(&self, d: &Diff) -> Result<bool, String> {
        match self.allow {
            Allow::Look => return Err("Not kept: the person only allows looking at the project. Use dry_run to show what would change.".into()),
            Allow::Values if d.deep() => return Err("Not kept: the person only allows names and values to be written, and this changes more than that.".into()),
            _ => {}
        }
        Ok(match self.ask {
            Ask::Always => true,
            Ask::Big => d.big(),
            Ask::Never => false,
        })
    }
}

// ---------- what changed ----------

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Diff {
    pub added: Vec<(Id, Kind, String)>,
    pub removed: Vec<(Id, Kind, String)>,
    /// each changed thing: what, and each field with its old and new value
    pub changed: Vec<(Id, Kind, String, Vec<(String, String, String)>)>,
    /// levels, views, types and settings
    pub other: Vec<String>,
}
const WORDS: [&str; 3] = ["Mark", "Name", "Comments"];
pub fn name_of(doc: &Doc, e: &Element) -> String {
    let x = match e.kind {
        Kind::Room | Kind::Space | Kind::Area => format!("{} {}", e.text, e.mark),
        Kind::Tag => doc.tag_text(e).replace('\n', " "),
        Kind::Text => e.text.clone(),
        _ => e.ty.clone(),
    };
    format!("{}: {}", e.kind.label(), x.trim())
}
impl Diff {
    pub fn of(a: &Doc, b: &Doc) -> Diff {
        let mut d = Diff::default();
        let old: HashMap<Id, &Element> = a.elems.iter().map(|e| (e.id, e)).collect();
        let new: HashSet<Id> = b.elems.iter().map(|e| e.id).collect();
        d.removed = a.elems.iter().filter(|e| !new.contains(&e.id)).map(|e| (e.id, e.kind, name_of(a, e))).collect();
        for e in &b.elems {
            match old.get(&e.id) {
                None => d.added.push((e.id, e.kind, name_of(b, e))),
                Some(o) if *o != e => {
                    // (what a dimension holds on to and a family's shape follow from the rest)
                    let f = fields(a, o, b, e);
                    if !f.is_empty() {
                        d.changed.push((e.id, e.kind, name_of(b, e), f));
                    }
                }
                _ => {}
            }
        }
        let mut list = |what: &str, x: Vec<(Id, String)>, y: Vec<(Id, String)>, same: &dyn Fn(Id) -> bool| {
            for (i, n) in &y {
                match x.iter().find(|o| o.0 == *i) {
                    None => d.other.push(format!("New {what}: {n}")),
                    Some(_) if !same(*i) => d.other.push(format!("Changed {what}: {n}")),
                    _ => {}
                }
            }
            x.iter().filter(|o| !y.iter().any(|n| n.0 == o.0)).for_each(|o| d.other.push(format!("Removed {what}: {}", o.1)));
        };
        list("level", a.levels.iter().map(|l| (l.id, l.name.clone())).collect(), b.levels.iter().map(|l| (l.id, l.name.clone())).collect(), &|i| a.level(i) == b.level(i));
        let grid = |d: &Doc| d.grids.iter().map(|l| (l.id, l.name.clone())).collect::<Vec<_>>();
        list("grid", grid(a), grid(b), &|i| a.grids.iter().find(|g| g.id == i) == b.grids.iter().find(|g| g.id == i));
        let view = |d: &Doc| d.views.iter().map(|l| (l.id, format!("{} {}", l.sheet_no, l.name).trim().to_string())).collect::<Vec<_>>();
        list("view", view(a), view(b), &|i| a.view(i) == b.view(i));
        if a.types != b.types || a.layers != b.layers {
            d.other.push("Types".into());
        }
        if a.kit.schemas != b.kit.schemas {
            d.other.push(KINDS_OF_DATA.into());
        }
        // (what reaches past the project, or acts later on its own, is named: the person sees it)
        for (name, same) in [
            (SCRIPTS, a.kit.scripts == b.kit.scripts),
            (LINKS, a.kit.links == b.kit.links),
            (SHARING, (&a.kit.central, &a.kit.watched) == (&b.kit.central, &b.kit.watched)),
        ] {
            if !same {
                d.other.push(name.into());
            }
        }
        let rest = |d: &Doc| {
            // (the shapes of families follow from the types in use)
            let mut k = d.kit.clone();
            k.schemas = Default::default();
            k.family_shapes = Default::default();
            (k.scripts, k.links, k.central, k.watched) = Default::default();
            (d.info.clone(), d.units, d.snaps.clone(), d.phases.clone(), d.phase_filters.clone(), d.sel_sets.clone(), d.templates.clone(), d.pictures.len(), d.paints.clone(), k)
        };
        if rest(a) != rest(b) {
            d.other.push("Project settings".into());
        }
        d
    }
    pub fn none(&self) -> bool {
        *self == Diff::default()
    }
    pub fn count(&self) -> usize {
        self.added.len() + self.removed.len() + self.changed.len() + self.other.len()
    }
    /// More than names and values?
    pub fn deep(&self) -> bool {
        !self.added.is_empty() || !self.removed.is_empty() || self.other.iter().any(|o| o != KINDS_OF_DATA) || self.changed.iter().any(|c| c.3.iter().any(|f| !WORDS.contains(&f.0.as_str()) && !f.0.starts_with("Value ") && !f.0.starts_with("Data ")))
    }
    /// Does it take something away, change the structure, or touch a lot at once?
    pub fn big(&self) -> bool {
        use Kind::*;
        let holds = |k: Kind| matches!(k, Wall | CurtainWall | Column | StructColumn | Beam | Brace | Floor | Roof | Foundation | WallFooting | Stair);
        let shapes = self.changed.iter().filter(|c| c.3.iter().any(|f| !WORDS.contains(&f.0.as_str()) && !f.0.starts_with("Value ") && !f.0.starts_with("Data ")));
        !self.removed.is_empty() || shapes.into_iter().any(|c| holds(c.1)) || self.other.iter().any(|o| o.starts_with("Removed") || o.starts_with("Changed level") || o == "Types" || [SCRIPTS, LINKS, SHARING].contains(&o.as_str())) || self.count() > MANY
    }
    /// In a few words, for the person.
    pub fn say(&self) -> String {
        let n = |x: usize, w: &str| (x > 0).then(|| format!("{x} {w}"));
        let l: Vec<String> = [n(self.added.len(), "new"), n(self.changed.len(), "changed"), n(self.removed.len(), "deleted"), n(self.other.len(), "other")].into_iter().flatten().collect();
        if l.is_empty() { "nothing".into() } else { l.join(", ") }
    }
    /// One line for each thing, at most so many.
    pub fn lines(&self, most: usize) -> Vec<String> {
        let mut l: Vec<String> = self.removed.iter().map(|r| format!("Delete {} ({})", r.2, r.0)).collect();
        l.extend(self.other.iter().cloned());
        l.extend(self.changed.iter().map(|c| format!("Change {} ({}): {}", c.2, c.0, c.3.iter().map(|f| if f.1.is_empty() && f.2.is_empty() { f.0.clone() } else if f.1.is_empty() { format!("{} \"{}\"", f.0, f.2) } else { format!("{} from \"{}\" to \"{}\"", f.0, f.1, f.2) }).collect::<Vec<_>>().join(", "))));
        l.extend(self.added.iter().map(|r| format!("Add {} ({})", r.2, r.0)));
        let more = l.len().saturating_sub(most);
        l.truncate(most);
        if more > 0 {
            l.push(format!("... and {more} more"));
        }
        l
    }
    fn json(&self) -> Value {
        let ids = |l: &[(Id, Kind, String)]| {
            let mut by: BTreeMap<&str, Vec<Id>> = BTreeMap::new();
            l.iter().take(ROWS_MOST).for_each(|x| by.entry(&x.2).or_default().push(x.0));
            json!(by)
        };
        let mut m = Map::new();
        if !self.added.is_empty() {
            m.insert("added".into(), ids(&self.added));
        }
        if !self.removed.is_empty() {
            m.insert("deleted".into(), ids(&self.removed));
        }
        if !self.changed.is_empty() {
            m.insert("changed".into(), self.changed.iter().take(60).map(|c| json!({"id": c.0, "what": c.2, "fields": c.3.iter().map(|f| json!([f.0, f.1, f.2])).collect::<Vec<_>>()})).collect());
        }
        if self.changed.len() > 60 {
            m.insert("changed_in_all".into(), json!(self.changed.len()));
        }
        if !self.other.is_empty() {
            m.insert("other".into(), json!(self.other));
        }
        Value::Object(m)
    }
}
const KINDS_OF_DATA: &str = "Kinds of stored data";
const SCRIPTS: &str = "Scripts that run by themselves after each change";
const LINKS: &str = "Links to other files";
const SHARING: &str = "The shared project or watched files it works with";
/// What differs between two states of one thing.
fn fields(a: &Doc, o: &Element, b: &Doc, e: &Element) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = vec![];
    for f in ["Type", "Level", "Mark", "Name", "Comments", "Width", "Height", "Offset"] {
        let (x, y) = (a.value_of(o, f), b.value_of(e, f));
        if x != y {
            out.push((f.into(), x, y));
        }
    }
    let spot = |p: &[P2]| p.iter().take(4).map(|p| format!("{:.0},{:.0}", p.x / MM, p.y / MM)).collect::<Vec<_>>().join(" ") + if p.len() > 4 { " ..." } else { "" };
    if o.pts != e.pts {
        out.push(("Position".into(), spot(&o.pts), spot(&e.pts)));
    }
    if o.rot != e.rot {
        out.push(("Rotation".into(), format!("{:.1}", o.rot.to_degrees()), format!("{:.1}", e.rot.to_degrees())));
    }
    let keys: BTreeSet<&String> = o.props.keys().chain(e.props.keys()).collect();
    out.extend(keys.into_iter().filter(|k| o.props.get(*k) != e.props.get(*k)).map(|k| (format!("Value {k}"), o.prop(k).into(), e.prop(k).into())));
    let keys: BTreeSet<&String> = o.data.keys().chain(e.data.keys()).collect();
    let text = |v: Option<&Value>| v.map(|v| v.to_string()).unwrap_or_default();
    out.extend(keys.into_iter().filter(|k| o.data.get(*k) != e.data.get(*k)).map(|k| (format!("Data {k}"), text(o.data.get(k)), text(e.data.get(k)))));
    // anything that is none of these
    let bare = |x: &Element| Element { ty: String::new(), level: 0, mark: String::new(), text: String::new(), comments: String::new(), w: 0.0, h: 0.0, off: 0.0, pts: vec![], rot: 0.0, props: BTreeMap::new(), data: BTreeMap::new(), shape: None, links: None, ..x.clone() };
    if bare(o) != bare(e) {
        out.push(("Other details".into(), String::new(), String::new()));
    }
    out
}

// ---------- the tools ----------

pub struct Tool {
    pub name: &'static str,
    pub group: &'static str,
    pub about: &'static str,
    pub schema: Value,
    /// it changes the project
    pub changes: bool,
}
/// Every tool there is, with the inputs it takes.
pub fn tools() -> Vec<Tool> {
    let ids = json!({"type": "array", "items": {"type": "integer"}, "minItems": 1, "maxItems": 5000, "description": "Element ids"});
    let p2d = json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "[x, y] in mm"});
    let p3d = json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 3, "description": "[x, y, z] in mm; z is the height above the project's zero"});
    let cat = json!({"type": "string", "description": "Category, such as Walls, Doors, Rooms, Structural Columns, Ducts"});
    let level = json!({"type": "string", "description": "Level name; the lowest or the one in view when left out"});
    let element = json!({"type": "object", "additionalProperties": false, "required": ["category"], "properties": {
        "category": cat, "type": {"type": "string", "description": "Type name from list_types"}, "level": level,
        "points": {"type": "array", "items": p2d, "maxItems": 500, "description": "Lines (walls, beams, ducts ...): 2 points. Areas (floors, roofs, ceilings ...): 3 or more corners. Everything else: 1 point. Not for doors and windows."},
        "host": {"type": "integer", "description": "For doors and windows: the wall's id"}, "along": {"type": "number", "description": "For doors and windows: mm from the wall's start to their middle"}, "sill": {"type": "number", "description": "For windows: mm above the floor"},
        "width": {"type": "number", "exclusiveMinimum": 0}, "height": {"type": "number", "exclusiveMinimum": 0}, "offset": {"type": "number", "description": "mm above the level"}, "rotation": {"type": "number", "description": "Degrees against the clock"},
        "name": {"type": "string"}, "mark": {"type": "string"}, "comments": {"type": "string"}}});
    let one = |v: &Value, about: &str| {
        let mut v = v.clone();
        v["description"] = json!(about);
        v
    };
    let t = |name, group, about, changes, props: Value, need: &[&str]| {
        let mut props = props;
        if changes {
            props["dry_run"] = json!({"type": "boolean", "description": "Only show what would change"});
            props["if_warnings"] = json!({"type": "string", "enum": ["keep", "undo"], "description": "undo: keep nothing when the change causes new warnings"});
        }
        Tool { name, group, about, changes, schema: json!({"type": "object", "additionalProperties": false, "properties": props, "required": need}) }
    };
    vec![
        t("project_summary", "Ask", "Start here: the project's levels, how many things of each category there are, views, rooms, warnings, and what you are allowed to do.", false, json!({}), &[]),
        t("find_elements", "Ask", "Finds elements. All given conditions must hold. Rows come back as a table, a part at a time.", false, json!({
            "category": cat, "level": level, "where": {"type": "string", "description": "A test: Length > 3000, or Type contains \"Brick\", or Mark = \"W1\""},
            "within": {"type": "object", "additionalProperties": false, "required": ["min", "max"], "properties": {"min": p3d, "max": p3d}, "description": "Only things that reach into this box"},
            "near": {"type": "object", "additionalProperties": false, "required": ["point", "distance"], "properties": {"point": p3d, "distance": {"type": "number"}}},
            "with_data": {"type": "string", "description": "Only things holding stored data of this kind"},
            "fields": {"type": "array", "items": {"type": "string"}, "maxItems": 20, "description": "Columns to give: Type, Level, Mark, Name, Comments, Length, Width, Height, Offset, Area, Volume, Material, Box, or any value of its own"},
            "limit": {"type": "integer", "minimum": 1, "maximum": ROWS_MOST}, "offset": {"type": "integer", "minimum": 0}}), &[]),
        t("get_elements", "Ask", "Everything about a few elements: values, points, box, what they are set in and carry, stored data.", false, json!({"ids": one(&json!({"type": "array", "items": {"type": "integer"}, "minItems": 1, "maxItems": 50}), "Element ids")}), &["ids"]),
        t("list_types", "Ask", "The types a category has, with their sizes. Without a category: every category there is.", false, json!({"category": cat}), &[]),
        t("list_views", "Ask", "Every drawing, schedule and sheet.", false, json!({}), &[]),
        t("read_schedule", "Ask", "The rows of a schedule.", false, json!({"view": {"type": "string"}, "limit": {"type": "integer", "minimum": 1, "maximum": ROWS_MOST}}), &["view"]),
        t("cast_ray", "Space", "What a straight line meets first, and how far away: for clearances, headroom and sight lines.", false, json!({
            "from": p3d, "to": p3d, "direction": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Instead of to; [0, 0, 1] is up"}, "max_distance": {"type": "number", "exclusiveMinimum": 0},
            "categories": {"type": "array", "items": {"type": "string"}}, "all": {"type": "boolean", "description": "Everything it meets, not only the first"}}), &["from"]),
        t("room_graph", "Space", "The rooms of a level with their sizes, which lie side by side, the length of wall between them, and the doors that join them (0 is outside).", false, json!({"level": level}), &[]),
        t("find_room", "Space", "Which room a point lies in.", false, json!({"point": p2d, "level": level}), &["point"]),
        t("walking_route", "Space", "The shortest way on foot round walls and furniture and through doors: between two points, or from every room to its nearest outside door.", false, json!({"from": p2d, "to": p2d, "level": level}), &[]),
        t("check_space", "Space", "Whether something fits: gives what stands in the way of a box, of elements that are there, or of elements you plan to make.", false, json!({
            "min": p3d, "max": p3d, "ids": ids, "elements": {"type": "array", "items": element, "maxItems": 200}, "clearance": {"type": "number", "minimum": 0, "description": "mm to keep free around it"}}), &[]),
        t("trace_connections", "Space", "What an element is set in and carries, and for ducts, pipes and equipment: the way up to the machine and everything fed through it.", false, json!({"id": {"type": "integer"}}), &["id"]),
        t("check_model", "Check", "Warnings, and elements that run into each other.", false, json!({"clashes": {"type": "boolean"}, "limit": {"type": "integer", "minimum": 1, "maximum": ROWS_MOST}}), &[]),
        t("create_elements", "Change", "Makes elements. Walls come back with ids to put doors and windows in.", true, json!({"elements": {"type": "array", "items": element, "minItems": 1, "maxItems": MAKE_MOST}}), &["elements"]),
        t("set_values", "Change", "Writes values: Type, Level, Mark, Name, Comments, Width, Height, Offset (mm), or any value of its own.", true, json!({"changes": {"type": "array", "minItems": 1, "maxItems": 5000, "items": {"type": "object", "additionalProperties": false, "required": ["ids", "values"], "properties": {"ids": ids, "values": {"type": "object", "description": "Field name to new value"}}}}}), &["changes"]),
        t("move_elements", "Change", "Moves, turns or copies elements. Doors and windows slide along their wall.", true, json!({"ids": ids, "by": p3d, "rotate": {"type": "number", "description": "Degrees against the clock"}, "about": p2d, "copies": {"type": "integer", "minimum": 1, "maximum": 200, "description": "Make so many copies instead, each one step further"}}), &["ids"]),
        t("delete_elements", "Change", "Deletes elements and what is set in them.", true, json!({"ids": ids}), &["ids"]),
        t("define_data", "Change", "Describes a kind of data of your own to store on elements, out of the way of the values people see.", true, json!({"kind": {"type": "string", "minLength": 1}, "fields": {"type": "object", "description": "Field name to one of: number, text, yes_no, element, numbers, texts, object", "additionalProperties": {"type": "string", "enum": DATA_TYPES}}}), &["kind", "fields"]),
        t("store_data", "Change", "Stores data of a defined kind on elements, or takes it away.", true, json!({"ids": ids, "kind": {"type": "string"}, "data": {"type": ["object", "null"], "description": "null takes it away"}}), &["ids", "kind", "data"]),
        t("run_script", "Change", "Runs BIMCraft's own small script language. Ask with help: true for its words.", true, json!({"code": {"type": "string", "maxLength": 200_000}, "help": {"type": "boolean"}}), &[]),
        t("run_javascript", "Change", "Runs JavaScript or TypeScript (types are taken out, not checked) for work with many steps. Every tool here is a function: bim.find_elements({category: 'Doors'}) gives the same answer object. print(...) and the last value come back. No files, no network. It is kept as one change.", true, json!({"code": {"type": "string", "maxLength": 200_000}}), &["code"]),
        t("run_python", "Change", "Runs Python for work with many steps. Every tool here is a function: bim.find_elements(category='Doors') gives the same answer as a dict. print(...) and the last value come back. The language and its common modules, no installed packages; no files, no network. It is kept as one change.", true, json!({"code": {"type": "string", "maxLength": 200_000}}), &["code"]),
        t("list_buttons", "Ask", "Finds buttons of the program by words, for anything the other tools do not cover: what they are called, what they ask for, their options.", false, json!({"words": {"type": "string", "description": "Such as: gable, or railing stair"}, "limit": {"type": "integer", "minimum": 1, "maximum": 1000}}), &[]),
        t("press_button", "Change", "Presses a button of the program on a copy of the project, then clicks, types and uses the window it opens, all in one go: every call starts from the project as it is. Without do it tells what the button waits for and which controls its window has. What changed in the copy is then kept like any other change.", true, crate::buttons::schema(), &["button"]),
        t("create_level", "Change", "Adds a level with its floor plan and ceiling plan.", true, json!({"name": {"type": "string", "minLength": 1}, "elevation": {"type": "number"}}), &["name", "elevation"]),
        t("create_grid", "Change", "Adds grid lines.", true, json!({"lines": {"type": "array", "minItems": 1, "maxItems": 200, "items": {"type": "object", "additionalProperties": false, "required": ["name", "from", "to"], "properties": {"name": {"type": "string"}, "from": p2d, "to": p2d, "through": p2d}}}}), &["lines"]),
        t("create_schedule", "Documents", "Adds a schedule of a category.", true, json!({"category": cat, "name": {"type": "string"}}), &["category"]),
        t("create_sheet", "Documents", "Adds a sheet and puts views on it, side by side.", true, json!({"number": {"type": "string"}, "name": {"type": "string", "minLength": 1}, "views": {"type": "array", "items": {"type": "string"}, "maxItems": 12}}), &["name"]),
        t("add_note", "Documents", "Writes a text note in a view.", true, json!({"view": {"type": "string"}, "at": p2d, "text": {"type": "string", "minLength": 1}, "height": {"type": "number", "exclusiveMinimum": 0, "description": "Letter height on paper in mm"}}), &["view", "at", "text"]),
        t("tag_elements", "Documents", "Tags the doors, windows and rooms of a plan that have no tag yet, or the given elements.", true, json!({"view": {"type": "string"}, "ids": ids}), &["view"]),
        t("render_view", "Look", "A picture of a drawing or of the model from any side, to check your work. Marked elements get a colour and can show their ids.", false, json!({
            "view": {"type": "string", "description": "Name of a view, or sheet number; the first plan when left out"},
            "camera": {"type": "object", "additionalProperties": false, "required": ["from", "to"], "properties": {"from": p3d, "to": p3d, "angle": {"type": "number", "minimum": 10, "maximum": 140}}, "description": "Look through a camera instead"},
            "direction": {"type": "string", "enum": ["north east", "north west", "south east", "south west", "top", "north", "south", "east", "west"], "description": "Look at the whole model from this side instead"},
            "mark": {"type": "array", "maxItems": 20, "items": {"type": "object", "additionalProperties": false, "required": ["ids"], "properties": {"ids": ids, "color": {"type": "string", "description": "Such as #ff0000"}}}},
            "show_ids": {"type": "boolean"}, "grid": {"type": "number", "minimum": 0, "description": "Lines with coordinates every so many mm (plans)"},
            "around": ids, "only": one(&ids, "Show only these"), "hide": {"type": "array", "items": {"type": "string"}, "description": "Categories to leave out"},
            "width": {"type": "integer", "minimum": 200, "maximum": 2400}, "format": {"type": "string", "enum": ["png", "svg"]}}), &[]),
        t("try_start", "Try out", "Starts a trial: from here on your changes go into a copy only you see, until you keep or discard it.", false, json!({}), &[]),
        t("try_changes", "Try out", "What the trial changed so far, with new warnings and clashes.", false, json!({}), &[]),
        t("try_keep", "Try out", "Puts everything the trial changed into the project, as one step.", false, json!({}), &[]),
        t("try_discard", "Try out", "Throws the trial away.", false, json!({}), &[]),
        t("undo_last", "Try out", "Takes back your last kept change, if nothing was changed since.", false, json!({}), &[]),
        t("save_project", "Project", "Saves the project to its own file.", false, json!({}), &[]),
        t("activity_log", "Project", "What was asked and changed so far.", false, json!({"limit": {"type": "integer", "minimum": 1, "maximum": ROWS_MOST}}), &[]),
    ]
}
const DATA_TYPES: [&str; 7] = ["number", "text", "yes_no", "element", "numbers", "texts", "object"];

/// Holds a request against the description of its inputs.
pub fn fits(s: &Value, v: &Value, at: &str) -> Result<(), String> {
    let kinds: Vec<&str> = match &s["type"] {
        Value::String(t) => vec![t],
        Value::Array(l) => l.iter().filter_map(|t| t.as_str()).collect(),
        _ => return Ok(()),
    };
    let is = |t: &str| match t {
        "object" => v.is_object(),
        "array" => v.is_array(),
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        "integer" => v.is_i64() || v.is_u64() || v.as_f64().is_some_and(|x| x.fract() == 0.0),
        _ => v.is_number(),
    };
    let here = if at.is_empty() { "The input".to_string() } else { format!("\"{at}\"") };
    if !kinds.iter().any(|t| is(t)) {
        return Err(format!("{here} must be of type {}", kinds.join(" or ")));
    }
    let inner = |k: &str| if at.is_empty() { k.to_string() } else { format!("{at}.{k}") };
    if let Some(m) = v.as_object() {
        for k in s["required"].as_array().into_iter().flatten().filter_map(|k| k.as_str()) {
            if !m.contains_key(k) {
                return Err(format!("{here} needs \"{k}\""));
            }
        }
        for (k, x) in m {
            match (s["properties"].get(k), &s["additionalProperties"]) {
                (Some(p), _) => fits(p, x, &inner(k))?,
                (None, Value::Bool(false)) => {
                    let known: Vec<&String> = s["properties"].as_object().map(|p| p.keys().collect()).unwrap_or_default();
                    return Err(format!("{here} has no \"{k}\"; it takes: {}", known.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(", ")));
                }
                (None, p @ Value::Object(_)) => fits(p, x, &inner(k))?,
                _ => {}
            }
        }
    }
    if let Some(l) = v.as_array() {
        if s["minItems"].as_u64().is_some_and(|n| (l.len() as u64) < n) || s["maxItems"].as_u64().is_some_and(|n| l.len() as u64 > n) {
            return Err(format!("{here} has {} items; from {} to {} are allowed", l.len(), s["minItems"].as_u64().unwrap_or(0), s["maxItems"].as_u64().map(|x| x.to_string()).unwrap_or("any number".into())));
        }
        for (i, x) in l.iter().enumerate() {
            fits(&s["items"], x, &format!("{at}[{i}]"))?;
        }
    }
    if let Some(t) = v.as_str() {
        let n = t.chars().count() as u64;
        if s["minLength"].as_u64().is_some_and(|m| n < m) || s["maxLength"].as_u64().is_some_and(|m| n > m) {
            return Err(format!("{here} is too {}", if n == 0 { "short" } else { "long" }));
        }
        if let Some(e) = s["enum"].as_array().filter(|e| !e.contains(v)) {
            return Err(format!("{here} must be one of: {}", e.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")));
        }
    }
    if let Some(x) = v.as_f64() {
        if !x.is_finite() || x.abs() > 1.0e12 || s["minimum"].as_f64().is_some_and(|m| x < m) || s["maximum"].as_f64().is_some_and(|m| x > m) || s["exclusiveMinimum"].as_f64().is_some_and(|m| x <= m) {
            return Err(format!("{here} is out of range"));
        }
    }
    Ok(())
}

// ---------- answers ----------

#[derive(Default, Debug)]
pub struct Answer {
    pub value: Value,
    pub png: Option<Vec<u8>>,
}
impl From<Value> for Answer {
    fn from(value: Value) -> Self {
        Answer { value, png: None }
    }
}
/// Where a request starts from.
#[derive(Clone)]
pub struct Snap {
    pub doc: Doc,
    pub level: Id,
    pub view: Id,
    pub sel: Vec<Id>,
    pub scripts: bool,
    /// the project's own scripts that run after each change may run (not while they wait for
    /// the person to let them, in a project from elsewhere)
    pub listen: bool,
}
impl Snap {
    pub fn of(doc: Doc) -> Snap {
        let level = doc.levels.first().map(|l| l.id).unwrap_or(0);
        let view = doc.views.iter().find(|v| v.kind == ViewKind::Plan).or(doc.views.first()).map(|v| v.id).unwrap_or(0);
        Snap { doc, level, view, sel: vec![], scripts: true, listen: true }
    }
}

fn nums(v: &Value) -> Vec<f64> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_f64()).collect()
}
fn flat(v: &Value) -> Option<P2> {
    let n = nums(v);
    (n.len() >= 2).then(|| p2(n[0], n[1]) * MM)
}
fn deep(v: &Value) -> Option<[f64; 3]> {
    let n = nums(v);
    (n.len() >= 2).then(|| [n[0] * MM, n[1] * MM, n.get(2).copied().unwrap_or(0.0) * MM])
}
fn ids_of(v: &Value) -> Vec<Id> {
    let mut seen = HashSet::new();
    v.as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x.max(0.0) as Id).filter(|i| seen.insert(*i)).collect()
}
fn mm1(x: f64) -> f64 {
    (x / MM * 10.0).round() / 10.0
}
fn two(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}
fn spot(p: P2) -> Value {
    json!([mm1(p.x), mm1(p.y)])
}
/// A category by its name, or its name for one ("Wall" for "Walls").
pub fn category(doc: &Doc, name: &str) -> Result<Kind, String> {
    let n = name.trim();
    let plain = |s: &str| s.to_lowercase().trim_end_matches('s').to_string();
    ALL_KINDS.iter().copied().find(|k| k.label().eq_ignore_ascii_case(n)).or_else(|| crate::run::kind_named(doc, n)).or_else(|| crate::run::kind_named(doc, &plain(n).replace(' ', "_"))).or_else(|| ALL_KINDS.iter().copied().find(|k| plain(k.label()) == plain(n))).ok_or_else(|| format!("There is no category \"{n}\". Categories: {}", ALL_KINDS.iter().map(|k| k.label()).collect::<Vec<_>>().join(", ")))
}
fn level_of(s: &Snap, v: &Value) -> Result<Id, String> {
    match v.as_str() {
        None => Ok(s.level),
        Some(n) => s.doc.levels.iter().find(|l| l.name.eq_ignore_ascii_case(n)).map(|l| l.id).ok_or_else(|| format!("There is no level \"{n}\". Levels: {}", s.doc.levels.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(", "))),
    }
}
fn view_named(doc: &Doc, n: &str) -> Result<View, String> {
    let same = |v: &&View| v.name.eq_ignore_ascii_case(n) || (!v.sheet_no.is_empty() && v.sheet_no.eq_ignore_ascii_case(n)) || v.id.to_string() == n;
    doc.views.iter().find(same).cloned().ok_or_else(|| format!("There is no view \"{n}\"; list_views gives them all"))
}
/// Elements that must be there and may be changed.
fn mine(doc: &Doc, ids: &[Id], moves: bool) -> Result<(), String> {
    for i in ids {
        let e = doc.get(*i).ok_or_else(|| format!("There is no element {i}"))?;
        if e.linked {
            return Err(format!("{i} comes from a linked file and cannot be changed here"));
        }
        if moves && e.pinned {
            return Err(format!("{i} is pinned in place; the person has to unpin it first"));
        }
    }
    Ok(())
}
fn span(doc: &Doc, e: &Element) -> Option<([f64; 3], [f64; 3])> {
    let b: Vec<(Vec<P2>, f64, f64)> = if space::solid_kind(e.kind) { space::blocks_of(doc, e) } else { vec![] };
    if b.is_empty() {
        if e.pts.is_empty() || e.kind.geo() == Geo::Hosted {
            return None;
        }
        let (lo, hi) = bounds(&e.pts);
        let z = doc.elev(e.level) + e.off;
        return Some(([lo.x, lo.y, z], [hi.x, hi.y, z]));
    }
    let pts: Vec<P2> = b.iter().flat_map(|x| x.0.iter().copied()).collect();
    let (lo, hi) = bounds(&pts);
    Some(([lo.x, lo.y, b.iter().map(|x| x.1).fold(f64::MAX, f64::min)], [hi.x, hi.y, b.iter().map(|x| x.2).fold(f64::MIN, f64::max)]))
}
fn box_json(doc: &Doc, e: &Element) -> Value {
    span(doc, e).map(|(a, b)| json!([a.map(mm1), b.map(mm1)])).unwrap_or(Value::Null)
}
/// A value as a number where it is one.
fn tidy(s: String) -> Value {
    match s.trim().parse::<f64>() {
        Ok(x) if x.is_finite() && !s.is_empty() && !s.starts_with('0') || s == "0" => json!(x),
        _ => json!(s),
    }
}
fn field(doc: &Doc, e: &Element, f: &str) -> Value {
    match f {
        "Box" => box_json(doc, e),
        "Mark" | "Number" | "Name" | "Text" | "Comments" | "Type" | "Level" => json!(doc.value_of(e, f)),
        _ => tidy(doc.value_of(e, f)),
    }
}
/// Builds an element from its description; nothing is added to the project yet.
pub fn build(s: &mut Snap, v: &Value) -> Result<Element, String> {
    use Kind::*;
    let k = category(&s.doc, v["category"].as_str().unwrap_or(""))?;
    if k.is_anno() || matches!(k, SectionMark | PointCloud | Decal | Part | Opening | Trim | Rebar | RebarArea | AnaMember | AnaPanel | Matchline | PlanRegion | ScopeBox) {
        return Err(format!("{} cannot be made this way", k.label()));
    }
    let level = level_of(s, &v["level"])?;
    // (a category nobody used yet gets its usual types first)
    let first = s.doc.make(k, level, None);
    let ty = match v["type"].as_str() {
        None => None,
        Some(n) => Some(s.doc.types_of(k).iter().find(|t| t.name.eq_ignore_ascii_case(n)).map(|t| t.name.clone()).ok_or_else(|| format!("{} has no type \"{n}\". Types: {}", k.label(), s.doc.types_of(k).iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ")))?),
    };
    let mut e = if ty.is_some() { s.doc.make(k, level, ty.as_deref()) } else { first };
    let len = |n: &str| v[n].as_f64().map(|x| x * MM);
    if let Some(w) = len("width") {
        e.w = w;
    }
    if let Some(h) = len("height") {
        e.h = h;
        if matches!(k, Wall | CurtainWall | Column | StructColumn) {
            e.top = None;
        }
    }
    if let Some(o) = len("offset") {
        e.off = o;
    }
    for (n, to) in [("name", &mut e.text), ("mark", &mut e.mark), ("comments", &mut e.comments)] {
        if let Some(t) = v[n].as_str() {
            *to = t.into();
        }
    }
    let pts: Vec<P2> = v["points"].as_array().into_iter().flatten().filter_map(flat).collect();
    match k.geo() {
        Geo::Hosted => {
            if !pts.is_empty() {
                return Err(format!("{} stand in a wall: give \"host\" and \"along\" rather than points", k.label()));
            }
            let h = v["host"].as_f64().map(|x| x as Id).ok_or_else(|| format!("{} need the \"host\" wall", k.label()))?;
            let w = s.doc.get(h).filter(|w| w.kind == Wall && !w.linked).ok_or_else(|| format!("{h} is not a wall of this project"))?;
            let (at, long) = (len("along").ok_or("Say how far \"along\" the wall its middle is")?, s.doc.length(w));
            if at < e.w * 0.5 - 1e-9 || at > long - e.w * 0.5 + 1e-9 {
                return Err(format!("A width of {} mm does not fit at {} mm along that wall, which is {} mm long", mm1(e.w), mm1(at), mm1(long)));
            }
            e.level = w.level;
            (e.host, e.pts) = (Some(h), vec![p2(at, 0.0)]);
            if let Some(x) = len("sill") {
                if k != Window {
                    return Err("Only windows have a sill".into());
                }
                e.d = x;
            }
        }
        Geo::Line => {
            if pts.len() != 2 || pts[0].dist(pts[1]) < mm(1.0) {
                return Err(format!("{} need two different points", k.label()));
            }
            e.pts = pts;
        }
        Geo::Poly => {
            if pts.len() < 3 || poly_area(&pts).abs() < 1e-4 {
                return Err(format!("{} need three corners or more", k.label()));
            }
            let n = pts.len();
            for i in 0..n {
                for j in i + 2..n {
                    if (i, j) != (0, n - 1) && line_isect(pts[i], pts[i + 1], pts[j], pts[(j + 1) % n]).is_some_and(|x| (1e-9..1.0 - 1e-9).contains(&x.1) && (1e-9..1.0 - 1e-9).contains(&x.2)) {
                        return Err("The outline crosses itself".into());
                    }
                }
            }
            e.pts = ccw(pts);
        }
        _ => {
            if pts.len() != 1 {
                return Err(format!("{} need one point", k.label()));
            }
            e.pts = pts;
            e.rot = v["rotation"].as_f64().unwrap_or(0.0).to_radians();
        }
    }
    Ok(e)
}

/// The elements a search finds.
fn find(s: &Snap, a: &Value) -> Result<Vec<Id>, String> {
    let d = &s.doc;
    let kind = a["category"].as_str().map(|c| category(d, c)).transpose()?;
    let level = a["level"].as_str().map(|_| level_of(s, &a["level"])).transpose()?;
    let mut ids: Vec<Id> = vec![];
    let none = crate::panels::globals(d);
    // the quick conditions first, the ones that need shapes last
    for e in &d.elems {
        let on = || if let (Geo::Hosted, Some(h)) = (e.kind.geo(), e.host.and_then(|h| d.get(h))) { h.level } else { e.level };
        if kind.map(|k| k != e.kind).unwrap_or(e.kind.is_anno()) || level.is_some_and(|l| l != on()) {
            continue;
        }
        if a["with_data"].as_str().is_some_and(|k| !e.data.contains_key(k)) {
            continue;
        }
        if let Some(t) = a["where"].as_str() {
            if !crate::run::meets(d, e, t, &none)? {
                continue;
            }
        }
        ids.push(e.id);
    }
    let part: HashSet<Id> = ids.iter().copied().collect();
    let some = |d: &Doc| Scene::of(&Doc { elems: d.elems.iter().filter(|e| part.contains(&e.id) || e.kind == Kind::Wall || matches!(e.kind, Kind::Door | Kind::Window)).cloned().collect(), ..d.clone() });
    if a["within"].is_object() {
        let b = space::box_block(deep(&a["within"]["min"]).unwrap_or_default(), deep(&a["within"]["max"]).unwrap_or_default());
        let hit: HashSet<Id> = some(d).inside(&b, 0.0, &|i, _| part.contains(&i)).into_iter().collect();
        // (rooms and lines have no body: their points count)
        ids.retain(|i| hit.contains(i) || d.get(*i).is_some_and(|e| !space::solid_kind(e.kind) && e.pts.iter().any(|p| pt_in_poly(*p, &b[0].0))));
    }
    if a["near"].is_object() {
        let (p, far) = (deep(&a["near"]["point"]).unwrap_or_default(), a["near"]["distance"].as_f64().unwrap_or(0.0) * MM);
        let order: HashMap<Id, f64> = some(d).near(p, far).into_iter().collect();
        ids.retain(|i| order.contains_key(i));
        ids.sort_by(|x, y| order[x].total_cmp(&order[y]));
    }
    Ok(ids)
}
fn type_check(doc: &Doc, kind: &str, v: &Value) -> Result<(), String> {
    let s = doc.kit.schemas.get(kind).ok_or_else(|| format!("No data of the kind \"{kind}\" is described yet; use define_data first. Known: {}", doc.kit.schemas.keys().cloned().collect::<Vec<_>>().join(", ")))?;
    for (k, x) in v.as_object().into_iter().flatten() {
        let t = s.get(k).ok_or_else(|| format!("\"{kind}\" has no field \"{k}\"; it has: {}", s.keys().cloned().collect::<Vec<_>>().join(", ")))?;
        let all = |f: &dyn Fn(&Value) -> bool| x.as_array().is_some_and(|l| l.iter().all(f));
        let ok = match t.as_str() {
            "number" => x.is_number(),
            "text" => x.is_string(),
            "yes_no" => x.is_boolean(),
            "element" => x.as_u64().is_some_and(|i| doc.get(i).is_some()),
            "numbers" => all(&|x| x.is_number()),
            "texts" => all(&|x| x.is_string()),
            _ => x.is_object(),
        };
        if !ok {
            return Err(format!("\"{k}\" of \"{kind}\" must be: {t}"));
        }
    }
    Ok(())
}

/// Does what a tool says on the project of the snapshot itself.
pub fn act(s: &mut Snap, name: &str, a: &Value) -> Result<Answer, String> {
    let most = a["limit"].as_u64().unwrap_or(100) as usize;
    Ok(match name {
        "project_summary" => {
            let d = &s.doc;
            let mut by: BTreeMap<&str, usize> = BTreeMap::new();
            d.elems.iter().filter(|e| !e.linked).for_each(|e| *by.entry(e.kind.label()).or_default() += 1);
            let pts: Vec<P2> = d.elems.iter().filter(|e| space::solid_kind(e.kind) && e.kind.geo() != Geo::Hosted).flat_map(|e| e.pts.iter().copied()).collect();
            let size = if pts.is_empty() { Value::Null } else { let (a, b) = bounds(&pts); json!([spot(a), spot(b)]) };
            json!({"name": d.info.name, "units_shown": if d.units == UnitSys::Metric { "metric" } else { "imperial" }, "units_here": "mm, degrees, m2, m3",
                "levels": d.levels.iter().map(|l| json!({"name": l.name, "elevation": mm1(l.elev)})).collect::<Vec<_>>(),
                "elements": by, "from_other_files": d.elems.iter().filter(|e| e.linked).count(), "plan_box": size,
                "views": d.views.len(), "grids": d.grids.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), "warnings": d.warnings().len(),
                "data_kinds": d.kit.schemas, "scripts": d.kit.scripts.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), "selected": s.sel.iter().take(50).collect::<Vec<_>>(),
                "view_in_front": d.view(s.view).map(|v| v.name.as_str())})
            .into()
        }
        "find_elements" => {
            let ids = find(s, a)?;
            let d = &s.doc;
            let skip = a["offset"].as_u64().unwrap_or(0) as usize;
            let f: Vec<String> = match a["fields"].as_array() {
                Some(l) => l.iter().filter_map(|x| x.as_str()).map(|x| x.to_string()).collect(),
                None => ["Type", "Level", "Mark"].map(String::from).to_vec(),
            };
            let rows: Vec<Value> = ids.iter().skip(skip).take(most).filter_map(|i| d.get(*i)).map(|e| [json!(e.id), json!(e.kind.label())].into_iter().chain(f.iter().map(|f| field(d, e, f))).collect()).collect();
            let mut out = json!({"total": ids.len(), "columns": (["id", "Category"].into_iter().map(String::from).chain(f.iter().cloned()).collect::<Vec<_>>()), "rows": rows});
            if skip + most < ids.len() {
                out["next_offset"] = json!(skip + most);
            }
            out.into()
        }
        "get_elements" => {
            let d = &s.doc;
            let mut out = vec![];
            for i in ids_of(&a["ids"]) {
                let e = d.get(i).ok_or_else(|| format!("There is no element {i}"))?;
                let mut m = Map::new();
                m.insert("id".into(), json!(i));
                for f in ["Category", "Type", "Level", "Mark", "Name", "Comments", "Family", "Length", "Width", "Height", "Offset", "Area", "Volume", "Material", "Phase"] {
                    let v = field(d, e, f);
                    if v != json!("") && v != json!(0.0) {
                        m.insert(f.into(), v);
                    }
                }
                if e.kind.geo() == Geo::Hosted {
                    m.insert("along".into(), json!(e.pts.first().map(|p| mm1(p.x))));
                    if e.kind == Kind::Window {
                        m.insert("sill".into(), json!(mm1(e.d)));
                    }
                    if let Some(f) = d.hosted_frame(e) {
                        m.insert("middle".into(), spot(f.0));
                    }
                } else {
                    m.insert("points".into(), e.pts.iter().take(200).map(|p| spot(*p)).collect());
                }
                if e.rot != 0.0 {
                    m.insert("rotation".into(), json!(two(e.rot.to_degrees())));
                }
                m.insert("box".into(), box_json(d, e));
                if let Some(h) = e.host {
                    m.insert("host".into(), json!(h));
                }
                let carries: Vec<Id> = d.elems.iter().filter(|x| x.host == Some(i) && !x.kind.is_anno()).map(|x| x.id).collect();
                for (k, v) in [("carries", json!(carries)), ("own_values", json!(e.props)), ("data", json!(e.data))] {
                    if v != json!([]) && v != json!({}) {
                        m.insert(k.into(), v);
                    }
                }
                for (k, v) in [("pinned", e.pinned), ("from_linked_file", e.linked), ("structural", e.structural), ("demolished", e.demolished)] {
                    if v {
                        m.insert(k.into(), json!(true));
                    }
                }
                if e.kind == Kind::Room && d.room_poly(e).is_none() {
                    m.insert("enclosed".into(), json!(false));
                }
                out.push(Value::Object(m));
            }
            json!({"elements": out}).into()
        }
        "list_types" => match a["category"].as_str() {
            Some(c) => {
                let k = category(&s.doc, c)?;
                // (made once on the side, so that a category nobody used yet lists its usual types)
                let mut d = Doc { elems: vec![], views: vec![], ..s.doc.clone() };
                d.make(k, s.level, None);
                json!({"category": k.label(), "drawn_by": match k.geo() { Geo::Line => "two points", Geo::Poly => "corners", Geo::Hosted => "host wall and distance along it", _ => "one point" },
                    "types": d.types_of(k).iter().map(|t| json!({"name": t.name, "width": mm1(t.w), "height": mm1(t.h), "depth": mm1(t.d), "material": t.material})).collect::<Vec<_>>()})
                .into()
            }
            None => json!({"categories": ALL_KINDS.iter().map(|k| k.label()).collect::<Vec<_>>()}).into(),
        },
        "list_views" => {
            let rows: Vec<Value> = s.doc.views.iter().map(|v| json!([v.id, v.kind.one(), format!("{} {}", v.sheet_no, v.name).trim(), if v.kind.is_plan() { s.doc.level_name(v.level) } else { String::new() }, v.placed.iter().filter_map(|p| s.doc.view(p.view)).map(|x| x.name.as_str()).collect::<Vec<_>>()])).collect();
            json!({"columns": ["id", "kind", "name", "level", "holds"], "rows": rows}).into()
        }
        "read_schedule" => {
            let v = view_named(&s.doc, a["view"].as_str().unwrap_or(""))?;
            if v.kind != ViewKind::Schedule {
                return Err(format!("\"{}\" is not a schedule", v.name));
            }
            let (h, r) = s.doc.schedule(&v);
            json!({"columns": h, "total": r.len(), "rows": r.into_iter().take(most).collect::<Vec<_>>()}).into()
        }
        "cast_ray" => {
            let from = deep(&a["from"]).ok_or("Say where it starts")?;
            let (dir, far) = match (deep(&a["to"]), nums(&a["direction"])) {
                (Some(t), _) => {
                    let d = [0, 1, 2].map(|k| t[k] - from[k]);
                    (d, d.iter().map(|x| x * x).sum::<f64>().sqrt())
                }
                (None, d) if d.len() == 3 && d.iter().any(|x| x.abs() > 1e-9) => ([d[0], d[1], d[2]], mm(1.0e6)),
                _ => return Err("Give \"to\" or a \"direction\"".into()),
            };
            let far = a["max_distance"].as_f64().map(|x| x * MM).unwrap_or(far);
            let kinds: Vec<Kind> = a["categories"].as_array().into_iter().flatten().filter_map(|c| c.as_str()).map(|c| category(&s.doc, c)).collect::<Result<_, _>>()?;
            let hits = Scene::of(&s.doc).ray(from, dir, far, &|_, k| kinds.is_empty() || kinds.contains(&k));
            let n = if a["all"] == json!(true) { most } else { 1 };
            json!({"clear": hits.is_empty(), "hits": hits.iter().take(n).map(|h| json!({"id": h.id, "category": h.kind.label(), "distance": mm1(h.dist), "point": h.at.map(mm1)})).collect::<Vec<_>>()}).into()
        }
        "room_graph" => {
            let l = level_of(s, &a["level"])?;
            let d = &s.doc;
            let up = d.level_above(l).map(|x| x.elev - d.elev(l)).unwrap_or(mm(2400.0));
            let rooms = space::places(d, l);
            let open = |id: Id, g: &BTreeMap<(Id, Id), space::Beside>| -> Vec<Id> { g.iter().filter(|x| x.0 .0 == id || x.0 .1 == id).flat_map(|x| x.1.doors.iter().copied()).collect() };
            let g = space::beside(d, l);
            let list: Vec<Value> = rooms.iter().filter_map(|r| Some((r, d.get(r.id)?))).map(|(r, e)| {
                let (area, around) = d.room_size(e).unwrap_or((poly_area(&r.poly).abs(), poly_perimeter(&r.poly)));
                json!({"id": r.id, "name": e.text, "number": e.mark, "area": two(area * 0.09290304), "perimeter": mm1(around), "height": mm1(up), "wall_area": two(around * up * 0.09290304), "doors": open(r.id, &g)})
            }).collect();
            let links: Vec<Value> = g.iter().map(|((a, b), x)| json!({"rooms": [a, b], "wall_between": mm1(x.wall), "open_between": mm1(x.open), "doors": x.doors})).collect();
            let lost: Vec<Id> = d.elems.iter().filter(|e| e.kind == Kind::Room && e.level == l && !rooms.iter().any(|r| r.id == e.id)).map(|e| e.id).collect();
            json!({"level": d.level_name(l), "rooms": list, "side_by_side": links, "not_enclosed": lost}).into()
        }
        "find_room" => {
            let l = level_of(s, &a["level"])?;
            let r = space::place_at(&space::places(&s.doc, l), flat(&a["point"]).ok_or("Give a point")?);
            json!({"level": s.doc.level_name(l), "room": r.and_then(|i| s.doc.get(i)).map(|e| json!({"id": e.id, "name": e.text, "number": e.mark}))}).into()
        }
        "walking_route" => {
            let l = level_of(s, &a["level"])?;
            let long = |w: &[P2]| w.windows(2).map(|x| x[0].dist(x[1])).sum::<f64>();
            let way = |w: &[P2]| json!({"length": mm1(long(w)), "seconds": (long(w) / crate::more::WALK_SPEED).ceil(), "points": w.iter().map(|p| spot(*p)).collect::<Vec<_>>()});
            match (flat(&a["from"]), flat(&a["to"])) {
                (Some(x), Some(y)) => json!({"route": s.doc.path_of_travel(l, x, y).map(|w| way(&w))}).into(),
                (None, None) => {
                    let rows: Vec<Value> = crate::reports::ways_out(&s.doc, l).into_iter().map(|(r, b)| json!({"room": r, "name": s.doc.get(r).map(|e| e.text.clone()), "exit_door": b.as_ref().map(|b| b.0), "route": b.map(|b| way(&b.1))})).collect();
                    json!({"level": s.doc.level_name(l), "ways_out": rows}).into()
                }
                _ => return Err("Give both \"from\" and \"to\", or neither".into()),
            }
        }
        "check_space" => {
            let wide = a["clearance"].as_f64().unwrap_or(0.0) * MM;
            let hair = if wide > 0.0 { 0.0 } else { mm(5.0) };
            let grow = |b: Vec<(Vec<P2>, f64, f64)>| -> Vec<(Vec<P2>, f64, f64)> {
                if wide <= 0.0 {
                    return b;
                }
                b.into_iter()
                    .map(|(p, z0, z1)| {
                        let m = poly_centroid(&p);
                        // (each corner goes out far enough that every side moves by the clearance)
                        let n = p.len();
                        let p = ccw(p);
                        let out = (0..n).map(|i| {
                            let (u, v) = ((p[i] - p[(i + n - 1) % n]).norm(), (p[(i + 1) % n] - p[i]).norm());
                            let q = p[i] - (u.perp() + v.perp()) * (wide / (1.0 + u.dot(v)).max(0.2));
                            if q.x.is_finite() && q.y.is_finite() { q } else { m }
                        }).collect();
                        (out, z0 - wide, z1 + wide)
                    })
                    .collect()
            };
            let name = |s: &Snap, l: Vec<Id>| -> Vec<Value> { l.iter().filter_map(|i| s.doc.get(*i)).map(|e| json!({"id": e.id, "what": name_of(&s.doc, e)})).collect() };
            let scene = Scene::of(&s.doc);
            let mut rows = vec![];
            if let (Some(x), Some(y)) = (deep(&a["min"]), deep(&a["max"])) {
                rows.push(json!({"of": "box", "in_the_way": name(s, scene.inside(&grow(space::box_block(x, y)), hair, &|_, _| true))}));
            }
            for i in ids_of(&a["ids"]) {
                let e = s.doc.get(i).ok_or_else(|| format!("There is no element {i}"))?;
                let l = if wide > 0.0 { scene.inside(&grow(space::blocks_of(&s.doc, e)), hair, &|x, _| x != i && Some(x) != e.host && s.doc.get(x).and_then(|y| y.host) != Some(i)) } else { scene.hits_with(&s.doc, i, hair) };
                rows.push(json!({"of": i, "in_the_way": name(s, l)}));
            }
            for (n, v) in a["elements"].as_array().into_iter().flatten().enumerate() {
                let e = build(s, v).map_err(|w| format!("elements[{n}]: {w}"))?;
                let l = scene.inside(&grow(space::blocks_of(&s.doc, &e)), hair, &|x, _| Some(x) != e.host);
                rows.push(json!({"of": format!("elements[{n}]"), "in_the_way": name(s, l)}));
            }
            if rows.is_empty() {
                return Err("Give a box (min and max), ids or elements".into());
            }
            json!({"free": rows.iter().all(|r| r["in_the_way"] == json!([])), "checked": rows}).into()
        }
        "trace_connections" => {
            let i = a["id"].as_f64().unwrap_or(0.0) as Id;
            let e = s.doc.get(i).ok_or_else(|| format!("There is no element {i}"))?;
            let j = space::joined(&s.doc, i);
            let say = |i: &Id| json!({"id": i, "what": s.doc.get(*i).map(|e| name_of(&s.doc, e))});
            json!({"id": i, "what": name_of(&s.doc, e), "set_in": j.host.as_ref().map(say), "carries": j.carries.iter().map(say).collect::<Vec<_>>(),
                "runs": j.runs.iter().map(|(k, up, down, n)| json!({"of": k.label(), "things_in_it": n, "up_to_the_machine": up.iter().map(say).collect::<Vec<_>>(), "fed_through_it": down.iter().take(ROWS_MOST).map(say).collect::<Vec<_>>()})).collect::<Vec<_>>()})
            .into()
        }
        "check_model" => {
            let w = s.doc.warnings();
            let mut out = json!({"warnings_in_all": w.len(), "warnings": w.iter().take(most).map(|(t, i)| json!({"text": t, "ids": i})).collect::<Vec<_>>()});
            if a["clashes"] != json!(false) {
                let c = interference(&s.doc);
                out["clashes_in_all"] = json!(c.len());
                out["clashes"] = c.iter().take(most).map(|x| json!({"ids": [x.0, x.1], "text": x.2})).collect();
            }
            out.into()
        }
        "create_elements" => {
            let mut made = vec![];
            for (n, v) in a["elements"].as_array().into_iter().flatten().enumerate() {
                let e = build(s, v).map_err(|w| format!("elements[{n}]: {w}"))?;
                made.push(e.id);
                s.doc.elems.push(e);
            }
            json!({"ids": made}).into()
        }
        "set_values" => {
            let mut n = 0;
            for c in a["changes"].as_array().into_iter().flatten() {
                let ids = ids_of(&c["ids"]);
                mine(&s.doc, &ids, false)?;
                for (f, v) in c["values"].as_object().into_iter().flatten() {
                    let words = match v {
                        Value::String(t) => t.clone(),
                        Value::Number(_) => format!("{}", (v.as_f64().unwrap_or(0.0) * 1.0e4).round() / 1.0e4),
                        Value::Bool(b) => if *b { "Yes" } else { "No" }.into(),
                        Value::Null => String::new(),
                        _ => return Err(format!("{f} must be words or a number")),
                    };
                    for i in &ids {
                        if s.doc.get(*i).is_some_and(|e| e.pinned && f == "Offset") {
                            return Err(format!("{i} is pinned in place; the person has to unpin it first"));
                        }
                        if !crate::run::set_value(&mut s.doc, *i, f, &words) {
                            return Err(format!("{f} of {i} cannot be set to \"{words}\""));
                        }
                        n += 1;
                    }
                }
            }
            json!({"values_written": n}).into()
        }
        "move_elements" => {
            let mut ids = ids_of(&a["ids"]);
            mine(&s.doc, &ids, true)?;
            // what sits on them goes along
            let set: HashSet<Id> = ids.iter().copied().collect();
            ids.extend(s.doc.elems.iter().filter(|e| !set.contains(&e.id) && !e.kind.is_anno() && e.kind.geo() != Geo::Hosted && e.host.is_some_and(|h| set.contains(&h))).map(|e| e.id));
            let by = deep(&a["by"]).unwrap_or([0.0; 3]);
            let turn = a["rotate"].as_f64().unwrap_or(0.0).to_radians();
            if by == [0.0; 3] && turn == 0.0 {
                return Err("Give \"by\" or \"rotate\"".into());
            }
            let around = flat(&a["about"]).unwrap_or_else(|| {
                let p: Vec<P2> = ids.iter().filter_map(|i| s.doc.get(*i)).map(|e| s.doc.spot_of(e)).collect();
                let (x, y) = bounds(&p);
                x.lerp(y, 0.5)
            });
            let copies = a["copies"].as_u64().unwrap_or(0);
            if copies as usize * ids.len() > MAKE_MOST {
                return Err(format!("That makes more than {MAKE_MOST} things at once"));
            }
            let mut made = vec![];
            for step in if copies > 0 { 1..=copies } else { 1..=1 } {
                let k = step as f64;
                let these = if copies > 0 {
                    // doors and windows go with their wall; copied alone they stay in it
                    let set: HashSet<Id> = ids.iter().copied().collect();
                    let from: Vec<Element> = s.doc.elems.iter().filter(|e| set.contains(&e.id) || (e.kind.geo() == Geo::Hosted && e.host.is_some_and(|h| set.contains(&h)))).cloned().collect();
                    let new: HashMap<Id, Id> = from.iter().map(|e| (e.id, s.doc.new_id())).collect();
                    for mut e in from {
                        e.id = new[&e.id];
                        e.host = e.host.map(|h| new.get(&h).copied().unwrap_or(h));
                        (e.group, e.file_id) = (0, 0);
                        s.doc.elems.push(e);
                    }
                    let l: Vec<Id> = ids.iter().map(|i| new[i]).collect();
                    made.extend(new.values().copied());
                    l
                } else {
                    ids.clone()
                };
                if turn != 0.0 {
                    for i in &these {
                        let e = s.doc.get_mut(*i).unwrap();
                        if e.kind.geo() == Geo::Hosted {
                            continue;
                        }
                        let t = turn * k;
                        e.pts.iter_mut().chain(e.outline.iter_mut()).chain(e.cuts.iter_mut().flat_map(|c| c.pts.iter_mut())).for_each(|p| *p = p.rot_about(around, t));
                        for p in &mut e.p3 {
                            let q = p2(p[0], p[1]).rot_about(around, t);
                            (p[0], p[1]) = (q.x, q.y);
                        }
                        e.rot += t;
                    }
                }
                s.doc.shift(&these, p2(by[0], by[1]) * k);
                for i in &these {
                    let slide = s.doc.get(*i).filter(|e| e.kind.geo() == Geo::Hosted).and_then(|e| s.doc.hosted_frame(e)).map(|f| f.1.dot(p2(by[0], by[1])) * k);
                    let e = s.doc.get_mut(*i).unwrap();
                    match slide {
                        Some(x) => {
                            e.pts.iter_mut().for_each(|p| p.x += x);
                            if e.kind == Kind::Window { e.d += by[2] * k } else { e.off += by[2] * k }
                        }
                        None => e.off += by[2] * k,
                    }
                }
            }
            made.sort();
            (if copies > 0 { json!({"ids": made}) } else { json!({"moved": ids.len()}) }).into()
        }
        "delete_elements" => {
            let ids = ids_of(&a["ids"]);
            mine(&s.doc, &ids, true)?;
            let before = s.doc.elems.len();
            s.doc.remove(&ids);
            json!({"deleted": before - s.doc.elems.len()}).into()
        }
        "define_data" => {
            let k = a["kind"].as_str().unwrap_or("").to_string();
            let f: BTreeMap<String, String> = a["fields"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
            if let Some(old) = s.doc.kit.schemas.get(&k) {
                let used = s.doc.elems.iter().filter_map(|e| e.data.get(&k)).flat_map(|d| d.as_object().into_iter().flatten().map(|x| x.0.clone())).collect::<BTreeSet<_>>();
                if let Some(x) = used.iter().find(|x| f.get(*x) != old.get(*x)) {
                    return Err(format!("\"{x}\" of \"{k}\" is in use, so it cannot change"));
                }
            }
            s.doc.kit.schemas.insert(k.clone(), f);
            json!({"defined": k}).into()
        }
        "store_data" => {
            let (ids, k) = (ids_of(&a["ids"]), a["kind"].as_str().unwrap_or("").to_string());
            mine(&s.doc, &ids, false)?;
            type_check(&s.doc, &k, &a["data"])?;
            for i in &ids {
                let e = s.doc.get_mut(*i).unwrap();
                if a["data"].is_null() {
                    e.data.remove(&k);
                } else {
                    e.data.insert(k.clone(), a["data"].clone());
                }
            }
            json!({"stored_on": ids.len()}).into()
        }
        "run_script" => {
            if a["help"] == json!(true) {
                return Ok(json!({"help": crate::run::HELP, "examples": crate::run::EXAMPLES.iter().map(|e| e.1).collect::<Vec<_>>()}).into());
            }
            let code = a["code"].as_str().ok_or("Give the \"code\"")?;
            if !s.scripts {
                return Err("The person switched scripts off".into());
            }
            let r = crate::run::run(&mut s.doc, s.level, &s.sel, code, &BTreeMap::new())?;
            json!({"said": r.said, "results": r.results.into_iter().collect::<BTreeMap<_, _>>(), "ids": r.made}).into()
        }
        "run_javascript" => {
            if !s.scripts {
                return Err("The person switched scripts off".into());
            }
            let r = crate::js::run(s, a["code"].as_str().unwrap_or(""), &BTreeMap::new())?;
            json!({"said": r.said, "value": r.value}).into()
        }
        "run_python" => {
            if !s.scripts {
                return Err("The person switched scripts off".into());
            }
            let code = a["code"].as_str().unwrap_or("");
            let r = if crate::py::is_py(code) { crate::js::run(s, code, &BTreeMap::new())? } else { crate::js::run(s, &format!("# python\n{code}"), &BTreeMap::new()).map_err(|e| crate::py::line_before(&e))? };
            json!({"said": r.said, "value": r.value}).into()
        }
        "list_buttons" => crate::buttons::list(a).into(),
        "press_button" => crate::buttons::press(s, a)?,
        "create_level" => {
            let (n, z) = (a["name"].as_str().unwrap_or(""), a["elevation"].as_f64().unwrap_or(0.0) * MM);
            if s.doc.levels.iter().any(|l| l.name.eq_ignore_ascii_case(n) || (l.elev - z).abs() < mm(1.0)) {
                return Err("There is a level with that name or at that height already".into());
            }
            json!({"id": s.doc.add_level(n, z, true)}).into()
        }
        "create_grid" => {
            let mut made = vec![];
            for g in a["lines"].as_array().into_iter().flatten() {
                let n = g["name"].as_str().unwrap_or("");
                let (Some(x), Some(y)) = (flat(&g["from"]), flat(&g["to"])) else { continue };
                if s.doc.grids.iter().any(|g| g.name == n) {
                    return Err(format!("There is a grid \"{n}\" already"));
                }
                if x.dist(y) < mm(1.0) {
                    return Err(format!("Grid \"{n}\" needs two different points"));
                }
                let id = s.doc.new_id();
                s.doc.grids.push(Grid { id, name: n.into(), file_id: 0, a: x, b: y, mid: flat(&g["through"]).filter(|m| seg_dist(*m, x, y) > mm(1.0)), words: vec![] });
                made.push(id);
            }
            json!({"ids": made}).into()
        }
        "create_schedule" => {
            let k = category(&s.doc, a["category"].as_str().unwrap_or(""))?;
            let name = a["name"].as_str().map(String::from).unwrap_or_else(|| format!("{} Schedule", k.label().trim_end_matches('s')));
            if s.doc.views.iter().any(|v| v.name == name) {
                return Err(format!("There is a view \"{name}\" already"));
            }
            let id = s.doc.new_id();
            let mut v = View { id, kind: ViewKind::Schedule, name: name.clone(), sched_kind: Some(k), ..Default::default() };
            s.doc.give_columns(&mut v);
            s.doc.views.push(v);
            json!({"id": id, "name": name}).into()
        }
        "create_sheet" => {
            let last = s.doc.views.iter().filter(|x| x.kind == ViewKind::Sheet).map(|x| x.sheet_no.clone()).max().unwrap_or_else(|| "A100".into());
            let no = a["number"].as_str().map(String::from).unwrap_or_else(|| crate::app::next_name(&last));
            if s.doc.views.iter().any(|v| v.sheet_no == no) {
                return Err(format!("There is a sheet {no} already"));
            }
            let mut v = View { id: s.doc.new_id(), kind: ViewKind::Sheet, name: a["name"].as_str().unwrap_or("").into(), sheet_no: no.clone(), scale: 1.0, ..Default::default() };
            let names: Vec<&str> = a["views"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
            let (w, h) = crate::render::sheet_paper(&s.doc, &v);
            // in rows of up to three, from the top left, clear of the title block on the right
            let across = names.len().clamp(1, 3).min(if names.len() == 4 { 2 } else { 3 });
            let down = names.len().div_ceil(across).max(1);
            for (i, n) in names.iter().enumerate() {
                let x = view_named(&s.doc, n)?;
                if x.kind == ViewKind::Sheet {
                    return Err(format!("\"{n}\" is a sheet itself"));
                }
                let at = p2(w * 0.82 * ((i % across) as f64 + 0.5) / across as f64, h * (1.0 - ((i / across) as f64 + 0.5) / down as f64));
                let id = s.doc.new_id();
                v.placed.push(Placed { id, view: x.id, pos: at, anchor: None, label: None });
            }
            let id = v.id;
            s.doc.views.push(v);
            json!({"id": id, "number": no}).into()
        }
        "add_note" => {
            let v = view_named(&s.doc, a["view"].as_str().unwrap_or(""))?;
            if matches!(v.kind, ViewKind::Schedule | ViewKind::ThreeD) {
                return Err("Notes go into plans, elevations, sections, drafting views and sheets".into());
            }
            let mut e = s.doc.make(Kind::Text, v.level, None);
            (e.view, e.text, e.pts) = (Some(v.id), a["text"].as_str().unwrap_or("").into(), vec![flat(&a["at"]).ok_or("Say where")?]);
            if let Some(h) = a["height"].as_f64() {
                e.h = h * MM;
            }
            let id = e.id;
            s.doc.elems.push(e);
            json!({"id": id}).into()
        }
        "tag_elements" => {
            let v = view_named(&s.doc, a["view"].as_str().unwrap_or(""))?;
            if !v.kind.is_plan() {
                return Err("Tags go into plans".into());
            }
            let has: HashSet<Id> = s.doc.elems.iter().filter(|e| e.kind == Kind::Tag && e.view == Some(v.id)).filter_map(|e| e.host).collect();
            let want = ids_of(&a["ids"]);
            mine(&s.doc, &want, false)?;
            let d = &s.doc;
            let on = |e: &Element| e.host.filter(|_| e.kind.geo() == Geo::Hosted).and_then(|h| d.get(h)).map(|h| h.level).unwrap_or(e.level);
            let todo: Vec<(Id, P2)> = d
                .elems
                .iter()
                .filter(|e| !has.contains(&e.id) && !e.kind.is_anno() && if want.is_empty() { matches!(e.kind, Kind::Door | Kind::Window | Kind::Room) && on(e) == v.level } else { want.contains(&e.id) })
                .map(|e| (e.id, d.hosted_frame(e).filter(|_| e.kind.geo() == Geo::Hosted).map(|(c, _, n, hw)| c + n * (hw + mm(500.0))).unwrap_or(d.spot_of(e))))
                .collect();
            for (h, p) in &todo {
                let mut t = s.doc.make(Kind::Tag, v.level, None);
                (t.view, t.host, t.pts) = (Some(v.id), Some(*h), vec![*p]);
                s.doc.elems.push(t);
            }
            json!({"tagged": todo.len()}).into()
        }
        "render_view" => return look(s, a),
        _ => return Err(format!("There is no tool \"{name}\"")),
    })
}
/// A picture of a view, or of the model from a side or through a camera.
fn look(s: &Snap, a: &Value) -> Result<Answer, String> {
    let d = &s.doc;
    let mut v = match a["view"].as_str() {
        Some(n) => view_named(d, n)?,
        None => d.view(s.view).filter(|v| v.kind != ViewKind::Schedule).or(d.views.iter().find(|v| v.kind == ViewKind::Plan)).cloned().ok_or("There is no view to show")?,
    };
    let free = || View { id: u64::MAX, kind: ViewKind::ThreeD, name: "look".into(), scale: 100.0, style: 2, detail: 1, ..Default::default() };
    if a["camera"].is_object() {
        let c = &a["camera"];
        v = free();
        v.kit.eye = Some(crate::kit::Eye { pos: deep(&c["from"]).unwrap_or_default(), target: deep(&c["to"]).unwrap_or_default(), fov: c["angle"].as_f64().unwrap_or(60.0), path: vec![], frame: 0, frames: 0 });
    } else if let Some(w) = a["direction"].as_str() {
        v = free();
        let q = std::f64::consts::FRAC_PI_4;
        // (the turn is where one looks to; one stands on the side that is named)
        (v.yaw, v.pitch) = match w {
            "north east" => (-3.0 * q, 0.6),
            "north west" => (-q, 0.6),
            "south east" => (3.0 * q, 0.6),
            "south west" => (q, 0.6),
            "top" => (2.0 * q, 2.0 * q - 1e-4),
            "north" => (-2.0 * q, 0.0),
            "south" => (2.0 * q, 0.0),
            "east" => (4.0 * q, 0.0),
            _ => (0.0, 0.0),
        };
    }
    for c in a["hide"].as_array().into_iter().flatten().filter_map(|c| c.as_str()) {
        v.hidden_kinds.insert(category(d, c)?);
    }
    let hide = Hide { isolate: ids_of(&a["only"]), ..Default::default() };
    let prims = view_prims(d, &v, &hide);
    if prims.is_empty() {
        return Err(format!("\"{}\" has nothing to show", v.name));
    }
    if a["format"] == json!("svg") {
        return Ok(json!({"view": v.name, "svg": crate::export::svg(&prims, d.units)}).into());
    }
    let mut x = paint::Extras { numbers: a["show_ids"] == json!(true), ..Default::default() };
    const TONES: [[u8; 3]; 6] = [[220, 30, 40], [20, 110, 220], [20, 150, 60], [230, 130, 0], [150, 50, 190], [0, 150, 160]];
    for (n, m) in a["mark"].as_array().into_iter().flatten().enumerate() {
        let c = match m["color"].as_str() {
            Some(c) => {
                let h = c.trim_start_matches('#');
                let p = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok());
                let (Some(r), Some(g), Some(b), 6) = (p(0), p(2), p(4), h.len()) else { return Err(format!("\"{c}\" is not a colour such as #ff0000")) };
                [r, g, b]
            }
            None => TONES[n % TONES.len()],
        };
        x.marks.extend(ids_of(&m["ids"]).into_iter().map(|i| (i, c)));
    }
    if v.kind.is_plan() {
        x.grid = a["grid"].as_f64().unwrap_or(0.0) * MM;
    }
    let around = ids_of(&a["around"]);
    if !around.is_empty() {
        let near: Vec<_> = prims.iter().filter(|p| around.contains(&p.id)).cloned().collect();
        let (lo, hi) = crate::render::prims_bbox(&near).ok_or("None of those show in this view")?;
        let room = ((hi.x - lo.x).max(hi.y - lo.y) * 0.4).max(mm(800.0));
        x.part = Some((lo - p2(room, room), hi + p2(room, room)));
    } else if v.kit.eye.is_some() {
        // what a camera sees is wider than what its frame shows
        let pm = v.scale * MM;
        x.part = Some((p2(-75.0, -56.25) * pm, p2(75.0, 56.25) * pm));
    }
    let img = paint::paint(d, &prims, v.scale.max(1.0) * MM, a["width"].as_u64().unwrap_or(1100) as u32, &x).ok_or("There is nothing to show")?;
    let seen: HashSet<Id> = prims.iter().map(|p| p.id).collect();
    let missing: Vec<Id> = x.marks.keys().copied().filter(|i| !seen.contains(i)).collect();
    Ok(Answer { value: json!({"view": v.name, "size": [img.width(), img.height()], "marked_but_not_seen": missing}), png: Some(paint::png(&img)) })
}

// ---------- a request from start to end ----------

/// The project a request is about: a file on its own, or the one in the window.
pub trait Host {
    fn snap(&mut self) -> Result<Snap, String>;
    fn desk(&self) -> Arc<Mutex<Desk>>;
    /// Keeps a change the rules let through; `ask`: the person has to agree first.
    /// Gives `None` when the project was changed meanwhile and the request has to run again.
    fn keep(&mut self, tool: &str, base: &Doc, next: Doc, diff: &Diff, ask: bool) -> Result<Option<String>, String>;
    fn undo(&mut self) -> Result<String, String>;
    fn save(&mut self) -> Result<String, String>;
}
/// Warnings that were not there before.
fn fresh(a: &Doc, b: &Doc) -> Vec<(String, Vec<Id>)> {
    let old: HashSet<(String, Vec<Id>)> = a.warnings().into_iter().collect();
    b.warnings().into_iter().filter(|w| !old.contains(w)).collect()
}
fn warn_json(w: &[(String, Vec<Id>)]) -> Value {
    w.iter().take(50).map(|(t, i)| json!({"text": t, "ids": i})).collect()
}
/// Answers one request and writes it down.
pub fn call(h: &mut dyn Host, name: &str, args: &Value) -> Result<Answer, String> {
    let desk = h.desk();
    let mut kept = false;
    let r = answer(h, name, args, &mut kept);
    let came = match &r {
        Ok(a) => a.value.get("changes").map(|c| c.to_string()).unwrap_or_else(|| "answered".into()),
        Err(e) => e.clone(),
    };
    if let Ok(mut d) = desk.lock() {
        d.note(name, args, &came, kept);
    }
    r
}
fn answer(h: &mut dyn Host, name: &str, args: &Value, kept: &mut bool) -> Result<Answer, String> {
    let empty = json!({});
    let args = if args.is_null() { &empty } else { args };
    let list = tools();
    let tool = list.iter().find(|t| t.name == name).ok_or_else(|| format!("There is no tool \"{name}\""))?;
    fits(&tool.schema, args, "")?;
    let desk = h.desk();
    let lock = || desk.lock().map_err(|_| "The record of this sitting is broken".to_string());
    match name {
        "try_start" => {
            let s = h.snap()?;
            let mut d = lock()?;
            if d.trial.is_some() {
                return Err("A trial is open already: keep or discard it first".into());
            }
            d.trial = Some(Box::new((s.doc.clone(), s.doc)));
            return Ok(json!({"trial": "open"}).into());
        }
        "try_changes" => {
            let t = lock()?.trial.clone().ok_or("No trial is open")?;
            let d = Diff::of(&t.0, &t.1);
            let old: HashSet<String> = interference(&t.0).into_iter().map(|c| format!("{:?}", (c.0, c.1))).collect();
            let clash: Vec<Value> = interference(&t.1).into_iter().filter(|c| !old.contains(&format!("{:?}", (c.0, c.1)))).take(50).map(|c| json!({"ids": [c.0, c.1], "text": c.2})).collect();
            return Ok(json!({"changes": d.json(), "new_warnings": warn_json(&fresh(&t.0, &t.1)), "new_clashes": clash}).into());
        }
        "try_discard" => {
            lock()?.trial.take().ok_or("No trial is open")?;
            return Ok(json!({"trial": "thrown away"}).into());
        }
        "try_keep" => {
            let t = lock()?.trial.clone().ok_or("No trial is open")?;
            let d = Diff::of(&t.0, &t.1);
            if !d.none() {
                let ask = lock()?.judge(&d)?;
                if h.keep("try_keep", &t.0, t.1, &d, ask)?.is_none() {
                    return Err("The project was changed since the trial began, so the trial no longer fits. Discard it and start again.".into());
                }
                *kept = true;
            }
            lock()?.trial = None;
            return Ok(json!({"trial": "kept", "changes": d.json()}).into());
        }
        "undo_last" => {
            if lock()?.allow == Allow::Look {
                return Err("The person only allows looking at the project".into());
            }
            return h.undo().map(|w| json!({"undone": w}).into());
        }
        "save_project" => {
            if lock()?.allow == Allow::Look {
                return Err("The person only allows looking at the project".into());
            }
            return h.save().map(|w| json!({"saved": w}).into());
        }
        "activity_log" => {
            let n = args["limit"].as_u64().unwrap_or(50) as usize;
            let d = lock()?;
            return Ok(json!({"entries": d.log.iter().rev().take(n).collect::<Vec<_>>()}).into());
        }
        _ => {}
    }
    for _ in 0..3 {
        let mut s = h.snap()?;
        let trial = lock()?.trial.as_ref().map(|t| t.1.clone());
        let in_trial = trial.is_some();
        if let Some(t) = trial {
            s.doc = t;
        }
        if !tool.changes {
            let mut out = act(&mut s, name, args)?;
            if name == "project_summary" {
                let d = lock()?;
                out.value["allowed"] = json!(Allow::EACH.iter().find(|x| x.0 == d.allow).map(|x| x.2));
                out.value["person_is_asked"] = json!(Ask::EACH.iter().find(|x| x.0 == d.ask).map(|x| x.1));
                out.value["trial_open"] = json!(in_trial);
            }
            return Ok(out);
        }
        let base = s.doc.clone();
        let mut out = act(&mut s, name, args)?;
        settle(&mut s.doc);
        let heard = if s.scripts && s.listen { s.doc.on_change(&base.elems) } else { vec![] };
        let d = Diff::of(&base, &s.doc);
        let w = fresh(&base, &s.doc);
        out.value["changes"] = d.json();
        if !w.is_empty() {
            out.value["new_warnings"] = warn_json(&w);
        }
        if !heard.is_empty() {
            out.value["scripts_of_the_project"] = json!(heard);
        }
        let no = |mut out: Answer, why: &str| {
            (out.value["kept"], out.value["why"]) = (json!(false), json!(why));
            Ok(out)
        };
        if args["dry_run"] == json!(true) {
            return no(out, "dry run");
        }
        if args["if_warnings"] == json!("undo") && !w.is_empty() {
            return no(out, "it causes new warnings");
        }
        if d.none() {
            return no(out, "nothing changed");
        }
        if in_trial {
            let mut k = lock()?;
            match &mut k.trial {
                Some(t) => t.1 = s.doc,
                None => return Err("The trial was closed meanwhile".into()),
            }
            out.value["kept"] = json!("in the trial");
            return Ok(out);
        }
        let ask = lock()?.judge(&d)?;
        if let Some(how) = h.keep(name, &base, s.doc, &d, ask)? {
            *kept = true;
            out.value["kept"] = json!(true);
            if !how.is_empty() {
                out.value["note"] = json!(how);
            }
            return Ok(out);
        }
    }
    Err("The project keeps changing; try again in a moment".into())
}
/// What follows a change: shapes of families, dimensions.
pub fn settle(d: &mut Doc) {
    d.families_follow();
    d.follow_dims();
}

// ---------- a file on its own ----------

/// A project file without a window.
pub struct Alone {
    pub doc: Doc,
    pub path: Option<std::path::PathBuf>,
    pub desk: Arc<Mutex<Desk>>,
    pub undo: Vec<Doc>,
}
impl Host for Alone {
    fn snap(&mut self) -> Result<Snap, String> {
        // (the project's own scripts react to changes only when the same ones ran on this
        // computer before, as in the window)
        let known = crate::app::App::scripts_mark(&self.doc).is_none_or(|m| crate::panels::Opts::load().known.contains(&m));
        Ok(Snap { listen: known, ..Snap::of(self.doc.clone()) })
    }
    fn desk(&self) -> Arc<Mutex<Desk>> {
        self.desk.clone()
    }
    fn keep(&mut self, _: &str, base: &Doc, next: Doc, _: &Diff, ask: bool) -> Result<Option<String>, String> {
        if ask {
            return Err("Not kept: nobody can be asked here. Open the project in BIMCraft's window, or start without asking.".into());
        }
        if *base != self.doc {
            return Ok(None);
        }
        self.undo.push(std::mem::replace(&mut self.doc, next));
        if self.undo.len() > 30 {
            self.undo.remove(0);
        }
        Ok(Some("In memory; save_project writes it to the file.".into()))
    }
    fn undo(&mut self) -> Result<String, String> {
        self.doc = self.undo.pop().ok_or("There is nothing to take back")?;
        Ok("the last change".into())
    }
    fn save(&mut self) -> Result<String, String> {
        let p = self.path.as_ref().ok_or("This project has no BIMCraft file of its own yet")?;
        let text = serde_json::to_string_pretty(&self.doc).map_err(|e| e.to_string())?;
        // (written beside it first, so that a full disk never spoils the project)
        let side = p.with_extension("bimcraft.new");
        std::fs::write(&side, text).and_then(|_| std::fs::rename(&side, p)).map_err(|e| format!("Could not save: {e}"))?;
        Ok(p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alone(allow: Allow) -> Alone {
        Alone { doc: Doc::sample(), path: None, desk: Arc::new(Mutex::new(Desk { allow, ask: Ask::Never, ..Default::default() })), undo: vec![] }
    }
    fn ask(h: &mut Alone, name: &str, a: Value) -> Value {
        call(h, name, &a).unwrap_or_else(|e| panic!("{name}: {e}")).value
    }

    #[test]
    fn every_tool_describes_itself_and_refuses_odd_input() {
        let l = tools();
        let names: BTreeSet<&str> = l.iter().map(|t| t.name).collect();
        assert_eq!(names.len(), l.len());
        let mut h = alone(Allow::Look);
        for t in &l {
            assert!(t.about.len() > 10 && t.schema["type"] == "object");
            let e = call(&mut h, t.name, &json!({"nonsense": 1})).unwrap_err();
            assert!(e.contains("nonsense") || e.contains("needs"), "{}: {e}", t.name);
        }
        for (n, a, w) in [("find_elements", json!({"category": "Whales"}), "no category"), ("find_elements", json!({"limit": 0}), "out of range"), ("get_elements", json!({"ids": ["a"]}), "type integer"), ("cast_ray", json!({"from": [1]}), "items"), ("create_elements", json!({"elements": [{"category": "Walls", "points": [[0, 0]]}]}), "two different points"), ("render_view", json!({"format": "bmp"}), "one of")] {
            let e = call(&mut h, n, &a).unwrap_err();
            assert!(e.contains(w), "{n}: {e}");
        }
    }

    #[test]
    fn questions_are_answered() {
        let mut h = alone(Allow::Look);
        let s = ask(&mut h, "project_summary", json!({}));
        assert!(s["elements"]["Walls"].as_u64().unwrap() >= 4 && s["levels"].as_array().unwrap().len() >= 2);
        let f = ask(&mut h, "find_elements", json!({"category": "wall", "where": "Length > 6000", "fields": ["Length", "Box"], "limit": 2}));
        assert!(f["rows"].as_array().unwrap().iter().all(|r| r[2].as_f64().unwrap() > 6000.0 && r[3][1][2].as_f64().unwrap() > 2000.0), "{f}");
        assert_eq!(f["next_offset"], json!(2));
        let g = ask(&mut h, "room_graph", json!({}));
        assert_eq!(g["rooms"].as_array().unwrap().len(), 3, "{g}");
        let w = ask(&mut h, "walking_route", json!({}));
        assert!(w["ways_out"].as_array().unwrap().iter().all(|r| r["route"]["length"].as_f64().unwrap() > 500.0), "{w}");
        let near = ask(&mut h, "find_elements", json!({"category": "Furniture", "near": {"point": [0, 0, 0], "distance": 100000}}));
        assert!(near["total"].as_u64().unwrap() > 1);
        let p = call(&mut h, "render_view", &json!({"direction": "south west", "width": 400, "mark": [{"ids": [f["rows"][0][0]]}], "show_ids": true})).unwrap();
        assert!(p.png.unwrap().len() > 2000);
        assert!(h.doc == Doc::sample());
    }

    #[test]
    fn a_room_can_be_built_and_taken_back() {
        let mut h = alone(Allow::All);
        let before = h.doc.clone();
        let c = [[30000, 0], [34000, 0], [34000, 3000], [30000, 3000]];
        let walls: Vec<Value> = (0..4).map(|i| json!({"category": "Walls", "points": [c[i], c[(i + 1) % 4]], "height": 2700})).collect();
        let dry = ask(&mut h, "create_elements", json!({"elements": walls, "dry_run": true}));
        assert!(dry["kept"] == json!(false) && h.doc == before, "{dry}");
        let made = ask(&mut h, "create_elements", json!({"elements": walls}));
        let host = made["ids"][0].clone();
        ask(&mut h, "create_elements", json!({"elements": [{"category": "Doors", "host": host, "along": 2000}, {"category": "Rooms", "points": [[32000, 1500]], "name": "Store", "mark": "77"}]}));
        let room = ask(&mut h, "find_room", json!({"point": [31000, 1000]}));
        assert_eq!(room["room"]["name"], json!("Store"));
        // a door that does not fit is refused, and nothing half done stays
        let n = h.doc.elems.len();
        assert!(call(&mut h, "create_elements", &json!({"elements": [{"category": "Furniture", "points": [[0, 0]]}, {"category": "Doors", "host": host, "along": 100}]})).unwrap_err().contains("does not fit"));
        assert_eq!(h.doc.elems.len(), n);
        // deleting the wall opens the room: with if_warnings it is not kept
        let w = ask(&mut h, "delete_elements", json!({"ids": [host], "if_warnings": "undo"}));
        assert!(w["kept"] == json!(false) && w["new_warnings"][0]["text"].as_str().unwrap().contains("enclosed"), "{w}");
        ask(&mut h, "undo_last", json!({}));
        ask(&mut h, "undo_last", json!({}));
        assert!(h.doc == before);
    }

    #[test]
    fn rules_hold() {
        let mut h = alone(Allow::Look);
        let wall = h.doc.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().id;
        let mark = json!({"changes": [{"ids": [wall], "values": {"Mark": "W-1", "Fire Rating": "60"}}]});
        let thick = json!({"changes": [{"ids": [wall], "values": {"Width": 500}}]});
        assert!(call(&mut h, "set_values", &mark).unwrap_err().contains("only allows looking"));
        h.desk.lock().unwrap().allow = Allow::Values;
        assert_eq!(ask(&mut h, "set_values", mark)["kept"], json!(true));
        assert_eq!(h.doc.get(wall).unwrap().mark, "W-1");
        assert!(call(&mut h, "set_values", &thick).unwrap_err().contains("more than that"));
        assert!(call(&mut h, "delete_elements", &json!({"ids": [wall]})).is_err());
        (h.desk.lock().unwrap().allow, h.desk.lock().unwrap().ask) = (Allow::All, Ask::Big);
        // a big change has to be asked for, and here nobody can be
        assert!(call(&mut h, "delete_elements", &json!({"ids": [wall]})).unwrap_err().contains("nobody can be asked"));
        let chair = ask(&mut h, "create_elements", json!({"elements": [{"category": "Furniture", "points": [[3000, 3000]]}]}));
        assert_eq!(chair["kept"], json!(true));
        h.doc.get_mut(wall).unwrap().pinned = true;
        assert!(call(&mut h, "move_elements", &json!({"ids": [wall], "by": [100, 0]})).unwrap_err().contains("pinned"));
        let log = ask(&mut h, "activity_log", json!({}));
        assert!(log["entries"].as_array().unwrap().iter().filter(|e| e["kept"] == json!(true)).count() == 2, "{log}");
    }

    #[test]
    fn a_trial_is_kept_or_thrown_away() {
        let mut h = alone(Allow::All);
        let before = h.doc.clone();
        ask(&mut h, "try_start", json!({}));
        let t = ask(&mut h, "create_elements", json!({"elements": [{"category": "Structural Columns", "points": [[1000, 1000]]}]}));
        assert_eq!(t["kept"], json!("in the trial"));
        // seen inside the trial, not in the project
        assert_eq!(ask(&mut h, "get_elements", json!({"ids": t["ids"]}))["elements"][0]["Category"], json!("Structural Columns"));
        assert!(h.doc == before);
        ask(&mut h, "try_discard", json!({}));
        assert!(call(&mut h, "get_elements", &json!({"ids": t["ids"]})).is_err());
        ask(&mut h, "try_start", json!({}));
        ask(&mut h, "create_level", json!({"name": "Attic", "elevation": 9000}));
        let wall = h.doc.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().id;
        ask(&mut h, "set_values", json!({"changes": [{"ids": [wall], "values": {"Comments": "tried"}}]}));
        let c = ask(&mut h, "try_changes", json!({}));
        assert!(c["changes"]["other"].as_array().unwrap().iter().any(|o| o == "New level: Attic"), "{c}");
        ask(&mut h, "try_keep", json!({}));
        assert!(h.doc.get(wall).unwrap().comments == "tried" && h.undo.len() == 1);
    }

    #[test]
    fn data_of_ones_own_keeps_to_its_description() {
        let mut h = alone(Allow::Values);
        let d = h.doc.elems.iter().find(|e| e.kind == Kind::Door).unwrap().id;
        let wall = h.doc.get(d).unwrap().host;
        assert!(call(&mut h, "store_data", &json!({"ids": [d], "kind": "Order", "data": {"price": 3}})).unwrap_err().contains("define_data"));
        ask(&mut h, "define_data", json!({"kind": "Order", "fields": {"price": "number", "wall": "element", "sizes": "numbers"}}));
        assert!(call(&mut h, "store_data", &json!({"ids": [d], "kind": "Order", "data": {"price": "cheap"}})).unwrap_err().contains("must be: number"));
        ask(&mut h, "store_data", json!({"ids": [d], "kind": "Order", "data": {"price": 310.5, "wall": wall, "sizes": [1, 2]}}));
        assert_eq!(ask(&mut h, "find_elements", json!({"with_data": "Order"}))["total"], json!(1));
        assert!(call(&mut h, "define_data", &json!({"kind": "Order", "fields": {"price": "text"}})).unwrap_err().contains("in use"));
        // it goes into the file and comes back
        let back: Doc = serde_json::from_str(&serde_json::to_string(&h.doc).unwrap()).unwrap();
        assert!(back == h.doc && back.get(d).unwrap().data["Order"]["price"] == json!(310.5));
    }

    #[test]
    fn moving_and_fitting() {
        let mut h = alone(Allow::All);
        let door = h.doc.elems.iter().find(|e| e.kind == Kind::Door).unwrap().clone();
        let w = h.doc.get(door.host.unwrap()).unwrap().clone();
        let along = (w.pts[1] - w.pts[0]).norm() * 200.0;
        ask(&mut h, "move_elements", json!({"ids": [door.id], "by": [along.x, along.y]}));
        assert!((h.doc.get(door.id).unwrap().pts[0].x - door.pts[0].x - mm(200.0)).abs() < 1e-9);
        let c = ask(&mut h, "create_elements", json!({"elements": [{"category": "Structural Columns", "points": [[50000, 0]]}]}));
        let m = ask(&mut h, "move_elements", json!({"ids": c["ids"], "by": [3000, 0], "copies": 3}));
        let x: Vec<f64> = ids_of(&m["ids"]).iter().map(|i| mm1(h.doc.get(*i).unwrap().pts[0].x)).collect();
        assert_eq!(x, [53000.0, 56000.0, 59000.0]);
        let f = ask(&mut h, "check_space", json!({"elements": [{"category": "Furniture", "points": [[53000, 0]]}, {"category": "Furniture", "points": [[70000, 0]]}]}));
        assert!(f["free"] == json!(false) && f["checked"][0]["in_the_way"].as_array().unwrap().len() == 1 && f["checked"][1]["in_the_way"] == json!([]), "{f}");
        // nothing within the clearance, then something
        let b = |c: i32| json!({"min": [51000, -100, 0], "max": [51500, 100, 1000], "clearance": c});
        assert_eq!(ask(&mut h, "check_space", b(100))["free"], json!(true));
        assert_eq!(ask(&mut h, "check_space", b(1500))["free"], json!(false));
    }
}
