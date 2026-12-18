//! Lets an assistant use the program's buttons: a command, clicks in a drawing and the windows
//! that open are worked on a copy of the project, out of sight. What changed in the copy goes
//! the way of every other change of an assistant: past the person's rules and questions.
use crate::agent::{Answer, Snap};
use crate::app::{App, Cam, Dlg, Tool};
use crate::geom::*;
use crate::model::*;
use crate::render::{pick, view_prims, Hide, Prim, Shape};
use crate::steps::{Get, Opt, Val, STEPS};
use crate::units::*;
use eframe::egui::{self, accesskit, Event};
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

// ---------- nothing outside the project ----------

thread_local! {
    static QUIET: Cell<bool> = const { Cell::new(false) };
    static WANTED: Cell<bool> = const { Cell::new(false) };
}
/// While this is there, nothing on this thread opens a window of the system, writes a file or
/// starts a program.
struct Hush;
impl Hush {
    fn begin() -> Result<Hush, String> {
        if QUIET.replace(true) {
            return Err("A button can't be pressed from within a button".into());
        }
        WANTED.set(false);
        Ok(Hush)
    }
}
impl Drop for Hush {
    fn drop(&mut self) {
        QUIET.set(false);
    }
}
pub fn quiet() -> bool {
    QUIET.get()
}
/// The system's window to choose a file; an assistant gets none.
pub struct FileDialog(Option<rfd::FileDialog>);
impl FileDialog {
    #[allow(clippy::new_without_default)]
    pub fn new() -> FileDialog {
        if quiet() {
            WANTED.set(true);
            return FileDialog(None);
        }
        FileDialog(Some(rfd::FileDialog::new()))
    }
    pub fn add_filter(self, name: impl Into<String>, ends: &[impl ToString]) -> Self {
        FileDialog(self.0.map(|d| d.add_filter(name, ends)))
    }
    pub fn set_title(self, t: impl Into<String>) -> Self {
        FileDialog(self.0.map(|d| d.set_title(t)))
    }
    pub fn set_file_name(self, n: impl Into<String>) -> Self {
        FileDialog(self.0.map(|d| d.set_file_name(n)))
    }
    pub fn pick_file(self) -> Option<PathBuf> {
        self.0?.pick_file()
    }
    pub fn save_file(self) -> Option<PathBuf> {
        self.0?.save_file()
    }
    pub fn pick_folder(self) -> Option<PathBuf> {
        self.0?.pick_folder()
    }
}

// ---------- which buttons there are ----------

/// Buttons that work with files, the whole program, or the person's own steps back.
const THEIRS: [&str; 39] = [
    "cloud_models", "cloud_share", "publish", "publish_settings", "assistant",
    "export_dgn", "export_dgn3d", "export_dwfx", "export_dwfx_sheets", "export_dwg", "export_dwg3d", "export_sat", "export_fbx", "export_dae", "export_glb",
    "exit", "new", "new_imperial", "open", "open_sample", "save", "save_as", "save_original", "undo", "redo", "import_dxf", "import_cad", "import_pdf", "import_image", "export_dxf", "export_svg", "export_obj", "export_pdf", "export_sheets",
    "export_stl", "export_ifc", "export_csv", "export_png", "modify",
];
/// Every button: its command, its name, where it is, and its hint.
pub fn all() -> Vec<(&'static str, &'static str, String, &'static str)> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for t in crate::catalog::TABS {
        for p in t.panels {
            out.extend(p.btns.iter().map(|b| (b.id, b.label, format!("{}, {}", t.name, p.name), b.tip)));
        }
    }
    for (of, l) in crate::catalog::DROPS {
        out.extend(l.iter().map(|(label, id)| (*id, *label, format!("list of {of}"), "")));
    }
    for (tab, groups) in crate::catalog::TOOLS {
        for (g, l) in *groups {
            out.extend(l.iter().map(|(label, id)| (*id, *label, format!("{tab}, {g}"), "")));
        }
    }
    out.retain(|b| !b.0.is_empty() && !THEIRS.contains(&b.0) && seen.insert(b.0));
    out
}
/// What a button asks for, as far as it says so before it is pressed.
fn asks(id: &str) -> Value {
    let Some(s) = STEPS.iter().find(|s| s.id == id) else { return Value::Null };
    let clicks: Vec<&str> = s
        .gets
        .iter()
        .map(|g| match g {
            Get::Elem(_, t) | Get::Pts(_, t) | Get::Poly(t) | Get::Path(t) => *t,
        })
        .collect();
    let options: serde_json::Map<String, Value> = s
        .opts
        .iter()
        .map(|o| match *o {
            Opt::Len(l, x) => (l.to_string(), json!(format!("{x} mm"))),
            Opt::Num(l, x) => (l.to_string(), json!(x)),
            Opt::Text(l, x) => (l.to_string(), json!(x)),
            Opt::Pick(l, x) => (l.to_string(), json!(x)),
            Opt::Type(k) => ("type".into(), json!(format!("a type of {}", k.label()))),
        })
        .collect();
    json!({"clicks": clicks, "options": options})
}
pub fn list(a: &Value) -> Value {
    let words: Vec<String> = a["words"].as_str().unwrap_or("").to_lowercase().split_whitespace().map(String::from).collect();
    let most = a["limit"].as_u64().unwrap_or(40) as usize;
    let mut hits: Vec<(usize, (&str, &str, String, &str))> = all()
        .into_iter()
        .filter_map(|b| {
            let name = format!("{} {}", b.1, b.0).to_lowercase();
            let text = format!("{name} {} {}", b.2, b.3).to_lowercase();
            words.iter().all(|w| text.contains(w)).then(|| (words.iter().filter(|w| !name.contains(*w)).count(), b))
        })
        .collect();
    hits.sort_by_key(|h| h.0);
    let many = hits.len();
    let l: Vec<Value> = hits
        .into_iter()
        .take(most)
        .map(|(_, (id, name, place, tip))| {
            let mut v = json!({"button": id, "name": name, "where": place});
            if !tip.is_empty() {
                v["hint"] = json!(tip);
            }
            let w = asks(id);
            if !w.is_null() {
                v["asks"] = w;
            }
            v
        })
        .collect();
    json!({"found": many, "buttons": l})
}

// ---------- a window nobody sees ----------

/// Something in a window to read, press or fill in.
struct Control {
    id: accesskit::NodeId,
    role: accesskit::Role,
    area: &'static str,
    name: String,
    /// the words beside it
    beside: String,
    value: String,
    on: Option<bool>,
    off: bool,
    r: accesskit::Rect,
}
impl Control {
    fn called(&self) -> &str {
        if self.name.is_empty() { &self.beside } else { &self.name }
    }
}
struct Unseen {
    app: App,
    ctx: egui::Context,
    time: f64,
    props: bool,
}
/// How near the copy is looked at: a click reaches about 9 mm.
const CLOSE: f64 = 200.0;
const CONTROLS_MOST: usize = 400;

/// Words that are painted without being told (the choice shown in a list), and where.
fn words(s: &egui::Shape, out: &mut Vec<(egui::Pos2, String)>) {
    match s {
        egui::Shape::Text(t) => out.push((t.pos + t.galley.rect.center().to_vec2(), t.galley.text().to_string())),
        egui::Shape::Vec(l) => l.iter().for_each(|s| words(s, out)),
        _ => {}
    }
}
impl Unseen {
    fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        self.time += 0.1;
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 2400.0))), time: Some(self.time), events, focused: true, ..Default::default() };
        let (app, props) = (&mut self.app, self.props);
        self.ctx.clone().run(raw, |ctx| {
            app.options_bar(ctx);
            if props {
                app.show_browser = false;
                app.left_dock(ctx);
            }
            app.dialogs(ctx);
        })
    }
    /// Lets windows open and settle, and reads what is in them.
    fn look(&mut self) -> Vec<Control> {
        self.frame(vec![]);
        let o = self.frame(vec![]);
        let Some(tree) = o.platform_output.accesskit_update else { return vec![] };
        let root = tree.tree.map(|t| t.root);
        let mut up: HashMap<accesskit::NodeId, accesskit::NodeId> = HashMap::new();
        for (i, n) in &tree.nodes {
            for c in n.children() {
                up.insert(*c, *i);
            }
        }
        let mut painted = vec![];
        o.shapes.iter().for_each(|s| words(&s.shape, &mut painted));
        let mut l: Vec<Control> = tree
            .nodes
            .iter()
            .filter_map(|(i, n)| {
                use accesskit::Role::*;
                let label = n.role() == Label;
                if !(label || matches!(n.role(), Button | CheckBox | RadioButton | ComboBox | TextInput | MultilineTextInput | SpinButton | Slider | Link | ColorWell)) {
                    return None;
                }
                let r = n.bounds()?;
                let area = if up.get(i) != root.as_ref() {
                    "window"
                } else if r.y1 < 34.0 {
                    "options"
                } else {
                    "properties"
                };
                let mut name = n.name().unwrap_or("").trim().to_string();
                let mut value = n.value().map(String::from).or(n.numeric_value().map(|x| format!("{x}"))).unwrap_or_default();
                if n.role() == ComboBox && value.is_empty() {
                    value = painted.iter().find(|(p, _)| (r.x0..r.x1).contains(&(p.x as f64)) && (r.y0..r.y1).contains(&(p.y as f64))).map(|p| p.1.clone()).unwrap_or_default();
                }
                if label && name.is_empty() {
                    name = std::mem::take(&mut value);
                }
                let on = n.toggled().map(|t| t == accesskit::Toggled::True);
                (!label || !name.is_empty()).then_some(Control { id: *i, role: n.role(), area, name, beside: String::new(), value, on, off: n.is_disabled(), r })
            })
            .collect();
        // in the order they are read in
        l.sort_by(|a, b| {
            let row = |c: &Control| ((c.r.y0 + c.r.y1) * 0.5 / 8.0).round() as i64;
            (a.area, row(a)).cmp(&(b.area, row(b))).then(a.r.x0.total_cmp(&b.r.x0))
        });
        let labels: Vec<(String, &'static str, accesskit::Rect)> = l.iter().filter(|c| c.role == accesskit::Role::Label).map(|c| (c.name.clone(), c.area, c.r)).collect();
        for c in l.iter_mut().filter(|c| c.name.is_empty()) {
            let mid = (c.r.y0 + c.r.y1) * 0.5;
            let left = labels.iter().filter(|b| b.1 == c.area && b.2.x1 <= c.r.x0 + 4.0 && (b.2.y0 - 4.0..b.2.y1 + 4.0).contains(&mid)).max_by(|a, b| a.2.x1.total_cmp(&b.2.x1));
            if let Some(b) = left {
                c.beside = b.0.trim_end_matches(':').to_string();
            }
        }
        l
    }
    /// Presses a control, or writes something into it.
    fn use_control(&mut self, which: &Value, text: Option<&Value>) -> Result<(), String> {
        let l = self.look();
        let doers: Vec<&Control> = l.iter().filter(|c| c.role != accesskit::Role::Label).collect();
        let c = match (which.as_u64(), which.as_str()) {
            (Some(n), _) => doers.get((n as usize).wrapping_sub(1)).copied(),
            (_, Some(w)) => {
                let w = w.trim().trim_end_matches(':').to_lowercase();
                let same = |t: &str| t.trim_end_matches(':').to_lowercase() == w;
                doers.iter().find(|c| same(&c.name)).or_else(|| doers.iter().find(|c| same(&c.beside))).copied()
            }
            _ => None,
        };
        let c = c.ok_or_else(|| format!("There is no control {which}. There are: {}", doers.iter().enumerate().map(|(i, c)| format!("{} {}", i + 1, c.called())).collect::<Vec<_>>().join(", ")))?;
        if c.off {
            return Err(format!("\"{}\" can't be used now", c.called()));
        }
        let (id, role) = (c.id, c.role);
        let req = |action, data| Event::AccessKitActionRequest(accesskit::ActionRequest { action, target: id, data });
        let Some(text) = text else {
            self.frame(vec![req(accesskit::Action::Default, None)]);
            return Ok(());
        };
        let words = text.as_str().map(String::from).unwrap_or_else(|| text.to_string());
        use accesskit::Role::*;
        match role {
            SpinButton | Slider => {
                let x = words.trim().parse::<f64>().map_err(|_| format!("\"{words}\" is not a number"))?;
                self.frame(vec![req(accesskit::Action::SetValue, Some(accesskit::ActionData::NumericValue(x)))]);
            }
            TextInput | MultilineTextInput => {
                self.frame(vec![req(accesskit::Action::Focus, None)]);
                self.frame(vec![]);
                let key = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
                let write = if words.is_empty() { key(egui::Key::Backspace, egui::Modifiers::NONE) } else { Event::Text(words) };
                self.frame(vec![key(egui::Key::A, egui::Modifiers::COMMAND), write]);
                // (some fields count once they are left)
                self.ctx.memory_mut(|m| {
                    if let Some(f) = m.focused() {
                        m.surrender_focus(f);
                    }
                });
                self.frame(vec![]);
            }
            _ => return Err("Nothing can be written there; leave out text to press it".into()),
        }
        Ok(())
    }
    fn tell(&mut self) -> Value {
        let l = self.look();
        let mut n = 0;
        let mut out: Vec<Value> = vec![];
        for c in &l {
            if c.role == accesskit::Role::Label {
                out.push(json!({"text": c.name.chars().take(300).collect::<String>()}));
                continue;
            }
            n += 1;
            use accesskit::Role::*;
            let is = match c.role {
                CheckBox => "check box",
                ComboBox => "list",
                TextInput | MultilineTextInput => "text field",
                SpinButton | Slider => "number",
                ColorWell => "colour",
                _ => "button",
            };
            let mut v = json!({"control": n, "is": is});
            for (k, w) in [("name", &c.name), ("beside", &c.beside), ("value", &c.value)] {
                if !w.is_empty() {
                    v[k] = json!(w.chars().take(300).collect::<String>());
                }
            }
            if let Some(on) = c.on {
                v["on"] = json!(on);
            }
            if c.off {
                v["cannot_be_used"] = json!(true);
            }
            if c.area != "window" {
                v["in"] = json!(c.area);
            }
            out.push(v);
        }
        let many = out.len();
        out.truncate(CONTROLS_MOST);
        let mut v = json!({"controls": out});
        match self.app.dlg {
            Dlg::None => {}
            Dlg::Kit(t) | Dlg::More(t) => v["window"] = json!(t),
            _ => v["window"] = json!("open"),
        }
        if many > CONTROLS_MOST {
            v["more"] = json!(many - CONTROLS_MOST);
        }
        v
    }

    // ---------- clicks in the drawing ----------

    fn click(&mut self, p: P2, v: &View, prims: &[Prim], twice: bool) {
        let deep = matches!(v.kind, ViewKind::ThreeD | ViewKind::Elevation | ViewKind::Section);
        let cam = Cam { c: p, z: CLOSE };
        self.app.cursor = p;
        self.app.click(p, p, prims, v, cam, Default::default(), deep);
        if twice {
            self.app.dbl_click(p, prims, v, cam, deep);
        }
        self.after();
    }
    /// What the window does after every picture.
    fn after(&mut self) {
        let v = self.app.av();
        if let Some(p) = self.app.pending.take() {
            let prims = view_prims(&self.app.doc, &v, &Hide::default());
            self.app.click(p, p, &prims, &v, Cam { c: p, z: CLOSE }, Default::default(), false);
        }
        crate::agent::settle(&mut self.app.doc);
        if self.app.hold_ties() {
            crate::agent::settle(&mut self.app.doc);
        }
        self.app.fix_views();
    }
    /// A place where a click reaches this element.
    fn spot_on(&self, id: Id, v: &View, prims: &[Prim]) -> Result<P2, String> {
        let mut l: Vec<P2> = vec![];
        if let Some(e) = self.app.doc.get(id).filter(|_| v.kind.is_plan()) {
            match e.kind.geo() {
                Geo::Line if e.pts.len() >= 2 => l.extend([0.5, 0.4, 0.62, 0.25, 0.8, 0.1].map(|t| e.pts[0].lerp(e.pts[1], t))),
                Geo::Poly if e.pts.len() >= 3 => l.push(poly_centroid(&e.pts)),
                _ => l.push(self.app.loc_of(e)),
            }
        }
        for p in prims.iter().filter(|p| p.id == id) {
            match &p.shape {
                Shape::Line(a, b) => l.extend([0.5, 0.35, 0.7, 0.1, 0.9].map(|t| a.lerp(*b, t))),
                Shape::Poly(v) if v.len() > 2 => {
                    l.push(poly_centroid(v));
                    for i in 0..v.len() {
                        l.extend([0.5, 0.2].map(|t| v[i].lerp(v[(i + 1) % v.len()], t)));
                    }
                }
                Shape::Open(v) => l.extend(v.windows(2).map(|w| w[0].lerp(w[1], 0.5))),
                Shape::Circle(c, r) => l.extend([*c, *c + p2(*r, 0.0)]),
                Shape::Text { p, .. } => l.push(*p),
                _ => {}
            }
        }
        let deep = matches!(v.kind, ViewKind::ThreeD | ViewKind::Elevation | ViewKind::Section);
        l.iter().find(|p| pick(prims, **p, 6.0 / CLOSE, deep) == Some(id)).or(l.first()).copied().ok_or_else(|| format!("Element {id} is not seen in \"{}\"; name a view where it is", v.name))
    }

    // ---------- one thing after another ----------

    fn option(&mut self, k: &str, v: &Value) -> Result<(), String> {
        let words = || v.as_str().map(String::from).unwrap_or_else(|| v.to_string());
        let num = || v.as_f64().or_else(|| v.as_str()?.trim_end_matches("mm").trim().parse().ok()).ok_or(format!("\"{k}\" takes a number"));
        let truth = || v.as_bool().ok_or(format!("\"{k}\" is true or false"));
        match k.to_lowercase().as_str() {
            "rectangle" => self.app.rect_mode = truth()?,
            "chain" => self.app.chain = truth()?,
            "rotation" if matches!(self.app.tool, Tool::Place(_)) => self.app.place_rot = num()?,
            "tag on placement" => self.app.tag_on_place = truth()?,
            "copy" if !matches!(self.app.tool, Tool::Step(_)) => self.app.keep_original = truth()?,
            "multiple" => self.app.multiple = truth()?,
            "horizontal / vertical only" => self.app.linear_dim = truth()?,
            "distance" if self.app.tool == Tool::Offset => self.app.offset_dist = mm(num()?),
            "number" if self.app.tool == Tool::Array => self.app.array_n = (num()? as usize).clamp(2, 50),
            _ => {
                let Tool::Step(i) = self.app.tool else { return Err(format!("This button has no option \"{k}\"; see whether a control has that name")) };
                let s = &STEPS[i];
                let label = |o: &Opt| match *o {
                    Opt::Len(l, _) | Opt::Num(l, _) | Opt::Text(l, _) | Opt::Pick(l, _) => l,
                    Opt::Type(_) => "type",
                };
                // ("Slope (°)" is found as "slope" too)
                let short = |l: &str| l.split(" (").next().unwrap_or(l).to_lowercase();
                let o = s.opts.iter().find(|o| label(o).eq_ignore_ascii_case(k)).or_else(|| s.opts.iter().find(|o| short(label(o)) == k.to_lowercase())).ok_or_else(|| format!("This button has no option \"{k}\"; it has: {}", s.opts.iter().map(label).collect::<Vec<_>>().join(", ")))?;
                let x = match *o {
                    Opt::Len(..) => Val::Num(mm(num()?)),
                    Opt::Num(..) => Val::Num(num()?),
                    Opt::Text(..) => Val::Text(words()),
                    Opt::Pick(_, l) => Val::Text(l.iter().find(|x| x.eq_ignore_ascii_case(&words())).ok_or(format!("\"{k}\" is one of: {}", l.join(", ")))?.to_string()),
                    Opt::Type(_) => return Err("Give the type as \"type\"".into()),
                };
                self.app.step.vals.insert((s.id, label(o)), x);
            }
        }
        Ok(())
    }
    fn step(&mut self, d: &Value) -> Result<(), String> {
        if let Some(c) = d.get("control") {
            self.use_control(c, d.get("text"))?;
            self.after();
            return Ok(());
        }
        let v = self.app.av();
        if d.get("click").is_some() || d.get("click_on").is_some() {
            // (the drawing waits while a window is open)
            self.app.dlg = Dlg::None;
            let prims = view_prims(&self.app.doc, &v, &Hide::default());
            let p = match (d["click_on"].as_f64(), d["click"].as_array()) {
                (Some(i), _) => self.spot_on(i as Id, &v, &prims)?,
                (_, Some(_)) if v.kind == ViewKind::ThreeD => return Err("In a 3D view only elements can be clicked (click_on)".into()),
                (_, Some(l)) => {
                    let n: Vec<f64> = l.iter().filter_map(|x| x.as_f64()).collect();
                    p2(n[0], n[1]) * MM
                }
                _ => return Err("A click needs a place".into()),
            };
            self.click(p, &v, &prims, d["twice"] == json!(true));
        } else if let Some(t) = d["type_in"].as_str() {
            self.app.typed = t.to_string();
            self.app.enter();
            self.after();
        } else if d["enter"] == json!(true) {
            self.app.enter();
            self.after();
        } else {
            return Err("Say what to do: click, click_on, type_in, enter or control".into());
        }
        Ok(())
    }
}

/// The inputs of `press_button`.
pub fn schema() -> Value {
    let step = json!({"type": "object", "additionalProperties": false, "properties": {
        "click": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "[x, y] in mm in the drawing; in elevations and sections y is the height"},
        "click_on": {"type": "integer", "description": "Click on this element"},
        "twice": {"type": "boolean", "description": "Double-click"},
        "type_in": {"type": "string", "description": "Type a number, then Enter: an angle for the rotate button"},
        "enter": {"type": "boolean", "description": "Press Enter: ends an outline or a path"},
        "control": {"type": ["integer", "string"], "description": "Press a control of the window, options or properties: its number or name as the last answer gave it"},
        "text": {"type": ["string", "number"], "description": "With control: write this into it instead"}}});
    json!({
        "button": {"type": "string", "minLength": 1, "description": "From list_buttons"},
        "view": {"type": "string", "description": "Name of the view or sheet to work in; the one in front when left out"},
        "select": {"type": "array", "items": {"type": "integer"}, "maxItems": 5000, "description": "Elements chosen before it is pressed"},
        "type": {"type": "string", "description": "For tools that place something: the type"},
        "options": {"type": "object", "description": "The tool's options by name; lengths in mm"},
        "do": {"type": "array", "maxItems": 300, "description": "What to do after it is pressed, one after another", "items": step},
        "properties": {"type": "boolean", "description": "Show the Properties of what is chosen as controls too"}
    })
}
pub fn press(s: &mut Snap, a: &Value) -> Result<Answer, String> {
    let id = a["button"].as_str().unwrap_or("");
    if THEIRS.contains(&id) {
        return Err(format!("\"{id}\" is for the person. Files are saved with save_project, and undo_last takes back your last change"));
    }
    let Some(button) = all().into_iter().find(|b| b.0 == id).map(|b| b.0) else {
        let l = list(&json!({"words": id, "limit": 5}));
        let near: Vec<&str> = l["buttons"].as_array().into_iter().flatten().filter_map(|b| b["button"].as_str()).collect();
        return Err(format!("There is no button \"{id}\". list_buttons finds them{}", if near.is_empty() { String::new() } else { format!("; perhaps {}", near.join(", ")) }));
    };
    let _hush = Hush::begin()?;
    // (the name of a picture keeps windows of the system, saved options and other programs away)
    let mut app = App::with(s.doc.clone(), Some("none.png".into()));
    app.kit.opts.scripts_ok = s.scripts;
    // outlines are given corner by corner
    app.rect_mode = false;
    let view = match a["view"].as_str() {
        Some(n) => s.doc.views.iter().find(|v| v.name.eq_ignore_ascii_case(n) || (!v.sheet_no.is_empty() && v.sheet_no.eq_ignore_ascii_case(n))).map(|v| v.id).ok_or(format!("There is no view \"{n}\""))?,
        None => s.view,
    };
    app.open_view(view);
    app.sel = match a["select"].as_array() {
        Some(l) => l.iter().filter_map(|x| x.as_f64()).map(|x| x.max(0.0) as Id).collect(),
        None => s.sel.clone(),
    };
    if let Some(i) = app.sel.iter().find(|i| !app.exists(**i)) {
        return Err(format!("There is no element {i}"));
    }
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut w = Unseen { app, ctx, time: 0.0, props: a["properties"] == json!(true) };
    w.after();
    let start = w.app.doc.clone();
    w.app.status.clear();
    let ctx = w.ctx.clone();
    w.app.cmd(button, &ctx);
    w.after();
    if let Some(t) = a["type"].as_str() {
        let kind = match w.app.tool {
            Tool::Place(k) => Some(k),
            Tool::Step(i) => STEPS[i].opts.iter().find_map(|o| if let Opt::Type(k) = o { Some(*k) } else { None }),
            _ => None,
        };
        let kind = kind.ok_or("This button takes no type")?;
        let t = w.app.doc.find_type(kind, t).map(|t| t.name.clone()).ok_or(format!("There is no type \"{t}\" of {}", kind.label()))?;
        w.app.cur_type.insert(kind, t);
    }
    for (k, v) in a["options"].as_object().into_iter().flatten() {
        w.option(k, v)?;
    }
    let mut clicked = false;
    for (i, d) in a["do"].as_array().into_iter().flatten().enumerate() {
        w.step(d).map_err(|e| format!("Step {} of do: {e}", i + 1))?;
        clicked = d.get("click").is_some() || d.get("click_on").is_some();
    }
    // an outline or path nobody ended
    if clicked && w.app.pts.len() >= 2 {
        w.app.enter();
        w.after();
    }
    let mut v = w.tell();
    w.after();
    v["said"] = json!(w.app.status);
    if w.app.tool != Tool::Select {
        v["waits_for"] = json!(w.app.prompt());
    }
    if !w.app.sel.is_empty() {
        v["selected"] = json!(w.app.sel.iter().take(50).collect::<Vec<_>>());
    }
    if WANTED.get() {
        v["note"] = json!("It asked for a file on the computer. Only the person can do that.");
    } else if w.app.doc == start && a["do"].as_array().is_some_and(|d| !d.is_empty()) {
        v["note"] = json!("The project is as it was. What only changes the window (the view in front, the choice, options of the program), and what needs files or other programs, is for the person.");
    }
    s.doc = w.app.doc;
    Ok(v.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::act;

    fn go(s: &mut Snap, a: Value) -> Value {
        act(s, "press_button", &a).unwrap_or_else(|e| panic!("{a}: {e}")).value
    }
    fn many(s: &Snap, k: Kind) -> usize {
        s.doc.elems.iter().filter(|e| e.kind == k).count()
    }

    #[test]
    fn buttons_are_found_and_pressed() {
        let mut s = Snap::of(Doc::sample());
        let l = act(&mut s, "list_buttons", &json!({"words": "gable"})).unwrap().value;
        assert_eq!(l["buttons"][0]["button"], "roof_gable");
        assert!(l["buttons"][0]["asks"]["clicks"][0].is_string(), "{l}");
        assert!(list(&json!({"limit": 1000}))["found"].as_u64().unwrap() > 300);
        // nothing but a press: it says what it waits for, and changes nothing
        let was = s.doc.clone();
        let v = go(&mut s, json!({"button": "wall"}));
        assert!(v["waits_for"].as_str().unwrap().contains("lick") && crate::agent::Diff::of(&was, &s.doc).none(), "{v}");
        // walls one after another, a door in one of them, and an outline that ends by itself
        let n = many(&s, Kind::Wall);
        go(&mut s, json!({"button": "wall", "do": [{"click": [30000, 0]}, {"click": [36000, 0]}, {"click": [36000, 4000]}]}));
        assert_eq!(many(&s, Kind::Wall), n + 2);
        let w = s.doc.elems.iter().rev().find(|e| e.kind == Kind::Wall).unwrap();
        assert!((w.pts[0].dist(w.pts[1]) - mm(4000.0)).abs() < 1e-9, "{:?}", w.pts);
        let (w, d) = (w.id, many(&s, Kind::Door));
        let ty = s.doc.types.iter().find(|t| t.kind == Kind::Door && t.name.contains("Double")).unwrap().name.clone();
        go(&mut s, json!({"button": "door", "type": ty, "options": {"tag on placement": false}, "do": [{"click_on": w}]}));
        let e = s.doc.elems.iter().rev().find(|e| e.kind == Kind::Door).unwrap();
        assert!(many(&s, Kind::Door) == d + 1 && e.host == Some(w) && e.ty == ty);
        let n = many(&s, Kind::Roof);
        go(&mut s, json!({"button": "roof", "do": [{"click": [30000, 10000]}, {"click": [40000, 10000]}, {"click": [40000, 16000]}, {"click": [30000, 16000]}]}));
        let roof = s.doc.elems.iter().rev().find(|e| e.kind == Kind::Roof).unwrap();
        let (roof, level) = (roof.id, roof.level);
        assert_eq!(many(&s, Kind::Roof), n + 1);
        // a tool with a step of its own: the click near one side makes that side a gable
        let view = s.doc.views.iter().find(|v| v.kind == ViewKind::Plan && v.level == level).unwrap().name.clone();
        let v = go(&mut s, json!({"button": "roof_gable", "view": view, "do": [{"click": [30000, 13000]}]}));
        assert!(!s.doc.get(roof).unwrap().prop("Gable Sides").is_empty(), "{v}");
        // a chosen element, and steps that can't be
        go(&mut s, json!({"button": "pin", "select": [w]}));
        assert!(s.doc.get(w).unwrap().pinned);
        for bad in [json!({"button": "save"}), json!({"button": "nothing"}), json!({"button": "wall", "select": [987654]}), json!({"button": "wall", "type": "Nope"}), json!({"button": "wall", "options": {"Nope": 1}}), json!({"button": "wall", "do": [{"control": "Nope"}]}), json!({"button": "wall", "do": [{}]})] {
            assert!(act(&mut s, "press_button", &bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn windows_can_be_filled_in() {
        let mut s = Snap::of(Doc::sample());
        let v = go(&mut s, json!({"button": "project_info"}));
        let l = v["controls"].as_array().unwrap();
        let field = l.iter().find(|c| c["is"] == "text field" && c["value"] == json!(s.doc.info.name)).unwrap_or_else(|| panic!("{v:#}"));
        go(&mut s, json!({"button": "project_info", "do": [{"control": field["control"], "text": "Harbour House"}]}));
        assert_eq!(s.doc.info.name, "Harbour House");
        // a family made by pressing its buttons
        let v = go(&mut s, json!({"button": "families", "do": [{"control": "Table"}, {"control": "Sizes and Types"}]}));
        assert_eq!(s.doc.kit.families.len(), 1, "{v:#}");
        assert!(v["controls"].as_array().unwrap().iter().any(|c| c["name"] == "Add a Size"), "{v:#}");
        // files are not within reach
        let v = go(&mut s, json!({"button": "families", "do": [{"control": "Load..."}]}));
        assert!(v["note"].as_str().unwrap_or("").contains("Only the person"), "{v:#}");
        assert!(!quiet());
    }

    /// (for pictures: a project made by pressing buttons only)
    #[test]
    fn a_demonstration() {
        let Ok(to) = std::env::var("BIMCRAFT_DEMO") else { return };
        let mut s = Snap::of(Doc::new(UnitSys::Metric));
        let at = |x: f64, y: f64| json!({"click": [x, y]});
        let path = |l: &[(f64, f64)]| l.iter().map(|p| at(p.0, p.1)).collect::<Vec<_>>();
        // roofs: an L with two gables, a T, and one with slopes all round
        let l = [(0.0, 0.0), (12000.0, 0.0), (12000.0, 5000.0), (6000.0, 5000.0), (6000.0, 11000.0), (0.0, 11000.0)];
        go(&mut s, json!({"button": "roof", "do": path(&l)}));
        for p in [(12000.0, 2500.0), (3000.0, 11000.0)] {
            println!("{}", go(&mut s, json!({"button": "roof_gable", "do": [at(p.0, p.1)]}))["said"]);
        }
        go(&mut s, json!({"button": "roof", "do": path(&[(15000.0, 4000.0), (18000.0, 4000.0), (18000.0, 0.0), (23000.0, 0.0), (23000.0, 4000.0), (27000.0, 4000.0), (27000.0, 9000.0), (15000.0, 9000.0)])}));
        // stairs: winders, a landing, a U
        println!("{}", go(&mut s, json!({"button": "stair_turns", "options": {"turns": "Winders"}, "do": path(&[(0.0, -4000.0), (2200.0, -4000.0), (2200.0, -8000.0)])}))["said"]);
        println!("{}", go(&mut s, json!({"button": "stair_turns", "do": path(&[(6000.0, -4000.0), (8600.0, -4000.0), (8600.0, -9000.0)])}))["said"]);
        println!("{}", go(&mut s, json!({"button": "stair_u", "do": path(&[(12000.0, -8000.0), (12000.0, -4000.0), (14000.0, -5000.0)])}))["said"]);
        for e in s.doc.elems.iter().filter(|e| e.kind == Kind::Stair).map(|e| e.id).collect::<Vec<_>>() {
            println!("{}", go(&mut s, json!({"button": "stair_rails", "do": [{"click_on": e}]}))["said"]);
        }
        // walls in a row, evenly apart, and one distance that is locked
        for x in [17000.0, 18500.0, 21000.0, 24000.0] {
            go(&mut s, json!({"button": "wall", "do": path(&[(x, -8000.0), (x, -4000.0)])}));
        }
        println!("{}", go(&mut s, json!({"button": "dim_equal", "do": [at(17000.0, -6000.0), at(18500.0, -6000.0), at(21000.0, -6000.0), at(24000.0, -6000.0), {"enter": true}, at(20000.0, -9000.0)]}))["said"]);
        // families: a door with its swing, a table with another family in it, a round post
        go(&mut s, json!({"button": "families", "do": [{"control": "Panel Door"}]}));
        let f = &mut s.doc.kit.families[0];
        f.plan = vec![];
        go(&mut s, json!({"button": "families", "do": [{"control": "New"}, {"control": "Shelves"}]}));
        go(&mut s, json!({"button": "families", "do": [{"control": "New"}, {"control": "Table"}]}));
        go(&mut s, json!({"button": "families", "do": [{"control": "New"}, {"control": "Bollard"}]}));
        use crate::family::*;
        let t = s.doc.kit.families.iter_mut().find(|f| f.name == "Table").unwrap();
        t.forms.push(Form { name: "Shelves under it".into(), body: Body::Nested("Shelves".into(), "900 wide".into(), [("Height".into(), "Height - Top".into()), ("Depth".into(), "Depth - 2 * Leg".into()), ("Width".into(), "Width / 2".into())].into()), ..Default::default() });
        let d = s.doc.kit.families.iter_mut().find(|f| f.name == "Panel Door").unwrap();
        d.plan = vec![
            Mark { draw: Draw::Lines(vec![["0".into(), "0".into()], ["0".into(), "Width".into()]], false), at: ["0 - Width / 2".into(), "Wall Thickness / 2".into()], pen: 3, ..Default::default() },
            Mark { draw: Draw::Arc("Width".into(), "0".into(), "90".into()), at: ["0 - Width / 2".into(), "Wall Thickness / 2".into()], dash: true, ..Default::default() },
        ];
        s.doc.families_follow();
        let wall = s.doc.elems.iter().rev().find(|e| e.kind == Kind::Wall).unwrap().id;
        go(&mut s, json!({"button": "door", "type": "Panel Door : 900 x 2100", "do": [{"click_on": wall}]}));
        go(&mut s, json!({"button": "component", "type": "Table : 1600 x 800", "do": [at(27000.0, -6000.0)]}));
        let mut e = s.doc.make(Kind::SiteComp, s.level, Some("Bollard : 900 high"));
        e.pts = vec![p2(mm(27000.0), mm(-8000.0))];
        s.doc.elems.push(e);
        s.doc.families_follow();
        println!("{}", go(&mut s, json!({"button": "dim_radial", "do": [at(27000.0, -7900.0), at(28000.0, -7500.0)]}))["said"]);
        println!("{}", go(&mut s, json!({"button": "dim_aligned", "do": [at(0.0, 0.0), at(12000.0, 0.0), at(6000.0, -1500.0)]}))["said"]);
        std::fs::write(to, serde_json::to_string(&s.doc).unwrap()).unwrap();
    }

    /// (for pictures: sides with slopes of their own, stairs round a centre)
    #[test]
    fn a_second_demonstration() {
        let Ok(to) = std::env::var("BIMCRAFT_DEMO2") else { return };
        let mut s = Snap::of(Doc::new(UnitSys::Metric));
        let at = |x: f64, y: f64| json!({"click": [x, y]});
        let path = |l: &[(f64, f64)]| l.iter().map(|p| at(p.0, p.1)).collect::<Vec<_>>();
        go(&mut s, json!({"button": "roof", "do": path(&[(0.0, 0.0), (12000.0, 0.0), (12000.0, 5000.0), (6000.0, 5000.0), (6000.0, 11000.0), (0.0, 11000.0)])}));
        println!("{}", go(&mut s, json!({"button": "roof_side", "options": {"slope": 55}, "do": [at(6000.0, 0.0)]}))["said"]);
        println!("{}", go(&mut s, json!({"button": "roof_side", "options": {"slope": 20}, "do": [at(0.0, 5000.0)]}))["said"]);
        println!("{}", go(&mut s, json!({"button": "roof_gable", "do": [at(12000.0, 2500.0)]}))["said"]);
        for (c, p, turn) in [((18000.0, 2000.0), (18000.0, 1100.0), "Left"), ((25000.0, 3000.0), (25000.0, 0.0), "Right"), ((34000.0, 0.0), (28000.0, 0.0), "Right")] {
            println!("{}", go(&mut s, json!({"button": "stair_spiral", "options": {"turns to the": turn}, "do": path(&[c, p])}))["said"]);
        }
        for e in s.doc.elems.iter().filter(|e| e.kind == Kind::Stair).map(|e| e.id).collect::<Vec<_>>() {
            println!("{}", go(&mut s, json!({"button": "stair_rails", "do": [{"click_on": e}]}))["said"]);
        }
        std::fs::write(to, serde_json::to_string(&s.doc).unwrap()).unwrap();
    }

    #[test]
    fn every_button_can_be_pressed() {
        let base = Snap::of(Doc::sample());
        let wall = base.doc.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().id;
        let mut windows = std::collections::BTreeSet::new();
        for b in all() {
            let mut s = base.clone();
            match act(&mut s, "press_button", &json!({"button": b.0, "select": [wall]})) {
                Ok(v) => {
                    if let Some(w) = v.value["window"].as_str() {
                        windows.insert(w.to_string());
                    }
                }
                Err(e) => panic!("{}: {e}", b.0),
            }
        }
        println!("{} buttons, {} windows: {windows:?}", all().len(), windows.len());
    }
}
