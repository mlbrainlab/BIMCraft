//! Tools that work in steps: "click a wall, then draw an outline", and so on. Each tool is
//! one entry of a list: what to ask for, what the options bar offers, and what to do then.

use crate::app::*;
use crate::geom::*;
use crate::kit::*;
use crate::model::*;
use crate::render::*;
use crate::units::*;
use eframe::egui;
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI};

/// One thing a tool asks for.
#[derive(Clone, Copy)]
pub enum Get {
    /// an element that passes the test
    Elem(fn(&Doc, &Element) -> bool, &'static str),
    /// this many points
    Pts(usize, &'static str),
    /// an outline: corner by corner, or two corners of a rectangle
    Poly(&'static str),
    /// a line of any number of points, ended with Enter or a double-click
    Path(&'static str),
}
/// One choice in the options bar.
#[derive(Clone, Copy)]
pub enum Opt {
    /// a length, usual value in millimetres
    Len(&'static str, f64),
    Num(&'static str, f64),
    Text(&'static str, &'static str),
    Pick(&'static str, &'static [&'static str]),
    /// a type of this kind
    Type(Kind),
}
#[derive(Clone, PartialEq, Debug)]
pub enum Val {
    Num(f64),
    Text(String),
}
pub struct Step {
    pub id: &'static str,
    pub title: &'static str,
    /// where it works: 'p' plans, 'f' any flat drawing, 'a' anywhere
    pub place: char,
    pub gets: &'static [Get],
    pub opts: &'static [Opt],
    pub run: fn(&mut App, &Got) -> Result<String, String>,
}
/// What has been picked so far.
#[derive(Clone, Default)]
pub struct Got {
    pub ids: Vec<Id>,
    pub pts: Vec<P2>,
    /// where each element was clicked
    pub at: Vec<P2>,
    pub view: View,
    /// the face under the last click
    pub face: Option<Face>,
}
#[derive(Default)]
pub struct StepState {
    pub stage: usize,
    pub got: Got,
    pub vals: HashMap<(&'static str, &'static str), Val>,
}

pub type Out = Result<String, String>;
fn no<T>(why: &str) -> Result<T, String> {
    Err(why.to_string())
}

/// A grid line that is an arc: its two ends and a point between them.
fn grid_arc(a: &mut App, g: &Got) -> Out {
    let (p, q, m) = (g.pts[0], g.pts[1], g.pts[2]);
    if p.dist(q) < 1e-3 || seg_dist(m, p, q) < 1e-3 || circle_centre(p, m, q).is_none() {
        return no("The three points have to make an arc: its two ends, then a point between them that is off the straight line.");
    }
    let (name, id) = (a.next_grid_name(), a.doc.new_id());
    a.doc.grids.push(Grid { id, name: name.clone(), file_id: 0, a: p, b: q, mid: Some(m), words: vec![] });
    a.sel = vec![id];
    let r = a.doc.grids.last().and_then(|g| g.radius()).unwrap_or(0.0);
    Ok(format!("Added curved grid line {name}, radius {}.", fmt_len(r, a.doc.units)))
}

// ---------- tests for what can be clicked ----------
fn is_wall(_: &Doc, e: &Element) -> bool {
    e.kind == Kind::Wall && e.pts.len() >= 2
}
fn is_any_wall(_: &Doc, e: &Element) -> bool {
    matches!(e.kind, Kind::Wall | Kind::CurtainWall) && e.pts.len() >= 2
}
fn is_curtain(_: &Doc, e: &Element) -> bool {
    e.kind == Kind::CurtainWall && e.pts.len() >= 2
}
fn is_slab(_: &Doc, e: &Element) -> bool {
    matches!(e.kind, Kind::Floor | Kind::Roof | Kind::Ceiling) && e.pts.len() >= 3
}
fn is_floor(_: &Doc, e: &Element) -> bool {
    e.kind == Kind::Floor && e.pts.len() >= 3
}
fn is_roof(_: &Doc, e: &Element) -> bool {
    e.kind == Kind::Roof && e.pts.len() >= 3
}
fn is_body(_: &Doc, e: &Element) -> bool {
    matches!(e.kind, Kind::Mass | Kind::InPlace) && e.pts.len() >= 3
}
fn is_stair(_: &Doc, e: &Element) -> bool {
    matches!(e.kind, Kind::Stair | Kind::Ramp) && e.pts.len() >= 2
}
fn is_beam(_: &Doc, e: &Element) -> bool {
    matches!(e.kind, Kind::Beam | Kind::Brace) && e.pts.len() >= 2
}
fn is_frame(_: &Doc, e: &Element) -> bool {
    matches!(e.kind, Kind::Beam | Kind::Brace | Kind::StructColumn | Kind::Column)
}
fn is_concrete(_: &Doc, e: &Element) -> bool {
    matches!(e.kind, Kind::Beam | Kind::Wall | Kind::StructColumn | Kind::Column | Kind::Foundation | Kind::WallFooting | Kind::Floor)
}
fn is_run(_: &Doc, e: &Element) -> bool {
    matches!(e.kind, Kind::Duct | Kind::Pipe | Kind::CableTray | Kind::Conduit) && e.pts.len() >= 2
}
fn is_duct_pipe(_: &Doc, e: &Element) -> bool {
    matches!(e.kind, Kind::Duct | Kind::Pipe) && e.pts.len() >= 2
}
fn is_ground(_: &Doc, e: &Element) -> bool {
    e.kind == Kind::Topo && e.host.is_none() && e.pts.len() >= 3
}
fn is_space(_: &Doc, e: &Element) -> bool {
    matches!(e.kind, Kind::Space | Kind::Room)
}
fn is_solid(_: &Doc, e: &Element) -> bool {
    !e.kind.is_anno() && !matches!(e.kind, Kind::Room | Kind::RoomSep | Kind::SectionMark | Kind::RefPlane | Kind::ScopeBox | Kind::Matchline)
}
fn is_tag(_: &Doc, e: &Element) -> bool {
    e.kind == Kind::Tag
}
fn is_rebar(_: &Doc, e: &Element) -> bool {
    matches!(e.kind, Kind::Rebar) && e.pts.len() >= 2
}
/// A beam of a beam system: the beams it made keep one group.
fn is_system_beam(d: &Doc, e: &Element) -> bool {
    e.kind == Kind::Beam && e.group != 0 && d.elems.iter().any(|o| o.id != e.id && o.kind == Kind::Beam && o.group == e.group)
}
fn is_area_reo(_: &Doc, e: &Element) -> bool {
    e.kind == Kind::RebarArea && e.ty.starts_with("Area")
}
fn is_path_reo(_: &Doc, e: &Element) -> bool {
    e.kind == Kind::RebarArea && e.ty.starts_with("Path")
}
fn is_fabric(_: &Doc, e: &Element) -> bool {
    e.kind == Kind::RebarArea && e.ty.starts_with("Fabric")
}
fn is_line(_: &Doc, e: &Element) -> bool {
    e.kind.geo() == Geo::Line && e.pts.len() >= 2
}
fn is_door(_: &Doc, e: &Element) -> bool {
    e.kind == Kind::Door
}
fn is_splittable(_: &Doc, e: &Element) -> bool {
    (matches!(e.kind, Kind::Wall) && e.pts.len() >= 2) || (matches!(e.kind, Kind::Floor | Kind::Roof) && e.pts.len() >= 3)
}

// ---------- help for the tools ----------

/// An outline moved inwards (or outwards with a minus sign) all round.
pub fn inset(p: &[P2], by: f64) -> Vec<P2> {
    let p = ccw(p.to_vec());
    let n = p.len();
    let side = |i: usize| {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let o = (b - a).norm().perp() * by;
        (a + o, b + o)
    };
    (0..n)
        .map(|i| {
            let (a, b) = side((i + n - 1) % n);
            let (c, d) = side(i);
            line_isect(a, b, c, d).map(|x| x.0).unwrap_or(c)
        })
        .collect()
}
/// The side of an outline nearest to a place.
fn near_side(p: &[P2], at: P2) -> (P2, P2) {
    let n = p.len();
    (0..n).map(|i| (p[i], p[(i + 1) % n])).min_by(|a, b| seg_dist(at, a.0, a.1).total_cmp(&seg_dist(at, b.0, b.1))).unwrap()
}
fn near_end(e: &Element, at: P2) -> usize {
    (e.pts[1].dist(at) < e.pts[0].dist(at)) as usize
}

impl App {
    pub fn num(&self, label: &'static str) -> f64 {
        match self.step.vals.get(&(self.step_id(), label)) {
            Some(Val::Num(x)) => *x,
            _ => STEPS[self.step_at()]
                .opts
                .iter()
                .find_map(|o| match o {
                    Opt::Len(l, x) if *l == label => Some(mm(*x)),
                    Opt::Num(l, x) if *l == label => Some(*x),
                    _ => None,
                })
                .unwrap_or(0.0),
        }
    }
    pub fn word(&self, label: &'static str) -> String {
        match self.step.vals.get(&(self.step_id(), label)) {
            Some(Val::Text(x)) => x.clone(),
            _ => STEPS[self.step_at()]
                .opts
                .iter()
                .find_map(|o| match o {
                    Opt::Text(l, x) if *l == label => Some(x.to_string()),
                    Opt::Pick(l, x) if *l == label => Some(x[0].to_string()),
                    _ => None,
                })
                .unwrap_or_default(),
        }
    }
    fn step_at(&self) -> usize {
        if let Tool::Step(i) = self.tool { i } else { 0 }
    }
    fn step_id(&self) -> &'static str {
        STEPS[self.step_at()].id
    }
    /// Adds an element of one of the added kinds; gives its number.
    pub fn put(&mut self, kind: Kind, ty: Option<&str>, level: Id, pts: Vec<P2>, then: impl FnOnce(&mut Element)) -> Id {
        let ty = ty.map(|s| s.to_string()).or_else(|| self.ty_of(kind));
        let mut e = self.doc.make(kind, level, ty.as_deref());
        e.pts = pts;
        if kind.is_anno() {
            e.view = Some(self.active);
        }
        then(&mut e);
        let id = e.id;
        self.doc.elems.push(e);
        id
    }
    pub fn group_up(&mut self, ids: &[Id]) {
        let g = self.doc.new_id();
        for i in ids {
            if let Some(e) = self.doc.get_mut(*i) {
                e.group = g;
            }
        }
    }
    /// Makes sure a type exists (sizes in millimetres).
    pub fn need_type(&mut self, kind: Kind, name: &str, w: f64, h: f64, d: f64, material: &str) {
        if self.doc.find_type(kind, name).is_none() {
            self.doc.add_type(kind, name, w, h, d, material);
        }
    }

    // ---------- the steps themselves ----------
    pub fn start_step(&mut self, id: &str) -> bool {
        let Some(i) = STEPS.iter().position(|s| s.id == id) else { return false };
        for o in STEPS[i].opts {
            if let Opt::Type(k) = o {
                self.doc.ensure_types(*k);
            }
        }
        self.step.stage = 0;
        self.step.got = Got::default();
        self.set_tool(Tool::Step(i));
        self.tool_cmd = id.to_string();
        true
    }
    pub fn step_prompt(&self, i: usize) -> String {
        let s = &STEPS[i];
        let ask = match s.gets.get(self.step.stage) {
            Some(Get::Elem(_, t)) | Some(Get::Pts(_, t)) => t.to_string(),
            Some(Get::Poly(t)) => format!("{} {}", t, if self.rect_mode { "(two opposite corners)" } else { "(each corner; Enter or double-click to finish)" }),
            Some(Get::Path(t)) => format!("{} (Enter or double-click to finish)", t),
            None => String::new(),
        };
        format!("{}: {}", s.title, ask)
    }
    /// True when this tool is waiting for an element to be clicked.
    pub fn step_picks(&self, i: usize) -> bool {
        matches!(STEPS[i].gets.get(self.step.stage), Some(Get::Elem(..)))
    }
    pub fn step_is_outline(&self, i: usize) -> Option<bool> {
        match STEPS[i].gets.get(self.step.stage) {
            Some(Get::Poly(_)) => Some(self.rect_mode),
            Some(Get::Path(_)) => Some(false),
            _ => None,
        }
    }
    pub fn step_click(&mut self, i: usize, p: P2, raw: P2, prims: &[Prim], v: &View, cam: Cam, fill_first: bool) {
        let s = &STEPS[i];
        let tol = 6.0 / cam.z;
        let fits = match s.place {
            'p' => v.kind.is_plan(),
            'f' => !matches!(v.kind, ViewKind::ThreeD | ViewKind::Schedule),
            _ => v.kind != ViewKind::Schedule,
        };
        if !fits {
            self.status = format!("{}: open a {} for this.", s.title, if s.place == 'p' { "floor plan" } else { "plan, elevation, section or drafting view" });
            return;
        }
        match s.gets[self.step.stage] {
            Get::Elem(test, ask) => {
                // what is under the pointer, or the nearest fitting thing there
                let ok = |i: &Id| self.doc.get(*i).map(|e| test(&self.doc, e)).unwrap_or(false);
                let some: Vec<Prim> = prims.iter().filter(|p| ok(&p.id)).cloned().collect();
                let hit = pick(&some, raw, tol * 1.5, fill_first).or_else(|| pick(&some, raw, tol * 1.5, true)).or_else(|| {
                    // in a plan, a click inside an outline means the thing it belongs to
                    let shown = |e: &&Element| v.kind.is_plan() && e.kind.geo() == Geo::Poly && e.pts.len() >= 3 && ok(&e.id) && some.iter().any(|p| p.id == e.id) && pt_in_poly(raw, &e.pts);
                    self.doc.elems.iter().filter(shown).min_by(|a, b| poly_area(&a.pts).abs().total_cmp(&poly_area(&b.pts).abs())).map(|e| e.id)
                });
                let Some(id) = hit else {
                    self.status = format!("Nothing suitable there. {}", ask);
                    return;
                };
                self.step.got.ids.push(id);
                self.step.got.at.push(raw);
                self.step.got.face = face_under(&self.doc, v, raw, id);
            }
            Get::Pts(n, _) => {
                // on a round edge one click tells both its middle and its size
                let round = if self.pts.is_empty() && matches!(s.id, "dim_radial" | "dim_diameter") { self.doc.round_at(v, raw, tol * 1.5) } else { None };
                if let Some((c, r)) = round {
                    self.pts = vec![c, c + (raw - c).norm() * r];
                    self.status = format!("{}: now click where the words go.", s.title);
                    return;
                }
                self.pts.push(p);
                if self.pts.len() < n {
                    return;
                }
                let pts = std::mem::take(&mut self.pts);
                self.step.got.pts.extend(pts);
            }
            Get::Poly(_) => {
                if self.rect_mode {
                    self.pts.push(p);
                    if self.pts.len() < 2 {
                        return;
                    }
                    let (a, b) = (self.pts[0], self.pts[1]);
                    if (a.x - b.x).abs() < 0.01 || (a.y - b.y).abs() < 0.01 {
                        self.pts.pop();
                        return;
                    }
                    self.pts.clear();
                    self.step.got.pts.extend([a, p2(b.x, a.y), b, p2(a.x, b.y)]);
                } else if self.pts.len() >= 3 && p.dist(self.pts[0]) < 8.0 / cam.z {
                    let pts = std::mem::take(&mut self.pts);
                    self.step.got.pts.extend(pts);
                } else {
                    if self.pts.last().map(|l| l.dist(p) > 1e-4).unwrap_or(true) {
                        self.pts.push(p);
                    }
                    return;
                }
            }
            Get::Path(_) => {
                if self.pts.last().map(|l| l.dist(p) > 1e-4).unwrap_or(true) {
                    self.pts.push(p);
                }
                return;
            }
        }
        self.step.got.view = v.clone();
        self.step_on(i);
    }
    /// Enter or a double-click: ends an outline or a path.
    pub fn step_enter(&mut self, i: usize) {
        let least = match STEPS[i].gets.get(self.step.stage) {
            Some(Get::Poly(_)) => 3,
            Some(Get::Path(_)) => 2,
            _ => return,
        };
        if self.pts.len() < least {
            return;
        }
        let pts = std::mem::take(&mut self.pts);
        self.step.got.pts.extend(pts);
        self.step.got.view = self.av();
        self.step_on(i);
    }
    fn step_on(&mut self, i: usize) {
        self.step.stage += 1;
        if self.step.stage < STEPS[i].gets.len() {
            self.status = self.step_prompt(i);
            return;
        }
        let got = std::mem::take(&mut self.step.got);
        self.step.stage = 0;
        self.push_undo();
        match (STEPS[i].run)(self, &got) {
            Ok(words) => {
                self.status = words;
                self.grow_groups();
            }
            Err(why) => {
                // a tool that refuses leaves everything as it was
                if let Some(d) = self.undo.pop() {
                    self.doc = d;
                    let doc = &self.doc;
                    self.sel.retain(|id| doc.get(*id).is_some());
                }
                self.status = why;
            }
        }
    }
    pub fn step_options(&mut self, ui: &mut egui::Ui, i: usize) {
        let s = &STEPS[i];
        let u = self.doc.units;
        ui.label(egui::RichText::new(s.title).strong());
        if s.gets.iter().any(|g| matches!(g, Get::Poly(_))) {
            ui.checkbox(&mut self.rect_mode, "Rectangle");
        }
        for o in s.opts {
            match *o {
                Opt::Len(label, _) => {
                    let mut x = self.num(label);
                    ui.label(format!("{}:", label));
                    if crate::ui::len_edit(ui, &mut x, u).changed() {
                        self.step.vals.insert((s.id, label), Val::Num(x));
                    }
                }
                Opt::Num(label, _) => {
                    let mut x = self.num(label);
                    ui.label(format!("{}:", label));
                    if ui.add(egui::DragValue::new(&mut x).speed(0.1)).changed() {
                        self.step.vals.insert((s.id, label), Val::Num(x));
                    }
                }
                Opt::Text(label, _) => {
                    let mut x = self.word(label);
                    ui.label(format!("{}:", label));
                    if ui.add(egui::TextEdit::singleline(&mut x).desired_width(120.0)).changed() {
                        self.step.vals.insert((s.id, label), Val::Text(x));
                    }
                }
                Opt::Pick(label, list) => {
                    let mut x = self.word(label);
                    let was = x.clone();
                    ui.label(format!("{}:", label));
                    egui::ComboBox::from_id_salt((s.id, label)).width(130.0).selected_text(x.clone()).show_ui(ui, |ui| {
                        for n in list {
                            ui.selectable_value(&mut x, n.to_string(), *n);
                        }
                    });
                    if x != was {
                        self.step.vals.insert((s.id, label), Val::Text(x));
                    }
                }
                Opt::Type(k) => {
                    let mut x = self.ty_of(k).unwrap_or_default();
                    egui::ComboBox::from_id_salt((s.id, "type")).width(190.0).selected_text(x.clone()).show_ui(ui, |ui| {
                        for t in self.doc.types.iter().filter(|t| t.kind == k) {
                            ui.selectable_value(&mut x, t.name.clone(), &t.name);
                        }
                    });
                    self.cur_type.insert(k, x);
                }
            }
        }
    }
}

impl Doc {
    /// The usual types of an added kind, for projects that have none yet.
    pub fn ensure_types(&mut self, kind: Kind) {
        if !self.types.iter().any(|t| t.kind == kind) {
            for (k, name, w, h, d, material) in KIT_TYPES.iter().filter(|t| t.0 == kind) {
                self.add_type(*k, name, *w, *h, *d, material);
            }
        }
    }
}

/// The directions of a drawing: right, up and forward.
pub fn basis(doc: &Doc, v: &View) -> Option<(V3, V3, V3)> {
    Some(match v.kind {
        ViewKind::Plan | ViewKind::Ceiling => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]),
        ViewKind::ThreeD => {
            if v.kit.eye.is_some() {
                return None;
            }
            let (sy, cy) = v.yaw.sin_cos();
            let (sp, cp) = v.pitch.sin_cos();
            ([sy, -cy, 0.0], [cy * sp, sy * sp, cp], [cy * cp, sy * cp, -sp])
        }
        ViewKind::Elevation => ([v.dir.sin(), -v.dir.cos(), 0.0], [0.0, 0.0, 1.0], [v.dir.cos(), v.dir.sin(), 0.0]),
        ViewKind::Section => {
            let m = v.src.and_then(|s| doc.get(s)).filter(|m| m.pts.len() >= 2)?;
            let l = (m.pts[1] - m.pts[0]).norm().perp() * if m.flip { -1.0 } else { 1.0 };
            ([l.y, -l.x, 0.0], [0.0, 0.0, 1.0], [l.x, l.y, 0.0])
        }
        _ => return None,
    })
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// The face of an element seen at a place of a drawing.
pub fn face_under(doc: &Doc, v: &View, at: P2, id: Id) -> Option<Face> {
    let (r, u, f) = basis(doc, v)?;
    let e = doc.get(id)?;
    let mut best: Option<(f64, Face)> = None;
    for face in elem_geometry(doc, e).1 {
        if dot(face.normal(), f) > -1e-6 {
            continue;
        }
        let flat: Vec<P2> = face.pts.iter().map(|p| p2(dot(*p, r), dot(*p, u))).collect();
        if pt_in_poly(at, &flat) {
            let depth = dot(face.centroid(), f);
            if best.as_ref().map(|b| depth < b.0).unwrap_or(true) {
                best = Some((depth, face));
            }
        }
    }
    best.map(|b| b.1)
}
/// The place in space that a click on a face means.
pub fn on_face(doc: &Doc, v: &View, at: P2, face: &Face) -> Option<V3> {
    let (r, u, f) = basis(doc, v)?;
    let n = face.normal();
    let o = [r[0] * at.x + u[0] * at.y, r[1] * at.x + u[1] * at.y, r[2] * at.x + u[2] * at.y];
    let d = dot(n, f);
    if d.abs() < 1e-9 {
        return None;
    }
    let c = face.pts[0];
    let t = dot(n, [c[0] - o[0], c[1] - o[1], c[2] - o[2]]) / d;
    Some([o[0] + f[0] * t, o[1] + f[1] * t, o[2] + f[2] * t])
}

// ---------- walls, roofs, floors ----------

fn wall_side(w: &Element, at: P2) -> f64 {
    if (at - w.pts[0]).dot((w.pts[1] - w.pts[0]).perp()) >= 0.0 { 1.0 } else { -1.0 }
}
fn wall_sweep(a: &mut App, g: &Got) -> Out {
    let w = a.doc.get(g.ids[0]).cloned().ok_or("The wall is gone.")?;
    let (p, q) = (w.pts[0], w.pts[1]);
    let d = (q - p).norm();
    let len = p.dist(q);
    let side = if g.view.kind.is_plan() {
        wall_side(&w, g.at[0])
    } else {
        let n = g.face.as_ref().map(|f| f.normal()).unwrap_or([d.perp().x, d.perp().y, 0.0]);
        if p2(n[0], n[1]).dot(d.perp()) >= 0.0 { 1.0 } else { -1.0 }
    };
    let up = a.num("Height above base");
    let ty = a.ty_of(Kind::Trim);
    let high = ty.as_ref().and_then(|t| a.doc.find_type(Kind::Trim, t)).map(|t| t.h).unwrap_or(0.3);
    let (z0, _) = a.doc.z_range(&w);
    // it stops at doors and windows it would cross
    let mut gaps: Vec<(f64, f64)> = a
        .doc
        .elems
        .iter()
        .filter(|h| h.host == Some(w.id) && h.kind.geo() == Geo::Hosted && !h.pts.is_empty())
        .filter(|h| {
            let (b0, b1) = a.doc.z_range(h);
            b0 < z0 + up + high && b1 > z0 + up
        })
        .map(|h| (h.pts[0].x - h.w * 0.5, h.pts[0].x + h.w * 0.5))
        .collect();
    gaps.sort_by(|x, y| x.0.total_cmp(&y.0));
    gaps.push((len, len));
    let o = d.perp() * (w.w * 0.5 * side);
    let mut from = 0.0;
    let mut made = vec![];
    for (t0, t1) in gaps {
        if t0 - from > mm(20.0) {
            made.push(a.put(Kind::Trim, ty.as_deref(), w.level, vec![p + d * from + o, p + d * t0 + o], |e| {
                e.off = w.off + up;
                e.flip = side < 0.0;
                e.host = Some(w.id);
            }));
        }
        from = f64::max(from, t1);
    }
    let n = made.len();
    a.sel = made;
    Ok(format!("Added a sweep along the wall in {} piece(s).", n))
}
fn wall_reveal(a: &mut App, g: &Got) -> Out {
    let w = a.doc.get(g.ids[0]).cloned().ok_or("The wall is gone.")?;
    let (p, q) = (w.pts[0], w.pts[1]);
    let d = (q - p).norm();
    let side = wall_side(&w, g.at[0]);
    let deep = a.num("Depth").min(w.w * 0.8);
    let (up, high) = (a.num("Height above base"), a.num("Height"));
    let n = d.perp() * side;
    let (face, back) = (n * (w.w * 0.5 + 0.01), n * (w.w * 0.5 - deep));
    if let Some(e) = a.doc.get_mut(w.id) {
        e.cuts.push(Cut { pts: vec![p + back, q + back, q + face, p + face], z0: w.off + up, z1: w.off + up + high, what: "Reveal".into() });
    }
    a.sel = vec![w.id];
    Ok("Cut a groove along that side of the wall.".into())
}
fn by_face(a: &mut App, g: &Got) -> Out {
    let what = a.step_id();
    let m = a.doc.get(g.ids[0]).cloned().ok_or("The mass is gone.")?;
    let (z0, z1) = a.doc.z_range(&m);
    let top = z1 - a.doc.elev(m.level);
    let shape = shape_geometry(&a.doc, &m).0;
    // the outline at a height: masses may narrow upwards
    let ring = |z: f64| shape.iter().find(|s| s.z0 <= z + 1e-6 && s.z1 >= z - 1e-6).map(|s| s.poly.clone()).unwrap_or_else(|| m.pts.clone());
    match what {
        "wall_face" | "curtain_face" => {
            let side = if g.view.kind.is_plan() {
                near_side(&m.pts, g.at[0])
            } else {
                let f = g.face.as_ref().filter(|f| f.normal()[2].abs() < 0.7).ok_or("Click one of its upright sides.")?;
                let n = p2(f.normal()[0], f.normal()[1]).norm();
                let c = p2(f.centroid()[0], f.centroid()[1]);
                let _ = n;
                near_side(&m.pts, c)
            };
            let kind = if what == "wall_face" { Kind::Wall } else { Kind::CurtainWall };
            let id = a.put(kind, None, m.level, vec![side.0, side.1], |e| {
                e.top = None;
                e.h = z1 - z0;
                e.off = m.off;
            });
            a.sel = vec![id];
            Ok(format!("Added a {} on that side of the mass.", if kind == Kind::Wall { "wall" } else { "curtain wall" }))
        }
        "roof_face" | "glass_face" => {
            let pts = ring(z1 - 1e-3);
            let id = if what == "roof_face" {
                a.put(Kind::Roof, None, m.level, pts, |e| {
                    e.slope = 0.0;
                    e.off = top;
                })
            } else {
                a.put(Kind::GlassRoof, None, m.level, pts, |e| e.off = top)
            };
            a.sel = vec![id];
            Ok("Covered the top of the mass.".into())
        }
        _ => {
            // a floor on every level the mass passes
            let levels: Vec<(Id, f64)> = a.doc.levels.iter().filter(|l| l.elev > z0 - 1e-3 && l.elev < z1 - 0.5).map(|l| (l.id, l.elev)).collect();
            let mut ids = vec![];
            let mut area = 0.0;
            for (l, z) in levels {
                let pts = ring(z + 1e-3);
                area += poly_area(&pts).abs();
                ids.push(a.put(Kind::Floor, None, l, pts, |e| e.comments = "Mass Floor".into()));
            }
            if ids.is_empty() {
                return no("The mass reaches no level.");
            }
            let n = ids.len();
            a.sel = ids;
            Ok(format!("Added {} floor(s), {} in all.", n, a.doc.area_text(area)))
        }
    }
}
/// Makes the side of a roof next to the click a gable, or lets it slope again.
fn gable(a: &mut App, g: &Got) -> Out {
    let e = a.doc.get(g.ids[0]).ok_or("The roof is gone.")?;
    if !e.prop("Profile").is_empty() {
        return no("This roof was drawn by its profile, which already has gable ends.");
    }
    if e.slope.abs() < 1e-6 {
        return no("This roof is flat. Give it a slope in Properties first.");
    }
    let side = near_side(&e.pts, g.at[0]);
    let at = (0..e.pts.len()).find(|i| (e.pts[*i], e.pts[(i + 1) % e.pts.len()]) == side).unwrap_or(0);
    let mut up = crate::roof::gables(e);
    let was = up.contains(&at);
    if was { up.retain(|i| *i != at) } else { up.push(at) }
    up.sort();
    let mut new = e.clone();
    new.set_prop("Gable Sides", up.iter().map(|i| (i + 1).to_string()).collect::<Vec<_>>().join(" "));
    if crate::roof::parts(&new).is_empty() {
        return no("The sides that are left can't close the roof. Keep at least one side sloping, and sides in one line alike.");
    }
    a.sel = vec![new.id];
    *a.doc.get_mut(g.ids[0]).unwrap() = new;
    Ok(if was { "That side slopes again." } else { "That side is a gable now. Click it once more to let it slope again." }.into())
}
/// Gives the side of a roof next to the click a slope of its own.
fn side_slope(a: &mut App, g: &Got) -> Out {
    let deg = a.num("Slope (°)");
    let e = a.doc.get(g.ids[0]).ok_or("The roof is gone.")?;
    if !e.prop("Profile").is_empty() {
        return no("This roof was drawn by its profile. Only a roof over an outline can have sides of different slopes.");
    }
    if e.slope.abs() < 1e-6 {
        return no("This roof is flat. Give it a slope in Properties first.");
    }
    if !(1.0..=85.0).contains(&deg) {
        return no("The slope has to be between 1 and 85 degrees. For a side that stands up straight, use Gable End.");
    }
    let side = near_side(&e.pts, g.at[0]);
    let at = (0..e.pts.len()).find(|i| (e.pts[*i], e.pts[(i + 1) % e.pts.len()]) == side).unwrap_or(0);
    let mut new = e.clone();
    let mut own = crate::roof::own_slopes(e);
    own.retain(|x| x.0 != at);
    let same = (deg.to_radians() - e.slope.abs()).abs() < 1e-4;
    if !same {
        own.push((at, deg.to_radians()));
    }
    crate::roof::set_own_slopes(&mut new, &own);
    // a gable that gets a slope is none any more
    let up: Vec<String> = crate::roof::gables(e).into_iter().filter(|i| *i != at).map(|i| (i + 1).to_string()).collect();
    new.set_prop("Gable Sides", up.join(" "));
    if crate::roof::parts(&new).is_empty() {
        return no("The roof can't be closed with that slope. Sides in one line need the same slope.");
    }
    a.sel = vec![new.id];
    *a.doc.get_mut(g.ids[0]).unwrap() = new;
    Ok(if same { "That side has the slope of the whole roof.".into() } else { format!("That side slopes {}° now; the others keep theirs.", (deg * 100.0).round() / 100.0) })
}
fn roof_extrusion(a: &mut App, g: &Got) -> Out {
    let (shape, rise, width) = (a.word("Profile"), a.num("Rise"), a.num("Width"));
    let (p, q) = (g.pts[0], g.pts[1]);
    if p.dist(q) < 0.5 {
        return no("Click two points further apart.");
    }
    let n = (q - p).norm().perp() * (width * 0.5);
    let top = a.doc.level_above(g.view.level).map(|l| l.elev - a.doc.elev(g.view.level)).unwrap_or(mm(3000.0));
    let id = a.put(Kind::Roof, None, g.view.level, vec![p - n, q - n, q + n, p + n], |e| {
        e.slope = 0.0;
        e.off = top;
        e.set_prop("Profile", &shape);
        e.set_prop("Rise (mm)", (rise / MM).round());
    });
    a.sel = vec![id];
    Ok(format!("Added a {} roof.", shape.to_lowercase()))
}
/// Trims round the edge of a roof or floor.
fn edges(a: &mut App, g: &Got) -> Out {
    let what = a.step_id();
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    if what == "soffit" {
        let deep = a.num("Width from the edge");
        let inner = inset(&h.pts, deep);
        a.need_type(Kind::Ceiling, "Roof Soffit 12 mm", 0.0, 12.0, 0.0, "Timber");
        let id = a.put(Kind::Ceiling, Some("Roof Soffit 12 mm"), h.level, h.pts.clone(), |e| {
            e.h = mm(12.0);
            e.off = h.off - mm(12.0);
            if poly_area(&inner) > 0.5 {
                e.cuts.push(Cut { pts: inner, z0: -1.0e4, z1: 1.0e4, what: "Inside".into() });
            }
            e.host = Some(h.id);
        });
        a.sel = vec![id];
        return Ok("Closed the underside of the roof along its edge.".into());
    }
    let ty = match what {
        "fascia" => "Fascia 25 x 200 mm",
        "gutter" => "Gutter 125 x 100 mm",
        _ => "Slab Edge 150 x 300 mm",
    };
    a.doc.ensure_types(Kind::Trim);
    let t = a.doc.find_type(Kind::Trim, ty).cloned();
    let (tw, th) = t.map(|t| (t.w, t.h)).unwrap_or((0.1, 0.5));
    let (z0, z1) = a.doc.z_range(&h);
    let base = a.doc.elev(h.level);
    let p = ccw(h.pts.clone());
    let n = p.len();
    // a gutter hangs outside the fascia; a slab edge thickens the slab downwards
    let has_fascia = a.doc.elems.iter().any(|e| e.kind == Kind::Trim && e.host == Some(h.id) && e.ty.contains("Fascia"));
    let out_by = if what == "gutter" && has_fascia { mm(25.0) } else { 0.0 };
    let off = match what {
        "fascia" => z1.min(z0 + h.h) - base - th,
        "gutter" => z0 - base - th * 0.3,
        _ => z1 - base - th,
    };
    let rim = inset(&p, -out_by);
    let mut ids = vec![];
    for i in 0..n {
        let (x, y) = (rim[i], rim[(i + 1) % n]);
        let d = (y - x).norm();
        ids.push(a.put(Kind::Trim, Some(ty), h.level, vec![x - d * tw, y + d * tw], |e| {
            e.flip = true;
            e.off = off;
            e.host = Some(h.id);
        }));
    }
    let long = poly_perimeter(&p);
    a.sel = ids;
    Ok(format!("Added along every edge, {} in all.", fmt_len(long, a.doc.units)))
}
fn curtain_grid(a: &mut App, g: &Got) -> Out {
    let w = a.doc.get(g.ids[0]).cloned().ok_or("The wall is gone.")?;
    let len = a.doc.length(&w);
    let (z0, z1) = a.doc.z_range(&w);
    let high = a.word("Direction") == "Horizontal";
    let at = if high {
        if g.view.kind.is_plan() { a.num("Height") } else { on_click(a, g).map(|p| p[2] - z0).unwrap_or(a.num("Height")) }
    } else if g.view.kind.is_plan() {
        seg_closest(g.at[0], w.pts[0], w.pts[1]).1 * len
    } else {
        on_click(a, g).map(|p| seg_closest(p2(p[0], p[1]), w.pts[0], w.pts[1]).1 * len).unwrap_or(len * 0.5)
    };
    let name = if high { "Rows (mm)" } else { "Columns (mm)" };
    let usual = curtain_lines(&a.doc, &w, high, len, z1 - z0);
    let e = a.doc.get_mut(w.id).ok_or("The wall is gone.")?;
    let mut l = if e.prop(name).is_empty() { usual } else { e.prop(name).split_whitespace().filter_map(|s| s.parse::<f64>().ok()).map(mm).collect() };
    // clicking close to a line takes it away
    let before = l.len();
    l.retain(|x| (x - at).abs() > mm(120.0));
    let words = if l.len() < before {
        "Took that grid line away."
    } else {
        l.push(at);
        l.sort_by(|x, y| x.total_cmp(y));
        "Added a grid line."
    };
    e.set_prop(name, l.iter().map(|x| format!("{:.0}", x / MM)).collect::<Vec<_>>().join(" "));
    if e.prop(name).is_empty() {
        e.set_prop(name, "0");
    }
    a.sel = vec![w.id];
    Ok(words.into())
}
/// The grid lines a curtain wall has by its type.
fn curtain_lines(doc: &Doc, w: &Element, rows: bool, len: f64, high: f64) -> Vec<f64> {
    let n = doc.curtain_divisions(w, len).max(1);
    let k = if rows { ((high / (len / n as f64)).round() as usize).max(1) } else { n };
    let whole = if rows { high } else { len };
    (1..k).map(|i| whole * i as f64 / k as f64).collect()
}
/// The shape of a curtain wall with its own grid lines and mullions.
pub fn curtain_shape(doc: &Doc, e: &Element) -> Option<Vec<Solid>> {
    if e.kind != Kind::CurtainWall || !(e.props.contains_key("Columns (mm)") || e.props.contains_key("Rows (mm)") || e.props.contains_key("Mullions")) || e.pts.len() < 2 {
        return None;
    }
    let (a, b) = (e.pts[0], e.pts[1]);
    let len = a.dist(b);
    let (z0, z1) = doc.z_range(e);
    let d = (b - a).norm();
    let read = |name: &str, rows: bool| -> Vec<f64> {
        if e.prop(name).is_empty() { curtain_lines(doc, e, rows, len, z1 - z0) } else { e.prop(name).split_whitespace().filter_map(|s| s.parse::<f64>().ok()).map(mm).filter(|x| *x > 1e-3).collect() }
    };
    let (cols, rows) = (read("Columns (mm)", false), read("Rows (mm)", true));
    let s = |poly, z0, z1, color, alpha| Solid { id: e.id, poly, z0, z1, color, alpha };
    let mut out = vec![s(bar(a, b, mm(25.0)), z0, z1, doc.color_of(e), 110)];
    let bars = e.prop("Mullions");
    let half = mm(e.num("Mullion Width (mm)", 60.0)) * 0.5;
    let ink = [90, 95, 100];
    if bars != "None" {
        for t in [half, len - half].into_iter().chain(if bars == "Border only" { vec![] } else { cols }) {
            out.push(s(rect_pts(a + d * t, half * 2.0, mm(150.0), d.angle()), z0, z1, ink, 255));
        }
        for t in [half, z1 - z0 - half].into_iter().chain(if bars == "Border only" { vec![] } else { rows }) {
            out.push(s(bar(a, b, mm(150.0)), (z0 + t - half).max(z0), (z0 + t + half).min(z1), ink, 255));
        }
    }
    Some(out)
}
fn mullion(a: &mut App, g: &Got) -> Out {
    let (which, wide) = (a.word("Mullions"), a.num("Width"));
    let e = a.doc.get_mut(g.ids[0]).ok_or("The wall is gone.")?;
    e.set_prop("Mullions", &which);
    e.set_prop("Mullion Width (mm)", (wide / MM).round());
    Ok(format!("Mullions: {}.", which.to_lowercase()))
}
/// Where the last click on an element lies in space.
fn on_click(a: &App, g: &Got) -> Option<V3> {
    on_face(&a.doc, &g.view, *g.at.last()?, g.face.as_ref()?)
}
fn in_place(a: &mut App, g: &Got) -> Out {
    let (form, h, off, mass) = (a.word("Form"), a.num("Height"), a.num("Base offset"), a.step_id() == "mass_inplace");
    let id = a.put(if mass { Kind::Mass } else { Kind::InPlace }, None, g.view.level, g.pts.clone(), |e| {
        e.h = h;
        e.off = off;
        if form != "Extrusion" {
            e.set_prop("Form", if form == "Tapered" { "" } else { &form });
        }
        if form == "Tapered" {
            e.slope = 0.4;
        }
    });
    a.sel = vec![id];
    let e = a.doc.get(id).unwrap();
    Ok(format!("Added. Volume {}.", fmt_vol(a.doc.volume(e), a.doc.units)))
}
fn place_mass(a: &mut App, g: &Got) -> Out {
    let (form, w, d, h) = (a.word("Shape"), a.num("Width"), a.num("Depth"), a.num("Height"));
    let c = g.pts[0];
    let pts = match form.as_str() {
        "Cylinder" | "Dome" | "Cone" => round_pts(c, w * 0.5, 24),
        "Triangle" => vec![c + p2(-w, -d) * 0.5, c + p2(w, -d) * 0.5, c + p2(0.0, d * 0.5)],
        "L-Shape" => vec![p2(-0.5, -0.5), p2(0.5, -0.5), p2(0.5, 0.0), p2(0.0, 0.0), p2(0.0, 0.5), p2(-0.5, 0.5)].into_iter().map(|q| c + p2(q.x * w, q.y * d)).collect(),
        _ => rect_pts(c, w, d, 0.0),
    };
    a.doc.kit.hide_mass = false;
    let id = a.put(Kind::Mass, None, g.view.level, pts, |e| {
        e.h = h;
        match form.as_str() {
            "Dome" => e.set_prop("Form", "Dome"),
            "Cone" | "Pyramid" => e.set_prop("Form", "Pyramid"),
            _ => {}
        }
    });
    a.sel = vec![id];
    Ok(format!("Placed a {} mass.", form.to_lowercase()))
}
fn opening(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let before = a.doc.area(&h);
    a.put(Kind::Opening, None, h.level, g.pts.clone(), |e| {
        e.host = Some(h.id);
        e.off = h.off - h.h;
        e.h = h.h * 2.0;
    });
    let after = a.doc.area(a.doc.get(h.id).unwrap());
    if before - after < 1e-6 {
        a.doc.elems.pop();
        return no("That outline does not cross the element.");
    }
    a.sel = vec![h.id];
    Ok(format!("Opened {}.", a.doc.area_text(before - after)))
}
fn wall_opening(a: &mut App, g: &Got) -> Out {
    let w = a.doc.get(g.ids[0]).cloned().ok_or("The wall is gone.")?;
    let (p, q) = (w.pts[0], w.pts[1]);
    let len = p.dist(q);
    let (z0, z1) = a.doc.z_range(&w);
    let base = a.doc.elev(w.level);
    let t = |x: P2| seg_closest(x, p, q).1 * len;
    let (t0, t1, lo, hi) = if g.view.kind.is_plan() {
        (t(g.pts[0]), t(g.pts[1]), z0 + a.num("Bottom"), z0 + a.num("Top"))
    } else {
        let f = g.face.as_ref().ok_or("Click the wall from the side.")?;
        let at = |x: P2| on_face(&a.doc, &g.view, x, f).ok_or("Click the wall from the side.");
        let (x, y) = (at(g.pts[0])?, at(g.pts[1])?);
        (t(p2(x[0], x[1])), t(p2(y[0], y[1])), x[2].min(y[2]), x[2].max(y[2]))
    };
    let (t0, t1) = (t0.min(t1), t0.max(t1));
    let (lo, hi) = (lo.max(z0 - 0.1), hi.min(z1 + 0.1));
    if t1 - t0 < mm(20.0) || hi - lo < mm(20.0) {
        return no("That opening would be too small.");
    }
    let d = (q - p).norm();
    if let Some(e) = a.doc.get_mut(w.id) {
        e.cuts.push(Cut { pts: bar(p + d * t0, p + d * t1, w.w + 0.1), z0: lo - base, z1: hi - base, what: "Opening".into() });
    }
    a.sel = vec![w.id];
    Ok(format!("Opened the wall: {} x {}.", fmt_len(t1 - t0, a.doc.units), fmt_len(hi - lo, a.doc.units)))
}
fn tag_note(a: &mut App, g: &Got) -> Out {
    let text = match a.step_id() {
        "stair_path" => "<stair path>",
        "treads" => "<treads>",
        "span_dir" => "<span>",
        "beam_note" => "<beam>",
        "bending" => "<bending>",
        "multi_rebar" => "<rebar>",
        "area_reo_sym" | "path_reo_sym" | "fabric_sym" => "<reinforcement>",
        "beam_sys_sym" => "<beam system>",
        "keynote_elem" => "<keynote:element>",
        "keynote_mat" => "<keynote:material>",
        _ => "<keynote:user>",
    };
    let host = g.ids[0];
    let key = a.word("Key").split(' ').next().unwrap_or("").to_string();
    let at = g.pts.first().copied().unwrap_or(g.at[0]);
    let v = g.view.id;
    a.add_tag(host, at, v);
    let angle = a.num("Angle");
    if text == "<span>" {
        if let Some(e) = a.doc.get_mut(host) {
            e.set_prop("Span Direction (°)", angle);
        }
    }
    if text == "<keynote:element>" && !key.is_empty() {
        if let Some(e) = a.doc.get_mut(host) {
            e.set_prop("Keynote", &key);
        }
    }
    let t = a.doc.elems.last_mut().unwrap();
    t.text = text.into();
    if text == "<keynote:user>" {
        t.set_prop("Keynote", &key);
    }
    if a.doc.tag_text(&a.doc.elems.last().unwrap().clone()).is_empty() && text.starts_with("<keynote") {
        a.doc.elems.pop();
        return no("It has no keynote yet. Type a key in the options bar, or set one for its type under Annotate, Keynoting Settings.");
    }
    Ok("Added.".into())
}
fn multi_stairs(a: &mut App, g: &Got) -> Out {
    let s = a.doc.get(g.ids[0]).cloned().ok_or("The stair is gone.")?;
    let first = a.doc.level_above(s.level).map(|l| l.id).ok_or("There is no level above this stair.")?;
    let mut ids = vec![s.id];
    let mut at = first;
    let top = a.doc.levels.iter().map(|l| l.elev).fold(f64::MIN, f64::max);
    while let Some(next) = a.doc.level_above(at).map(|l| l.id) {
        let mut e = s.clone();
        e.id = a.doc.new_id();
        e.level = at;
        e.top = Some(next);
        ids.push(e.id);
        a.doc.elems.push(e);
        if a.doc.elev(next) >= top - 1e-6 {
            break;
        }
        at = next;
    }
    if ids.len() == 1 {
        return no("The stair already reaches the highest level.");
    }
    a.group_up(&ids);
    let n = ids.len();
    a.sel = ids;
    Ok(format!("One stair tower of {} flights, up to the highest level.", n))
}
fn stair_rails(a: &mut App, g: &Got) -> Out {
    let s = a.doc.get(g.ids[0]).cloned().ok_or("The stair is gone.")?;
    let (z0, z1) = a.doc.z_range(&s);
    let d = (s.pts[1] - s.pts[0]).norm();
    let run = if s.kind == Kind::Stair { a.doc.stair_calc(&s).run } else { s.pts[0].dist(s.pts[1]) };
    let mut ids = vec![];
    if s.kind == Kind::Stair && s.pts.len() > 2 {
        let rise = a.doc.stair_calc(&s).riser;
        for (p, q, lo, hi) in a.doc.stair_plan(&s).rails.into_iter().filter(|r| r.0.dist(r.1) > mm(20.0)) {
            ids.push(a.put(Kind::Railing, None, s.level, vec![p, q], |e| {
                e.off = s.off + lo as f64 * rise;
                if hi > lo {
                    e.set_prop("Rise (mm)", ((hi - lo) as f64 * rise / MM).round());
                }
                e.host = Some(s.id);
            }));
        }
        a.group_up(&ids);
        a.sel = ids;
        return Ok("Added railings along the flights and round the turns.".into());
    }
    for side in [-1.0, 1.0] {
        let o = d.perp() * (s.w * 0.5 * side - mm(40.0) * side);
        ids.push(a.put(Kind::Railing, None, s.level, vec![s.pts[0] + o, s.pts[0] + d * run + o], |e| {
            e.off = s.off;
            e.set_prop("Rise (mm)", ((z1 - z0) / MM).round());
            e.host = Some(s.id);
        }));
    }
    a.sel = ids;
    Ok("Added a railing on both sides.".into())
}

// ---------- structure ----------

fn truss(a: &mut App, g: &Got) -> Out {
    let (deep, n, form) = (a.num("Depth"), a.num("Panels").round().clamp(2.0, 60.0) as usize, a.word("Type"));
    let (p, q) = (g.pts[0], g.pts[1]);
    if p.dist(q) < 1.0 {
        return no("Click two points further apart.");
    }
    let ty = a.ty_of(Kind::Beam);
    let level = g.view.level;
    let mut ids = vec![];
    let mut member = |a: &mut App, x: P2, y: P2, off: f64, rise: f64, web: bool| {
        ids.push(a.put(Kind::Beam, ty.as_deref(), level, vec![x, y], |e| {
            e.off = off;
            if web {
                (e.w, e.h) = (mm(80.0), mm(80.0));
                e.set_prop("Rise (mm)", (rise / MM).round());
            } else {
                (e.w, e.h) = (mm(120.0), mm(120.0));
            }
        }));
    };
    member(a, p, q, 0.0, 0.0, false);
    member(a, p, q, -deep, 0.0, false);
    let at = |i: f64| p.lerp(q, i / n as f64);
    for i in 0..n {
        let (x, y) = (at(i as f64), at(i as f64 + 1.0));
        let up = if form == "Warren" { i % 2 == 0 } else { (i < n / 2) != (form == "Pratt") };
        if up {
            member(a, x, y, -deep, deep, true);
        } else {
            member(a, x, y, 0.0, -deep, true);
        }
    }
    if form != "Warren" {
        for i in 0..=n {
            member(a, at(i as f64), at(i as f64) + (q - p).norm() * 1e-4, -deep, deep, true);
        }
    }
    a.group_up(&ids);
    let k = ids.len();
    a.sel = ids;
    Ok(format!("Added a {} truss of {} members.", form, k))
}
/// Beams, braces and railings that climb: one end higher than the other by `Rise`.
pub fn sloped_shape(doc: &Doc, e: &Element) -> Option<Vec<Face>> {
    let rise = mm(e.num("Rise (mm)", 0.0));
    if !matches!(e.kind, Kind::Beam | Kind::Railing) || e.pts.len() < 2 || rise.abs() < 1e-6 {
        return None;
    }
    let (a, b) = (e.pts[0], e.pts[1]);
    let z = doc.elev(e.level) + e.off;
    let col = doc.color_of(e);
    let mut out = vec![];
    let mut beam = |p: V3, q: V3, w: f64, h: f64| {
        let d = p2(q[0] - p[0], q[1] - p[1]);
        let n = d.norm().perp() * (w * 0.5);
        if d.len() < 0.01 {
            let c = rect_pts(p2(p[0], p[1]), w, h, d.angle());
            let t = |z: f64| [0, 1, 2, 3].map(|i| [c[i].x, c[i].y, z]);
            hexa(e.id, col, t(p[2].max(q[2])), t(p[2].min(q[2])), &mut out);
            return;
        }
        let top = [[p[0] - n.x, p[1] - n.y, p[2]], [q[0] - n.x, q[1] - n.y, q[2]], [q[0] + n.x, q[1] + n.y, q[2]], [p[0] + n.x, p[1] + n.y, p[2]]];
        hexa(e.id, col, top, top.map(|x| [x[0], x[1], x[2] - h]), &mut out);
    };
    if e.kind == Kind::Beam {
        let c = e.h * 0.5;
        beam([a.x, a.y, z + c - e.h * 0.5], [b.x, b.y, z + rise + c - e.h * 0.5], e.w, e.h);
    } else {
        beam([a.x, a.y, z + e.h], [b.x, b.y, z + rise + e.h], mm(50.0), mm(50.0));
        beam([a.x, a.y, z + mm(150.0)], [b.x, b.y, z + rise + mm(150.0)], mm(30.0), mm(30.0));
        let len = a.dist(b);
        let n = (len / mm(250.0)).ceil().clamp(1.0, 400.0) as usize;
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let q = a.lerp(b, t);
            let zz = z + rise * t;
            let w = if i % 5 == 0 { mm(40.0) } else { mm(16.0) };
            beam([q.x, q.y, zz + mm(100.0)], [q.x, q.y, zz + e.h - mm(20.0)], w, w);
        }
    }
    Some(out)
}
/// Roofs drawn by their profile: gable, shed, curved, butterfly.
pub fn profile_roof(doc: &Doc, e: &Element) -> Option<(Vec<Solid>, Vec<Face>)> {
    if e.kind != Kind::Roof || e.prop("Profile").is_empty() || e.pts.len() != 4 {
        return None;
    }
    let rise = mm(e.num("Rise (mm)", 1500.0));
    let (z0, _) = doc.z_range(e);
    let form = e.prop("Profile");
    let h = |t: f64| match form {
        "Shed" => t * rise,
        "Curved" => (t * PI).sin() * rise,
        "Butterfly" => (t - 0.5).abs() * 2.0 * rise,
        _ => (1.0 - (t - 0.5).abs() * 2.0) * rise,
    };
    let n = match form {
        "Shed" => 1,
        "Curved" => 16,
        _ => 2,
    };
    let p = &e.pts;
    let col = doc.color_of(e);
    let (mut solids, mut faces) = (vec![], vec![]);
    for i in 0..n {
        let (t0, t1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
        let (a, b, c, d) = (p[0].lerp(p[3], t0), p[1].lerp(p[2], t0), p[1].lerp(p[2], t1), p[0].lerp(p[3], t1));
        let (za, zb) = (z0 + h(t0), z0 + h(t1));
        let bot = [[a.x, a.y, za], [b.x, b.y, za], [c.x, c.y, zb], [d.x, d.y, zb]];
        hexa(e.id, col, bot.map(|q| [q[0], q[1], q[2] + e.h]), bot, &mut faces);
        for k in 0..8 {
            let (s0, s1) = (k as f64 / 8.0, (k + 1) as f64 / 8.0);
            let z = za + (zb - za) * (s0 + s1) * 0.5;
            solids.push(Solid { id: e.id, poly: vec![a.lerp(d, s0), b.lerp(c, s0), b.lerp(c, s1), a.lerp(d, s1)], z0: z, z1: z + e.h, color: col, alpha: 255 });
        }
    }
    Some((solids, faces))
}
fn rebar(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let gap = a.num("Spacing");
    let cover = mm(h.num("Rebar Cover (mm)", a.doc.setting_num("Rebar Cover", "Rebar Cover 1", 1, a.doc.setting_num("Rebar Cover", "Usual cover", 1, 25.0))));
    let (z0, z1) = a.doc.z_range(&h);
    let base = a.doc.elev(h.level);
    let mut ids = vec![];
    a.doc.ensure_types(Kind::Rebar);
    match h.kind {
        Kind::Beam | Kind::WallFooting | Kind::Wall => {
            let d = (h.pts[1] - h.pts[0]).norm();
            let len = h.pts[0].dist(h.pts[1]);
            let (p, q) = (h.pts[0] + d * cover, h.pts[0] + d * (len - cover));
            let side = d.perp() * -(h.w * 0.5 - cover);
            if h.kind == Kind::Wall {
                // bars along the wall, one above the other, on both faces
                let n = (((z1 - z0 - cover * 2.0) / gap).floor() as usize + 1).min(60);
                for s in [side, side * -1.0] {
                    for i in 0..n {
                        ids.push(a.put(Kind::Rebar, Some("Straight Bar 16 mm"), h.level, vec![p + s, q + s], |e| {
                            e.off = z0 - base + cover + gap * i as f64;
                            e.host = Some(h.id);
                        }));
                    }
                }
            } else {
                let n = if h.w > mm(250.0) { 3 } else { 2 };
                for z in [z0 + cover + mm(10.0), z1 - cover - mm(26.0)] {
                    ids.push(a.put(Kind::Rebar, Some("Straight Bar 16 mm"), h.level, vec![p + side, q + side], |e| {
                        e.off = z - base;
                        e.d = (h.w - cover * 2.0) / (n - 1) as f64;
                        e.set_prop("Number", n);
                        e.host = Some(h.id);
                    }));
                }
                ids.push(a.put(Kind::Rebar, Some("Stirrup 10 mm"), h.level, vec![p, q], |e| {
                    e.off = z0 - base + cover;
                    e.d = gap;
                    e.set_prop("Number", ((len - cover * 2.0) / gap).floor() as i64 + 1);
                    e.set_prop("Link Width (mm)", ((h.w - cover * 2.0) / MM).round());
                    e.set_prop("Link Height (mm)", ((z1 - z0 - cover * 2.0) / MM).round());
                    e.host = Some(h.id);
                }));
            }
        }
        Kind::StructColumn | Kind::Column => {
            for c in rect_pts(h.pts[0], h.w - cover * 2.0, h.d - cover * 2.0, h.rot) {
                ids.push(a.put(Kind::Rebar, Some("Straight Bar 16 mm"), h.level, vec![c, c], |e| {
                    e.off = z0 - base + cover;
                    e.set_prop("Rise (mm)", ((z1 - z0 - cover * 2.0) / MM).round());
                    e.host = Some(h.id);
                }));
            }
        }
        _ => {
            let pts = if h.pts.len() >= 3 { h.pts.clone() } else { rect_pts(h.pts[0], h.w, h.d, h.rot) };
            ids.push(area_bars(a, &h, inset(&pts, cover), "Area Reinforcement 12 mm", gap, cover));
        }
    }
    let n = ids.len();
    a.sel = ids;
    Ok(format!("Reinforced it with {} set(s) of bars, cover {}.", n, fmt_len(cover, a.doc.units)))
}
fn area_bars(a: &mut App, h: &Element, pts: Vec<P2>, ty: &str, gap: f64, cover: f64) -> Id {
    let (z0, _) = a.doc.z_range(h);
    let off = z0 - a.doc.elev(h.level) + cover;
    let host = h.id;
    a.doc.ensure_types(Kind::RebarArea);
    a.put(Kind::RebarArea, Some(ty), h.level, pts, |e| {
        e.off = off;
        e.d = gap;
        e.host = Some(host);
    })
}
fn area_rebar(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let cover = mm(h.num("Rebar Cover (mm)", 40.0));
    let gap = a.num("Spacing");
    let (ty, pts) = match a.step_id() {
        "fabric_area" => ("Fabric Sheet 6 mm", inset(&h.pts, cover)),
        "path_rebar" => ("Path Reinforcement 12 mm", g.pts.clone()),
        "fabric_sheet" => ("Fabric Sheet 6 mm", rect_pts(g.pts[0], mm(6000.0), mm(2400.0), 0.0)),
        _ => ("Area Reinforcement 12 mm", inset(&h.pts, cover)),
    };
    let pts = if matches!(a.step_id(), "path_rebar" | "fabric_sheet") {
        poly_inside(&pts, &h.pts).into_iter().max_by(|x, y| poly_area(x).abs().total_cmp(&poly_area(y).abs())).ok_or("That lies outside the floor.")?
    } else {
        pts
    };
    let id = area_bars(a, &h, pts, ty, gap, cover);
    a.sel = vec![id];
    let e = a.doc.get(id).unwrap();
    Ok(format!("Added over {}.", a.doc.area_text(a.doc.area(e))))
}
fn rebar_cover(a: &mut App, g: &Got) -> Out {
    let c = a.num("Cover");
    if let Some(e) = a.doc.get_mut(g.ids[0]) {
        e.set_prop("Rebar Cover (mm)", (c / MM).round());
    }
    Ok(format!("Cover set to {}. New bars keep that distance.", fmt_len(c, a.doc.units)))
}
fn coupler(a: &mut App, g: &Got) -> Out {
    let b = a.doc.get(g.ids[0]).cloned().ok_or("The bar is gone.")?;
    let (c, _) = seg_closest(g.at[0], b.pts[0], b.pts[1]);
    let d = (b.pts[1] - b.pts[0]).norm() * mm(60.0);
    let id = a.put(Kind::Rebar, Some("Coupler 20 mm"), b.level, vec![c - d, c + d], |e| {
        e.off = b.off;
        e.w = b.w * 2.0;
        e.host = Some(b.id);
        e.set_prop("Number", b.prop("Number"));
        e.d = b.d;
    });
    a.sel = vec![id];
    Ok("Added a coupler on the bar.".into())
}
fn free_rebar(a: &mut App, g: &Got) -> Out {
    let off = a.num("Height above level");
    let mut ids = vec![];
    for w in g.pts.windows(2) {
        ids.push(a.put(Kind::Rebar, Some("Straight Bar 16 mm"), g.view.level, vec![w[0], w[1]], |e| {
            e.off = off;
            e.comments = "Free form".into();
        }));
    }
    a.group_up(&ids);
    a.sel = ids;
    Ok("Added a bent bar along the points.".into())
}
fn precast_split(a: &mut App, g: &Got) -> Out {
    let (most, gap) = (a.num("Longest piece").max(0.5), a.num("Joint"));
    let ids = a.make_parts(g.ids[0], Some((most, gap)))?;
    let n = ids.len();
    a.sel = ids;
    Ok(format!("Split into {} piece(s) with joints between them.", n))
}
impl App {
    /// Cuts a wall or slab into parts: its layers, or pieces of a greatest length.
    pub fn make_parts(&mut self, id: Id, pieces: Option<(f64, f64)>) -> Result<Vec<Id>, String> {
        let h = self.doc.get(id).cloned().ok_or("It is gone.")?;
        if !h.prop("In Parts").is_empty() {
            return no("It is in parts already.");
        }
        let (_, z1) = self.doc.z_range(&h);
        let base = self.doc.elev(h.level);
        let layers: Vec<(String, f64)> = self.doc.layers.iter().find(|l| l.0 == h.kind && l.1 == h.ty).map(|l| l.2.iter().filter(|x| x.1 > 1e-4).cloned().collect()).unwrap_or_default();
        let material = self.doc.find_type(h.kind, &h.ty).map(|t| t.material.clone()).unwrap_or_default();
        let layers = if layers.is_empty() { vec![(material, if h.kind == Kind::Wall { h.w } else { h.h })] } else { layers };
        let total: f64 = layers.iter().map(|l| l.1).sum();
        let solids = elem_geometry(&self.doc, &h).0;
        let mut made = vec![];
        let mut at = 0.0;
        for (name, t) in &layers {
            let color = self.doc.material_color(name).map(|c| format!("{},{},{}", c[0], c[1], c[2])).unwrap_or_default();
            let mut bits: Vec<(Vec<P2>, f64, f64)> = vec![];
            if h.kind == Kind::Wall {
                let (p, q) = (h.pts[0], h.pts[1]);
                let d = (q - p).norm();
                let n = d.perp();
                let (s0, s1) = (total * 0.5 - at, total * 0.5 - at - t);
                let len = p.dist(q);
                let k = pieces.map(|x| (len / x.0 - 1e-9).ceil().max(1.0) as usize).unwrap_or(1);
                let gap = pieces.map(|x| x.1 * 0.5).unwrap_or(0.0);
                for i in 0..k {
                    let (a, b) = (len * i as f64 / k as f64 + if i > 0 { gap } else { 0.0 }, len * (i + 1) as f64 / k as f64 - if i + 1 < k { gap } else { 0.0 });
                    let strip = vec![p + d * a + n * s1, p + d * b + n * s1, p + d * b + n * s0, p + d * a + n * s0];
                    for s in &solids {
                        bits.extend(poly_inside(&s.poly, &strip).into_iter().map(|x| (x, s.z0, s.z1)));
                    }
                }
            } else {
                let (top, low) = (z1 - at, z1 - at - t);
                let whole: Vec<Vec<P2>> = match pieces {
                    None => vec![h.pts.clone()],
                    Some((most, gap)) => {
                        // strips across the first side, then cut to length
                        let (lo, hi) = bounds(&h.pts);
                        let (nx, ny) = (((hi.x - lo.x) / most - 1e-9).ceil().max(1.0) as usize, ((hi.y - lo.y) / mm(2400.0) - 1e-9).ceil().max(1.0) as usize);
                        let (sx, sy) = ((hi.x - lo.x) / nx as f64, (hi.y - lo.y) / ny as f64);
                        (0..nx * ny).map(|i| lo + p2(((i % nx) as f64 + 0.5) * sx, ((i / nx) as f64 + 0.5) * sy)).flat_map(|c| poly_inside(&h.pts, &rect_pts(c, sx - gap, sy - gap, 0.0))).collect()
                    }
                };
                let holes: Vec<Vec<P2>> = self.doc.cuts_of(&h).into_iter().map(|c| c.0).collect();
                for w in whole {
                    if holes.is_empty() {
                        bits.push((w, low, top));
                    } else {
                        bits.extend(poly_without(&w, &holes).into_iter().map(|x| (x, low, top)));
                    }
                }
            }
            at += t;
            for (poly, a, b) in bits.into_iter().take(600) {
                made.push(self.put(Kind::Part, None, h.level, poly, |e| {
                    e.off = a - base;
                    e.h = b - a;
                    e.ty = if name.is_empty() { "Part".into() } else { name.clone() };
                    e.host = Some(id);
                    e.set_prop("Colour", &color);
                }));
            }
        }
        if made.is_empty() {
            return no("Nothing to split there.");
        }
        if let Some(e) = self.doc.get_mut(id) {
            e.set_prop("In Parts", "Yes");
        }
        Ok(made)
    }
}
fn make_parts(a: &mut App, g: &Got) -> Out {
    let ids = a.make_parts(g.ids[0], None)?;
    let n = ids.len();
    a.sel = ids;
    Ok(format!("Made {} part(s), one or more for every layer.", n))
}
fn mounting(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let (z0, z1) = a.doc.z_range(&h);
    let base = a.doc.elev(h.level);
    let (p, q) = if h.kind.geo() == Geo::Line { (h.pts[0], h.pts[1]) } else {
        let (lo, hi) = bounds(&h.pts);
        (p2(lo.x, (lo.y + hi.y) * 0.5), p2(hi.x, (lo.y + hi.y) * 0.5))
    };
    let rot = (q - p).angle();
    let mut ids = vec![];
    for t in [0.2, 0.8] {
        // lifting anchors a fifth of the length from each end, plates at the foot
        ids.push(a.put(Kind::Steel, Some("Anchors M20, 2 x 2"), h.level, vec![p.lerp(q, t)], |e| {
            (e.w, e.d, e.h) = (mm(80.0), mm(60.0), mm(250.0));
            e.off = z1 - base;
            e.rot = rot;
            e.host = Some(h.id);
            e.comments = "Lifting anchor".into();
        }));
        ids.push(a.put(Kind::Steel, Some("Steel Plate 200 x 200 x 10"), h.level, vec![p.lerp(q, t)], |e| {
            e.off = z0 - base - mm(10.0);
            e.rot = rot;
            e.host = Some(h.id);
            e.comments = "Mounting plate".into();
        }));
    }
    a.sel = ids;
    Ok("Added lifting anchors on top and mounting plates below.".into())
}
fn shop_drawing(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let (z0, z1) = a.doc.z_range(&h);
    let dir = if h.kind.geo() == Geo::Line { (h.pts[1] - h.pts[0]).norm().perp() } else { p2(0.0, 1.0) };
    let (lo, hi) = bounds(&if h.kind.geo() == Geo::Line { bar(h.pts[0], h.pts[1], h.w) } else { h.pts.clone() });
    let n = 1 + a.doc.views.iter().filter(|v| v.name.starts_with("Shop Drawing")).count();
    let m = mm(600.0);
    let others: std::collections::BTreeSet<Id> = a.doc.elems.iter().filter(|e| e.id != h.id && e.host != Some(h.id) && !e.kind.is_anno()).map(|e| e.id).collect();
    let r = p2(dir.y, -dir.x);
    let us: Vec<f64> = [lo, p2(hi.x, lo.y), hi, p2(lo.x, hi.y)].iter().map(|p| p.dot(r)).collect();
    let (u0, u1) = (us.iter().copied().fold(f64::MAX, f64::min), us.iter().copied().fold(f64::MIN, f64::max));
    let (plan, elev, sheet) = (a.doc.new_id(), a.doc.new_id(), a.doc.new_id());
    let base = View { scale: 25.0, detail: 2, hidden_elems: others, ..Default::default() };
    a.doc.views.push(View { id: plan, kind: ViewKind::Plan, name: format!("Shop Drawing {} - Plan", n), level: h.level, crop: Some((lo - p2(m, m), hi + p2(m, m))), ..base.clone() });
    a.doc.views.push(View { id: elev, kind: ViewKind::Elevation, name: format!("Shop Drawing {} - Elevation", n), dir: dir.angle(), crop: Some((p2(u0 - m, z0 - m), p2(u1 + m, z1 + m))), ..base });
    let (w, hh) = crate::render::paper_size(a.doc.units);
    let place = |d: &mut Doc, view: Id, x: f64, y: f64| Placed { anchor: None, label: None, id: d.new_id(), view, pos: p2(w * x, hh * y) };
    let placed = vec![place(&mut a.doc, elev, 0.4, 0.62), place(&mut a.doc, plan, 0.4, 0.25)];
    a.doc.views.push(View { id: sheet, kind: ViewKind::Sheet, name: format!("Shop Drawing {} - {}", n, h.ty), sheet_no: format!("SD{}", n), placed, scale: 1.0, ..Default::default() });
    a.open_view(sheet);
    Ok(format!("Made sheet SD{} with a plan and an elevation of that piece.", n))
}

// ---------- steel ----------

fn connection(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let form = a.word("Connection");
    let (z0, z1) = a.doc.z_range(&h);
    let base = a.doc.elev(h.level);
    a.doc.ensure_types(Kind::Steel);
    let id = if h.kind.geo() == Geo::Line {
        let i = near_end(&h, g.at[0]);
        let d = (h.pts[i] - h.pts[1 - i]).norm();
        let ty = if form == "Fin plate" { "Fin Plate Connection" } else { "End Plate Connection" };
        a.put(Kind::Steel, Some(ty), h.level, vec![h.pts[i] - d * mm(10.0)], |e| {
            e.rot = d.angle();
            e.h = z1 - z0 + mm(40.0);
            e.off = z0 - base - mm(20.0);
            e.w = if form == "Fin plate" { mm(120.0) } else { h.w + mm(20.0) };
            e.host = Some(h.id);
            e.set_prop("Bolts", "6 x M20");
        })
    } else {
        a.put(Kind::Steel, Some("Base Plate Connection"), h.level, vec![h.pts[0]], |e| {
            e.rot = h.rot;
            (e.w, e.d) = (h.w + mm(150.0), h.d + mm(150.0));
            e.off = z0 - base;
            e.host = Some(h.id);
            e.set_prop("Bolts", "4 x M20 anchors");
        })
    };
    a.sel = vec![id];
    Ok(format!("Added a {}.", a.doc.get(id).map(|e| e.ty.to_lowercase()).unwrap_or_default()))
}
fn steel_part(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let (z0, z1) = a.doc.z_range(&h);
    let base = a.doc.elev(h.level);
    let what = a.step_id();
    let at = if h.kind.geo() == Geo::Line { seg_closest(g.at[0], h.pts[0], h.pts[1]).0 } else if g.view.kind.is_plan() { g.at[0] } else { h.pts[0] };
    let rot = if h.kind.geo() == Geo::Line { (h.pts[1] - h.pts[0]).angle() } else { h.rot };
    if what == "steel_holes" {
        let (d, rows) = (a.num("Diameter"), a.num("Number").round().clamp(1.0, 40.0) as usize);
        let ax = p2(1.0, 0.0).rot(rot);
        let off = h.w * 0.25;
        if let Some(e) = a.doc.get_mut(h.id) {
            for i in 0..rows {
                for s in if h.w > d * 4.0 { vec![-off, off] } else { vec![0.0] } {
                    let c = at + ax * (d * 3.0 * (i as f64 - (rows - 1) as f64 * 0.5)) + ax.perp() * s;
                    e.cuts.push(Cut { pts: round_pts(c, d * 0.5, 8), z0: z0 - base - 0.01, z1: z1 - base + 0.01, what: "Hole".into() });
                }
            }
        }
        return Ok("Drilled through.".into());
    }
    let (ty, off) = match what {
        "steel_plate" => ("Steel Plate 200 x 200 x 10", z1 - base),
        "steel_bolts" => ("Bolts M20, 2 x 2", z1 - base),
        "steel_anchors" => ("Anchors M20, 2 x 2", z0 - base),
        "steel_studs" => ("Shear Studs 19 mm, row of 10", z1 - base),
        _ => ("Fillet Weld 6 mm", z1 - base),
    };
    a.doc.ensure_types(Kind::Steel);
    let len = a.doc.length(&h);
    let id = a.put(Kind::Steel, Some(ty), h.level, vec![at], |e| {
        e.off = off;
        e.rot = rot;
        e.host = Some(h.id);
        if what == "steel_studs" && len > 0.5 {
            e.w = e.w.min(len * 0.95);
        }
    });
    a.sel = vec![id];
    Ok(format!("Added: {}.", ty))
}
fn end_cut(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let i = near_end(&h, g.at[0]);
    let end = h.pts[i];
    let d = (h.pts[1 - i] - end).norm();
    let n = d.perp();
    let (z0, z1) = a.doc.z_range(&h);
    let base = a.doc.elev(h.level);
    let (lo, hi) = (z0 - base - 0.02, z1 - base + 0.02);
    let wide = h.w * 0.5 + 0.05;
    let len = h.pts[0].dist(h.pts[1]);
    let cut = |a: &mut App, pts: Vec<P2>, lo: f64, hi: f64, what: &str| {
        if let Some(e) = a.doc.get_mut(h.id) {
            e.cuts.push(Cut { pts, z0: lo, z1: hi, what: what.into() });
        }
    };
    match a.step_id() {
        "shorten" => {
            let by = a.num("Length");
            if by > len - 0.2 {
                return no("That is more than the whole beam.");
            }
            if let Some(e) = a.doc.get_mut(h.id) {
                e.pts[i] = end + d * by;
            }
            return Ok(format!("{} by {}.", if by >= 0.0 { "Shortened" } else { "Lengthened" }, fmt_len(by.abs(), a.doc.units)));
        }
        "cope" => {
            let (l, t) = (a.num("Length"), a.num("Depth").min(h.h * 0.8));
            let (zl, zh) = if a.word("Where") == "Bottom" { (lo, z0 - base + t) } else { (z1 - base - t, hi) };
            let pts = vec![end - d * 0.05 - n * wide, end + d * l - n * wide, end + d * l + n * wide, end - d * 0.05 + n * wide];
            cut(a, pts, zl, zh, "Cope");
        }
        "cope_skewed" => {
            // a cope whose inner edge runs across the beam at an angle
            let (l, t) = (a.num("Length"), a.num("Depth").min(h.h * 0.8));
            let skew = a.num("Skew (°)").clamp(-60.0, 60.0).to_radians().tan() * wide;
            if l - skew.abs() < 0.01 {
                return no("At that skew the cope would be shorter than nothing; make it longer.");
            }
            let (zl, zh) = if a.word("Where") == "Bottom" { (lo, z0 - base + t) } else { (z1 - base - t, hi) };
            let pts = vec![end - d * 0.05 - n * wide, end + d * (l + skew) - n * wide, end + d * (l - skew) + n * wide, end - d * 0.05 + n * wide];
            cut(a, pts, zl, zh, "Cope");
        }
        "corner_cut" => {
            let l = a.num("Length");
            let s = if (g.at[0] - end).dot(n) >= 0.0 { 1.0 } else { -1.0 };
            let c = end + n * (h.w * 0.5 * s);
            cut(a, vec![c - d * 0.05 + n * (0.05 * s), c + d * l + n * (0.05 * s), c - d * 0.05 - n * (l * s)], lo, hi, "Corner Cut");
        }
        _ => {
            // a saw cut across the end at an angle
            let ang = a.num("Angle (°)").clamp(5.0, 175.0).to_radians();
            let line = d.rot(ang);
            let reach = h.w * 2.0 + 1.0;
            let c = end + d * a.num("Distance from end");
            let (p, q) = (c - line * reach, c + line * reach);
            cut(a, vec![p, q, q - d * (reach * 3.0), p - d * (reach * 3.0)], lo, hi, "Saw Cut");
        }
    }
    a.sel = vec![h.id];
    Ok("Cut.".into())
}
fn miter(a: &mut App, g: &Got) -> Out {
    let (x, y) = (a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?, a.doc.get(g.ids[1]).cloned().ok_or("It is gone.")?);
    if x.id == y.id {
        return no("Click two different beams.");
    }
    let (c, _, _) = line_isect(x.pts[0], x.pts[1], y.pts[0], y.pts[1]).ok_or("Those two run the same way.")?;
    let far = |e: &Element| if e.pts[0].dist(c) > e.pts[1].dist(c) { e.pts[0] } else { e.pts[1] };
    let (dx, dy) = ((far(&x) - c).norm(), (far(&y) - c).norm());
    let bis = (dx + dy).norm();
    let reach = (x.w + y.w) * 4.0 + 1.0;
    for (e, d) in [(&x, dx), (&y, dy)] {
        let i = near_end(e, c);
        // each runs on to the corner, then is cut along the line between them
        let grow = e.w.max(x.w).max(y.w) * 1.5;
        let away = (d - bis * d.dot(bis)).norm();
        let m = a.doc.get_mut(e.id).unwrap();
        m.pts[i] = c - d * grow;
        m.cuts.retain(|k| k.what != "Miter" || k.pts.iter().all(|p| p.dist(c) > reach * 2.5));
        m.cuts.push(Cut { pts: vec![c - bis * reach, c + bis * reach, c + bis * reach - away * reach, c - bis * reach - away * reach], z0: -1.0e4, z1: 1.0e4, what: "Miter".into() });
    }
    a.sel = vec![x.id, y.id];
    Ok("The two ends now meet on a mitre.".into())
}
fn contour_cut(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get_mut(g.ids[0]).ok_or("It is gone.")?;
    h.cuts.push(Cut { pts: g.pts.clone(), z0: -1.0e4, z1: 1.0e4, what: "Contour Cut".into() });
    Ok("Cut that outline out of it.".into())
}
/// Cut geometry and joins: the first is cut by the second, or the other way round.
fn cut_pair(a: &mut App, g: &Got) -> Out {
    let what = a.step_id();
    let (x, y) = (g.ids[0], g.ids[1]);
    if x == y {
        return no("Click two different elements.");
    }
    let has = |a: &App, p: Id, q: Id| a.doc.get(p).map(|e| e.ids_in("Cut by").contains(&q)).unwrap_or(false);
    let set = |a: &mut App, p: Id, q: Id, on: bool| {
        if let Some(e) = a.doc.get_mut(p) {
            if on { e.add_id("Cut by", q) } else { e.drop_id("Cut by", q) }
        }
    };
    match what {
        "uncut_geom" | "unjoin_geom" => {
            let walls = [x, y].iter().all(|i| a.doc.get(*i).map(|e| e.kind == Kind::Wall).unwrap_or(false));
            if !has(a, x, y) && !has(a, y, x) && !(walls && what == "unjoin_geom") {
                return no("Those two are not joined or cut by each other.");
            }
            set(a, x, y, false);
            set(a, y, x, false);
            if walls && what == "unjoin_geom" {
                a.doc.get_mut(x).unwrap().add_id("Not Joined", y);
                a.doc.get_mut(y).unwrap().add_id("Not Joined", x);
            }
            Ok("Separated.".into())
        }
        "switch_join" => {
            let (first, second) = if has(a, x, y) { (x, y) } else if has(a, y, x) { (y, x) } else { return no("Join those two first.") };
            set(a, first, second, false);
            set(a, second, first, true);
            Ok("Switched which one cuts the other.".into())
        }
        _ => {
            let (a0, b0) = (a.doc.get(x).cloned().ok_or("It is gone.")?, a.doc.get(y).cloned().ok_or("It is gone.")?);
            let (sa, sb) = (elem_geometry(&a.doc, &a0).0, shape_geometry(&a.doc, &b0).0);
            let meet = sa.iter().any(|p| sb.iter().any(|q| p.z0 < q.z1 + 1e-3 && q.z0 < p.z1 + 1e-3 && convex_parts(&p.poly).iter().any(|u| convex_parts(&q.poly).iter().any(|w| convex_overlap(u, w, -1e-3)))));
            if !meet {
                return no("Those two do not touch.");
            }
            if what == "join_geom" {
                a.doc.get_mut(x).unwrap().drop_id("Not Joined", y);
                a.doc.get_mut(y).unwrap().drop_id("Not Joined", x);
            }
            // joining: the first keeps its shape; cutting: the first is cut. "Cut By": the second cuts
            let (cut, by) = if matches!(what, "join_geom" | "cut_through") { (y, x) } else { (x, y) };
            set(a, by, cut, false);
            set(a, cut, by, true);
            a.sel = vec![cut];
            Ok(if what == "join_geom" { "Joined: the second one makes room for the first.".into() } else { "Cut.".to_string() })
        }
    }
}
fn wall_join(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get_mut(g.ids[0]).ok_or("It is gone.")?;
    let i = near_end(h, g.at[0]);
    let name = if i == 0 { "Start Join" } else { "End Join" };
    let open = h.prop(name) == "None";
    h.set_prop(name, if open { "" } else { "None" });
    Ok(if open { "This end joins the walls it meets again.".into() } else { "This end no longer joins: the wall stops square. Click again to join it.".to_string() })
}
fn beam_join(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let i = near_end(&h, g.at[0]);
    let end = h.pts[i];
    let d = (h.pts[1 - i] - end).norm();
    let name = if i == 0 { "Start Cutback (mm)" } else { "End Cutback (mm)" };
    let was = mm(h.num(name, 0.0));
    if was > 1e-6 {
        let m = a.doc.get_mut(h.id).unwrap();
        m.pts[i] = end - d * was;
        m.set_prop(name, "");
        return Ok("The beam runs to the middle of its support again.".into());
    }
    // back to the face of the column or beam it ends at
    let back = a
        .doc
        .elems
        .iter()
        .filter(|e| e.id != h.id && e.level == h.level)
        .filter_map(|e| match e.kind {
            Kind::Column | Kind::StructColumn if e.pts[0].dist(end) < e.w.max(e.d) => Some(e.w.max(e.d) * 0.5),
            Kind::Beam | Kind::Wall if e.pts.len() >= 2 && seg_dist(end, e.pts[0], e.pts[1]) < e.w * 0.5 + 0.05 => Some(e.w * 0.5),
            _ => None,
        })
        .fold(0.0, f64::max)
        + mm(12.0);
    let m = a.doc.get_mut(h.id).unwrap();
    m.pts[i] = end + d * back;
    m.set_prop(name, format!("{:.1}", back / MM));
    Ok(format!("Cut back by {} to the face of what carries it.", fmt_len(back, a.doc.units)))
}
fn join_roof(a: &mut App, g: &Got) -> Out {
    let r = a.doc.get(g.ids[0]).cloned().ok_or("The roof is gone.")?;
    if !r.prop("Before Join").is_empty() && g.ids[0] == g.ids[1] {
        let pts: Vec<f64> = r.prop("Before Join").split_whitespace().filter_map(|s| s.parse().ok()).collect();
        let m = a.doc.get_mut(r.id).unwrap();
        m.pts = pts.chunks_exact(2).map(|c| p2(c[0], c[1])).collect();
        m.set_prop("Before Join", "");
        return Ok("The roof is back to its own outline.".into());
    }
    let o = a.doc.get(g.ids[1]).cloned().ok_or("It is gone.")?;
    if o.id == r.id {
        return no("Click the wall or the other roof it should reach.");
    }
    let (s0, s1) = near_side(&r.pts, g.at[0]);
    let line = match o.kind.geo() {
        Geo::Line => (o.pts[0], o.pts[1]),
        _ => near_side(&o.pts, s0.lerp(s1, 0.5)),
    };
    let n = r.pts.len();
    let i = (0..n).find(|i| r.pts[*i] == s0 && r.pts[(i + 1) % n] == s1).ok_or("Click closer to an edge of the roof.")?;
    let (before, after) = (r.pts[(i + n - 1) % n], r.pts[(i + 2) % n]);
    let (x, y) = (line_isect(before, s0, line.0, line.1), line_isect(after, s1, line.0, line.1));
    let (Some(x), Some(y)) = (x, y) else { return no("That edge runs the same way as what it should reach.") };
    let m = a.doc.get_mut(r.id).unwrap();
    m.set_prop("Before Join", r.pts.iter().map(|p| format!("{} {}", p.x, p.y)).collect::<Vec<_>>().join(" "));
    m.pts[i] = x.0;
    m.pts[(i + 1) % n] = y.0;
    Ok("The roof edge now reaches it. To undo the join later, use the tool and click the roof twice.".into())
}
fn paint(a: &mut App, g: &Got) -> Out {
    let off = a.step_id() == "unpaint";
    let name = a.word("Material");
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    if h.ty == "Split Face" {
        let c = a.doc.material_color(&name).unwrap_or([200; 3]);
        a.doc.get_mut(h.id).unwrap().set_prop("Colour", if off { String::new() } else { format!("{},{},{}", c[0], c[1], c[2]) });
        return Ok("Painted the split face.".into());
    }
    let side = if a.word("Where") == "All faces" {
        "all".to_string()
    } else if g.view.kind.is_plan() && h.kind.geo() == Geo::Line {
        let d = (h.pts[1] - h.pts[0]).norm().perp() * wall_side(&h, g.at[0]);
        face_side([d.x, d.y, 0.0])
    } else {
        g.face.as_ref().map(|f| face_side(f.normal())).unwrap_or("all".into())
    };
    let m = a.doc.get_mut(h.id).unwrap();
    if off {
        m.props.retain(|k, _| !(k.starts_with("Paint ") && (side == "all" || k == "Paint all" || *k == format!("Paint {}", side))));
        return Ok("Removed the paint.".into());
    }
    m.set_prop(&format!("Paint {}", side), &name);
    Ok(format!("Painted with {}. It shows in shaded views.", name))
}
/// A patch on an upright or level face between two clicked points.
fn patch(a: &mut App, g: &Got) -> Out {
    let split = a.step_id() == "split_face";
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let f = g.face.clone().ok_or("Click the face itself, in an elevation, a 3D view, or a plan for level faces.")?;
    let n = f.normal();
    let at = |q: P2| on_face(&a.doc, &g.view, q, &f).ok_or("Click on the face.");
    let base = a.doc.elev(h.level);
    let pic = a.kit.pic;
    if !split && pic == 0 {
        return no("Choose a picture first (Insert, Decal).");
    }
    let (c, w, hh, z, rot, flat) = if n[2].abs() > 0.7 {
        let (x, y) = if split { (at(g.pts[0])?, at(g.pts[1])?) } else {
            let m = at(g.at[0])?;
            let k = a.num("Width") * 0.5;
            ([m[0] - k, m[1] - k, m[2]], [m[0] + k, m[1] + k, m[2]])
        };
        (p2((x[0] + y[0]) * 0.5, (x[1] + y[1]) * 0.5), (x[0] - y[0]).abs(), (x[1] - y[1]).abs(), x[2], 0.0, true)
    } else {
        let out = p2(n[0], n[1]).norm();
        let (x, y) = if split { (at(g.pts[0])?, at(g.pts[1])?) } else {
            let m = at(g.at[0])?;
            let k = a.num("Width") * 0.5;
            let r = p2(-out.y, out.x) * k;
            ([m[0] - r.x, m[1] - r.y, m[2] - k], [m[0] + r.x, m[1] + r.y, m[2] + k])
        };
        let (p, q) = (p2(x[0], x[1]), p2(y[0], y[1]));
        // the patch looks outwards: its own "right" is a quarter turn from that
        (p.lerp(q, 0.5), p.dist(q), (x[2] - y[2]).abs(), x[2].min(y[2]), out.angle() + FRAC_PI_2, false)
    };
    if w < mm(10.0) || hh < mm(10.0) {
        return no("That patch would be too small.");
    }
    let hh = if split { hh } else { a.doc.pictures.iter().find(|p| p.id == pic).map(|p| w * p.h as f64 / p.w.max(1) as f64).unwrap_or(hh) };
    let name = a.word("Material");
    let col = a.doc.material_color(&name).unwrap_or([206, 190, 160]);
    let id = a.put(Kind::Decal, None, h.level, vec![c], |e| {
        (e.w, e.h, e.off, e.rot) = (w, hh, z - base, rot);
        e.host = Some(h.id);
        if flat {
            e.set_prop("Lies Flat", "Yes");
        }
        if split {
            e.ty = "Split Face".into();
            e.set_prop("Colour", format!("{},{},{}", col[0], col[1], col[2]));
        } else {
            e.set_prop("Picture", pic);
        }
    });
    a.sel = vec![id];
    Ok(if split { "Split that part off; Paint can give it another material.".into() } else { "Placed the picture on the face. It shows in shaded views and renderings.".to_string() })
}

// ---------- systems ----------

fn fitting(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let what = a.step_id();
    let accessory = what.ends_with("acc");
    a.doc.ensure_types(Kind::Fitting);
    let d = (h.pts[1] - h.pts[0]).norm();
    let (at, ty, rot) = if accessory {
        let t = if h.kind == Kind::Pipe { a.word("Accessory").replace("Damper", "Valve") } else { a.word("Accessory") };
        let t = match t.as_str() {
            "Volume Damper" | "Fire Damper" if h.kind == Kind::Duct => t,
            "Pump" => t,
            _ => "Gate Valve".into(),
        };
        (seg_closest(g.at[0], h.pts[0], h.pts[1]).0, t, d.angle())
    } else {
        let at = h.pts[near_end(&h, g.at[0])];
        let others: Vec<&Element> = a.doc.elems.iter().filter(|e| e.id != h.id && e.kind == h.kind && e.level == h.level && e.pts.len() >= 2 && (e.off - h.off).abs() < h.h.max(0.3)).collect();
        let ends = others.iter().filter(|e| e.pts[0].dist(at) < 0.2 || e.pts[1].dist(at) < 0.2).count();
        let through = others.iter().any(|e| e.pts[0].dist(at) >= 0.2 && e.pts[1].dist(at) >= 0.2 && seg_dist(at, e.pts[0], e.pts[1]) < e.w * 0.5 + 0.1);
        let tee = ends >= 2 || through;
        let ty = match h.kind {
            Kind::Duct if tee => "Duct Tee",
            Kind::Duct if ends == 0 => "Duct Transition",
            Kind::Duct => "Duct Elbow",
            Kind::Pipe if tee => "Pipe Tee",
            Kind::Pipe => "Pipe Elbow",
            Kind::CableTray if tee => "Cable Tray Tee",
            Kind::CableTray => "Cable Tray Bend",
            _ if tee => "Junction Box",
            _ => "Conduit Bend",
        };
        (at, ty.to_string(), d.angle())
    };
    let id = a.put(Kind::Fitting, Some(&ty), h.level, vec![at], |e| {
        e.off = h.off;
        e.rot = rot;
        e.comments = h.comments.clone();
        e.host = Some(h.id);
        if ty != "Pump" {
            let grow = if accessory { mm(20.0) } else { mm(10.0) };
            e.w = h.w + grow;
            e.h = if ty == "Gate Valve" { (h.w * 2.0).max(mm(120.0)) } else { h.h + grow };
            e.d = if accessory { e.d.max(h.w * 0.5) } else { h.w + grow };
        }
    });
    a.sel = vec![id];
    Ok(format!("Added: {}.", ty))
}
/// A smooth flexible run through points, as short straight pieces in one group.
fn flex(a: &mut App, kind: Kind, level: Id, pts: &[P2], like: Option<&Element>) -> Vec<Id> {
    let (name, w) = if kind == Kind::Duct { ("Flexible Duct 200 mm", 200.0) } else { ("Flexible Pipe 25 mm", 25.0) };
    a.need_type(kind, name, w, w, 0.0, "Aluminium");
    // a curve through the points (each piece bends toward its neighbours)
    let n = pts.len();
    let get = |i: i64| pts[i.clamp(0, n as i64 - 1) as usize];
    let mut line = vec![pts[0]];
    for i in 0..n as i64 - 1 {
        let (p0, p1, p2_, p3) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        for k in 1..=8 {
            let t = k as f64 / 8.0;
            let (t2, t3) = (t * t, t * t * t);
            line.push((p1 * 2.0 + (p2_ - p0) * t + (p0 * 2.0 - p1 * 5.0 + p2_ * 4.0 - p3) * t2 + (p1 * 3.0 - p0 - p2_ * 3.0 + p3) * t3) * 0.5);
        }
    }
    let ids: Vec<Id> = line
        .windows(2)
        .map(|s| {
            a.put(kind, Some(name), level, vec![s[0], s[1]], |e| {
                if let Some(l) = like {
                    (e.w, e.h, e.off) = (l.w.min(l.h), l.w.min(l.h), l.off);
                    e.comments = l.comments.clone();
                }
            })
        })
        .collect();
    a.group_up(&ids);
    ids
}
fn flex_run(a: &mut App, g: &Got) -> Out {
    let kind = if a.step_id() == "flex_duct" { Kind::Duct } else { Kind::Pipe };
    let ids = flex(a, kind, g.view.level, &g.pts, None);
    a.sel = ids;
    Ok("Added a flexible run through the points.".into())
}
fn convert_flex(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let (p, q) = (h.pts[0], h.pts[1]);
    let side = (q - p).norm().perp() * (p.dist(q) * 0.06);
    let ids = flex(a, h.kind, h.level, &[p, p.lerp(q, 0.3) + side, p.lerp(q, 0.7) - side, q], Some(&h));
    a.doc.remove(&[h.id]);
    a.sel = ids;
    Ok("Changed it into a flexible run.".into())
}
fn wire(a: &mut App, g: &Got) -> Out {
    let (run, circuit) = (a.word("Home run"), a.word("Circuit"));
    let (b, c) = (a.num("Hot"), a.num("Neutral"));
    let id = a.put(Kind::Wire, None, g.view.level, g.pts.clone(), |e| {
        e.mark = circuit;
        e.set_prop("Hot Conductors", b);
        e.set_prop("Neutral Conductors", c);
        e.set_prop("Ground Conductors", 1);
        if run == "Yes" {
            e.set_prop("Home Run", "Yes");
        }
    });
    a.sel = vec![id];
    Ok("Added a wire.".into())
}
fn fabricate(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let most = a.num("Section length").max(0.3);
    let len = a.doc.length(&h);
    let n = (len / most - 1e-9).ceil().clamp(1.0, 500.0) as usize;
    let gap = (h.pts[1] - h.pts[0]).norm() * mm(3.0);
    let name = format!("Fabrication {}", if h.kind == Kind::Duct { "Duct" } else { "Pipe" });
    a.need_type(h.kind, &name, h.w / MM, h.h / MM, 0.0, "Galvanised steel");
    let mut ids = vec![];
    for i in 0..n {
        let (p, q) = (h.pts[0].lerp(h.pts[1], i as f64 / n as f64), h.pts[0].lerp(h.pts[1], (i + 1) as f64 / n as f64));
        ids.push(a.put(h.kind, Some(&name), h.level, vec![p + gap, q - gap], |e| {
            (e.w, e.h, e.off) = (h.w, h.h, h.off);
            e.comments = h.comments.clone();
            e.mark = format!("{}-{}", if h.mark.is_empty() { "F" } else { &h.mark }, i + 1);
            e.set_prop("Sheet Area (m²)", format!("{:.2}", (h.w + h.h) * 2.0 * len / n as f64 * 0.09290304));
        }));
        if i > 0 {
            ids.push(a.put(Kind::Fitting, Some("Volume Damper"), h.level, vec![p], |e| {
                e.ty = "Flange Joint".into();
                (e.w, e.h, e.d, e.off) = (h.w + mm(60.0), h.h + mm(60.0), mm(12.0), h.off);
                e.rot = (h.pts[1] - h.pts[0]).angle();
            }));
        }
    }
    a.doc.remove(&[h.id]);
    a.sel = ids;
    Ok(format!("Made {} section(s) ready for fabrication.", n))
}
/// A section of fabrication ductwork (made by Fabrication Part).
fn is_fab_duct(_: &Doc, e: &Element) -> bool {
    e.kind == Kind::Duct && e.ty.starts_with("Fabrication") && e.pts.len() >= 2
}
/// Rings around a fabrication duct section, evenly spaced.
fn stiffen(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let len = h.pts[0].dist(h.pts[1]);
    let gap = a.num("Spacing").max(mm(100.0));
    let n = ((len / gap).floor() as usize).saturating_sub(if (len / gap).fract() < 1e-6 { 1 } else { 0 });
    if n == 0 {
        return no("The section is shorter than the spacing; make the spacing smaller.");
    }
    // (none twice: rings already on this section go first)
    let old: Vec<Id> = a.doc.elems.iter().filter(|e| e.kind == Kind::Fitting && e.ty == "Stiffener" && e.host == Some(h.id)).map(|e| e.id).collect();
    a.doc.remove(&old);
    let start = (len - gap * (n as f64 - 1.0)) / 2.0;
    let d = (h.pts[1] - h.pts[0]).norm();
    let mut ids = vec![];
    for i in 0..n {
        let p = h.pts[0] + d * (start + gap * i as f64);
        ids.push(a.put(Kind::Fitting, Some("Volume Damper"), h.level, vec![p], |e| {
            e.ty = "Stiffener".into();
            (e.w, e.h, e.d, e.off) = (h.w + mm(40.0), h.h + mm(40.0), mm(6.0), h.off);
            e.rot = d.angle();
            e.host = Some(h.id);
        }));
    }
    a.sel = ids;
    Ok(format!("Added {} stiffener(s) at {}.", n, fmt_len(gap, a.doc.units)))
}
fn multi_route(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let (p, q) = (h.pts[0], h.pts[1]);
    let d = (q - p).norm();
    let mut ids = vec![];
    for at in &g.pts {
        // straight out from the main, then along to the point: always square
        let t = (*at - p).dot(d);
        let root = p + d * t.clamp(0.0, p.dist(q));
        let corner = root + d.perp() * (*at - root).dot(d.perp());
        for (x, y) in [(root, corner), (corner, *at)] {
            if x.dist(y) > mm(50.0) {
                ids.push(a.put(h.kind, Some(&h.ty), h.level, vec![x, y], |e| {
                    (e.w, e.h, e.off) = (h.w * 0.6, h.h * 0.6, h.off);
                    e.comments = h.comments.clone();
                }));
            }
        }
    }
    let n = g.pts.len();
    a.sel = ids;
    Ok(format!("Connected {} point(s) to the main.", n))
}
fn zone(a: &mut App, g: &Got) -> Out {
    let name = a.word("Zone");
    let e = a.doc.get_mut(g.ids[0]).ok_or("It is gone.")?;
    e.set_prop("Zone", &name);
    let l = e.text.clone();
    let n = a.doc.elems.iter().filter(|e| e.prop("Zone") == name).count();
    Ok(format!("{} is in {} now ({} space(s)). Click the next one, or Esc.", l, name, n))
}
/// Zone by Sketch: every space or room of this level whose middle is inside the outline.
fn zone_sketch(a: &mut App, g: &Got) -> Out {
    let name = a.word("Zone");
    let outline = g.pts.clone();
    let level = g.view.level;
    let ids: Vec<Id> = a.doc.elems.iter().filter(|e| matches!(e.kind, Kind::Space | Kind::Room) && e.level == level && !e.pts.is_empty()).filter(|e| {
        let n = e.pts.len() as f64;
        let mid = e.pts.iter().fold(p2(0.0, 0.0), |s, p| s + *p) * (1.0 / n);
        crate::geom::pt_in_poly(mid, &outline)
    }).map(|e| e.id).collect();
    if ids.is_empty() {
        return no("No space or room has its middle inside that outline.");
    }
    for id in &ids {
        if let Some(e) = a.doc.get_mut(*id) {
            e.set_prop("Zone", &name);
        }
    }
    a.sel = ids.clone();
    Ok(format!("{} space(s) put in {}.", ids.len(), name))
}

// ---------- notes ----------

fn radial(a: &mut App, g: &Got) -> Out {
    let ty = match a.step_id() {
        "dim_radial" => "Radial",
        "dim_diameter" => "Diameter",
        _ => "Arc Length",
    };
    if g.pts[0].dist(g.pts[1]) < 1e-4 {
        return no("The middle and the edge are the same point.");
    }
    a.put(Kind::RadDim, Some(ty), g.view.level, g.pts.clone(), |e| {
        e.ty = ty.into();
        e.h = mm(2.5);
    });
    Ok("Added.".into())
}
fn note_point(a: &mut App, g: &Got) -> Out {
    let what = a.step_id();
    let at = *g.pts.last().ok_or("Click a place.")?;
    match what {
        "detail_item" => {
            let turn = a.num("Angle (°)").to_radians();
            a.put(Kind::DetailItem, None, g.view.level, vec![at], |e| e.rot = turn);
        }
        "symbol" => {
            let words = a.word("Text");
            a.put(Kind::Symbol, None, g.view.level, vec![at], |e| e.text = words);
        }
        "view_ref" => {
            let name = a.word("View");
            let id = a.doc.views.iter().find(|v| v.name.eq_ignore_ascii_case(name.trim())).map(|v| v.id).or_else(|| a.doc.views.iter().find(|v| matches!(v.kind, ViewKind::Section | ViewKind::Elevation)).map(|v| v.id));
            let id = id.ok_or("Type the name of a view in the options bar.")?;
            a.put(Kind::Symbol, Some("View Reference"), g.view.level, vec![at], |e| {
                e.ty = "View Reference".into();
                e.set_prop("View", id);
            });
        }
        "station" => {
            let host = g.ids[0];
            a.put(Kind::Symbol, Some("Station"), g.view.level, vec![at], |e| {
                e.ty = "Station".into();
                e.host = Some(host);
            });
        }
        _ => {
            let of = match what {
                "legend_keynotes" => "Keynote Legend",
                "legend_ducts" => "Duct Legend",
                "legend_pipes" => "Pipe Legend",
                _ => "Colour Fill Legend",
            };
            if of == "Colour Fill Legend" {
                let scheme = a.word("Scheme");
                let v = g.view.id;
                if let Some(v) = a.doc.view_mut(v) {
                    v.kit.fill = scheme;
                }
            }
            a.put(Kind::LegendBox, Some(of), g.view.level, vec![at], |e| e.ty = of.into());
        }
    }
    Ok("Placed.".into())
}
fn note_line(a: &mut App, g: &Got) -> Out {
    let k = match a.step_id() {
        "insulation" => Kind::Insulation,
        "repeat_detail" => Kind::RepeatDetail,
        _ => Kind::ContourLabel,
    };
    let wide = a.num("Width");
    a.put(k, None, g.view.level, g.pts.clone(), |e| {
        if k == Kind::Insulation {
            e.w = wide;
        }
    });
    Ok("Added.".into())
}
fn tag_like(a: &mut App, g: &Got) -> Out {
    let t = a.doc.get(g.ids[0]).cloned().ok_or("The tag is gone.")?;
    let h = t.host.and_then(|h| a.doc.get(h)).cloned().ok_or("That tag belongs to nothing.")?;
    let shift = t.pts[0] - a.loc_of(&h);
    let v = g.view.id;
    let done: std::collections::HashSet<Id> = a.doc.elems.iter().filter(|e| e.kind == Kind::Tag && e.view == Some(v) && e.text == t.text).filter_map(|e| e.host).collect();
    let on = |a: &App, e: &Element| if e.kind.geo() == Geo::Hosted { e.host.and_then(|x| a.doc.get(x)).map(|x| x.level) } else { Some(e.level) };
    let list: Vec<Element> = a.doc.elems.iter().filter(|e| e.kind == h.kind && !done.contains(&e.id) && on(a, e) == Some(g.view.level)).cloned().collect();
    let n = list.len();
    for e in list {
        let at = a.loc_of(&e) + shift;
        a.add_tag(e.id, at, v);
        let x = a.doc.elems.last_mut().unwrap();
        x.text = t.text.clone();
        x.ty = t.ty.clone();
        x.h = t.h;
        x.props = t.props.clone();
    }
    Ok(format!("Tagged {} more of them the same way.", n))
}
fn linework(a: &mut App, g: &Got) -> Out {
    let v = g.view.id;
    let at = g.at[0];
    let prims = view_prims(&a.doc, &g.view, &Hide::default());
    let Some((_, p, q)) = crate::canvas::nearest_seg(&prims, at, 2.0, Some(g.ids[0])) else { return no("Click an edge.") };
    let style = a.word("Style");
    let (pen, col) = match style.as_str() {
        "Invisible" => (0, [255; 3]),
        "Thin" => (1, [0; 3]),
        "Medium" => (4, [0; 3]),
        "Wide" => (7, [0; 3]),
        _ => (5, [200, 30, 30]),
    };
    let Some(v) = a.doc.view_mut(v) else { return no("The view is gone.") };
    v.kit.linework.retain(|l| l.0.dist(p) + l.1.dist(q) > 1e-3);
    if style != "By element (reset)" {
        v.kit.linework.push((p, q, pen, col));
    }
    Ok("Changed that line in this view.".into())
}
fn cut_profile(a: &mut App, g: &Got) -> Out {
    let (v, id) = (g.view.id, g.ids[0]);
    let Some(v) = a.doc.view_mut(v) else { return no("The view is gone.") };
    v.kit.profiles.retain(|p| p.0 != id);
    v.kit.profiles.push((id, g.pts.clone()));
    Ok("The wall shows that cut shape in this view only.".into())
}
fn displace(a: &mut App, g: &Got) -> Out {
    let z = a.num("Up");
    let d = p2(a.num("East"), a.num("North"));
    let id = g.ids[0];
    let ids: Vec<Id> = std::iter::once(id).chain(a.doc.elems.iter().filter(|e| e.host == Some(id)).map(|e| e.id)).collect();
    let v = g.view.id;
    let Some(v) = a.doc.view_mut(v) else { return no("The view is gone.") };
    let was = v.kit.displaced.iter().any(|x| x.0 == id);
    v.kit.displaced.retain(|x| !ids.contains(&x.0));
    if was {
        return Ok("Back in its place.".into());
    }
    v.kit.displaced.extend(ids.iter().map(|i| (*i, [d.x, d.y, z])));
    Ok("Moved aside in this view only. Click it again to put it back.".into())
}
fn see_through(a: &mut App, g: &Got) -> Out {
    let (v, id) = (g.view.id, g.ids[0]);
    let on = a.step_id() == "show_hidden";
    let Some(v) = a.doc.view_mut(v) else { return no("The view is gone.") };
    v.kit.through.retain(|x| *x != id);
    if on {
        v.kit.through.push(id);
    }
    Ok(if on { "Its hidden edges show dashed in this view.".into() } else { "Its hidden edges are hidden again.".to_string() })
}
fn plain_outline(a: &mut App, g: &Got) -> Out {
    let id = match a.step_id() {
        "scope_box" => {
            let n = 1 + a.doc.elems.iter().filter(|e| e.kind == Kind::ScopeBox).count();
            let h = a.num("Height");
            a.put(Kind::ScopeBox, None, g.view.level, g.pts.clone(), |e| {
                e.text = format!("Scope Box {}", n);
                e.h = h;
            })
        }
        "plan_region" => {
            let (lo, hi) = (a.num("Bottom"), a.num("Top"));
            a.put(Kind::PlanRegion, None, g.view.level, g.pts.clone(), |e| {
                e.set_prop("Bottom (mm)", (lo / MM).round());
                e.set_prop("Top (mm)", (hi / MM).round());
            })
        }
        "glass_roof" => {
            let off = a.num("Height above level");
            a.put(Kind::GlassRoof, None, g.view.level, g.pts.clone(), |e| e.off = off)
        }
        _ => {
            let off = a.num("Height above level");
            a.put(Kind::AnaPanel, None, g.view.level, g.pts.clone(), |e| e.off = off)
        }
    };
    a.sel = vec![id];
    Ok("Added.".into())
}
fn matchline(a: &mut App, g: &Got) -> Out {
    let words = a.word("Text");
    for w in g.pts.windows(2) {
        a.put(Kind::Matchline, None, g.view.level, vec![w[0], w[1]], |e| e.text = words.clone());
    }
    Ok("The matchline shows in every plan.".into())
}

// ---------- ground ----------

impl Doc {
    /// Gives flat ground a point with a height at each corner, so it can be shaped.
    pub fn shape_ground(&mut self, id: Id) {
        if let Some(e) = self.get_mut(id).filter(|e| e.p3.is_empty()) {
            e.p3 = e.pts.iter().map(|p| [p.x, p.y, 0.0]).collect();
        }
    }
}
fn ground_point(a: &mut App, g: &Got) -> Out {
    let id = g.ids[0];
    let h = a.num("Height");
    a.doc.shape_ground(id);
    let at = g.at[0];
    let e = a.doc.get_mut(id).ok_or("It is gone.")?;
    if let Some(p) = e.p3.iter_mut().find(|p| p2(p[0], p[1]).dist(at) < 1.5) {
        p[2] = h;
        return Ok("Changed the height of that point.".into());
    }
    e.p3.push([at.x, at.y, h]);
    Ok(format!("Added a point of {}.", fmt_len(h, a.doc.units)))
}
fn graded(a: &mut App, g: &Got) -> Out {
    let id = g.ids[0];
    let h = a.num("Height");
    let slope = a.num("Bank 1 :").max(0.1);
    a.doc.shape_ground(id);
    let before = a.doc.get(id).cloned().ok_or("It is gone.")?;
    let vol = |d: &Doc| -> f64 {
        let e = d.get(id).unwrap();
        d.ground_mesh(e).iter().map(|t| (p2(t[1][0], t[1][1]) - p2(t[0][0], t[0][1])).cross(p2(t[2][0], t[2][1]) - p2(t[0][0], t[0][1])).abs() * 0.5 * (t[0][2] + t[1][2] + t[2][2]) / 3.0).sum()
    };
    let v0 = vol(&a.doc);
    let base = a.doc.elev(before.level) + before.off;
    let rim = ccw(g.pts.clone());
    let mesh = a.doc.ground_mesh(&before);
    let height = |q: P2| mesh.iter().find(|t| pt_in_poly(q, &[p2(t[0][0], t[0][1]), p2(t[1][0], t[1][1]), p2(t[2][0], t[2][1])])).map(|t| plane_z(t, q) - base);
    // points every two metres along the edge, and a bank out to where the old ground is met
    let mut new: Vec<V3> = vec![];
    let n = rim.len();
    let mut widest: f64 = 0.0;
    for i in 0..n {
        let (p, q) = (rim[i], rim[(i + 1) % n]);
        let k = (p.dist(q) / 6.0).ceil().max(1.0) as usize;
        let out = (q - p).norm().perp() * -1.0;
        for j in 0..k {
            let at = p.lerp(q, j as f64 / k as f64);
            new.push([at.x, at.y, h]);
            let was = height(at).unwrap_or(h);
            let run = (was - h).abs() * slope;
            widest = widest.max(run);
            let far = at + out * (run + 0.3);
            if let Some(z) = height(far) {
                new.push([far.x, far.y, z]);
            }
        }
    }
    let e = a.doc.get_mut(id).unwrap();
    e.p3.retain(|p| {
        let q = p2(p[0], p[1]);
        !pt_in_poly(q, &rim) && (0..n).all(|i| seg_dist(q, rim[i], rim[(i + 1) % n]) > widest + 0.3)
    });
    e.p3.extend(new);
    let v1 = vol(&a.doc);
    a.sel = vec![id];
    let u = a.doc.units;
    Ok(format!("Levelled. {} of earth {}.", fmt_vol((v1 - v0).abs(), u), if v1 > v0 { "to bring in" } else { "to take away" }))
}
fn subdivide(a: &mut App, g: &Got) -> Out {
    let h = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let surface = a.word("Surface");
    let c = match surface.as_str() {
        "Asphalt" => "90,90,94",
        "Paving" => "190,185,175",
        "Gravel" => "200,190,165",
        "Water" => "110,160,210",
        _ => "110,160,80",
    };
    let id = a.put(Kind::Topo, None, h.level, g.pts.clone(), |e| {
        e.ty = format!("Ground: {}", surface);
        e.off = h.off + mm(20.0);
        e.h = mm(20.0);
        e.host = Some(h.id);
        e.set_prop("Colour", c);
    });
    a.sel = vec![id];
    let e = a.doc.get(id).unwrap();
    Ok(format!("Added {} of {}.", a.doc.area_text(a.doc.area(e)), surface.to_lowercase()))
}
fn ground_face(a: &mut App, g: &Got) -> Out {
    let m = a.doc.get(g.ids[0]).cloned().ok_or("It is gone.")?;
    let (_, z1) = a.doc.z_range(&m);
    let top = z1 - a.doc.elev(m.level);
    let id = a.put(Kind::Topo, None, m.level, m.pts.clone(), |e| e.off = top);
    a.sel = vec![id];
    Ok("Made ground from the top of the mass.".into())
}
fn one_way(a: &mut App, g: &Got) -> Out {
    let e = a.doc.get_mut(g.ids[0]).ok_or("It is gone.")?;
    let next = match e.prop("One Way") {
        "" => "Forward",
        "Forward" => "Back",
        _ => "",
    };
    e.set_prop("One Way", next);
    Ok(match next {
        "" => "People may use this door both ways.".into(),
        "Forward" => "One way: only toward the left side of the wall as it was drawn. Click again to turn it round.".to_string(),
        _ => "One way: only toward the right side of the wall as it was drawn.".into(),
    })
}

const FORMS: &[&str] = &["Extrusion", "Tapered", "Pyramid", "Dome"];
const PAINTS: &[&str] = &["Brick", "Concrete", "Timber", "Steel", "Glass", "Paint, white", "Copper", "Tile", "Grass"];
const FACE: &str = "click a mass or an in-place model.";

/// All the tools that work in steps.
pub const STEPS: &[Step] = &[
    Step { id: "camera_place", title: "Camera", place: 'p', gets: &[Get::Pts(2, "click where the eye stands, then what it looks at.")], opts: &[Opt::Len("Eye height", 1750.0), Opt::Num("Field of view (°)", 60.0)], run: crate::look::place_camera },
    Step { id: "walk_path", title: "Walkthrough", place: 'p', gets: &[Get::Path("click points along the way.")], opts: &[Opt::Len("Eye height", 1750.0), Opt::Num("Frames", 300.0)], run: crate::look::place_walk },
    Step { id: "wall_sweep", title: "Wall: Sweep", place: 'a', gets: &[Get::Elem(is_any_wall, "click the side of a wall.")], opts: &[Opt::Type(Kind::Trim), Opt::Len("Height above base", 0.0)], run: wall_sweep },
    Step { id: "wall_reveal", title: "Wall: Reveal", place: 'p', gets: &[Get::Elem(is_wall, "click the side of a wall.")], opts: &[Opt::Len("Height above base", 1000.0), Opt::Len("Height", 50.0), Opt::Len("Depth", 25.0)], run: wall_reveal },
    Step { id: "wall_face", title: "Wall by Face", place: 'a', gets: &[Get::Elem(is_body, FACE)], opts: &[Opt::Type(Kind::Wall)], run: by_face },
    Step { id: "curtain_face", title: "Curtain Wall by Face", place: 'a', gets: &[Get::Elem(is_body, FACE)], opts: &[], run: by_face },
    Step { id: "roof_face", title: "Roof by Face", place: 'a', gets: &[Get::Elem(is_body, FACE)], opts: &[Opt::Type(Kind::Roof)], run: by_face },
    Step { id: "glass_face", title: "Curtain System by Face", place: 'a', gets: &[Get::Elem(is_body, FACE)], opts: &[Opt::Type(Kind::GlassRoof)], run: by_face },
    Step { id: "mass_floors", title: "Mass Floors", place: 'a', gets: &[Get::Elem(is_body, FACE)], opts: &[Opt::Type(Kind::Floor)], run: by_face },
    Step { id: "roof_extrusion", title: "Roof by Extrusion", place: 'p', gets: &[Get::Pts(2, "click the two ends of the roof's middle line.")], opts: &[Opt::Pick("Profile", &["Gable", "Shed", "Curved", "Butterfly"]), Opt::Len("Width", 8000.0), Opt::Len("Rise", 1500.0)], run: roof_extrusion },
    Step { id: "roof_gable", title: "Gable End", place: 'p', gets: &[Get::Elem(is_roof, "click a roof next to the side that should stand up as a gable (a gable: lets it slope again).")], opts: &[], run: gable },
    Step { id: "roof_side", title: "Slope of One Side", place: 'p', gets: &[Get::Elem(is_roof, "click a roof next to the side that gets the slope set here.")], opts: &[Opt::Num("Slope (°)", 45.0)], run: side_slope },
    Step { id: "grid_arc", title: "Curved Grid Line", place: 'p', gets: &[Get::Pts(3, "click the two ends of the grid line, then a point its arc passes through.")], opts: &[], run: grid_arc },
    Step { id: "stair_spiral", title: "Curved or Spiral Stair", place: 'p', gets: &[Get::Pts(2, "click the centre, then the middle of the first step's edge.")], opts: &[Opt::Type(Kind::Stair), Opt::Pick("Turns to the", &["Left", "Right"])], run: crate::stairs::spiral },
    Step { id: "stair_turns", title: "Stair with Turns", place: 'p', gets: &[Get::Path("click the start, every corner and the end.")], opts: &[Opt::Type(Kind::Stair), Opt::Pick("Turns", &["Landing", "Winders"])], run: crate::stairs::by_path },
    Step { id: "stair_u", title: "Stair: U-Shape", place: 'p', gets: &[Get::Pts(2, "click the start, then the way the first flight goes.")], opts: &[Opt::Type(Kind::Stair), Opt::Pick("Turns to the", &["Left", "Right"]), Opt::Len("Gap", 100.0), Opt::Pick("Turns", &["Landing", "Winders"])], run: crate::stairs::u_shape },
    Step { id: "soffit", title: "Roof: Soffit", place: 'a', gets: &[Get::Elem(is_roof, "click a roof.")], opts: &[Opt::Len("Width from the edge", 600.0)], run: edges },
    Step { id: "fascia", title: "Roof: Fascia", place: 'a', gets: &[Get::Elem(is_roof, "click a roof.")], opts: &[], run: edges },
    Step { id: "gutter", title: "Roof: Gutter", place: 'a', gets: &[Get::Elem(is_roof, "click a roof.")], opts: &[], run: edges },
    Step { id: "slab_edge", title: "Floor: Slab Edge", place: 'a', gets: &[Get::Elem(is_floor, "click a floor.")], opts: &[], run: edges },
    Step { id: "glass_roof", title: "Curtain System", place: 'p', gets: &[Get::Poly("draw the outline.")], opts: &[Opt::Type(Kind::GlassRoof), Opt::Len("Height above level", 3000.0)], run: plain_outline },
    Step { id: "curtain_grid", title: "Curtain Grid", place: 'a', gets: &[Get::Elem(is_curtain, "click a curtain wall where a line should go (on a line: takes it away).")], opts: &[Opt::Pick("Direction", &["Vertical", "Horizontal"]), Opt::Len("Height", 1000.0)], run: curtain_grid },
    Step { id: "mullion", title: "Mullion", place: 'a', gets: &[Get::Elem(is_curtain, "click a curtain wall.")], opts: &[Opt::Pick("Mullions", &["All grid lines", "Border only", "None"]), Opt::Len("Width", 60.0)], run: mullion },
    Step { id: "in_place", title: "Model In-Place", place: 'p', gets: &[Get::Poly("draw the outline.")], opts: &[Opt::Pick("Form", FORMS), Opt::Len("Height", 1000.0), Opt::Len("Base offset", 0.0)], run: in_place },
    Step { id: "mass_inplace", title: "In-Place Mass", place: 'p', gets: &[Get::Poly("draw the outline.")], opts: &[Opt::Pick("Form", FORMS), Opt::Len("Height", 9000.0), Opt::Len("Base offset", 0.0)], run: in_place },
    Step { id: "place_mass", title: "Place Mass", place: 'p', gets: &[Get::Pts(1, "click to place.")], opts: &[Opt::Pick("Shape", &["Box", "Cylinder", "Dome", "Cone", "Pyramid", "Triangle", "L-Shape"]), Opt::Len("Width", 10000.0), Opt::Len("Depth", 10000.0), Opt::Len("Height", 12000.0)], run: place_mass },
    Step { id: "open_face", title: "Opening by Face", place: 'p', gets: &[Get::Elem(is_slab, "click a floor, roof or ceiling."), Get::Poly("draw the opening.")], opts: &[], run: opening },
    Step { id: "open_vertical", title: "Vertical Opening", place: 'p', gets: &[Get::Elem(is_slab, "click a floor, roof or ceiling."), Get::Poly("draw the opening.")], opts: &[], run: opening },
    Step { id: "open_dormer", title: "Dormer Opening", place: 'p', gets: &[Get::Elem(is_roof, "click the roof."), Get::Poly("draw the inside of the dormer's walls.")], opts: &[], run: opening },
    Step { id: "open_wall", title: "Wall Opening", place: 'f', gets: &[Get::Elem(is_wall, "click a wall."), Get::Pts(2, "click two corners of the opening.")], opts: &[Opt::Len("Bottom", 0.0), Opt::Len("Top", 2100.0)], run: wall_opening },
    Step { id: "stair_path", title: "Stair Path", place: 'p', gets: &[Get::Elem(is_stair, "click a stair.")], opts: &[], run: tag_note },
    Step { id: "treads", title: "Tread and Riser Numbers", place: 'p', gets: &[Get::Elem(is_stair, "click a stair, on the side where the numbers go.")], opts: &[], run: tag_note },
    Step { id: "multi_stairs", title: "Multistory Stairs", place: 'a', gets: &[Get::Elem(is_stair, "click a stair.")], opts: &[], run: multi_stairs },
    Step { id: "stair_rails", title: "Railing on Stair/Ramp", place: 'a', gets: &[Get::Elem(is_stair, "click a stair or ramp.")], opts: &[Opt::Type(Kind::Railing)], run: stair_rails },
    Step { id: "truss", title: "Truss", place: 'p', gets: &[Get::Pts(2, "click the two ends.")], opts: &[Opt::Pick("Type", &["Warren", "Pratt", "Howe"]), Opt::Len("Depth", 1200.0), Opt::Num("Panels", 8.0)], run: truss },
    Step { id: "ana_panel", title: "Analytical Panel", place: 'p', gets: &[Get::Poly("draw the outline.")], opts: &[Opt::Len("Height above level", 0.0)], run: plain_outline },
    Step { id: "rebar", title: "Rebar", place: 'a', gets: &[Get::Elem(is_concrete, "click a beam, column, wall, floor or footing to reinforce.")], opts: &[Opt::Len("Spacing", 200.0)], run: rebar },
    Step { id: "area_rebar", title: "Area Reinforcement", place: 'a', gets: &[Get::Elem(is_floor, "click a floor.")], opts: &[Opt::Len("Spacing", 200.0)], run: area_rebar },
    Step { id: "path_rebar", title: "Path Reinforcement", place: 'p', gets: &[Get::Elem(is_floor, "click a floor."), Get::Poly("draw where the bars go; they run across the first side.")], opts: &[Opt::Len("Spacing", 200.0)], run: area_rebar },
    Step { id: "fabric_area", title: "Fabric Area", place: 'a', gets: &[Get::Elem(is_floor, "click a floor.")], opts: &[Opt::Len("Spacing", 150.0)], run: area_rebar },
    Step { id: "fabric_sheet", title: "Fabric Sheet", place: 'p', gets: &[Get::Elem(is_floor, "click a floor."), Get::Pts(1, "click the middle of the sheet.")], opts: &[Opt::Len("Spacing", 150.0)], run: area_rebar },
    Step { id: "rebar_cover", title: "Rebar Cover", place: 'a', gets: &[Get::Elem(is_concrete, "click a concrete element.")], opts: &[Opt::Len("Cover", 40.0)], run: rebar_cover },
    Step { id: "coupler", title: "Rebar Coupler", place: 'a', gets: &[Get::Elem(is_rebar, "click a bar.")], opts: &[], run: coupler },
    Step { id: "free_rebar", title: "Free Form Rebar", place: 'p', gets: &[Get::Path("click each bend of the bar.")], opts: &[Opt::Len("Height above level", -100.0)], run: free_rebar },
    Step { id: "precast_split", title: "Precast: Split", place: 'a', gets: &[Get::Elem(is_splittable, "click a wall or slab.")], opts: &[Opt::Len("Longest piece", 3000.0), Opt::Len("Joint", 20.0)], run: precast_split },
    Step { id: "precast_mount", title: "Precast: Mounting Parts", place: 'a', gets: &[Get::Elem(is_splittable, "click a wall or slab.")], opts: &[], run: mounting },
    Step { id: "precast_shop", title: "Precast: Shop Drawing", place: 'a', gets: &[Get::Elem(is_splittable, "click a wall or slab.")], opts: &[], run: shop_drawing },
    Step { id: "connection", title: "Structural Connection", place: 'a', gets: &[Get::Elem(is_frame, "click a beam near its end, or a column.")], opts: &[Opt::Pick("Connection", &["End plate", "Fin plate"])], run: connection },
    Step { id: "steel_plate", title: "Steel Plate", place: 'a', gets: &[Get::Elem(is_frame, "click a beam or column.")], opts: &[], run: steel_part },
    Step { id: "steel_bolts", title: "Bolts", place: 'a', gets: &[Get::Elem(is_frame, "click a beam or column.")], opts: &[], run: steel_part },
    Step { id: "steel_anchors", title: "Anchors", place: 'a', gets: &[Get::Elem(is_concrete, "click what the anchors go into.")], opts: &[], run: steel_part },
    Step { id: "steel_holes", title: "Holes", place: 'a', gets: &[Get::Elem(is_frame, "click a beam or column.")], opts: &[Opt::Len("Diameter", 22.0), Opt::Num("Number", 2.0)], run: steel_part },
    Step { id: "steel_studs", title: "Shear Studs", place: 'a', gets: &[Get::Elem(is_beam, "click a beam.")], opts: &[], run: steel_part },
    Step { id: "steel_welds", title: "Welds", place: 'a', gets: &[Get::Elem(is_frame, "click a beam or column.")], opts: &[], run: steel_part },
    Step { id: "corner_cut", title: "Corner Cut", place: 'p', gets: &[Get::Elem(is_beam, "click a beam near the corner.")], opts: &[Opt::Len("Length", 100.0)], run: end_cut },
    Step { id: "cope_skewed", title: "Cope Skewed", place: 'a', gets: &[Get::Elem(is_beam, "click a beam near its end.")], opts: &[Opt::Len("Length", 150.0), Opt::Len("Depth", 50.0), Opt::Num("Skew (°)", 30.0), Opt::Pick("Where", &["Top", "Bottom"])], run: end_cut },
    Step { id: "cope", title: "Cope", place: 'a', gets: &[Get::Elem(is_beam, "click a beam near its end.")], opts: &[Opt::Len("Length", 100.0), Opt::Len("Depth", 50.0), Opt::Pick("Where", &["Top", "Bottom"])], run: end_cut },
    Step { id: "miter", title: "Miter", place: 'p', gets: &[Get::Elem(is_beam, "click the first beam."), Get::Elem(is_beam, "click the second beam.")], opts: &[], run: miter },
    Step { id: "shorten", title: "Shorten", place: 'a', gets: &[Get::Elem(is_beam, "click a beam near its end.")], opts: &[Opt::Len("Length", 100.0)], run: end_cut },
    Step { id: "contour_cut", title: "Contour Cut", place: 'p', gets: &[Get::Elem(is_solid, "click what should be cut."), Get::Poly("draw the piece to take out.")], opts: &[], run: contour_cut },
    Step { id: "saw_cut", title: "Saw Cut", place: 'p', gets: &[Get::Elem(is_beam, "click a beam near its end.")], opts: &[Opt::Num("Angle (°)", 45.0), Opt::Len("Distance from end", 150.0)], run: end_cut },
    Step { id: "cut_through", title: "Cut Through", place: 'a', gets: &[Get::Elem(is_solid, "click the one that cuts."), Get::Elem(is_solid, "click the one to be cut.")], opts: &[], run: cut_pair },
    Step { id: "cut_by", title: "Cut By", place: 'a', gets: &[Get::Elem(is_solid, "click the one to be cut."), Get::Elem(is_solid, "click the one that cuts it.")], opts: &[], run: cut_pair },
    Step { id: "join_geom", title: "Join Geometry", place: 'a', gets: &[Get::Elem(is_solid, "click the one that keeps its shape."), Get::Elem(is_solid, "click the one that gives way.")], opts: &[], run: cut_pair },
    Step { id: "unjoin_geom", title: "Unjoin Geometry", place: 'a', gets: &[Get::Elem(is_solid, "click the first."), Get::Elem(is_solid, "click the second.")], opts: &[], run: cut_pair },
    Step { id: "switch_join", title: "Switch Join Order", place: 'a', gets: &[Get::Elem(is_solid, "click the first."), Get::Elem(is_solid, "click the second.")], opts: &[], run: cut_pair },
    Step { id: "cut_geom", title: "Cut Geometry", place: 'a', gets: &[Get::Elem(is_solid, "click the one to be cut."), Get::Elem(is_solid, "click the one that cuts it.")], opts: &[], run: cut_pair },
    Step { id: "uncut_geom", title: "Uncut Geometry", place: 'a', gets: &[Get::Elem(is_solid, "click the first."), Get::Elem(is_solid, "click the second.")], opts: &[], run: cut_pair },
    Step { id: "wall_joins", title: "Wall Joins", place: 'p', gets: &[Get::Elem(is_wall, "click a wall near its end.")], opts: &[], run: wall_join },
    Step { id: "beam_joins", title: "Beam/Column Joins", place: 'p', gets: &[Get::Elem(is_beam, "click a beam near its end.")], opts: &[], run: beam_join },
    Step { id: "join_roof", title: "Join/Unjoin Roof", place: 'p', gets: &[Get::Elem(is_roof, "click a roof near the edge to extend."), Get::Elem(|d, e| is_roof(d, e) || is_any_wall(d, e), "click the wall or roof it should reach (the same roof: undo a join).")], opts: &[], run: join_roof },
    Step { id: "paint", title: "Paint", place: 'a', gets: &[Get::Elem(is_solid, "click a face.")], opts: &[Opt::Pick("Material", PAINTS), Opt::Pick("Where", &["This face", "All faces"])], run: paint },
    Step { id: "unpaint", title: "Remove Paint", place: 'a', gets: &[Get::Elem(is_solid, "click a painted face.")], opts: &[], run: paint },
    Step { id: "split_face", title: "Split Face", place: 'a', gets: &[Get::Elem(is_solid, "click a face."), Get::Pts(2, "click two corners of the part to split off.")], opts: &[Opt::Pick("Material", PAINTS)], run: patch },
    Step { id: "decal_place", title: "Decal", place: 'a', gets: &[Get::Elem(is_solid, "click the face that gets the picture.")], opts: &[Opt::Len("Width", 1500.0)], run: patch },
    Step { id: "linework", title: "Linework", place: 'a', gets: &[Get::Elem(is_solid, "click an edge.")], opts: &[Opt::Pick("Style", &["Wide", "Medium", "Thin", "Red", "Invisible", "By element (reset)"])], run: linework },
    Step { id: "parts", title: "Create Parts", place: 'a', gets: &[Get::Elem(is_splittable, "click a wall, floor or roof.")], opts: &[], run: make_parts },
    Step { id: "duct_fit", title: "Fitting", place: 'p', gets: &[Get::Elem(is_run, "click a duct, pipe, tray or conduit near its end.")], opts: &[], run: fitting },
    Step { id: "duct_acc", title: "Accessory", place: 'p', gets: &[Get::Elem(is_duct_pipe, "click a duct or pipe where it goes.")], opts: &[Opt::Pick("Accessory", &["Volume Damper", "Fire Damper", "Gate Valve", "Pump"])], run: fitting },
    Step { id: "flex_duct", title: "Flex Duct", place: 'p', gets: &[Get::Path("click points along its way.")], opts: &[], run: flex_run },
    Step { id: "flex_pipe", title: "Flex Pipe", place: 'p', gets: &[Get::Path("click points along its way.")], opts: &[], run: flex_run },
    Step { id: "convert_flex", title: "Convert to Flex Duct", place: 'p', gets: &[Get::Elem(is_duct_pipe, "click a duct or pipe.")], opts: &[], run: convert_flex },
    Step { id: "wire", title: "Wire", place: 'p', gets: &[Get::Pts(2, "click the two devices it connects.")], opts: &[Opt::Type(Kind::Wire), Opt::Num("Hot", 1.0), Opt::Num("Neutral", 1.0), Opt::Text("Circuit", "LP-1"), Opt::Pick("Home run", &["No", "Yes"])], run: wire },
    Step { id: "fabrication", title: "Fabrication Part", place: 'p', gets: &[Get::Elem(is_duct_pipe, "click a duct or pipe.")], opts: &[Opt::Len("Section length", 1200.0)], run: fabricate },
    Step { id: "multi_route", title: "Multi-Point Routing", place: 'p', gets: &[Get::Elem(is_run, "click the main run."), Get::Path("click every point to connect.")], opts: &[], run: multi_route },
    Step { id: "duct_stiffener", title: "MEP Fabrication Ductwork Stiffener", place: 'p', gets: &[Get::Elem(is_fab_duct, "click a fabrication duct section.")], opts: &[Opt::Len("Spacing", 600.0)], run: stiffen },
    Step { id: "zone_sketch", title: "Zone by Sketch", place: 'p', gets: &[Get::Poly("draw around the spaces of the zone.")], opts: &[Opt::Text("Zone", "Zone 1")], run: zone_sketch },
    Step { id: "zone", title: "Zone", place: 'p', gets: &[Get::Elem(is_space, "click a space to put it in the zone.")], opts: &[Opt::Text("Zone", "Zone 1")], run: zone },
    Step { id: "dim_equal", title: "Equal Spacing", place: 'p', gets: &[Get::Path("click the things in a row, one after another."), Get::Pts(1, "click where the dimension goes.")], opts: &[], run: crate::tie::equal },
    Step { id: "dim_radial", title: "Radial Dimension", place: 'f', gets: &[Get::Pts(3, "click a round edge (or its middle and then a point on it), then where the words go.")], opts: &[], run: radial },
    Step { id: "dim_diameter", title: "Diameter Dimension", place: 'f', gets: &[Get::Pts(3, "click a round edge (or its middle and then a point on it), then where the words go.")], opts: &[], run: radial },
    Step { id: "dim_arc", title: "Arc Length Dimension", place: 'f', gets: &[Get::Pts(4, "click the middle, the arc's start, its end (against the clock), then where the dimension goes.")], opts: &[], run: radial },
    Step { id: "station", title: "Alignment Station", place: 'p', gets: &[Get::Elem(is_line, "click the line to measure along."), Get::Pts(1, "click a place along it.")], opts: &[], run: note_point },
    Step { id: "detail_item", title: "Detail Component", place: 'f', gets: &[Get::Pts(1, "click to place.")], opts: &[Opt::Type(Kind::DetailItem), Opt::Num("Angle (°)", 0.0)], run: note_point },
    Step { id: "repeat_detail", title: "Repeating Detail", place: 'f', gets: &[Get::Pts(2, "click the start and end.")], opts: &[Opt::Type(Kind::RepeatDetail)], run: note_line },
    Step { id: "insulation", title: "Insulation", place: 'f', gets: &[Get::Pts(2, "click the start and end.")], opts: &[Opt::Len("Width", 100.0)], run: note_line },
    Step { id: "label_contours", title: "Label Contours", place: 'p', gets: &[Get::Pts(2, "click two points: every contour crossed in between gets its height.")], opts: &[], run: note_line },
    Step { id: "tag_example", title: "Tag by Example", place: 'p', gets: &[Get::Elem(is_tag, "click a tag; everything of that kind here gets one like it.")], opts: &[], run: tag_like },
    Step { id: "beam_note", title: "Beam Annotations", place: 'p', gets: &[Get::Elem(is_beam, "click a beam.")], opts: &[], run: tag_note },
    Step { id: "keynote_elem", title: "Element Keynote", place: 'f', gets: &[Get::Elem(is_solid, "click an element."), Get::Pts(1, "click where the note goes.")], opts: &[Opt::Text("Key", "")], run: tag_note },
    Step { id: "keynote_mat", title: "Material Keynote", place: 'f', gets: &[Get::Elem(is_solid, "click an element."), Get::Pts(1, "click where the note goes.")], opts: &[], run: tag_note },
    Step { id: "keynote_user", title: "User Keynote", place: 'f', gets: &[Get::Elem(is_solid, "click an element."), Get::Pts(1, "click where the note goes.")], opts: &[Opt::Text("Key", "04.1")], run: tag_note },
    Step { id: "legend_keynotes", title: "Keynote Legend", place: 'f', gets: &[Get::Pts(1, "click to place.")], opts: &[], run: note_point },
    Step { id: "legend_fill", title: "Colour Fill Legend", place: 'p', gets: &[Get::Pts(1, "click where the legend goes.")], opts: &[Opt::Pick("Scheme", &["Rooms by Name", "Rooms by Number", "Rooms by Area", "Rooms by Department", "Spaces by Zone", "Spaces by Name", "Areas by Name", "Ducts by System", "Ducts by Size", "Pipes by System", "Pipes by Size"])], run: note_point },
    Step { id: "legend_ducts", title: "Duct Legend", place: 'f', gets: &[Get::Pts(1, "click to place.")], opts: &[], run: note_point },
    Step { id: "legend_pipes", title: "Pipe Legend", place: 'f', gets: &[Get::Pts(1, "click to place.")], opts: &[], run: note_point },
    Step { id: "symbol", title: "Symbol", place: 'f', gets: &[Get::Pts(1, "click to place.")], opts: &[Opt::Type(Kind::Symbol), Opt::Text("Text", "1")], run: note_point },
    Step { id: "view_ref", title: "View Reference", place: 'f', gets: &[Get::Pts(1, "click to place.")], opts: &[Opt::Text("View", "Section 1")], run: note_point },
    Step { id: "span_dir", title: "Span Direction", place: 'p', gets: &[Get::Elem(is_floor, "click a floor.")], opts: &[Opt::Num("Angle", 0.0)], run: tag_note },
    Step { id: "bending", title: "Rebar Bending Detail", place: 'f', gets: &[Get::Elem(is_rebar, "click a bar."), Get::Pts(1, "click where the drawing of it goes.")], opts: &[], run: tag_note },
    Step { id: "beam_sys_sym", title: "Beam System Symbol", place: 'p', gets: &[Get::Elem(is_system_beam, "click a beam of a beam system."), Get::Pts(1, "click where the symbol goes.")], opts: &[], run: tag_note },
    Step { id: "area_reo_sym", title: "Area Reinforcement Symbol", place: 'p', gets: &[Get::Elem(is_area_reo, "click area reinforcement."), Get::Pts(1, "click where the symbol goes.")], opts: &[], run: tag_note },
    Step { id: "path_reo_sym", title: "Path Reinforcement Symbol", place: 'p', gets: &[Get::Elem(is_path_reo, "click path reinforcement."), Get::Pts(1, "click where the symbol goes.")], opts: &[], run: tag_note },
    Step { id: "fabric_sym", title: "Fabric Reinforcement Symbol", place: 'p', gets: &[Get::Elem(is_fabric, "click a fabric area or sheet."), Get::Pts(1, "click where the symbol goes.")], opts: &[], run: tag_note },
    Step { id: "multi_rebar", title: "Multi-Rebar Annotation", place: 'p', gets: &[Get::Elem(is_rebar, "click a set of bars."), Get::Pts(1, "click where the note goes.")], opts: &[], run: tag_note },
    Step { id: "cut_profile", title: "Cut Profile", place: 'p', gets: &[Get::Elem(is_wall, "click a wall."), Get::Poly("draw the shape it should show.")], opts: &[], run: cut_profile },
    Step { id: "displace", title: "Displace Elements", place: 'a', gets: &[Get::Elem(is_solid, "click an element in a 3D view.")], opts: &[Opt::Len("Up", 3000.0), Opt::Len("East", 0.0), Opt::Len("North", 0.0)], run: displace },
    Step { id: "show_hidden", title: "Show Hidden Lines", place: 'a', gets: &[Get::Elem(is_solid, "click an element.")], opts: &[], run: see_through },
    Step { id: "unshow_hidden", title: "Remove Hidden Lines", place: 'a', gets: &[Get::Elem(is_solid, "click an element.")], opts: &[], run: see_through },
    Step { id: "plan_region", title: "Plan Region", place: 'p', gets: &[Get::Poly("draw the part with another view range.")], opts: &[Opt::Len("Bottom", 0.0), Opt::Len("Top", 6000.0)], run: plain_outline },
    Step { id: "scope_box", title: "Scope Box", place: 'p', gets: &[Get::Poly("draw the box.")], opts: &[Opt::Len("Height", 10000.0)], run: plain_outline },
    Step { id: "matchline", title: "Matchline", place: 'p', gets: &[Get::Path("click points along it.")], opts: &[Opt::Text("Text", "MATCHLINE")], run: matchline },
    Step { id: "ground_point", title: "Ground Point", place: 'p', gets: &[Get::Elem(is_ground, "click the ground where its height changes.")], opts: &[Opt::Len("Height", 1000.0)], run: ground_point },
    Step { id: "graded", title: "Graded Region", place: 'p', gets: &[Get::Elem(is_ground, "click the ground."), Get::Poly("draw the level part.")], opts: &[Opt::Len("Height", 0.0), Opt::Num("Bank 1 :", 2.0)], run: graded },
    Step { id: "subdivide", title: "Sub-Divide Ground", place: 'p', gets: &[Get::Elem(is_ground, "click the ground."), Get::Poly("draw the part with its own surface.")], opts: &[Opt::Pick("Surface", &["Asphalt", "Paving", "Gravel", "Water", "Grass"])], run: subdivide },
    Step { id: "ground_face", title: "Ground by Face", place: 'a', gets: &[Get::Elem(is_body, FACE)], opts: &[], run: ground_face },
    Step { id: "one_way", title: "One-Way Indicator", place: 'p', gets: &[Get::Elem(is_door, "click a door.")], opts: &[], run: one_way },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The sample house with one of everything the tools look for.
    fn full() -> (Doc, Id) {
        let mut d = Doc::sample();
        let l = d.levels[0].id;
        let plan = d.views.iter().find(|v| v.kind == ViewKind::Plan && v.level == l).map(|v| v.id).unwrap();
        let mut add = |k: Kind, pts: Vec<P2>, f: &dyn Fn(&mut Element)| {
            let mut e = d.make(k, l, None);
            e.pts = pts;
            f(&mut e);
            let id = e.id;
            d.elems.push(e);
            id
        };
        let o = p2(100.0, 0.0);
        let r = |x: f64, y: f64, w: f64, h: f64| rect_pts(o + p2(x, y), w, h, 0.0);
        add(Kind::Mass, r(0.0, 0.0, 20.0, 14.0), &|e| e.h = 25.0);
        add(Kind::Beam, vec![o + p2(20.0, 0.0), o + p2(35.0, 0.0)], &|_| {});
        add(Kind::Beam, vec![o + p2(35.0, 0.0), o + p2(35.0, 12.0)], &|_| {});
        add(Kind::StructColumn, vec![o + p2(35.0, 20.0)], &|_| {});
        add(Kind::CurtainWall, vec![o + p2(0.0, 20.0), o + p2(18.0, 20.0)], &|_| {});
        add(Kind::Wall, vec![o + p2(0.0, 30.0), o + p2(18.0, 30.0)], &|_| {});
        add(Kind::Wall, vec![o + p2(18.0, 30.0), o + p2(18.0, 42.0)], &|_| {});
        add(Kind::Floor, r(9.0, 60.0, 18.0, 12.0), &|_| {});
        add(Kind::Roof, r(9.0, 80.0, 18.0, 12.0), &|_| {});
        add(Kind::Topo, r(60.0, 60.0, 60.0, 60.0), &|e| e.p3 = [(30.0, 30.0, 0.0), (90.0, 30.0, 0.0), (90.0, 90.0, 9.0), (30.0, 90.0, 2.0)].iter().map(|p| [100.0 + p.0, p.1, p.2]).collect());
        add(Kind::Duct, vec![o + p2(30.0, 100.0), o + p2(50.0, 100.0)], &|_| {});
        add(Kind::Duct, vec![o + p2(50.0, 100.0), o + p2(50.0, 115.0)], &|_| {});
        add(Kind::Pipe, vec![o + p2(30.0, 120.0), o + p2(50.0, 120.0)], &|_| {});
        add(Kind::Stair, vec![o + p2(40.0, 40.0), o + p2(52.0, 40.0)], &|_| {});
        add(Kind::Rebar, vec![o + p2(0.0, 130.0), o + p2(10.0, 130.0)], &|_| {});
        add(Kind::Light, vec![o + p2(5.0, 140.0)], &|_| {});
        add(Kind::ElecFixture, vec![o + p2(15.0, 140.0)], &|_| {});
        add(Kind::Floor, r(60.0, 150.0, 18.0, 12.0), &|_| {});
        add(Kind::Wall, vec![o + p2(5.0, 175.0), o + p2(5.0, 186.0)], &|_| {});
        add(Kind::Wall, vec![o + p2(0.0, 180.0), o + p2(18.0, 180.0)], &|_| {});
        for p in [p2(0.0, 150.0), p2(0.0, 156.0)] {
            let t = add(Kind::ModelLine, vec![o + p, o + p + p2(9.0, 0.0)], &|_| {});
            let _ = t;
        }
        let host = d.elems.iter().find(|e| e.kind == Kind::Door).unwrap().id;
        let mut t = d.make(Kind::Tag, l, None);
        t.view = Some(plan);
        t.host = Some(host);
        t.pts = vec![o + p2(0.0, 170.0)];
        d.elems.push(t);
        (d, plan)
    }

    /// Uses a tool the way a person does; gives what it said in the end.
    fn use_tool(app: &mut App, id: &str) -> String {
        assert!(app.start_step(id), "{id}");
        let Tool::Step(i) = app.tool else { panic!() };
        let v = app.av();
        let prims = view_prims(&app.doc, &v, &Hide::default());
        let cam = Cam { c: p2(0.0, 0.0), z: 20.0 };
        let mut used: Vec<Id> = vec![];
        let flat = matches!(v.kind, ViewKind::Plan);
        let o = if flat { p2(100.0, 0.0) } else { p2(0.0, 3.0) };
        for stage in 0..STEPS[i].gets.len() {
            match STEPS[i].gets[stage] {
                Get::Elem(test, _) => {
                    // the middle of a line of the first fitting thing not used yet
                    let mut went = false;
                    let fits: Vec<Id> = app.doc.elems.iter().rev().filter(|e| test(&app.doc, e) && !used.contains(&e.id)).map(|e| e.id).collect();
                    for e in fits {
                        let Some(at) = prims.iter().filter(|p| p.id == e).find_map(|p| match &p.shape {
                            Shape::Line(a, b) => Some(a.lerp(*b, 0.4)),
                            Shape::Poly(v) if v.len() > 2 => Some(if app.doc.get(e).unwrap().kind.geo() == Geo::Line { v[0].lerp(v[1], 0.4) } else { poly_centroid(v) }),
                            Shape::Text { p, .. } => Some(*p),
                            Shape::Circle(p, _) => Some(*p),
                            Shape::Open(v) => Some(v[0]),
                            _ => None,
                        }) else { continue };
                        app.step_click(i, at, at, &prims, &v, cam, !flat);
                        if !app.status.starts_with("Nothing suitable") {
                            used.push(e);
                            went = true;
                            break;
                        }
                    }
                    if !went {
                        return format!("(nothing to click at {})", stage);
                    }
                }
                Get::Pts(n, _) => {
                    let near = used.last().and_then(|u| app.doc.get(*u)).map(|e| app.loc_of(e)).filter(|_| flat).unwrap_or(o + p2(50.0, 50.0));
                    for k in 0..n {
                        let p = near + p2(0.6 + 2.5 * k as f64, 1.1 * k as f64 - 0.5 + (k % 2) as f64);
                        app.step_click(i, p, p, &prims, &v, cam, !flat);
                    }
                }
                Get::Poly(_) => {
                    app.rect_mode = true;
                    let c = used.last().and_then(|u| app.doc.get(*u)).map(|e| app.loc_of(e)).filter(|_| flat).unwrap_or(o + p2(9.0, 60.0));
                    for p in [c - p2(2.0, 1.5), c + p2(2.5, 2.0)] {
                        app.step_click(i, p, p, &prims, &v, cam, !flat);
                    }
                }
                Get::Path(_) => {
                    for p in [p2(3.0, 57.0), p2(9.0, 62.0), p2(15.0, 58.0)] {
                        app.step_click(i, o + p, o + p, &prims, &v, cam, !flat);
                    }
                    app.step_enter(i);
                }
            }
        }
        app.status.clone()
    }

    #[test]
    fn every_tool_does_something() {
        let (d, plan) = full();
        let space = d.views.iter().find(|v| v.kind == ViewKind::ThreeD).map(|v| v.id).unwrap();
        let mut bad = vec![];
        for s in STEPS {
            let mut said = vec![];
            for view in [plan, space] {
                if view == space && s.place != 'a' {
                    continue;
                }
                let mut app = App::with(d.clone(), None);
                app.open_view(view);
                // what some of them need to be there first
                match s.id {
                    "uncut_geom" | "unjoin_geom" | "switch_join" => {
                        // join whichever two it is going to be used on
                        use_tool(&mut app, if s.id == "uncut_geom" { "cut_geom" } else { "join_geom" });
                        let cut = app.doc.elems.iter().find(|e| !e.prop("Cut by").is_empty()).map(|e| (e.id, e.ids_in("Cut by")[0]));
                        if let Some((x, y)) = cut {
                            let got = Got { ids: vec![x, y], at: vec![p2(0.0, 0.0); 2], view: app.av(), ..Default::default() };
                            app.start_step(s.id);
                            said.push(("by hand".into(), (s.run)(&mut app, &got).is_ok() && app.doc.get(x).unwrap().prop("Cut by").is_empty()));
                        }
                        continue;
                    }
                    "keynote_mat" => {
                        app.doc.kit.tables.insert("Keynotes by Type".into(), app.doc.types.iter().filter(|t| !t.material.is_empty()).map(|t| vec![t.material.clone(), "03.1".into()]).collect());
                        let w = app.doc.elems.iter().find(|e| e.kind == Kind::Wall && !app.doc.materials_of(e).is_empty()).unwrap().id;
                        app.start_step(s.id);
                        let got = Got { ids: vec![w], at: vec![p2(0.0, 0.0)], pts: vec![p2(1.0, 1.0)], view: app.av(), ..Default::default() };
                        said.push(("by hand".into(), (s.run)(&mut app, &got).is_ok() && app.doc.tag_text(app.doc.elems.last().unwrap()) == "03.1"));
                        continue;
                    }
                    "dim_equal" => {
                        // three walls where a path gets clicked, the middle one not in the middle
                        for x in [103.0, 108.0, 115.0] {
                            let mut w = app.doc.make(Kind::Wall, app.doc.views.iter().find(|v| v.id == plan).unwrap().level, None);
                            w.pts = vec![p2(x, 50.0), p2(x, 70.0)];
                            app.doc.elems.push(w);
                        }
                        let walls: Vec<Id> = app.doc.elems.iter().rev().take(3).map(|e| e.id).collect();
                        let v = app.av();
                        let go = |app: &mut App, p: &[P2]| {
                            app.start_step("dim_equal");
                            let Tool::Step(i) = app.tool else { panic!() };
                            app.step.got.view = v.clone();
                            app.pts = p.to_vec();
                            app.step_enter(i);
                            app.step_click(i, p2(109.0, 75.0), p2(109.0, 75.0), &view_prims(&app.doc.clone(), &v, &Hide::default()), &v, Cam { c: p2(0.0, 0.0), z: 20.0 }, false);
                        };
                        // clicked beside everything: it says no and leaves no trace
                        let was = app.doc.elems.clone();
                        go(&mut app, &[p2(300.0, 300.0), p2(305.0, 300.0), p2(315.0, 300.0)]);
                        assert!(app.doc.elems == was && app.undo.is_empty(), "{}", app.status);
                        go(&mut app, &[p2(103.0, 60.0), p2(108.0, 60.0), p2(115.0, 60.0)]);
                        let x = app.doc.get(walls[1]).unwrap().pts[0].x;
                        assert!((x - 109.0).abs() < 1e-3 && app.undo.len() == 1, "{} {}", x, app.status);
                        said.push((app.status.clone(), true));
                        continue;
                    }
                    "unpaint" => drop(use_tool(&mut app, "paint")),
                    "unshow_hidden" => drop(use_tool(&mut app, "show_hidden")),
                    "multi_stairs" => drop(app.doc.add_level("Level 9", 60.0, false)),
                    "area_reo_sym" => drop(use_tool(&mut app, "area_rebar")),
                    "duct_stiffener" => {
                        // a section of fabrication ductwork, 4 long
                        let lv = app.doc.views.iter().find(|v| v.id == plan).unwrap().level;
                        let mut dt = app.doc.make(Kind::Duct, lv, None);
                        dt.ty = "Fabrication Duct".into();
                        dt.pts = vec![p2(120.0, 40.0), p2(124.0, 40.0)];
                        (dt.w, dt.h) = (mm(400.0), mm(300.0));
                        app.doc.elems.push(dt);
                    }
                    "zone_sketch" => {
                        // a space where the outline is drawn
                        let lv = app.doc.views.iter().find(|v| v.id == plan).unwrap().level;
                        let mut sp = app.doc.make(Kind::Space, lv, None);
                        sp.pts = vec![p2(109.0, 60.0)];
                        app.doc.elems.push(sp);
                    }
                    "beam_sys_sym" => {
                        // a beam system of three
                        let lv = app.doc.views.iter().find(|v| v.id == plan).unwrap().level;
                        let group = app.doc.new_id();
                        for k in 0..3 {
                            let mut b = app.doc.make(Kind::Beam, lv, None);
                            b.pts = vec![p2(200.0 + k as f64 * 2.0, 0.0), p2(200.0 + k as f64 * 2.0, 8.0)];
                            b.group = group;
                            app.doc.elems.push(b);
                        }
                    }
                    "path_reo_sym" => drop(use_tool(&mut app, "path_rebar")),
                    "fabric_sym" => drop(use_tool(&mut app, "fabric_area")),
                    "keynote_elem" => {
                        app.start_step(s.id);
                        app.step.vals.insert((s.id, "Key"), Val::Text("03.1".into()));
                    }
                    "decal_place" => app.kit.pic = app.keep_picture("Test", &image::DynamicImage::new_rgb8(8, 8)),
                    _ => {}
                }
                let d = app.doc.clone();
                app.undo.clear();
                let words = use_tool(&mut app, s.id);
                let changed = app.doc.elems != d.elems || app.doc.views != d.views || app.doc.kit != d.kit || app.doc.grids != d.grids;
                said.push((words, changed));
                // whatever it made can be drawn, listed and written out
                for v in app.doc.views.clone() {
                    view_prims(&app.doc, &v, &Hide::default());
                }
                crate::files_out::ifc(&app.doc);
                for e in &app.doc.elems {
                    app.doc.volume(e);
                }
                if changed {
                    assert!(app.undo.len() == 1, "{} {}", s.id, app.undo.len());
                }
            }
            println!("{:16} {:?}", s.id, said);
            if !said.iter().any(|x| x.1) {
                bad.push(s.id);
            }
        }
        assert!(bad.is_empty(), "did nothing: {:?}", bad);
    }
}
