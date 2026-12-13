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
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RvtShape {
    pub faces: Vec<ShapeFace>,
    pub lo: [f64; 3],
    pub hi: [f64; 3],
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
}

#[derive(Default)]
pub struct Shapes {
    pub wanted: HashSet<i64>,
    pub found: HashMap<i64, RvtShape>,
    /// line styles by number: the category (or part of one) each stands for
    pub styles: std::collections::BTreeMap<i64, i64>,
    /// for study: per part-of-category number, how many solids and how many of them are thin sheets
    pub kinds: std::collections::BTreeMap<i64, (usize, usize)>,
    pub stats: ShapeStats,
    classes: Option<Classes>,
}

/// The most faces kept for one shape (the largest ones are kept).
const MAX_FACES: usize = 160;
/// Faces under this area (square feet) are left out of shapes that have many faces.
const SMALL_FACE: f64 = 0.02;
/// The parts of categories that are see-through. Found by looking: in the sample files the
/// solids of these parts are thin sheets set inside door panels and window frames.
const GLASS: [i64; 2] = [-2000031, -2000016];
/// Round faces are cut into flat strips this wide (radians).
const STRIP: f64 = std::f64::consts::PI / 8.0;

type P3 = [f64; 3];
type Uv = [f64; 2];

fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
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

/// A surface a face lies on, with the rule that turns a position on it into a point.
#[derive(Clone, Copy)]
enum Surf {
    /// origin + u * x + v * y
    Flat { o: P3, x: P3, y: P3 },
    /// centre + radius * (cos u * x + sin u * y) + v * z
    Round { c: P3, x: P3, y: P3, z: P3, r: f64 },
}

impl Surf {
    fn at(&self, p: Uv) -> P3 {
        match self {
            Surf::Flat { o, x, y } => add(*o, add(mul(*x, p[0]), mul(*y, p[1]))),
            Surf::Round { c, x, y, z, r } => add(*c, add(add(mul(*x, r * p[0].cos()), mul(*y, r * p[0].sin())), mul(*z, p[1]))),
        }
    }
    /// The direction that points away from the surface at a position, before the face's
    /// own "turned round" switch.
    fn out(&self, p: Uv) -> P3 {
        match self {
            Surf::Flat { x, y, .. } => cross(*x, *y),
            Surf::Round { x, y, .. } => add(mul(*x, p[0].cos()), mul(*y, p[0].sin())),
        }
    }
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

/// The part of an outline on one side of the line u = at.
fn clip_u(p: &[Uv], at: f64, keep_above: bool) -> Vec<Uv> {
    let mut out = vec![];
    let side = |q: Uv| if keep_above { q[0] - at } else { at - q[0] };
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (da, db) = (side(a), side(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            let t = da / (da - db);
            out.push([at, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

/// Makes one outline of an outer outline (anticlockwise) and the holes in it (clockwise),
/// by a cut from the outer outline to each hole.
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
            self.classes = Some(Classes { gelement: n("GElement"), geometry: n("Geometry"), edge: n("Edge"), plane: n("Plane"), cyl: n("CylSurf"), cut: n("GConditionCut"), dirs: [n("GConditionDir"), n("GConditionDirection"), n("GConditionHemisphere")], selected: n("GConditionSelected") });
        }
        let Some(c) = self.classes.as_ref() else { return };
        if rec.header || rec.class == 0 || rec.class != c.gelement || !self.wanted.contains(&rec.id) {
            return;
        }
        self.stats.records += 1;
        let (objs, whole, numbered) = layout.graph_numbered(rec);
        if !whole || objs.first().and_then(|e| e.int("m_elementId")) != Some(rec.id) {
            return;
        }
        self.stats.whole += 1;
        // the solids that show in a 3D view: not those kept for one viewing direction only
        // (plan symbols, cut shapes), which stand under a condition
        let mut solids: Vec<usize> = vec![];
        let mut stack = vec![0usize];
        let mut seen: HashSet<usize> = HashSet::new();
        while let Some(k) = stack.pop() {
            let Some(o) = objs.get(k) else { continue };
            if !seen.insert(k) {
                continue;
            }
            let hidden = o.links.iter().filter(|(n, _)| n == "m_oConditions").filter_map(|(_, t)| objs.get(*t)).any(|cond| cond.class == c.cut || cond.class == c.selected || (c.dirs.contains(&cond.class) && cond.int("m_comp") != Some(8)));
            if hidden {
                continue;
            }
            if o.class == c.geometry {
                solids.push(k);
            }
            stack.extend(o.links.iter().filter(|(n, _)| n == "m_subNodes").map(|(_, t)| *t));
        }
        let mut faces: Vec<(f64, ShapeFace)> = vec![];
        for g in solids {
            self.solid(&objs, &numbered, g, &mut faces);
        }
        if faces.is_empty() {
            return;
        }
        faces.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        // the largest faces are kept; small ones (handles, bevels) only while the shape is still simple
        let mut kept = 0;
        faces.retain(|f| {
            kept += 1;
            kept <= 24 || (kept <= MAX_FACES && f.0 >= SMALL_FACE)
        });
        let mut shape = RvtShape { faces: faces.into_iter().map(|f| f.1).collect(), lo: [f64::MAX; 3], hi: [f64::MIN; 3] };
        for p in shape.faces.iter().flat_map(|f| f.pts.iter()) {
            for a in 0..3 {
                shape.lo[a] = shape.lo[a].min(p[a] as f64);
                shape.hi[a] = shape.hi[a].max(p[a] as f64);
            }
        }
        self.found.insert(rec.id, shape);
    }

    fn solid(&mut self, objs: &[Obj], numbered: &HashMap<u32, usize>, g: usize, out: &mut Vec<(f64, ShapeFace)>) {
        let Some(c) = self.classes.as_ref() else { return };
        let geo = &objs[g];
        let face_ids: Vec<usize> = geo.links.iter().filter(|(n, _)| n == "m_pFaces").map(|(_, t)| *t).collect();
        if face_ids.is_empty() {
            return;
        }
        self.stats.solids += 1;
        let (begin, mut closed) = (out.len(), true);
        let part = match geo.part("m_GInfo", "m_categoryId") {
            Some(Val::Int(style)) => self.styles.get(style).copied().unwrap_or(-1),
            _ => -1,
        };
        let glass = GLASS.contains(&part);
        // the surface under each face, and whether the face looks the other way
        let surf_of = |f: usize| -> Option<(Surf, bool)> {
            let s = objs.get(objs.get(f)?.link("m_pSurf")?)?;
            let turned = s.flag("m_orientFlag");
            if s.class == c.plane {
                Some((Surf::Flat { o: xyz(s.nums("m_origin", 3)?), x: xyz(s.nums("m_xVec", 3)?), y: xyz(s.nums("m_yVec", 3)?) }, turned))
            } else if s.class == c.cyl {
                Some((Surf::Round { c: xyz(s.nums("m_center", 3)?), x: xyz(s.nums("m_xVec", 3)?), y: xyz(s.nums("m_yVec", 3)?), z: xyz(s.nums("m_zVec", 3)?), r: s.num("m_radius")? }, turned))
            } else {
                None
            }
        };
        let surfs: HashMap<usize, Option<(Surf, bool)>> = face_ids.iter().map(|f| (*f, surf_of(*f))).collect();
        let mut around: HashMap<usize, Vec<Vec<Uv>>> = HashMap::new();
        for (_, ei) in geo.links.iter().filter(|(n, _)| n == "m_pEdges") {
            let Some(e) = objs.get(*ei).filter(|e| e.class == c.edge) else { continue };
            let Some(sides) = e.nums("m_pFace", 2) else { continue };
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
            let Some(Some((surf, turned))) = surfs.get(&f) else {
                self.stats.other_faces += 1;
                closed = false;
                continue;
            };
            let Some(mut loops) = around.remove(&f).and_then(chain).filter(|l| !l.is_empty()) else {
                self.stats.open_faces += 1;
                closed = false;
                continue;
            };
            loops.sort_by(|a, b| area_uv(b).abs().partial_cmp(&area_uv(a).abs()).unwrap_or(std::cmp::Ordering::Equal));
            let mut outer = loops.remove(0);
            if area_uv(&outer) < 0.0 {
                outer.reverse();
            }
            // the surface's own switch says whether its outward side is the side its directions give
            let sign = if *turned { 1.0 } else { -1.0 };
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
                out.push((a, ShapeFace { glass, pts: pts.into_iter().map(small).collect(), lines: lines.map(|l| l.into_iter().map(|s| [small(surf.at(s[0])), small(surf.at(s[1]))]).collect()) }));
            };
            match surf {
                Surf::Flat { .. } => {
                    self.stats.flat_faces += 1;
                    if loops.is_empty() {
                        push(&outer, None, out);
                    } else {
                        let mut lines: Vec<[Uv; 2]> = vec![];
                        let mut holes = vec![];
                        for mut h in loops {
                            if area_uv(&h) > 0.0 {
                                h.reverse();
                            }
                            holes.push(h);
                        }
                        for l in std::iter::once(&outer).chain(holes.iter()) {
                            for i in 0..l.len() {
                                lines.push([l[i], l[(i + 1) % l.len()]]);
                            }
                        }
                        let all = with_holes(outer, holes);
                        push(&all, Some(lines), out);
                    }
                }
                Surf::Round { .. } => {
                    self.stats.round_faces += 1;
                    let (lo, hi) = outer.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[0]), hi.max(p[0])));
                    let n = (((hi - lo) / STRIP).ceil() as usize).clamp(1, 24);
                    let full = hi - lo > std::f64::consts::TAU - 1e-3;
                    for i in 0..n {
                        let (a, b) = (lo + (hi - lo) * i as f64 / n as f64, lo + (hi - lo) * (i + 1) as f64 / n as f64);
                        let strip = clip_u(&clip_u(&outer, a, true), b, false);
                        if strip.len() < 3 {
                            continue;
                        }
                        // the cuts between strips are not outlines; the first and last side are,
                        // unless the face goes all the way round
                        let mut lines = vec![];
                        for k in 0..strip.len() {
                            let (p, q) = (strip[k], strip[(k + 1) % strip.len()]);
                            let on = |u: f64| (p[0] - u).abs() < 1e-9 && (q[0] - u).abs() < 1e-9;
                            let cut = (on(a) && (i > 0 || full)) || (on(b) && (i + 1 < n || full));
                            if !cut {
                                lines.push([p, q]);
                            }
                        }
                        push(&strip, Some(lines), out);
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
        // a closed solid whose faces all look outwards encloses a volume above zero
        if closed && out.len() > begin {
            let mut volume = 0.0;
            for (_, f) in &out[begin..] {
                let pts: Vec<P3> = f.pts.iter().map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]).collect();
                let (n, a) = area3(&pts);
                volume += dot(sub(pts[0], [0.0; 3]), n) * a / 3.0;
            }
            if volume > 0.0 {
                self.stats.outward_solids += 1;
            } else {
                self.stats.inward_solids += 1;
            }
        }
    }
}

/// Reads the shapes kept under the given element numbers.
pub fn read_shapes(path: &std::path::Path, wanted: HashSet<i64>) -> Result<Shapes, String> {
    let mut s = Shapes::new(wanted);
    crate::rvt::scan_records(path, &mut |l, r| s.take(l, r))?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn sample_door_type_gives_its_true_shape() {
        let arch = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\Snowdon Towers Sample Architectural.rvt");
        if !arch.exists() {
            return;
        }
        let t = std::time::Instant::now();
        let s = read_shapes(arch, [1174768i64].into_iter().collect()).unwrap();
        if std::env::var("ATRIUM_SHOW").is_ok() {
            println!("{:?} in {:.1} s", s.stats, t.elapsed().as_secs_f64());
            for (id, sh) in &s.found {
                println!("shape {id}: {} faces, box {:?} to {:?}", sh.faces.len(), sh.lo, sh.hi);
            }
        }
        if let Ok(ids) = std::env::var("ATRIUM_SHAPES") {
            // study: the largest faces of the given types
            let mut parts = crate::rvt_parts::Parts::new();
            crate::rvt::read_with(arch, &mut |l, r| parts.take(l, r)).unwrap();
            let mut s = Shapes::new(ids.split(',').filter_map(|i| i.trim().parse().ok()).collect());
            s.styles = parts.styles.clone();
            crate::rvt::scan_records(arch, &mut |l, r| s.take(l, r)).unwrap();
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
        assert!(s.stats.outward_solids >= 8 && s.stats.inward_solids == 0, "{:?}", s.stats);
    }
}
