//! The window's state, its commands and the frame loop.
use crate::export;
use crate::geom::*;
use crate::model::*;
use crate::render::*;
use crate::units::*;
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Select,
    Place(Kind),
    Level,
    Grid,
    Tag(Option<Kind>),
    Move,
    Copy,
    Rotate,
    Mirror,
    Array,
    Offset,
    Trim,
    Split,
    Align,
    Measure,
    Match,
    /// the tools of `more.rs`
    More(crate::more::Extra),
    /// a tool of `steps.rs`, by its place in the list
    Step(usize),
}

#[derive(Clone, Copy)]
pub struct Cam {
    /// Drawing point at the middle of the canvas.
    pub c: P2,
    /// Pixels per foot.
    pub z: f64,
}

#[derive(Clone, PartialEq)]
pub enum Dlg {
    None,
    Units,
    Snaps,
    Info,
    Visibility,
    TypeProps,
    NewSchedule,
    /// the columns, filters and sorting of the schedule in front
    Sched,
    PlaceView,
    Warnings,
    Interference,
    Shortcuts,
    About,
    Materials,
    SelectId,
    Ids,
    Rename(Id),
    EditText(Id),
    /// the value of a dimension, to move what it measures
    DimValue(Id),
    Discard(u8),
    /// What was read from one of the original program's files.
    Original,
    /// a window of `more.rs`, by its title
    More(&'static str),
    /// a window of the added tools, by its title
    Kit(&'static str),
}

pub enum Drag {
    None,
    Box(egui::Pos2),
    Move { start: P2, applied: P2, moved: bool },
    Grip { id: Id, idx: usize, moved: bool },
}

#[derive(Clone, Copy)]
pub enum Xf {
    Move(P2),
    Rot(P2, f64),
    Mirror(P2, P2),
}

pub struct App {
    /// the home screen shows instead of a project (after Close Project)
    pub home: bool,
    /// a picture of the project for the home screen is to be taken at this frame; true when
    /// the project closes once it is taken
    pub pic_at: Option<(u64, bool)>,
    pic_asked: bool,
    /// the home screen's pictures of projects, by file, with when each picture was written
    pub home_pics: HashMap<String, (std::time::SystemTime, egui::TextureHandle)>,
    pub doc: Doc,
    pub undo: Vec<Doc>,
    pub redo: Vec<Doc>,
    pub open: Vec<Id>,
    pub active: Id,
    pub cams: HashMap<Id, Cam>,
    /// the drawing of the view last shown, kept until the project, the view or what is hidden changes
    pub start_zoom: Option<f64>,
    pub clicks: Vec<(f32, f32, bool)>,
    /// for pictures only: how far the mouse wheel turns after the clicks
    pub wheel: f32,
    pub prim_cache: Option<(Doc, View, crate::render::Hide, std::rc::Rc<Vec<crate::render::Prim>>)>,
    /// Textures of the pictures drawn so far (none for a picture that could not be read).
    pub pic_tex: std::cell::RefCell<HashMap<Id, Option<egui::TextureHandle>>>,
    /// counts the workings-out of what the view in front shows
    pub prim_stamp: u64,
    /// what a view with very many pieces paints, kept from frame to frame
    pub fast_paint: std::cell::RefCell<Option<crate::canvas::FastPaint>>,
    pub hides: HashMap<Id, Hide>,
    pub tab: usize,
    /// What the Modify tab is currently about ("Place Wall", "Walls", ...), and the tab to go back to.
    pub ctx_name: String,
    pub ctx_prev: usize,
    pub tool: Tool,
    pub tool_cmd: String,
    pub sel: Vec<Id>,
    pub pts: Vec<P2>,
    pub typed: String,
    pub keybuf: String,
    pub cur_type: HashMap<Kind, String>,
    pub chain: bool,
    pub rect_mode: bool,
    pub linear_dim: bool,
    pub multiple: bool,
    pub keep_original: bool,
    pub tag_on_place: bool,
    pub place_rot: f64,
    pub place_structural: bool,
    pub offset_dist: f64,
    pub array_n: usize,
    pub status: String,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub shot: Option<PathBuf>,
    pub frame: u64,
    pub thin: bool,
    pub show_props: bool,
    /// With things of several kinds selected: the kind whose properties show (None: what they share).
    pub prop_kind: Option<Kind>,
    /// Pinned things can be picked in the drawing (the status bar's switch, as in the original).
    pub sel_pinned: bool,
    /// The sheet a placed view was activated from (View > Viewports), to go back to.
    pub from_sheet: Option<Id>,
    /// Modify > Activate Controls: the grips of every selected thing, not only of one.
    pub all_grips: bool,
    /// The order of the Properties pane's rows: 0 in their groups, 1 from A to Z, 2 from Z to A.
    pub prop_order: u8,
    /// The ribbon is folded to its tabs; `ribbon_peek`: a tab's buttons show over the drawing for now.
    pub ribbon_folded: bool,
    pub ribbon_peek: bool,
    /// The active workset (empty: none): what is made here belongs to it, as in the original.
    pub active_ws: String,
    /// The active design option, as "Set: Option" (empty: the main model).
    pub active_opt: String,
    /// The first id a change since the last picture of the window may have given out.
    pub ws_mark: Option<Id>,
    pub show_browser: bool,
    /// What the Project Browser shows: one of `crate::ui::BROWSE` (0 is everything).
    pub browse: usize,
    /// Words the Project Browser's search box holds: only names with them show.
    pub browse_find: String,
    /// What is picked in the Project Browser (as in the original, its properties show while
    /// nothing in the drawing is selected); None: nothing.
    pub browse_pick: Option<crate::ui::BrowsePick>,
    pub dlg: Dlg,
    pub clip: Vec<Element>,
    pub match_src: Option<(Kind, String)>,
    pub pick1: Option<(Id, P2)>,
    pub align_ref: Option<(P2, P2)>,
    pub measured: Option<(P2, P2)>,
    pub drag: Drag,
    pub cursor: P2,
    pub pending: Option<P2>,
    pub canvas_rect: egui::Rect,
    pub img_export: Option<PathBuf>,
    pub last_edit: f64,
    /// a command to give once the window is there
    pub first: Option<String>,
    pub text_buf: String,
    pub sched_kind: Kind,
    /// typing in schedules, and their settings window
    pub sched: crate::sched_ui::SchedState,
    pub type_kind: Kind,
    pub type_name: String,
    pub clashes: Vec<(Id, Id, String)>,
    pub snap_len_text: String,
    pub snap_ang_text: String,
    pub last_title: String,
    /// Summary of the last file of the original program that was opened: title, lines, preview picture.
    /// the original's file the project was opened from in this sitting
    pub orig_path: Option<PathBuf>,
    /// a copy being written in the background: its name, and what comes back
    pub copying: Option<(String, std::sync::mpsc::Receiver<Result<Vec<String>, String>>)>,
    pub orig_title: String,
    pub orig_lines: Vec<String>,
    pub orig_png: Option<Vec<u8>>,
    pub orig_tex: Option<egui::TextureHandle>,
    pub hover_text: String,
    /// what the tools of `more.rs` remember
    pub more: crate::more::MoreState,
    /// the tool of `steps.rs` in use
    pub step: crate::steps::StepState,
    /// what the windows of the added tools remember
    pub kit: crate::panels::KitState,
}

pub fn mirror_pt(p: P2, a: P2, b: P2) -> P2 {
    let d = (b - a).norm();
    let v = p - a;
    a + d * (2.0 * v.dot(d)) - v
}

/// "3" -> "4", "A" -> "B", "Level 2" -> "Level 3".
pub fn next_name(last: &str) -> String {
    let digits: String = last.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
    if !digits.is_empty() {
        let n: u64 = digits.parse().unwrap_or(0);
        return format!("{}{}", &last[..last.len() - digits.len()], n + 1);
    }
    match last.chars().last() {
        Some(c) if c.is_ascii_alphabetic() && c != 'Z' && c != 'z' => {
            let mut s: String = last[..last.len() - 1].to_string();
            s.push((c as u8 + 1) as char);
            s
        }
        _ => format!("{}1", last),
    }
}

/// The detail level a drawing gets from its scale. Bounds read from the original:
/// 1:50 and 1:10 for metric projects, 1:48 and 1:12 for imperial ones. A scale at a bound
/// belongs to the coarser side, as the original's own table shows for its metric starting
/// project (1:50 Coarse, 1:25 to 1:10 Medium, 1:5 Fine).
pub fn detail_for_scale(u: UnitSys, scale: f64) -> u8 {
    let (coarse, fine) = match u {
        UnitSys::Metric => (50.0, 10.0),
        UnitSys::Imperial => (48.0, 12.0),
    };
    if scale >= coarse {
        0
    } else if scale >= fine {
        1
    } else {
        2
    }
}

/// What to do once the changes are seen to: close the window.
pub const LEAVE: u8 = 9;
/// How many projects the home screen lists.
pub const RECENT_MOST: usize = 16;
/// (a file action: close the project and show the home screen)
pub const CLOSE: u8 = 8;

fn clean_file_name(s: &str) -> String {
    s.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect()
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, shot: Option<PathBuf>, start_view: Option<String>, start_tab: Option<String>) -> App {
        crate::ui::apply_theme(&cc.egui_ctx);
        let mut app = App::with(Doc::sample(), shot);
        app.kit.opts = crate::panels::Opts::load();
        if let Some(name) = start_view {
            app.show_view_named(&name);
        }
        if let Some(name) = start_tab {
            if let Some(i) = crate::catalog::TABS.iter().position(|t| t.name.eq_ignore_ascii_case(&name)) {
                app.tab = i;
            }
        }
        app
    }

    /// The program's state around a project, before any window is drawn.
    pub fn with(doc: Doc, shot: Option<PathBuf>) -> App {
        let mut app = App {
            home: false,
            pic_at: None,
            pic_asked: false,
            home_pics: HashMap::new(),
            doc,
            undo: vec![],
            redo: vec![],
            open: vec![],
            active: 0,
            cams: HashMap::new(),
            prim_cache: None,
            start_zoom: None,
            clicks: vec![],
            wheel: 0.0,
            pic_tex: Default::default(),
            prim_stamp: 0,
            fast_paint: Default::default(),
            hides: HashMap::new(),
            tab: 0,
            ctx_name: String::new(),
            ctx_prev: 0,
            tool: Tool::Select,
            tool_cmd: String::new(),
            sel: vec![],
            pts: vec![],
            typed: String::new(),
            keybuf: String::new(),
            cur_type: HashMap::new(),
            chain: true,
            rect_mode: true,
            linear_dim: false,
            multiple: false,
            keep_original: true,
            tag_on_place: true,
            place_rot: 0.0,
            place_structural: false,
            offset_dist: mm(1000.0),
            array_n: 3,
            status: "Ready".into(),
            path: None,
            dirty: false,
            shot,
            frame: 0,
            thin: false,
            show_props: true,
            prop_kind: None,
            sel_pinned: true,
            from_sheet: None,
            all_grips: false,
            prop_order: 0,
            ribbon_folded: false,
            ribbon_peek: false,
            active_ws: String::new(),
            active_opt: String::new(),
            ws_mark: None,
            show_browser: true,
            browse: 0,
            browse_find: String::new(),
            browse_pick: None,
            dlg: Dlg::None,
            clip: vec![],
            match_src: None,
            pick1: None,
            align_ref: None,
            measured: None,
            drag: Drag::None,
            cursor: p2(0.0, 0.0),
            pending: None,
            canvas_rect: egui::Rect::NOTHING,
            img_export: None,
            last_edit: -10.0,
            first: None,
            text_buf: String::new(),
            sched_kind: Kind::Door,
            sched: Default::default(),
            type_kind: Kind::Wall,
            type_name: String::new(),
            clashes: vec![],
            snap_len_text: String::new(),
            snap_ang_text: String::new(),
            last_title: String::new(),
            orig_path: None,
            copying: None,
            orig_title: String::new(),
            orig_lines: vec![],
            orig_png: None,
            orig_tex: None,
            hover_text: String::new(),
            more: Default::default(),
            step: Default::default(),
            kit: Default::default(),
        };
        app.open_defaults();
        app
    }

    /// Opens the drawing with this name (or sheet number), if there is one.
    pub fn show_view_named(&mut self, name: &str) {
        let found = self.doc.views.iter().find(|v| v.name.eq_ignore_ascii_case(name) || v.sheet_no.eq_ignore_ascii_case(name)).map(|v| v.id);
        if let Some(id) = found {
            self.open_view(id);
        }
    }

    fn open_defaults(&mut self) {
        self.open.clear();
        for k in [ViewKind::Plan, ViewKind::ThreeD, ViewKind::Sheet] {
            if let Some(v) = self.doc.views.iter().find(|v| v.kind == k) {
                self.open.push(v.id);
            }
        }
        if self.open.is_empty() {
            if let Some(v) = self.doc.views.first() {
                self.open.push(v.id);
            }
        }
        let first = self.doc.start_view;
        if self.doc.view(first).is_some() {
            self.open.retain(|i| *i != first);
            self.open.insert(0, first);
        }
        self.active = self.open.first().copied().unwrap_or(0);
    }

    // ---------- undo ----------
    pub fn push_undo(&mut self) {
        self.ws_mark.get_or_insert(self.doc.next_id);
        self.undo.push(self.doc.clone());
        if self.undo.len() > 80 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }
    /// Things made by a change since the last picture of the window go into the active workset
    /// and the active design option.
    pub fn to_active_workset(&mut self) {
        let Some(mark) = self.ws_mark.take() else { return };
        // (another project may have been opened since: its numbers say nothing)
        if self.doc.next_id < mark {
            return;
        }
        let ws = Some(self.active_ws.clone()).filter(|w| !w.is_empty() && self.doc.table("Worksets").iter().any(|r| r[0] == *w));
        let opt = Some(self.active_opt.clone()).filter(|o| !o.is_empty() && self.doc.table("Design Options").iter().any(|r| format!("{}: {}", r[0], r[1]) == *o));
        for (name, give) in [("Workset", ws), ("Option", opt)] {
            let Some(give) = give else { continue };
            // (below my next number: a teammate's numbers lie above it and are never mine)
            let next = self.doc.next_id;
            for e in self.doc.elems.iter_mut().filter(|e| e.id >= mark && e.id < next && e.prop(name).is_empty()) {
                e.set_prop(name, &give);
            }
        }
    }
    pub fn do_undo(&mut self) {
        if let Some(d) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.doc, d));
            self.after_restore();
            self.status = "Undid the last change.".into();
        } else {
            self.status = "Nothing to undo.".into();
        }
    }
    pub fn do_redo(&mut self) {
        if let Some(d) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.doc, d));
            self.after_restore();
            self.status = "Redid the change.".into();
        } else {
            self.status = "Nothing to redo.".into();
        }
    }
    fn after_restore(&mut self) {
        // (scripts that wait for changes do not answer steps back)
        self.kit.assist.seen = None;
        self.pts.clear();
        self.typed.clear();
        self.dirty = true;
        let keep: Vec<Id> = self.sel.iter().copied().filter(|i| self.exists(*i)).collect();
        self.sel = keep;
    }
    /// For panels that edit the model directly: remember the state before, and file an undo step if it changed.
    pub fn track_end(&mut self, before: Doc, now: f64) {
        if before != self.doc {
            // (a window that keeps its own step, or after which steps back make no sense, has seen to it)
            if now - self.last_edit > 0.7 && self.undo.last() != Some(&before) {
                self.undo.push(before);
                if self.undo.len() > 80 {
                    self.undo.remove(0);
                }
                self.redo.clear();
            }
            self.last_edit = now;
            self.dirty = true;
        }
    }

    // ---------- lookups ----------
    pub fn av(&self) -> View {
        self.doc.view(self.active).cloned().unwrap_or_default()
    }
    pub fn exists(&self, id: Id) -> bool {
        self.doc.get(id).is_some() || self.doc.grids.iter().any(|g| g.id == id) || self.doc.level(id).is_some() || self.doc.view(id).is_some() || self.doc.views.iter().any(|v| v.placed.iter().any(|p| p.id == id))
    }
    pub fn describe(&self, id: Id) -> String {
        if let Some(e) = self.doc.get(id) {
            let extra = match e.kind {
                Kind::Room => format!("{} {}", e.text, e.mark),
                Kind::Tag => self.doc.tag_text(e).replace('\n', " "),
                _ => e.ty.clone(),
            };
            return format!("{} : {}", e.kind.label(), extra);
        }
        if let Some(g) = self.doc.grids.iter().find(|g| g.id == id) {
            return format!("Grids : Grid {}", g.name);
        }
        if let Some(l) = self.doc.level(id) {
            return format!("Levels : {}", l.name);
        }
        if let Some(v) = self.doc.view(id) {
            return format!("Views : {} : {}", v.kind.group(), v.name);
        }
        for v in &self.doc.views {
            if let Some(p) = v.placed.iter().find(|p| p.id == id) {
                return format!("Viewports : {}", self.doc.view(p.view).map(|x| x.name.clone()).unwrap_or_default());
            }
        }
        String::new()
    }
    pub fn fix_views(&mut self) {
        let ids: Vec<Id> = self.doc.views.iter().map(|v| v.id).collect();
        self.open.retain(|i| ids.contains(i));
        if self.open.is_empty() {
            if let Some(f) = ids.first() {
                self.open.push(*f);
            }
        }
        if !self.open.contains(&self.active) {
            self.active = self.open.first().copied().unwrap_or(0);
        }
    }
    pub fn open_view(&mut self, id: Id) {
        if self.doc.view(id).is_none() {
            return;
        }
        if !self.open.contains(&id) {
            self.open.push(id);
        }
        if self.active != id {
            self.active = id;
            self.pts.clear();
            self.typed.clear();
            self.sel.clear();
            self.measured = None;
        }
    }
    pub fn ty_of(&self, k: Kind) -> Option<String> {
        if let Some(t) = self.cur_type.get(&k) {
            if self.doc.find_type(k, t).is_some() {
                return Some(t.clone());
            }
        }
        self.doc.types.iter().find(|t| t.kind == k).map(|t| t.name.clone())
    }
    pub fn loc_of(&self, e: &Element) -> P2 {
        match e.kind.geo() {
            Geo::Hosted => self.doc.hosted_frame(e).map(|(c, _, n, hw)| c + n * (hw + mm(500.0))).unwrap_or(p2(0.0, 0.0)),
            Geo::Line if e.pts.len() >= 2 => e.pts[0].lerp(e.pts[1], 0.5),
            Geo::Poly if e.pts.len() >= 3 => poly_centroid(&e.pts),
            _ => e.pts.first().copied().unwrap_or(p2(0.0, 0.0)),
        }
    }
    pub fn sel_center(&self) -> P2 {
        let mut lo = p2(f64::MAX, f64::MAX);
        let mut hi = p2(f64::MIN, f64::MIN);
        let mut add = |p: P2| {
            lo = p2(lo.x.min(p.x), lo.y.min(p.y));
            hi = p2(hi.x.max(p.x), hi.y.max(p.y));
        };
        for id in &self.sel {
            if let Some(e) = self.doc.get(*id) {
                if e.kind.geo() == Geo::Hosted {
                    add(self.loc_of(e));
                } else {
                    e.pts.iter().for_each(|p| add(*p));
                }
            } else if let Some(g) = self.doc.grids.iter().find(|g| g.id == *id) {
                add(g.a);
                add(g.b);
            }
        }
        if lo.x > hi.x {
            p2(0.0, 0.0)
        } else {
            lo.lerp(hi, 0.5)
        }
    }

    // ---------- tools ----------
    pub fn set_tool(&mut self, t: Tool) {
        self.tool = t;
        self.pts.clear();
        self.typed.clear();
        self.match_src = None;
        self.pick1 = None;
        self.align_ref = None;
        self.measured = None;
        if t == Tool::Select {
            self.tool_cmd.clear();
        }
        self.status = self.prompt();
    }
    pub fn prompt(&self) -> String {
        let need_sel = self.sel.is_empty();
        match self.tool {
            Tool::Select => "Click to select, drag to move, drag on empty space to select with a box. Ctrl+click adds.".into(),
            Tool::Place(k) => match k.geo() {
                Geo::Line => {
                    if self.pts.is_empty() {
                        format!("{}: click the start point.", k.label())
                    } else {
                        format!("{}: click the end point, or type a length and press Enter. Esc to stop.", k.label())
                    }
                }
                Geo::Poly => {
                    if self.rect_mode {
                        format!("{}: click two opposite corners.", k.label())
                    } else {
                        format!("{}: click each corner; double-click or press Enter to finish.", k.label())
                    }
                }
                Geo::Point => format!("{}: click to place. Space turns it a quarter.", k.label()),
                Geo::Hosted => format!("{}: click on a wall. Space flips the side.", k.label()),
                Geo::Dim => {
                    if k == Kind::AngDim {
                        "Angular dimension: click the corner, a point on each side, then where the arc goes.".into()
                    } else {
                        "Dimension: click two points, then where the dimension line goes.".into()
                    }
                }
                Geo::Tag => "Tag: click an element.".into(),
            },
            Tool::Level => "Level: click a height in an elevation or section.".into(),
            Tool::Grid => "Grid: click the start and end of the grid line in a plan.".into(),
            Tool::Tag(_) => "Tag: click an element to tag it.".into(),
            Tool::Move if need_sel => "Move: click an element first.".into(),
            Tool::Move => "Move: click a start point, then where it should go.".into(),
            Tool::Copy if need_sel => "Copy: click an element first.".into(),
            Tool::Copy => "Copy: click a start point, then where the copy should go.".into(),
            Tool::Rotate if need_sel => "Rotate: click an element first.".into(),
            Tool::Rotate => "Rotate: click a start direction and an end direction, or type an angle and press Enter.".into(),
            Tool::Mirror if need_sel => "Mirror: click an element first.".into(),
            Tool::Mirror => "Mirror: click two points of the mirror line.".into(),
            Tool::Array if need_sel => "Array: click an element first.".into(),
            Tool::Array => "Array: click a start point, then the position of the second copy.".into(),
            Tool::Offset => "Offset: click beside a wall or line, on the side where the copy should go.".into(),
            Tool::Trim => "Trim/Extend: click the first wall or line (the part to keep), then the second.".into(),
            Tool::Split => "Split: click a wall or line where it should be cut.".into(),
            Tool::Align => "Align: click the line to align to, then the edge that should move onto it.".into(),
            Tool::Measure => "Measure: click two points.".into(),
            Tool::Match => "Match Type: click the element to copy the type from, then the ones to change.".into(),
            Tool::More(t) => t.prompt(need_sel, self.align_ref.is_none()).into(),
            Tool::Step(i) => self.step_prompt(i),
        }
    }
    pub fn escape(&mut self) {
        if !self.pts.is_empty() || !self.typed.is_empty() || self.pick1.is_some() || self.align_ref.is_some() || self.step.stage > 0 {
            self.step.stage = 0;
            self.step.got = Default::default();
            self.pts.clear();
            self.typed.clear();
            self.pick1 = None;
            self.align_ref = None;
            self.status = self.prompt();
        } else if self.tool != Tool::Select {
            self.set_tool(Tool::Select);
        } else {
            self.sel.clear();
        }
        self.keybuf.clear();
    }
    pub fn enter(&mut self) {
        if !self.typed.is_empty() {
            let t = std::mem::take(&mut self.typed);
            if self.tool == Tool::Rotate && !self.sel.is_empty() {
                if let Ok(deg) = t.trim().parse::<f64>() {
                    let v = self.av();
                    let c = self.sel_center();
                    self.push_undo();
                    let ids = self.sel.clone();
                    self.xform(&ids, Xf::Rot(c, deg.to_radians()), &v, false);
                    self.status = format!("Rotated {:.2}°.", deg);
                    self.pts.clear();
                }
                return;
            }
            if let (Some(base), Some(len)) = (self.pts.last().copied(), parse_len(&t, self.doc.units)) {
                let dir = (self.cursor - base).norm();
                self.pending = Some(base + dir * len);
            }
            return;
        }
        if let Tool::Place(k) = self.tool {
            if k.geo() == Geo::Poly && self.pts.len() >= 3 {
                self.finish_poly(k);
            }
        }
        if self.tool == Tool::More(crate::more::Extra::BeamSystem) && self.pts.len() >= 3 {
            self.finish_beams();
        }
        if let Tool::Step(i) = self.tool {
            self.step_enter(i);
        }
    }

    // ---------- changing elements ----------
    /// Dimensions go along with what they measure, whatever changed it.
    fn dims_follow(&mut self, ctx: &egui::Context) {
        let (mut changed, mut gone) = self.doc.follow_dims();
        if self.hold_ties() {
            changed = true;
            gone += self.doc.follow_dims().1;
        }
        if gone > 0 {
            let doc = &self.doc;
            self.sel.retain(|i| doc.get(*i).is_some() || doc.grids.iter().any(|g| g.id == *i) || doc.level(*i).is_some() || doc.views.iter().any(|v| v.id == *i || v.placed.iter().any(|p| p.id == *i)));
            self.status = if gone == 1 { "A dimension went with what it measured.".into() } else { format!("{} dimensions went with what they measured.", gone) };
        }
        if changed {
            ctx.request_repaint();
        }
    }
    pub fn xform(&mut self, ids: &[Id], xf: Xf, v: &View, stretch: bool) {
        let set: HashSet<Id> = ids.iter().copied().collect();
        // trims, bars, plates, parts and openings go along with what they sit on
        let riders: Vec<Id> = self.doc.elems.iter().filter(|e| !set.contains(&e.id) && !e.kind.is_anno() && e.kind.geo() != Geo::Hosted && e.host.map(|h| set.contains(&h) && self.doc.get(h).map(|h| !h.pinned).unwrap_or(false)).unwrap_or(false)).map(|e| e.id).collect();
        let ids: Vec<Id> = ids.iter().copied().chain(riders).collect();
        let f = |p: P2| match xf {
            Xf::Move(d) => p + d,
            Xf::Rot(c, a) => p.rot_about(c, a),
            Xf::Mirror(a, b) => mirror_pt(p, a, b),
        };
        let mut old_ends: Vec<(Id, P2)> = vec![];
        for id in &ids {
            if let Some(i) = self.doc.elems.iter().position(|e| e.id == *id) {
                let e = self.doc.elems[i].clone();
                if e.pinned {
                    self.status = "Pinned elements stay where they are. Unpin first (UP).".into();
                    continue;
                }
                if !e.kind.is_anno() && !v.kind.is_plan() {
                    self.status = "Move building elements in a floor plan.".into();
                    continue;
                }
                let mut n = e.clone();
                if e.kind.geo() == Geo::Hosted {
                    if e.host.map(|h| set.contains(&h)).unwrap_or(false) {
                        continue;
                    }
                    if let (Xf::Move(d), Some((_, dir, _, _))) = (xf, self.doc.hosted_frame(&e)) {
                        if let Some(p) = n.pts.first_mut() {
                            p.x += d.dot(dir);
                        }
                    }
                } else {
                    if e.kind == Kind::Wall && stretch {
                        for p in &e.pts {
                            old_ends.push((e.level, *p));
                        }
                    }
                    // (the measured points of a dimension stay on what stays)
                    for p in n.pts.iter_mut().skip(self.doc.free_from(&e, &set)) {
                        *p = f(*p);
                    }
                    for p in n.cuts.iter_mut().flat_map(|c| c.pts.iter_mut()) {
                        *p = f(*p);
                    }
                    for p in &mut n.p3 {
                        let q = f(p2(p[0], p[1]));
                        (p[0], p[1]) = (q.x, q.y);
                    }
                    match xf {
                        Xf::Rot(_, a) => n.rot += a,
                        Xf::Mirror(a, b) => n.rot = 2.0 * (b - a).angle() - n.rot,
                        _ => {}
                    }
                }
                self.doc.elems[i] = n;
            } else if let Some(g) = self.doc.grids.iter_mut().find(|g| g.id == *id) {
                g.a = f(g.a);
                g.b = f(g.b);
                if let Some(m) = g.mid {
                    g.mid = Some(f(m));
                }
            } else if let Some(l) = self.doc.levels.iter_mut().find(|l| l.id == *id) {
                if let Xf::Move(d) = xf {
                    if matches!(v.kind, ViewKind::Elevation | ViewKind::Section) {
                        l.elev += d.y;
                    }
                }
            } else if let Xf::Move(d) = xf {
                for vw in &mut self.doc.views {
                    for pl in &mut vw.placed {
                        if pl.id == *id {
                            pl.pos = pl.pos + d;
                        }
                    }
                }
            }
        }
        if let Xf::Move(d) = xf {
            if !old_ends.is_empty() {
                for e in &mut self.doc.elems {
                    if e.kind == Kind::Wall && !set.contains(&e.id) && !e.pinned {
                        let level = e.level;
                        for p in &mut e.pts {
                            if old_ends.iter().any(|(l, q)| *l == level && q.dist(*p) < 1e-3) {
                                *p = *p + d;
                            }
                        }
                    }
                }
            }
        }
        self.doc.levels.sort_by(|a, b| a.elev.partial_cmp(&b.elev).unwrap());
    }

    fn next_mark(&self, k: Kind) -> String {
        let n = self.doc.elems.iter().filter(|x| x.kind == k).filter_map(|x| x.mark.parse::<u64>().ok()).max().unwrap_or(0);
        format!("{}", n + 1)
    }
    pub fn next_grid_name(&self) -> String {
        let mut name = self.doc.grids.iter().max_by_key(|g| g.id).map(|g| next_name(&g.name)).unwrap_or_else(|| "1".into());
        while self.doc.grids.iter().any(|g| g.name == name) {
            name = next_name(&name);
        }
        name
    }
    pub fn next_level_name(&self) -> String {
        let mut name = self.doc.levels.iter().max_by_key(|l| l.id).map(|l| next_name(&l.name)).unwrap_or_else(|| "Level 1".into());
        while self.doc.levels.iter().any(|l| l.name == name) {
            name = next_name(&name);
        }
        name
    }
    /// Copies elements (and the doors and windows they carry); returns the new ids.
    pub fn duplicate(&mut self, ids: &[Id]) -> Vec<Id> {
        let mut src: Vec<Element> = self.doc.elems.iter().filter(|e| ids.contains(&e.id)).cloned().collect();
        let kids: Vec<Element> = self.doc.elems.iter().filter(|e| (e.kind.geo() == Geo::Hosted || (!e.kind.is_anno() && crate::kit::KIT_KINDS.contains(&e.kind))) && e.host.map(|h| ids.contains(&h)).unwrap_or(false) && !ids.contains(&e.id)).cloned().collect();
        src.extend(kids);
        let mut out = self.insert_copies(src, None);
        let grids: Vec<Grid> = self.doc.grids.iter().filter(|g| ids.contains(&g.id)).cloned().collect();
        for mut g in grids {
            g.id = self.doc.new_id();
            g.name = self.next_grid_name();
            out.push(g.id);
            self.doc.grids.push(g);
        }
        out
    }
    pub fn insert_copies(&mut self, src: Vec<Element>, level: Option<Id>) -> Vec<Id> {
        let mut map = HashMap::new();
        for e in &src {
            map.insert(e.id, self.doc.new_id());
        }
        let mut out = vec![];
        // a copied group is a group of its own
        let mut groups: HashMap<Id, Id> = HashMap::new();
        for mut e in src {
            e.id = map[&e.id];
            if e.group != 0 {
                e.group = *groups.entry(e.group).or_insert_with(|| self.doc.new_id());
            }
            if let Some(h) = e.host {
                if let Some(n) = map.get(&h) {
                    e.host = Some(*n);
                } else if self.doc.get(h).is_none() {
                    continue;
                }
            }
            if let Some(l) = level {
                if !e.kind.is_anno() && e.kind.geo() != Geo::Hosted && e.level != l {
                    e.level = l;
                    if e.top.is_some() {
                        e.top = self.doc.level_above(l).map(|x| x.id);
                    }
                }
            }
            if matches!(e.kind, Kind::Door | Kind::Window | Kind::Room) {
                e.mark = self.next_mark(e.kind);
            }
            out.push(e.id);
            self.doc.elems.push(e);
        }
        out
    }
    pub fn add_tag(&mut self, host: Id, pos: P2, view: Id) {
        let level = self.doc.view(view).map(|v| v.level).unwrap_or(0);
        let mut t = self.doc.make(Kind::Tag, level, None);
        t.view = Some(view);
        t.host = Some(host);
        t.pts = vec![pos];
        self.doc.elems.push(t);
    }
    pub fn delete_sel(&mut self) {
        if self.sel.is_empty() {
            self.status = "Nothing is selected.".into();
            return;
        }
        let mut ids = self.sel.clone();
        let levels: Vec<Id> = ids.iter().copied().filter(|i| self.doc.level(*i).is_some()).collect();
        let mut drop_levels = vec![];
        for l in levels {
            if self.doc.elems.iter().any(|e| e.level == l && !e.kind.is_anno()) || self.doc.levels.len() - drop_levels.len() <= 1 {
                self.status = "That level still has elements on it (or it is the only level), so it stays.".into();
                ids.retain(|i| *i != l);
            } else {
                drop_levels.push(l);
            }
        }
        ids.retain(|i| self.doc.view(*i).is_none());
        if ids.is_empty() {
            return;
        }
        self.push_undo();
        for l in &drop_levels {
            let gone: Vec<Id> = self.doc.views.iter().filter(|v| v.kind.is_plan() && v.level == *l).map(|v| v.id).collect();
            if self.doc.views.len() > gone.len() {
                for g in gone {
                    self.doc.remove_view(g);
                }
            }
        }
        let n = ids.len();
        self.doc.remove(&ids);
        self.sel.clear();
        self.status = format!("Deleted {} item(s).", n);
    }
    pub fn finish_poly(&mut self, k: Kind) {
        let v = self.av();
        let pts = std::mem::take(&mut self.pts);
        if pts.len() < 3 || poly_area(&pts).abs() < 1e-6 {
            return;
        }
        self.push_undo();
        let ty = self.ty_of(k);
        let mut e = self.doc.make(k, v.level, ty.as_deref());
        e.pts = pts;
        if k.is_anno() {
            e.view = Some(v.id);
        }
        if self.place_structural && k == Kind::Floor {
            e.structural = true;
        }
        let id = e.id;
        self.doc.elems.push(e);
        self.sel = vec![id];
        self.status = format!("Added to {}. {}", k.label(), self.prompt());
    }

    // ---------- commands ----------
    pub fn cmd(&mut self, id: &str, ctx: &egui::Context) {
        // (with no project open, only what starts or opens one, or is about the program)
        if self.home && !crate::home::allowed(id) {
            return;
        }
        use Kind::*;
        let place: Option<(Kind, Option<&str>)> = match id {
            "wall" => Some((Wall, None)),
            "struct_wall" => Some((Wall, Some("Structural Wall 250 mm"))),
            "door" => Some((Door, None)),
            "window" => Some((Window, None)),
            "component" => Some((Furniture, None)),
            "column" => Some((Column, None)),
            "roof" => Some((Roof, None)),
            "ceiling" => Some((Ceiling, None)),
            "floor" => Some((Floor, None)),
            "struct_floor" => Some((Floor, Some("Generic Floor 300 mm"))),
            "found_slab" => Some((Floor, Some("Foundation Slab 300 mm"))),
            "curtain_wall" => Some((CurtainWall, None)),
            "railing" => Some((Railing, None)),
            "ramp" => Some((Ramp, None)),
            "stair" => Some((Stair, None)),
            "model_text" => Some((ModelText, None)),
            "model_line" => Some((ModelLine, None)),
            "room" => Some((Room, None)),
            "room_sep" => Some((RoomSep, None)),
            "shaft" => Some((Shaft, None)),
            "ref_plane" => Some((RefPlane, None)),
            "beam" => Some((Beam, None)),
            "struct_column" => Some((StructColumn, None)),
            "brace" => Some((Brace, None)),
            "found_isolated" => Some((Foundation, None)),
            "found_wall" => Some((WallFooting, None)),
            "duct" => Some((Duct, None)),
            "air_terminal" => Some((AirTerminal, None)),
            "mech_equipment" => Some((MechEquip, None)),
            "pipe" => Some((Pipe, None)),
            "plumbing_fixture" => Some((Plumbing, None)),
            "sprinkler" => Some((Sprinkler, None)),
            "cable_tray" => Some((CableTray, None)),
            "conduit" => Some((Conduit, None)),
            "light_fixture" => Some((Light, None)),
            "elec_fixture" => Some((ElecFixture, None)),
            "elec_equipment" => Some((ElecEquip, None)),
            "dim_aligned" | "dim_linear" => Some((Dim, None)),
            "dim_angular" => Some((AngDim, None)),
            "spot_elev" => Some((SpotElev, None)),
            "detail_line" => Some((DetailLine, None)),
            "filled_region" => Some((Region, None)),
            "masking_region" => Some((Mask, None)),
            "rev_cloud" => Some((Cloud, None)),
            "text" => Some((Text, None)),
            "toposolid" => Some((Topo, None)),
            "property_line" => Some((PropertyLine, None)),
            "site_component" => Some((SiteComp, Some("Tree 4 m"))),
            "parking" => Some((SiteComp, Some("Parking Space 2500 x 5000"))),
            "section" => Some((SectionMark, None)),
            _ => None,
        };
        if let Some((k, ty)) = place {
            self.linear_dim = id == "dim_linear";
            self.place_structural = matches!(id, "struct_wall" | "struct_floor" | "found_slab");
            if let Some(t) = ty {
                let t = self.doc.find_type(k, t).map(|t| t.name.clone()).unwrap_or(t.to_string());
                self.cur_type.insert(k, t);
            }
            self.set_tool(Tool::Place(k));
            self.tool_cmd = id.to_string();
            return;
        }
        let tool = match id {
            "modify" => Some(Tool::Select),
            "level" => Some(Tool::Level),
            "grid" => Some(Tool::Grid),
            "tag" => Some(Tool::Tag(None)),
            "tag_room" => Some(Tool::Tag(Some(Room))),
            "move" => Some(Tool::Move),
            "copy" => Some(Tool::Copy),
            "rotate" => Some(Tool::Rotate),
            "mirror" => Some(Tool::Mirror),
            "array" => Some(Tool::Array),
            "offset" => Some(Tool::Offset),
            "trim" => Some(Tool::Trim),
            "split" => Some(Tool::Split),
            "align" => Some(Tool::Align),
            "measure" => Some(Tool::Measure),
            "match_type" => Some(Tool::Match),
            _ => None,
        };
        if let Some(t) = tool {
            self.set_tool(t);
            if t != Tool::Select {
                self.tool_cmd = id.to_string();
            }
            return;
        }
        if self.more_cmd(id) || self.kit_cmd(id, ctx) {
            return;
        }
        let v = self.av();
        match id {
            "undo" => self.do_undo(),
            "redo" => self.do_redo(),
            "new" => self.ask_discard(0),
            "new_imperial" => self.ask_discard(1),
            "open" => self.ask_discard(2),
            "open_sample" => self.ask_discard(3),
            "close_project" => self.ask_discard(CLOSE),
            "save" => self.save(false),
            "save_as" => self.save(true),
            "save_original" => self.save_original(),
            "export_dxf" => self.export("dxf", ctx),
            "export_dwg" => self.export("dwg", ctx),
            "export_dwg3d" => self.export("dwg3d", ctx),
            "export_dgn" => self.export("dgn", ctx),
            "export_dgn3d" => self.export("dgn3d", ctx),
            "export_dwfx" => self.export("dwfx", ctx),
            "export_dwfx_sheets" => self.export("dwfx sheets", ctx),
            "export_sat" => self.export("sat", ctx),
            "export_fbx" => self.export("fbx", ctx),
            "export_dae" => self.export("dae", ctx),
            "export_glb" => self.export("glb", ctx),
            "export_svg" => self.export("svg", ctx),
            "export_obj" => self.export("obj", ctx),
            "export_pdf" => self.export("pdf", ctx),
            "export_sheets" => self.export("sheets", ctx),
            "export_stl" => self.export("stl", ctx),
            "export_ifc" => self.export("ifc", ctx),
            "export_csv" => self.export("csv", ctx),
            "export_png" => self.export("png", ctx),
            "import_dxf" => self.import_dxf(),
            "exit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            "delete" => self.delete_sel(),
            "pin" | "unpin" => {
                if !self.sel.is_empty() {
                    self.push_undo();
                    for i in self.sel.clone() {
                        if let Some(e) = self.doc.get_mut(i) {
                            e.pinned = id == "pin";
                        }
                    }
                    self.status = if id == "pin" { "Pinned.".into() } else { "Unpinned.".into() };
                }
            }
            "demolish" => {
                if !self.sel.is_empty() {
                    self.push_undo();
                    for i in self.sel.clone() {
                        if let Some(e) = self.doc.get_mut(i) {
                            e.demolished = !e.demolished;
                        }
                    }
                    self.status = "Changed the demolished mark on the selection (shown dashed).".into();
                }
            }
            "cut" | "copy_clip" => {
                let ids = self.sel.clone();
                self.clip = self.doc.elems.iter().filter(|e| ids.contains(&e.id) || (e.kind.geo() == Geo::Hosted && e.host.map(|h| ids.contains(&h)).unwrap_or(false))).cloned().collect();
                self.status = format!("Copied {} element(s).", self.clip.len());
                if id == "cut" {
                    self.delete_sel();
                }
            }
            "paste" | "paste_same" => {
                if self.clip.is_empty() {
                    self.status = "Nothing has been copied yet.".into();
                } else {
                    self.push_undo();
                    let level = if v.kind.is_plan() { Some(v.level) } else { None };
                    let mut src = self.clip.clone();
                    for e in &mut src {
                        if e.kind.is_anno() {
                            e.view = Some(v.id);
                        }
                    }
                    let new = self.insert_copies(src, level);
                    if id == "paste" {
                        let d = if self.doc.units == UnitSys::Metric { mm(1000.0) } else { 3.0 };
                        let pv = View { kind: ViewKind::Plan, ..Default::default() };
                        self.xform(&new, Xf::Move(p2(d, -d)), &pv, false);
                    }
                    self.status = format!("Pasted {} element(s). Drag them where they belong.", new.len());
                    self.sel = new;
                    self.set_tool(Tool::Select);
                }
            }
            "create_similar" => {
                if let Some(e) = self.sel.first().and_then(|i| self.doc.get(*i)).cloned() {
                    self.cur_type.insert(e.kind, e.ty.clone());
                    self.sel.clear();
                    if e.kind == Tag {
                        self.set_tool(Tool::Tag(None));
                    } else {
                        self.set_tool(Tool::Place(e.kind));
                    }
                } else if self.sel.iter().any(|i| self.doc.grids.iter().any(|g| g.id == *i)) {
                    self.set_tool(Tool::Grid);
                } else if self.sel.iter().any(|i| self.doc.level(*i).is_some()) {
                    self.set_tool(Tool::Level);
                } else {
                    self.status = "Select an element first.".into();
                }
            }
            "hide_elem" => {
                if !self.sel.is_empty() {
                    self.push_undo();
                    let ids = self.sel.clone();
                    if let Some(vw) = self.doc.view_mut(self.active) {
                        vw.hidden_elems.extend(ids);
                    }
                    self.sel.clear();
                    self.status = "Hidden in this view. Use Reveal Hidden at the bottom of the view to see it again.".into();
                }
            }
            "hide_cat" => {
                let kinds: Vec<Kind> = self.sel.iter().filter_map(|i| self.doc.get(*i)).map(|e| e.kind).collect();
                if !kinds.is_empty() {
                    self.push_undo();
                    if let Some(vw) = self.doc.view_mut(self.active) {
                        vw.hidden_kinds.extend(kinds);
                    }
                    self.sel.clear();
                }
            }
            "isolate" => {
                if !self.sel.is_empty() {
                    self.hides.entry(self.active).or_default().isolate = self.sel.clone();
                    self.status = "Showing only the selection. Reset Temporary brings everything back.".into();
                }
            }
            "isolate_anno" => {
                // the annotations only; with a selection, it and the annotations that point at it
                let picked = self.sel.clone();
                let keep: Vec<Id> = self.doc.elems.iter().filter(|e| {
                    if picked.is_empty() {
                        e.kind.is_anno()
                    } else {
                        picked.contains(&e.id) || (e.kind.is_anno() && e.host.is_some_and(|h| picked.contains(&h)))
                    }
                }).map(|e| e.id).collect();
                if keep.is_empty() {
                    self.status = "There are no annotations to show.".into();
                } else {
                    self.hides.entry(self.active).or_default().isolate = keep;
                    self.status = if picked.is_empty() { "Showing the annotations only. Reset Temporary brings everything back.".into() } else { "Showing the selection and its annotations. Reset Temporary brings everything back.".into() };
                }
            }
            "temp_hide" => {
                if !self.sel.is_empty() {
                    let ids = self.sel.clone();
                    self.hides.entry(self.active).or_default().temp_hide.extend(ids);
                    self.sel.clear();
                }
            }
            "reset_hide" => {
                let reveal = self.hides.get(&self.active).map(|h| h.reveal).unwrap_or(false);
                self.hides.insert(self.active, Hide { reveal, ..Default::default() });
            }
            "unhide_all" => {
                self.push_undo();
                if let Some(vw) = self.doc.view_mut(self.active) {
                    vw.hidden_elems.clear();
                    vw.hidden_kinds.clear();
                }
            }
            "reveal" => {
                let h = self.hides.entry(self.active).or_default();
                h.reveal = !h.reveal;
            }
            "thin_lines" => self.thin = !self.thin,
            "zoom_fit" => {
                self.cams.remove(&self.active);
            }
            "toggle_props" => self.show_props = !self.show_props,
            "toggle_browser" => self.show_browser = !self.show_browser,
            "close_inactive" => self.open.retain(|i| *i == self.active),
            "view3d" => {
                let found = self.doc.views.iter().find(|x| x.kind == ViewKind::ThreeD).map(|x| x.id);
                let vid = match found {
                    Some(i) => i,
                    None => {
                        self.push_undo();
                        let i = self.doc.new_id();
                        let scale = self.doc.default_scale();
                        self.doc.views.push(View { id: i, kind: ViewKind::ThreeD, name: "{3D}".into(), scale, style: 2, ..Default::default() });
                        i
                    }
                };
                self.open_view(vid);
            }
            "plan_view" => {
                self.push_undo();
                let mut n = 0;
                for l in self.doc.levels.clone() {
                    for kind in [ViewKind::Plan, ViewKind::Ceiling] {
                        if !self.doc.views.iter().any(|x| x.kind == kind && x.level == l.id) {
                            let i = self.doc.new_id();
                            let scale = self.doc.default_scale();
                            self.doc.views.push(View { id: i, kind, name: l.name.clone(), level: l.id, scale, ..Default::default() });
                            n += 1;
                        }
                    }
                }
                self.status = format!("Made {} plan view(s). Every level now has a floor plan and a ceiling plan.", n);
            }
            "drafting_view" | "legend" => {
                self.push_undo();
                let kind = if id == "legend" { ViewKind::Legend } else { ViewKind::Drafting };
                let n = self.doc.views.iter().filter(|x| x.kind == kind).count() + 1;
                let i = self.doc.new_id();
                let name = format!("{} {}", if id == "legend" { "Legend" } else { "Drafting" }, n);
                self.doc.views.push(View { id: i, kind, name, scale: if id == "legend" { 50.0 } else { 20.0 }, detail: 1, ..Default::default() });
                self.open_view(i);
            }
            "dup_view" => {
                self.push_undo();
                let mut c = v.clone();
                c.id = self.doc.new_id();
                c.name = format!("{} Copy", v.name);
                c.src = None;
                if c.kind == ViewKind::Section {
                    if let Some(m) = v.src.and_then(|s| self.doc.get(s)).cloned() {
                        let mut m2 = m;
                        m2.id = self.doc.new_id();
                        c.src = Some(m2.id);
                        self.doc.elems.push(m2);
                    }
                }
                for p in &mut c.placed {
                    p.id = self.doc.new_id();
                }
                let i = c.id;
                self.doc.views.push(c);
                self.open_view(i);
            }
            "new_sheet" => {
                self.push_undo();
                let last = self.doc.views.iter().filter(|x| x.kind == ViewKind::Sheet).map(|x| x.sheet_no.clone()).max().unwrap_or_else(|| "A100".into());
                let i = self.doc.new_id();
                self.doc.views.push(View { id: i, kind: ViewKind::Sheet, name: "Unnamed".into(), sheet_no: next_name(&last), scale: 1.0, ..Default::default() });
                self.open_view(i);
            }
            "sheet_list" => {
                // a table of the project's sheets; one is enough, so an existing one is opened
                if let Some(i) = self.doc.views.iter().find(|x| x.sheet_list).map(|x| x.id) {
                    self.open_view(i);
                } else {
                    self.push_undo();
                    let i = self.doc.new_id();
                    self.doc.views.push(View { id: i, kind: ViewKind::Schedule, name: "Sheet List".into(), scale: 1.0, sheet_list: true, ..Default::default() });
                    self.open_view(i);
                }
            }
            "activate_view" => {
                let placed = (v.kind == ViewKind::Sheet).then(|| v.placed.iter().find(|p| self.sel.contains(&p.id)).map(|p| p.view)).flatten();
                match placed {
                    Some(pv) => {
                        self.from_sheet = Some(v.id);
                        self.open_view(pv);
                        self.status = "Working in the view of the sheet. View > Viewports > Deactivate View goes back to the sheet.".into();
                    }
                    None => self.status = "Select a view on a sheet first, then Activate View.".into(),
                }
            }
            "activate_controls" => {
                self.all_grips = !self.all_grips;
                self.status = if self.all_grips { "The grips of everything selected show; drag any of them.".into() } else { "Grips show when one thing is selected.".into() };
            }
            "deactivate_view" => match self.from_sheet.take().filter(|s| self.doc.view(*s).is_some()) {
                Some(s) => self.open_view(s),
                None => self.status = "No view of a sheet is active.".into(),
            },
            "place_view" => {
                if v.kind == ViewKind::Sheet {
                    self.dlg = Dlg::PlaceView;
                } else {
                    self.status = "Open a sheet first, then choose Place View.".into();
                }
            }
            "schedule" => self.dlg = Dlg::NewSchedule,
            "takeoff" => {
                self.push_undo();
                let i = self.doc.new_id();
                let n = self.doc.views.iter().filter(|x| x.takeoff).count();
                let name = if n == 0 { "Material Takeoff".to_string() } else { format!("Material Takeoff {}", n + 1) };
                self.doc.views.push(View { id: i, kind: ViewKind::Schedule, name, takeoff: true, ..Default::default() });
                self.open_view(i);
            }
            "tag_all" => {
                if !v.kind.is_plan() {
                    self.status = "Tag All works in a plan view.".into();
                } else {
                    self.push_undo();
                    let tagged: HashSet<Id> = self.doc.elems.iter().filter(|e| e.kind == Tag && e.view == Some(v.id)).filter_map(|e| e.host).collect();
                    let todo: Vec<(Id, P2)> = self
                        .doc
                        .elems
                        .iter()
                        .filter(|e| matches!(e.kind, Door | Window | Room) && !tagged.contains(&e.id))
                        .filter(|e| match e.kind {
                            Room => e.level == v.level,
                            _ => e.host.and_then(|h| self.doc.get(h)).map(|h| h.level == v.level).unwrap_or(false),
                        })
                        .map(|e| (e.id, self.loc_of(e)))
                        .collect();
                    let n = todo.len();
                    for (h, p) in todo {
                        self.add_tag(h, p, v.id);
                    }
                    self.status = format!("Added {} tag(s).", n);
                }
            }
            "warnings" => self.dlg = Dlg::Warnings,
            "interference" => {
                self.clashes = interference(&self.doc);
                self.dlg = Dlg::Interference;
            }
            "visibility" => self.dlg = Dlg::Visibility,
            "materials" => self.dlg = Dlg::Materials,
            "snaps" => {
                let u = self.doc.units;
                self.snap_len_text = self.doc.snaps.len_steps.iter().map(|s| fmt_len(*s, u)).collect::<Vec<_>>().join(" ; ");
                self.snap_ang_text = self.doc.snaps.ang_steps.iter().map(|s| format!("{:.3}", s.to_degrees())).collect::<Vec<_>>().join(" ; ");
                self.dlg = Dlg::Snaps;
            }
            "project_info" => self.dlg = Dlg::Info,
            "project_units" => self.dlg = Dlg::Units,
            "shortcuts" => self.dlg = Dlg::Shortcuts,
            "about" => self.dlg = Dlg::About,
            "ids_of_selection" => self.dlg = Dlg::Ids,
            "select_by_id" => {
                self.text_buf.clear();
                self.dlg = Dlg::SelectId;
            }
            "type_props" => {
                let k = self.sel.first().and_then(|i| self.doc.get(*i)).map(|e| (e.kind, e.ty.clone())).or_else(|| match self.tool {
                    Tool::Place(k) => self.ty_of(k).map(|t| (k, t)),
                    _ => None,
                });
                match k {
                    Some((k, t)) if self.doc.find_type(k, &t).is_some() => {
                        self.type_kind = k;
                        self.type_name = t;
                        self.dlg = Dlg::TypeProps;
                    }
                    _ => {
                        self.type_kind = Kind::Wall;
                        self.type_name = self.ty_of(Kind::Wall).unwrap_or_default();
                        self.dlg = Dlg::TypeProps;
                    }
                }
            }
            "purge" => {
                self.push_undo();
                let before = self.doc.types.len();
                // (the types of a family made here go with that family)
                let own = self.doc.kit.families.iter().flat_map(|f| f.types.iter().map(|t| (f.kind, f.full(t))));
                let used: HashSet<(Kind, String)> = self.doc.elems.iter().map(|e| (e.kind, e.ty.clone())).chain(own).collect();
                let mut kept: HashSet<Kind> = HashSet::new();
                let mut out = vec![];
                for t in self.doc.types.clone() {
                    if used.contains(&(t.kind, t.name.clone())) {
                        kept.insert(t.kind);
                        out.push(t);
                    }
                }
                for t in self.doc.types.clone() {
                    if !kept.contains(&t.kind) {
                        kept.insert(t.kind);
                        out.push(t);
                    }
                }
                self.doc.types = out;
                self.status = format!("Removed {} unused type(s). One type of each kind is always kept.", before - self.doc.types.len());
            }
            other => self.status = format!("\"{}\" is not built yet in this version.", other),
        }
    }

    // ---------- files ----------
    fn ask_discard(&mut self, action: u8) {
        if self.dirty {
            self.dlg = Dlg::Discard(action);
        } else {
            self.run_file_action(action);
        }
    }
    pub fn run_file_action(&mut self, action: u8) {
        match action {
            0 => self.load_doc(Doc::new(UnitSys::Metric), None),
            1 => self.load_doc(Doc::new(UnitSys::Imperial), None),
            2 => self.open_file(),
            LEAVE => self.kit.leave = true,
            CLOSE if self.shot.is_none() && self.pic_file().is_some() && !matches!(self.pic_at, Some((_, true))) => {
                // (a picture of it for the home screen first, once menus and questions are gone)
                self.dlg = Dlg::None;
                self.pic_at = Some((self.frame + 3, true));
            }
            CLOSE => self.close_now(),
            _ => self.load_doc(Doc::sample(), None),
        }
    }
    /// The window is asked to close: with changes that are not saved it stays until the person
    /// has said what to do with them.
    pub fn closing(&mut self, ctx: &egui::Context) {
        if self.shot.is_none() && self.dirty && !self.kit.leave && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            self.dlg = Dlg::Discard(LEAVE);
        }
    }
    /// Puts a project at the top of the recently used ones on the home screen.
    pub fn remember(&mut self, p: &std::path::Path) {
        if self.shot.is_some() {
            return;
        }
        let p = crate::home::key(p);
        let r = &mut self.kit.opts.recent;
        r.retain(|x| *x != p);
        r.insert(0, p);
        r.truncate(RECENT_MOST);
        self.kit.opts.save();
    }
    pub fn load_doc(&mut self, doc: Doc, path: Option<PathBuf>) {
        self.home = false;
        self.pic_at = None;
        if let Some(p) = &path {
            self.remember(p);
            if crate::home::pic_path(p).is_some_and(|f| !f.exists()) {
                self.pic_at = Some((self.frame + 40, false));
            }
        }
        self.doc = doc;
        // (nothing of another project is "made here": it keeps the worksets it has)
        self.ws_mark = None;
        self.active_ws.clear();
        self.active_opt.clear();
        self.from_sheet = None;
        self.last_edit = f64::INFINITY;
        self.undo.clear();
        self.redo.clear();
        self.sel.clear();
        self.cams.clear();
        self.pic_tex = Default::default();
        self.hides.clear();
        self.cur_type.clear();
        self.path = path;
        self.dirty = false;
        self.open_defaults();
        self.set_tool(Tool::Select);
        self.hold_scripts();
        self.status = "Ready".into();
    }
    fn open_file(&mut self) {
        if self.shot.is_some() {
            return;
        }
        let Some(path) = crate::buttons::FileDialog::new()
            .add_filter("All supported files", &["bimcraft", "atrium", "json", "rvt", "rte", "rfa", "rft"])
            .add_filter("BIMCraft project", &["bimcraft", "atrium", "json"])
            .add_filter("Original program's project or template", &["rvt", "rte"])
            .add_filter("Original program's family", &["rfa", "rft"])
            .pick_file()
        else {
            return;
        };
        self.open_path(path);
    }
    /// Opens a BIMCraft project, or reads one of the original program's files: a project or
    /// template becomes a new project here, a family adds its types to the open project.
    pub fn open_path(&mut self, path: PathBuf) {
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ["rvt", "rte", "rfa", "rft"].contains(&ext.as_str()) {
            let file_name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let stem = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let (f, extras) = match crate::orig::read_all(&path) {
                Ok(f) => f,
                Err(e) => {
                    self.status = format!("Could not read {}: {}", file_name, e);
                    return;
                }
            };
            let mut lines = vec![format!("A {} saved by release {} (build {}).", f.kind, if f.format.is_empty() { "unknown" } else { &f.format }, if f.build.is_empty() { "unknown" } else { &f.build })];
            match (&f.family, f.kind.starts_with("family")) {
                (Some(fam), true) => {
                    self.push_undo();
                    let made = crate::rvt_family::family_shape(&path).unwrap_or_default();
                    let (n, kind) = crate::orig::add_family_with(&mut self.doc, fam, made.shape.as_ref());
                    self.dirty |= n > 0;
                    lines.push(format!("Family \"{}\", category {}.", fam.name, if fam.category.is_empty() { "unknown" } else { &fam.category }));
                    lines.push(format!("Added {} types to this project as {} types, with the sizes the file lists:", n, kind.label()));
                    for (t, params) in fam.types.iter().take(40) {
                        let sizes: Vec<String> = params.iter().filter(|(k, _)| ["Width", "Height", "Depth", "Length"].contains(&k.as_str())).map(|(k, v)| format!("{} {}", k, v)).collect();
                        lines.push(format!("   {}   {}", t, sizes.join(", ")));
                    }
                    match &made.shape {
                        Some(s) if kind.geo() == Geo::Point => {
                            let size = [0, 1, 2].map(|k| fmt_len(s.hi[k] - s.lo[k], self.doc.units)).join(" x ");
                            lines.push(format!("Its shape came in too: {} faces from {} pieces, {size}. Whatever is placed with these types shows it.", s.faces.len(), made.pieces));
                            let stretched = crate::orig::family_stretch(fam, s, self.doc.units).iter().filter(|f| f.iter().any(|x| (x - 1.0).abs() > 1e-9)).count();
                            lines.push(match stretched {
                                0 => "Every type shows the shape the file was saved with: a family file keeps the shape of one size only, and the sizes it lists do not tell how the other sizes differ from it.".to_string(),
                                n => format!("A family file keeps the shape of one size only. {n} of the other types show that shape stretched to their own width, depth and height; the finer rules inside the family (a leg that keeps its thickness, a shelf more) are not followed."),
                            });
                        }
                        Some(s) if matches!(kind, Kind::Door | Kind::Window) => {
                            lines.push(match s.plan.len() {
                                0 => format!("Its shape came in too: {} faces from {} pieces. Doors and windows placed with these types show it in 3D, elevations and sections; the file keeps no plan symbol, so plans show BIMCraft's own door swing and window lines.", s.faces.len(), made.pieces),
                                n => format!("Its shape came in too: {} faces from {} pieces, and its plan symbol: {n} lines, swing and all. Doors and windows placed with these types show the shape in 3D, elevations and sections and the family's own lines in plans.", s.faces.len(), made.pieces),
                            });
                            lines.push(match crate::orig::opening_fit(fam, s, kind, self.doc.units) {
                                Some((w, h, _)) => format!("A family file keeps the shape of one size only, here {} x {}. The other sizes show it fitted to their own width and height: the frame and trim keep their width, the leaf or glass between them grows or shrinks (BIMCraft's own rule; the family's own rules are not read). In a wall of another thickness the trim moves to that wall's faces.", fmt_len(w, self.doc.units), fmt_len(h, self.doc.units)),
                                None => "The sizes it lists do not match its shape, so every type shows the shape as it was saved.".to_string(),
                            });
                        }
                        Some(_) => lines.push("Its shape was read, but this kind of thing is drawn with BIMCraft's own symbol.".into()),
                        None => lines.push("The file keeps no solid shape of its own (a family made only of lines, hollows or other families' rules): its types are drawn with BIMCraft's own symbol for that kind.".into()),
                    }
                    self.status = format!("Added {} types from {}", n, file_name);
                    self.home = false;
                }
                (_, true) => lines.push("This family file does not list its types, so nothing was added.".into()),
                _ => {
                    let name = if f.kind == "template" { "Project1".to_string() } else { stem };
                    let (mut doc, more) = crate::orig::to_doc_with(&f, &name, &extras);
                    doc.from_file = FromFile { file: file_name.clone(), size: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0), name };
                    lines.extend(extras.notes.iter().cloned());
                    self.load_doc(doc, None);
                    self.remember(&path);
                    if let (Some(png), Some(to), None) = (&f.preview_png, crate::home::pic_path(&path), &self.shot) {
                        crate::home::keep_pic(&to, png);
                    }
                    self.orig_path = Some(path.clone());
                    self.dirty = true;
                    lines.extend(more);
                    lines.push("Save keeps everything in a BIMCraft project file. File > Save a Revit Copy writes changed names, numbers, marks, comments, text notes, view scales and moved furniture (standing by itself or staying on its level floor) into a copy of this file; new, deleted and resized things, level heights and things attached to walls cannot be written into it.".into());
                    self.status = format!("Opened {}", file_name);
                }
            }
            self.orig_title = file_name;
            self.orig_lines = lines;
            self.orig_png = f.preview_png;
            self.orig_tex = None;
            self.dlg = Dlg::Original;
            return;
        }
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str::<Doc>(&s).map_err(|e| e.to_string())) {
            Ok(mut doc) if !doc.views.is_empty() && !doc.levels.is_empty() => {
                crate::links::beside(&mut doc, &path);
                self.load_doc(doc, Some(path.clone()));
                self.status = format!("Opened {}", path.display());
            }
            Ok(_) => self.status = "That file has no levels or views, so it was not opened.".into(),
            Err(e) => self.status = format!("Could not open that file: {}", e),
        }
    }
    /// Writes the changed words into a copy of the original's file the project came from.
    pub fn save_original(&mut self) {
        if self.shot.is_some() {
            return;
        }
        if let Some((name, _)) = &self.copying {
            self.status = format!("{name} is still being written.");
            return;
        }
        let from = self.doc.from_file.clone();
        if from.none() {
            self.status = "Only a project that was opened from a Revit file can be saved as one. Export it as an IFC file to open it in other programs.".into();
            return;
        }
        // the file it came from: known in this sitting, asked for when the project was saved since
        let fits = |p: &PathBuf| std::fs::metadata(p).map(|m| m.len() == from.size).unwrap_or(false);
        let source = match self.orig_path.clone().filter(fits) {
            Some(p) => p,
            None => {
                let Some(p) = crate::buttons::FileDialog::new().set_title(format!("Where is the file this project came from ({})?", from.file)).add_filter("Project or template", &["rvt", "rte"]).pick_file() else { return };
                if !fits(&p) {
                    self.status = format!("That is not the {} this project was opened from, or it was changed since. Nothing was saved.", from.file);
                    return;
                }
                p
            }
        };
        let ext = source.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "rvt".into());
        let stem = source.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let Some(to) = crate::buttons::FileDialog::new().set_title("Save a Revit Copy").add_filter("Project or template", &[ext.as_str()]).set_file_name(format!("{stem} - BIMCraft copy.{ext}")).save_file() else { return };
        self.orig_path = Some(source.clone());
        let name = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        // (a large file takes a minute: it is read again, compared, written and checked)
        let (send, get) = std::sync::mpsc::channel();
        let doc = self.doc.clone();
        std::thread::spawn(move || {
            let _ = send.send(crate::rvt_save::save_copy(&source, &doc, &to));
        });
        self.status = format!("Writing {name} ... You can go on working.");
        self.copying = Some((name, get));
    }
    /// Shows how a copy turned out once it is written.
    fn copy_done(&mut self, ctx: &egui::Context) {
        use std::sync::mpsc::TryRecvError;
        let Some((name, get)) = &self.copying else { return };
        let result = match get.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
                return;
            }
            Err(TryRecvError::Disconnected) => Err("Something went wrong while the copy was written.".into()),
        };
        let name = name.clone();
        self.copying = None;
        self.orig_png = None;
        self.orig_tex = None;
        match result {
            Ok(lines) => {
                self.orig_title = format!("Saved {name}");
                self.orig_lines = lines;
                self.status = format!("Saved {name}");
                self.dlg = Dlg::Original;
            }
            Err(why) => {
                self.orig_title = format!("{name} was not saved");
                self.orig_lines = vec![why];
                self.status = "The copy was not saved.".into();
                self.dlg = Dlg::Original;
            }
        }
    }
    pub fn save(&mut self, as_new: bool) {
        if self.shot.is_some() {
            return;
        }
        let path = if as_new || self.path.is_none() {
            crate::buttons::FileDialog::new().add_filter("BIMCraft project", &["bimcraft"]).set_file_name(format!("{}.bimcraft", clean_file_name(&self.doc.info.name))).save_file()
        } else {
            self.path.clone()
        };
        let Some(path) = path else { return };
        match serde_json::to_string_pretty(&self.doc) {
            Ok(s) => match std::fs::write(&path, s) {
                Ok(_) => {
                    self.status = format!("Saved {}", path.display());
                    self.remember(&path);
                    self.path = Some(path);
                    self.pic_at = Some((self.frame + 2, false));
                    self.dirty = false;
                    // (scripts saved here are the person's own: they run when it is opened again)
                    if !self.kit.assist.held {
                        if let Some(m) = Self::scripts_mark(&self.doc) {
                            self.learn_place(&m);
                        }
                    }
                }
                Err(e) => self.status = format!("Could not save: {}", e),
            },
            Err(e) => self.status = format!("Could not save: {}", e),
        }
    }
    fn export(&mut self, what: &str, ctx: &egui::Context) {
        if self.shot.is_some() {
            return;
        }
        let v = self.av();
        if what == "csv" && v.kind != ViewKind::Schedule {
            self.status = "Open a schedule first, then export it as a table.".into();
            return;
        }
        let sheets: Vec<View> = if what.ends_with("sheets") {
            let mut s: Vec<View> = self.doc.views.iter().filter(|x| x.kind == ViewKind::Sheet).cloned().collect();
            s.sort_by(|a, b| natural_cmp(&a.sheet_no, &b.sheet_no));
            s
        } else {
            vec![]
        };
        if what.ends_with("sheets") && sheets.is_empty() {
            self.status = "This project has no sheets yet. Add one with Sheet on the View tab.".into();
            return;
        }
        let (ext, label, base) = match what {
            "pdf" => ("pdf", "PDF document", v.name.clone()),
            "sheets" => ("pdf", "PDF document", format!("{} sheets", self.doc.info.name)),
            "stl" => ("stl", "STL 3D model", self.doc.info.name.clone()),
            "ifc" => ("ifc", "IFC building model", self.doc.info.name.clone()),
            "dxf" => ("dxf", "DXF drawing", v.name.clone()),
            "dwg" => ("dwg", "DWG drawing", v.name.clone()),
            "dwg3d" => ("dwg", "DWG drawing", self.doc.info.name.clone()),
            "dgn" => ("dgn", "DGN drawing (version 7)", v.name.clone()),
            "dgn3d" => ("dgn", "DGN drawing (version 7)", self.doc.info.name.clone()),
            "dwfx" => ("dwfx", "DWFx document", v.name.clone()),
            "dwfx sheets" => ("dwfx", "DWFx document", format!("{} sheets", self.doc.info.name)),
            "sat" => ("sat", "SAT solids", self.doc.info.name.clone()),
            "fbx" => ("fbx", "FBX 3D scene", self.doc.info.name.clone()),
            "dae" => ("dae", "COLLADA 3D scene", self.doc.info.name.clone()),
            "glb" => ("glb", "glTF 3D scene", self.doc.info.name.clone()),
            "svg" => ("svg", "SVG drawing", v.name.clone()),
            "obj" => ("obj", "OBJ 3D model", self.doc.info.name.clone()),
            "csv" => ("csv", "Table (CSV)", v.name.clone()),
            _ => ("png", "PNG image", v.name.clone()),
        };
        let Some(path) = crate::buttons::FileDialog::new().add_filter(label, &[ext]).set_file_name(format!("{}.{}", clean_file_name(&base), ext)).save_file() else { return };
        let hide = self.hides.get(&v.id).cloned().unwrap_or_default();
        use crate::cad;
        if matches!(what, "dwg" | "dxf" | "dwg3d" | "sat" | "fbx" | "dae" | "glb") {
            let write = |b: Vec<u8>| std::fs::write(&path, b).map_err(|e| format!("Could not export: {e}"));
            let done = match what {
                "dwg" | "dxf" => {
                    let d = cad::flat(&self.doc, &view_prims(&self.doc, &v, &hide));
                    let d = if what == "dwg" { cad::dwg(&d) } else { cad::dxf(&d) };
                    d.and_then(write).map(|_| String::new())
                }
                "dwg3d" => cad::dwg(&cad::model(&self.doc)).and_then(write).map(|_| String::new()),
                "sat" => cad::sat(&self.doc).and_then(|(b, n, out)| write(b).map(|_| format!(": {n} solids{}", if out > 0 { format!("; {out} things without a closed shape were left out") } else { String::new() }))),
                _ => cad::write_scene(&self.doc, &path).map(|n| format!(": {n} things")),
            };
            self.status = match done {
                Ok(more) => format!("Exported {}{more}", path.display()),
                Err(why) => why,
            };
            return;
        }
        let data: Vec<u8> = match what {
            "svg" => export::svg(&view_prims(&self.doc, &v, &hide), self.doc.units).into_bytes(),
            "obj" => export::obj(&self.doc).into_bytes(),
            "pdf" => crate::files_out::pdf(&self.doc, &[v.clone()], &self.hides),
            "sheets" => crate::files_out::pdf(&self.doc, &sheets, &self.hides),
            "dgn" => crate::dgn::flat(&self.doc, &view_prims(&self.doc, &v, &hide)),
            "dgn3d" => crate::dgn::model(&self.doc),
            "dwfx" => crate::dwf::write(&self.doc, &[v.clone()], &self.hides),
            "dwfx sheets" => crate::dwf::write(&self.doc, &sheets, &self.hides),
            "stl" => crate::files_out::stl(&self.doc),
            "ifc" => crate::files_out::ifc(&self.doc).into_bytes(),
            "csv" => {
                let (h, r) = self.doc.schedule(&v);
                export::csv(&h, &r).into_bytes()
            }
            _ => {
                self.img_export = Some(path);
                ask_picture(ctx, egui::ViewportId::ROOT);
                return;
            }
        };
        match std::fs::write(&path, data) {
            Ok(_) => self.status = format!("Exported {}", path.display()),
            Err(e) => self.status = format!("Could not export: {}", e),
        }
    }
    fn import_dxf(&mut self) {
        if self.shot.is_some() {
            return;
        }
        let v = self.av();
        if matches!(v.kind, ViewKind::ThreeD | ViewKind::Schedule) {
            self.status = "Open a plan, drafting view or sheet to bring lines into.".into();
            return;
        }
        let Some(path) = crate::buttons::FileDialog::new().add_filter("DXF, DWG or DGN drawing", &["dxf", "dwg", "dgn"]).pick_file() else { return };
        let k = if self.doc.units == UnitSys::Metric { mm(1.0) } else { 1.0 / 12.0 };
        let read = std::fs::read(&path).map_err(|e| format!("Could not read that file: {e}")).and_then(|b| {
            let end = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let d = crate::cad::read_drawing(b, &end, k)?.0;
            Ok(d.lines.into_iter().map(|(a, b)| (p2(a[0], a[1]), p2(b[0], b[1]))).filter(|(a, b)| a.dist(*b) > 1e-6).collect::<Vec<_>>())
        });
        match read {
            Ok(lines) => {
                if lines.is_empty() {
                    self.status = "No lines were found in that drawing.".into();
                    return;
                }
                self.push_undo();
                let n = lines.len();
                for (a, b) in lines {
                    let mut e = self.doc.make(Kind::DetailLine, v.level, None);
                    e.view = Some(v.id);
                    e.pts = vec![a, b];
                    self.doc.elems.push(e);
                }
                self.cams.remove(&v.id);
                self.status = format!("Brought in {} line(s) as detail lines.", n);
            }
            Err(e) => self.status = e,
        }
    }

    // ---------- keyboard ----------
    pub(crate) fn keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() || self.dlg != Dlg::None {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            match ev {
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    if modifiers.command {
                        match key {
                            egui::Key::Z if modifiers.shift => self.do_redo(),
                            egui::Key::Z => self.do_undo(),
                            egui::Key::Y => self.do_redo(),
                            egui::Key::S => self.save(modifiers.shift),
                            egui::Key::O => self.cmd("open", ctx),
                            egui::Key::N => self.cmd("new", ctx),
                            egui::Key::A => {
                                let v = self.av();
                                let hide = self.hides.get(&v.id).cloned().unwrap_or_default();
                                let mut ids: Vec<Id> = view_prims(&self.doc, &v, &hide).iter().map(|p| p.id).filter(|i| *i != 0 && self.doc.get(*i).is_some()).collect();
                                ids.sort();
                                ids.dedup();
                                self.sel = ids;
                            }
                            _ => {}
                        }
                        continue;
                    }
                    match key {
                        egui::Key::Escape => self.escape(),
                        egui::Key::Enter => self.enter(),
                        egui::Key::Delete => self.delete_sel(),
                        egui::Key::Backspace => {
                            if self.typed.pop().is_none() {
                                self.keybuf.pop();
                            }
                        }
                        egui::Key::Space if self.typed.is_empty() => self.space(),
                        _ => {}
                    }
                }
                egui::Event::Text(t) => {
                    for ch in t.chars() {
                        let typing_ok = !self.pts.is_empty() || self.tool == Tool::Rotate;
                        if ch.is_ascii_alphabetic() && self.typed.is_empty() {
                            self.keybuf.push(ch.to_ascii_uppercase());
                            if self.keybuf.len() >= 2 {
                                let k = std::mem::take(&mut self.keybuf);
                                if let Some((_, id)) = crate::catalog::KEYS.iter().find(|(s, _)| *s == k) {
                                    self.cmd(id, ctx);
                                } else {
                                    self.status = format!("No command uses the keys {}.", k);
                                }
                            }
                        } else if typing_ok && (ch.is_ascii_digit() || ".'\"/-".contains(ch) || (ch == ' ' && !self.typed.is_empty())) {
                            self.typed.push(ch);
                            self.keybuf.clear();
                        }
                    }
                }
                egui::Event::Copy => self.cmd("copy_clip", ctx),
                egui::Event::Cut => self.cmd("cut", ctx),
                egui::Event::Paste(_) => self.cmd("paste", ctx),
                _ => {}
            }
        }
    }
    fn space(&mut self) {
        match self.tool {
            Tool::Place(k) if k.geo() == Geo::Point => self.place_rot = (self.place_rot + 90.0) % 360.0,
            Tool::Select => {
                // flip selected doors and windows, like pressing the flip arrows
                let ids: Vec<Id> = self.sel.iter().copied().filter(|i| self.doc.get(*i).map(|e| e.kind.geo() == Geo::Hosted).unwrap_or(false)).collect();
                if !ids.is_empty() {
                    self.push_undo();
                    for i in ids {
                        if let Some(e) = self.doc.get_mut(i) {
                            if e.flip2 {
                                e.flip = !e.flip;
                            }
                            e.flip2 = !e.flip2;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // ---------- pictures of the window ----------
    fn shots(&mut self, ctx: &egui::Context) {
        let img = take_picture(egui::ViewportId::ROOT);
        if let Some(path) = self.shot.clone() {
            ctx.request_repaint();
            if self.frame == 115 {
                ask_picture(ctx, egui::ViewportId::ROOT);
            }
            if let Some(img) = &img {
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = image::save_buffer(&path, img.as_raw(), img.size()[0] as u32, img.size()[1] as u32, image::ExtendedColorType::Rgba8);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if self.frame > 900 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        let img = self.project_pic(ctx, img);
        if let (Some(img), Some(path)) = (img, self.img_export.take()) {
            let part = img.region(&self.canvas_rect, Some(ctx.pixels_per_point()));
            match image::save_buffer(&path, part.as_raw(), part.size()[0] as u32, part.size()[1] as u32, image::ExtendedColorType::Rgba8) {
                Ok(_) => self.status = format!("Exported {}", path.display()),
                Err(e) => self.status = format!("Could not export the image: {}", e),
            }
        }
    }
}

impl App {
    /// Closes the project: the home screen shows, with an empty project behind it.
    pub fn close_now(&mut self) {
        self.pic_at = None;
        self.load_doc(Doc::new(UnitSys::Metric), None);
        self.home = true;
        self.dlg = Dlg::None;
        self.status = "Ready".into();
    }
    /// The file a picture of this project is kept for: its own, or the Revit file it came from.
    pub fn pic_file(&self) -> Option<PathBuf> {
        self.path.clone().or_else(|| self.orig_path.clone())
    }
    /// Takes the picture of the project for the home screen when it is due (the drawing area
    /// only), and closes the project afterwards if that was asked. Gives back a picture that
    /// was not for this.
    fn project_pic(&mut self, ctx: &egui::Context, img: Option<std::sync::Arc<egui::ColorImage>>) -> Option<std::sync::Arc<egui::ColorImage>> {
        let Some((at, close)) = self.pic_at else { return img };
        if self.img_export.is_some() || self.home {
            self.pic_at = None;
            return img;
        }
        ctx.request_repaint();
        if self.frame < at {
            return img;
        }
        if !self.pic_asked {
            self.pic_asked = true;
            ask_picture(ctx, egui::ViewportId::ROOT);
            return img;
        }
        let got = img.is_some();
        if let (Some(img), Some(to)) = (&img, self.pic_file().and_then(|p| crate::home::pic_path(&p))) {
            let part = img.region(&self.canvas_rect, Some(ctx.pixels_per_point()));
            let [w, h] = part.size();
            if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, part.as_raw().to_vec()) {
                let small = image::DynamicImage::ImageRgba8(buf).thumbnail(480, 320).to_rgb8();
                let mut png = std::io::Cursor::new(Vec::new());
                if small.write_to(&mut png, image::ImageFormat::Png).is_ok() {
                    crate::home::keep_pic(&to, &png.into_inner());
                }
            }
        }
        // (the picture may never come, on some systems: then after a while without it)
        if got || self.frame > at + 30 {
            self.pic_at = None;
            self.pic_asked = false;
            if close {
                self.close_now();
            }
        }
        None
    }
}

/// Pictures of windows that the window library has handed back, by window.
static PICTURES: std::sync::Mutex<Vec<(egui::ViewportId, std::sync::Arc<egui::ColorImage>)>> = std::sync::Mutex::new(Vec::new());
/// Asks for a picture of a window; `take_picture` gives it once it is there.
pub fn ask_picture(ctx: &egui::Context, id: egui::ViewportId) {
    let c = ctx.clone();
    ctx.send_viewport_cmd_to(
        id,
        egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
            PICTURES.lock().unwrap_or_else(|e| e.into_inner()).push((id, img));
            c.request_repaint();
        })),
    );
}
pub fn take_picture(id: egui::ViewportId) -> Option<std::sync::Arc<egui::ColorImage>> {
    let mut p = PICTURES.lock().unwrap_or_else(|e| e.into_inner());
    let at = p.iter().position(|x| x.0 == id)?;
    Some(p.remove(at).1)
}

impl eframe::App for App {
    /// Linux: what lies outside the rounded corners is see-through.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if crate::frame::ROUNDED {
            [0.0; 4]
        } else {
            // (as the framework does by default)
            egui::Color32::from_rgba_unmultiplied(12, 12, 12, 180).to_normalized_gamma_f32()
        }
    }
    /// For pictures of open menus (`--click 30,50;200,120r`): one click every 15 frames, with
    /// an r for the right button; the pointer then rests where it clicked last.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.take_edges(ctx, raw);
        self.sys_take(raw);
        if self.shot.is_none() || self.clicks.is_empty() {
            return;
        }
        raw.events.retain(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerGone));
        let step = (self.frame as usize).saturating_sub(15);
        let (n, part) = (step / 15, step % 15);
        let Some(&(x, y, right)) = self.clicks.get(n.min(self.clicks.len() - 1)) else { return };
        let pos = egui::pos2(x, y);
        raw.events.push(egui::Event::PointerMoved(pos));
        if n < self.clicks.len() && (part == 4 || part == 6) {
            let button = if right { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
            raw.events.push(egui::Event::PointerButton { pos, button, pressed: part == 4, modifiers: Default::default() });
        }
        if self.wheel != 0.0 && n == self.clicks.len() && part < 5 {
            raw.events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, self.wheel / 5.0), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel });
        }
    }

    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        self.frame += 1;
        self.closing(ctx);
        crate::ui::follow_theme(ctx, self.kit.opts.theme);
        self.copy_done(ctx);
        if crate::ui::follow_paper(self.kit.opts.paper) {
            // the drawings kept ready have the colours of the other paper
            self.prim_cache = None;
            self.kit.tile_cache = Default::default();
        }
        self.fix_views();
        self.doc.families_follow();
        self.dims_follow(ctx);
        if self.frame == 8 {
            if let Some((name, tab)) = self.first.as_deref().and_then(|f| f.strip_prefix("family:")).and_then(|f| f.split_once(',')).map(|(n, t)| (n.to_string(), t == "1")) {
                // (for pictures only: a family to look at, with one placed)
                self.first = None;
                self.show_start(&name, tab);
            }
            if self.first.as_deref() == Some("question") {
                self.first = None;
                self.show_question();
            }
            if let Some(id) = self.first.take() {
                self.cmd(&id, ctx);
            }
        }
        self.look_tick(ctx);
        self.assist_tick(ctx);
        self.chat_window(ctx);
        self.team_tick(ctx.input(|i| i.time));
        self.shots(ctx);
        self.keys(ctx);
        self.sys_run(ctx);
        if self.home {
            self.home_screen(root);
        } else {
            self.top_bars(root);
            self.status_bar(root);
            self.left_dock(root);
            self.chat_dock(root);
            self.view_tabs(root);
            self.view_bar(root);
            self.canvas(root);
        }
        self.dialogs(ctx);
        if self.kit.leave {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.doc.families_follow() {
            ctx.request_repaint();
        }
        self.dims_follow(ctx);
        self.to_active_workset();
        self.fix_views();
        self.show_edges(ctx);
        self.sys_end();
        let v = self.av();
        // (a Mac names the program in its menu bar, and the project in the window's title)
        let title = if self.home { "BIMCraft - Home".to_string() } else { format!("{}{}{} - {}: {}", if cfg!(target_os = "macos") { "" } else { "BIMCraft - " }, self.doc.info.name, if self.dirty { "*" } else { "" }, v.kind.one(), v.name) };
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }
}
