//! The drawing area: painting a view, pointing, snapping, and the drawing and editing tools.
use crate::app::*;
use crate::geom::*;
use crate::model::*;
use crate::render::*;
use crate::ui::{c2, dark_paper, pick as tint};
use crate::units::*;
use eframe::egui::{self, Color32, Pos2, Stroke};
use std::collections::{HashMap, HashSet};
/// The most selected things whose grips Activate Controls shows at once.
const GRIPS_MOST: usize = 200;

pub fn chainable(k: Kind) -> bool {
    use Kind::*;
    matches!(k, Wall | CurtainWall | RoomSep | ModelLine | DetailLine | Duct | Pipe | CableTray | Conduit | PropertyLine | Railing | WallFooting | Beam)
}

fn sel_color() -> Color32 {
    if dark_paper() { Color32::from_rgb(92, 178, 255) } else { Color32::from_rgb(0, 96, 191) }
}
const PRE: Color32 = Color32::from_rgb(0, 135, 235);
const SNAP: Color32 = Color32::from_rgb(200, 0, 200);
/// 2 mm on the screen in points (96 to the inch): snap steps smaller than this are used.
const SNAP_STEP_PX: f64 = 2.0 * 96.0 / 25.4;

/// What a view with very many pieces paints, kept from frame to frame.
pub struct FastPaint {
    /// which working-out of the view this was built from
    stamp: u64,
    z: f64,
    rect: egui::Rect,
    thin: bool,
    px_per_mm: f64,
    /// where the drawing's zero point stood on the screen when this was built, and where now
    built_at: Pos2,
    now_at: Pos2,
    ops: Vec<FastOp>,
}
enum FastOp {
    Mesh(egui::Mesh),
    /// a piece painted the careful way: its place in the view's list
    Slow(usize),
}

/// Pieces smaller than this many pixels are not drawn.
const SPECK: f32 = 1.2;
/// The most corner points the kept picture of a very large view may hold (about 40 MB,
/// several copies of which are on their way to the screen at once). A view that would
/// need more leaves out its smallest pieces. BIMCraft's own choice, made on a computer with
/// 4 GB of memory, where twice as much ran out.
const MESH_BUDGET: usize = 2_000_000;

/// How large a piece is on the screen (the longer side of the box around it, in pixels).
/// None when it lies off the screen.
fn seen(shape: &Shape, cam: Cam, rect: egui::Rect) -> Option<f32> {
    let bb = shape_pts(shape);
    if bb.is_empty() {
        return Some(f32::MAX);
    }
    let (mut lo, mut hi) = (egui::pos2(f32::MAX, f32::MAX), egui::pos2(f32::MIN, f32::MIN));
    for q in &bb {
        let t = to_screen(cam, rect, *q);
        lo = lo.min(t);
        hi = hi.max(t);
    }
    if hi.x < rect.left() - 300.0 || lo.x > rect.right() + 300.0 || hi.y < rect.top() - 300.0 || lo.y > rect.bottom() + 300.0 {
        return None;
    }
    Some((hi.x - lo.x).max(hi.y - lo.y))
}

/// The canvas of the dark theme (estimated).
const DARK: Color32 = Color32::from_rgb(33, 40, 48);
/// Drawing colours for a dark canvas: greys turn round, dark colours get lighter, white
/// surfaces take the colour of the canvas.
fn darken(prims: &mut [Prim]) {
    for p in prims {
        let c = p.color.map(|x| x as i32);
        let (lo, hi) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
        p.color = if hi - lo < 24 {
            c.map(|x| (240 - x * 4 / 5).clamp(40, 240) as u8)
        } else if hi < 190 {
            c.map(|x| (x + (235 - x) * 45 / 100).clamp(0, 255) as u8)
        } else {
            p.color
        };
        if let Some(f) = &mut p.fill {
            if f[0] > 240 && f[1] > 240 && f[2] > 240 {
                *f = [33, 40, 48, f[3]];
            } else if f[0].abs_diff(f[1]) < 12 && f[1].abs_diff(f[2]) < 12 && f[0] < 90 {
                // (black arrows and heads are light on a dark paper, like the lines)
                *f = [235 - f[0] / 2, 235 - f[1] / 2, 235 - f[2] / 2, f[3]];
            } else if f[0].abs_diff(f[1]) < 12 && f[1].abs_diff(f[2]) < 12 {
                *f = [f[0] / 3 + 30, f[1] / 3 + 36, f[2] / 3 + 42, f[3]];
            }
        }
    }
}

fn to_screen(cam: Cam, rect: egui::Rect, p: P2) -> Pos2 {
    egui::pos2(rect.center().x + ((p.x - cam.c.x) * cam.z) as f32, rect.center().y - ((p.y - cam.c.y) * cam.z) as f32)
}
fn to_world(cam: Cam, rect: egui::Rect, s: Pos2) -> P2 {
    p2(cam.c.x + (s.x - rect.center().x) as f64 / cam.z, cam.c.y - (s.y - rect.center().y) as f64 / cam.z)
}
fn fit_cam(prims: &[Prim], rect: egui::Rect) -> Cam {
    match prims_bbox(prims) {
        Some((lo, hi)) => {
            let (w, h) = ((hi.x - lo.x).max(1e-3), (hi.y - lo.y).max(1e-3));
            let z = ((rect.width() as f64 - 40.0).max(50.0) / w).min((rect.height() as f64 - 40.0).max(50.0) / h);
            Cam { c: lo.lerp(hi, 0.5), z: z.clamp(0.02, 20000.0) }
        }
        None => Cam { c: p2(0.0, 0.0), z: 18.0 },
    }
}
fn shape_segs(s: &Shape) -> Vec<(P2, P2)> {
    match s {
        Shape::Line(a, b) => vec![(*a, *b)],
        Shape::Poly(v) => (0..v.len()).map(|i| (v[i], v[(i + 1) % v.len()])).collect(),
        Shape::Open(v) => v.windows(2).map(|w| (w[0], w[1])).collect(),
        _ => {
            let b = shape_pts(s);
            vec![(b[0], p2(b[1].x, b[0].y)), (p2(b[1].x, b[0].y), b[1]), (b[1], p2(b[0].x, b[1].y)), (p2(b[0].x, b[1].y), b[0])]
        }
    }
}
/// The drawn line nearest to a point (only real lines and outlines).
pub fn nearest_seg(prims: &[Prim], p: P2, tol: f64, only: Option<Id>) -> Option<(Id, P2, P2)> {
    let mut best: Option<(f64, Id, P2, P2)> = None;
    for pr in prims {
        if pr.id == 0 || only.map(|o| o != pr.id).unwrap_or(false) || pr.pen == 0 {
            continue;
        }
        if !matches!(pr.shape, Shape::Line(..) | Shape::Poly(_) | Shape::Open(_)) {
            continue;
        }
        for (a, b) in shape_segs(&pr.shape) {
            if a.dist(b) < 1e-6 {
                continue;
            }
            let d = seg_dist(p, a, b);
            if d < tol && best.map(|x| d < x.0).unwrap_or(true) {
                best = Some((d, pr.id, a, b));
            }
        }
    }
    best.map(|b| (b.1, b.2, b.3))
}
fn seg_hits_rect(a: Pos2, b: Pos2, r: egui::Rect) -> bool {
    if r.contains(a) || r.contains(b) {
        return true;
    }
    let w = |p: Pos2| p2(p.x as f64, p.y as f64);
    let c = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    (0..4).any(|i| match line_isect(w(a), w(b), w(c[i]), w(c[(i + 1) % 4])) {
        Some((_, t, u)) => (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u),
        None => false,
    })
}

impl App {
    /// The other open views in a column beside the one in use; a click goes to one.
    fn tiles(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        let others: Vec<Id> = self.open.iter().copied().filter(|i| *i != self.active).take(4).collect();
        if others.is_empty() {
            return;
        }
        if self.kit.tile_cache.0 != (self.prim_stamp, self.active) {
            self.kit.tile_cache = ((self.prim_stamp, self.active), HashMap::new());
        }
        let mut go = None;
        egui::Panel::right("tiles").resizable(true).default_size(ctx.content_rect().width() * 0.38).frame(egui::Frame::NONE.fill(c2())).show(root, |ui| {
            let high = ui.available_height() / others.len() as f32;
            for id in &others {
                let Some(v) = self.doc.view(*id).cloned() else { continue };
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), high - 3.0), egui::Sense::click());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 0.0, if dark_paper() { DARK } else { Color32::WHITE });
                let hide = self.hides.get(id).cloned().unwrap_or_default();
                let doc = &self.doc;
                let dark = dark_paper();
                let prims = self.kit.tile_cache.1.entry(*id).or_insert_with(|| {
                    let mut p = view_prims(doc, &v, &hide);
                    if dark && (v.kind != ViewKind::ThreeD || v.style < 2) {
                        darken(&mut p);
                    }
                    std::rc::Rc::new(p)
                }).clone();
                let body = egui::Rect::from_min_max(rect.min + egui::vec2(0.0, 18.0), rect.max);
                let cam = fit_cam(&prims, body);
                let px_per_mm = if matches!(v.kind, ViewKind::Sheet | ViewKind::Schedule) { MM * cam.z } else { MM * v.scale.max(1.0) * cam.z };
                for p in prims.iter().take(30_000) {
                    self.paint_one(&painter, p, cam, body, px_per_mm, self.sel.contains(&p.id) && p.id != 0, false);
                }
                painter.rect_filled(egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 18.0)), 0.0, c2());
                painter.text(rect.min + egui::vec2(6.0, 9.0), egui::Align2::LEFT_CENTER, format!("{}: {}", v.kind.one(), v.name), egui::FontId::proportional(11.5), crate::ui::ink());
                painter.rect_stroke(rect, 0.0, Stroke::new(1.0, if resp.hovered() { PRE } else { Color32::from_rgb(160, 160, 160) }), egui::StrokeKind::Middle);
                if resp.clicked() {
                    go = Some(*id);
                }
            }
        });
        if let Some(id) = go {
            self.open_view(id);
        }
    }
    /// The wheel of ways to look around: drag its parts.
    fn wheel(&mut self, ctx: &egui::Context, v: &View) {
        let at = self.canvas_rect.right_bottom() - egui::vec2(150.0, 150.0);
        egui::Area::new(egui::Id::new("nav_wheel")).fixed_pos(at).order(egui::Order::Middle).show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(136.0, 136.0), egui::Sense::click_and_drag());
            let p = ui.painter();
            let c = rect.center();
            p.circle(c, 66.0, tint(0xF0F3F7, 0x454F61).gamma_multiply(0.92), Stroke::new(1.0, sel_color()));
            p.circle_stroke(c, 24.0, Stroke::new(1.0, sel_color()));
            for a in [0.785f32, 2.356, 3.927, 5.498] {
                let d = egui::vec2(a.cos(), a.sin());
                p.line_segment([c + d * 24.0, c + d * 66.0], Stroke::new(1.0, sel_color()));
            }
            let flat = v.kind != ViewKind::ThreeD;
            let names = [("Pan", egui::vec2(0.0, 45.0)), (if flat { "Left" } else { "Orbit" }, egui::vec2(-45.0, 0.0)), ("Zoom", egui::vec2(0.0, -45.0)), (if v.kit.eye.is_some() { "Walk" } else if flat { "Right" } else { "Tilt" }, egui::vec2(45.0, 0.0)), ("Fit", egui::Vec2::ZERO)];
            for (n, d) in names {
                p.text(c + d, egui::Align2::CENTER_CENTER, n, egui::FontId::proportional(12.0), sel_color());
            }
            let part = ui.input(|i| i.pointer.press_origin()).map(|o| o - c).map(|d| if d.length() < 24.0 { 4 } else if d.y.abs() > d.x.abs() { if d.y > 0.0 { 0 } else { 2 } } else if d.x < 0.0 { 1 } else { 3 });
            let moved = resp.drag_delta();
            if resp.clicked() && part == Some(4) {
                self.cmd("zoom_fit", ctx);
            } else if resp.clicked() && flat && matches!(part, Some(1 | 3)) {
                // a screen to the side
                if let Some(cam) = self.cams.get_mut(&v.id) {
                    cam.c.x += (self.canvas_rect.width() as f64 * 0.5 / cam.z) * if part == Some(1) { -1.0 } else { 1.0 };
                }
            } else if resp.dragged() {
                let (dx, dy) = (moved.x as f64, moved.y as f64);
                match part {
                    Some(0) => {
                        if let Some(cam) = self.cams.get_mut(&v.id) {
                            cam.c = cam.c + p2(-dx / cam.z, dy / cam.z);
                        }
                    }
                    Some(2) => {
                        if let Some(cam) = self.cams.get_mut(&v.id) {
                            cam.z = (cam.z * (-dy * 0.01).exp()).clamp(0.02, 20000.0);
                        }
                    }
                    Some(1 | 3) if !flat => {
                        if let Some(x) = self.doc.view_mut(v.id) {
                            match &mut x.kit.eye {
                                Some(e) if part == Some(3) => crate::look::walk(e, -dy * 0.05, dx * 0.05, 0.0),
                                Some(e) => crate::look::turn(e, -dx * 0.005, -dy * 0.005),
                                None if part == Some(1) => x.yaw -= dx * 0.008,
                                None => x.pitch = (x.pitch + dy * 0.008).clamp(0.05, 1.5),
                            }
                        }
                    }
                    _ => {}
                }
            }
        });
    }
    /// Blue distances from the one selected element to what stands around it.
    fn near_dims(&self, v: &View) -> Vec<(P2, P2, f64)> {
        let mut out = vec![];
        let said = |row: &str| self.doc.setting("Temporary Dimensions", row, 1);
        if self.tool != Tool::Select || self.sel.len() != 1 || !v.kind.is_plan() || said("Show for the selected element (Yes/No)") == "No" {
            return out;
        }
        let Some(e) = self.doc.get(self.sel[0]).filter(|e| !e.kind.is_anno()) else { return out };
        let faces = said("Measure walls from (Faces/Centres)") == "Faces";
        if e.kind.geo() == Geo::Hosted {
            let Some(h) = e.host.and_then(|h| self.doc.get(h)).filter(|h| h.pts.len() >= 2 && !e.pts.is_empty()) else { return out };
            let d = (h.pts[1] - h.pts[0]).norm();
            let side = d.perp() * (h.w * 0.5 + v.scale * MM * 6.0);
            let len = h.pts[0].dist(h.pts[1]);
            let (t0, t1) = (e.pts[0].x - e.w * 0.5, e.pts[0].x + e.w * 0.5);
            for (a, b) in [(0.0, t0), (t1, len)] {
                if b - a > 0.01 {
                    out.push((h.pts[0] + d * a + side, h.pts[0] + d * b + side, b - a));
                }
            }
            return out;
        }
        let c = self.loc_of(e);
        let (ways, own): (Vec<P2>, f64) = if e.kind.geo() == Geo::Line && e.pts.len() >= 2 {
            let n = (e.pts[1] - e.pts[0]).norm().perp();
            (vec![n, n * -1.0], if faces { e.w * 0.5 } else { 0.0 })
        } else {
            (vec![p2(1.0, 0.0), p2(0.0, 1.0)], 0.0)
        };
        for d in ways {
            let hit = self
                .doc
                .elems
                .iter()
                .filter(|w| w.level == e.level && w.id != e.id && matches!(w.kind, Kind::Wall | Kind::CurtainWall) && w.pts.len() >= 2)
                .filter_map(|w| {
                    let (_, t, u) = line_isect(c, c + d, w.pts[0], w.pts[1])?;
                    let across = d.cross((w.pts[1] - w.pts[0]).norm()).abs();
                    let t = if faces { t - w.w * 0.5 / across.max(0.2) } else { t };
                    (t > own + 0.02 && (-0.001..=1.001).contains(&u)).then_some(t)
                })
                .fold(f64::MAX, f64::min);
            if hit < 200.0 {
                out.push((c + d * own, c + d * hit, hit - own));
            }
        }
        out
    }

    pub fn canvas(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        if self.kit.tiles {
            self.tiles(root);
        }
        let v = self.av();
        if self.kit.wheel && v.kind != ViewKind::Schedule {
            self.wheel(ctx, &v);
        }
        let dark = dark_paper();
        // (a table is part of the window, not of the paper)
        let bg = if v.kind == ViewKind::Schedule { tint(0xFFFFFF, 0x333B48) } else if dark { DARK } else if v.kind == ViewKind::Sheet { tint(0xE1E1E1, 0xB4BAC2) } else { Color32::WHITE };
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(bg)).show(root, |ui| {
            if v.kind == ViewKind::Schedule {
                self.canvas_rect = ui.max_rect();
                self.hover_text.clear();
                self.schedule_table(ui, &v);
                return;
            }
            let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
            self.canvas_rect = rect;
            let hide = self.hides.get(&v.id).cloned().unwrap_or_default();
            // what a view shows is worked out again only when the project, the view or what is hidden changed
            let prims: std::rc::Rc<Vec<Prim>> = match &self.prim_cache {
                Some((d, cv, ch, p)) if *cv == v && *ch == hide && *d == self.doc => p.clone(),
                _ => {
                    let mut p = view_prims(&self.doc, &v, &hide);
                    if dark && (v.kind != ViewKind::ThreeD || v.style < 2) {
                        darken(&mut p);
                    }
                    let p = std::rc::Rc::new(p);
                    self.prim_stamp += 1;
                    self.prim_cache = Some((self.doc.clone(), v.clone(), hide.clone(), p.clone()));
                    p
                }
            };
            if !self.cams.contains_key(&v.id) {
                let mut fitted = fit_cam(&prims, rect);
                // `--zoom <times>` at the start: closer in than the whole drawing
                if let Some(z) = self.start_zoom.take() {
                    fitted.z *= z;
                }
                self.cams.insert(v.id, fitted);
            }
            let mut cam = self.cams[&v.id];

            // moving around
            let hover = resp.hover_pos();
            if let Some(hp) = hover {
                let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
                // about 25% per wheel notch (a notch scrolls 50 points)
                let factor = (zoom as f64) * (scroll as f64 * 0.0045 * self.kit.opts.wheel_speed.clamp(0.1, 5.0)).exp();
                if (factor - 1.0).abs() > 1e-6 {
                    let w = to_world(cam, rect, hp);
                    cam.z = (cam.z * factor).clamp(0.02, 20000.0);
                    let w2 = to_world(cam, rect, hp);
                    cam.c = cam.c + (w - w2);
                }
            }
            if resp.dragged_by(egui::PointerButton::Middle) {
                let d = resp.drag_delta();
                cam.c = cam.c + p2(-(d.x as f64) / cam.z, d.y as f64 / cam.z);
            }
            if v.kind == ViewKind::ThreeD && resp.dragged_by(egui::PointerButton::Secondary) {
                let d = resp.drag_delta();
                let eye = self.doc.view_mut(v.id).and_then(|x| x.kit.eye.as_mut());
                if let Some(e) = eye {
                    crate::look::turn(e, -d.x as f64 * 0.005, -d.y as f64 * 0.005);
                } else if let Some(x) = self.doc.view_mut(v.id) {
                    x.yaw -= d.x as f64 * 0.008;
                    x.pitch = (x.pitch + d.y as f64 * 0.008).clamp(0.05, 1.5);
                }
            }
            self.cams.insert(v.id, cam);

            // pointing
            let mods = ui.input(|i| i.modifiers);
            let fill_first = matches!(v.kind, ViewKind::ThreeD | ViewKind::Elevation | ViewKind::Section);
            let pos = hover.or_else(|| if resp.dragged() { ui.input(|i| i.pointer.interact_pos()) } else { None });
            let raw = pos.map(|h| to_world(cam, rect, h));
            let base = self.pts.last().copied();
            let (snapped, snap_name) = match raw {
                Some(r) if self.tool != Tool::Select => self.snap(r, base, &v, cam.z, &[]),
                Some(r) => (r, ""),
                None => (self.cursor, ""),
            };
            if raw.is_some() {
                self.cursor = snapped;
            }
            let picking = matches!(self.tool, Tool::More(t) if !matches!(t, crate::more::Extra::BeamSystem | crate::more::Extra::Callout | crate::more::Extra::NewElevation | crate::more::Extra::Travel | crate::more::Extra::AutoCeiling | crate::more::Extra::SpotCoord)) || matches!(self.tool, Tool::Select | Tool::Tag(_) | Tool::Offset | Tool::Trim | Tool::Split | Tool::Align | Tool::Match) || (matches!(self.tool, Tool::Move | Tool::Copy | Tool::Rotate | Tool::Mirror | Tool::Array) && self.sel.is_empty())
                || matches!(self.tool, Tool::Step(i) if self.step_picks(i));
            let hover_id = if picking && matches!(self.drag, Drag::None) && self.shot.is_none() { raw.and_then(|r| pick(&prims, r, 6.0 / cam.z, fill_first)).filter(|i| self.tool != Tool::Select || self.may_pick(*i)) } else { None };
            self.hover_text = hover_id.map(|i| self.describe(i)).unwrap_or_default();

            if let Some(p) = self.pending.take() {
                self.click(p, p, &prims, &v, cam, mods, fill_first);
            }
            if resp.clicked_by(egui::PointerButton::Primary) {
                if let Some(r) = raw {
                    self.click(snapped, r, &prims, &v, cam, mods, fill_first);
                }
            }
            if resp.double_clicked_by(egui::PointerButton::Primary) {
                if let Some(r) = raw {
                    self.dbl_click(r, &prims, &v, cam, fill_first);
                }
            }
            if self.tool == Tool::Select {
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    let origin = ui.input(|i| i.pointer.press_origin()).or(pos);
                    if let Some(o) = origin {
                        self.drag_start(o, &prims, &v, cam, rect, fill_first, mods);
                    }
                }
                if resp.dragged_by(egui::PointerButton::Primary) {
                    if let Some(r) = raw {
                        self.drag_move(r, &v, cam);
                    }
                }
                if resp.drag_stopped_by(egui::PointerButton::Primary) {
                    if let (Drag::Box(a), Some(b)) = (&self.drag, pos) {
                        let a = *a;
                        self.box_select(a, b, &prims, cam, rect, mods.command || mods.shift);
                    }
                    self.drag = Drag::None;
                }
            } else {
                self.drag = Drag::None;
            }
            resp.context_menu(|ui| {
                crate::ui::roomy(ui);
                self.canvas_menu(ui)
            });

            // painting
            let painter = ui.painter_at(rect);
            self.paint_prims(&painter, &prims, cam, rect, &v, hover_id, self.prim_stamp);
            self.paint_overlay(&painter, cam, rect, &v, snapped, snap_name, raw, pos);
            if prims.iter().all(|p| p.id == 0) && matches!(v.kind, ViewKind::Drafting | ViewKind::Legend) {
                painter.text(rect.center(), egui::Align2::CENTER_CENTER, "This drawing is empty. Use the Annotate tab to add lines, text and regions.", egui::FontId::proportional(13.0), Color32::from_rgb(140, 140, 140));
            }
        });
        if v.kind != ViewKind::Schedule {
            self.nav_bar(ctx, &v);
        }
    }

    /// The small bar at the upper right of the drawing, as in the original: the wheel of ways to
    /// look around, and zooming (a click fits the whole drawing; the arrow lists the others).
    fn nav_bar(&mut self, ctx: &egui::Context, v: &View) {
        let at = self.canvas_rect.right_top() + egui::vec2(-40.0, 10.0);
        let mut run: Option<&str> = None;
        let mut zoom: Option<f64> = None;
        egui::Area::new(egui::Id::new("nav_bar")).fixed_pos(at).order(egui::Order::Middle).show(ctx, |ui| {
            egui::Frame::NONE.fill(tint(0xFAFBFC, 0x3A4352)).stroke(Stroke::new(1.0, tint(0xB8C0CA, 0x5A6474))).corner_radius(4.0).inner_margin(egui::Margin::same(2)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let button = |ui: &mut egui::Ui, id: &str, tip: &str, on: bool| {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(26.0, 24.0), egui::Sense::click());
                    if on || resp.hovered() {
                        ui.painter().rect(r, 2.0, if on { crate::ui::selected() } else { crate::ui::hover() }, Stroke::NONE, egui::StrokeKind::Middle);
                    }
                    crate::icons::draw(ui.painter(), egui::Rect::from_center_size(r.center(), egui::vec2(17.0, 17.0)), id);
                    resp.on_hover_text(tip)
                };
                if button(ui, "nb_wheel", "Navigation wheel: drag its parts to zoom, pan and look around", self.kit.wheel).clicked() {
                    run = Some("nav_wheel");
                }
                if button(ui, "vb_zoom", "Zoom to fit (ZF)", false).clicked() {
                    run = Some("zoom_fit");
                }
                let r = ui.add_sized([26.0, 12.0], egui::Button::new(egui::RichText::new("⏷").size(9.0)).frame(false)).on_hover_text("More ways to zoom");
                let pid = ui.make_persistent_id("zoom list");
                if r.clicked() {
                    egui::Popup::toggle_id(ui.ctx(), pid);
                }
                crate::ui::popup_below(ui, pid, &r, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                    ui.set_min_width(150.0);
                    crate::ui::roomy(ui);
                    if ui.button("Zoom In (2x)").clicked() {
                        zoom = Some(2.0);
                    }
                    if ui.button("Zoom Out (2x)").clicked() {
                        zoom = Some(0.5);
                    }
                    if ui.button("Zoom to Fit").clicked() {
                        run = Some("zoom_fit");
                    }
                });
            });
        });
        if let (Some(f), Some(cam)) = (zoom, self.cams.get_mut(&v.id)) {
            // about the middle of the drawing, which stays where it is
            cam.z = (cam.z * f).clamp(0.02, 20000.0);
        }
        if let Some(id) = run {
            self.cmd(id, ctx);
        }
    }

    fn canvas_menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let has = !self.sel.is_empty();
        let item = |ui: &mut egui::Ui, s: &mut App, label: &str, id: &str, enabled: bool| {
            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                s.cmd(id, &ctx);
                ui.close();
            }
        };
        if ui.button("Cancel").clicked() {
            self.escape();
            ui.close();
        }
        ui.separator();
        item(ui, self, "Create Similar", "create_similar", has);
        item(ui, self, "Type Properties...", "type_props", has);
        ui.separator();
        item(ui, self, "Hide in View: Elements", "hide_elem", has);
        item(ui, self, "Hide in View: Category", "hide_cat", has);
        item(ui, self, "Isolate (temporary)", "isolate", has);
        item(ui, self, "Reset Temporary Hide/Isolate", "reset_hide", true);
        item(ui, self, "Unhide All in View", "unhide_all", true);
        ui.separator();
        if ui.add_enabled(has, egui::Button::new("Select All Instances in Project")).clicked() {
            if let Some(e) = self.sel.first().and_then(|i| self.doc.get(*i)).cloned() {
                self.sel = self.doc.elems.iter().filter(|x| x.kind == e.kind && x.ty == e.ty).map(|x| x.id).collect();
                self.status = format!("Selected {} of that type.", self.sel.len());
            }
            ui.close();
        }
        item(ui, self, "Copy", "copy_clip", has);
        item(ui, self, "Paste", "paste", !self.clip.is_empty());
        item(ui, self, "Delete", "delete", has);
        ui.separator();
        item(ui, self, "Zoom To Fit", "zoom_fit", true);
    }

    // ---------- snapping ----------
    fn len_step(&self, z: f64) -> f64 {
        let steps = &self.doc.snaps.len_steps;
        // the largest step that takes up less than 2 mm on the screen at this zoom (the rule
        // the original states in its Snaps window); the smallest when none is that small
        steps.iter().copied().find(|s| s * z < SNAP_STEP_PX).or_else(|| steps.last().copied()).unwrap_or(1.0)
    }
    fn ang_step(&self, radius_px: f64) -> f64 {
        let steps = &self.doc.snaps.ang_steps;
        steps.iter().copied().find(|s| s * radius_px < SNAP_STEP_PX).or_else(|| steps.last().copied()).unwrap_or(std::f64::consts::FRAC_PI_2)
    }
    fn snap_segs(&self, v: &View, skip: &[Id]) -> Vec<(P2, P2)> {
        let mut segs = vec![];
        let add_elem = |e: &Element, segs: &mut Vec<(P2, P2)>| match e.kind.geo() {
            Geo::Line if e.pts.len() >= 2 => segs.push((e.pts[0], e.pts[1])),
            Geo::Poly => {
                let n = e.pts.len();
                for i in 0..n {
                    segs.push((e.pts[i], e.pts[(i + 1) % n]));
                }
            }
            _ => {}
        };
        if v.kind.is_plan() {
            for e in self.doc.elems.iter().filter(|e| !e.kind.is_anno() && e.level == v.level && !skip.contains(&e.id)) {
                add_elem(e, &mut segs);
            }
            for g in self.doc.grids.iter().filter(|g| !skip.contains(&g.id)) {
                segs.extend(g.path().windows(2).map(|w| (w[0], w[1])));
            }
        }
        for e in self.doc.elems.iter().filter(|e| e.kind.is_anno() && e.view == Some(v.id) && !skip.contains(&e.id)) {
            add_elem(e, &mut segs);
        }
        if matches!(v.kind, ViewKind::Elevation | ViewKind::Section) {
            for l in &self.doc.levels {
                segs.push((p2(-1.0e4, l.elev), p2(1.0e4, l.elev)));
            }
        }
        segs
    }
    /// Where the pointer lands: object snaps first, then angle and length steps from the last point.
    pub fn snap(&self, raw: P2, base: Option<P2>, v: &View, z: f64, skip: &[Id]) -> (P2, &'static str) {
        let s = &self.doc.snaps;
        if !s.on {
            return (raw, "");
        }
        let tol = 9.0 / z;
        let mut segs: Vec<(P2, P2)> = self.snap_segs(v, skip).into_iter().filter(|(a, b)| seg_dist(raw, *a, *b) < tol * 4.0).collect();
        let mut best: Option<(f64, P2, &'static str)> = None;
        let mut consider = |p: P2, name: &'static str, bias: f64| {
            let d = p.dist(raw);
            if d < tol {
                let score = d + bias * tol;
                if best.map(|b| score < b.0).unwrap_or(true) {
                    best = Some((score, p, name));
                }
            }
        };
        for (a, b) in &segs {
            if s.endpoints {
                consider(*a, "Endpoint", 0.0);
                consider(*b, "Endpoint", 0.0);
            }
            if s.midpoints {
                consider(a.lerp(*b, 0.5), "Midpoint", 0.25);
            }
        }
        // a dimension can be taken from the faces of walls and the edges of their openings too
        let measuring = matches!(self.tool, Tool::Place(k) if k.geo() == Geo::Dim) || matches!(self.drag, Drag::Grip { id, .. } if self.doc.get(id).is_some_and(|e| e.kind.geo() == Geo::Dim));
        if measuring && s.nearest {
            segs.extend(self.doc.measure_lines(v).into_iter().filter(|(a, b)| seg_dist(raw, *a, *b) < tol * 4.0));
        }
        if s.intersections {
            for i in 0..segs.len() {
                for j in i + 1..segs.len() {
                    if let Some((x, t, u)) = line_isect(segs[i].0, segs[i].1, segs[j].0, segs[j].1) {
                        if (-1e-6..=1.0 + 1e-6).contains(&t) && (-1e-6..=1.0 + 1e-6).contains(&u) {
                            consider(x, "Intersection", 0.1);
                        }
                    }
                }
            }
        }
        if let Some(b) = best {
            return (b.1, b.2);
        }
        if s.nearest {
            let mut near: Option<(f64, P2)> = None;
            for (a, b) in &segs {
                let (q, _) = seg_closest(raw, *a, *b);
                let d = q.dist(raw);
                if d < tol * 0.7 && near.map(|n| d < n.0).unwrap_or(true) {
                    near = Some((d, q));
                }
            }
            if let Some(n) = near {
                return (n.1, "Nearest");
            }
        }
        if let Some(b) = base {
            let d = raw - b;
            let len = d.len();
            if len < 1e-9 {
                return (raw, "");
            }
            let rect = matches!(self.tool, Tool::Place(k) if k.geo() == Geo::Poly) && self.rect_mode;
            let step = self.len_step(z);
            if rect {
                if s.length {
                    return (b + p2((d.x / step).round() * step, (d.y / step).round() * step), "");
                }
                return (raw, "");
            }
            let mut ang = d.angle();
            if s.angle {
                let st = self.ang_step(len * z);
                ang = (ang / st).round() * st;
            }
            let mut l = len;
            if s.length {
                l = (len / step).round() * step;
            }
            return (b + p2(l, 0.0).rot(ang), "");
        }
        (raw, "")
    }
    fn host_at(&self, raw: P2, v: &View, z: f64, k: Kind) -> Option<(Id, f64, bool)> {
        let w = self.ty_of(k).and_then(|t| self.doc.find_type(k, &t).map(|t| t.w)).unwrap_or(mm(900.0));
        let mut best: Option<(f64, Id, f64, bool)> = None;
        for e in self.doc.elems.iter().filter(|e| e.kind == Kind::Wall && e.level == v.level && e.pts.len() >= 2) {
            let (a, b) = (e.pts[0], e.pts[1]);
            let len = a.dist(b);
            if len < 1e-6 {
                continue;
            }
            let (q, t) = seg_closest(raw, a, b);
            let d = q.dist(raw);
            if d < e.w * 0.5 + 12.0 / z && best.map(|x| d < x.0).unwrap_or(true) {
                let mut along = t * len;
                if self.doc.snaps.on && self.doc.snaps.length {
                    let st = self.len_step(z);
                    along = (along / st).round() * st;
                }
                if len > w {
                    along = along.clamp(w * 0.5, len - w * 0.5);
                }
                let side = (raw - a).dot((b - a).norm().perp()) < 0.0;
                best = Some((d, e.id, along, side));
            }
        }
        best.map(|b| (b.1, b.2, b.3))
    }
    fn room_at(&self, p: P2, level: Id) -> Option<Id> {
        self.doc.elems.iter().filter(|e| e.kind == Kind::Room && e.level == level).find(|e| self.doc.room_poly(e).map(|poly| pt_in_poly(p, &poly)).unwrap_or(false)).map(|e| e.id)
    }

    // ---------- clicks ----------
    #[allow(clippy::too_many_arguments)]
    pub fn click(&mut self, p: P2, raw: P2, prims: &[Prim], v: &View, cam: Cam, mods: egui::Modifiers, fill_first: bool) {
        let tol = 6.0 / cam.z;
        let u = self.doc.units;
        match self.tool {
            Tool::Select => {
                let hit = pick(prims, raw, tol, fill_first).filter(|i| self.may_pick(*i));
                if mods.command || mods.shift {
                    if let Some(h) = hit {
                        if self.sel.contains(&h) {
                            let out = self.doc.with_groups(&[h]);
                            self.sel.retain(|x| !out.contains(x));
                        } else {
                            self.sel.push(h);
                            self.grow_groups();
                        }
                    }
                } else {
                    self.sel = hit.into_iter().collect();
                    self.grow_groups();
                }
            }
            Tool::More(t) => self.more_click(t, p, raw, prims, v, cam, fill_first),
            Tool::Step(i) => self.step_click(i, p, raw, prims, v, cam, fill_first),
            Tool::Place(k) => self.place_click(k, p, raw, v, cam),
            Tool::Level => {
                if !matches!(v.kind, ViewKind::Elevation | ViewKind::Section) {
                    self.status = "Open an elevation or a section to add a level.".into();
                    return;
                }
                let y = self.level_y(raw.y, cam.z);
                if self.doc.levels.iter().any(|l| (l.elev - y).abs() < 1e-3) {
                    self.status = "There is already a level at that height.".into();
                    return;
                }
                self.push_undo();
                let name = self.next_level_name();
                let id = self.doc.add_level(&name, y, true);
                self.sel = vec![id];
                self.status = format!("Added {} at {} with a floor plan and a ceiling plan.", name, fmt_len(y, u));
            }
            Tool::Grid => {
                if !v.kind.is_plan() {
                    self.status = "Open a floor plan to draw grid lines.".into();
                    return;
                }
                self.pts.push(p);
                if self.pts.len() == 2 {
                    let (a, b) = (self.pts[0], self.pts[1]);
                    if a.dist(b) > 1e-3 {
                        self.push_undo();
                        let name = self.next_grid_name();
                        let id = self.doc.new_id();
                        self.doc.grids.push(Grid { id, name, file_id: 0, a, b, mid: None, words: vec![] });
                    }
                    self.pts.clear();
                }
            }
            Tool::Tag(filter) => {
                if matches!(v.kind, ViewKind::ThreeD | ViewKind::Schedule | ViewKind::Sheet) {
                    self.status = "Tags go on plans, elevations and sections.".into();
                    return;
                }
                let mut hit = pick(prims, raw, tol, false).filter(|i| self.doc.get(*i).map(|e| !e.kind.is_anno() && filter.map(|f| f == e.kind).unwrap_or(true)).unwrap_or(false));
                if hit.is_none() && v.kind.is_plan() && filter != Some(Kind::Door) {
                    hit = self.room_at(raw, v.level).filter(|_| filter.is_none() || filter == Some(Kind::Room));
                }
                if let (None, Some(k @ (Kind::Space | Kind::Area))) = (hit, filter) {
                    hit = self.doc.elems.iter().filter(|e| e.kind == k && e.level == v.level).find(|e| self.doc.room_poly(e).map(|p| pt_in_poly(raw, &p)).unwrap_or(false)).map(|e| e.id);
                }
                let Some(id) = hit else {
                    self.status = "Click an element to tag it.".into();
                    return;
                };
                let Some(e) = self.doc.get(id).cloned() else { return };
                self.push_undo();
                let pos = if e.kind == Kind::Room {
                    e.pts[0]
                } else if v.kind.is_plan() {
                    self.loc_of(&e)
                } else {
                    raw
                };
                self.add_tag(id, pos, v.id);
                self.status = format!("Tagged {}.", self.describe(id));
            }
            Tool::Move | Tool::Copy | Tool::Rotate | Tool::Mirror | Tool::Array => {
                if self.sel.is_empty() {
                    if let Some(h) = pick(prims, raw, tol, fill_first) {
                        self.sel = vec![h];
                        self.status = self.prompt();
                    }
                    return;
                }
                let ids = self.sel.clone();
                if !v.kind.is_plan() && ids.iter().any(|i| self.doc.get(*i).map(|e| !e.kind.is_anno()).unwrap_or(false)) {
                    self.status = "Use a floor plan to move, copy, rotate or mirror building elements.".into();
                    self.pts.clear();
                    return;
                }
                self.pts.push(p);
                if self.pts.len() < 2 {
                    return;
                }
                let (a, b) = (self.pts[0], self.pts[1]);
                self.push_undo();
                match self.tool {
                    Tool::Move => {
                        self.xform(&ids, Xf::Move(b - a), v, true);
                        self.set_tool(Tool::Select);
                        self.status = format!("Moved {}.", fmt_len(a.dist(b), u));
                    }
                    Tool::Copy => {
                        let new = self.duplicate(&ids);
                        self.xform(&new, Xf::Move(b - a), v, false);
                        if self.multiple {
                            self.pts.truncate(1);
                        } else {
                            self.sel = new;
                            self.set_tool(Tool::Select);
                        }
                        self.status = "Copied.".into();
                    }
                    Tool::Rotate => {
                        let c = self.sel_center();
                        let ang = (b - c).angle() - (a - c).angle();
                        self.xform(&ids, Xf::Rot(c, ang), v, false);
                        self.pts.clear();
                        self.status = format!("Rotated {:.2}°.", ang.to_degrees());
                    }
                    Tool::Mirror => {
                        if a.dist(b) > 1e-6 {
                            if self.keep_original {
                                let new = self.duplicate(&ids);
                                self.xform(&new, Xf::Mirror(a, b), v, false);
                                self.sel = new;
                            } else {
                                self.xform(&ids, Xf::Mirror(a, b), v, false);
                            }
                        }
                        self.pts.clear();
                        self.status = "Mirrored.".into();
                    }
                    _ => {
                        let mut all = ids.clone();
                        for i in 1..self.array_n {
                            let new = self.duplicate(&ids);
                            self.xform(&new, Xf::Move((b - a) * i as f64), v, false);
                            all.extend(new);
                        }
                        self.sel = all;
                        self.pts.clear();
                        self.status = format!("Made a row of {}.", self.array_n);
                    }
                }
            }
            Tool::Offset => {
                let Some(id) = pick(prims, raw, tol * 1.5, false) else { return };
                let Some(e) = self.doc.get(id).cloned() else { return };
                if e.kind.geo() != Geo::Line || e.pts.len() < 2 || (!e.kind.is_anno() && !v.kind.is_plan()) {
                    self.status = "Offset works on walls and lines in a plan.".into();
                    return;
                }
                let n = (e.pts[1] - e.pts[0]).norm().perp();
                let side = if (raw - e.pts[0]).dot(n) >= 0.0 { 1.0 } else { -1.0 };
                let d = n * (self.offset_dist * side);
                self.push_undo();
                if self.keep_original {
                    let new = self.duplicate(&[id]);
                    self.xform(&new, Xf::Move(d), v, false);
                    self.sel = new;
                } else {
                    self.xform(&[id], Xf::Move(d), v, false);
                }
                self.status = format!("Offset by {}.", fmt_len(self.offset_dist, u));
            }
            Tool::Trim => {
                let Some(id) = pick(prims, raw, tol * 1.5, false) else { return };
                let ok = self.doc.get(id).map(|e| e.kind.geo() == Geo::Line && e.pts.len() >= 2 && !matches!(e.kind, Kind::Stair | Kind::SectionMark)).unwrap_or(false);
                if !ok {
                    self.status = "Trim/Extend works on walls, beams, pipes and lines.".into();
                    return;
                }
                match self.pick1 {
                    None => {
                        self.pick1 = Some((id, raw));
                        self.sel = vec![id];
                        self.status = "Now click the second wall or line, on the part to keep.".into();
                    }
                    Some((id1, c1)) if id1 != id => {
                        let (Some(e1), Some(e2)) = (self.doc.get(id1).cloned(), self.doc.get(id).cloned()) else { return };
                        if let Some((x, _, _)) = line_isect(e1.pts[0], e1.pts[1], e2.pts[0], e2.pts[1]) {
                            self.push_undo();
                            for (eid, e, c) in [(id1, &e1, c1), (id, &e2, raw)] {
                                let dir = e.pts[1] - e.pts[0];
                                let l2 = dir.dot(dir).max(1e-12);
                                let tc = (c - e.pts[0]).dot(dir) / l2;
                                let tx = (x - e.pts[0]).dot(dir) / l2;
                                if let Some(m) = self.doc.get_mut(eid) {
                                    if tc < tx {
                                        m.pts[1] = x;
                                    } else {
                                        m.pts[0] = x;
                                    }
                                }
                                if tc >= tx {
                                    // doors and windows are measured from the start of the wall
                                    let shift = (x - e.pts[0]).dot(dir.norm());
                                    for h in self.doc.elems.iter_mut().filter(|h| h.host == Some(eid) && h.kind.geo() == Geo::Hosted) {
                                        if let Some(q) = h.pts.first_mut() {
                                            q.x -= shift;
                                        }
                                    }
                                }
                            }
                            self.status = "Made a corner.".into();
                        } else {
                            self.status = "Those two run the same way, so they never meet.".into();
                        }
                        self.pick1 = None;
                        self.sel.clear();
                    }
                    _ => {}
                }
            }
            Tool::Split => {
                let Some(id) = pick(prims, raw, tol * 1.5, false) else { return };
                let Some(e) = self.doc.get(id).cloned() else { return };
                if e.kind.geo() != Geo::Line || e.pts.len() < 2 || matches!(e.kind, Kind::Stair | Kind::Ramp | Kind::SectionMark) {
                    self.status = "Split works on walls, beams, pipes and lines.".into();
                    return;
                }
                let (a, b) = (e.pts[0], e.pts[1]);
                let (q, t) = seg_closest(p, a, b);
                if !(0.02..=0.98).contains(&t) {
                    self.status = "Click away from the ends.".into();
                    return;
                }
                self.push_undo();
                let new_id = self.doc.new_id();
                let mut e2 = e.clone();
                e2.id = new_id;
                e2.pts = vec![q, b];
                if let Some(m) = self.doc.get_mut(id) {
                    m.pts[1] = q;
                }
                let cut = a.dist(q);
                for h in self.doc.elems.iter_mut().filter(|h| h.host == Some(id) && h.kind.geo() == Geo::Hosted) {
                    if let Some(x) = h.pts.first_mut() {
                        if x.x > cut {
                            x.x -= cut;
                            h.host = Some(new_id);
                        }
                    }
                }
                self.doc.elems.push(e2);
                self.status = "Split in two.".into();
            }
            Tool::Align => match self.align_ref {
                None => {
                    if let Some((_, a, b)) = nearest_seg(prims, raw, tol * 1.5, None) {
                        self.align_ref = Some((a, b));
                        self.status = "Now click the edge that should move onto that line.".into();
                    }
                }
                Some((a, b)) => {
                    let Some(id) = pick(prims, raw, tol * 1.5, false) else { return };
                    let Some((_, c, d)) = nearest_seg(prims, raw, tol * 3.0, Some(id)) else { return };
                    if ((d - c).norm().cross((b - a).norm())).abs() > 0.02 {
                        self.status = "Pick an edge that runs the same way as the reference line.".into();
                        return;
                    }
                    let n = (b - a).norm().perp();
                    let dist = (a - c).dot(n);
                    self.push_undo();
                    self.xform(&[id], Xf::Move(n * dist), v, true);
                    self.align_ref = None;
                    self.status = format!("Aligned (moved {}).", fmt_len(dist.abs(), u));
                }
            },
            Tool::Measure => {
                self.pts.push(p);
                if self.pts.len() == 2 {
                    let (a, b) = (self.pts[0], self.pts[1]);
                    self.measured = Some((a, b));
                    self.status = format!("Distance: {}    (across {}, up {})", fmt_len(a.dist(b), u), fmt_len((b.x - a.x).abs(), u), fmt_len((b.y - a.y).abs(), u));
                    self.pts.clear();
                }
            }
            Tool::Match => {
                let Some(id) = pick(prims, raw, tol, fill_first) else { return };
                let Some(e) = self.doc.get(id).cloned() else { return };
                match self.match_src.clone() {
                    None => {
                        self.status = format!("Copying the type \"{}\". Click elements of the same category to change them.", e.ty);
                        self.match_src = Some((e.kind, e.ty));
                    }
                    Some((k, t)) => {
                        if k == e.kind {
                            self.push_undo();
                            self.doc.set_type(id, &t);
                        } else {
                            self.status = "That element is a different category.".into();
                        }
                    }
                }
            }
        }
    }

    fn level_y(&self, y: f64, z: f64) -> f64 {
        if self.doc.snaps.on && self.doc.snaps.length {
            let st = self.len_step(z);
            (y / st).round() * st
        } else {
            y
        }
    }

    fn place_click(&mut self, k: Kind, p: P2, raw: P2, v: &View, cam: Cam) {
        if k.is_anno() {
            if matches!(v.kind, ViewKind::ThreeD | ViewKind::Schedule) {
                self.status = "Notes and dimensions go on a plan, elevation, section, drafting view or sheet.".into();
                return;
            }
        } else if !v.kind.is_plan() {
            self.status = "Open a floor plan to place this.".into();
            return;
        }
        match k.geo() {
            Geo::Line => {
                self.pts.push(p);
                if self.pts.len() >= 2 {
                    let (a, b) = (self.pts[0], self.pts[1]);
                    let ok = a.dist(b) > 1e-4;
                    if ok {
                        self.push_undo();
                        self.add_line(k, a, b, v);
                    }
                    if self.chain && chainable(k) && ok {
                        self.pts = vec![b];
                    } else {
                        self.pts.clear();
                    }
                } else {
                    self.status = self.prompt();
                }
            }
            Geo::Poly => {
                if self.rect_mode {
                    self.pts.push(p);
                    if self.pts.len() == 2 {
                        let (a, b) = (self.pts[0], self.pts[1]);
                        self.pts = vec![a, p2(b.x, a.y), b, p2(a.x, b.y)];
                        self.finish_poly(k);
                    }
                } else if self.pts.len() >= 3 && p.dist(self.pts[0]) < 8.0 / cam.z {
                    self.finish_poly(k);
                } else if self.pts.last().map(|l| l.dist(p) > 1e-4).unwrap_or(true) {
                    self.pts.push(p);
                }
            }
            Geo::Point => {
                self.push_undo();
                let ty = self.ty_of(k);
                let mut e = self.doc.make(k, v.level, ty.as_deref());
                e.pts = vec![p];
                e.rot = self.place_rot.to_radians();
                if k.is_anno() {
                    e.view = Some(v.id);
                }
                let id = e.id;
                let text = e.text.clone();
                self.doc.elems.push(e);
                match k {
                    Kind::Room => {
                        if self.tag_on_place {
                            self.add_tag(id, p, v.id);
                        }
                        let enclosed = self.doc.get(id).map(|e| self.doc.room_poly(e).is_some()).unwrap_or(false);
                        self.status = if enclosed { "Room added. Double-click it to name it.".into() } else { "Room added, but it is not in a closed loop of walls.".into() };
                    }
                    Kind::Text | Kind::ModelText => {
                        self.text_buf = text;
                        self.dlg = Dlg::EditText(id);
                    }
                    _ => {}
                }
            }
            Geo::Hosted => {
                let Some((wall, t, side)) = self.host_at(raw, v, cam.z, k) else {
                    self.status = "Click on a wall.".into();
                    return;
                };
                self.push_undo();
                let ty = self.ty_of(k);
                let mut e = self.doc.make(k, v.level, ty.as_deref());
                e.host = Some(wall);
                e.pts = vec![p2(t, 0.0)];
                e.flip2 = side;
                let id = e.id;
                self.doc.elems.push(e);
                if self.tag_on_place {
                    if let Some(e2) = self.doc.get(id).cloned() {
                        let pos = self.loc_of(&e2);
                        self.add_tag(id, pos, v.id);
                    }
                }
            }
            Geo::Dim => {
                self.pts.push(p);
                let need = if k == Kind::AngDim { 4 } else { 3 };
                if self.pts.len() == need {
                    self.push_undo();
                    let mut e = self.doc.make(k, v.level, None);
                    e.view = Some(v.id);
                    e.pts = std::mem::take(&mut self.pts);
                    e.flip = self.linear_dim && k == Kind::Dim;
                    self.doc.elems.push(e);
                }
            }
            Geo::Tag => {}
        }
    }

    fn add_line(&mut self, k: Kind, a: P2, b: P2, v: &View) -> Id {
        let u = self.doc.units;
        let ty = self.ty_of(k);
        let mut e = self.doc.make(k, v.level, ty.as_deref());
        e.pts = vec![a, b];
        if k.is_anno() {
            e.view = Some(v.id);
        }
        if k == Kind::Wall && self.place_structural {
            e.structural = true;
        }
        let id = e.id;
        self.doc.elems.push(e);
        match k {
            Kind::SectionMark => {
                let n = self.doc.views.iter().filter(|x| x.kind == ViewKind::Section).count() + 1;
                let vid = self.doc.new_id();
                let scale = self.doc.default_scale();
                self.doc.views.push(View { id: vid, kind: ViewKind::Section, name: format!("Section {}", n), src: Some(id), scale, ..Default::default() });
                self.status = format!("Made Section {}. Double-click its line to open it.", n);
                self.pts.clear();
            }
            Kind::Ramp => {
                if let Some(e) = self.doc.get(id) {
                    let (z0, z1) = self.doc.z_range(e);
                    let len = a.dist(b);
                    if (z1 - z0) / len > RAMP_MAX_SLOPE + 1e-9 {
                        self.status = format!("This ramp is steeper than 1 : 12. To rise {} it needs to be at least {} long.", fmt_len(z1 - z0, u), fmt_len((z1 - z0) / RAMP_MAX_SLOPE, u));
                    } else if len > ramp_max_len(u) + 1e-9 {
                        self.status = format!("This ramp is longer than the maximum incline length of {}.", fmt_len(ramp_max_len(u), u));
                    }
                }
            }
            Kind::Stair => {
                if let Some(e) = self.doc.get(id) {
                    let c = self.doc.stair_calc(e);
                    self.status = format!("Stair: {} risers of {}, run {}.", c.n, fmt_len(c.riser, u), fmt_len(c.run, u));
                }
            }
            _ => {}
        }
        id
    }

    pub fn dbl_click(&mut self, raw: P2, prims: &[Prim], _v: &View, cam: Cam, fill_first: bool) {
        if let Tool::Place(k) = self.tool {
            if k.geo() == Geo::Poly && !self.rect_mode && self.pts.len() >= 3 {
                self.finish_poly(k);
            }
            return;
        }
        if self.tool == Tool::More(crate::more::Extra::BeamSystem) && !self.rect_mode && self.pts.len() >= 3 {
            self.finish_beams();
            return;
        }
        if let Tool::Step(i) = self.tool {
            self.step_enter(i);
            return;
        }
        if self.tool != Tool::Select {
            return;
        }
        let Some(id) = pick(prims, raw, 6.0 / cam.z, fill_first).filter(|i| self.may_pick(*i)) else { return };
        if self.doc.view(id).is_some() {
            self.open_view(id);
            return;
        }
        if let Some(e) = self.doc.get(id).cloned() {
            match e.kind {
                Kind::Text | Kind::ModelText | Kind::Room => {
                    self.text_buf = e.text.clone();
                    self.dlg = Dlg::EditText(id);
                }
                Kind::Dim | Kind::RadDim => {
                    self.sel = vec![id];
                    self.kit.dim = crate::follow::DimEdit { focus: true, ..Default::default() };
                    self.dlg = Dlg::DimValue(id);
                }
                Kind::SectionMark => {
                    if let Some(sv) = self.doc.views.iter().find(|x| x.src == Some(id)).map(|x| x.id) {
                        self.open_view(sv);
                    }
                }
                Kind::Tag => {
                    if let Some(h) = e.host.and_then(|h| self.doc.get(h)).cloned() {
                        if h.kind == Kind::Room {
                            self.text_buf = h.text.clone();
                            self.dlg = Dlg::EditText(h.id);
                        }
                    }
                }
                _ => {}
            }
            return;
        }
        let placed = self.doc.views.iter().flat_map(|x| x.placed.iter()).find(|p| p.id == id).map(|p| p.view);
        if let Some(pv) = placed {
            self.open_view(pv);
        }
    }

    // ---------- dragging ----------
    fn grips(&self, id: Id, v: &View) -> Vec<P2> {
        if let Some(e) = self.doc.get(id) {
            if !e.kind.is_anno() && !v.kind.is_plan() {
                return vec![];
            }
            return match e.kind.geo() {
                Geo::Line | Geo::Poly | Geo::Dim => e.pts.clone(),
                _ => vec![],
            };
        }
        if v.kind.is_plan() {
            if let Some(g) = self.doc.grids.iter().find(|g| g.id == id) {
                return [g.a, g.b].into_iter().chain(g.mid).collect();
            }
        }
        vec![]
    }
    #[allow(clippy::too_many_arguments)]
    fn drag_start(&mut self, o: Pos2, prims: &[Prim], v: &View, cam: Cam, rect: egui::Rect, fill_first: bool, mods: egui::Modifiers) {
        let w = to_world(cam, rect, o);
        if self.sel.len() == 1 || (self.all_grips && self.sel.len() <= GRIPS_MOST) {
            for id in self.sel.clone() {
                for (i, g) in self.grips(id, v).iter().enumerate() {
                    if to_screen(cam, rect, *g).distance(o) < 8.0 {
                        self.drag = Drag::Grip { id, idx: i, moved: false };
                        return;
                    }
                }
            }
        }
        if v.kind == ViewKind::ThreeD {
            self.drag = Drag::Box(o);
            return;
        }
        match pick(prims, w, 6.0 / cam.z, fill_first).filter(|i| self.may_pick(*i)) {
            Some(id) if self.doc.view(id).is_none() => {
                if !self.sel.contains(&id) {
                    if mods.command || mods.shift {
                        self.sel.push(id);
                    } else {
                        self.sel = vec![id];
                    }
                }
                self.drag = Drag::Move { start: w, applied: p2(0.0, 0.0), moved: false };
            }
            _ => self.drag = Drag::Box(o),
        }
    }
    fn drag_move(&mut self, raw: P2, v: &View, cam: Cam) {
        match self.drag {
            Drag::Move { start, applied, moved } => {
                let ids = self.sel.clone();
                let (target, _) = self.snap(raw, Some(start), v, cam.z, &ids);
                let total = target - start;
                if !moved && (raw - start).len() * cam.z < 4.0 {
                    return;
                }
                if !moved {
                    self.push_undo();
                }
                let d = total - applied;
                if d.len() > 1e-9 {
                    self.xform(&ids, Xf::Move(d), v, true);
                }
                self.drag = Drag::Move { start, applied: total, moved: true };
            }
            Drag::Grip { id, idx, moved } => {
                let base = self.doc.get(id).filter(|e| e.kind.geo() == Geo::Line && e.pts.len() == 2).map(|e| e.pts[1 - idx.min(1)]).or_else(|| self.doc.grids.iter().find(|g| g.id == id).map(|g| if idx == 0 { g.b } else { g.a }));
                let (target, _) = self.snap(raw, base, v, cam.z, &[id]);
                if !moved {
                    self.push_undo();
                }
                if let Some(e) = self.doc.get_mut(id) {
                    if e.pinned {
                        self.status = "Pinned elements stay where they are. Unpin first (UP).".into();
                    } else if let Some(q) = e.pts.get_mut(idx) {
                        *q = target;
                        self.doc.take_hold(id, idx);
                    }
                } else if let Some(g) = self.doc.grids.iter_mut().find(|g| g.id == id) {
                    match idx {
                        0 => g.a = target,
                        1 => g.b = target,
                        // (the point its arc passes through: on the straight line it is straight again)
                        _ => g.mid = Some(target).filter(|m| seg_dist(*m, g.a, g.b) > 1e-3),
                    }
                }
                self.drag = Drag::Grip { id, idx, moved: true };
            }
            _ => {}
        }
    }
    /// Whether the select tool may pick this: pinned things only while the status bar allows it.
    pub(crate) fn may_pick(&self, id: Id) -> bool {
        self.sel_pinned || !self.doc.get(id).is_some_and(|e| e.pinned)
    }
        fn box_select(&mut self, a: Pos2, b: Pos2, prims: &[Prim], cam: Cam, rect: egui::Rect, add: bool) {
        let r = egui::Rect::from_two_pos(a, b);
        if r.width() < 3.0 && r.height() < 3.0 {
            return;
        }
        let window = b.x >= a.x;
        let mut all: HashMap<Id, bool> = HashMap::new();
        let mut any: HashSet<Id> = HashSet::new();
        for p in prims {
            if p.id == 0 {
                continue;
            }
            let segs = shape_segs(&p.shape);
            if segs.is_empty() {
                continue;
            }
            let mut inside_all = true;
            let mut hit = false;
            for (s0, s1) in segs {
                let (q0, q1) = (to_screen(cam, rect, s0), to_screen(cam, rect, s1));
                if !(r.contains(q0) && r.contains(q1)) {
                    inside_all = false;
                }
                if !hit && seg_hits_rect(q0, q1, r) {
                    hit = true;
                }
            }
            let e = all.entry(p.id).or_insert(true);
            *e &= inside_all;
            if hit {
                any.insert(p.id);
            }
        }
        let mut ids: Vec<Id> = if window { all.into_iter().filter(|(_, v)| *v).map(|(k, _)| k).collect() } else { any.into_iter().collect() };
        ids.retain(|i| self.doc.view(*i).is_none() && self.may_pick(*i));
        ids.sort();
        if add {
            for i in ids {
                if !self.sel.contains(&i) {
                    self.sel.push(i);
                }
            }
        } else {
            self.sel = ids;
        }
        self.grow_groups();
        self.status = format!("{} selected.", self.sel.len());
    }

    // ---------- painting ----------
    #[allow(clippy::too_many_arguments)]
    fn paint_prims(&self, painter: &egui::Painter, prims: &[Prim], cam: Cam, rect: egui::Rect, v: &View, hover: Option<Id>, stamp: u64) {
        let px_per_mm = if matches!(v.kind, ViewKind::Sheet | ViewKind::Schedule) { MM * cam.z } else { MM * v.scale.max(1.0) * cam.z };
        let picked = |p: &Prim| (p.id != 0 && self.sel.contains(&p.id), p.id != 0 && hover == Some(p.id));
        if prims.len() <= 40_000 {
            for p in prims {
                let (sel, hov) = picked(p);
                self.paint_one(painter, p, cam, rect, px_per_mm, sel, hov);
            }
            return;
        }
        // A view with very many pieces: plain lines and outlines go into a few big meshes, in
        // their order, which paints many times faster than one shape each. The meshes are kept
        // from frame to frame: while nothing changes they are painted again as they are, and
        // while the drawing is only being moved they are moved along.
        let origin = to_screen(cam, rect, p2(0.0, 0.0));
        let mut kept = self.fast_paint.borrow_mut();
        let usable = kept.as_ref().map(|k| k.stamp == stamp && k.z == cam.z && k.rect == rect && k.thin == self.thin && k.px_per_mm == px_per_mm && (origin - k.built_at).length() < 250.0).unwrap_or(false);
        if !usable {
            // the old picture is let go before the new one is made
            *kept = None;
            // How small a piece may be and still be drawn: 1.2 pixels, or more when the view
            // would otherwise hold more corner points than is safe to ask memory for.
            let steps = [SPECK, 2.0, 3.0, 4.5, 7.0, 10.0, 15.0];
            let mut need = [0usize; 7];
            for p in prims.iter().filter(|p| !p.dash) {
                let corners = match &p.shape {
                    Shape::Line(..) => 4,
                    Shape::Poly(pts) if pts.len() >= 3 => pts.len() * (p.fill.is_some() as usize + 4 * (p.pen > 0) as usize),
                    _ => continue,
                };
                if let Some(size) = seen(&p.shape, cam, rect) {
                    for (k, s) in steps.iter().enumerate() {
                        if size >= *s {
                            need[k] += corners;
                        }
                    }
                }
            }
            let speck = steps.iter().zip(need.iter()).find(|(_, n)| **n <= MESH_BUDGET).map(|(s, _)| *s).unwrap_or(15.0);
            let mut ops = vec![];
            let mut mesh = egui::Mesh::default();
            for (i, p) in prims.iter().enumerate() {
                if !self.mesh_one(&mut mesh, p, cam, rect, px_per_mm, speck) {
                    if !mesh.is_empty() {
                        ops.push(FastOp::Mesh(std::mem::take(&mut mesh)));
                    }
                    ops.push(FastOp::Slow(i));
                }
            }
            if !mesh.is_empty() {
                ops.push(FastOp::Mesh(mesh));
            }
            *kept = Some(FastPaint { stamp, z: cam.z, rect, thin: self.thin, px_per_mm, built_at: origin, now_at: origin, ops });
        }
        let Some(k) = kept.as_mut() else { return };
        let shift = origin - k.now_at;
        if shift != egui::Vec2::ZERO {
            for op in &mut k.ops {
                if let FastOp::Mesh(m) = op {
                    m.translate(shift);
                }
            }
            k.now_at = origin;
        }
        for op in &k.ops {
            match op {
                FastOp::Mesh(m) => {
                    painter.add(egui::Shape::mesh(m.clone()));
                }
                FastOp::Slow(i) => self.paint_one(painter, &prims[*i], cam, rect, px_per_mm, false, false),
            }
        }
        // what is picked or under the pointer goes on top
        if !self.sel.is_empty() || hover.is_some() {
            for p in prims {
                let (sel, hov) = picked(p);
                if sel || hov {
                    self.paint_one(painter, p, cam, rect, px_per_mm, sel, hov);
                }
            }
        }
    }

    /// Adds a plain line or outline to the mesh of a view with very many pieces. False when
    /// the piece needs the careful way (text, circles, pictures, dashes).
    fn mesh_one(&self, mesh: &mut egui::Mesh, p: &Prim, cam: Cam, rect: egui::Rect, px_per_mm: f64, speck: f32) -> bool {
        if crate::pattern::too_fine(p, px_per_mm) {
            return true;
        }
        if p.dash || !matches!(p.shape, Shape::Line(..) | Shape::Poly(_)) {
            return false;
        }
        if seen(&p.shape, cam, rect).map(|size| size < speck).unwrap_or(true) {
            return true;
        }
        let s = |q: P2| to_screen(cam, rect, q);
        let col = Color32::from_rgb(p.color[0], p.color[1], p.color[2]);
        let width = if self.thin { 1.0 } else { ((pen_mm(p.pen.max(1)) * px_per_mm) as f32).clamp(0.7, 14.0) };
        let fill = p.fill.map(|f| Color32::from_rgba_unmultiplied(f[0], f[1], f[2], f[3]));
        let line = |m: &mut egui::Mesh, a: Pos2, b: Pos2| {
            let d = b - a;
            let len = d.length();
            if len < 1e-3 {
                return;
            }
            let n = egui::vec2(-d.y, d.x) * (width.max(1.0) * 0.5 / len);
            let k = m.vertices.len() as u32;
            for q in [a + n, b + n, b - n, a - n] {
                m.colored_vertex(q, col);
            }
            m.add_triangle(k, k + 1, k + 2);
            m.add_triangle(k, k + 2, k + 3);
        };
        match &p.shape {
            Shape::Line(a, b) => {
                line(mesh, s(*a), s(*b));
                true
            }
            Shape::Poly(pts) if pts.len() >= 3 && (p.pen > 0 || fill.is_some()) => {
                let wpts = ccw(pts.clone());
                let sp: Vec<Pos2> = wpts.iter().map(|q| s(*q)).collect();
                if let Some(fc) = fill {
                    let k = mesh.vertices.len() as u32;
                    for q in &sp {
                        mesh.colored_vertex(*q, fc);
                    }
                    if is_convex(&wpts) {
                        for i in 1..sp.len() as u32 - 1 {
                            mesh.add_triangle(k, k + i, k + i + 1);
                        }
                    } else {
                        for t in triangulate(&wpts) {
                            mesh.add_triangle(k + t[0] as u32, k + t[1] as u32, k + t[2] as u32);
                        }
                    }
                }
                if p.pen > 0 {
                    for i in 0..sp.len() {
                        line(mesh, sp[i], sp[(i + 1) % sp.len()]);
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// Paints one piece the careful way.
    #[allow(clippy::too_many_arguments)]
    fn paint_one(&self, painter: &egui::Painter, p: &Prim, cam: Cam, rect: egui::Rect, px_per_mm: f64, sel: bool, hov: bool) {
        if crate::pattern::too_fine(p, px_per_mm) {
            return;
        }
        let s = |q: P2| to_screen(cam, rect, q);
        let plain = matches!(p.shape, Shape::Line(..) | Shape::Poly(_) | Shape::Open(_));
        if seen(&p.shape, cam, rect).map(|size| size < SPECK && plain && !sel && !hov).unwrap_or(true) {
            return;
        }
        let col = if sel {
            sel_color()
        } else if hov {
            PRE
        } else {
            Color32::from_rgb(p.color[0], p.color[1], p.color[2])
        };
        let mut width = if self.thin { 1.0 } else { ((pen_mm(p.pen.max(1)) * px_per_mm) as f32).clamp(0.7, 14.0) };
        if sel || hov {
            width = width.max(1.6);
        }
        let stroke = Stroke::new(width, col);
        let fill = p.fill.map(|f| {
            if sel {
                Color32::from_rgba_unmultiplied(((f[0] as u16 + 150) / 2) as u8, ((f[1] as u16 + 200) / 2) as u8, ((f[2] as u16 + 250) / 2) as u8, f[3])
            } else {
                Color32::from_rgba_unmultiplied(f[0], f[1], f[2], f[3])
            }
        });
        match &p.shape {
            Shape::Line(a, b) => {
                if p.dash {
                    painter.extend(egui::Shape::dashed_line(&[s(*a), s(*b)], stroke, 7.0, 4.0));
                } else {
                    painter.line_segment([s(*a), s(*b)], stroke);
                }
            }
            Shape::Poly(pts) => {
                if pts.len() < 2 {
                    return;
                }
                let wpts = ccw(pts.clone());
                let sp: Vec<Pos2> = wpts.iter().map(|q| s(*q)).collect();
                let mut f = fill;
                if p.pen == 0 && f.is_none() {
                    if sel || hov {
                        f = Some(Color32::from_rgba_unmultiplied(60, 140, 230, 45));
                    } else {
                        return;
                    }
                }
                // (a slender piece would get long spikes at its sharp corners from a smooth rim)
                let sharp = (0..sp.len()).any(|i| {
                    let n = sp.len();
                    let (a, b) = ((sp[(i + n - 1) % n] - sp[i]).normalized(), (sp[(i + 1) % n] - sp[i]).normalized());
                    a.dot(b) > 0.85 || !a.x.is_finite() || a == egui::Vec2::ZERO || b == egui::Vec2::ZERO
                });
                if let Some(fc) = f {
                    if sharp && is_convex(&wpts) {
                        let mut mesh = egui::Mesh::default();
                        sp.iter().for_each(|q| mesh.colored_vertex(*q, fc));
                        (1..sp.len() as u32 - 1).for_each(|i| mesh.add_triangle(0, i, i + 1));
                        painter.add(egui::Shape::mesh(mesh));
                        if fc.a() == 255 {
                            (0..sp.len()).for_each(|i| drop(painter.line_segment([sp[i], sp[(i + 1) % sp.len()]], Stroke::new(1.0, fc))));
                        }
                    } else if is_convex(&wpts) {
                        // pieces of one face get a hairline in their own colour so no seams show
                        let seam = if p.pen == 0 && fc.a() == 255 { Stroke::new(1.0, fc) } else { Stroke::NONE };
                        painter.add(egui::Shape::convex_polygon(sp.clone(), fc, seam));
                    } else {
                        let mut mesh = egui::Mesh::default();
                        for q in &sp {
                            mesh.colored_vertex(*q, fc);
                        }
                        for t in triangulate(&wpts) {
                            mesh.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32);
                        }
                        painter.add(egui::Shape::mesh(mesh));
                    }
                }
                if p.pen > 0 || sel || hov {
                    if p.dash {
                        let mut c = sp.clone();
                        c.push(sp[0]);
                        painter.extend(egui::Shape::dashed_line(&c, stroke, 7.0, 4.0));
                    } else if sharp {
                        (0..sp.len()).for_each(|i| drop(painter.line_segment([sp[i], sp[(i + 1) % sp.len()]], stroke)));
                    } else {
                        painter.add(egui::Shape::closed_line(sp, stroke));
                    }
                }
            }
            Shape::Open(pts) => {
                let sp: Vec<Pos2> = pts.iter().map(|q| s(*q)).collect();
                if p.dash {
                    painter.extend(egui::Shape::dashed_line(&sp, stroke, 7.0, 4.0));
                } else {
                    painter.add(egui::Shape::line(sp, stroke));
                }
            }
            Shape::Circle(c, r) => {
                painter.circle(s(*c), (*r * cam.z) as f32, fill.unwrap_or(Color32::TRANSPARENT), stroke);
            }
            Shape::Tex { pts, uv, pic } => {
                // a material's picture is read the first time it is drawn, made small enough
                // to draw fast, and kept; where the file is not on this computer the colour
                // under it stays
                let have = self.pic_tex.borrow().contains_key(pic);
                if !have {
                    let made = self.doc.mat_pic_file(*pic).and_then(|f| image::open(f).ok()).map(|img| {
                        let img = if img.width().max(img.height()) > 512 { img.thumbnail(512, 512) } else { img };
                        let rgba = img.to_rgba8();
                        let ci = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
                        painter.ctx().load_texture(format!("material-{}", pic), ci, egui::TextureOptions::LINEAR_REPEAT)
                    });
                    self.pic_tex.borrow_mut().insert(*pic, made);
                }
                if let Some(Some(tex)) = self.pic_tex.borrow().get(pic) {
                    let mut mesh = egui::Mesh::with_texture(tex.id());
                    let light = Color32::from_rgb(p.color[0], p.color[1], p.color[2]);
                    // (the corners anticlockwise, each with its place on the picture)
                    let mut both: Vec<(P2, [f32; 2])> = pts.iter().copied().zip(uv.iter().copied()).collect();
                    if poly_area(pts) < 0.0 {
                        both.reverse();
                    }
                    let outline: Vec<P2> = both.iter().map(|b| b.0).collect();
                    for (q, t) in &both {
                        mesh.vertices.push(egui::epaint::Vertex { pos: s(*q), uv: egui::pos2(t[0], t[1]), color: light });
                    }
                    if is_convex(&outline) {
                        (1..outline.len() as u32 - 1).for_each(|i| mesh.add_triangle(0, i, i + 1));
                    } else {
                        triangulate(&outline).iter().for_each(|t| mesh.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32));
                    }
                    painter.add(egui::Shape::mesh(mesh));
                }
            }
            Shape::Image { p: q, w, h, rot, pic } => {
                // the picture's texture is made the first time it is drawn and kept
                let have = self.pic_tex.borrow().contains_key(pic);
                if !have {
                    let made = self.doc.pictures.iter().find(|x| x.id == *pic).and_then(|x| image::load_from_memory(&from_base64(&x.png)).ok()).map(|img| {
                        let rgba = img.to_rgba8();
                        let ci = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
                        painter.ctx().load_texture(format!("picture-{}", pic), ci, egui::TextureOptions::LINEAR)
                    });
                    self.pic_tex.borrow_mut().insert(*pic, made);
                }
                let d = p2(rot.cos(), rot.sin());
                let n = p2(-d.y, d.x);
                let (hw, hh) = (*w * 0.5, *h * 0.5);
                let corners = [s(*q - d * hw + n * hh), s(*q + d * hw + n * hh), s(*q + d * hw - n * hh), s(*q - d * hw - n * hh)];
                if let Some(Some(tex)) = self.pic_tex.borrow().get(pic) {
                    let mut mesh = egui::Mesh::with_texture(tex.id());
                    let uv = [egui::pos2(0.0, 0.0), egui::pos2(1.0, 0.0), egui::pos2(1.0, 1.0), egui::pos2(0.0, 1.0)];
                    for i in 0..4 {
                        mesh.vertices.push(egui::epaint::Vertex { pos: corners[i], uv: uv[i], color: Color32::WHITE });
                    }
                    mesh.add_triangle(0, 1, 2);
                    mesh.add_triangle(0, 2, 3);
                    painter.add(egui::Shape::mesh(mesh));
                } else {
                    painter.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(1.0, Color32::GRAY)));
                }
                if sel || hov {
                    painter.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(1.5, col)));
                }
            }
            Shape::Text { p: q, s: text, h, center, rot, align } => {
                let size = (*h * cam.z) as f32;
                if size < 2.5 {
                    return;
                }
                let galley = painter.layout_no_wrap(text.clone(), egui::FontId::proportional(size.min(400.0)), col);
                let a = -(*rot as f32);
                let gs = galley.size();
                let off = if *center { egui::vec2(-gs.x * 0.5, -gs.y * 0.5) } else { egui::vec2(-gs.x * 0.5 * (*align).min(2) as f32, 0.0) };
                let (sn, cs) = a.sin_cos();
                let off = egui::vec2(off.x * cs - off.y * sn, off.x * sn + off.y * cs);
                let mut ts = egui::epaint::TextShape::new(s(*q) + off, galley, col);
                ts.angle = a;
                painter.add(ts);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_overlay(&self, painter: &egui::Painter, cam: Cam, rect: egui::Rect, v: &View, cur: P2, snap_name: &str, raw: Option<P2>, pos: Option<Pos2>) {
        let s = |p: P2| to_screen(cam, rect, p);
        let u = self.doc.units;
        let st = Stroke::new(1.3, PRE);
        let font = egui::FontId::proportional(12.0);
        let outline = |pts: &[P2], closed: bool| {
            let q: Vec<Pos2> = pts.iter().map(|p| s(*p)).collect();
            painter.add(if closed { egui::Shape::closed_line(q, st) } else { egui::Shape::line(q, st) });
        };
        let label = |at: P2, text: String| {
            let pos = s(at) + egui::vec2(10.0, -10.0);
            let g = painter.layout_no_wrap(text, font.clone(), PRE);
            painter.rect_filled(egui::Rect::from_min_size(pos - egui::vec2(2.0, g.size().y + 1.0), g.size() + egui::vec2(4.0, 2.0)), 2.0, if dark_paper() { DARK } else { Color32::from_rgba_unmultiplied(255, 255, 255, 220) });
            painter.galley(pos - egui::vec2(0.0, g.size().y), g, PRE);
        };
        let rubber = |a: P2, with_angle: bool| {
            if a.dist(cur) > 1e-6 {
                painter.line_segment([s(a), s(cur)], st);
                let ang = (cur - a).angle().to_degrees().abs();
                label(a.lerp(cur, 0.5), if with_angle { format!("{}    {:.1}°", fmt_len(a.dist(cur), u), ang) } else { fmt_len(a.dist(cur), u) });
            }
        };
        match self.tool {
            Tool::Place(k) => {
                let ty = self.ty_of(k).and_then(|t| self.doc.find_type(k, &t).cloned());
                let (w, d) = ty.map(|t| (t.w, t.d)).unwrap_or((0.0, 0.0));
                match k.geo() {
                    Geo::Line => {
                        if let Some(a) = self.pts.first().copied() {
                            if w > 1e-6 && !k.is_anno() && a.dist(cur) > 1e-6 {
                                outline(&bar(a, cur, w), true);
                            }
                            rubber(a, true);
                        }
                    }
                    Geo::Poly => {
                        if self.rect_mode {
                            if let Some(a) = self.pts.first().copied() {
                                outline(&[a, p2(cur.x, a.y), cur, p2(a.x, cur.y)], true);
                                label(cur, format!("{} x {}", fmt_len((cur.x - a.x).abs(), u), fmt_len((cur.y - a.y).abs(), u)));
                            }
                        } else if let Some(last) = self.pts.last().copied() {
                            let mut q = self.pts.clone();
                            q.push(cur);
                            outline(&q, false);
                            painter.extend(egui::Shape::dashed_line(&[s(cur), s(self.pts[0])], Stroke::new(1.0, PRE), 5.0, 4.0));
                            label(last.lerp(cur, 0.5), fmt_len(last.dist(cur), u));
                        }
                    }
                    Geo::Point => {
                        if raw.is_some() && w > 1e-6 && !k.is_anno() {
                            outline(&rect_pts(cur, w, d.max(0.05), self.place_rot.to_radians()), true);
                        }
                    }
                    Geo::Hosted => {
                        if let Some((wall, t, _)) = raw.and_then(|r| self.host_at(r, v, cam.z, k)) {
                            if let Some(h) = self.doc.get(wall) {
                                let dir = (h.pts[1] - h.pts[0]).norm();
                                let c = h.pts[0] + dir * t;
                                outline(&bar(c - dir * (w * 0.5), c + dir * (w * 0.5), h.w), true);
                                let len = h.pts[0].dist(h.pts[1]);
                                label(c, format!("{}  |  {}", fmt_len((t - w * 0.5).max(0.0), u), fmt_len((len - t - w * 0.5).max(0.0), u)));
                            }
                        }
                    }
                    Geo::Dim => {
                        if !self.pts.is_empty() {
                            let mut q = self.pts.clone();
                            q.push(cur);
                            outline(&q, false);
                        }
                    }
                    Geo::Tag => {}
                }
            }
            Tool::Grid | Tool::Move | Tool::Copy | Tool::Mirror | Tool::Array | Tool::Measure => {
                if let Some(a) = self.pts.first().copied() {
                    rubber(a, true);
                }
            }
            Tool::More(t) if !self.pts.is_empty() => {
                use crate::more::Extra;
                let a = self.pts[0];
                if t == Extra::Callout || (t == Extra::BeamSystem && self.rect_mode) {
                    painter.add(egui::Shape::closed_line(vec![s(a), s(p2(cur.x, a.y)), s(cur), s(p2(a.x, cur.y))], st));
                } else if t == Extra::BeamSystem {
                    let mut q: Vec<Pos2> = self.pts.iter().map(|p| s(*p)).collect();
                    q.push(s(cur));
                    painter.add(egui::Shape::line(q, st));
                } else {
                    for p in &self.pts[1..] {
                        painter.line_segment([s(a), s(*p)], Stroke::new(1.0, PRE));
                    }
                    rubber(a, true);
                }
            }
            Tool::Step(i) => {
                if let Some(a) = self.pts.first().copied() {
                    if self.step_is_outline(i) == Some(true) {
                        outline(&[a, p2(cur.x, a.y), cur, p2(a.x, cur.y)], true);
                        label(cur, format!("{} x {}", fmt_len((cur.x - a.x).abs(), u), fmt_len((cur.y - a.y).abs(), u)));
                    } else {
                        outline(&self.pts, false);
                        rubber(self.pts[self.pts.len() - 1], true);
                    }
                }
                // what was picked so far
                for at in &self.step.got.at {
                    painter.circle_stroke(s(*at), 5.0, st);
                }
            }
            Tool::Rotate => {
                if let Some(a) = self.pts.first().copied() {
                    let c = self.sel_center();
                    painter.line_segment([s(c), s(a)], Stroke::new(1.0, PRE));
                    painter.line_segment([s(c), s(cur)], st);
                    label(cur, format!("{:.1}°", ((cur - c).angle() - (a - c).angle()).to_degrees()));
                } else if !self.sel.is_empty() {
                    painter.circle_filled(s(self.sel_center()), 4.0, PRE);
                }
            }
            Tool::Level => {
                if matches!(v.kind, ViewKind::Elevation | ViewKind::Section) {
                    if let Some(r) = raw {
                        let y = self.level_y(r.y, cam.z);
                        let sy = s(p2(0.0, y)).y;
                        painter.extend(egui::Shape::dashed_line(&[egui::pos2(rect.left(), sy), egui::pos2(rect.right(), sy)], st, 8.0, 5.0));
                        label(p2(r.x, y), fmt_len(y, u));
                    }
                }
            }
            _ => {}
        }
        if let Some((a, b)) = self.measured {
            painter.line_segment([s(a), s(b)], Stroke::new(1.3, SNAP));
            label(a.lerp(b, 0.5), fmt_len(a.dist(b), u));
        }
        if let Some((a, b)) = self.align_ref {
            let d = (b - a).norm() * (4000.0 / cam.z);
            painter.extend(egui::Shape::dashed_line(&[s(a - d), s(b + d)], Stroke::new(1.5, PRE), 8.0, 5.0));
        }
        for (a, b, d) in self.near_dims(v) {
            let blue = if dark_paper() { Color32::from_rgb(92, 178, 255) } else { Color32::from_rgb(0, 110, 220) };
            let k = Stroke::new(1.0, blue);
            painter.line_segment([s(a), s(b)], k);
            let n = (s(b) - s(a)).normalized().rot90() * 5.0;
            for q in [s(a), s(b)] {
                painter.line_segment([q - n, q + n], k);
            }
            let size = self.doc.setting_num("Temporary Dimensions", "Text size (points)", 1, 12.0).clamp(6.0, 40.0) as f32;
            let g = painter.layout_no_wrap(fmt_len(d, u), egui::FontId::proportional(size), blue);
            let at = s(a.lerp(b, 0.5)) - g.size() * 0.5;
            painter.rect_filled(egui::Rect::from_min_size(at, g.size()).expand(1.0), 0.0, if dark_paper() { DARK } else { Color32::WHITE });
            painter.galley(at, g, blue);
        }
        // grips on a single selected element
        // (or on all of them, with Activate Controls)
        if self.tool == Tool::Select && self.all_grips && self.sel.len() > 1 && self.sel.len() <= GRIPS_MOST {
            for id in &self.sel {
                for g in self.grips(*id, v) {
                    painter.circle(s(g), 4.0, Color32::WHITE, Stroke::new(1.6, sel_color()));
                }
            }
        }
        if self.tool == Tool::Select && self.sel.len() == 1 {
            for g in self.grips(self.sel[0], v) {
                painter.circle(s(g), 4.0, Color32::WHITE, Stroke::new(1.6, sel_color()));
            }
            // a locked dimension shows a padlock while it is chosen
            if let Some(e) = self.doc.get(self.sel[0]).filter(|e| !e.prop(crate::tie::LOCK).is_empty() && e.pts.len() > 2) {
                let at = s(e.pts[2]) + egui::vec2(0.0, 18.0);
                let k = Stroke::new(1.6, sel_color());
                let arc: Vec<Pos2> = (0..=12).map(|i| (i as f32 / 12.0 * std::f32::consts::PI).sin_cos()).map(|(y, x)| at + egui::vec2(x * 4.0, -4.0 - y * 5.0)).collect();
                painter.add(egui::Shape::line(arc, k));
                painter.rect_filled(egui::Rect::from_center_size(at + egui::vec2(0.0, 1.0), egui::vec2(13.0, 10.0)), 1.5, sel_color());
            }
        }
        // selection box
        if let (Drag::Box(a), Some(b)) = (&self.drag, pos) {
            let r = egui::Rect::from_two_pos(*a, b);
            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(0, 96, 191, 22));
            if b.x >= a.x {
                painter.rect_stroke(r, 0.0, Stroke::new(1.0, sel_color()), egui::StrokeKind::Middle);
            } else {
                let c = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
                painter.extend(egui::Shape::dashed_line(&c, Stroke::new(1.0, sel_color()), 6.0, 4.0));
            }
        }
        // snap marker
        if !snap_name.is_empty() && raw.is_some() {
            let c = s(cur);
            match snap_name {
                "Endpoint" => {
                    painter.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(9.0, 9.0)), 0.0, Stroke::new(1.6, SNAP), egui::StrokeKind::Middle);
                }
                "Midpoint" => {
                    painter.add(egui::Shape::closed_line(vec![c + egui::vec2(0.0, -6.0), c + egui::vec2(6.0, 5.0), c + egui::vec2(-6.0, 5.0)], Stroke::new(1.6, SNAP)));
                }
                "Intersection" => {
                    painter.line_segment([c + egui::vec2(-5.0, -5.0), c + egui::vec2(5.0, 5.0)], Stroke::new(1.6, SNAP));
                    painter.line_segment([c + egui::vec2(-5.0, 5.0), c + egui::vec2(5.0, -5.0)], Stroke::new(1.6, SNAP));
                }
                _ => {
                    painter.line_segment([c + egui::vec2(-6.0, 0.0), c + egui::vec2(6.0, 0.0)], Stroke::new(1.6, SNAP));
                    painter.line_segment([c + egui::vec2(0.0, -6.0), c + egui::vec2(0.0, 6.0)], Stroke::new(1.6, SNAP));
                }
            }
            painter.text(c + egui::vec2(10.0, 12.0), egui::Align2::LEFT_TOP, snap_name, egui::FontId::proportional(11.0), SNAP);
        }
        if !self.typed.is_empty() {
            if let Some(pp) = pos {
                painter.text(pp + egui::vec2(14.0, 18.0), egui::Align2::LEFT_TOP, format!("{}_", self.typed), egui::FontId::proportional(13.0), sel_color());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Activate Controls: with several walls selected, a grip of the second one can be dragged.
    #[test]
    fn activate_controls_lets_any_selected_grip_be_dragged() {
        let mut app = App::with(Doc::sample(), None);
        let plan = app.doc.views.iter().find(|v| v.kind.is_plan()).unwrap().id;
        app.open_view(plan);
        let v = app.av();
        let walls: Vec<Id> = app.doc.elems.iter().filter(|e| e.kind == Kind::Wall && e.level == v.level).map(|e| e.id).take(2).collect();
        assert_eq!(walls.len(), 2);
        let prims = view_prims(&app.doc.clone(), &v, &Hide::default());
        let (cam, rect) = (Cam { c: p2(0.0, 0.0), z: 20.0 }, egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 900.0)));
        let g = app.grips(walls[1], &v)[0];
        let at = to_screen(cam, rect, g);
        for (on, grip) in [(false, false), (true, true)] {
            app.sel = walls.clone();
            app.all_grips = on;
            app.drag = Drag::None;
            app.drag_start(at, &prims, &v, cam, rect, false, egui::Modifiers::default());
            // (at a corner two walls share, either one's grip answers)
            assert_eq!(matches!(app.drag, Drag::Grip { id, .. } if walls.contains(&id)), grip, "controls on: {on}");
        }
    }
}
