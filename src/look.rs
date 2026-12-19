//! Looking at the building and at what the sun and the wind do to it: cameras, walkthroughs,
//! rendered pictures, sun hours, daylight, wind, felt temperature, and ways on foot.

use crate::app::*;
use crate::geom::*;
use crate::kit::*;
use crate::model::*;
use crate::render::*;
use crate::steps::{Got, Out};
use crate::units::*;
use eframe::egui;
use std::f64::consts::{PI, TAU};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3, k: f64) -> V3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-12);
    [a[0] / l, a[1] / l, a[2] / l]
}
fn dist3(a: V3, b: V3) -> f64 {
    dot(sub(a, b), sub(a, b)).sqrt()
}

// ---------- the sun ----------

/// Height above the horizon and direction (with the clock from true north) of the sun, in
/// radians: the usual formulas for declination and the equation of time.
pub fn sun_at(p: &Place, hour: f64) -> (f64, f64) {
    let days = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let n = days[(p.month.clamp(1, 12) - 1) as usize] as f64 + p.day as f64;
    let decl = 23.45f64.to_radians() * (TAU * (284.0 + n) / 365.0).sin();
    let b = TAU * (n - 81.0) / 364.0;
    let eot = 9.87 * (2.0 * b).sin() - 7.53 * b.cos() - 1.5 * b.sin();
    let solar = hour + (4.0 * (p.lon - 15.0 * p.zone) + eot) / 60.0;
    let h = (solar - 12.0) * 15f64.to_radians();
    let lat = p.lat.to_radians();
    let alt = (lat.sin() * decl.sin() + lat.cos() * decl.cos() * h.cos()).clamp(-1.0, 1.0).asin();
    let az = h.sin().atan2(h.cos() * lat.sin() - decl.tan() * lat.cos()) + PI;
    (alt, az.rem_euclid(TAU))
}
/// The direction toward the sun in the project's own axes.
pub fn sun_dir(p: &Place, hour: f64) -> V3 {
    let (alt, az) = sun_at(p, hour);
    let d = p2(0.0, 1.0).rot(p.north - az) * alt.cos();
    [d.x, d.y, alt.sin()]
}

// ---------- cameras ----------

/// Where a camera is and what it looks at; a walkthrough's camera moves along its path at an
/// even pace and looks ahead.
pub fn eye_at(e: &Eye) -> (V3, V3) {
    if e.path.len() < 2 {
        return (e.pos, e.target);
    }
    let long: f64 = e.path.windows(2).map(|w| dist3(w[0], w[1])).sum();
    let at = |mut s: f64| -> V3 {
        for w in e.path.windows(2) {
            let l = dist3(w[0], w[1]);
            if s <= l {
                return add(w[0], sub(w[1], w[0]), if l > 1e-9 { s / l } else { 0.0 });
            }
            s -= l;
        }
        let n = e.path.len();
        add(e.path[n - 1], unit(sub(e.path[n - 1], e.path[n - 2])), s)
    };
    let s = long * e.frame.min(e.frames.max(2) - 1) as f64 / (e.frames.max(2) - 1) as f64;
    // (looking some way ahead rounds the corners off)
    (at(s), at(s + 8.0))
}
pub fn eye_basis(pos: V3, target: V3) -> (V3, V3, V3) {
    let f = unit(sub(target, pos));
    let mut r = cross(f, [0.0, 0.0, 1.0]);
    if dot(r, r) < 1e-9 {
        r = [1.0, 0.0, 0.0];
    }
    let r = unit(r);
    (r, cross(r, f), f)
}
/// Turns a camera on the spot (radians).
pub fn turn(e: &mut Eye, left: f64, up: f64) {
    let d = sub(e.target, e.pos);
    let long = dot(d, d).sqrt();
    let a = d[1].atan2(d[0]) + left;
    let t = ((d[2] / long.max(1e-9)).clamp(-1.0, 1.0).asin() + up).clamp(-1.4, 1.4);
    e.target = add(e.pos, [a.cos() * t.cos(), a.sin() * t.cos(), t.sin()], long);
}
/// Steps forward (or back) and sideways.
pub fn walk(e: &mut Eye, ahead: f64, right: f64, up: f64) {
    let (r, _, f) = eye_basis(e.pos, e.target);
    let level = p2(f[0], f[1]).norm();
    let m = [level.x * ahead + r[0] * right, level.y * ahead + r[1] * right, up];
    e.pos = add(e.pos, m, 1.0);
    e.target = add(e.target, m, 1.0);
}

/// The picture a camera sees, as lines and filled faces, inside a frame of 4 by 3.
pub fn camera(c: &mut Ctx, hide: &Hide) {
    const NEAR: f64 = 0.15;
    let (doc, v) = (c.doc, c.v);
    let Some(eye) = v.kit.eye.as_ref() else { return };
    let (pos, target) = eye_at(eye);
    let (r, u, f) = eye_basis(pos, target);
    let (w, h) = (75.0 * c.pm, 56.25 * c.pm);
    let k = w / (eye.fov.clamp(10.0, 140.0).to_radians() * 0.5).tan();
    let see = |p: V3| -> V3 {
        let d = sub(p, pos);
        [dot(d, r), dot(d, u), dot(d, f)]
    };
    let flat = |q: V3| p2(q[0] / q[2] * k, q[1] / q[2] * k);
    let light = unit([r[0] * -0.45 + u[0] * 0.75 - f[0] * 0.5, r[1] * -0.45 + u[1] * 0.75 - f[1] * 0.5, r[2] * -0.45 + u[2] * 0.75 - f[2] * 0.5]);
    let mut items: Vec<(f64, Vec<V3>, Vec<Prim>)> = vec![];
    for e in doc.elems.iter().filter(|e| !e.kind.is_anno() && visible(v, hide, e)) {
        for fc in elem_geometry(doc, e).1 {
            let n = fc.normal();
            if v.style != 0 && fc.alpha == 255 && dot(n, sub(fc.centroid(), pos)) > -1e-6 {
                continue;
            }
            // wholly behind the camera
            if fc.pts.iter().all(|p| see(*p)[2] < NEAR) {
                continue;
            }
            let shade = 0.62 + 0.38 * dot(n, light).max(0.0);
            let fill = match v.style {
                0 => None,
                1 => Some([255, 255, 255, fc.alpha]),
                2 | 4 => Some([(fc.color[0] as f64 * shade) as u8, (fc.color[1] as f64 * shade) as u8, (fc.color[2] as f64 * shade) as u8, fc.alpha]),
                _ => Some([fc.color[0], fc.color[1], fc.color[2], fc.alpha]),
            };
            for (piece, edges) in split_quad(&fc.pts, fc.edges.as_ref()) {
                let q: Vec<V3> = piece.iter().map(|p| see(*p)).collect();
                // cut away what lies behind the camera
                let mut front: Vec<V3> = vec![];
                for i in 0..q.len() {
                    let (a, b) = (q[i], q[(i + 1) % q.len()]);
                    if a[2] >= NEAR {
                        front.push(a);
                    }
                    if (a[2] >= NEAR) != (b[2] >= NEAR) {
                        front.push(add(a, sub(b, a), (NEAR - a[2]) / (b[2] - a[2])));
                    }
                }
                if front.len() < 3 {
                    continue;
                }
                let far = q.iter().map(|p| dot(*p, *p).sqrt()).sum::<f64>() / q.len() as f64;
                let mut prims = vec![Prim { id: fc.id, shape: Shape::Poly(front.iter().map(|p| flat(*p)).collect()), pen: 0, color: [40; 3], fill, dash: false }];
                for (a, b) in edges {
                    let (mut a, mut b) = (see(a), see(b));
                    if a[2] < NEAR && b[2] < NEAR {
                        continue;
                    }
                    if a[2] < NEAR {
                        a = add(a, sub(b, a), (NEAR - a[2]) / (b[2] - a[2]));
                    } else if b[2] < NEAR {
                        b = add(b, sub(a, b), (NEAR - b[2]) / (a[2] - b[2]));
                    }
                    prims.push(Prim { id: fc.id, shape: Shape::Line(flat(a), flat(b)), pen: 1, color: [40; 3], fill: None, dash: e.demolished });
                }
                // (seen through the eye, straight stays straight and flat stays flat: in these
                // numbers the piece lies as if looked at from far away)
                let even = front.iter().map(|q| [q[0] / q[2] * 100.0, q[1] / q[2] * 100.0, -100.0 / q[2]]).collect();
                items.push((far, even, prims));
            }
        }
    }
    let all: Vec<Prim> = if items.len() > crate::render::EXACT_MOST {
        items.sort_by(|a, b| b.0.total_cmp(&a.0));
        items.into_iter().flat_map(|x| x.2).collect()
    } else {
        let order = crate::render::back_to_front(&items.iter().map(|x| x.1.as_slice()).collect::<Vec<_>>(), [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        order.into_iter().flat_map(|i| std::mem::take(&mut items[i].2)).collect()
    };
    c.out.extend(clip_prims(all, p2(-w, -h), p2(w, h)));
    c.push(0, Shape::Poly(vec![p2(-w, -h), p2(w, -h), p2(w, h), p2(-w, h)]), 3, BLACK, None, false);
}

/// The step that places a camera: where the eye stands, then what it looks at.
pub fn place_camera(a: &mut App, g: &Got) -> Out {
    let up = a.doc.elev(g.view.level) + a.num("Eye height");
    let (p, q) = (g.pts[0], g.pts[1]);
    if p.dist(q) < 0.1 {
        return Err("Click two points further apart.".into());
    }
    let n = 1 + a.doc.views.iter().filter(|v| v.kit.eye.as_ref().map(|e| e.path.is_empty()).unwrap_or(false)).count();
    let id = a.doc.new_id();
    let eye = Eye { pos: [p.x, p.y, up], target: [q.x, q.y, up], fov: a.num("Field of view (°)").clamp(10.0, 140.0), path: vec![], frame: 0, frames: 0 };
    a.doc.views.push(View { id, kind: ViewKind::ThreeD, name: format!("3D View {}", n), scale: a.doc.default_scale(), style: 2, level: g.view.level, kit: ViewKit { eye: Some(eye), ..Default::default() }, ..Default::default() });
    a.set_tool(Tool::Select);
    a.open_view(id);
    Ok("Drag with the right mouse button to look around. Camera on the View tab has the settings.".into())
}
pub fn place_walk(a: &mut App, g: &Got) -> Out {
    let up = a.doc.elev(g.view.level) + a.num("Eye height");
    let n = 1 + a.doc.views.iter().filter(|v| v.kit.eye.as_ref().map(|e| !e.path.is_empty()).unwrap_or(false)).count();
    let path: Vec<V3> = g.pts.iter().map(|p| [p.x, p.y, up]).collect();
    let id = a.doc.new_id();
    let eye = Eye { pos: path[0], target: path[1], fov: 70.0, path, frame: 0, frames: (a.num("Frames") as usize).clamp(2, 3000) };
    a.doc.views.push(View { id, kind: ViewKind::ThreeD, name: format!("Walkthrough {}", n), scale: a.doc.default_scale(), style: 2, level: g.view.level, kit: ViewKit { eye: Some(eye), ..Default::default() }, ..Default::default() });
    a.set_tool(Tool::Select);
    a.open_view(id);
    a.dlg = Dlg::Kit("Walkthrough");
    Ok("Walkthrough made. Play it, or save it as a film.".into())
}

// ---------- tracing rays ----------

#[derive(Clone)]
struct Tri {
    a: [f32; 3],
    e1: [f32; 3],
    e2: [f32; 3],
    n: [f32; 3],
    col: [f32; 3],
    glass: bool,
}
#[derive(Clone, Default)]
struct Node {
    lo: [f32; 3],
    hi: [f32; 3],
    /// for a leaf: where its triangles start and how many; else the second child and 0
    at: u32,
    n: u32,
}
/// The model ready for tracing: triangles in a tree of boxes.
pub struct Scene {
    tris: Vec<Tri>,
    nodes: Vec<Node>,
    floor: Option<f32>,
}
fn f3(a: V3) -> [f32; 3] {
    [a[0] as f32, a[1] as f32, a[2] as f32]
}
fn dotf(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn crossf(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn subf(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn addf(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
fn unitf(a: [f32; 3]) -> [f32; 3] {
    let l = dotf(a, a).sqrt().max(1e-12);
    [a[0] / l, a[1] / l, a[2] / l]
}
impl Scene {
    /// Everything a view shows. `ground`: an endless plane at the lowest level where the
    /// project has no ground of its own.
    pub fn of(doc: &Doc, v: &View, ground: bool) -> Scene {
        let ready = crate::views::prepared(doc, v);
        let v = ready.as_ref().unwrap_or(v);
        let hide = Hide::default();
        let mut tris = vec![];
        for e in doc.elems.iter().filter(|e| !e.kind.is_anno() && visible(v, &hide, e)) {
            for f in elem_geometry(doc, e).1 {
                let n = f3(f.normal());
                let col = f.color.map(|x| (x as f32 / 255.0).powf(2.2));
                for t in crate::files_out::triangles(&f.pts) {
                    let a = f3(t[0]);
                    tris.push(Tri { a, e1: subf(f3(t[1]), a), e2: subf(f3(t[2]), a), n, col, glass: f.alpha < 200 });
                }
            }
        }
        let has = doc.elems.iter().any(|e| e.kind == Kind::Topo && visible(v, &hide, e));
        let low = doc.levels.iter().map(|l| l.elev).filter(|z| *z >= -0.5).fold(f64::MAX, f64::min);
        let mut s = Scene { tris, nodes: vec![], floor: (ground && !has && low < 1e9).then_some(low as f32 - 0.05) };
        if !s.tris.is_empty() {
            let n = s.tris.len();
            s.grow(0, n, 0);
        }
        s
    }
    fn grow(&mut self, from: usize, to: usize, depth: usize) {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for t in &self.tris[from..to] {
            for p in [t.a, addf(t.a, t.e1, 1.0), addf(t.a, t.e2, 1.0)] {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
        let me = self.nodes.len();
        self.nodes.push(Node { lo, hi, at: from as u32, n: (to - from) as u32 });
        if to - from <= 4 || depth > 40 {
            return;
        }
        let k = (0..3).max_by(|a, b| (hi[*a] - lo[*a]).total_cmp(&(hi[*b] - lo[*b]))).unwrap();
        let mid = (from + to) / 2;
        let key = |t: &Tri| t.a[k] + (t.e1[k] + t.e2[k]) / 3.0;
        self.tris[from..to].select_nth_unstable_by(mid - from, |a, b| key(a).total_cmp(&key(b)));
        self.grow(from, mid, depth + 1);
        let second = self.nodes.len();
        self.grow(mid, to, depth + 1);
        self.nodes[me].at = second as u32;
        self.nodes[me].n = 0;
    }
    /// The first thing a ray meets. With `any`, stops at the first solid thing found.
    fn hit(&self, o: [f32; 3], d: [f32; 3], far: f32, any: bool) -> Option<(f32, usize)> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = d.map(|x| 1.0 / if x.abs() < 1e-12 { 1e-12 } else { x });
        let mut best = far;
        let mut found = None;
        let mut stack = [0u32; 64];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let i = stack[top] as usize;
            let n = &self.nodes[i];
            let (mut t0, mut t1) = (0.0f32, best);
            for k in 0..3 {
                let (a, b) = ((n.lo[k] - 1e-3 - o[k]) * inv[k], (n.hi[k] + 1e-3 - o[k]) * inv[k]);
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
            if t0 > t1 {
                continue;
            }
            if n.n == 0 {
                stack[top] = n.at;
                stack[top + 1] = i as u32 + 1;
                top += 2;
                continue;
            }
            for j in n.at as usize..(n.at + n.n) as usize {
                let t = &self.tris[j];
                if any && t.glass {
                    continue;
                }
                let p = crossf(d, t.e2);
                let det = dotf(t.e1, p);
                if det.abs() < 1e-9 {
                    continue;
                }
                let s = subf(o, t.a);
                let u = dotf(s, p) / det;
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let q = crossf(s, t.e1);
                let w = dotf(d, q) / det;
                if w < 0.0 || u + w > 1.0 {
                    continue;
                }
                let x = dotf(t.e2, q) / det;
                if x > 1e-3 && x < best {
                    best = x;
                    found = Some((x, j));
                    if any {
                        return found;
                    }
                }
            }
        }
        found
    }
    /// How much light comes through from a direction: nothing behind solid things, less
    /// through glass.
    pub fn open(&self, o: V3, d: V3) -> f64 {
        let (o, d) = (f3(o), f3(d));
        if self.hit(o, d, 1.0e5, true).is_some() {
            return 0.0;
        }
        // every pane has two faces; three quarters of the light passes a pane
        let mut at = o;
        let mut panes = 0;
        while let Some((t, _)) = self.hit(at, d, 1.0e5, false) {
            at = addf(at, d, t + 0.003);
            panes += 1;
            if panes > 12 {
                break;
            }
        }
        0.75f64.powf(panes as f64 * 0.5)
    }
}

/// How a picture is taken.
#[derive(Clone)]
pub struct Shot {
    pub w: usize,
    pub h: usize,
    pub pos: V3,
    pub r: V3,
    pub u: V3,
    pub f: V3,
    /// half the width seen at a distance of one; 0 for a view without perspective
    pub lens: f64,
    /// half the width of a view without perspective
    pub wide: f64,
    pub sun: V3,
    /// looks per point
    pub looks: usize,
    pub shade: bool,
}
impl Shot {
    pub fn of(doc: &Doc, v: &View, w: usize, h: usize, looks: usize, hour: f64, shade: bool) -> Shot {
        let sun = sun_dir(&doc.kit.place, hour);
        if let Some(e) = &v.kit.eye {
            let (pos, target) = eye_at(e);
            let (r, u, f) = eye_basis(pos, target);
            return Shot { w, h, pos, r, u, f, lens: (e.fov.to_radians() * 0.5).tan(), wide: 0.0, sun, looks, shade };
        }
        let (sy, cy) = v.yaw.sin_cos();
        let (sp, cp) = v.pitch.sin_cos();
        let (r, u, f) = ([sy, -cy, 0.0], [cy * sp, sy * sp, cp], [cy * cp, sy * cp, -sp]);
        // all of the building in the picture
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for e in doc.elems.iter().filter(|e| !e.kind.is_anno() && e.kind != Kind::Topo && !v.hidden_kinds.contains(&e.kind)) {
            for p in elem_geometry(doc, e).1.iter().flat_map(|f| f.pts.iter()) {
                for (k, a) in [r, u, f].iter().enumerate() {
                    lo[k] = lo[k].min(dot(*p, *a));
                    hi[k] = hi[k].max(dot(*p, *a));
                }
            }
        }
        if lo[0] > hi[0] {
            (lo, hi) = ([-20.0; 3], [20.0; 3]);
        }
        let mid = [0, 1].map(|k| (lo[k] + hi[k]) * 0.5);
        let wide = ((hi[0] - lo[0]) * 0.5).max((hi[1] - lo[1]) * 0.5 * w as f64 / h as f64) * 1.08;
        let pos = add(add([r[0] * mid[0], r[1] * mid[0], r[2] * mid[0]], u, mid[1]), f, lo[2] - 100.0);
        Shot { w, h, pos, r, u, f, lens: 0.0, wide, sun, looks, shade }
    }
}
fn sky(d: [f32; 3], sun: [f32; 3]) -> [f32; 3] {
    let t = d[2].max(0.0).sqrt();
    let day = (sun[2] * 4.0).clamp(0.05, 1.0);
    let glow = dotf(d, sun).max(0.0).powi(64) * 0.6;
    [(0.75 - 0.5 * t) * day + glow, (0.85 - 0.4 * t) * day + glow * 0.9, (0.98 - 0.15 * t) * day + glow * 0.7]
}
fn noise(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed >> 8) as f32 / 16777216.0
}
fn trace(s: &Scene, shot: &Shot, o: [f32; 3], d: [f32; 3], depth: usize, seed: &mut u32) -> [f32; 3] {
    let sun = f3(shot.sun);
    let found = s.hit(o, d, 1.0e6, false);
    // the endless plane
    let plane = s.floor.filter(|_| d[2] < -1e-5).map(|z| (z - o[2]) / d[2]).filter(|t| *t > 1e-3);
    let (t, n, col, glass) = match (found, plane) {
        (Some((t, _)), Some(p)) if p < t => (p, [0.0, 0.0, 1.0], [0.42, 0.45, 0.38], false),
        (None, Some(p)) => (p, [0.0, 0.0, 1.0], [0.42, 0.45, 0.38], false),
        (Some((t, j)), _) => {
            let k = &s.tris[j];
            (t, k.n, k.col, k.glass)
        }
        _ => return sky(d, sun),
    };
    let n = if dotf(n, d) > 0.0 { n.map(|x| -x) } else { n };
    let p = addf(o, d, t);
    if glass && depth < 6 {
        let face = -dotf(d, n);
        let share = 0.06 + 0.94 * (1.0 - face).powi(5);
        let back = trace(s, shot, addf(p, d, 0.002), d, depth + 1, seed);
        let away = addf(d, n, 2.0 * face);
        let front = if share > 0.1 && depth < 2 { trace(s, shot, addf(p, n, 0.01), away, depth + 4, seed) } else { sky(away, sun) };
        return [0, 1, 2].map(|k| back[k] * (1.0 - share) * (0.75 + 0.25 * col[k]) + front[k] * share);
    }
    let off = addf(p, n, 0.01);
    let mut light = [0.0f32; 3];
    let facing = dotf(n, sun);
    if sun[2] > 0.0 && facing > 0.0 {
        // (the sun is not a point: its edge of shadow is a little soft)
        let j = [noise(seed) - 0.5, noise(seed) - 0.5, noise(seed) - 0.5];
        let to = unitf(addf(sun, j, 0.012));
        let lit = if shot.shade { s.open([off[0] as f64, off[1] as f64, off[2] as f64], [to[0] as f64, to[1] as f64, to[2] as f64]) as f32 } else { 1.0 };
        let warm = (sun[2] * 3.0).clamp(0.2, 1.0);
        light = [2.3 * facing * lit * warm, 2.15 * facing * lit * warm, 1.9 * facing * lit * warm * warm.sqrt()];
    }
    // light of the sky, where it is not covered
    let (a, b) = (noise(seed) * std::f32::consts::TAU, noise(seed));
    let side = unitf(crossf(n, if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }));
    let other = crossf(n, side);
    let q = b.sqrt();
    let dir = addf(addf(n.map(|x| x * (1.0 - b).max(0.0).sqrt()), side, q * a.cos()), other, q * a.sin());
    let all = if s.hit(off, dir, 25.0, true).is_some() { 0.25 } else { 1.0 };
    let amb = sky([dir[0], dir[1], dir[2].abs()], [0.0, 0.0, sun[2]]);
    let mut out = [0, 1, 2].map(|k| col[k] * (light[k] + 0.75 * all * amb[k] + 0.05));
    if t > 600.0 {
        let haze = ((t - 600.0) / 4000.0).min(1.0);
        let far = sky([d[0], d[1], 0.0], sun);
        out = [0, 1, 2].map(|k| out[k] + (far[k] - out[k]) * haze);
    }
    out
}
/// Takes the picture, with as many helpers as the computer has cores. `done` counts rows.
pub fn picture(s: &Scene, shot: &Shot, done: &AtomicUsize, stop: &AtomicBool) -> image::RgbImage {
    let (w, h) = (shot.w, shot.h);
    let next = AtomicUsize::new(0);
    let rows: Vec<(usize, Vec<u8>)> = std::thread::scope(|sc| {
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 16);
        let all: Vec<_> = (0..n)
            .map(|_| {
                sc.spawn(|| {
                    let mut out = vec![];
                    loop {
                        let y = next.fetch_add(1, Ordering::Relaxed);
                        if y >= h || stop.load(Ordering::Relaxed) {
                            return out;
                        }
                        let mut row = Vec::with_capacity(w * 3);
                        for x in 0..w {
                            let mut seed = ((y * w + x) as u32).wrapping_mul(747796405) ^ 0x9E3779B9 | 1;
                            let mut sum = [0.0f32; 3];
                            for k in 0..shot.looks {
                                let (jx, jy) = if shot.looks == 1 { (0.5, 0.5) } else { ((k as f64 + noise(&mut seed) as f64) / shot.looks as f64, noise(&mut seed) as f64) };
                                let i = ((x as f64 + jx) / w as f64 * 2.0 - 1.0) * if shot.lens > 0.0 { shot.lens } else { shot.wide };
                                let j = (1.0 - (y as f64 + jy) / h as f64 * 2.0) * h as f64 / w as f64 * if shot.lens > 0.0 { shot.lens } else { shot.wide };
                                let (o, d) = if shot.lens > 0.0 { (shot.pos, unit(add(add(shot.f, shot.r, i), shot.u, j))) } else { (add(add(shot.pos, shot.r, i), shot.u, j), shot.f) };
                                let c = trace(s, shot, f3(o), f3(d), 0, &mut seed);
                                sum = addf(sum, c, 1.0);
                            }
                            for c in sum {
                                let c = 1.0 - (-1.25 * c / shot.looks as f32).exp();
                                row.push((c.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8);
                            }
                        }
                        out.push((y, row));
                        done.fetch_add(1, Ordering::Relaxed);
                    }
                })
            })
            .collect();
        all.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    });
    let mut img = vec![0u8; w * h * 3];
    for (y, r) in rows {
        img[y * w * 3..(y + 1) * w * 3].copy_from_slice(&r);
    }
    image::RgbImage::from_raw(w as u32, h as u32, img).unwrap_or_default()
}

/// Pictures one after another as a film (AVI with a JPEG for each frame).
pub fn film(frames: &[Vec<u8>], w: u32, h: u32, per_second: u32) -> Vec<u8> {
    let le = |x: u32| x.to_le_bytes();
    let chunk = |id: &[u8; 4], body: &[u8]| -> Vec<u8> {
        let mut o = id.to_vec();
        o.extend(le(body.len() as u32));
        o.extend(body);
        if body.len() % 2 == 1 {
            o.push(0);
        }
        o
    };
    let list = |id: &[u8; 4], kind: &[u8; 4], body: &[u8]| -> Vec<u8> { chunk(id, &[&kind[..], body].concat()) };
    let n = frames.len() as u32;
    let most = frames.iter().map(|f| f.len()).max().unwrap_or(0) as u32;
    let mut avih = vec![];
    for x in [1_000_000 / per_second.max(1), most * per_second, 0, 0x10, n, 0, 1, most, w, h, 0, 0, 0, 0] {
        avih.extend(le(x));
    }
    let mut strh = b"vidsMJPG".to_vec();
    for x in [0, 0, 0, 1, per_second, 0, n, most, 10000, 0] {
        strh.extend(le(x));
    }
    for x in [0u16, 0, w as u16, h as u16] {
        strh.extend(x.to_le_bytes());
    }
    let mut strf = vec![];
    for x in [40, w, h] {
        strf.extend(le(x));
    }
    strf.extend([1, 0, 24, 0]);
    strf.extend(b"MJPG");
    for x in [w * h * 3, 0, 0, 0, 0] {
        strf.extend(le(x));
    }
    let strl = list(b"LIST", b"strl", &[chunk(b"strh", &strh), chunk(b"strf", &strf)].concat());
    let hdrl = list(b"LIST", b"hdrl", &[chunk(b"avih", &avih), strl].concat());
    let (mut movi, mut idx) = (vec![], vec![]);
    for f in frames {
        idx.extend(b"00dc");
        for x in [0x10, movi.len() as u32 + 4, f.len() as u32] {
            idx.extend(le(x));
        }
        movi.extend(chunk(b"00dc", f));
    }
    list(b"RIFF", b"AVI ", &[hdrl, list(b"LIST", b"movi", &movi), chunk(b"idx1", &idx)].concat())
}
fn jpeg(img: &image::RgbImage) -> Vec<u8> {
    let mut b = std::io::Cursor::new(vec![]);
    let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 88).encode_image(img);
    b.into_inner()
}

// ---------- results on a grid ----------

/// Places all over a level, at the spacing of the display style.
fn places(doc: &Doc, v: &View, room: f64, step: f64) -> Findings {
    let (lo, hi) = model_bbox(doc);
    let (lo, hi) = (lo - p2(room, room), hi + p2(room, room));
    // at most about 60 000 places, so nobody waits for ever
    let step = step.max(((hi.x - lo.x) * (hi.y - lo.y) / 60000.0).sqrt());
    let nx = (((hi.x - lo.x) / step).ceil() as usize).max(1);
    let ny = (((hi.y - lo.y) / step).ceil() as usize).max(1);
    Findings { view: v.id, lo, step, nx, vals: vec![NO_VALUE; nx * ny], ..Default::default() }
}
fn cell(doc: &Doc) -> f64 {
    mm(doc.table("Analysis Display Styles").first().and_then(|r| r.get(1)).and_then(|s| s.trim().parse().ok()).unwrap_or(300.0f64).max(50.0))
}
fn spot(f: &Findings, i: usize) -> P2 {
    f.lo + p2((i % f.nx) as f64 + 0.5, (i / f.nx) as f64 + 0.5) * f.step
}
/// Works every place out with all cores.
fn fill(f: &mut Findings, done: &AtomicUsize, stop: &AtomicBool, at: impl Fn(P2) -> f32 + Sync) {
    let nx = f.nx;
    let grid = Findings { vals: vec![], ..f.clone() };
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 16);
    let rows: Vec<(usize, &mut [f32])> = f.vals.chunks_mut(nx).enumerate().collect();
    let mut shares: Vec<Vec<(usize, &mut [f32])>> = (0..n).map(|_| vec![]).collect();
    for r in rows {
        shares[r.0 % n].push(r);
    }
    std::thread::scope(|sc| {
        for share in shares {
            let (grid, at) = (&grid, &at);
            sc.spawn(move || {
                for (j, row) in share {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    for (i, x) in row.iter_mut().enumerate() {
                        *x = at(spot(grid, j * nx + i));
                    }
                    done.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
}
/// Directions spread evenly over the half of the sky above, with more of them upward, so that
/// each counts the same on a level surface.
fn sky_rays(n: usize) -> Vec<V3> {
    (0..n)
        .map(|i| {
            let r = ((i as f64 + 0.5) / n as f64).sqrt();
            let a = i as f64 * 2.399963229728653;
            [r * a.cos(), r * a.sin(), (1.0 - r * r).sqrt()]
        })
        .collect()
}
/// Share of the light of an overcast sky that reaches a place indoors, in percent.
pub fn daylight_at(s: &Scene, p: V3, rays: &[V3]) -> f64 {
    // the standard overcast sky is three times as bright overhead as at the horizon
    let bright = |d: &V3| (1.0 + 2.0 * d[2]) / 3.0;
    let all: f64 = rays.iter().map(bright).sum();
    rays.iter().map(|d| bright(d) * s.open(p, *d)).sum::<f64>() / all * 100.0
}

/// Air flowing round obstacles, seen from above: a lattice of small parcels that stream and
/// collide (lattice Boltzmann, nine directions). Gives the speed in each cell as a share of
/// the wind far away; cells in an obstacle have none.
pub fn flow(nx: usize, ny: usize, solid: &[bool], rounds: usize, done: &AtomicUsize, stop: &AtomicBool) -> Vec<f32> {
    const C: [(i32, i32); 9] = [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)];
    const W: [f32; 9] = [4.0 / 9.0, 1.0 / 9.0, 1.0 / 9.0, 1.0 / 9.0, 1.0 / 9.0, 1.0 / 36.0, 1.0 / 36.0, 1.0 / 36.0, 1.0 / 36.0];
    const BACK: [usize; 9] = [0, 3, 4, 1, 2, 7, 8, 5, 6];
    const U0: f32 = 0.08;
    let rest = |rho: f32, ux: f32, uy: f32, k: usize| {
        let cu = 3.0 * (C[k].0 as f32 * ux + C[k].1 as f32 * uy);
        W[k] * rho * (1.0 + cu + 0.5 * cu * cu - 1.5 * (ux * ux + uy * uy))
    };
    let n = nx * ny;
    let mut f: Vec<[f32; 9]> = vec![std::array::from_fn(|k| rest(1.0, U0, 0.0, k)); n];
    let mut g = f.clone();
    let mut mean = vec![0.0f32; n];
    let mut count = 0.0;
    let omega = 1.0 / 0.56;
    for round in 0..rounds {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        for y in 0..ny {
            for x in 0..nx {
                let i = y * nx + x;
                if solid[i] {
                    continue;
                }
                if x == 0 || y == 0 || y == ny - 1 {
                    g[i] = std::array::from_fn(|k| rest(1.0, U0, 0.0, k));
                    continue;
                }
                if x == nx - 1 {
                    g[i] = f[i - 1];
                    continue;
                }
                let mut h = [0.0f32; 9];
                for k in 0..9 {
                    let j = (y as i32 - C[k].1) as usize * nx + (x as i32 - C[k].0) as usize;
                    h[k] = if solid[j] { f[i][BACK[k]] } else { f[j][k] };
                }
                let rho: f32 = h.iter().sum();
                let ux = (h[1] + h[5] + h[8] - h[3] - h[6] - h[7]) / rho;
                let uy = (h[2] + h[5] + h[6] - h[4] - h[7] - h[8]) / rho;
                // a little more friction where the flow shears strongly (keeps it steady)
                let eq: [f32; 9] = std::array::from_fn(|k| rest(rho, ux, uy, k));
                let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
                for k in 1..9 {
                    let d = h[k] - eq[k];
                    sxx += d * (C[k].0 * C[k].0) as f32;
                    syy += d * (C[k].1 * C[k].1) as f32;
                    sxy += d * (C[k].0 * C[k].1) as f32;
                }
                let tau0 = 1.0 / omega;
                let q = (sxx * sxx + syy * syy + 2.0 * sxy * sxy).sqrt();
                let tau = 0.5 * (tau0 + (tau0 * tau0 + 18.0 * 0.03 * q / rho).sqrt());
                for k in 0..9 {
                    g[i][k] = h[k] - (h[k] - eq[k]) / tau;
                }
                if round * 3 >= rounds * 2 {
                    mean[i] += (ux * ux + uy * uy).sqrt();
                }
            }
        }
        std::mem::swap(&mut f, &mut g);
        if round * 3 >= rounds * 2 {
            count += 1.0;
        }
        done.fetch_add(1, Ordering::Relaxed);
    }
    (0..n).map(|i| if solid[i] { NO_VALUE } else { mean[i] / (U0 * f32::max(count, 1.0)) }).collect()
}
/// Wind at walking height round everything that stands there: speed as a share of the free
/// wind, for wind coming from a direction (degrees with the clock from true north).
pub fn wind_map(doc: &Doc, v: &View, from: f64, rounds: usize, done: &AtomicUsize, stop: &AtomicBool) -> Findings {
    let base = doc.elev(v.level) + mm(1500.0);
    // what stands in the way at that height
    let mut walls: Vec<Vec<P2>> = vec![];
    for e in doc.elems.iter().filter(|e| matches!(e.kind, Kind::Wall | Kind::CurtainWall | Kind::Mass | Kind::InPlace | Kind::Column | Kind::StructColumn)) {
        walls.extend(elem_geometry(doc, e).0.into_iter().filter(|s| s.z0 < base && s.z1 > base).map(|s| s.poly));
    }
    // closed rooms are part of the building: the wind goes round them
    walls.extend(doc.level_faces(v.level));
    let (lo, hi) = model_bbox(doc);
    let size = (hi.x - lo.x).max(hi.y - lo.y).max(10.0);
    let mut out = places(doc, v, size * 0.6, size * 2.2 / 130.0);
    let ny0 = out.vals.len() / out.nx;
    // worked out on a square turned so that the wind always comes from the left
    let mid = out.lo + p2(out.nx as f64, ny0 as f64) * (out.step * 0.5);
    let half = out.lo.dist(mid) * 1.05;
    let (nx, ny) = (200usize, 160usize);
    let s = half * 2.0 / ny as f64;
    let blow = p2(0.0, 1.0).rot(doc.kit.place.north - from.to_radians()) * -1.0;
    let turn = blow.angle();
    let place = |x: usize, y: usize| mid + p2((x as f64 + 0.5 - nx as f64 * 0.45) * s, (y as f64 + 0.5 - ny as f64 * 0.5) * s).rot(turn);
    let mut solid = vec![false; nx * ny];
    for y in 1..ny - 1 {
        for x in 1..nx - 1 {
            let p = place(x, y);
            solid[y * nx + x] = walls.iter().any(|w| pt_in_poly(p, w) || (0..w.len()).any(|i| seg_dist(p, w[i], w[(i + 1) % w.len()]) < s * 0.5));
        }
    }
    let r = flow(nx, ny, &solid, rounds, done, stop);
    for i in 0..out.vals.len() {
        let q = (spot(&out, i) - mid).rot(-turn) * (1.0 / s);
        let (x, y) = (q.x + nx as f64 * 0.45, q.y + ny as f64 * 0.5);
        if x >= 0.0 && y >= 0.0 && (x as usize) < nx && (y as usize) < ny {
            out.vals[i] = r[y as usize * nx + x as usize];
        }
    }
    out
}
/// How warm it feels (°C) by the formula of the Australian weather service: air, dampness,
/// wind in m/s and heat taken in from the sun (W/m² of body).
pub fn felt(air: f64, damp: f64, wind: f64, sun: f64) -> f64 {
    let e = damp / 100.0 * 6.105 * (17.27 * air / (237.7 + air)).exp();
    air + 0.348 * e - 0.70 * wind + 0.70 * sun / (wind + 10.0) - 4.25
}

// ---------- work that goes on while the window stays usable ----------

enum Outcome {
    Picture(String, image::RgbImage),
    Found(Findings, String),
    Words(String),
}
pub struct Job {
    what: String,
    total: usize,
    done: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<Outcome>,
}
pub struct LookState {
    pub w: usize,
    pub h: usize,
    pub quality: usize,
    pub shade: bool,
    pub wind_from: f64,
    pub wind: f64,
    pub damp: f64,
    pub playing: bool,
    pub from: f64,
    pub to: f64,
    pub last: Id,
    pub job: Option<Job>,
    pub thumbs: std::collections::HashMap<Id, egui::TextureHandle>,
}
impl Default for LookState {
    fn default() -> Self {
        LookState { w: 1280, h: 720, quality: 1, shade: true, wind_from: 270.0, wind: 4.0, damp: 50.0, playing: false, from: 8.0, to: 18.0, last: 0, job: None, thumbs: Default::default() }
    }
}
const LOOKS: [(&str, usize); 4] = [("Draft", 1), ("Medium", 8), ("High", 32), ("Best", 128)];

impl App {
    fn start_job(&mut self, what: &str, total: usize, work: impl FnOnce(&AtomicUsize, &AtomicBool) -> Outcome + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        let (done, stop) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
        let (d, s) = (done.clone(), stop.clone());
        std::thread::spawn(move || {
            let r = work(&d, &s);
            let _ = tx.send(r);
        });
        self.status = format!("{}: working...", what);
        self.kit.look.job = Some(Job { what: what.to_string(), total: total.max(1), done, stop, rx });
    }
    /// Called with every frame: takes in finished work and moves a playing walkthrough on.
    pub fn look_tick(&mut self, ctx: &egui::Context) {
        if let Some(j) = &self.kit.look.job {
            match j.rx.try_recv() {
                Ok(r) => {
                    self.kit.look.job = None;
                    self.take_in(r);
                }
                Err(mpsc::TryRecvError::Empty) => {
                    self.status = format!("{}: {}%", j.what, j.done.load(Ordering::Relaxed) * 100 / j.total);
                    ctx.request_repaint_after(std::time::Duration::from_millis(150));
                }
                Err(_) => {
                    self.status = format!("{} stopped.", j.what);
                    self.kit.look.job = None;
                }
            }
        }
        if self.kit.look.playing {
            let id = self.active;
            match self.doc.view_mut(id).and_then(|v| v.kit.eye.as_mut()).filter(|e| e.path.len() > 1) {
                Some(e) if e.frame + 1 < e.frames => e.frame += 1,
                _ => self.kit.look.playing = false,
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(66));
        }
    }
    /// Waits for the work under way (used by the tests).
    #[cfg(test)]
    pub fn finish_job(&mut self) {
        if let Some(j) = self.kit.look.job.take() {
            let r = j.rx.recv().unwrap();
            self.take_in(r);
        }
    }
    fn take_in(&mut self, r: Outcome) {
        match r {
            Outcome::Picture(name, img) => {
                self.push_undo();
                let id = self.keep_picture(&name, &image::DynamicImage::ImageRgb8(img));
                self.doc.kit.gallery.push(id);
                self.kit.look.last = id;
                self.status = format!("{} is ready; it is in the Render Gallery.", name);
            }
            Outcome::Found(f, words) => {
                self.push_undo();
                self.doc.kit.findings.retain(|x| !(x.view == f.view));
                self.doc.kit.findings.push(f);
                self.status = words;
            }
            Outcome::Words(w) => self.status = w,
        }
    }
    /// Stores a picture in the project; gives its number.
    pub fn keep_picture(&mut self, name: &str, img: &image::DynamicImage) -> Id {
        let mut png = std::io::Cursor::new(vec![]);
        let _ = img.write_to(&mut png, image::ImageFormat::Png);
        let id = self.doc.new_id();
        self.doc.pictures.push(Picture { id, name: name.into(), w: img.width(), h: img.height(), png: to_base64(png.get_ref()) });
        id
    }
    fn plan_for(&mut self, what: &str) -> Option<View> {
        let v = self.av();
        if v.kind.is_plan() {
            return Some(v);
        }
        self.status = format!("{}: open a floor plan first; the result is drawn in it.", what);
        None
    }

    pub fn look_cmd(&mut self, id: &str, _ctx: &egui::Context) -> bool {
        let v = self.av();
        match id {
            "camera" => {
                if v.kit.eye.as_ref().map(|e| e.path.is_empty()).unwrap_or(false) {
                    self.dlg = Dlg::Kit("Camera");
                } else {
                    self.start_step("camera_place");
                }
            }
            "walkthrough" => {
                if v.kit.eye.as_ref().map(|e| !e.path.is_empty()).unwrap_or(false) {
                    self.dlg = Dlg::Kit("Walkthrough");
                } else {
                    self.start_step("walk_path");
                }
            }
            "render" => {
                if v.kind != ViewKind::ThreeD {
                    self.status = "Open a 3D view or a camera view first.".into();
                } else {
                    self.dlg = Dlg::Kit("Render");
                }
            }
            "gallery" => self.dlg = Dlg::Kit("Render Gallery"),
            "solar_study" => self.dlg = Dlg::Kit("Solar Study"),
            "wind_simulation" => self.dlg = Dlg::Kit("Wind Simulation"),
            "micro_climate" => self.dlg = Dlg::Kit("Micro Climate"),
            "wind_estimate" => {
                if let Some(v) = self.plan_for("Wind Estimate") {
                    self.wind_job("Wind Estimate", v, 500);
                }
            }
            "daylight" => {
                if let Some(v) = self.plan_for("Daylight Potential") {
                    self.daylight(v);
                }
            }
            "spatial_grid" => {
                if let Some(v) = self.plan_for("Spatial Grid") {
                    self.spatial_grid(&v);
                }
            }
            "multiple_paths" => {
                if let Some(v) = self.plan_for("Multiple Paths") {
                    self.multiple_paths(&v);
                }
            }
            "people_content" => {
                if let Some(v) = self.plan_for("People Content") {
                    self.people(&v);
                }
            }
            _ => return false,
        }
        true
    }
    fn daylight(&mut self, v: View) {
        let doc = self.doc.clone();
        let mut f = places(&doc, &v, 1.0, cell(&doc));
        let rows = f.vals.len() / f.nx;
        self.start_job("Daylight Potential", rows, move |done, stop| {
            let s = Scene::of(&doc, &View::default(), true);
            let rooms = doc.level_faces(v.level);
            let rays = sky_rays(160);
            // at the height of a table
            let z = doc.elev(v.level) + mm(850.0);
            fill(&mut f, done, stop, |p| if rooms.iter().any(|r| pt_in_poly(p, r)) { daylight_at(&s, [p.x, p.y, z], &rays) as f32 } else { NO_VALUE });
            let good: Vec<f32> = f.vals.iter().copied().filter(|x| *x > NO_VALUE * 0.5).collect();
            f.name = "Daylight factor".into();
            f.unit = "% of the light outside".into();
            let n = good.len().max(1) as f32;
            let words = if good.is_empty() { "There is no closed room on this level.".to_string() } else { format!("Daylight: {:.1}% on average; {:.0}% of the floor gets 2% or more. Light straight from an overcast sky only.", good.iter().sum::<f32>() / n, good.iter().filter(|x| **x >= 2.0).count() as f32 / n * 100.0) };
            Outcome::Found(f, words)
        });
    }
    fn sun_hours(&mut self, v: View) {
        let doc = self.doc.clone();
        let (from, to) = (self.kit.look.from, self.kit.look.to);
        let size = {
            let (lo, hi) = model_bbox(&doc);
            hi.dist(lo)
        };
        let mut f = places(&doc, &v, size * 0.3, cell(&doc) * 1.5);
        let rows = f.vals.len() / f.nx;
        self.start_job("Solar Study", rows, move |done, stop| {
            let s = Scene::of(&doc, &View::default(), false);
            let place = &doc.kit.place;
            let suns: Vec<V3> = (0..).map(|i| from + 0.25 + i as f64 * 0.5).take_while(|h| *h < to).map(|h| sun_dir(place, h)).filter(|d| d[2] > 0.0).collect();
            let z = doc.elev(v.level) + 0.35;
            fill(&mut f, done, stop, |p| suns.iter().map(|d| s.open([p.x, p.y, z], *d)).sum::<f64>() as f32 * 0.5);
            f.name = format!("Sun on {}/{}", place.month, place.day);
            f.unit = "hours".into();
            Outcome::Found(f, format!("Hours of sun between {:.0}:00 and {:.0}:00, at floor height.", from, to))
        });
    }
    fn wind_job(&mut self, what: &'static str, v: View, rounds: usize) {
        let doc = self.doc.clone();
        let (from, speed) = (self.kit.look.wind_from, self.kit.look.wind);
        self.start_job(what, rounds, move |done, stop| {
            let mut f = wind_map(&doc, &v, from, rounds, done, stop);
            let mut top: f32 = 0.0;
            for x in f.vals.iter_mut().filter(|x| **x > NO_VALUE * 0.5) {
                top = top.max(*x);
                *x *= speed as f32;
            }
            f.name = "Wind at walking height".into();
            f.unit = "m/s".into();
            Outcome::Found(f, format!("Strongest wind beside the building: {:.1} times the free wind. Worked out flat, at walking height: no flow over the roof.", top))
        });
    }
    fn climate_job(&mut self, v: View) {
        let doc = self.doc.clone();
        let (from, speed, damp) = (self.kit.look.wind_from, self.kit.look.wind, self.kit.look.damp);
        let rounds = 800;
        self.start_job("Micro Climate", rounds, move |done, stop| {
            let mut f = wind_map(&doc, &v, from, rounds, done, stop);
            let s = Scene::of(&doc, &View::default(), false);
            let air = doc.setting_num("Energy Settings", "Summer outside (°C)", 1, 32.0);
            let d = sun_dir(&doc.kit.place, doc.kit.place.hour);
            let z = doc.elev(v.level) + mm(1500.0);
            let near = f.clone();
            for i in 0..f.vals.len() {
                if f.vals[i] < NO_VALUE * 0.5 {
                    continue;
                }
                let p = spot(&near, i);
                // a body in full sun takes in about 90 W on each square metre, more when the sun is high
                let sun = if d[2] > 0.0 { 90.0 * d[2].sqrt() * s.open([p.x, p.y, z], d) } else { 0.0 };
                f.vals[i] = felt(air, damp, (f.vals[i] as f64 * speed).max(0.0), sun) as f32;
            }
            f.name = format!("Feels like, at {:.0} °C", air);
            f.unit = "°C".into();
            Outcome::Found(f, "How warm it feels outside: air, dampness, wind and sun together.".into())
        });
    }
    /// How far it is on foot from everywhere on a level to the nearest way out.
    fn spatial_grid(&mut self, v: &View) {
        let doc = &self.doc;
        let mut f = places(doc, v, 4.0, cell(doc).max(0.5));
        let (nx, ny) = (f.nx, f.vals.len() / f.nx);
        let outs = crate::reports::exits(doc, v.level);
        if outs.is_empty() {
            self.status = "No door of this level leads outside.".into();
            return;
        }
        let here: Vec<&Element> = doc.elems.iter().filter(|e| e.level == v.level && !e.demolished && !e.linked).collect();
        let mut shut = vec![false; nx * ny];
        let rooms = doc.level_faces(v.level);
        for (i, s) in shut.iter_mut().enumerate() {
            let p = spot(&f, i);
            *s = here.iter().any(|e| match e.kind {
                Kind::Wall | Kind::CurtainWall if e.pts.len() >= 2 => {
                    let (on, t) = seg_closest(p, e.pts[0], e.pts[1]);
                    let at = t * e.pts[0].dist(e.pts[1]);
                    on.dist(p) < (e.w * 0.5).max(f.step * 0.71) && !doc.elems.iter().any(|d| d.kind == Kind::Door && d.host == Some(e.id) && !d.pts.is_empty() && (d.pts[0].x - at).abs() < d.w * 0.5)
                }
                Kind::Column | Kind::StructColumn | Kind::Furniture | Kind::Plumbing if !e.ty.contains("Person") && !e.pts.is_empty() => pt_in_poly(p, &rect_pts(e.pts[0], e.w, e.d, e.rot)),
                _ => false,
            });
        }
        let mut cost = vec![f32::MAX; nx * ny];
        let mut open = std::collections::BinaryHeap::new();
        for (_, _, out) in &outs {
            let q = (*out - f.lo) * (1.0 / f.step);
            let i = (q.y.max(0.0) as usize).min(ny - 1) * nx + (q.x.max(0.0) as usize).min(nx - 1);
            cost[i] = 0.0;
            open.push((std::cmp::Reverse(0u64), i));
        }
        while let Some((std::cmp::Reverse(c), i)) = open.pop() {
            if c as f32 / 1000.0 > cost[i] + 0.01 {
                continue;
            }
            let (x, y) = ((i % nx) as i64, (i / nx) as i64);
            for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (a, b) = (x + dx, y + dy);
                if a < 0 || b < 0 || a >= nx as i64 || b >= ny as i64 {
                    continue;
                }
                let j = b as usize * nx + a as usize;
                if shut[j] || shut[y as usize * nx + a as usize] || shut[b as usize * nx + x as usize] {
                    continue;
                }
                let n = cost[i] + if dx != 0 && dy != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
                if n + 1e-4 < cost[j] {
                    cost[j] = n;
                    open.push((std::cmp::Reverse((n * 1000.0) as u64), j));
                }
            }
        }
        let mut most: f32 = 0.0;
        for i in 0..cost.len() {
            if cost[i] < f32::MAX && !shut[i] && rooms.iter().any(|r| pt_in_poly(spot(&f, i), r)) {
                f.vals[i] = cost[i] * (f.step * 0.3048) as f32;
                most = most.max(f.vals[i]);
            }
        }
        f.name = "Way to the nearest exit".into();
        f.unit = "m".into();
        self.push_undo();
        self.doc.kit.findings.retain(|x| x.view != f.view);
        self.doc.kit.findings.push(f);
        self.status = format!("The longest way out of this level is {:.1} m.", most);
    }
    fn multiple_paths(&mut self, v: &View) {
        let ways = crate::reports::ways_out(&self.doc, v.level);
        if ways.is_empty() {
            self.status = "There are no rooms on this level.".into();
            return;
        }
        self.push_undo();
        let (mut n, mut none) = (0, 0);
        for (_, way) in ways {
            let Some((_, w)) = way else {
                none += 1;
                continue;
            };
            let long: f64 = w.windows(2).map(|x| x[0].dist(x[1])).sum();
            let lines: Vec<(P2, P2)> = w.windows(2).map(|x| (x[0], x[1])).collect();
            let text = format!("{}  ({:.0} s)", fmt_len(long, self.doc.units), (long / crate::more::WALK_SPEED).ceil());
            self.add_note_group(v, &lines, true, w[0] + p2(0.0, 1.0), &text);
            n += 1;
        }
        self.status = format!("Drew the way out of {} room(s){}.", n, if none > 0 { format!("; {} have none", none) } else { String::new() });
    }
    /// Puts people in the rooms, as many as the use of each room asks for.
    fn people(&mut self, v: &View) {
        self.push_undo();
        let old: Vec<Id> = self.doc.elems.iter().filter(|e| e.kind == Kind::Furniture && e.ty.starts_with("Person ") && e.level == v.level).map(|e| e.id).collect();
        if !old.is_empty() {
            self.doc.remove(&old);
            self.status = "Took the people away again.".into();
            return;
        }
        self.need_type(Kind::Furniture, "Person 1750 mm", 450.0, 1750.0, 280.0, "");
        let uses = self.doc.table("Building and Space Types");
        let mut seed = 2463534242u32;
        let mut n = 0;
        for r in self.doc.elems.iter().filter(|e| e.kind == Kind::Room && e.level == v.level).cloned().collect::<Vec<_>>() {
            let Some(poly) = self.doc.room_poly(&r) else { continue };
            let named = r.text.to_lowercase();
            let each: f64 = r.num("Occupants", -1.0);
            let rate: f64 = uses.iter().find(|u| named.contains(&u[0].to_lowercase())).or(uses.first()).and_then(|u| u.get(1)).and_then(|s| s.trim().parse().ok()).unwrap_or(5.0);
            let want = if each >= 0.0 { each as usize } else { (poly_area(&poly).abs() * 0.0929 * rate / 100.0).ceil() as usize }.min(200);
            let (lo, hi) = bounds(&poly);
            let mut put: Vec<P2> = vec![];
            for _ in 0..want * 40 {
                if put.len() >= want {
                    break;
                }
                let p = p2(lo.x + (hi.x - lo.x) * noise(&mut seed) as f64, lo.y + (hi.y - lo.y) * noise(&mut seed) as f64);
                let clear = pt_in_poly(p, &poly) && (0..poly.len()).all(|i| seg_dist(p, poly[i], poly[(i + 1) % poly.len()]) > 1.0) && put.iter().all(|q| q.dist(p) > 2.0);
                if clear {
                    put.push(p);
                }
            }
            for p in put {
                let turn = noise(&mut seed) as f64 * TAU;
                self.put(Kind::Furniture, Some("Person 1750 mm"), v.level, vec![p], |e| e.rot = turn);
                n += 1;
            }
        }
        self.status = format!("Placed {} people by the use of each room. The same command takes them away.", n);
    }

    fn film_job(&mut self, what: &'static str, path: std::path::PathBuf, shots: Vec<(View, f64)>) {
        let doc = self.doc.clone();
        let (w, h, looks) = (960usize, 540usize, LOOKS[self.kit.look.quality.min(1)].1);
        let shade = self.kit.look.shade;
        self.start_job(what, shots.len() * h, move |done, stop| {
            let Some(first) = shots.first() else { return Outcome::Words("Nothing to film.".into()) };
            let s = Scene::of(&doc, &first.0, true);
            let mut frames = vec![];
            for (v, hour) in &shots {
                if stop.load(Ordering::Relaxed) {
                    return Outcome::Words("Stopped; no film was saved.".into());
                }
                frames.push(jpeg(&picture(&s, &Shot::of(&doc, v, w, h, looks, *hour, shade), done, stop)));
            }
            let rate = if what == "Solar Study" { 4 } else { 15 };
            Outcome::Words(match std::fs::write(&path, film(&frames, w as u32, h as u32, rate)) {
                Ok(_) => format!("Saved the film {} ({} pictures).", path.display(), frames.len()),
                Err(e) => format!("Could not save the film: {}", e),
            })
        });
    }

    pub fn look_dialog(&mut self, ui: &mut egui::Ui, which: &'static str, _close: &mut bool) -> bool {
        let v = self.av();
        let busy = self.kit.look.job.is_some();
        match which {
            "Render" => {
                let l = &mut self.kit.look;
                ui.horizontal(|ui| {
                    ui.label("Size:");
                    for (n, w, h) in [("960 x 540", 960, 540), ("1280 x 720", 1280, 720), ("1920 x 1080", 1920, 1080), ("3840 x 2160", 3840, 2160)] {
                        if ui.selectable_label((l.w, l.h) == (w, h), n).clicked() {
                            (l.w, l.h) = (w, h);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Quality:");
                    for (i, (n, _)) in LOOKS.iter().enumerate() {
                        ui.selectable_value(&mut l.quality, i, *n);
                    }
                });
                ui.checkbox(&mut l.shade, "Shadows");
                ui.horizontal(|ui| {
                    ui.label("Hour of the day:");
                    ui.add(egui::Slider::new(&mut self.doc.kit.place.hour, 0.0..=24.0));
                });
                ui.label(format!("{}, {}/{}. Change the place and day under Sun Settings.", self.doc.kit.place.name, self.doc.kit.place.month, self.doc.kit.place.day));
                ui.horizontal(|ui| {
                    if ui.add_enabled(!busy && v.kind == ViewKind::ThreeD, egui::Button::new("Render")).clicked() {
                        self.render_view(&v);
                    }
                    self.stop_button(ui);
                });
                let last = self.kit.look.last;
                if last != 0 {
                    self.thumb(ui, last, 560.0);
                    self.picture_buttons(ui, last);
                }
            }
            "Render Gallery" => {
                let all = self.doc.kit.gallery.clone();
                if all.is_empty() {
                    ui.label("No pictures yet. Open a 3D or camera view and choose Render.");
                }
                let mut gone = None;
                egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                    for i in all.iter().rev() {
                        let name = self.doc.pictures.iter().find(|p| p.id == *i).map(|p| format!("{}  ({} x {})", p.name, p.w, p.h)).unwrap_or_default();
                        ui.strong(name);
                        self.thumb(ui, *i, 360.0);
                        ui.horizontal(|ui| {
                            self.picture_buttons(ui, *i);
                            if ui.button("Delete").clicked() {
                                gone = Some(*i);
                            }
                        });
                        ui.separator();
                    }
                });
                if let Some(i) = gone {
                    self.doc.kit.gallery.retain(|x| *x != i);
                    let used = self.doc.elems.iter().any(|e| e.host == Some(i) || e.host_pic() == Some(i));
                    if !used {
                        self.doc.pictures.retain(|p| p.id != i);
                    }
                    if self.kit.look.last == i {
                        self.kit.look.last = 0;
                    }
                }
            }
            "Camera" => {
                let Some(mut e) = v.kit.eye.clone() else {
                    ui.label("This view has no camera.");
                    return true;
                };
                let u = self.doc.units;
                egui::Grid::new("camera").num_columns(2).show(ui, |ui| {
                    ui.label("Eye height");
                    let mut z = e.pos[2];
                    if crate::ui::len_edit(ui, &mut z, u).changed() {
                        e.target[2] += z - e.pos[2];
                        e.pos[2] = z;
                    }
                    ui.end_row();
                    ui.label("Target height");
                    crate::ui::len_edit(ui, &mut e.target[2], u);
                    ui.end_row();
                    ui.label("Field of view (°)");
                    ui.add(egui::Slider::new(&mut e.fov, 10.0..=130.0));
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    for (n, a, r, up) in [("Forward", 2.0, 0.0, 0.0), ("Back", -2.0, 0.0, 0.0), ("Left", 0.0, -2.0, 0.0), ("Right", 0.0, 2.0, 0.0), ("Up", 0.0, 0.0, 1.0), ("Down", 0.0, 0.0, -1.0)] {
                        if ui.button(n).clicked() {
                            walk(&mut e, a, r, up);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    for (n, a, b) in [("Turn left", 0.15, 0.0), ("Turn right", -0.15, 0.0), ("Look up", 0.0, 0.1), ("Look down", 0.0, -0.1)] {
                        if ui.button(n).clicked() {
                            turn(&mut e, a, b);
                        }
                    }
                });
                if ui.button("Place another camera").clicked() {
                    self.dlg = Dlg::None;
                    self.start_step("camera_place");
                    self.status = "Open a floor plan, click where the eye stands, then what it looks at.".into();
                }
                self.keep_eye(&v, e);
            }
            "Walkthrough" => {
                let Some(mut e) = v.kit.eye.clone().filter(|e| e.path.len() > 1) else {
                    ui.label("Open a walkthrough view first.");
                    return true;
                };
                ui.horizontal(|ui| {
                    ui.label("Frame:");
                    let top = e.frames.max(2) - 1;
                    ui.add(egui::Slider::new(&mut e.frame, 0..=top));
                    if ui.button(if self.kit.look.playing { "Stop" } else { "Play" }).clicked() {
                        self.kit.look.playing = !self.kit.look.playing;
                        if self.kit.look.playing && e.frame >= top {
                            e.frame = 0;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Frames in all:");
                    ui.add(egui::DragValue::new(&mut e.frames).range(2..=3000));
                    ui.label("Field of view (°):");
                    ui.add(egui::DragValue::new(&mut e.fov).range(10.0..=130.0));
                });
                ui.label(format!("{:.0} seconds at 15 pictures a second.", e.frames as f64 / 15.0));
                ui.horizontal(|ui| {
                    if ui.add_enabled(!busy && self.shot.is_none(), egui::Button::new("Save as film (AVI)...")).clicked() {
                        if let Some(p) = crate::buttons::FileDialog::new().add_filter("Film", &["avi"]).set_file_name(format!("{}.avi", v.name)).save_file() {
                            let hour = self.doc.kit.place.hour;
                            let shots = (0..e.frames)
                                .map(|i| {
                                    let mut x = v.clone();
                                    x.kit.eye = Some(Eye { frame: i, ..e.clone() });
                                    (x, hour)
                                })
                                .collect();
                            self.film_job("Walkthrough", p, shots);
                        }
                    }
                    self.stop_button(ui);
                });
                self.keep_eye(&v, e);
            }
            "Solar Study" => {
                let p = &mut self.doc.kit.place;
                ui.horizontal(|ui| {
                    ui.label("Month / Day:");
                    ui.add(egui::DragValue::new(&mut p.month).range(1..=12));
                    ui.add(egui::DragValue::new(&mut p.day).range(1..=31));
                    ui.label("From / to hour:");
                    ui.add(egui::DragValue::new(&mut self.kit.look.from).range(0.0..=24.0).speed(0.1));
                    ui.add(egui::DragValue::new(&mut self.kit.look.to).range(0.0..=24.0).speed(0.1));
                });
                egui::Grid::new("sun_hours").striped(true).show(ui, |ui| {
                    for h in ["Hour", "Height (°)", "From north (°)"] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for h in (6..=20).step_by(2) {
                        let (alt, az) = sun_at(&self.doc.kit.place, h as f64);
                        ui.label(format!("{}:00", h));
                        ui.label(if alt > 0.0 { format!("{:.0}", alt.to_degrees()) } else { "below".into() });
                        ui.label(format!("{:.0}", az.to_degrees()));
                        ui.end_row();
                    }
                });
                ui.horizontal(|ui| {
                    if ui.add_enabled(!busy, egui::Button::new("Hours of sun in this plan")).clicked() {
                        if let Some(v) = self.plan_for("Solar Study") {
                            self.sun_hours(v);
                        }
                    }
                    if ui.add_enabled(!busy && v.kind == ViewKind::ThreeD && self.shot.is_none(), egui::Button::new("Film of the shadows in this 3D view...")).clicked() {
                        if let Some(p) = crate::buttons::FileDialog::new().add_filter("Film", &["avi"]).set_file_name("Solar Study.avi").save_file() {
                            let (a, b) = (self.kit.look.from, self.kit.look.to);
                            let shots = (0..).map(|i| a + i as f64 * 0.25).take_while(|h| *h <= b).map(|h| (v.clone(), h)).collect();
                            self.kit.look.shade = true;
                            self.film_job("Solar Study", p, shots);
                        }
                    }
                    self.stop_button(ui);
                });
            }
            "Wind Simulation" | "Micro Climate" => {
                let l = &mut self.kit.look;
                egui::Grid::new("wind").num_columns(2).show(ui, |ui| {
                    ui.label("Wind from (° from north)");
                    ui.add(egui::Slider::new(&mut l.wind_from, 0.0..=360.0));
                    ui.end_row();
                    ui.label("Wind speed (m/s)");
                    ui.add(egui::Slider::new(&mut l.wind, 0.0..=20.0));
                    ui.end_row();
                    if which == "Micro Climate" {
                        ui.label("Dampness of the air (%)");
                        ui.add(egui::Slider::new(&mut l.damp, 5.0..=100.0));
                        ui.end_row();
                    }
                });
                ui.label(if which == "Micro Climate" { "The air is as warm as \"Summer outside\" in Energy Settings; the sun stands as set in Sun Settings." } else { "Air flowing round the walls at walking height, drawn in colours on the open plan." });
                ui.horizontal(|ui| {
                    if ui.add_enabled(!busy, egui::Button::new("Run")).clicked() {
                        if let Some(v) = self.plan_for(which) {
                            if which == "Micro Climate" { self.climate_job(v) } else { self.wind_job("Wind Simulation", v, 3000) }
                        }
                    }
                    self.stop_button(ui);
                });
            }
            _ => return false,
        }
        true
    }
    pub fn render_view(&mut self, v: &View) {
        let doc = self.doc.clone();
        let l = &self.kit.look;
        let (w, h, looks, shade) = (l.w, l.h, LOOKS[l.quality.min(3)].1, l.shade);
        let v = v.clone();
        self.start_job("Render", h, move |done, stop| {
            let s = Scene::of(&doc, &v, true);
            let shot = Shot::of(&doc, &v, w, h, looks, doc.kit.place.hour, shade);
            let img = picture(&s, &shot, done, stop);
            if stop.load(Ordering::Relaxed) { Outcome::Words("Stopped rendering.".into()) } else { Outcome::Picture(v.name.clone(), img) }
        });
    }
    fn keep_eye(&mut self, v: &View, e: Eye) {
        if v.kit.eye.as_ref() != Some(&e) {
            if let Some(x) = self.doc.view_mut(v.id) {
                x.kit.eye = Some(e);
            }
        }
    }
    fn stop_button(&mut self, ui: &mut egui::Ui) {
        if let Some(j) = &self.kit.look.job {
            ui.add(egui::ProgressBar::new(j.done.load(Ordering::Relaxed) as f32 / j.total as f32).desired_width(180.0).show_percentage());
            if ui.button("Stop").clicked() {
                j.stop.store(true, Ordering::Relaxed);
            }
        }
    }
    /// A stored picture, made small enough for a window.
    pub fn thumb(&mut self, ui: &mut egui::Ui, id: Id, wide: f32) {
        if !self.kit.look.thumbs.contains_key(&id) {
            let Some(img) = self.doc.pictures.iter().find(|p| p.id == id).and_then(|p| image::load_from_memory(&from_base64(&p.png)).ok()) else {
                ui.label("(cannot be shown)");
                return;
            };
            let small = img.thumbnail(800, 600).to_rgba8();
            let size = [small.width() as usize, small.height() as usize];
            let tex = ui.ctx().load_texture(format!("thumb{}", id), egui::ColorImage::from_rgba_unmultiplied(size, small.as_raw()), Default::default());
            self.kit.look.thumbs.insert(id, tex);
        }
        let tex = &self.kit.look.thumbs[&id];
        let s = tex.size_vec2();
        let k = (wide / s.x).min(1.0);
        ui.image((tex.id(), s * k));
    }
    pub fn picture_buttons(&mut self, ui: &mut egui::Ui, id: Id) {
        if ui.button("Save picture...").clicked() && self.shot.is_none() {
            if let Some(p) = self.doc.pictures.iter().find(|p| p.id == id) {
                if let Some(path) = crate::buttons::FileDialog::new().add_filter("PNG picture", &["png"]).set_file_name(format!("{}.png", p.name)).save_file() {
                    self.status = match std::fs::write(&path, from_base64(&p.png)) {
                        Ok(_) => format!("Saved {}", path.display()),
                        Err(e) => format!("Could not save it: {}", e),
                    };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const GO: AtomicBool = AtomicBool::new(false);
    #[test]
    fn the_sun_stands_where_almanacs_say() {
        // Boston, 21 June: 71.1° high at true noon, due south; 24.2° on 21 December
        let mut p = Place::default();
        let top = |p: &Place| (0..2400).map(|i| sun_at(p, i as f64 * 0.01)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        let (alt, az) = top(&p);
        assert!((alt.to_degrees() - 71.1).abs() < 0.2, "{}", alt.to_degrees());
        assert!((az.to_degrees() - 180.0).abs() < 1.0, "{}", az.to_degrees());
        (p.month, p.day) = (12, 21);
        assert!((top(&p).0.to_degrees() - 24.2).abs() < 0.2);
        // mornings are in the east
        assert!(sun_dir(&p, 9.0)[0] > 0.5);
    }
    #[test]
    fn rays_meet_boxes_and_pass_glass() {
        let mut d = Doc::new(UnitSys::Metric);
        let l = d.levels[0].id;
        let mut e = d.make(Kind::Mass, l, None);
        e.pts = rect_pts(p2(0.0, 0.0), 10.0, 10.0, 0.0);
        e.h = 10.0;
        e.kind = Kind::InPlace;
        d.elems.push(e);
        let s = Scene::of(&d, &View::default(), false);
        let hit = s.hit([-20.0, 0.0, 5.0], [1.0, 0.0, 0.0], 100.0, false).unwrap();
        assert!((hit.0 - 15.0).abs() < 1e-3);
        assert_eq!(s.open([-20.0, 0.0, 5.0], [1.0, 0.0, 0.0]), 0.0);
        assert_eq!(s.open([-20.0, 0.0, 50.0], [1.0, 0.0, 0.0]), 1.0);
        let img = picture(&s, &Shot::of(&d, &View { kind: ViewKind::ThreeD, ..Default::default() }, 64, 36, 1, 12.0, true), &AtomicUsize::new(0), &GO);
        // the box is in the middle, the sky in the corner
        assert_ne!(img.get_pixel(32, 18), img.get_pixel(0, 0));
    }
    #[test]
    fn an_open_field_gets_all_daylight() {
        let s = Scene { tris: vec![], nodes: vec![], floor: None };
        assert!((daylight_at(&s, [0.0; 3], &sky_rays(100)) - 100.0).abs() < 1e-9);
    }
    #[test]
    fn wind_slows_behind_a_block_and_speeds_up_beside_it() {
        let (nx, ny) = (80, 60);
        let mut solid = vec![false; nx * ny];
        for y in 25..35 {
            for x in 25..30 {
                solid[y * nx + x] = true;
            }
        }
        let r = flow(nx, ny, &solid, 1500, &AtomicUsize::new(0), &GO);
        let at = |x: usize, y: usize| r[y * nx + x];
        assert!(r.iter().all(|x| x.is_finite()));
        assert!(at(34, 30) < 0.6, "behind {}", at(34, 30));
        assert!(at(28, 40) > 1.02, "beside {}", at(28, 40));
    }
    #[test]
    fn a_film_holds_its_pictures() {
        let img = image::RgbImage::from_pixel(16, 16, image::Rgb([200, 30, 30]));
        let f = film(&[jpeg(&img), jpeg(&img)], 16, 16, 15);
        assert_eq!(&f[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes([f[4], f[5], f[6], f[7]]) as usize, f.len() - 8);
        assert_eq!(f.windows(4).filter(|w| *w == b"00dc").count(), 4);
    }
    #[test]
    fn felt_warmth_falls_with_wind_and_rises_with_sun() {
        assert!(felt(30.0, 50.0, 5.0, 0.0) < felt(30.0, 50.0, 1.0, 0.0));
        assert!(felt(30.0, 50.0, 1.0, 90.0) > felt(30.0, 50.0, 1.0, 0.0));
    }
    #[test]
    fn a_camera_sees_the_house() {
        let d = Doc::sample();
        let (lo, hi) = model_bbox(&d);
        let c = lo.lerp(hi, 0.5);
        let eye = Eye { pos: [lo.x - 40.0, lo.y - 40.0, 6.0], target: [c.x, c.y, 6.0], fov: 60.0, path: vec![], frame: 0, frames: 0 };
        let v = View { kind: ViewKind::ThreeD, style: 2, scale: 100.0, kit: ViewKit { eye: Some(eye), ..Default::default() }, ..Default::default() };
        let p = view_prims(&d, &v, &Hide::default());
        assert!(p.len() > 50);
        let _ = std::f64::consts::FRAC_PI_2;
    }
}
