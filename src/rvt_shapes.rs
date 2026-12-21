//! Add-on to the reader in `rvt.rs`: the true shapes of things in the original program's
//! project files. Beside an element's own record the file keeps a second record with the
//! same number that holds its shape as solids: faces lying on flat or round surfaces, and
//! edges whose points are given as positions on the two faces they join.
//! Own code, written from looking at the records of sample files. Lengths are in feet.

use crate::rvt::{Layout, Obj, Record, Val};
use std::collections::{HashMap, HashSet};

/// One face: its corners in order (anticlockwise seen from outside) and the outline
/// segments to draw (`None`: every side).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShapeFace {
    pub pts: Vec<[f32; 3]>,
    pub lines: Option<Vec<[[f32; 3]; 2]>>,
    /// see-through, like glass
    pub glass: bool,
    /// the number of the material it is shown in (0 for none)
    pub mat: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RvtShape {
    pub faces: Vec<ShapeFace>,
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    /// a family's own plan symbol, where it has one: its lines, each a few points along it
    pub plan: Vec<Vec<[f32; 3]>>,
    /// for each of those lines, the detail levels it shows at (`crate::model::PlanMark::levels`)
    pub plan_levels: Vec<u8>,
    /// a family made to stand in a wall: where the faces of the block of wall it was made in
    /// stand, across the wall
    pub host: Option<[f64; 2]>,
    /// what a plan cuts through, at its own height (see `crate::model::ShapeCut`)
    pub cuts: Vec<crate::model::ShapeCut>,
}

/// What reading shapes came to, for checks and study.
#[derive(Clone, Copy, Debug, Default)]
pub struct ShapeStats {
    pub records: usize,
    pub whole: usize,
    pub solids: usize,
    pub flat_faces: usize,
    pub round_faces: usize,
    pub other_faces: usize,
    /// faces whose edges did not close into outlines
    pub open_faces: usize,
    /// edges whose points were worked out on both of their faces
    pub checked_edges: usize,
    /// ... and came out at the same place (within a thousandth of a foot) on both
    pub agreeing_edges: usize,
    /// closed solids whose faces, the way round they were kept, enclose a volume (and those
    /// that came out inside out)
    pub outward_solids: usize,
    pub inward_solids: usize,
    /// of those: solids whose faces all look the same way
    pub outward_even: usize,
    pub inward_even: usize,
    /// faces whose outlines could be followed edge to edge, and of those the ones whose
    /// outside outline runs anticlockwise exactly when the surface's switch is on
    pub walked_faces: usize,
    /// flat faces made of areas side by side, not one inside another, each kept as a face
    pub split_faces: usize,
    pub turn_agrees: usize,
}

struct Classes {
    gelement: u16,
    geometry: u16,
    edge: u16,
    plane: u16,
    cyl: u16,
    cut: u16,
    dirs: [u16; 3],
    selected: u16,
    ginstance: u16,
    rev: u16,
    cone: u16,
    ruled: u16,
    gline: u16,
    garc: u16,
    gellipse: u16,
    gspline: u16,
    ghelix: u16,
    patch: u16,
}

#[derive(Default)]
pub struct Shapes {
    pub wanted: HashSet<i64>,
    pub found: HashMap<i64, RvtShape>,
    /// placed families: their own record counts only when it holds solids of its own
    pub own_only: HashSet<i64>,
    /// for study: why outlines could not be followed edge to edge, and how often
    pub why: std::collections::BTreeMap<&'static str, usize>,
    /// until `finish`: the faces read from each record, and the shapes of other records it
    /// shows inside itself (which record, and how that one is placed)
    raw: HashMap<i64, Vec<(f64, ShapeFace)>>,
    uses: HashMap<i64, Vec<(i64, Trf)>>,
    /// line styles by number: the category (or part of one) each stands for
    pub styles: std::collections::BTreeMap<i64, i64>,
    /// the material each of those styles is shown in
    pub style_mats: std::collections::BTreeMap<i64, i64>,
    /// for study: per part-of-category number, how many solids and how many of them are thin sheets
    pub kinds: std::collections::BTreeMap<i64, (usize, usize)>,
    pub stats: ShapeStats,
    /// for study: the size of each placed thing's own record, and whether it held faces
    pub sizes: Vec<(usize, bool)>,
    /// for study: the kinds of surface not worked out (class number: how many faces, a record that has one)
    pub other_kinds: std::collections::BTreeMap<u16, (usize, i64)>,
    /// the types (doors and windows) whose plan lines are read with their shape
    pub plan_of: HashSet<i64>,
    /// until `finish`: those plan lines, by record
    plans: HashMap<i64, Vec<Vec<[f32; 3]>>>,
    current: i64,
    classes: Option<Classes>,
}

/// The most faces kept for one shape (the largest ones are kept).
const MAX_FACES: usize = 160;
/// Faces under this area (square feet) are left out of shapes that have many faces.
const SMALL_FACE: f64 = 0.02;
/// The parts of categories that are see-through. Found by looking: in the sample files the
/// solids of these parts are thin sheets set inside door panels and window frames.
const GLASS: [i64; 2] = [-2000031, -2000016];
/// Switches of a group whose contents are helpers, not part of what is seen. Found by
/// looking: in the sample file all 5,680 solids under such groups are single open faces.
const HELPERS: i64 = 0x0a00_0000;
/// A placed thing's own record is read for faces only from this many bytes on.
const OWN_FACES_FROM: usize = 1200;
/// Round faces are cut into flat strips this wide (radians).
const STRIP: f64 = std::f64::consts::PI / 8.0;

type P3 = [f64; 3];
type Uv = [f64; 2];

fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: P3, k: f64) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn xyz(v: &[f64]) -> P3 {
    [v[0], v[1], v[2]]
}

/// A curve that a turned or a ruled surface is built on: a straight line (zero point and
/// direction) or an arc of a circle (centre, two directions, radius; the place along it
/// is an angle), or a free-form curve through points (each with its place along the curve
/// and the way the curve is heading there).
#[derive(Clone)]
enum Curve {
    Line { o: P3, d: P3 },
    Arc { c: P3, x: P3, y: P3, r: f64 },
    Spline(Vec<(f64, P3, P3)>),
    /// A spiral: an arc that also climbs along z by `rise` for every unit of its angle.
    Helix { c: P3, x: P3, y: P3, z: P3, r: f64, rise: f64 },
}

/// The four weights that blend two ends smoothly at the place s (0 to 1) between them:
/// for the start value, the end value, the start slope and the end slope.
fn blend(s: f64) -> [f64; 4] {
    let (s2, s3) = (s * s, s * s * s);
    [2.0 * s3 - 3.0 * s2 + 1.0, -2.0 * s3 + 3.0 * s2, s3 - 2.0 * s2 + s, s3 - s2]
}

/// Between which two of a rising row of places a place lies (the first of the two), and
/// how far along from the one to the other.
fn between(places: &[f64], t: f64) -> (usize, f64, f64) {
    let i = places.partition_point(|p| *p <= t).clamp(1, places.len() - 1) - 1;
    let h = places[i + 1] - places[i];
    (i, h, if h.abs() > 1e-12 { (t - places[i]) / h } else { 0.0 })
}

impl Curve {
    fn at(&self, t: f64) -> P3 {
        match self {
            Curve::Line { o, d } => add(*o, mul(*d, t)),
            Curve::Arc { c, x, y, r } => add(*c, add(mul(*x, r * t.cos()), mul(*y, r * t.sin()))),
            Curve::Helix { c, x, y, z, r, rise } => add(add(*c, mul(*z, rise * t)), add(mul(*x, r * t.cos()), mul(*y, r * t.sin()))),
            Curve::Spline(nodes) => {
                let i = nodes.partition_point(|n| n.0 <= t).clamp(1, nodes.len() - 1) - 1;
                let (a, b) = (&nodes[i], &nodes[i + 1]);
                let h = b.0 - a.0;
                if h.abs() < 1e-12 {
                    return a.1;
                }
                let w = blend((t - a.0) / h);
                add(add(mul(a.1, w[0]), mul(b.1, w[1])), add(mul(a.2, w[2] * h), mul(b.2, w[3] * h)))
            }
        }
    }
    /// How many straight steps draw the part of the curve that is `span` long (in its own measure).
    fn steps(&self, span: f64, most: usize) -> usize {
        match self {
            Curve::Line { .. } => 1,
            Curve::Arc { .. } | Curve::Helix { .. } => ((span.abs() / STRIP).ceil() as usize).clamp(1, most),
            Curve::Spline(nodes) => {
                let whole = (nodes[nodes.len() - 1].0 - nodes[0].0).abs().max(1e-12);
                (((nodes.len() - 1) as f64 * 2.0 * span.abs() / whole).ceil() as usize).clamp(1, most)
            }
        }
    }
}

/// A surface a face lies on, with the rule that turns a position on it into a point.
#[derive(Clone)]
enum Surf {
    /// A free-form surface through a grid of points, written row by row: all the u places
    /// of the first v place, then those of the second, and so on. Each point has the way
    /// the surface runs along u and along v there, and how the two change together.
    Patch { us: Vec<f64>, vs: Vec<f64>, nodes: Vec<[P3; 4]> },
    /// origin + u * x + v * y
    Flat { o: P3, x: P3, y: P3 },
    /// centre + radius * (cos u * x + sin u * y) + v * z
    Round { c: P3, x: P3, y: P3, z: P3, r: f64 },
    /// A curve turned about an axis. The curve is given in the surface's own directions;
    /// its point at v, turned by the angle u about z, is set out from the centre.
    Turned { c: P3, x: P3, y: P3, z: P3, profile: Curve },
    /// centre + v * (sin a * (cos u * x + sin u * y) + cos a * z), a the half angle at the tip
    Cone { c: P3, x: P3, y: P3, z: P3, half: f64 },
    /// Straight lines between two curves: (1 - v) * first + v * second, each curve run
    /// from its start (u = 0) to its end (u = 1).
    Ruled { a: Curve, a_span: (f64, f64), b: Curve, b_span: (f64, f64) },
}

impl Surf {
    fn at(&self, p: Uv) -> P3 {
        match self {
            Surf::Flat { o, x, y } => add(*o, add(mul(*x, p[0]), mul(*y, p[1]))),
            Surf::Round { c, x, y, z, r } => add(*c, add(add(mul(*x, r * p[0].cos()), mul(*y, r * p[0].sin())), mul(*z, p[1]))),
            Surf::Turned { c, x, y, z, profile } => {
                let q = profile.at(p[1]);
                let (s, k) = p[0].sin_cos();
                add(*c, add(add(mul(*x, q[0] * k - q[1] * s), mul(*y, q[0] * s + q[1] * k)), mul(*z, q[2])))
            }
            Surf::Cone { c, x, y, z, half } => {
                let (s, k) = p[0].sin_cos();
                add(*c, mul(add(add(mul(*x, half.sin() * k), mul(*y, half.sin() * s)), mul(*z, half.cos())), p[1]))
            }
            Surf::Ruled { a, a_span, b, b_span } => {
                let first = a.at(a_span.0 + (a_span.1 - a_span.0) * p[0]);
                let second = b.at(b_span.0 + (b_span.1 - b_span.0) * p[0]);
                add(mul(first, 1.0 - p[1]), mul(second, p[1]))
            }
            Surf::Patch { us, vs, nodes } => {
                let (i, hu, s) = between(us, p[0]);
                let (j, hv, t) = between(vs, p[1]);
                let (wu, wv) = (blend(s), blend(t));
                let mut q = [0.0; 3];
                for a in 0..2 {
                    for b in 0..2 {
                        let n = &nodes[(j + b) * us.len() + (i + a)];
                        q = add(q, mul(n[0], wu[a] * wv[b]));
                        q = add(q, mul(n[1], wu[a + 2] * hu * wv[b]));
                        q = add(q, mul(n[2], wu[a] * wv[b + 2] * hv));
                        q = add(q, mul(n[3], wu[a + 2] * hu * wv[b + 2] * hv));
                    }
                }
                q
            }
        }
    }
    /// The direction that points away from the surface at a position, before the face's
    /// own "turned round" switch.
    fn out(&self, p: Uv) -> P3 {
        match self {
            Surf::Flat { x, y, .. } => cross(*x, *y),
            Surf::Round { x, y, .. } => add(mul(*x, p[0].cos()), mul(*y, p[0].sin())),
            // the way the surface runs with u, crossed with the way it runs with v
            _ => {
                let h = 1e-4;
                let (o, du, dv) = (self.at(p), self.at([p[0] + h, p[1]]), self.at([p[0], p[1] + h]));
                let n = cross([du[0] - o[0], du[1] - o[1], du[2] - o[2]], [dv[0] - o[0], dv[1] - o[1], dv[2] - o[2]]);
                let len = dot(n, n).sqrt();
                if len > 1e-14 {
                    mul(n, 1.0 / len)
                } else {
                    n
                }
            }
        }
    }
    /// How many cells a face on this surface is cut into along u and along v, for an outline
    /// that reaches `du` and `dv` across, and whether u comes back to its start after a full turn.
    fn grid(&self, du: f64, dv: f64) -> (usize, usize, bool) {
        let turns = |angle: f64, most: usize| ((angle.abs() / STRIP).ceil() as usize).clamp(1, most);
        match self {
            Surf::Flat { .. } => (1, 1, false),
            Surf::Round { .. } | Surf::Cone { .. } => (turns(du, 24), 1, true),
            Surf::Turned { profile, .. } => (turns(du, 24), profile.steps(dv, 8), true),
            Surf::Ruled { a, a_span, b, b_span } => (a.steps((a_span.1 - a_span.0) * du, 24).max(b.steps((b_span.1 - b_span.0) * du, 24)), 1, false),
            Surf::Patch { us, vs, .. } => {
                let cells = |places: &[f64], d: f64| {
                    let whole = (places[places.len() - 1] - places[0]).abs().max(1e-12);
                    (((places.len() - 1) as f64 * 2.0 * d.abs() / whole).ceil() as usize).clamp(1, 12)
                };
                (cells(us, du), cells(vs, dv), false)
            }
        }
    }
}

/// The part of an outline on one side of the line u = at (axis 0) or v = at (axis 1).
fn clip(p: &[Uv], axis: usize, at: f64, keep_above: bool) -> Vec<Uv> {
    let mut out = vec![];
    let side = |q: Uv| if keep_above { q[axis] - at } else { at - q[axis] };
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (da, db) = (side(a), side(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            let t = da / (da - db);
            let mut q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            q[axis] = at;
            out.push(q);
        }
    }
    out
}

fn area_uv(p: &[Uv]) -> f64 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (q, r) = (p[i], p[(i + 1) % p.len()]);
        a += q[0] * r[1] - r[0] * q[1];
    }
    a * 0.5
}

/// Joins the edges around a face, end to end, into closed outlines. None when they do not close.
fn chain(mut pieces: Vec<Vec<Uv>>) -> Option<Vec<Vec<Uv>>> {
    let near = |a: Uv, b: Uv| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4;
    let mut loops = vec![];
    while let Some(first) = pieces.pop() {
        let mut cur = first;
        loop {
            let (start, end) = (cur[0], cur[cur.len() - 1]);
            if cur.len() > 2 && near(start, end) {
                cur.pop();
                break;
            }
            let next = pieces.iter().position(|p| near(p[0], end)).map(|k| (k, false)).or_else(|| pieces.iter().position(|p| near(p[p.len() - 1], end)).map(|k| (k, true)));
            let Some((k, turned)) = next else { return None };
            let mut p = pieces.swap_remove(k);
            if turned {
                p.reverse();
            }
            cur.extend(p.into_iter().skip(1));
        }
        if cur.len() >= 3 {
            loops.push(cur);
        }
    }
    Some(loops)
}

/// The points of an edge (first, in-between, last): four numbers each, the place on the
/// edge's first face and the place on its second.
fn edge_points(e: &Obj) -> Option<Vec<&[f64]>> {
    let rows = |n: &str| -> Vec<&[f64]> {
        match e.get(n) {
            Some(Val::Rows(rows)) => rows.iter().filter_map(|r| r.iter().find_map(|(_, v)| if let Val::Nums(x) = v { (x.len() == 4).then_some(x.as_slice()) } else { None })).collect(),
            _ => vec![],
        }
    };
    let ends = rows("m_firstAndLastEdgePnts");
    if ends.len() != 2 {
        return None;
    }
    let mut pts = vec![ends[0]];
    pts.extend(rows("m_interiorEdgePnts"));
    pts.push(ends[1]);
    Some(pts)
}

/// The outlines of a face, followed the way the file links them: a face names its first
/// outline, an outline its first edge, and every edge the next edge on each of its two
/// sides, until the chain comes back to the outline. Which way an edge runs along the
/// outline is not told by the side it lies on (tried on the sample door: that holds for
/// 16 of 134 outlines only); each edge is laid so that it starts where the one before ended.
fn walk(objs: &[Obj], numbered: &HashMap<u32, usize>, number_of: &HashMap<usize, u32>, edge_class: u16, f: usize, at3: &dyn Fn(Uv) -> P3) -> Result<Vec<Vec<Uv>>, &'static str> {
    let near = |a: Uv, b: Uv| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4;
    // two places on a surface can be one point in space (where a turned curve touches its
    // axis, at the tip of a cone): an outline passes through such a point without an edge
    let same_point = |a: Uv, b: Uv| {
        let (p, q) = (at3(a), at3(b));
        (0..3).all(|i| (p[i] - q[i]).abs() < 2e-3)
    };
    let meet = |a: Uv, b: Uv| near(a, b) || same_point(a, b);
    let face_number = *number_of.get(&f).ok_or("face without a number")? as f64;
    let mut loops = vec![];
    let mut at = objs.get(f).ok_or("no face")?.link("m_pFirstLoop");
    let mut count = 0;
    while let Some(l) = at {
        count += 1;
        if count > 2000 {
            return Err("too long");
        }
        let outline = objs.get(l).ok_or("no outline")?;
        let own = *number_of.get(&l).ok_or("outline without a number")? as i64;
        let mut cur = outline.int("m_next").ok_or("outline without a first edge")?;
        let mut prev = own;
        let mut pieces: Vec<Vec<Uv>> = vec![];
        let mut steps = 0;
        while cur != own {
            steps += 1;
            if steps > 20000 {
                return Err("too long");
            }
            let e = objs.get(*numbered.get(&(cur as u32)).ok_or("link to nothing")?).filter(|e| e.class == edge_class).ok_or("link to something else")?;
            let (sides, next, before) = (e.nums("m_pFace", 2).ok_or("edge without faces")?, e.nums("m_next", 2).ok_or("edge without next")?, e.nums("m_prev", 2).ok_or("edge without previous")?);
            let k = match (sides[0] == face_number, sides[1] == face_number) {
                // a seam: the face lies on both sides of the edge
                (true, true) => {
                    if before[0] as i64 == prev {
                        0
                    } else {
                        1
                    }
                }
                (true, false) => 0,
                (false, true) => 1,
                _ => return Err("edge of another face"),
            };
            let line: Vec<Uv> = edge_points(e).ok_or("edge without points")?.iter().map(|p| [p[k * 2], p[k * 2 + 1]]).collect();
            // (which way an edge runs along the outline is not kept apart from its points:
            // each one is laid so that it starts where the one before it ended)
            pieces.push(line);
            prev = cur;
            cur = next[k] as i64;
        }
        let mut pts: Vec<Uv> = vec![];
        for i in 0..pieces.len() {
            let mut line = pieces[i].clone();
            match pts.last() {
                None => {
                    if let Some(after) = pieces.get(1) {
                        let (a, b) = (line[0], line[line.len() - 1]);
                        let meets = |p: Uv| meet(p, after[0]) || meet(p, after[after.len() - 1]);
                        if !meets(b) && meets(a) {
                            line.reverse();
                        } else if !meets(b) {
                            return Err("edges do not meet");
                        }
                    }
                    pts = line;
                }
                Some(last) => {
                    if !meet(*last, line[0]) {
                        line.reverse();
                        if !meet(*last, line[0]) {
                            return Err("edges do not meet");
                        }
                    }
                    let skip = if near(*last, line[0]) { 1 } else { 0 };
                    pts.extend(line.into_iter().skip(skip));
                }
            }
        }
        if pts.len() > 2 && near(pts[0], pts[pts.len() - 1]) {
            pts.pop();
        } else if !pts.is_empty() && !(pts.len() > 2 && same_point(pts[0], pts[pts.len() - 1])) {
            return Err("outline does not close");
        }
        if pts.len() >= 3 {
            loops.push(pts);
        }
        at = outline.link("m_nextLoop");
    }
    Ok(loops)
}

/// Makes one outline of an outer outline (anticlockwise) and the holes in it (clockwise),
/// by a cut from the outer outline to each hole.
/// Whether a point lies inside an outline.
fn inside_uv(p: Uv, l: &[Uv]) -> bool {
    let mut inside = false;
    for i in 0..l.len() {
        let (a, b) = (l[i], l[(i + 1) % l.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            inside = !inside;
        }
    }
    inside
}

fn with_holes(mut outer: Vec<Uv>, holes: Vec<Vec<Uv>>) -> Vec<Uv> {
    for h in holes {
        let mut best = (f64::MAX, 0, 0);
        for (i, a) in outer.iter().enumerate() {
            for (j, b) in h.iter().enumerate() {
                let d = (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
                if d < best.0 {
                    best = (d, i, j);
                }
            }
        }
        let (_, i, j) = best;
        let mut merged: Vec<Uv> = outer[..=i].to_vec();
        merged.extend(h[j..].iter().cloned());
        merged.extend(h[..=j].iter().cloned());
        merged.extend(outer[i..].iter().cloned());
        outer = merged;
    }
    outer
}

/// A placing: nine turning numbers (three rows) and the zero point. point' = rows * point + zero.
pub(crate) type Trf = [f64; 12];

pub(crate) fn place(t: &Trf, p: P3) -> P3 {
    [t[0] * p[0] + t[1] * p[1] + t[2] * p[2] + t[9], t[3] * p[0] + t[4] * p[1] + t[5] * p[2] + t[10], t[6] * p[0] + t[7] * p[1] + t[8] * p[2] + t[11]]
}
/// The placing that does `inner` first and `outer` after it.
pub(crate) fn then(outer: &Trf, inner: &Trf) -> Trf {
    let mut out = [0.0; 12];
    for r in 0..3 {
        for c in 0..3 {
            out[r * 3 + c] = (0..3).map(|k| outer[r * 3 + k] * inner[k * 3 + c]).sum();
        }
    }
    let at = place(outer, [inner[9], inner[10], inner[11]]);
    out[9..].copy_from_slice(&at);
    out
}
/// A face after a placing (a mirroring one turns it inside out, so its corners are turned back).
fn moved(f: &ShapeFace, t: &Trf) -> ShapeFace {
    let at = |p: &[f32; 3]| -> [f32; 3] {
        let q = place(t, [p[0] as f64, p[1] as f64, p[2] as f64]);
        [q[0] as f32, q[1] as f32, q[2] as f32]
    };
    let det = t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6]);
    let mut pts: Vec<[f32; 3]> = f.pts.iter().map(at).collect();
    if det < 0.0 {
        pts.reverse();
    }
    ShapeFace { pts, lines: f.lines.as_ref().map(|l| l.iter().map(|s| [at(&s[0]), at(&s[1])]).collect()), glass: f.glass, mat: f.mat }
}

fn area3(p: &[P3]) -> (P3, f64) {
    let mut n = [0.0; 3];
    for i in 0..p.len() {
        n = add(n, cross(p[i], p[(i + 1) % p.len()]));
    }
    let len = dot(n, n).sqrt();
    (if len > 1e-12 { mul(n, 1.0 / len) } else { n }, len * 0.5)
}

impl Shapes {
    pub fn new(wanted: HashSet<i64>) -> Shapes {
        Shapes { wanted, ..Default::default() }
    }

    pub fn take(&mut self, layout: &Layout, rec: &Record) {
        if self.classes.is_none() {
            let n = |s: &str| layout.number(s);
            self.classes = Some(Classes { gelement: n("GElement"), geometry: n("Geometry"), edge: n("Edge"), plane: n("Plane"), cyl: n("CylSurf"), cut: n("GConditionCut"), dirs: [n("GConditionDir"), n("GConditionDirection"), n("GConditionHemisphere")], selected: n("GConditionSelected"), ginstance: n("GInstance"), rev: n("SurfRev"), cone: n("ConeSurf"), ruled: n("RuledSurf"), gline: n("GLine"), garc: n("GArc"), gellipse: n("GEllipse"), gspline: n("GHermiteSpline"), ghelix: n("GCylindricalHelix"), patch: n("HermiteSurf") });
        }
        let Some(c) = self.classes.as_ref() else { return };
        if rec.header || rec.class == 0 || rec.class != c.gelement || !self.wanted.contains(&rec.id) {
            return;
        }
        // a placed thing's own record mostly just names its type's shape: such a record is
        // short (in the sample file at most 2,604 bytes, against 4,446 and more with faces of
        // its own; a solid of four faces alone takes more than this)
        if rec.data.len() < OWN_FACES_FROM && self.own_only.contains(&rec.id) {
            return;
        }
        self.stats.records += 1;
        let (objs, whole, numbered) = layout.graph_numbered(rec);
        self.current = rec.id;
        if !whole || objs.first().and_then(|e| e.int("m_elementId")) != Some(rec.id) {
            return;
        }
        self.stats.whole += 1;
        if self.plan_of.contains(&rec.id) {
            let (down, anywhere) = crate::rvt_family::plan_lines(layout, rec, None);
            self.plans.insert(rec.id, crate::rvt_family::type_plan(down, anywhere));
        }
        // the solids that show in a 3D view: not those kept for one viewing direction only
        // (plan symbols, cut shapes), which stand under a condition
        // A record can also show another shape inside itself, moved and turned: either one
        // kept in the record, or the shape of another record (a stair run shows its treads
        // this way, a railing its rails).
        let (ginstance, geometry) = (c.ginstance, c.geometry);
        let mut solids: Vec<(usize, Option<Trf>)> = vec![];
        let mut uses: Vec<(i64, Trf)> = vec![];
        let mut stack: Vec<(usize, Option<Trf>)> = vec![(0, None)];
        let mut seen: HashSet<usize> = HashSet::new();
        while let Some((k, trf)) = stack.pop() {
            let Some(o) = objs.get(k) else { continue };
            if !seen.insert(k) {
                continue;
            }
            let hidden = o.links.iter().filter(|(n, _)| n == "m_oConditions").filter_map(|(_, t)| objs.get(*t)).any(|cond| cond.class == c.cut || cond.class == c.selected || (c.dirs.contains(&cond.class) && cond.int("m_comp") != Some(8)));
            if hidden {
                continue;
            }
            if o.class == geometry {
                solids.push((k, trf));
            }
            if o.class == ginstance {
                let Some(info) = o.link("m_instanceInfo").and_then(|i| objs.get(i)) else { continue };
                let (Some(m), Some(at)) = (info.part_nums("m_Trf", "m_3x3", 9), info.part_nums("m_Trf", "m_or", 3)) else { continue };
                let mut placed: Trf = [0.0; 12];
                placed[..9].copy_from_slice(m);
                placed[9..].copy_from_slice(at);
                if placed.iter().any(|v| !v.is_finite() || v.abs() > 1.0e6) {
                    continue;
                }
                let placed = match &trf {
                    Some(outer) => then(outer, &placed),
                    None => placed,
                };
                match o.link("m_oEmbeddedSymbolGRep") {
                    Some(inner) => stack.push((inner, Some(placed))),
                    None => {
                        if let Some(other) = info.int("m_symbolId").filter(|s| *s > 0 && *s != rec.id) {
                            uses.push((other, placed));
                        }
                    }
                }
                continue;
            }
            let flags = match o.part("m_GInfo", "m_flags") {
                Some(Val::Int(f)) => *f,
                _ => 0,
            };
            // groups with these switches hold single faces that are never drawn (the sides a
            // stair landing or a wall trim is measured from)
            if flags & HELPERS != 0 {
                continue;
            }
            stack.extend(o.links.iter().filter(|(n, _)| n == "m_subNodes").map(|(_, t)| (*t, trf)));
        }
        let number_of: HashMap<usize, u32> = numbered.iter().map(|(n, i)| (*i, *n)).collect();
        let mut faces: Vec<(f64, ShapeFace)> = vec![];
        for (g, trf) in solids {
            let begin = faces.len();
            let closed = self.solid(&objs, &numbered, &number_of, g, &mut faces);
            if let Some(t) = trf {
                for f in &mut faces[begin..] {
                    f.1 = moved(&f.1, &t);
                }
            }
            // a solid made as the mirror image of another is kept inside out as a whole (in the
            // sample door: the handle on the far side of the panel); it is turned round
            if closed && !self.tally(&faces[begin..]) {
                for f in &mut faces[begin..] {
                    f.1.pts.reverse();
                }
            }
        }
        if self.own_only.contains(&rec.id) {
            self.sizes.push((rec.data.len(), !faces.is_empty()));
        }
        self.raw.insert(rec.id, faces);
        self.uses.insert(rec.id, uses);
    }

    /// Call after the last record: puts each shape together with the shapes it shows inside itself.
    pub fn finish(&mut self) {
        fn gather(s: &Shapes, id: i64, depth: u32, out: &mut Vec<(f64, ShapeFace)>) {
            if let Some(own) = s.raw.get(&id) {
                out.extend(own.iter().cloned());
            }
            if depth >= 3 {
                return;
            }
            for (other, placed) in s.uses.get(&id).map(|u| u.as_slice()).unwrap_or(&[]) {
                let mut inner = vec![];
                gather(s, *other, depth + 1, &mut inner);
                out.extend(inner.into_iter().map(|(a, f)| (a, moved(&f, placed))));
            }
        }
        let ids: Vec<i64> = self.raw.keys().cloned().collect();
        for id in ids {
            if self.own_only.contains(&id) && self.raw.get(&id).map(|f| f.is_empty()).unwrap_or(true) {
                continue;
            }
            let mut faces = vec![];
            gather(self, id, 0, &mut faces);
            if faces.is_empty() {
                continue;
            }
            faces.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            // the largest faces are kept; small ones (handles, bevels) only while the shape is still simple
            let mut kept = 0;
            faces.retain(|f| {
                kept += 1;
                kept <= 24 || (kept <= MAX_FACES && f.0 >= SMALL_FACE)
            });
            let plan = self.plans.remove(&id).unwrap_or_default();
            let mut shape = RvtShape { faces: faces.into_iter().map(|f| f.1).collect(), lo: [f64::MAX; 3], hi: [f64::MIN; 3], plan_levels: vec![0; plan.len()], plan, host: None, cuts: vec![] };
            for p in shape.faces.iter().flat_map(|f| f.pts.iter()) {
                for a in 0..3 {
                    shape.lo[a] = shape.lo[a].min(p[a] as f64);
                    shape.hi[a] = shape.hi[a].max(p[a] as f64);
                }
            }
            self.found.insert(id, shape);
        }
        self.raw.clear();
        self.uses.clear();
    }

    /// Reads one solid's faces; says whether all of them could be read.
    fn solid(&mut self, objs: &[Obj], numbered: &HashMap<u32, usize>, number_of: &HashMap<usize, u32>, g: usize, out: &mut Vec<(f64, ShapeFace)>) -> bool {
        let Some(c) = self.classes.as_ref() else { return false };
        let geo = &objs[g];
        // a face that names no outline is no longer part of the solid (the file keeps faces
        // and edges that later steps, like a cut, took away)
        let face_ids: Vec<usize> = geo.links.iter().filter(|(n, _)| n == "m_pFaces").map(|(_, t)| *t).filter(|f| objs.get(*f).and_then(|o| o.link("m_pFirstLoop")).is_some()).collect();
        if face_ids.is_empty() {
            return false;
        }
        self.stats.solids += 1;
        let (begin, mut closed) = (out.len(), true);
        let part = match geo.part("m_GInfo", "m_categoryId") {
            Some(Val::Int(style)) => self.styles.get(style).copied().unwrap_or(-1),
            _ => -1,
        };
        let glass = GLASS.contains(&part);
        let part_mat = match geo.part("m_GInfo", "m_categoryId") {
            Some(Val::Int(style)) => self.style_mats.get(style).copied().unwrap_or(0),
            _ => 0,
        };
        // a line or an arc, and the places along it where it starts and ends
        let curve_of = |k: usize| -> Option<(Curve, (f64, f64))> {
            let o = objs.get(k)?;
            let ends = o.nums("m_endParams", 2)?;
            let span = (ends[0], ends[1]);
            if o.class == c.gline {
                Some((Curve::Line { o: xyz(o.nums("m_origin", 3)?), d: xyz(o.nums("m_dirVec", 3)?) }, span))
            } else if o.class == c.garc {
                Some((Curve::Arc { c: xyz(o.nums("m_center", 3)?), x: xyz(o.nums("m_xVec", 3)?), y: xyz(o.nums("m_yVec", 3)?), r: o.num("m_radius")? }, span))
            } else if o.class == c.gellipse {
                // an ellipse is an arc whose two directions have their own lengths
                Some((Curve::Arc { c: xyz(o.nums("m_center", 3)?), x: mul(xyz(o.nums("m_xVec", 3)?), o.num("m_xLen")?), y: mul(xyz(o.nums("m_yVec", 3)?), o.num("m_yLen")?), r: 1.0 }, span))
            } else if o.class == c.ghelix {
                Some((Curve::Helix { c: xyz(o.nums("m_basePnt", 3)?), x: xyz(o.nums("m_xVec", 3)?), y: xyz(o.nums("m_yVec", 3)?), z: xyz(o.nums("m_zVec", 3)?), r: o.num("m_radius")?, rise: o.num("m_pitchOver2PI")? }, span))
            } else if o.class == c.gspline {
                // a free-form curve: points it passes through, each with the place along the
                // curve where it does and the way the curve is heading there
                let Some(Val::Rows(rows)) = o.get("m_NodeArray") else { return None };
                let mut nodes = vec![];
                for row in rows {
                    let part = |n: &str| row.iter().find(|(k, _)| k == n).map(|(_, v)| v);
                    let (Some(Val::Nums(p)), Some(Val::Nums(t)), Some(Val::Num(at))) = (part("m_iPoint"), part("m_iTangent"), part("m_iParametr")) else { return None };
                    if p.len() != 3 || t.len() != 3 {
                        return None;
                    }
                    nodes.push((*at, xyz(p), xyz(t)));
                }
                (nodes.len() >= 2).then_some((Curve::Spline(nodes), span))
            } else {
                None
            }
        };
        // the surface under each face, and whether the face looks the other way
        let surf_of = |f: usize| -> Option<(Surf, bool)> {
            let s = objs.get(objs.get(f)?.link("m_pSurf")?)?;
            let turned = s.flag("m_orientFlag");
            if s.class == c.plane {
                Some((Surf::Flat { o: xyz(s.nums("m_origin", 3)?), x: xyz(s.nums("m_xVec", 3)?), y: xyz(s.nums("m_yVec", 3)?) }, turned))
            } else if s.class == c.cyl {
                Some((Surf::Round { c: xyz(s.nums("m_center", 3)?), x: xyz(s.nums("m_xVec", 3)?), y: xyz(s.nums("m_yVec", 3)?), z: xyz(s.nums("m_zVec", 3)?), r: s.num("m_radius")? }, turned))
            } else if s.class == c.rev {
                let (profile, _) = curve_of(s.link("m_pProfileCurve")?)?;
                Some((Surf::Turned { c: xyz(s.nums("m_center", 3)?), x: xyz(s.nums("m_xVec", 3)?), y: xyz(s.nums("m_yVec", 3)?), z: xyz(s.nums("m_zVec", 3)?), profile }, turned))
            } else if s.class == c.cone {
                Some((Surf::Cone { c: xyz(s.nums("m_center", 3)?), x: xyz(s.nums("m_xVec", 3)?), y: xyz(s.nums("m_yVec", 3)?), z: xyz(s.nums("m_zVec", 3)?), half: s.num("m_halfAngle")? }, turned))
            } else if s.class == c.ruled {
                let (a, a_span) = curve_of(s.link("m_pProfileCurve1")?)?;
                let (b, b_span) = curve_of(s.link("m_pProfileCurve2")?)?;
                Some((Surf::Ruled { a, a_span, b, b_span }, turned))
            } else if s.class == c.patch {
                // a free-form surface: a grid of points, each with the way the surface runs
                // along u and along v there and how those two change together
                let (Some(Val::Nums(us)), Some(Val::Nums(vs)), Some(Val::Rows(rows))) = (s.get("m_uParams"), s.get("m_vParams"), s.get("m_NodeArray")) else { return None };
                if us.len() < 2 || vs.len() < 2 || rows.len() != us.len() * vs.len() {
                    return None;
                }
                let mut nodes = vec![];
                for row in rows {
                    let part = |n: &str| row.iter().find(|(k, _)| k == n).map(|(_, v)| v);
                    let (Some(Val::Nums(p)), Some(Val::Nums(t)), Some(Val::Nums(m))) = (part("m_iPoint"), part("m_iTangent"), part("m_iMixedDer")) else { return None };
                    if p.len() != 3 || t.len() != 6 || m.len() != 3 {
                        return None;
                    }
                    nodes.push([xyz(p), xyz(&t[..3]), xyz(&t[3..]), xyz(m)]);
                }
                Some((Surf::Patch { us: us.clone(), vs: vs.clone(), nodes }, turned))
            } else {
                None
            }
        };
        let surfs: HashMap<usize, Option<(Surf, bool)>> = face_ids.iter().map(|f| (*f, surf_of(*f))).collect();
        let mut around: HashMap<usize, Vec<Vec<Uv>>> = HashMap::new();
        for (_, ei) in geo.links.iter().filter(|(n, _)| n == "m_pEdges") {
            let Some(e) = objs.get(*ei).filter(|e| e.class == c.edge) else { continue };
            let Some(sides) = e.nums("m_pFace", 2) else { continue };
            // an edge that has no next and no previous edge is not part of any outline
            let linked = |n: &str| e.nums(n, 2).map(|v| v[0] != 0.0 || v[1] != 0.0).unwrap_or(true);
            if !linked("m_next") && !linked("m_prev") {
                continue;
            }
            let rows = |n: &str| -> Vec<&[f64]> {
                match e.get(n) {
                    Some(Val::Rows(rows)) => rows.iter().filter_map(|r| r.iter().find_map(|(_, v)| if let Val::Nums(x) = v { (x.len() == 4).then_some(x.as_slice()) } else { None })).collect(),
                    _ => vec![],
                }
            };
            let ends = rows("m_firstAndLastEdgePnts");
            if ends.len() != 2 {
                continue;
            }
            let mut pts = vec![ends[0]];
            pts.extend(rows("m_interiorEdgePnts"));
            pts.push(ends[1]);
            let mut placed: Vec<Vec<P3>> = vec![];
            for k in 0..2 {
                let Some(f) = numbered.get(&(sides[k] as u32)).copied().filter(|f| surfs.contains_key(f)) else { continue };
                let line: Vec<Uv> = pts.iter().map(|p| [p[k * 2], p[k * 2 + 1]]).collect();
                if let Some(Some((s, _))) = surfs.get(&f) {
                    placed.push(line.iter().map(|p| s.at(*p)).collect());
                }
                around.entry(f).or_default().push(line);
            }
            if placed.len() == 2 {
                self.stats.checked_edges += 1;
                let same = placed[0].iter().zip(placed[1].iter()).all(|(a, b)| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-3));
                if same {
                    self.stats.agreeing_edges += 1;
                }
            }
        }
        for f in face_ids {
            // the face's own material goes before that of the part of the category it belongs to
            let mat = objs.get(f).and_then(|o| o.int("m_renderStyleId")).filter(|m| *m > 0).unwrap_or(part_mat);
            // a face can itself be marked as looking the other way from its surface
            let face_turned = objs.get(f).and_then(|o| o.int("m_faceFlags_v9")).map(|v| v & 2 != 0).unwrap_or(false);
            let Some(Some((surf, turned))) = surfs.get(&f) else {
                self.stats.other_faces += 1;
                if let Some(s) = objs.get(f).and_then(|o| o.link("m_pSurf")).and_then(|s| objs.get(s)) {
                    let k = self.other_kinds.entry(s.class).or_insert((0, self.current));
                    k.0 += 1;
                }
                closed = false;
                continue;
            };
            // the side of the surface that is the outside: the side its directions give when
            // the surface's switch is on, the other side when the face is marked as turned
            let along = *turned != face_turned;
            // the outlines: followed from edge to edge the way the file links them, and when
            // that does not work out, put together from edges whose ends meet
            let walked = match walk(objs, numbered, number_of, c.edge, f, &|p| surf.at(p)) {
                Ok(l) if !l.is_empty() => Some(l),
                Ok(_) => {
                    *self.why.entry("no outline at all").or_default() += 1;
                    None
                }
                Err(why) => {
                    *self.why.entry(why).or_default() += 1;
                    None
                }
            };
            let by_ends = around.remove(&f);
            let found = match walked {
                Some(l) => {
                    self.stats.walked_faces += 1;
                    // a check: seen from outside, the outside outline runs anticlockwise
                    let big = l.iter().map(|x| area_uv(x)).fold(0.0f64, |m, a| if a.abs() > m.abs() { a } else { m });
                    if (big > 0.0) == along {
                        self.stats.turn_agrees += 1;
                    }
                    Some(l)
                }
                None => by_ends.and_then(chain).filter(|l| !l.is_empty()),
            };
            let Some(mut loops) = found else {
                self.stats.open_faces += 1;
                closed = false;
                continue;
            };
            loops.sort_by(|a, b| area_uv(b).abs().partial_cmp(&area_uv(a).abs()).unwrap_or(std::cmp::Ordering::Equal));
            let mut outer = loops.remove(0);
            if area_uv(&outer) < 0.0 {
                outer.reverse();
            }
            let sign = if along { 1.0 } else { -1.0 };
            // a face is kept the way round that looks outwards
            let push = |uv: &[Uv], lines: Option<Vec<[Uv; 2]>>, out: &mut Vec<(f64, ShapeFace)>| {
                let mut pts: Vec<P3> = vec![];
                for p in uv {
                    let q = surf.at(*p);
                    if pts.last().map(|l| (0..3).all(|i| (l[i] - q[i]).abs() < 1e-7)).unwrap_or(false) {
                        continue;
                    }
                    pts.push(q);
                }
                if pts.len() < 3 || pts.iter().any(|p| p.iter().any(|v| !v.is_finite() || v.abs() > 1.0e6)) {
                    return;
                }
                let (n, a) = area3(&pts);
                if a < 1e-6 {
                    return;
                }
                let mid = uv.iter().fold([0.0, 0.0], |s, p| [s[0] + p[0] / uv.len() as f64, s[1] + p[1] / uv.len() as f64]);
                if dot(n, mul(surf.out(mid), sign)) < 0.0 {
                    pts.reverse();
                }
                let small = |p: P3| [p[0] as f32, p[1] as f32, p[2] as f32];
                out.push((a, ShapeFace { glass, mat, pts: pts.into_iter().map(small).collect(), lines: lines.map(|l| l.into_iter().map(|s| [small(surf.at(s[0])), small(surf.at(s[1]))]).collect()) }));
            };
            match surf {
                Surf::Flat { .. } => {
                    self.stats.flat_faces += 1;
                    if loops.is_empty() {
                        push(&outer, None, out);
                    } else {
                        // the other outlines, largest first, are holes in the area they lie in;
                        // one lying in none is an area of its own beside it (a door's two
                        // panels can be one face)
                        let mut areas: Vec<(Vec<Uv>, Vec<Vec<Uv>>)> = vec![(outer, vec![])];
                        for mut h in loops {
                            let mid = [(h[0][0] + h[1][0]) / 2.0, (h[0][1] + h[1][1]) / 2.0];
                            match areas.iter_mut().find(|(o, _)| inside_uv(mid, o)) {
                                Some((_, holes)) => {
                                    if area_uv(&h) > 0.0 {
                                        h.reverse();
                                    }
                                    holes.push(h);
                                }
                                None => {
                                    if area_uv(&h) < 0.0 {
                                        h.reverse();
                                    }
                                    areas.push((h, vec![]));
                                }
                            }
                        }
                        if areas.len() > 1 {
                            self.stats.split_faces += 1;
                        }
                        for (outer, holes) in areas {
                            if holes.is_empty() {
                                push(&outer, None, out);
                                continue;
                            }
                            let mut lines: Vec<[Uv; 2]> = vec![];
                            for l in std::iter::once(&outer).chain(holes.iter()) {
                                for i in 0..l.len() {
                                    lines.push([l[i], l[(i + 1) % l.len()]]);
                                }
                            }
                            let all = with_holes(outer, holes);
                            push(&all, Some(lines), out);
                        }
                    }
                }
                // a curved face is cut into cells along u and v, each drawn flat
                _ => {
                    self.stats.round_faces += 1;
                    let (lo, hi) = outer.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
                    let (nu, nv, comes_round) = surf.grid(hi[0] - lo[0], hi[1] - lo[1]);
                    let full = comes_round && hi[0] - lo[0] > std::f64::consts::TAU - 1e-3;
                    let step = |axis: usize, i: usize, n: usize| lo[axis] + (hi[axis] - lo[axis]) * i as f64 / n as f64;
                    for i in 0..nu {
                        let (a, b) = (step(0, i, nu), step(0, i + 1, nu));
                        let strip = clip(&clip(&outer, 0, a, true), 0, b, false);
                        if strip.len() < 3 {
                            continue;
                        }
                        for j in 0..nv {
                            let (c0, c1) = (step(1, j, nv), step(1, j + 1, nv));
                            let cell = if nv == 1 { strip.clone() } else { clip(&clip(&strip, 1, c0, true), 1, c1, false) };
                            if cell.len() < 3 {
                                continue;
                            }
                            // the cuts between cells are not outlines; the first and last side
                            // are, unless the face goes all the way round
                            let mut lines = vec![];
                            for k in 0..cell.len() {
                                let (p, q) = (cell[k], cell[(k + 1) % cell.len()]);
                                let on = |axis: usize, at: f64| (p[axis] - at).abs() < 1e-9 && (q[axis] - at).abs() < 1e-9;
                                let cut = (on(0, a) && (i > 0 || full)) || (on(0, b) && (i + 1 < nu || full)) || (on(1, c0) && j > 0) || (on(1, c1) && j + 1 < nv);
                                if !cut {
                                    lines.push([p, q]);
                                }
                            }
                            push(&cell, Some(lines), out);
                        }
                    }
                }
            }
        }
        if out.len() > begin {
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in out[begin..].iter().flat_map(|f| f.1.pts.iter()) {
                for a in 0..3 {
                    lo[a] = lo[a].min(p[a]);
                    hi[a] = hi[a].max(p[a]);
                }
            }
            let thin = (0..3).map(|a| hi[a] - lo[a]).fold(f32::MAX, f32::min) < 0.09;
            let k = self.kinds.entry(part).or_default();
            k.0 += 1;
            k.1 += thin as usize;
        }
        closed && out.len() > begin
    }

    /// A check on a closed solid as it stands in its shape: faces that all look outwards
    /// enclose a volume above zero, and their area arrows add up to nothing.
    /// Says whether the solid came out looking outwards.
    fn tally(&mut self, faces: &[(f64, ShapeFace)]) -> bool {
        let (mut volume, mut sum, mut total) = (0.0, [0.0; 3], 0.0);
        for (_, f) in faces {
            let pts: Vec<P3> = f.pts.iter().map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]).collect();
            let (n, a) = area3(&pts);
            volume += dot(pts[0], n) * a / 3.0;
            sum = add(sum, mul(n, a));
            total += a;
        }
        let even = dot(sum, sum).sqrt() < 0.02 * total;
        if volume > 0.0 {
            self.stats.outward_solids += 1;
            self.stats.outward_even += even as usize;
        } else {
            self.stats.inward_solids += 1;
            self.stats.inward_even += even as usize;
        }
        volume > 0.0
    }
}

/// Reads the shapes kept under the given element numbers.
pub fn read_shapes(path: &std::path::Path, wanted: HashSet<i64>) -> Result<Shapes, String> {
    let mut s = Shapes::new(wanted);
    crate::rvt::scan_records(path, &mut |l, r| s.take(l, r))?;
    s.finish();
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Study (only with BIMCRAFT_STUDY set): which other kinds of elements keep a shape of their own.
    #[test]
    fn study_other_shapes() {
        let arch = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\Snowdon Towers Sample Architectural.rvt");
        let Ok(names) = std::env::var("BIMCRAFT_STUDY") else { return };
        if !arch.exists() {
            return;
        }
        let names: Vec<&str> = names.split(',').collect();
        let mut ids: HashMap<i64, (String, bool)> = HashMap::new();
        let mut parts = crate::rvt_parts::Parts::new();
        crate::rvt::read_with(arch, &mut |l, r| {
            parts.take(l, r);
            if r.header {
                return;
            }
            if let Some(c) = l.by_index(r.class).filter(|c| names.contains(&c.name.as_str())) {
                let own = l.own_fields(r);
                let ok = own.as_ref().map(|e| e.own(false)).unwrap_or(false);
                ids.insert(r.id, (format!("{}{}", c.name, if own.is_none() { " (own fields unread)" } else { "" }), ok));
            }
        })
        .unwrap();
        parts.finish();
        // placed families whose type was not found: what is the record under the type's number?
        let lost: HashSet<i64> = parts.instances.iter().filter(|i| !parts.symbols.contains_key(&i.symbol_id)).map(|i| i.symbol_id).collect();
        println!("placed families without a type: {} (distinct types {})", parts.instances.iter().filter(|i| !parts.symbols.contains_key(&i.symbol_id)).count(), lost.len());
        let mut s = Shapes::new(ids.keys().cloned().chain(parts.instances.iter().map(|i| i.symbol_id)).chain(lost.iter().cloned()).chain(parts.instance_ids.iter().cloned()).chain(parts.shape_symbols.iter().cloned()).collect());
        s.own_only = parts.instance_ids.iter().cloned().collect();
        s.styles = parts.styles.clone();
        let mut lost_class: HashMap<String, usize> = HashMap::new();
        let mut class_names: HashMap<u16, String> = HashMap::new();
        crate::rvt::scan_records(arch, &mut |l, r| {
            if class_names.is_empty() {
                for k in 1..6000u16 {
                    if let Some(c) = l.by_index(k) {
                        class_names.insert(k, c.name.clone());
                    }
                }
            }
            if lost.contains(&r.id) && r.class != l.number("GElement") {
                *lost_class.entry(l.by_index(r.class).map(|c| c.name.clone()).unwrap_or_default()).or_default() += 1;
            }
            s.take(l, r)
        })
        .unwrap();
        s.finish();
        println!("records under the lost types' numbers: {:?}", lost_class);
        let with: Vec<usize> = s.sizes.iter().filter(|x| x.1).map(|x| x.0).collect();
        let smallest = with.iter().cloned().min().unwrap_or(0);
        let mut without: Vec<usize> = s.sizes.iter().filter(|x| !x.1).map(|x| x.0).collect();
        without.sort();
        println!("own records of placed things: {} with faces (smallest {} bytes), {} without (largest {:?}, middle {:?}, {} smaller than the smallest with faces)", with.len(), smallest, without.len(), without.last(), without.get(without.len() / 2), without.iter().filter(|x| **x < smallest).count());
        println!("{:?} not followed: {:?}", s.stats, s.why);
        for (k, (n, example)) in &s.other_kinds {
            println!("  surface not worked out: {} on {n} faces, for one in record {example}", class_names.get(k).map(|x| x.as_str()).unwrap_or("?"));
        }
        let mut per: std::collections::BTreeMap<String, (usize, usize, usize, usize)> = Default::default();
        for (id, (name, ok)) in &ids {
            let e = per.entry(name.clone()).or_default();
            e.0 += 1;
            e.1 += *ok as usize;
            if let Some(sh) = s.found.get(id) {
                e.2 += 1;
                e.3 += sh.faces.len();
            }
        }
        for (name, (n, ok, shaped, faces)) in per {
            println!("{name}: {n} elements, {ok} standing in the model, {shaped} with a shape of their own, {faces} faces");
        }
        let own_shape = parts.instance_ids.iter().filter(|i| s.found.contains_key(i)).count();
        println!("placed families with a shape under their own number: {} of {}; lost types with a shape: {}", own_shape, parts.instance_ids.len(), lost.iter().filter(|i| s.found.contains_key(i)).count());
        for (i, id) in parts.instances.iter().zip(parts.instance_ids.iter()).filter(|(_, id)| s.found.contains_key(id)).take(6) {
            let sh = &s.found[id];
            println!("  own shape of {} (type {} known {}): at {:.1?}, box {:.1?} to {:.1?}", id, i.symbol_id, parts.symbols.contains_key(&i.symbol_id), i.origin, sh.lo, sh.hi);
        }
    }

    #[test]
    fn sample_door_type_gives_its_true_shape() {
        let arch = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\Snowdon Towers Sample Architectural.rvt");
        if !arch.exists() {
            return;
        }
        let t = std::time::Instant::now();
        let s = read_shapes(arch, [1174768i64].into_iter().collect()).unwrap();
        if std::env::var("BIMCRAFT_SHOW").is_ok() {
            println!("{:?} in {:.1} s; not followed: {:?}", s.stats, t.elapsed().as_secs_f64(), s.why);
            for (id, sh) in &s.found {
                println!("shape {id}: {} faces, box {:?} to {:?}", sh.faces.len(), sh.lo, sh.hi);
            }
        }
        if let Ok(ids) = std::env::var("BIMCRAFT_SHAPES") {
            // study: the largest faces of the given types
            let mut parts = crate::rvt_parts::Parts::new();
            crate::rvt::read_with(arch, &mut |l, r| parts.take(l, r)).unwrap();
            let mut s = Shapes::new(ids.split(',').filter_map(|i| i.trim().parse().ok()).collect());
            s.styles = parts.styles.clone();
            crate::rvt::scan_records(arch, &mut |l, r| s.take(l, r)).unwrap();
            s.finish();
            println!("{:?} kinds {:?}", s.stats, s.kinds);
            for (id, sh) in &s.found {
                println!("shape {id}: {} faces, box {:.2?} to {:.2?}", sh.faces.len(), sh.lo, sh.hi);
                for f in sh.faces.iter().take(10) {
                    let pts: Vec<P3> = f.pts.iter().map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]).collect();
                    let (n, a) = area3(&pts);
                    println!("   area {a:.2} normal {n:.2?} glass {} corners {} first {:.2?}", f.glass, pts.len(), pts[0]);
                }
            }
        }
        let door = s.found.get(&1174768).expect("the door type's shape");
        assert!(door.faces.len() > 40, "{} faces", door.faces.len());
        // the shape stays inside the box the type itself gives: 40 inches wide, 88 high
        assert!(door.lo[0] > -1.75 && door.hi[0] < 1.75 && door.lo[2] > -0.01 && door.hi[2] < 7.40, "{:?} {:?}", door.lo, door.hi);
        // an edge is given on both of the faces it joins: both must give the same points
        assert!(s.stats.checked_edges > 100 && s.stats.agreeing_edges == s.stats.checked_edges, "{:?}", s.stats);
        // and its solids come out the right way round
        // (the far side's handle, two solids, is kept as a mirror image, inside out, and is
        // turned round on reading); all ten solids are closed now that turned faces are read
        assert!(s.stats.outward_solids + s.stats.inward_solids == 10 && s.stats.inward_solids <= 2 && s.stats.outward_even + s.stats.inward_even == 10, "{:?}", s.stats);
        // every outline could be followed, and runs anticlockwise seen from the side the
        // surface's switch and the face's own mark call the outside
        assert!(s.stats.walked_faces == 130 && s.stats.turn_agrees == 130 && s.stats.open_faces == 0 && s.stats.other_faces == 0, "{:?}", s.stats);
    }
}
