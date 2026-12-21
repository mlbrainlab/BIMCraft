//! Turns the model into drawing primitives for each kind of drawing (plan, elevation, section, 3D, sheet).
use crate::geom::*;
use crate::model::*;
use crate::units::*;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug)]
pub enum Shape {
    Line(P2, P2),
    Poly(Vec<P2>),
    Open(Vec<P2>),
    Circle(P2, f64),
    /// `align` (when not centred): 0 hangs from its top left corner, 1 from the middle of its top, 2 from its top right
    Text { p: P2, s: String, h: f64, center: bool, rot: f64, align: u8 },
    /// A picture: its middle, size, turn and which stored picture it shows.
    Image { p: P2, w: f64, h: f64, rot: f64, pic: Id },
    /// A flat piece of a surface that shows a material's picture: its corners, where each of
    /// them lies on the picture (in picture widths and heights; the picture repeats), and
    /// which picture. The piece's colour is the light it stands in.
    Tex { pts: Vec<P2>, uv: Vec<[f32; 2]>, pic: Id },
}
#[derive(Clone, Debug)]
pub struct Prim {
    pub id: Id,
    pub shape: Shape,
    /// 0 = no outline, otherwise pen number 1..16.
    pub pen: u8,
    pub color: [u8; 3],
    pub fill: Option<[u8; 4]>,
    pub dash: bool,
}

/// Printed width of each pen in millimetres (estimated table).
pub fn pen_mm(pen: u8) -> f64 {
    let i = (pen.clamp(1, 16) - 1) as usize;
    PENS.read().ok().and_then(|p| *p).map(|p| p[i]).unwrap_or(PEN_WIDTHS[i])
}
pub const PEN_WIDTHS: [f64; 16] = [0.10, 0.18, 0.25, 0.35, 0.50, 0.70, 1.00, 1.40, 2.00, 2.80, 4.00, 5.00, 6.00, 7.00, 8.00, 10.0];
/// The widths a project sets for itself (Line Weights), when it does.
pub static PENS: std::sync::RwLock<Option<[f64; 16]>> = std::sync::RwLock::new(None);

#[derive(Default, Clone, PartialEq)]
pub struct Hide {
    pub temp_hide: Vec<Id>,
    pub isolate: Vec<Id>,
    pub reveal: bool,
}

type V3 = [f64; 3];
fn dot3(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub3(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn norm3(a: V3) -> V3 {
    let l = dot3(a, a).sqrt().max(1e-12);
    [a[0] / l, a[1] / l, a[2] / l]
}
#[derive(Clone)]
pub struct Face {
    pub id: Id,
    pub pts: Vec<V3>,
    pub color: [u8; 3],
    pub alpha: u8,
    /// the short number of its own material's name (`pattern::key`; 0: that of the element)
    pub mat: u32,
    /// The outline segments to draw; `None` means every side of the face.
    pub edges: Option<Vec<(V3, V3)>>,
    /// where its points lie on its material's picture, when its file says so
    pub uv: Option<crate::model::PictureMap>,
}
impl Face {
    pub fn normal(&self) -> V3 {
        let mut n = [0.0; 3];
        let m = self.pts.len();
        for i in 0..m {
            let (a, b) = (self.pts[i], self.pts[(i + 1) % m]);
            n[0] += (a[1] - b[1]) * (a[2] + b[2]);
            n[1] += (a[2] - b[2]) * (a[0] + b[0]);
            n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        norm3(n)
    }
    pub fn centroid(&self) -> V3 {
        let m = self.pts.len().max(1) as f64;
        let s = self.pts.iter().fold([0.0; 3], |s, p| [s[0] + p[0], s[1] + p[1], s[2] + p[2]]);
        [s[0] / m, s[1] / m, s[2] / m]
    }
}
#[derive(Clone)]
pub struct Solid {
    pub id: Id,
    pub poly: Vec<P2>,
    pub z0: f64,
    pub z1: f64,
    pub color: [u8; 3],
    pub alpha: u8,
}

pub fn bar(a: P2, b: P2, w: f64) -> Vec<P2> {
    let n = (b - a).norm().perp() * (w * 0.5);
    vec![a - n, b - n, b + n, a + n]
}
pub fn solid_faces(s: &Solid, out: &mut Vec<Face>) {
    let p = ccw(s.poly.clone());
    let m = p.len();
    if m < 3 || s.z1 - s.z0 < 1e-9 {
        return;
    }
    let f = |pts: Vec<V3>| Face { mat: 0, uv: None, id: s.id, pts, color: s.color, alpha: s.alpha, edges: None };
    out.push(f(p.iter().map(|q| [q.x, q.y, s.z1]).collect()));
    out.push(f(p.iter().rev().map(|q| [q.x, q.y, s.z0]).collect()));
    for i in 0..m {
        let (a, b) = (p[i], p[(i + 1) % m]);
        out.push(f(vec![[a.x, a.y, s.z0], [b.x, b.y, s.z0], [b.x, b.y, s.z1], [a.x, a.y, s.z1]]));
    }
}
/// One box of a wall: along the wall from `ta` to `tb`, from height `za` to `zb`.
/// `left`/`right` give the height range over which that end is a real edge (a wall end or
/// the side of an opening); `ends` says whether the end faces exist at all.
struct WallBox {
    ta: f64,
    tb: f64,
    za: f64,
    zb: f64,
    left: Option<(f64, f64)>,
    right: Option<(f64, f64)>,
    ends: bool,
}
fn wall_box_faces(id: Id, color: [u8; 3], a: P2, d: P2, n: P2, hw: f64, b: &WallBox, out: &mut Vec<Face>) {
    let pt = |t: f64, s: f64, z: f64| -> V3 {
        let q = a + d * t + n * s;
        [q.x, q.y, z]
    };
    let centre = pt((b.ta + b.tb) * 0.5, 0.0, (b.za + b.zb) * 0.5);
    let clip = |r: Option<(f64, f64)>| r.map(|(lo, hi)| (lo.max(b.za), hi.min(b.zb))).filter(|(lo, hi)| hi - lo > 1e-6);
    let (lv, rv) = (clip(b.left), clip(b.right));
    let mut push = |pts: Vec<V3>, edges: Vec<(V3, V3)>| {
        let mut f = Face { mat: 0, uv: None, id, pts, color, alpha: 255, edges: Some(edges) };
        if dot3(f.normal(), sub3(f.centroid(), centre)) < 0.0 {
            f.pts.reverse();
        }
        out.push(f);
    };
    // the two long sides
    for s in [hw, -hw] {
        let mut edges = vec![(pt(b.ta, s, b.za), pt(b.tb, s, b.za)), (pt(b.ta, s, b.zb), pt(b.tb, s, b.zb))];
        if let Some((lo, hi)) = lv {
            edges.push((pt(b.ta, s, lo), pt(b.ta, s, hi)));
        }
        if let Some((lo, hi)) = rv {
            edges.push((pt(b.tb, s, lo), pt(b.tb, s, hi)));
        }
        push(vec![pt(b.ta, s, b.za), pt(b.tb, s, b.za), pt(b.tb, s, b.zb), pt(b.ta, s, b.zb)], edges);
    }
    // top and bottom
    for z in [b.zb, b.za] {
        let mut edges = vec![(pt(b.ta, hw, z), pt(b.tb, hw, z)), (pt(b.ta, -hw, z), pt(b.tb, -hw, z))];
        if lv.map(|(lo, hi)| lo <= z + 1e-6 && hi >= z - 1e-6).unwrap_or(false) {
            edges.push((pt(b.ta, -hw, z), pt(b.ta, hw, z)));
        }
        if rv.map(|(lo, hi)| lo <= z + 1e-6 && hi >= z - 1e-6).unwrap_or(false) {
            edges.push((pt(b.tb, -hw, z), pt(b.tb, hw, z)));
        }
        push(vec![pt(b.ta, -hw, z), pt(b.tb, -hw, z), pt(b.tb, hw, z), pt(b.ta, hw, z)], edges);
    }
    // the ends
    if b.ends {
        for (t, r) in [(b.ta, lv), (b.tb, rv)] {
            let edges = match r {
                Some((lo, hi)) => vec![(pt(t, -hw, lo), pt(t, hw, lo)), (pt(t, -hw, hi), pt(t, hw, hi)), (pt(t, -hw, lo), pt(t, -hw, hi)), (pt(t, hw, lo), pt(t, hw, hi))],
                None => vec![],
            };
            push(vec![pt(t, -hw, b.za), pt(t, hw, b.za), pt(t, hw, b.zb), pt(t, -hw, b.zb)], edges);
        }
    }
}

/// Six faces of a box given its top and bottom quads, turned to face outwards.
pub fn hexa(id: Id, color: [u8; 3], top: [V3; 4], bot: [V3; 4], out: &mut Vec<Face>) {
    let mut c = [0.0; 3];
    for p in top.iter().chain(bot.iter()) {
        c = [c[0] + p[0] / 8.0, c[1] + p[1] / 8.0, c[2] + p[2] / 8.0];
    }
    let mut quads = vec![top.to_vec(), bot.to_vec()];
    for i in 0..4 {
        let j = (i + 1) % 4;
        quads.push(vec![bot[i], bot[j], top[j], top[i]]);
    }
    for q in quads {
        let mut f = Face { mat: 0, uv: None, id, pts: q, color, alpha: 255, edges: None };
        if dot3(f.normal(), sub3(f.centroid(), c)) < 0.0 {
            f.pts.reverse();
        }
        out.push(f);
    }
}

/// Simple solids (extruded outlines) and extra sloping faces that make up an element in 3D.
pub fn elem_geometry(doc: &Doc, e: &Element) -> (Vec<Solid>, Vec<Face>) {
    crate::kit::finish(doc, e, shape_geometry(doc, e))
}
/// The same before anything is cut out of it or painted.
pub fn shape_geometry(doc: &Doc, e: &Element) -> (Vec<Solid>, Vec<Face>) {
    let (solids, faces) = upright_geometry(doc, e);
    // a leaning wall, and what it carries, tips over (a true shape from a file leans already)
    match doc.lean(e).filter(|_| e.shape.is_none()) {
        Some((by, base)) => (vec![], crate::lean::tipped(by, base, &solids, faces)),
        None => (solids, faces),
    }
}
/// The same standing upright, whatever its wall's lean.
pub fn upright_geometry(doc: &Doc, e: &Element) -> (Vec<Solid>, Vec<Face>) {
    if doc.in_parts(e) {
        return (vec![], vec![]);
    }
    let faced = |solids: Vec<Solid>| {
        let mut faces = vec![];
        solids.iter().for_each(|s| solid_faces(s, &mut faces));
        (solids, faces)
    };
    if let Some(shape) = crate::rails::shape(doc, e) {
        return shape;
    }
    if let Some(solids) = crate::steps::curtain_shape(doc, e) {
        return faced(solids);
    }
    if let Some(faces) = crate::steps::sloped_shape(doc, e) {
        return (vec![], faces);
    }
    if let Some(shape) = crate::steps::profile_roof(doc, e) {
        return shape;
    }
    if e.kind == Kind::Furniture && e.ty.contains("Person") && !e.pts.is_empty() {
        let (z0, z1) = doc.z_range(e);
        let neck = z0 + (z1 - z0) * 0.84;
        let s = |poly, z0, z1, color| Solid { id: e.id, poly, z0, z1, color, alpha: 255 };
        let body = crate::kit::round_pts(p2(0.0, 0.0), 0.5, 12).into_iter().map(|q| e.pts[0] + p2(q.x * e.w, q.y * e.d).rot(e.rot)).collect();
        return faced(vec![s(body, z0, neck, [110, 130, 160]), s(crate::kit::round_pts(e.pts[0], mm(95.0), 10), neck, z1, [224, 190, 160])]);
    }
    if let Some((solids, faces, _)) = crate::kit::kit_geometry(doc, e) {
        return (solids, faces);
    }
    // an element with a true shape (brought in from an original file) shows that instead;
    // the simple solids stay for sections and clash checks, except where the simple solid
    // would be a guess (stairs, railings and generic things known by their shape only)
    let placed = doc.shape_faces(e).filter(|p| !p.is_empty());
    let (solids, faces) = if placed.is_some() && matches!(e.kind, Kind::Stair | Kind::Railing | Kind::Generic) { (vec![], vec![]) } else { plain_geometry(doc, e) };
    match placed {
        Some(placed) => {
            let col = if e.kind == Kind::Window { [236, 234, 228] } else { doc.color_of(e) };
            let shaped = placed.into_iter().map(|(pts, edges, glass, paint, mat, uv)| Face { mat, uv, id: e.id, pts, color: if glass { GLASS } else { paint.unwrap_or(col) }, alpha: if glass { 110 } else { 255 }, edges }).collect();
            (solids, shaped)
        }
        _ => (solids, faces),
    }
}

/// The colour of see-through parts of true shapes.
const GLASS: [u8; 3] = [185, 215, 235];

/// What an element looks like from above when it has a true shape: its upward faces, the
/// lower ones first so the higher ones cover them.
fn shape_plan(c: &mut Ctx, e: &Element, shaded: bool) -> bool {
    own_symbol(c, e, shaded) || shape_above(c, e, shaded)
}
/// The plan symbol its family gives it, when there is one.
fn own_symbol(c: &mut Ctx, e: &Element, shaded: bool) -> bool {
    // (cut at the plan's own height: what the cut goes through in its shape, such as a frame)
    let cut = c.doc.elev(c.v.level) + c.v.cut.unwrap_or(crate::model::PLAN_CUT);
    let Some((marks, both)) = c.doc.plan_marks_at(e, Some(cut)) else { return false };
    if both {
        shape_above(c, e, shaded);
    }
    for k in marks.iter().filter(|k| k.shows_at(c.v.detail)) {
        let pts: Vec<P2> = k.pts.iter().map(|p| p2(p[0], p[1])).collect();
        let fill = k.fill.map(|f| [f[0], f[1], f[2], 255]);
        let shape = if k.closed { Shape::Poly(pts) } else { Shape::Open(pts) };
        c.push(e.id, shape, k.pen, BLACK, fill.filter(|_| k.closed), k.dash);
    }
    true
}
fn shape_above(c: &mut Ctx, e: &Element, shaded: bool) -> bool {
    let Some(mut placed) = c.doc.shape_faces(e) else { return false };
    for (f, more) in placed.iter_mut().zip(c.doc.round_edges(e, [0.0, 0.0, -1.0], 0.2)) {
        f.1.get_or_insert_with(Vec::new).extend(more);
    }
    let own = c.doc.color_of(e);
    let mut tops: Vec<(f64, Vec<P2>, Option<Vec<(P2, P2)>>, [u8; 4])> = vec![];
    for (pts, edges, _, paint, _, _) in placed {
        let col = paint.unwrap_or(own);
        let fill = if shaded { [col[0], col[1], col[2], 255] } else { [255, 255, 255, 255] };
        let f = Face { mat: 0, uv: None, id: e.id, pts, color: col, alpha: 255, edges: None };
        if f.normal()[2] < 0.2 {
            continue;
        }
        let flat = |p: &V3| p2(p[0], p[1]);
        tops.push((f.centroid()[2], f.pts.iter().map(flat).collect(), edges.map(|l| l.iter().map(|(a, b)| (flat(a), flat(b))).collect()), fill));
    }
    if tops.is_empty() {
        return false;
    }
    tops.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let made = e.shape.as_ref().is_some_and(|s| s.family);
    let mut waiting: Vec<(P2, P2)> = vec![];
    for i in 0..tops.len() {
        let (z, pts, edges, fill) = tops[i].clone();
        match edges {
            None => c.push(e.id, Shape::Poly(pts), 1, BLACK, Some(fill), false),
            Some(lines) => {
                c.push(e.id, Shape::Poly(pts), 0, BLACK, Some(fill), false);
                waiting.extend(lines.into_iter().filter(|(a, b)| a.dist(*b) > 1e-6));
                // (the pieces of a round edge are at one height; together they are one line,
                // which stays in sight however small it gets)
                if made && tops.get(i + 1).is_some_and(|n| (n.0 - z).abs() < 1e-4) {
                    continue;
                }
                for l in if made { chained(std::mem::take(&mut waiting)) } else { waiting.drain(..).map(|(a, b)| vec![a, b]).collect() } {
                    if l.len() == 2 {
                        c.line(e.id, l[0], l[1], 1);
                    } else {
                        c.push(e.id, Shape::Open(l), 1, BLACK, None, false);
                    }
                }
            }
        }
    }
    true
}
/// Lines that begin where another ends, put together into longer ones.
fn chained(mut l: Vec<(P2, P2)>) -> Vec<Vec<P2>> {
    let mut out = vec![];
    while let Some((a, b)) = l.pop() {
        let mut p = vec![a, b];
        loop {
            let (first, last) = (p[0], p[p.len() - 1]);
            if let Some(i) = l.iter().position(|(a, b)| a.dist(last) < 1e-5 || b.dist(last) < 1e-5) {
                let (a, b) = l.swap_remove(i);
                p.push(if a.dist(last) < 1e-5 { b } else { a });
            } else if let Some(i) = l.iter().position(|(a, b)| a.dist(first) < 1e-5 || b.dist(first) < 1e-5) {
                let (a, b) = l.swap_remove(i);
                p.insert(0, if a.dist(first) < 1e-5 { b } else { a });
            } else {
                break;
            }
        }
        out.push(p);
    }
    out
}

fn plain_geometry(doc: &Doc, e: &Element) -> (Vec<Solid>, Vec<Face>) {
    use Kind::*;
    let mut solids = vec![];
    let mut faces = vec![];
    let (z0, z1) = doc.z_range(e);
    let col = doc.color_of(e);
    let mut add = |poly: Vec<P2>, a: f64, b: f64, color: [u8; 3], alpha: u8| solids.push(Solid { id: e.id, poly, z0: a, z1: b, color, alpha });
    match e.kind {
        Wall | CurtainWall if e.pts.len() >= 2 => {
            let (a, b) = (e.pts[0], e.pts[1]);
            let len = a.dist(b);
            if len < 1e-6 {
                return (solids, faces);
            }
            let d = (b - a).norm();
            if e.kind == CurtainWall && e.bare {
                // its panels and mullions are things of their own
            } else if e.kind == CurtainWall {
                add(bar(a, b, mm(25.0)), z0, z1, col, 110);
                let n = doc.curtain_divisions(e, len);
                let sp = len / n as f64;
                for i in 0..=n {
                    let c = a + d * (len * i as f64 / n as f64);
                    add(rect_pts(c, mm(60.0), mm(150.0), d.angle()), z0, z1, [90, 95, 100], 255);
                }
                let rows = ((z1 - z0) / sp).round().max(1.0) as usize;
                for i in 0..=rows {
                    let z = z0 + (z1 - z0) * i as f64 / rows as f64;
                    add(bar(a, b, mm(150.0)), (z - mm(30.0)).max(z0), (z + mm(30.0)).min(z1), [90, 95, 100], 255);
                }
            } else {
                let mut ops: Vec<(f64, f64, f64, f64)> = doc
                    .elems
                    .iter()
                    .filter(|x| x.host == Some(e.id) && matches!(x.kind, Door | Window) && !x.pts.is_empty())
                    .map(|x| {
                        let (b0, b1) = doc.z_range(x);
                        ((x.pts[0].x - x.w * 0.5).max(0.0), (x.pts[0].x + x.w * 0.5).min(len), b0.max(z0), b1.min(z1))
                    })
                    .filter(|o| o.1 > o.0)
                    .collect();
                ops.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap());
                // The wall is cut into boxes around its openings. Each box says which of its
                // edges are real outlines, so joints between boxes do not show as lines.
                let hw = e.w * 0.5;
                let n = d.perp();
                let mut cur = 0.0;
                let mut prev: Option<(f64, f64)> = None;
                let mut boxes: Vec<WallBox> = vec![];
                for (t0, t1, zb, zt) in ops {
                    let t0 = t0.max(cur);
                    if t1 <= t0 {
                        continue;
                    }
                    boxes.push(WallBox { ta: cur, tb: t0, za: z0, zb: z1, left: Some(prev.unwrap_or((z0, z1))), right: Some((zb, zt)), ends: true });
                    boxes.push(WallBox { ta: t0, tb: t1, za: z0, zb, left: None, right: None, ends: false });
                    boxes.push(WallBox { ta: t0, tb: t1, za: zt, zb: z1, left: None, right: None, ends: false });
                    prev = Some((zb, zt));
                    cur = t1;
                }
                boxes.push(WallBox { ta: cur, tb: len, za: z0, zb: z1, left: Some(prev.unwrap_or((z0, z1))), right: Some((z0, z1)), ends: true });
                for bx in boxes {
                    if bx.tb - bx.ta > 1e-6 && bx.zb - bx.za > 1e-6 {
                        add(bar(a + d * bx.ta, a + d * bx.tb, e.w), bx.za, bx.zb, col, 255);
                        wall_box_faces(e.id, col, a, d, n, hw, &bx, &mut faces);
                    }
                }
                // faces were made by hand above; keep the solids for sections and clash checks only
                return (solids, faces);
            }
        }
        Door | Window => {
            if let Some((c, d, _n, _hw)) = doc.hosted_frame(e) {
                let (t, alpha, color) = if e.kind == Door { (mm(45.0), 255, col) } else { (mm(24.0), 120, col) };
                add(bar(c - d * (e.w * 0.5), c + d * (e.w * 0.5), t), z0, z1, color, alpha);
            }
        }
        Floor | Topo | Ceiling if e.pts.len() >= 3 => add(e.pts.clone(), z0, z1, col, 255),
        Roof if e.pts.len() >= 3 => {
            let parts = crate::roof::parts(e);
            if parts.is_empty() {
                add(e.pts.clone(), z0, z1, col, 255);
            } else {
                let base = ccw(e.pts.clone());
                faces.push(Face { mat: 0, uv: None, id: e.id, pts: base.iter().rev().map(|q| [q.x, q.y, z0]).collect(), color: col, alpha: 255, edges: None });
                let m = base.len();
                for i in 0..m {
                    let (a, b) = (base[i], base[(i + 1) % m]);
                    faces.push(Face { mat: 0, uv: None, id: e.id, pts: vec![[a.x, a.y, z0], [b.x, b.y, z0], [b.x, b.y, z1], [a.x, a.y, z1]], color: col, alpha: 255, edges: None });
                }
                for part in parts {
                    faces.push(Face { mat: 0, uv: None, id: e.id, pts: part.pts.iter().map(|(q, h)| [q.x, q.y, z1 + h]).collect(), color: col, alpha: 255, edges: None });
                }
            }
        }
        Column | StructColumn | Foundation | Furniture | Plumbing | MechEquip | AirTerminal | Sprinkler | Light | ElecFixture | ElecEquip | Generic if !e.pts.is_empty() => {
            add(rect_pts(e.pts[0], e.w, e.d.max(0.05), e.rot), z0, z1.max(z0 + 0.05), col, 255);
        }
        SiteComp if !e.pts.is_empty() => {
            if e.ty.contains("Tree") {
                add(rect_pts(e.pts[0], mm(300.0), mm(300.0), 0.0), z0, z0 + e.h * 0.4, [110, 80, 50], 255);
                let oct: Vec<P2> = (0..8).map(|i| e.pts[0] + p2(e.w * 0.5, 0.0).rot(i as f64 * std::f64::consts::FRAC_PI_4)).collect();
                add(oct, z0 + e.h * 0.4, z0 + e.h, col, 255);
            } else {
                add(rect_pts(e.pts[0], e.w, e.d, e.rot), z0, z0 + mm(20.0), [235, 235, 235], 255);
            }
        }
        Beam | WallFooting | Duct | Pipe | CableTray | Conduit if e.pts.len() >= 2 => add(bar(e.pts[0], e.pts[1], e.w.max(0.02)), z0, z1.max(z0 + 0.02), col, 255),
        Stair if e.pts.len() >= 2 => {
            let c = doc.stair_calc(e);
            // (a straight stair is solid down to the floor; one that turns can be walked under)
            let turns = e.pts.len() > 2;
            let plan = doc.stair_plan(e);
            for t in plan.treads {
                let top = z0 + t.step as f64 * c.riser;
                let low = if turns { (top - c.riser - mm(crate::stairs::UNDER)).max(z0) } else { z0 };
                add(t.poly, low, top, col, 255);
            }
            if let Some((p, r)) = plan.post {
                add(crate::kit::round_pts(p, r, 16), z0, z1 + mm(1000.0), col, 255);
            }
        }
        Ramp | Brace if e.pts.len() >= 2 => {
            let (a, b) = (e.pts[0], e.pts[1]);
            let n = (b - a).norm().perp() * (e.w * 0.5);
            let (ta, tb) = if e.kind == Ramp { (z0, z1) } else { (z0 + e.h * 0.5, z1 + e.h * 0.5) };
            let top = [[(a - n).x, (a - n).y, ta], [(b - n).x, (b - n).y, tb], [(b + n).x, (b + n).y, tb], [(a + n).x, (a + n).y, ta]];
            let bot = top.map(|p| [p[0], p[1], p[2] - e.h.max(0.05)]);
            hexa(e.id, col, top, bot, &mut faces);
        }
        Railing if e.pts.len() >= 2 => {
            let (a, b) = (e.pts[0], e.pts[1]);
            let len = a.dist(b);
            let d = (b - a).norm();
            add(bar(a, b, mm(50.0)), z1 - mm(50.0), z1, col, 255);
            let n = (len / mm(1200.0)).ceil().max(1.0) as usize;
            for i in 0..=n {
                add(rect_pts(a + d * (len * i as f64 / n as f64), mm(40.0), mm(40.0), d.angle()), z0, z1, col, 255);
            }
            // balusters at the type's spacing (140 mm / 5 1/2" in the original's default railing)
            if e.d > mm(40.0) {
                let nb = ((len / e.d).floor() as usize).min(400);
                for i in 1..nb {
                    add(rect_pts(a + d * (e.d * i as f64), mm(20.0), mm(20.0), d.angle()), z0 + mm(100.0), z1 - mm(50.0), col, 255);
                }
                add(bar(a, b, mm(30.0)), z0 + mm(70.0), z0 + mm(100.0), col, 255);
            } else {
                add(bar(a, b, mm(12.0)), z0 + mm(100.0), z1 - mm(150.0), [185, 215, 235], 110);
            }
        }
        _ => {}
    }
    for s in &solids {
        solid_faces(s, &mut faces);
    }
    (solids, faces)
}

/// Hatch lines across a polygon.
pub fn hatch(poly: &[P2], spacing: f64, angle: f64) -> Vec<(P2, P2)> {
    let r: Vec<P2> = poly.iter().map(|p| p.rot(-angle)).collect();
    let (lo, hi) = r.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
    let mut out = vec![];
    if spacing <= 1e-9 || (hi - lo) / spacing > 2000.0 {
        return out;
    }
    let mut y = (lo / spacing).ceil() * spacing + 1e-7;
    let m = r.len();
    while y < hi {
        let mut xs = vec![];
        for i in 0..m {
            let (a, b) = (r[i], r[(i + 1) % m]);
            if (a.y > y) != (b.y > y) {
                xs.push(a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for c in xs.chunks(2) {
            if c.len() == 2 {
                out.push((p2(c[0], y).rot(angle), p2(c[1], y).rot(angle)));
            }
        }
        y += spacing;
    }
    out
}

pub fn model_bbox(doc: &Doc) -> (P2, P2) {
    let mut lo = p2(f64::MAX, f64::MAX);
    let mut hi = p2(f64::MIN, f64::MIN);
    for e in doc.elems.iter().filter(|e| !e.kind.is_anno() && e.kind != Kind::Topo && e.kind.geo() != Geo::Hosted) {
        for p in &e.pts {
            lo = p2(lo.x.min(p.x), lo.y.min(p.y));
            hi = p2(hi.x.max(p.x), hi.y.max(p.y));
        }
    }
    if lo.x > hi.x {
        (p2(-20.0, -15.0), p2(20.0, 15.0))
    } else {
        (lo, hi)
    }
}
/// Where an elevation's marker sits in plan.
pub fn elevation_marker(doc: &Doc, v: &View) -> P2 {
    let (lo, hi) = model_bbox(doc);
    let c = lo.lerp(hi, 0.5);
    let d = p2(v.dir.cos(), v.dir.sin());
    let reach = (hi.x - lo.x) * 0.5 * d.x.abs() + (hi.y - lo.y) * 0.5 * d.y.abs();
    c - d * (reach + 14.0)
}

pub struct Ctx<'a> {
    pub doc: &'a Doc,
    pub v: &'a View,
    pub out: Vec<Prim>,
    /// One printed millimetre in drawing feet.
    pub pm: f64,
}
pub const BLACK: [u8; 3] = [0, 0, 0];
/// The grey of existing things and the blue of temporary ones where a phase filter draws
/// them differently (estimated).
const PHASE_GREY: [u8; 3] = [127, 127, 127];
const PHASE_BLUE: [u8; 3] = [0, 0, 255];
/// The grey of parts shown from linked files.
const LINKED: [u8; 3] = [165, 165, 165];
impl<'a> Ctx<'a> {
    pub fn push(&mut self, id: Id, shape: Shape, pen: u8, color: [u8; 3], fill: Option<[u8; 4]>, dash: bool) {
        self.out.push(Prim { id, shape, pen, color, fill, dash });
    }
    pub fn line(&mut self, id: Id, a: P2, b: P2, pen: u8) {
        self.push(id, Shape::Line(a, b), pen, BLACK, None, false);
    }
    pub fn cline(&mut self, id: Id, a: P2, b: P2, pen: u8, color: [u8; 3], dash: bool) {
        self.push(id, Shape::Line(a, b), pen, color, None, dash);
    }
    pub fn poly(&mut self, id: Id, pts: Vec<P2>, pen: u8, fill: Option<[u8; 4]>) {
        self.push(id, Shape::Poly(pts), pen, BLACK, fill, false);
    }
    pub fn text(&mut self, id: Id, p: P2, s: &str, h_mm: f64, center: bool, rot: f64) {
        let h = h_mm * self.pm;
        for (i, l) in s.split('\n').enumerate() {
            let o = p2(0.0, -(i as f64) * h * 1.45).rot(rot);
            self.push(id, Shape::Text { p: p + o, s: l.to_string(), h, center, rot, align: 0 }, 1, BLACK, None, false);
        }
    }
    pub fn arrow(&mut self, id: Id, a: P2, b: P2, pen: u8) {
        self.line(id, a, b, pen);
        let d = (b - a).norm();
        let s = 2.5 * self.pm;
        self.poly(id, vec![b, b - d * s + d.perp() * (s * 0.4), b - d * s - d.perp() * (s * 0.4)], pen, Some([0, 0, 0, 255]));
    }
}

pub fn visible(v: &View, hide: &Hide, e: &Element) -> bool {
    if !hide.isolate.is_empty() && !hide.isolate.contains(&e.id) {
        return false;
    }
    if hide.temp_hide.contains(&e.id) || !v.in_phase(e) {
        return false;
    }
    hide.reveal || (!v.hidden_kinds.contains(&e.kind) && !v.hidden_elems.contains(&e.id))
}

/// The part of a segment inside a box, if any.
pub fn clip_seg(a: P2, b: P2, lo: P2, hi: P2) -> Option<(P2, P2)> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-d.x, a.x - lo.x), (d.x, hi.x - a.x), (-d.y, a.y - lo.y), (d.y, hi.y - a.y)] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
    }
    if t0 > t1 { None } else { Some((a + d * t0, a + d * t1)) }
}

/// The part of an outline inside a box.
fn clip_poly(pts: &[P2], lo: P2, hi: P2) -> Vec<P2> {
    let mut cur: Vec<P2> = pts.to_vec();
    // each side of the box: which axis, where, and whether inside is below or above it
    for (axis, at, below) in [(0, lo.x, false), (0, hi.x, true), (1, lo.y, false), (1, hi.y, true)] {
        if cur.len() < 3 {
            return vec![];
        }
        let val = |q: P2| if axis == 0 { q.x } else { q.y };
        let inside = |q: P2| if below { val(q) <= at } else { val(q) >= at };
        let mut next = Vec::with_capacity(cur.len() + 4);
        for i in 0..cur.len() {
            let (p, q) = (cur[i], cur[(i + 1) % cur.len()]);
            let (ip, iq) = (inside(p), inside(q));
            if ip {
                next.push(p);
            }
            if ip != iq {
                let t = (at - val(p)) / (val(q) - val(p));
                next.push(p + (q - p) * t);
            }
        }
        cur = next;
    }
    cur
}

/// Cuts a drawing to its crop box: what lies outside is left out, what crosses the box is cut
/// at it.
pub fn clip_prims(prims: Vec<Prim>, lo: P2, hi: P2) -> Vec<Prim> {
    let inside = |q: P2| q.x >= lo.x && q.x <= hi.x && q.y >= lo.y && q.y <= hi.y;
    let mut out = Vec::with_capacity(prims.len());
    for mut p in prims {
        match &p.shape {
            Shape::Line(a, b) => {
                if let Some((a2, b2)) = clip_seg(*a, *b, lo, hi) {
                    p.shape = Shape::Line(a2, b2);
                    out.push(p);
                }
            }
            Shape::Poly(pts) => {
                if pts.iter().all(|q| inside(*q)) {
                    out.push(p);
                    continue;
                }
                // a shape that crosses the box: its fill is cut, and its outline is drawn
                // edge by edge so that no line runs along the box
                let cut = clip_poly(pts, lo, hi);
                if cut.len() >= 3 && p.fill.is_some() {
                    out.push(Prim { id: p.id, shape: Shape::Poly(cut), pen: 0, color: p.color, fill: p.fill, dash: false });
                }
                if p.pen > 0 {
                    for i in 0..pts.len() {
                        if let Some((a, b)) = clip_seg(pts[i], pts[(i + 1) % pts.len()], lo, hi) {
                            out.push(Prim { id: p.id, shape: Shape::Line(a, b), pen: p.pen, color: p.color, fill: None, dash: p.dash });
                        }
                    }
                }
            }
            Shape::Open(pts) => {
                for w in pts.windows(2) {
                    if let Some((a, b)) = clip_seg(w[0], w[1], lo, hi) {
                        out.push(Prim { id: p.id, shape: Shape::Line(a, b), pen: p.pen, color: p.color, fill: None, dash: p.dash });
                    }
                }
            }
            Shape::Circle(c, _) | Shape::Text { p: c, .. } | Shape::Image { p: c, .. } => {
                if inside(*c) {
                    out.push(p);
                }
            }
            Shape::Tex { pts, .. } => {
                if pts.iter().all(|q| inside(*q)) {
                    out.push(p);
                }
            }
        }
    }
    out
}

pub fn view_prims(doc: &Doc, v: &View, hide: &Hide) -> Vec<Prim> {
    let ready = crate::views::prepared(doc, v);
    let v = ready.as_ref().unwrap_or(v);
    let mut c = Ctx { doc, v, out: vec![], pm: v.scale.max(1.0) * MM };
    match v.kind {
        ViewKind::ThreeD if v.kit.eye.is_some() => crate::look::camera(&mut c, hide),
        ViewKind::Plan | ViewKind::Ceiling => plan(&mut c, hide),
        ViewKind::Elevation | ViewKind::Section | ViewKind::ThreeD => projected(&mut c, hide),
        ViewKind::Sheet => sheet(&mut c),
        ViewKind::Schedule => schedule_prims(&mut c, p2(0.0, 0.0)),
        ViewKind::Drafting | ViewKind::Legend => {}
    }
    // a drawing with a crop box shows only what lies inside it; notes are not cut
    if let Some((lo, hi)) = v.crop {
        if matches!(v.kind, ViewKind::Plan | ViewKind::Ceiling | ViewKind::Elevation | ViewKind::Section | ViewKind::ThreeD) {
            let all = std::mem::take(&mut c.out);
            c.out = clip_prims(all, lo, hi);
        }
    }
    // things a phase filter draws differently: existing ones thin and grey, demolished ones
    // dashed, temporary ones dashed and blue
    if v.phase != 0 && v.phase_shows().contains(&2) {
        let looks: HashMap<Id, u8> = doc.elems.iter().filter_map(|e| Some((e.id, v.phase_look(e))).filter(|l| l.1 != 0)).collect();
        if !looks.is_empty() {
            for p in &mut c.out {
                match looks.get(&p.id) {
                    Some(1) => {
                        p.color = PHASE_GREY;
                        p.pen = p.pen.min(1);
                        if let Some(f) = &mut p.fill {
                            // (fills fade toward white)
                            *f = [f[0] / 2 + 128, f[1] / 2 + 128, f[2] / 2 + 128, f[3]];
                        }
                    }
                    Some(2) => {
                        p.dash = true;
                        p.pen = p.pen.min(1);
                        p.fill = None;
                    }
                    Some(3) => {
                        p.dash = true;
                        p.color = PHASE_BLUE;
                        p.pen = p.pen.min(1);
                        p.fill = None;
                    }
                    _ => {}
                }
            }
        }
    }
    crate::views::under_notes(&mut c, hide);
    annotations(&mut c, hide);
    if !v.looks.is_empty() || !v.kind_looks.is_empty() {
        let mut looks: HashMap<Id, &Look> = HashMap::new();
        let half = doc.setting_num("Halftone / Underlay", "Halftone brightness (%)", 1, 50.0).clamp(0.0, 100.0) / 100.0;
        if !v.kind_looks.is_empty() {
            looks.extend(doc.elems.iter().filter_map(|e| Some((e.id, v.kind_looks.iter().find(|l| l.0 == e.kind).map(|l| &l.1)?))));
        }
        // (what is set for one element counts before what is set for its category)
        looks.extend(v.looks.iter().map(|l| (l.0, &l.1)));
        for p in &mut c.out {
            let Some(l) = looks.get(&p.id) else { continue };
            if let Some(color) = l.line {
                p.color = color;
            }
            if let (Some(f), Some(fill)) = (l.fill, p.fill.as_mut()) {
                *fill = [f[0], f[1], f[2], 255];
            }
            if l.pen > 0 && p.pen > 0 {
                p.pen = l.pen.min(16);
            }
            if l.half {
                let k = half;
                let pale = |x: u8| (x as f64 + (255.0 - x as f64) * k) as u8;
                p.color = p.color.map(pale);
                if let Some(f) = &mut p.fill {
                    *f = [pale(f[0]), pale(f[1]), pale(f[2]), f[3]];
                }
            }
        }
    }
    if hide.reveal {
        for p in &mut c.out {
            let hidden = v.hidden_elems.contains(&p.id) || doc.get(p.id).map(|e| v.hidden_kinds.contains(&e.kind)).unwrap_or(false);
            if hidden {
                p.color = [200, 0, 160];
            }
        }
    }
    c.out
}

fn wall_rect(a: P2, b: P2, hw: f64, ea: f64, eb: f64) -> Vec<P2> {
    let d = (b - a).norm();
    let n = d.perp() * hw;
    let (a, b) = (a - d * ea, b + d * eb);
    vec![a - n, b - n, b + n, a + n]
}


fn plan(c: &mut Ctx, hide: &Hide) {
    use Kind::*;
    let doc = c.doc;
    let v = c.v;
    let ceiling = v.kind == ViewKind::Ceiling;
    let shaded = v.style >= 2;
    let wire = v.style == 0;
    let pm = c.pm;
    // a plan shows what belongs to its level, and what stands on another level but reaches
    // into the slice between this level and the top of its view range (split levels, tall walls)
    // where the plan is cut
    let base = doc.elev(v.level);
    let cut = base + v.cut.unwrap_or(if ceiling { crate::model::CEILING_CUT } else { crate::model::PLAN_CUT });
    // (a plan of an opened project shows what its view range takes in, from its view depth
    // up to its top, its own level's things too; a ceiling plan looks up from its cut to its
    // view depth, the level above unless it says)
    let range = v.range;
    let (lo, hi) = match (ceiling, range) {
        (false, Some([top, bottom, depth])) => (base + depth.min(bottom) + 0.05, base + top),
        (false, None) => (base + 0.05, base + crate::model::PLAN_TOP),
        (true, Some([top, _, depth])) => (cut, base + top.max(depth)),
        (true, None) => (cut, doc.level_above(v.level).map_or(base + crate::model::UNLIMITED, |l| l.elev)),
    };
    let in_slice = |e: &Element| -> bool {
        if e.level == v.level {
            if (range.is_none() && !ceiling) || e.kind.is_anno() || e.pts.is_empty() || (ceiling && e.kind == Kind::Ceiling) {
                return true;
            }
            // (its own level's floors end at the level: touching the range is in it; a
            // ceiling plan shows what reaches up past its cut)
            let (z0, z1) = doc.z_range(e);
            return z0 < hi && z1 > lo - if ceiling { 0.0 } else { 0.1 };
        }
        if e.kind.is_anno() || e.pts.is_empty() {
            return false;
        }
        let (z0, z1) = doc.z_range(e);
        (z0 < hi && z1 > lo) || (z0 >= lo && z0 < hi) || crate::views::in_region(doc, v, e, z0, z1)
    };
    let on_level = |e: &Element| -> bool {
        match e.kind.geo() {
            Geo::Hosted => e.host.and_then(|h| doc.get(h)).map(|h| in_slice(h)).unwrap_or(false),
            _ => in_slice(e),
        }
    };
    // parts shown from linked files: thin grey outlines under everything else
    for e in doc.elems.iter().filter(|e| e.faint() && on_level(e) && visible(v, hide, e)) {
        if e.pts.len() >= 2 && matches!(e.kind, Wall | CurtainWall) {
            c.push(e.id, Shape::Poly(bar(e.pts[0], e.pts[1], e.w.max(0.05))), 1, LINKED, None, false);
        }
    }
    let es: Vec<&Element> = doc.elems.iter().filter(|e| !e.kind.is_anno() && !e.faint() && on_level(e) && visible(v, hide, e) && !doc.in_parts(e)).collect();
    // a leaning wall shows where the plan's cut meets it
    let tipped: Vec<Element> = es
        .iter()
        .filter(|e| matches!(e.kind, Wall | CurtainWall) && e.shape.is_none())
        .filter_map(|e| {
            let by = doc.lean_at(e, cut);
            (by.len() > 1e-9).then(|| {
                let mut t = (*e).clone();
                t.pts.iter_mut().for_each(|p| *p = *p + by);
                t
            })
        })
        .collect();
    let es: Vec<&Element> = if tipped.is_empty() { es } else { es.into_iter().map(|e| tipped.iter().find(|t| t.id == e.id).unwrap_or(e)).collect() };
    let tint = |k: Kind, a: u8| -> Option<[u8; 4]> {
        let col = k.color();
        Some([col[0], col[1], col[2], a])
    };
    let mut looks = crate::pattern::Looks::new(doc, v.scale);
    // ground and slabs first
    for e in es.iter().filter(|e| matches!(e.kind, Topo | Floor) && e.pts.len() >= 3 && !ceiling) {
        if crate::views::plan_ground(c, e, shaded) {
            continue;
        }
        let fill = if shaded { tint(e.kind, 255) } else { None };
        c.push(e.id, Shape::Poly(e.pts.clone()), 1, if e.kind == Topo { [90, 130, 70] } else { BLACK }, fill, e.kind == Topo);
        if e.kind == Floor && !wire {
            looks.from_above(e, &e.pts, &mut c.out);
        }
    }
    for e in es.iter().filter(|e| e.kind == Ceiling && e.pts.len() >= 3 && ceiling) {
        c.poly(e.id, e.pts.clone(), 2, if shaded { tint(Ceiling, 255) } else { None });
        if e.ty.contains("Grid") {
            for ang in [0.0, std::f64::consts::FRAC_PI_2] {
                for (a, b) in hatch(&e.pts, mm(600.0), ang) {
                    c.cline(e.id, a, b, 1, [120, 120, 120], false);
                }
            }
        }
    }
    for e in es.iter().filter(|e| e.kind == Roof && e.pts.len() >= 3) {
        c.poly(e.id, e.pts.clone(), 3, if shaded { tint(Roof, 255) } else { None });
        if !e.prop("Profile").is_empty() && e.pts.len() == 4 {
            // a roof drawn by its profile: its ridge, or an arrow up the slope
            let (a, b) = (e.pts[0].lerp(e.pts[3], 0.5), e.pts[1].lerp(e.pts[2], 0.5));
            if e.prop("Profile") == "Shed" {
                c.arrow(e.id, e.pts[0].lerp(e.pts[1], 0.5).lerp(a.lerp(b, 0.5), 0.5), e.pts[3].lerp(e.pts[2], 0.5).lerp(a.lerp(b, 0.5), 0.5), 1);
            } else {
                c.line(e.id, a, b, 1);
            }
            continue;
        }
        for part in crate::roof::parts(e).into_iter().filter(|p| !p.gable) {
            c.push(e.id, Shape::Poly(part.pts.into_iter().map(|p| p.0).collect()), 1, BLACK, None, false);
        }
    }
    // walls: outlines first, then fills so that joined walls clean up
    let walls: Vec<&&Element> = es.iter().filter(|e| e.kind == Wall && e.pts.len() >= 2 && e.pts[0].dist(e.pts[1]) > 1e-6).collect();
    let delta = pen_mm(5) * pm * 0.5;
    let mut fills = vec![];
    for w in &walls {
        let (a, b) = (w.pts[0], w.pts[1]);
        let hw = w.w * 0.5;
        if crate::views::plan_wall(c, w, shaded) {
            continue;
        }
        let ext = |end: P2, other_end: P2| -> f64 {
            let mut x: f64 = 0.0;
            if (w.prop("Start Join") == "None" && end == a) || (w.prop("End Join") == "None" && end == b) {
                return x;
            }
            for o in &walls {
                if o.id == w.id || w.ids_in("Not Joined").contains(&o.id) {
                    continue;
                }
                let parallel = ((o.pts[1] - o.pts[0]).norm().cross((end - other_end).norm())).abs() < 0.05;
                if !parallel && (o.pts[0].dist(end) < 0.05 || o.pts[1].dist(end) < 0.05) {
                    x = x.max(o.w * 0.5);
                }
            }
            x
        };
        let (ea, eb) = (ext(a, b), ext(b, a));
        c.push(w.id, Shape::Poly(wall_rect(a, b, hw, ea, eb)), 5, BLACK, None, w.demolished);
        if !wire {
            let col = if shaded { doc.color_of(w) } else if v.detail == 0 { [255, 255, 255] } else { [232, 232, 232] };
            fills.push(Prim { id: w.id, shape: Shape::Poly(wall_rect(a, b, (hw - delta).max(hw * 0.2), ea - delta, eb - delta)), pen: 0, color: BLACK, fill: Some([col[0], col[1], col[2], 255]), dash: false });
        }
    }
    c.out.extend(fills);
    if v.detail >= 1 {
        for w in walls.iter().filter(|w| !wire && v.kit.profiles.iter().all(|p| p.0 != w.id)) {
            looks.cut(w, &bar(w.pts[0], w.pts[1], w.w), &mut c.out);
        }
        for w in &walls {
            if w.w > mm(140.0) {
                let (a, b) = (w.pts[0], w.pts[1]);
                let n = (b - a).norm().perp() * (w.w * 0.5 - mm(20.0).min(w.w * 0.15));
                c.cline(w.id, a + n, b + n, 1, [90, 90, 90], false);
                c.cline(w.id, a - n, b - n, 1, [90, 90, 90], false);
            }
        }
    }
    for e in es.iter().filter(|e| e.kind == CurtainWall && e.pts.len() >= 2) {
        let (a, b) = (e.pts[0], e.pts[1]);
        c.poly(e.id, bar(a, b, e.w.max(mm(50.0))), 3, Some([190, 220, 240, 255]));
        if e.bare {
            // its mullions are things of their own and draw themselves
            continue;
        }
        let len = a.dist(b);
        let n = doc.curtain_divisions(e, len);
        let d = (b - a).norm();
        // (its own grid lines, where it has some)
        let own: Vec<f64> = e.prop("Columns (mm)").split_whitespace().filter_map(|s| s.parse::<f64>().ok()).map(mm).filter(|x| *x > 1e-3 && *x < len).chain([0.0, len]).collect();
        for at in if own.len() > 2 { own } else { (0..=n).map(|i| len * i as f64 / n as f64).collect() } {
            let q = a + d * at;
            c.line(e.id, q - d.perp() * mm(90.0), q + d.perp() * mm(90.0), 4);
        }
    }
    // doors and windows cut the wall where the plan's cut goes through their opening (a
    // ceiling plan, cut above the doors, shows the wall running on over them)
    for e in es.iter().filter(|e| matches!(e.kind, Door | Window)) {
        let (z0, z1) = doc.z_range(e);
        if !(z0 < cut && z1 > cut) {
            continue;
        }
        let Some((cp, d, n, hw)) = doc.hosted_frame(e) else { continue };
        let cp = cp + doc.lean_at(e, cut);
        let half = e.w * 0.5;
        let g = hw + delta * 2.0;
        c.push(e.id, Shape::Poly(vec![cp - d * half - n * g, cp + d * half - n * g, cp + d * half + n * g, cp - d * half + n * g]), 0, BLACK, Some([255, 255, 255, 255]), false);
        c.line(e.id, cp - d * half - n * hw, cp - d * half + n * hw, 4);
        c.line(e.id, cp + d * half - n * hw, cp + d * half + n * hw, 4);
        if !ceiling && own_symbol(c, e, shaded) {
            // a window's family draws only itself: the faces of the wall below it, seen past the
            // cut, run across its opening as in the original's plans
            if e.kind == Window {
                for s in [-1.0, 1.0] {
                    c.line(e.id, cp - d * half + n * (hw * s), cp + d * half + n * (hw * s), 1);
                }
            }
            continue;
        }
        if e.kind == Window || ceiling {
            for s in [-1.0, 1.0] {
                c.line(e.id, cp - d * half + n * (hw * s), cp + d * half + n * (hw * s), 2);
            }
            if e.kind == Window {
                for s in [-0.12, 0.12] {
                    c.line(e.id, cp - d * half + n * (hw * s), cp + d * half + n * (hw * s), 1);
                }
            }
        } else {
            let side = if e.flip2 { -1.0 } else { 1.0 };
            let open = n * side;
            let leaf = |hinge: P2, toward: P2, r: f64, c: &mut Ctx| {
                c.line(e.id, hinge, hinge + open * r, 3);
                let a0 = open.angle();
                let mut da = toward.angle() - a0;
                while da > std::f64::consts::PI {
                    da -= std::f64::consts::TAU;
                }
                while da < -std::f64::consts::PI {
                    da += std::f64::consts::TAU;
                }
                let arc: Vec<P2> = (0..=14).map(|i| hinge + p2(r, 0.0).rot(a0 + da * i as f64 / 14.0)).collect();
                c.push(e.id, Shape::Open(arc), 1, BLACK, None, false);
            };
            if e.ty.contains("Double") {
                leaf(cp - d * half + n * (hw * side), d, half, c);
                leaf(cp + d * half + n * (hw * side), d * -1.0, half, c);
            } else {
                let s = if e.flip { -1.0 } else { 1.0 };
                leaf(cp - d * (half * s) + n * (hw * side), d * s, e.w, c);
            }
        }
    }
    for e in &es {
        let id = e.id;
        let col = doc.color_of(e);
        match e.kind {
            Column | StructColumn if !e.pts.is_empty() => {
                let f = if e.kind == StructColumn { [110, 110, 112, 255] } else { [190, 190, 192, 255] };
                c.poly(id, rect_pts(e.pts[0], e.w, e.d, e.rot), 4, Some(f));
            }
            Foundation if !e.pts.is_empty() && !ceiling => c.push(id, Shape::Poly(rect_pts(e.pts[0], e.w, e.d, e.rot)), 2, [70, 70, 70], None, true),
            Beam | WallFooting if e.pts.len() >= 2 => {
                let r = bar(e.pts[0], e.pts[1], e.w);
                c.cline(id, r[0], r[1], 2, [60, 70, 90], true);
                c.cline(id, r[3], r[2], 2, [60, 70, 90], true);
                if e.kind == Beam {
                    c.cline(id, e.pts[0], e.pts[1], 1, [60, 70, 90], true);
                }
            }
            Brace if e.pts.len() >= 2 => c.cline(id, e.pts[0], e.pts[1], 4, [60, 70, 90], true),
            // a stair or railing brought in with its true shape: what is seen of it from above
            Stair | Railing if e.shape.is_some() => {
                if !ceiling {
                    shape_plan(c, e, shaded);
                }
            }
            Stair if e.pts.len() >= 2 && !ceiling => {
                let s = doc.stair_calc(e);
                let d = (e.pts[1] - e.pts[0]).norm();
                let a = e.pts[0];
                let way = if e.pts.len() > 2 {
                    let plan = doc.stair_plan(e);
                    for t in &plan.treads {
                        c.poly(id, t.poly.clone(), 2, if shaded { tint(Stair, 255) } else { None });
                    }
                    if let Some((p, r)) = plan.post {
                        c.push(id, Shape::Circle(p, r), 3, BLACK, Some([255, 255, 255, 255]), false);
                    }
                    plan.path
                } else {
                    let n = d.perp() * (e.w * 0.5);
                    let b = a + d * s.run;
                    c.poly(id, vec![a - n, b - n, b + n, a + n], 3, if shaded { tint(Stair, 255) } else { None });
                    for i in 1..s.n.saturating_sub(1) {
                        let q = a + d * (i as f64 * s.tread);
                        c.line(id, q - n, q + n, 1);
                    }
                    vec![a, b]
                };
                // the way up along its middle, with an arrow where it ends
                if let [.., y, z] = way[..] {
                    let (d0, d1) = ((way[1] - way[0]).norm(), (z - y).norm());
                    let mut line = way.clone();
                    line[0] = line[0] + d0 * (s.tread * 0.3);
                    line.pop();
                    for w in line.windows(2) {
                        c.line(id, w[0], w[1], 1);
                    }
                    c.arrow(id, line[line.len() - 1], z - d1 * (s.tread * 0.3), 1);
                    c.text(id, way[0] - d0 * (4.0 * pm), "UP", 2.5, true, 0.0);
                }
            }
            Ramp if e.pts.len() >= 2 && !ceiling => {
                c.poly(id, bar(e.pts[0], e.pts[1], e.w), 3, if shaded { tint(Ramp, 255) } else { None });
                c.arrow(id, e.pts[0].lerp(e.pts[1], 0.1), e.pts[0].lerp(e.pts[1], 0.9), 1);
                c.text(id, e.pts[0] - (e.pts[1] - e.pts[0]).norm() * (4.0 * pm), "UP", 2.5, true, 0.0);
            }
            Railing if e.pts.len() >= 2 => {
                let r = bar(e.pts[0], e.pts[1], mm(50.0));
                c.line(id, r[0], r[1], 2);
                c.line(id, r[3], r[2], 2);
            }
            Room if !e.pts.is_empty() => {
                let p = e.pts[0];
                let s = 4.0 * pm;
                c.cline(id, p - p2(s, s), p + p2(s, s), 1, [90, 150, 210], false);
                c.cline(id, p - p2(s, -s), p + p2(s, -s), 1, [90, 150, 210], false);
                if let Some(poly) = doc.room_poly(e) {
                    c.push(id, Shape::Poly(poly), 0, [90, 150, 210], None, false);
                }
            }
            RoomSep if e.pts.len() >= 2 => c.cline(id, e.pts[0], e.pts[1], 2, [60, 60, 60], false),
            // a placeholder is only the line it will follow
            Duct if e.pts.len() >= 2 && e.ty.contains("Placeholder") => c.cline(id, e.pts[0], e.pts[1], 4, col, false),
            Duct | CableTray if e.pts.len() >= 2 => {
                let r = bar(e.pts[0], e.pts[1], e.w);
                c.push(id, Shape::Poly(r.clone()), 2, col, if shaded { tint(e.kind, 140) } else { None }, false);
                if e.kind == Duct {
                    c.cline(id, e.pts[0], e.pts[1], 1, col, true);
                } else {
                    let len = e.pts[0].dist(e.pts[1]);
                    let k = (len / mm(600.0)).floor() as usize;
                    for i in 1..=k {
                        let t = i as f64 * mm(600.0) / len;
                        c.cline(id, r[0].lerp(r[1], t), r[3].lerp(r[2], t), 1, col, false);
                    }
                }
            }
            Pipe | Conduit if e.pts.len() >= 2 => c.cline(id, e.pts[0], e.pts[1], if e.kind == Pipe { 5 } else { 3 }, col, false),
            Shaft if e.pts.len() >= 3 => {
                c.poly(id, e.pts.clone(), 2, None);
                let cen = poly_centroid(&e.pts);
                for p in &e.pts {
                    c.cline(id, cen, *p, 1, [120, 120, 120], false);
                }
            }
            PropertyLine if e.pts.len() >= 2 => c.cline(id, e.pts[0], e.pts[1], 5, [40, 40, 40], true),
            ModelLine if e.pts.len() >= 2 => c.line(id, e.pts[0], e.pts[1], 3),
            RefPlane if e.pts.len() >= 2 => c.cline(id, e.pts[0], e.pts[1], 1, [0, 150, 70], true),
            ModelText if !e.pts.is_empty() => c.push(id, Shape::Text { p: e.pts[0], s: e.text.clone(), h: e.h, center: false, rot: e.rot, align: e.align }, 1, BLACK, None, false),
            SectionMark if e.pts.len() >= 2 => {
                let (a, b) = (e.pts[0], e.pts[1]);
                let look = (b - a).norm().perp() * if e.flip { -1.0 } else { 1.0 };
                c.cline(id, a, b, 2, [0, 90, 170], true);
                let r = doc.setting_num("Section Tags", "Head radius (mm)", 1, 4.0) * pm;
                for q in [a, b] {
                    c.push(id, Shape::Circle(q, r), 2, [0, 90, 170], Some([255, 255, 255, 255]), false);
                    c.poly(id, vec![q + look * (r * 1.9), q + (b - a).norm() * r, q - (b - a).norm() * r], 1, Some([0, 90, 170, 255]));
                }
                if let Some(sv) = doc.views.iter().find(|x| x.src == Some(id)) {
                    c.text(id, b + (b - a).norm() * (r * 2.5), &sv.name, 2.5, false, 0.0);
                }
            }
            Furniture | Plumbing | MechEquip | AirTerminal | Sprinkler | Light | ElecFixture | ElecEquip | SiteComp | Generic if !e.pts.is_empty() => {
                let skip = ceiling && matches!(e.kind, Furniture | Plumbing | SiteComp);
                if !skip && !shape_plan(c, e, shaded) {
                    symbol(c, e, shaded);
                }
            }
            _ => crate::views::plan_kit(c, e, shaded),
        }
    }
    // datums
    for g in &doc.grids {
        if v.hidden_elems.contains(&g.id) && !hide.reveal {
            continue;
        }
        let path = g.path();
        let d = (path[path.len() - 1] - path[path.len() - 2]).norm();
        let r = 4.0 * pm;
        if path.len() > 2 {
            c.push(g.id, Shape::Open(path), 1, [70, 70, 80], None, true);
        } else {
            c.cline(g.id, g.a, g.b, 1, [70, 70, 80], true);
        }
        let cen = g.b + d * r;
        c.push(g.id, Shape::Circle(cen, r), 1, [70, 70, 80], Some([255, 255, 255, 255]), false);
        c.text(g.id, cen, &g.name, 3.0, true, 0.0);
    }
    for ev in doc.views.iter().filter(|x| x.kind == ViewKind::Elevation) {
        let p = elevation_marker(doc, ev);
        let d = p2(ev.dir.cos(), ev.dir.sin());
        // body radius read from the original: 1/4 inch on paper
        let r = doc.setting_num("Elevation Tags", "Body radius (mm)", 1, 6.35) * pm;
        c.push(ev.id, Shape::Poly(vec![p + d * (r * 1.8), p + d.perp() * r, p - d.perp() * r]), 1, BLACK, Some([40, 40, 40, 255]), false);
        c.push(ev.id, Shape::Circle(p, r), 1, BLACK, Some([255, 255, 255, 255]), false);
        c.text(ev.id, p - d * (r * 2.6), &ev.name, 2.0, true, 0.0);
    }
}

/// Plan symbol for furniture, fixtures and equipment.
fn symbol(c: &mut Ctx, e: &Element, shaded: bool) {
    let id = e.id;
    let cen = e.pts[0];
    let (w, d, rot) = (e.w, e.d.max(0.05), e.rot);
    let tp = |x: f64, y: f64| cen + p2(x * w, y * d).rot(rot);
    let col = e.kind.color();
    let fill = if shaded { Some([col[0], col[1], col[2], 255]) } else { Some([255, 255, 255, 255]) };
    let ell = |cx: f64, cy: f64, rx: f64, ry: f64| -> Vec<P2> { (0..20).map(|i| (i as f64) * std::f64::consts::TAU / 20.0).map(|a| tp(cx + rx * a.cos(), cy + ry * a.sin())).collect() };
    let t = e.ty.as_str();
    if t.contains("Tree") {
        c.push(id, Shape::Circle(cen, w * 0.5), 2, [40, 110, 50], if shaded { Some([120, 180, 110, 255]) } else { None }, false);
        for i in 0..8 {
            c.cline(id, cen, cen + p2(w * 0.5, 0.0).rot(i as f64 * 0.785), 1, [40, 110, 50], false);
        }
        return;
    }
    if t.contains("Sprinkler") {
        c.push(id, Shape::Circle(cen, mm(120.0)), 2, col, None, false);
        c.cline(id, cen - p2(mm(120.0), 0.0), cen + p2(mm(120.0), 0.0), 1, col, false);
        c.cline(id, cen - p2(0.0, mm(120.0)), cen + p2(0.0, mm(120.0)), 1, col, false);
        return;
    }
    if t.contains("Receptacle") {
        c.push(id, Shape::Circle(cen, mm(110.0)), 2, BLACK, Some([255, 255, 255, 255]), false);
        c.line(id, cen + p2(-mm(50.0), -mm(110.0)), cen + p2(-mm(50.0), mm(110.0)), 1);
        c.line(id, cen + p2(mm(50.0), -mm(110.0)), cen + p2(mm(50.0), mm(110.0)), 1);
        return;
    }
    let body = vec![tp(-0.5, -0.5), tp(0.5, -0.5), tp(0.5, 0.5), tp(-0.5, 0.5)];
    if t.contains("Person") {
        c.poly(id, ell(0.0, 0.0, 0.5, 0.5), 2, fill);
        c.push(id, Shape::Circle(cen, mm(95.0)), 1, BLACK, Some([255, 255, 255, 255]), false);
        return;
    }
    if t.contains("Parking") {
        c.push(id, Shape::Open(vec![body[0], body[3], body[2], body[1]]), 2, BLACK, None, false);
        return;
    }
    c.poly(id, body, 2, fill);
    if t.contains("Chair") {
        c.line(id, tp(-0.5, 0.3), tp(0.5, 0.3), 1);
    } else if t.contains("Bed") {
        c.poly(id, vec![tp(-0.4, 0.28), tp(0.4, 0.28), tp(0.4, 0.45), tp(-0.4, 0.45)], 1, None);
        c.line(id, tp(-0.5, 0.15), tp(0.5, 0.15), 1);
    } else if t.contains("Sofa") {
        c.line(id, tp(-0.5, 0.25), tp(0.5, 0.25), 1);
        c.line(id, tp(-0.42, -0.5), tp(-0.42, 0.25), 1);
        c.line(id, tp(0.42, -0.5), tp(0.42, 0.25), 1);
    } else if t.contains("Wardrobe") || t.contains("Diffuser") || t.contains("Shower") {
        c.line(id, tp(-0.5, -0.5), tp(0.5, 0.5), 1);
        c.line(id, tp(-0.5, 0.5), tp(0.5, -0.5), 1);
    } else if t.contains("Toilet") {
        c.line(id, tp(-0.5, 0.2), tp(0.5, 0.2), 1);
        c.poly(id, ell(0.0, -0.12, 0.36, 0.3), 1, None);
    } else if t.contains("Sink") {
        c.poly(id, ell(0.0, 0.0, 0.36, 0.32), 1, None);
    } else if t.contains("Bathtub") {
        c.poly(id, ell(0.0, 0.0, 0.44, 0.38), 1, None);
    } else if t.contains("Light") || t.contains("Downlight") {
        c.poly(id, ell(0.0, 0.0, 0.3, 0.3), 1, Some([250, 240, 170, 255]));
    } else if t.contains("Panelboard") {
        c.poly(id, vec![tp(-0.5, -0.5), tp(0.5, -0.5), tp(-0.5, 0.5)], 1, Some([60, 60, 60, 255]));
    } else if e.kind == Kind::MechEquip {
        c.line(id, tp(-0.5, -0.5), tp(0.5, 0.5), 1);
    }
}

/// Cuts a four-sided face into strips no longer than about 5 ft along its long side.
/// Returns each strip with the outline segments that fall on it. Other faces come back whole.
pub fn split_quad(pts: &[V3], given: Option<&Vec<(V3, V3)>>) -> Vec<(Vec<V3>, Vec<(V3, V3)>)> {
    let len3 = |a: V3, b: V3| dot3(sub3(a, b), sub3(a, b)).sqrt();
    let lerp3 = |a: V3, b: V3, t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    let all_edges = |p: &[V3]| -> Vec<(V3, V3)> { (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).collect() };
    if given.is_none() && (pts.len() == 3 || pts.len() == 4) {
        // Three- and four-sided faces without a special outline are halved across their longest
        // side until every piece is small; each piece remembers which sides are real outline.
        let mut out = vec![];
        let mut stack: Vec<(Vec<V3>, Vec<bool>, u32)> = vec![(pts.to_vec(), vec![true; pts.len()], 0)];
        while let Some((p, real, depth)) = stack.pop() {
            let m = p.len();
            let (mut bi, mut bl) = (0, 0.0);
            for i in 0..m {
                let l = len3(p[i], p[(i + 1) % m]);
                if l > bl {
                    bl = l;
                    bi = i;
                }
            }
            if bl <= 5.0 || depth >= 10 {
                let edges = (0..m).filter(|i| real[*i]).map(|i| (p[i], p[(i + 1) % m])).collect();
                out.push((p, edges));
                continue;
            }
            let at = |k: usize| p[(bi + k) % m];
            let rl = |k: usize| real[(bi + k) % m];
            let mid = lerp3(at(0), at(1), 0.5);
            if m == 3 {
                stack.push((vec![at(0), mid, at(2)], vec![rl(0), false, rl(2)], depth + 1));
                stack.push((vec![mid, at(1), at(2)], vec![rl(0), rl(1), false], depth + 1));
            } else {
                let mid2 = lerp3(at(2), at(3), 0.5);
                stack.push((vec![at(0), mid, mid2, at(3)], vec![rl(0), false, rl(2), rl(3)], depth + 1));
                stack.push((vec![mid, at(1), at(2), mid2], vec![rl(0), rl(1), rl(2), false], depth + 1));
            }
        }
        return out;
    }
    if pts.len() != 4 {
        return vec![(pts.to_vec(), given.cloned().unwrap_or_else(|| all_edges(pts)))];
    }
    // put the long side first
    let q: [V3; 4] = if len3(pts[0], pts[1]) >= len3(pts[1], pts[2]) { [pts[0], pts[1], pts[2], pts[3]] } else { [pts[1], pts[2], pts[3], pts[0]] };
    let long = len3(q[0], q[1]);
    let n = ((long / 5.0).ceil() as usize).clamp(1, 60);
    if n == 1 {
        return vec![(pts.to_vec(), given.cloned().unwrap_or_else(|| all_edges(pts)))];
    }
    let mut out = vec![];
    let dir = sub3(q[1], q[0]);
    let l2 = dot3(dir, dir).max(1e-12);
    for i in 0..n {
        let (t0, t1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
        let strip = vec![lerp3(q[0], q[1], t0), lerp3(q[0], q[1], t1), lerp3(q[3], q[2], t1), lerp3(q[3], q[2], t0)];
        let mut edges = vec![];
        match given {
            None => {
                edges.push((strip[0], strip[1]));
                edges.push((strip[2], strip[3]));
                if i == 0 {
                    edges.push((strip[3], strip[0]));
                }
                if i == n - 1 {
                    edges.push((strip[1], strip[2]));
                }
            }
            Some(g) => {
                // clip each given segment to this strip, measured along the long side
                for (a, b) in g {
                    let (ta, tb) = (dot3(sub3(*a, q[0]), dir) / l2, dot3(sub3(*b, q[0]), dir) / l2);
                    let (lo, hi) = (ta.min(tb), ta.max(tb));
                    if hi - lo < 1e-9 {
                        // runs across the strip direction: belongs to the strip that contains it
                        if (lo >= t0 - 1e-9 && lo < t1) || (i == n - 1 && lo >= t1 - 1e-9) {
                            edges.push((*a, *b));
                        }
                        continue;
                    }
                    let (c0, c1) = (lo.max(t0), hi.min(t1));
                    if c1 - c0 > 1e-9 {
                        let at = |t: f64| lerp3(*a, *b, (t - ta) / (tb - ta));
                        edges.push((at(c0), at(c1)));
                    }
                }
            }
        }
        out.push((strip, edges));
    }
    out
}

/// The most pieces that are put in their exact order; more are sorted by their middles.
pub const EXACT_MOST: usize = 1800;
/// The order in which flat pieces have to be painted so that nearer ones cover farther ones,
/// seen along `f` with `r` to the right and `u` up.
pub fn back_to_front(l: &[&[V3]], r: V3, u: V3, f: V3) -> Vec<usize> {
    let n = l.len();
    let deep: Vec<f64> = l.iter().map(|p| p.iter().map(|q| dot3(*q, f)).sum::<f64>() / p.len().max(1) as f64).collect();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| deep[*b].total_cmp(&deep[*a]));
    if n > EXACT_MOST {
        return order;
    }
    let flat: Vec<Vec<P2>> = l.iter().map(|p| ccw(p.iter().map(|q| p2(dot3(*q, r), dot3(*q, u))).collect())).collect();
    let boxes: Vec<(P2, P2)> = flat.iter().map(|p| crate::kit::bounds(p)).collect();
    let plane: Vec<(V3, f64)> = l.iter().map(|p| {
        let mut m = [0.0; 3];
        for i in 1..p.len().saturating_sub(1) {
            let (a, b) = (std::array::from_fn::<f64, 3, _>(|k| p[i][k] - p[0][k]), std::array::from_fn::<f64, 3, _>(|k| p[i + 1][k] - p[0][k]));
            m = [m[0] + a[1] * b[2] - a[2] * b[1], m[1] + a[2] * b[0] - a[0] * b[2], m[2] + a[0] * b[1] - a[1] * b[0]];
        }
        let m = norm3(m);
        // (looking to the eye)
        let m = if dot3(m, f) > 0.0 { m.map(|x| -x) } else { m };
        (m, dot3(m, p[0]))
    }).collect();
    let side = |p: &[V3], q: &(V3, f64)| p.iter().fold((0.0f64, 0.0f64), |(lo, hi), x| { let d = dot3(*x, q.0) - q.1; (lo.min(d), hi.max(d)) });
    // which have to come before which
    let mut before: Vec<Vec<usize>> = vec![vec![]; n];
    let mut waits = vec![0usize; n];
    for i in 0..n {
        for j in i + 1..n {
            let (a, b) = (boxes[i], boxes[j]);
            if a.0.x >= b.1.x - 1e-6 || b.0.x >= a.1.x - 1e-6 || a.0.y >= b.1.y - 1e-6 || b.0.y >= a.1.y - 1e-6 {
                continue;
            }
            let (ij, ji) = (side(l[i], &plane[j]), side(l[j], &plane[i]));
            // i behind j's plane, or j in front of i's
            let i_first = ij.1 < 1e-5 || ji.0 > -1e-5;
            let j_first = ji.1 < 1e-5 || ij.0 > -1e-5;
            if i_first == j_first || !convex_overlap(&flat[i], &flat[j], 1e-6) {
                continue;
            }
            let (x, y) = if i_first { (i, j) } else { (j, i) };
            before[x].push(y);
            waits[y] += 1;
        }
    }
    let mut out = vec![];
    let mut left = order;
    while !left.is_empty() {
        // (pieces that cover one another in a ring: the farthest goes first)
        let at = left.iter().position(|i| waits[*i] == 0).unwrap_or(0);
        let i = left.remove(at);
        for j in &before[i] {
            waits[*j] = waits[*j].saturating_sub(1);
        }
        out.push(i);
    }
    out
}
fn projected(c: &mut Ctx, hide: &Hide) {
    let doc = c.doc;
    let v = c.v;
    let pm = c.pm;
    // basis: right, up, forward
    let (r, u, f): (V3, V3, V3);
    let mut section: Option<(P2, P2, f64)> = None;
    match v.kind {
        ViewKind::ThreeD => {
            let (sy, cy) = v.yaw.sin_cos();
            let (sp, cp) = v.pitch.sin_cos();
            f = [cy * cp, sy * cp, -sp];
            r = [sy, -cy, 0.0];
            u = [cy * sp, sy * sp, cp];
        }
        ViewKind::Section => {
            let Some(m) = v.src.and_then(|s| doc.get(s)) else { return };
            if m.pts.len() < 2 {
                return;
            }
            let look = (m.pts[1] - m.pts[0]).norm().perp() * if m.flip { -1.0 } else { 1.0 };
            f = [look.x, look.y, 0.0];
            r = [look.y, -look.x, 0.0];
            u = [0.0, 0.0, 1.0];
            section = Some((m.pts[0], m.pts[1], m.d.max(1.0)));
        }
        _ => {
            f = [v.dir.cos(), v.dir.sin(), 0.0];
            r = [f[1], -f[0], 0.0];
            u = [0.0, 0.0, 1.0];
        }
    }
    let mut faces: Vec<Face> = vec![];
    let mut cuts: Vec<Prim> = vec![];
    let mut cut_looks = crate::pattern::Looks::new(doc, v.scale);
    let mut dashed: HashSet<Id> = HashSet::new();
    // ducts and pipes that say what they carry keep that colour for their outlines
    let mut tinted: HashSet<Id> = HashSet::new();
    // parts shown from linked files are drawn as thin grey edges behind everything else
    let mut under: Vec<Solid> = vec![];
    let mut through: Vec<Face> = vec![];
    for e in doc.elems.iter().filter(|e| !e.kind.is_anno() && visible(v, hide, e)) {
        if e.faint() {
            if section.is_none() {
                under.extend(elem_geometry(doc, e).0);
            }
            continue;
        }
        let (mut solids, mut fs) = elem_geometry(doc, e);
        let round = doc.round_edges(e, f, 1e-6);
        if round.len() == fs.len() {
            for (x, more) in fs.iter_mut().zip(round) {
                x.edges.get_or_insert_with(Vec::new).extend(more);
            }
        }
        if let Some((_, d)) = v.kit.displaced.iter().find(|x| x.0 == e.id) {
            let by = p2(d[0], d[1]);
            for s in &mut solids {
                s.poly.iter_mut().for_each(|p| *p = *p + by);
                s.z0 += d[2];
                s.z1 += d[2];
            }
            for f in &mut fs {
                let m = |p: &mut V3| *p = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
                f.pts.iter_mut().for_each(m);
                if let Some(l) = &mut f.edges {
                    for (a, b) in l.iter_mut() {
                        m(a);
                        m(b);
                    }
                }
            }
        }
        if v.kit.through.contains(&e.id) {
            through.extend(fs.iter().cloned());
        }
        if e.demolished {
            dashed.insert(e.id);
        }
        if e.system_color().is_some() {
            tinted.insert(e.id);
        }
        if let Some((a, b, far)) = section {
            let fd = p2(f[0], f[1]);
            let rd = p2(r[0], r[1]);
            let (ua, ub) = (a.dot(rd).min(b.dot(rd)), a.dot(rd).max(b.dot(rd)));
            let keep = |p: &V3| {
                let q = p2(p[0], p[1]);
                let dep = (q - a).dot(fd);
                dep > -1e-6 && dep < far && q.dot(rd) > ua - 1e-6 && q.dot(rd) < ub + 1e-6
            };
            faces.extend(fs.into_iter().filter(|fc| fc.pts.iter().any(keep)));
            // (a leaning wall is cut as its upright pieces, each tipped over: its bottom
            // edge and its top edge are cut where they stand)
            let lean = doc.lean(e).filter(|_| solids.is_empty() && e.shape.is_none());
            let upright = if lean.is_some() { crate::kit::finish(doc, e, upright_geometry(doc, e)).0 } else { vec![] };
            for s in solids.iter().chain(&upright) {
                let tip = |z: f64| lean.map(|(k, base)| k * (z - base)).unwrap_or(p2(0.0, 0.0));
                let cross = |by: P2| -> Option<(f64, f64)> {
                    let m = s.poly.len();
                    let mut us = vec![];
                    for i in 0..m {
                        let (p, q) = (s.poly[i] + by, s.poly[(i + 1) % m] + by);
                        let (dp, dq) = ((p - a).dot(fd), (q - a).dot(fd));
                        if (dp > 0.0) != (dq > 0.0) {
                            us.push(p.lerp(q, dp / (dp - dq)).dot(rd));
                        }
                    }
                    if us.len() < 2 {
                        return None;
                    }
                    let lo = us.iter().cloned().fold(f64::MAX, f64::min).max(ua);
                    let hi = us.iter().cloned().fold(f64::MIN, f64::max).min(ub);
                    (hi - lo > 1e-6).then_some((lo, hi))
                };
                if let (Some((l0, h0)), Some((l1, h1))) = (cross(tip(s.z0)), cross(tip(s.z1))) {
                    let area = vec![p2(l0, s.z0), p2(h0, s.z0), p2(h1, s.z1), p2(l1, s.z1)];
                    cuts.push(Prim { id: s.id, shape: Shape::Poly(area.clone()), pen: 5, color: BLACK, fill: Some([205, 205, 205, s.alpha]), dash: false });
                    if s.alpha > 250 && v.detail > 0 {
                        cut_looks.cut(e, &area, &mut cuts);
                    }
                }
            }
        } else {
            faces.extend(fs);
        }
    }
    let three_d = v.kind == ViewKind::ThreeD;
    if three_d && doc.kit.show_plane {
        // the work plane: a see-through sheet a little larger than the building
        let (lo, hi) = model_bbox(doc);
        let l = if doc.kit.plane.0 == 0 { doc.levels.first().map(|l| l.id).unwrap_or(0) } else { doc.kit.plane.0 };
        let z = doc.elev(l) + doc.kit.plane.1;
        faces.push(Face { mat: 0, uv: None, id: 0, pts: vec![[lo.x - 3.0, lo.y - 3.0, z], [hi.x + 3.0, lo.y - 3.0, z], [hi.x + 3.0, hi.y + 3.0, z], [lo.x - 3.0, hi.y + 3.0, z]], color: [120, 190, 255], alpha: 90, edges: None });
    }
    let to_light = norm3([r[0] * -0.45 + u[0] * 0.75 - f[0] * 0.5, r[1] * -0.45 + u[1] * 0.75 - f[1] * 0.5, r[2] * -0.45 + u[2] * 0.75 - f[2] * 0.5]);
    let mut items: Vec<(f64, Vec<Prim>)> = vec![];
    let proj = |p: &V3| p2(dot3(*p, r), dot3(*p, u));
    // the pieces of components made here, which hide one another exactly
    // (a door or window together with the wall around it)
    let mut made: HashMap<Id, Id> = HashMap::new();
    for e in doc.elems.iter().filter(|e| e.shape.as_ref().is_some_and(|s| s.family)) {
        let with = e.host.filter(|_| e.kind.geo() == Geo::Hosted).unwrap_or(e.id);
        made.insert(with, with);
        made.insert(e.id, with);
    }
    let mut pieces: BTreeMap<Id, Vec<(usize, Vec<V3>)>> = BTreeMap::new();
    let mut every: Vec<Vec<V3>> = vec![];
    let mut looks = crate::pattern::Looks::new(doc, v.scale);
    let at: HashMap<Id, &Element> = doc.elems.iter().map(|e| (e.id, e)).collect();
    for fc in faces {
        let n = fc.normal();
        if v.style != 0 && fc.alpha == 255 && dot3(n, f) > -1e-6 {
            continue;
        }
        let pts: Vec<P2> = fc.pts.iter().map(proj).collect();
        if poly_area(&pts).abs() < 1e-7 {
            continue;
        }
        let fill = match v.style {
            0 => None,
            1 => Some([255, 255, 255, fc.alpha]),
            2 | 4 => {
                let b = 0.62 + 0.38 * dot3(n, to_light).max(0.0);
                Some([(fc.color[0] as f64 * b) as u8, (fc.color[1] as f64 * b) as u8, (fc.color[2] as f64 * b) as u8, fc.alpha])
            }
            _ => Some([fc.color[0], fc.color[1], fc.color[2], fc.alpha]),
        };
        let pen = if three_d { 1 } else { 2 };
        let dash = dashed.contains(&fc.id);
        let ink = if tinted.contains(&fc.id) { fc.color } else { [40, 40, 40] };
        let mut lined = |piece: &[V3], prims: &mut Vec<Prim>| {
            let Some(e) = at.get(&fc.id).filter(|_| v.style != 0) else { return };
            // in the realistic style the material's picture lies on the surface, in its light
            if v.style == 4 {
                if let Some((pic, uv)) = looks.picture(e, &fc, piece) {
                    let b = (255.0 * (0.62 + 0.38 * dot3(n, to_light).max(0.0))).min(255.0) as u8;
                    prims.push(Prim { id: fc.id, shape: Shape::Tex { pts: piece.iter().map(proj).collect(), uv, pic }, pen: 0, color: [b; 3], fill: None, dash: false });
                    return;
                }
            }
            let (lines, ink, mark) = looks.on_face(e, &fc, piece);
            prims.extend(lines.iter().map(|(a, b)| Prim { id: fc.id, shape: Shape::Line(proj(a), proj(b)), pen: 1, color: ink, fill: mark, dash: false }));
        };
        // Long faces are cut into shorter strips so that sorting back-to-front works; each
        // strip carries the outline segments that belong to it.
        let strips: Vec<(Vec<V3>, Vec<(V3, V3)>)> = match &fc.edges {
            Some(edges) => split_quad(&fc.pts, Some(edges)),
            None => split_quad(&fc.pts, None),
        };
        if strips.len() == 1 && fc.edges.is_none() {
            if let Some(with) = made.get(&fc.id) {
                pieces.entry(*with).or_default().push((items.len(), fc.pts.clone()));
            }
            every.push(fc.pts.clone());
            let mut prims = vec![Prim { id: fc.id, shape: Shape::Poly(pts), pen, color: ink, fill, dash }];
            lined(&fc.pts, &mut prims);
            items.push((dot3(fc.centroid(), f), prims));
            continue;
        }
        for (sp, edges) in strips {
            if let Some(with) = made.get(&fc.id) {
                pieces.entry(*with).or_default().push((items.len(), sp.clone()));
            }
            every.push(sp.clone());
            let m = sp.len().max(1) as f64;
            let cen = sp.iter().fold([0.0; 3], |s, p| [s[0] + p[0] / m, s[1] + p[1] / m, s[2] + p[2] / m]);
            let mut prims = vec![Prim { id: fc.id, shape: Shape::Poly(sp.iter().map(proj).collect()), pen: 0, color: ink, fill, dash: false }];
            lined(&sp, &mut prims);
            for (a, b) in edges {
                let (a, b) = (proj(&a), proj(&b));
                if a.dist(b) > 1e-7 {
                    prims.push(Prim { id: fc.id, shape: Shape::Line(a, b), pen, color: ink, fill: None, dash });
                }
            }
            items.push((dot3(cen, f), prims));
        }
    }
    for s in &under {
        let n = s.poly.len();
        for i in 0..n {
            let (a, b) = (s.poly[i], s.poly[(i + 1) % n]);
            for (p, q) in [([a.x, a.y, s.z0], [b.x, b.y, s.z0]), ([a.x, a.y, s.z1], [b.x, b.y, s.z1]), ([a.x, a.y, s.z0], [a.x, a.y, s.z1])] {
                c.out.push(Prim { id: s.id, shape: Shape::Line(proj(&p), proj(&q)), pen: 1, color: LINKED, fill: None, dash: false });
            }
        }
    }
    if every.len() == items.len() && items.len() <= EXACT_MOST {
        // a small scene: everything in its exact order
        pieces = BTreeMap::from([(0, every.into_iter().enumerate().collect())]);
    }
    for l in pieces.values() {
        // their places among everything else stay; only which piece has which place changes
        let mut far: Vec<f64> = l.iter().map(|x| items[x.0].0).collect();
        far.sort_by(|a, b| b.total_cmp(a));
        for (i, d) in back_to_front(&l.iter().map(|x| x.1.as_slice()).collect::<Vec<_>>(), r, u, f).into_iter().zip(far) {
            items[l[i].0].0 = d;
        }
    }
    items.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    c.out.extend(items.into_iter().flat_map(|x| x.1));
    c.out.extend(cuts);
    for f in &through {
        // hidden edges shown through what stands in front
        let m = f.pts.len();
        let lines = f.edges.clone().unwrap_or_else(|| (0..m).map(|i| (f.pts[i], f.pts[(i + 1) % m])).collect());
        for (a, b) in lines {
            c.out.push(Prim { id: f.id, shape: Shape::Line(proj(&a), proj(&b)), pen: 1, color: [110, 110, 110], fill: None, dash: true });
        }
    }
    if three_d {
        return;
    }
    // levels and grids in elevation
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for p in &c.out {
        if let Shape::Poly(pts) = &p.shape {
            for q in pts {
                lo = lo.min(q.x);
                hi = hi.max(q.x);
            }
        }
    }
    if lo > hi {
        lo = -20.0;
        hi = 20.0;
    }
    let (lo, hi) = (lo - 8.0, hi + 8.0);
    for l in &doc.levels {
        let col = [30, 90, 160];
        c.cline(l.id, p2(lo, l.elev), p2(hi, l.elev), 1, col, true);
        let rr = 2.2 * pm;
        c.push(l.id, Shape::Circle(p2(hi + rr, l.elev), rr), 1, col, Some([255, 255, 255, 255]), false);
        c.cline(l.id, p2(hi, l.elev), p2(hi + rr * 2.0, l.elev), 1, col, false);
        c.text(l.id, p2(hi + rr * 2.6, l.elev + 2.2 * pm), &l.name, 2.5, false, 0.0);
        c.text(l.id, p2(hi + rr * 2.6, l.elev - 0.6 * pm), &fmt_len(l.elev, doc.units), 2.0, false, 0.0);
    }
    let fd = p2(f[0], f[1]);
    let rd = p2(r[0], r[1]);
    let top = doc.levels.iter().map(|l| l.elev).fold(0.0, f64::max) + 10.0;
    let bottom = doc.levels.iter().map(|l| l.elev).fold(0.0, f64::min) - 4.0;
    for g in &doc.grids {
        // (a curved grid line has no one place in a drawing seen from the side)
        if g.mid.is_none() && ((g.b - g.a).norm().dot(fd)).abs() > 0.99 {
            let x = g.a.dot(rd);
            let rr = 4.0 * pm;
            c.cline(g.id, p2(x, bottom), p2(x, top), 1, [70, 70, 80], true);
            c.push(g.id, Shape::Circle(p2(x, top + rr), rr), 1, [70, 70, 80], Some([255, 255, 255, 255]), false);
            c.text(g.id, p2(x, top + rr), &g.name, 3.0, true, 0.0);
        }
    }
}

fn readable(a: f64) -> f64 {
    let mut a = a;
    while a > std::f64::consts::FRAC_PI_2 + 1e-6 {
        a -= std::f64::consts::PI;
    }
    while a < -std::f64::consts::FRAC_PI_2 - 1e-6 {
        a += std::f64::consts::PI;
    }
    a
}

fn annotations(c: &mut Ctx, hide: &Hide) {
    use Kind::*;
    let doc = c.doc;
    let v = c.v;
    let pm = c.pm;
    let own = |e: &Element| e.view == Some(v.id) || (v.kit.parent != 0 && e.view == Some(v.kit.parent));
    for e in doc.elems.iter().filter(|e| e.kind.is_anno() && own(e) && visible(v, hide, e)) {
        let id = e.id;
        let h_mm = if e.h > 0.0 { e.h / MM } else { 2.5 };
        match e.kind {
            Text if !e.pts.is_empty() => {
                let h = h_mm * pm;
                for (i, l) in e.text.split('\n').enumerate() {
                    let o = p2(0.0, -(i as f64) * h * 1.2).rot(e.rot);
                    c.push(id, Shape::Text { p: e.pts[0] + o, s: l.to_string(), h, center: false, rot: e.rot, align: e.align }, 1, BLACK, None, false);
                }
            }
            Image if !e.pts.is_empty() => {
                if let Some(pic) = e.host {
                    c.push(id, Shape::Image { p: e.pts[0], w: e.w, h: e.h, rot: e.rot, pic }, 0, BLACK, None, false);
                }
            }
            DetailLine if e.pts.len() >= 2 && crate::views::styled_line(c, e) => {}
            DetailLine if e.pts.len() >= 2 => c.push(id, Shape::Line(e.pts[0], e.pts[1]), if e.w >= 1.0 { e.w as u8 } else { 2 }, BLACK, None, e.flip),
            Region | Mask if e.pts.len() >= 3 => {
                if crate::views::patterned(c, e) {
                } else if e.kind == Mask {
                    c.push(id, Shape::Poly(e.pts.clone()), 0, BLACK, Some([255, 255, 255, 255]), false);
                } else if e.ty.contains("Hatch") {
                    c.poly(id, e.pts.clone(), 2, Some([255, 255, 255, 255]));
                    for (a, b) in hatch(&e.pts, 2.0 * pm, 0.785) {
                        c.line(id, a, b, 1);
                    }
                } else {
                    c.poly(id, e.pts.clone(), 2, Some([190, 190, 190, 255]));
                }
            }
            Cloud if e.pts.len() >= 3 => {
                let p = ccw(e.pts.clone());
                let m = p.len();
                let mut pts = vec![];
                for i in 0..m {
                    let (a, b) = (p[i], p[(i + 1) % m]);
                    let len = a.dist(b);
                    let k = (len / (7.0 * pm)).ceil().max(1.0) as usize;
                    let d = (b - a).norm();
                    let out = d.perp() * -1.0;
                    let r = len / k as f64 * 0.5;
                    for j in 0..k {
                        let cen = a + d * (r * (2 * j + 1) as f64);
                        for s in 0..6 {
                            let ang = std::f64::consts::PI * s as f64 / 6.0;
                            pts.push(cen - d * (r * ang.cos()) + out * (r * 0.6 * ang.sin()));
                        }
                    }
                }
                c.push(id, Shape::Poly(pts), 3, [170, 30, 30], None, false);
            }
            Dim if e.pts.len() >= 3 => {
                let (a, b, p) = (e.pts[0], e.pts[1], e.pts[2]);
                let (ax, nrm) = if e.flip { dim_axis(e) } else { ((b - a).norm(), (b - a).norm().perp()) };
                let off = (p - a).dot(nrm);
                let a2 = a + nrm * off;
                let b2 = if e.flip { a2 + ax * (b - a).dot(ax) } else { b + nrm * off };
                let ext = nrm * (1.5 * pm * off.signum());
                c.line(id, a2, b2, 1);
                c.line(id, a + nrm * (1.0 * pm * off.signum()), a2 + ext, 1);
                c.line(id, b + (b2 - b).norm() * (1.0 * pm), b2 + ext, 1);
                let mark = doc.setting("Dimension Types", &e.ty, 2);
                crate::views::dim_ends(c, id, &mark, a2, b2, ax, nrm);
                let ang = readable(ax.angle());
                let up = p2(0.0, 1.0).rot(ang);
                c.push(id, Shape::Text { p: a2.lerp(b2, 0.5) + up * (h_mm * pm * 0.9), s: if e.prop(crate::tie::EQUAL).is_empty() { fmt_len(doc.dim_value(e), doc.units) } else { "EQ".into() }, h: h_mm * pm, center: true, rot: ang, align: 0 }, 1, BLACK, None, false);
            }
            AngDim if e.pts.len() >= 4 => {
                let (o, p1, p2_, pos) = (e.pts[0], e.pts[1], e.pts[2], e.pts[3]);
                let r = pos.dist(o);
                let a0 = (p1 - o).angle();
                let mut da = (p2_ - o).angle() - a0;
                while da > std::f64::consts::PI {
                    da -= std::f64::consts::TAU;
                }
                while da < -std::f64::consts::PI {
                    da += std::f64::consts::TAU;
                }
                let arc: Vec<P2> = (0..=24).map(|i| o + p2(r, 0.0).rot(a0 + da * i as f64 / 24.0)).collect();
                c.push(id, Shape::Open(arc), 1, BLACK, None, false);
                c.line(id, o, o + (p1 - o).norm() * (r + 2.0 * pm), 1);
                c.line(id, o, o + (p2_ - o).norm() * (r + 2.0 * pm), 1);
                let mid = o + p2(r + h_mm * pm, 0.0).rot(a0 + da * 0.5);
                c.push(id, Shape::Text { p: mid, s: format!("{:.2}°", da.abs().to_degrees()), h: h_mm * pm, center: true, rot: 0.0, align: 0 }, 1, BLACK, None, false);
            }
            SpotElev if !e.pts.is_empty() => {
                let p = e.pts[0];
                let val = if v.kind.is_plan() { doc.elev(v.level) + e.off } else { p.y };
                let s = 1.5 * pm;
                if e.ty.starts_with("Spot Coordinate") || e.ty.starts_with("Spot Slope") {
                    let words = doc.spot_lines(e);
                    let slope = e.ty.starts_with("Spot Slope");
                    if !slope {
                        c.line(id, p - p2(s * 0.8, s * 0.8), p + p2(s * 0.8, s * 0.8), 1);
                        c.line(id, p - p2(s * 0.8, -s * 0.8), p + p2(s * 0.8, -s * 0.8), 1);
                        c.line(id, p, p + p2(s * 2.0, s * 2.0), 1);
                    }
                    let o = if slope { p } else { p + p2(s * 2.0, s * 2.0) };
                    let wide = words.iter().map(|w| w.chars().count()).max().unwrap_or(4) as f64 * 0.62 * h_mm * pm;
                    c.line(id, o, o + p2(wide, 0.0), 1);
                    if slope {
                        // an arrow under the words
                        c.line(id, o + p2(wide, 0.0), o + p2(wide - s, s * 0.5), 1);
                        c.line(id, o + p2(wide, 0.0), o + p2(wide - s, -s * 0.5), 1);
                    }
                    let n = words.len() as f64;
                    for (i, w) in words.iter().enumerate() {
                        c.text(id, o + p2(0.0, (n - i as f64) * 1.25 * h_mm * pm), w, h_mm, false, 0.0);
                    }
                    continue;
                }
                c.push(id, Shape::Circle(p, s), 1, BLACK, None, false);
                c.line(id, p - p2(s * 1.6, 0.0), p + p2(s * 1.6, 0.0), 1);
                c.line(id, p - p2(0.0, s * 1.6), p + p2(0.0, s * 1.6), 1);
                c.line(id, p, p + p2(s * 2.0, s * 2.0), 1);
                c.line(id, p + p2(s * 2.0, s * 2.0), p + p2(s * 9.0, s * 2.0), 1);
                c.text(id, p + p2(s * 2.4, s * 2.4 + h_mm * pm), &fmt_len(val, doc.units), h_mm, false, 0.0);
            }
            Tag if !e.pts.is_empty() => {
                let s = doc.tag_text(e);
                let p = e.pts[0];
                let lines = s.split('\n').count() as f64;
                let host_kind = e.host.and_then(|h| doc.get(h)).map(|h| h.kind);
                let wide = s.split('\n').map(|l| l.chars().count()).max().unwrap_or(1) as f64 * 0.62 * h_mm * pm;
                match host_kind {
                    Some(Room | Space | Area) => {}
                    _ if e.text.starts_with('<') && crate::views::tag_shape(c, e, &s, h_mm) => continue,
                    Some(Door) => c.push(id, Shape::Circle(p, (wide * 0.5 + 1.2 * pm).max(2.8 * pm)), 1, BLACK, Some([255, 255, 255, 255]), false),
                    Some(Window) => {
                        let r = (wide * 0.5 + 1.6 * pm).max(3.2 * pm);
                        c.poly(id, (0..6).map(|i| p + p2(r, 0.0).rot(i as f64 * std::f64::consts::FRAC_PI_3)).collect(), 1, Some([255, 255, 255, 255]));
                    }
                    _ => {
                        let (hw, hh) = (wide * 0.5 + 1.0 * pm, h_mm * pm * 0.9);
                        c.poly(id, vec![p + p2(-hw, -hh), p + p2(hw, -hh), p + p2(hw, hh), p + p2(-hw, hh)], 1, Some([255, 255, 255, 255]));
                    }
                }
                c.text(id, p + p2(0.0, (lines - 1.0) * 0.5 * h_mm * pm * 1.45), &s, h_mm, true, 0.0);
            }
            _ => crate::views::note_kit(c, e),
        }
    }
}

/// The paper of this sheet: its own size when it has one, else the usual size for the units.
pub fn sheet_paper(doc: &Doc, v: &View) -> (f64, f64) {
    v.paper.filter(|p| p.0 > 0.1 && p.1 > 0.1).unwrap_or_else(|| paper_size(doc.units))
}

pub fn paper_size(u: UnitSys) -> (f64, f64) {
    match u {
        UnitSys::Metric => (mm(841.0), mm(594.0)),
        UnitSys::Imperial => (3.0, 2.0),
    }
}

fn sheet(c: &mut Ctx) {
    let doc = c.doc;
    let v = c.v;
    let (w, h) = sheet_paper(doc, v);
    let block = |row: &str, usual: f64| doc.setting_num("Title Block", row, 1, usual);
    c.push(0, Shape::Poly(vec![p2(0.0, 0.0), p2(w, 0.0), p2(w, h), p2(0.0, h)]), 1, [120, 120, 120], Some([255, 255, 255, 255]), false);
    c.pm = MM;
    if !v.bare {
    let m = mm(block("Margin (mm)", 10.0).clamp(0.0, 100.0));
    let strip = mm(block("Title strip width (mm)", 110.0).clamp(60.0, 300.0));
    c.push(0, Shape::Poly(vec![p2(m, m), p2(w - m, m), p2(w - m, h - m), p2(m, h - m)]), 5, BLACK, None, false);
    let x0 = w - m - strip;
    c.line(0, p2(x0, m), p2(x0, h - m), 3);
    let rows = [mm(40.0), mm(75.0), mm(110.0), mm(150.0)];
    for y in rows {
        c.line(0, p2(x0, m + y), p2(w - m, m + y), 1);
    }
    let pad = mm(4.0);
    c.pm = MM;
    c.text(0, p2(x0 + pad, m + mm(36.0)), "Sheet Number", 2.0, false, 0.0);
    c.text(0, p2(x0 + pad, m + mm(26.0)), &v.sheet_no, 9.0, false, 0.0);
    c.text(0, p2(x0 + pad, m + mm(71.0)), "Sheet Name", 2.0, false, 0.0);
    c.text(0, p2(x0 + pad, m + mm(62.0)), &v.name, 4.5, false, 0.0);
    c.text(0, p2(x0 + pad, m + mm(106.0)), "Project", 2.0, false, 0.0);
    c.text(0, p2(x0 + pad, m + mm(97.0)), &format!("{}\n{}", doc.info.name, doc.info.number), 3.5, false, 0.0);
    c.text(0, p2(x0 + pad, m + mm(146.0)), "Client / Date", 2.0, false, 0.0);
    c.text(0, p2(x0 + pad, m + mm(137.0)), &format!("{}\n{}", doc.info.client, doc.info.issue_date), 3.0, false, 0.0);
    c.text(0, p2(x0 + pad, h - m - mm(12.0)), &format!("{}\n{}", doc.info.address, doc.info.author), 3.0, false, 0.0);
    crate::views::sheet_kit(c, w - m, h - m, strip);
    }
    if v.kit.guide && doc.kit.guide > 0.01 {
        for (a, b) in hatch(&[p2(0.0, 0.0), p2(w, 0.0), p2(w, h), p2(0.0, h)], doc.kit.guide, 0.0).into_iter().chain(hatch(&[p2(0.0, 0.0), p2(w, 0.0), p2(w, h), p2(0.0, h)], doc.kit.guide, std::f64::consts::FRAC_PI_2)) {
            c.cline(0, a, b, 1, [150, 200, 235], false);
        }
    }
    for pl in &v.placed {
        let Some(sub) = doc.view(pl.view) else { continue };
        if sub.kind == ViewKind::Sheet {
            continue;
        }
        if sub.kind == ViewKind::Schedule {
            let mut sc = Ctx { doc, v: sub, out: vec![], pm: MM };
            schedule_prims(&mut sc, pl.pos);
            for mut p in sc.out {
                p.id = pl.id;
                c.out.push(p);
            }
            continue;
        }
        let prims = view_prims(doc, sub, &Hide::default());
        let Some((lo, hi)) = prims_bbox(&prims) else { continue };
        let cb = pl.anchor.unwrap_or(lo.lerp(hi, 0.5));
        let k = 1.0 / sub.scale.max(1.0);
        let tr = |p: P2| pl.pos + (p - cb) * k;
        // drawings from the original's files are not cropped: leave out what falls off the paper
        let anchored = pl.anchor.is_some();
        let on_paper = |q: P2| q.x >= 0.0 && q.x <= w && q.y >= 0.0 && q.y <= h;
        for mut p in prims {
            if anchored && !shape_pts(&p.shape).into_iter().any(|q| on_paper(tr(q))) {
                continue;
            }
            p.id = pl.id;
            p.shape = match p.shape {
                Shape::Line(a, b) => Shape::Line(tr(a), tr(b)),
                Shape::Poly(v) => Shape::Poly(v.into_iter().map(tr).collect()),
                Shape::Open(v) => Shape::Open(v.into_iter().map(tr).collect()),
                Shape::Circle(cc, r) => Shape::Circle(tr(cc), r * k),
                Shape::Text { p, s, h, center, rot, align } => Shape::Text { p: tr(p), s, h: h * k, center, rot, align },
                Shape::Image { p, w, h, rot, pic } => Shape::Image { p: tr(p), w: w * k, h: h * k, rot, pic },
                Shape::Tex { pts, uv, pic } => Shape::Tex { pts: pts.into_iter().map(tr).collect(), uv, pic },
            };
            c.out.push(p);
        }
        let half = (hi - lo) * (k * 0.5);
        let base = pl.label.unwrap_or(if anchored { tr(lo) - p2(0.0, mm(8.0)) } else { pl.pos + p2(-half.x, -half.y - mm(8.0)) });
        c.line(pl.id, base, base + p2(mm(70.0), 0.0), 3);
        c.text(pl.id, base + p2(0.0, mm(5.0)), &sub.name, 3.5, false, 0.0);
        c.text(pl.id, base + p2(0.0, -mm(1.5)), &crate::ui::scale_text(sub.scale, doc.units), 2.0, false, 0.0);
    }
}

fn schedule_prims(c: &mut Ctx, at: P2) {
    let (head, rows) = c.doc.schedule(c.v);
    if head.is_empty() {
        return;
    }
    let id = c.v.id;
    let rh = mm(6.0);
    let widths: Vec<f64> = (0..head.len()).map(|i| {
        let n = rows.iter().map(|r| r[i].chars().count()).chain([head[i].chars().count()]).max().unwrap_or(4);
        mm(n as f64 * 1.7 + 6.0)
    }).collect();
    let total: f64 = widths.iter().sum();
    c.pm = MM;
    c.text(id, at + p2(0.0, rh * 0.9), &c.v.name.clone(), 3.5, false, 0.0);
    let n = rows.len() + 1;
    for i in 0..=n {
        let y = at.y - i as f64 * rh;
        c.line(id, p2(at.x, y), p2(at.x + total, y), if i <= 1 { 3 } else { 1 });
    }
    let mut x = at.x;
    for (i, w) in widths.iter().enumerate() {
        c.line(id, p2(x, at.y), p2(x, at.y - n as f64 * rh), 1);
        c.text(id, p2(x + mm(2.0), at.y - mm(1.5)), &head[i], 2.2, false, 0.0);
        for (j, r) in rows.iter().enumerate() {
            c.text(id, p2(x + mm(2.0), at.y - (j + 1) as f64 * rh - mm(1.5)), &r[i], 2.2, false, 0.0);
        }
        x += w;
    }
    c.line(id, p2(x, at.y), p2(x, at.y - n as f64 * rh), 1);
}

pub fn shape_pts(s: &Shape) -> Vec<P2> {
    match s {
        Shape::Line(a, b) => vec![*a, *b],
        Shape::Poly(v) | Shape::Open(v) | Shape::Tex { pts: v, .. } => v.clone(),
        Shape::Circle(c, r) => vec![*c - p2(*r, *r), *c + p2(*r, *r)],
        Shape::Image { p, w, h, rot, .. } => {
            // the box around the picture, turned or not
            let (c, s) = (rot.cos().abs(), rot.sin().abs());
            let half = p2((w * c + h * s) * 0.5, (w * s + h * c) * 0.5);
            vec![*p - half, *p + half]
        }
        Shape::Text { p, s, h, center, .. } => {
            let w = s.chars().count() as f64 * h * 0.6;
            if *center {
                vec![*p - p2(w * 0.5, h * 0.6), *p + p2(w * 0.5, h * 0.6)]
            } else {
                vec![*p - p2(0.0, *h * 1.2), *p + p2(w, 0.0)]
            }
        }
    }
}
pub fn prims_bbox(prims: &[Prim]) -> Option<(P2, P2)> {
    let mut lo = p2(f64::MAX, f64::MAX);
    let mut hi = p2(f64::MIN, f64::MIN);
    for p in prims {
        for q in shape_pts(&p.shape) {
            lo = p2(lo.x.min(q.x), lo.y.min(q.y));
            hi = p2(hi.x.max(q.x), hi.y.max(q.y));
        }
    }
    if lo.x > hi.x { None } else { Some((lo, hi)) }
}

/// The element under a point. `fill_first` is for 3D-like drawings where nearer faces cover farther ones.
pub fn pick(prims: &[Prim], p: P2, tol: f64, fill_first: bool) -> Option<Id> {
    let edge_hit = |pr: &Prim| -> bool {
        match &pr.shape {
            Shape::Line(a, b) => seg_dist(p, *a, *b) < tol,
            Shape::Poly(v) => pr.pen > 0 && (0..v.len()).any(|i| seg_dist(p, v[i], v[(i + 1) % v.len()]) < tol),
            Shape::Open(v) => v.windows(2).any(|w| seg_dist(p, w[0], w[1]) < tol),
            Shape::Tex { .. } => false,
            Shape::Circle(c, r) => (c.dist(p) - r).abs() < tol || (pr.fill.is_some() && c.dist(p) < *r),
            Shape::Text { .. } | Shape::Image { .. } => {
                let b = shape_pts(&pr.shape);
                p.x > b[0].x - tol && p.x < b[1].x + tol && p.y > b[0].y - tol && p.y < b[1].y + tol
            }
        }
    };
    let fill_hit = |pr: &Prim| -> bool { matches!(&pr.shape, Shape::Poly(v) if pr.fill.is_some() && pt_in_poly(p, v)) };
    if fill_first {
        return prims.iter().rev().find(|pr| pr.id != 0 && (fill_hit(pr) || edge_hit(pr))).map(|pr| pr.id);
    }
    prims.iter().rev().find(|pr| pr.id != 0 && edge_hit(pr)).or_else(|| prims.iter().rev().find(|pr| pr.id != 0 && fill_hit(pr))).map(|pr| pr.id)
}

/// Pairs of elements whose solids run into each other.
pub fn interference(doc: &Doc) -> Vec<(Id, Id, String)> {
    use Kind::*;
    let group = |k: Kind| -> u8 {
        match k {
            Wall | Column | StructColumn | Beam | Brace | Floor | Roof | Foundation | Stair => 1,
            Duct | Pipe | CableTray | Conduit | MechEquip => 2,
            Furniture | Plumbing | ElecEquip => 3,
            _ => 0,
        }
    };
    let items: Vec<(&Element, Vec<Solid>)> = doc.elems.iter().filter(|e| group(e.kind) != 0).map(|e| (e, elem_geometry(doc, e).0)).collect();
    let mut out = vec![];
    for i in 0..items.len() {
        for j in i + 1..items.len() {
            let (a, sa) = &items[i];
            let (b, sb) = &items[j];
            let (ga, gb) = (group(a.kind), group(b.kind));
            // structure against services, services against services, loose items against walls and columns
            let check = (ga == 1 && gb == 2) || (ga == 2 && gb == 1) || (ga == 2 && gb == 2) || (ga == 3 && matches!(b.kind, Wall | Column | StructColumn)) || (gb == 3 && matches!(a.kind, Wall | Column | StructColumn)) || (ga == 3 && gb == 3);
            if !check {
                continue;
            }
            let tol = mm(5.0);
            let hit = sa.iter().any(|x| sb.iter().any(|y| x.z1 - tol > y.z0 && y.z1 - tol > x.z0 && is_convex(&x.poly) && is_convex(&y.poly) && convex_overlap(&x.poly, &y.poly, tol)));
            if hit {
                out.push((a.id, b.id, format!("{} : {}  -  {} : {}", a.kind.label(), a.ty, b.kind.label(), b.ty)));
            }
        }
    }
    out
}

/// All faces of the model, for 3D export.
pub fn all_faces(doc: &Doc) -> Vec<Face> {
    doc.elems.iter().filter(|e| !e.kind.is_anno()).flat_map(|e| elem_geometry(doc, e).1).collect()
}
