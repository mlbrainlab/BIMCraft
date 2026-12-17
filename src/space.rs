//! Questions about where things are: what a ray meets, which rooms lie side by side and which
//! doors join them, what stands in the way, what hangs on what.

use crate::geom::*;
use crate::kit::{bounds, convex_parts, V3};
use crate::model::*;
use crate::render::{elem_geometry, Face, Solid};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

/// One thing with its solid shape.
pub struct Body {
    pub id: Id,
    pub kind: Kind,
    pub lo: V3,
    pub hi: V3,
    pub faces: Vec<Face>,
    pub solids: Vec<Solid>,
}
/// The shapes of everything, worked out once for many questions.
pub struct Scene(pub Vec<Body>);

/// Is it something one can touch (rooms, notes and helper lines are not)?
pub fn solid_kind(k: Kind) -> bool {
    use Kind::*;
    !k.is_anno() && !matches!(k, Room | Space | Area | AreaLine | RoomSep | SpaceSep | RefPlane | SectionMark | Matchline | ScopeBox | PlanRegion | PropertyLine | ModelLine | PointLoad | LineLoad | AreaLoad | Support | AnaMember | AnaPanel | Shaft | Opening | PointCloud)
}
impl Body {
    fn of(doc: &Doc, e: &Element) -> Option<Body> {
        let (solids, faces) = elem_geometry(doc, e);
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        let mut add = |p: V3| (0..3).for_each(|k| (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k])));
        faces.iter().flat_map(|f| &f.pts).for_each(|p| add(*p));
        for s in &solids {
            s.poly.iter().for_each(|p| [s.z0, s.z1].iter().for_each(|z| add([p.x, p.y, *z])));
        }
        (lo[0] <= hi[0]).then_some(Body { id: e.id, kind: e.kind, lo, hi, faces, solids })
    }
    /// Its shape as upright prisms with convex outlines; things with only faces count as their box.
    fn blocks(&self) -> Vec<(Vec<P2>, f64, f64)> {
        if self.solids.is_empty() {
            return vec![block(self.lo, self.hi)];
        }
        self.solids.iter().flat_map(|s| if is_convex(&s.poly) { vec![(s.poly.clone(), s.z0, s.z1)] } else { convex_parts(&s.poly).into_iter().map(|p| (p, s.z0, s.z1)).collect() }).collect()
    }
}
fn block(lo: V3, hi: V3) -> (Vec<P2>, f64, f64) {
    (vec![p2(lo[0], lo[1]), p2(hi[0], lo[1]), p2(hi[0], hi[1]), p2(lo[0], hi[1])], lo[2], hi[2])
}
#[derive(Clone, Debug)]
pub struct Hit {
    pub id: Id,
    pub kind: Kind,
    pub dist: f64,
    pub at: V3,
}
impl Scene {
    pub fn of(doc: &Doc) -> Scene {
        Scene(doc.elems.iter().filter(|e| solid_kind(e.kind) && !e.demolished).filter_map(|e| Body::of(doc, e)).collect())
    }
    /// What a ray meets, the nearest first; each thing once, where the ray enters it.
    pub fn ray(&self, from: V3, dir: V3, most: f64, wanted: &dyn Fn(Id, Kind) -> bool) -> Vec<Hit> {
        let l = dir.iter().map(|x| x * x).sum::<f64>().sqrt();
        if l < 1e-12 {
            return vec![];
        }
        let d = dir.map(|x| x / l);
        let mut out: Vec<Hit> = self
            .0
            .iter()
            .filter(|b| wanted(b.id, b.kind))
            .filter_map(|b| {
                // its box first
                let (mut t0, mut t1) = (0.0f64, most);
                for k in 0..3 {
                    if d[k].abs() < 1e-12 {
                        if from[k] < b.lo[k] - 1e-6 || from[k] > b.hi[k] + 1e-6 {
                            return None;
                        }
                    } else {
                        let (a, c) = ((b.lo[k] - 1e-6 - from[k]) / d[k], (b.hi[k] + 1e-6 - from[k]) / d[k]);
                        (t0, t1) = (t0.max(a.min(c)), t1.min(a.max(c)));
                    }
                }
                if t0 > t1 {
                    return None;
                }
                let t = b.faces.iter().filter_map(|f| meets(f, from, d)).filter(|t| *t <= most).min_by(|a, b| a.total_cmp(b))?;
                Some(Hit { id: b.id, kind: b.kind, dist: t, at: [0, 1, 2].map(|k| from[k] + d[k] * t) })
            })
            .collect();
        out.sort_by(|a, b| a.dist.total_cmp(&b.dist));
        out
    }
    /// Everything that reaches into these prisms by more than a hair.
    pub fn inside(&self, shape: &[(Vec<P2>, f64, f64)], hair: f64, wanted: &dyn Fn(Id, Kind) -> bool) -> Vec<Id> {
        let pts: Vec<P2> = shape.iter().flat_map(|s| s.0.iter().copied()).collect();
        if pts.is_empty() {
            return vec![];
        }
        let (lo, hi) = bounds(&pts);
        let (z0, z1) = shape.iter().fold((f64::MAX, f64::MIN), |z, s| (z.0.min(s.1), z.1.max(s.2)));
        self.0
            .iter()
            .filter(|b| wanted(b.id, b.kind) && b.lo[0] < hi.x && b.hi[0] > lo.x && b.lo[1] < hi.y && b.hi[1] > lo.y && b.lo[2] < z1 && b.hi[2] > z0)
            .filter(|b| b.blocks().iter().any(|x| shape.iter().any(|y| x.2 - hair > y.1 && y.2 - hair > x.1 && convex_overlap(&x.0, &y.0, hair))))
            .map(|b| b.id)
            .collect()
    }
    pub fn body(&self, id: Id) -> Option<&Body> {
        self.0.iter().find(|b| b.id == id)
    }
    /// What reaches into a thing that is there (what it is set in, or carries, does not count).
    pub fn hits_with(&self, doc: &Doc, id: Id, hair: f64) -> Vec<Id> {
        let Some(b) = self.body(id) else { return vec![] };
        let e = doc.get(id);
        let host = e.and_then(|e| e.host);
        self.inside(&b.blocks(), hair, &|i, _| i != id && Some(i) != host && doc.get(i).and_then(|x| x.host) != Some(id))
    }
    /// Things whose box is no farther than this from a point, the nearest first.
    pub fn near(&self, p: V3, far: f64) -> Vec<(Id, f64)> {
        let mut out: Vec<(Id, f64)> = self
            .0
            .iter()
            .map(|b| (b.id, (0..3).map(|k| (b.lo[k] - p[k]).max(p[k] - b.hi[k]).max(0.0).powi(2)).sum::<f64>().sqrt()))
            .filter(|x| x.1 <= far)
            .collect();
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out
    }
}
/// The prisms an element would fill, whether it is in the project or not.
pub fn blocks_of(doc: &Doc, e: &Element) -> Vec<(Vec<P2>, f64, f64)> {
    Body::of(doc, e).map(|b| b.blocks()).unwrap_or_default()
}
pub fn box_block(a: V3, b: V3) -> Vec<(Vec<P2>, f64, f64)> {
    vec![block([0, 1, 2].map(|k| a[k].min(b[k])), [0, 1, 2].map(|k| a[k].max(b[k])))]
}
/// How far along the ray a flat face is met.
fn meets(f: &Face, o: V3, d: V3) -> Option<f64> {
    if f.pts.len() < 3 {
        return None;
    }
    let n = f.normal();
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let along = dot(n, d);
    if along.abs() < 1e-9 {
        return None;
    }
    let p = f.pts[0];
    let t = dot(n, [p[0] - o[0], p[1] - o[1], p[2] - o[2]]) / along;
    if t < -1e-9 {
        return None;
    }
    let q = [0, 1, 2].map(|k| o[k] + d[k] * t);
    // looked at along the axis it faces most
    let a = (0..3).max_by(|a, b| n[*a].abs().total_cmp(&n[*b].abs()))?;
    let flat = |v: V3| p2(v[(a + 1) % 3], v[(a + 2) % 3]);
    let ring: Vec<P2> = f.pts.iter().map(|v| flat(*v)).collect();
    let q = flat(q);
    (pt_in_poly(q, &ring) || (0..ring.len()).any(|i| seg_dist(q, ring[i], ring[(i + 1) % ring.len()]) < 1e-6)).then_some(t.max(0.0))
}

/// A room with its outline.
pub struct Place {
    pub id: Id,
    pub poly: Vec<P2>,
}
/// The enclosed rooms of a level (the closed regions are found once for all of them).
pub fn places(doc: &Doc, level: Id) -> Vec<Place> {
    let faces = doc.level_faces(level);
    doc.elems
        .iter()
        .filter(|e| e.kind == Kind::Room && e.level == level)
        .filter_map(|e| {
            let p = *e.pts.first()?;
            let poly = if e.outline.len() >= 3 && pt_in_poly(p, &e.outline) { e.outline.clone() } else { faces.iter().filter(|f| pt_in_poly(p, f)).min_by(|a, b| poly_area(a).abs().total_cmp(&poly_area(b).abs()))?.clone() };
            Some(Place { id: e.id, poly })
        })
        .collect()
}
pub fn place_at(l: &[Place], p: P2) -> Option<Id> {
    l.iter().filter(|r| pt_in_poly(p, &r.poly)).min_by(|a, b| poly_area(&a.poly).abs().total_cmp(&poly_area(&b.poly).abs())).map(|r| r.id)
}
/// How two rooms touch: the length of wall between them (feet), the length left open
/// (room separation lines), and the doors through it.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Beside {
    pub wall: f64,
    pub open: f64,
    pub doors: Vec<Id>,
}
/// Which rooms of a level lie side by side, and the doors between them. The number 0 stands
/// for outside (or a part without a room).
pub fn beside(doc: &Doc, level: Id) -> BTreeMap<(Id, Id), Beside> {
    const STEP: f64 = 0.5;
    let rooms = places(doc, level);
    let mut out: BTreeMap<(Id, Id), Beside> = BTreeMap::new();
    let sides = |p: P2, n: P2, reach: f64| (place_at(&rooms, p + n * reach).unwrap_or(0), place_at(&rooms, p - n * reach).unwrap_or(0));
    let key = |(a, b): (Id, Id)| (a.min(b), a.max(b));
    for w in doc.elems.iter().filter(|e| e.level == level && e.pts.len() >= 2 && !e.demolished && matches!(e.kind, Kind::Wall | Kind::CurtainWall | Kind::RoomSep)) {
        let (a, b) = (w.pts[0], w.pts[1]);
        let len = a.dist(b);
        if len < 1e-6 {
            continue;
        }
        let n = (b - a).norm().perp();
        let parts = (len / STEP).ceil().max(1.0) as usize;
        let reach = if w.kind == Kind::RoomSep { 0.1 } else { w.w * 0.5 + 0.15 };
        for i in 0..parts {
            let s = sides(a.lerp(b, (i as f64 + 0.5) / parts as f64), n, reach);
            if s.0 != s.1 {
                let x = out.entry(key(s)).or_default();
                *(if w.kind == Kind::RoomSep { &mut x.open } else { &mut x.wall }) += len / parts as f64;
            }
        }
    }
    for d in doc.elems.iter().filter(|d| d.kind == Kind::Door && d.host.and_then(|h| doc.get(h)).map(|h| h.level == level).unwrap_or(false)) {
        let Some((c, _, n, half)) = doc.hosted_frame(d) else { continue };
        let s = sides(c, n, half + 0.3);
        if s.0 != s.1 {
            out.entry(key(s)).or_default().doors.push(d.id);
        }
    }
    out
}

/// The things an element is joined to: what it is set in, what it carries, and, for ducts,
/// pipes, trays and machines, the run it is part of.
pub struct Joined {
    pub host: Option<Id>,
    pub carries: Vec<Id>,
    /// kind of run, steps from this thing to the machine it is fed by, things fed through it
    pub runs: Vec<(Kind, Vec<Id>, Vec<Id>, usize)>,
}
pub fn joined(doc: &Doc, id: Id) -> Joined {
    let host = doc.get(id).and_then(|e| e.host);
    let carries = doc.elems.iter().filter(|e| e.host == Some(id) && !e.kind.is_anno()).map(|e| e.id).collect();
    let mut runs = vec![];
    for k in [Kind::Duct, Kind::Pipe, Kind::CableTray, Kind::Conduit] {
        for net in crate::reports::networks(doc, k) {
            if !net.runs.contains(&id) && !net.ends.contains(&id) {
                continue;
            }
            let mut near: HashMap<Id, Vec<Id>> = HashMap::new();
            for (a, b) in &net.links {
                near.entry(*a).or_default().push(*b);
                near.entry(*b).or_default().push(*a);
            }
            // outward from the machines: each thing is fed by the one it was reached from
            let mut fed: HashMap<Id, Id> = HashMap::new();
            let mut seen: HashSet<Id> = HashSet::new();
            let mut todo: VecDeque<Id> = net.ends.iter().copied().filter(|e| doc.get(*e).map(|e| matches!(e.kind, Kind::MechEquip | Kind::ElecEquip)).unwrap_or(false)).collect();
            if todo.is_empty() {
                todo.push_back(id);
            }
            seen.extend(&todo);
            while let Some(i) = todo.pop_front() {
                for n in near.get(&i).into_iter().flatten() {
                    if seen.insert(*n) {
                        fed.insert(*n, i);
                        todo.push_back(*n);
                    }
                }
            }
            let mut up = vec![];
            let mut at = id;
            while let Some(f) = fed.get(&at) {
                up.push(*f);
                at = *f;
            }
            let mut down: BTreeSet<Id> = BTreeSet::new();
            let mut more = vec![id];
            while let Some(i) = more.pop() {
                for (n, _) in fed.iter().filter(|x| *x.1 == i) {
                    if down.insert(*n) {
                        more.push(*n);
                    }
                }
            }
            runs.push((k, up, down.into_iter().collect(), net.runs.len() + net.ends.len()));
        }
    }
    Joined { host, carries, runs }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::mm;

    #[test]
    fn a_ray_meets_walls_in_their_order() {
        let d = Doc::sample();
        let s = Scene::of(&d);
        // through the whole house at table height, from the left
        let hits = s.ray([mm(-3000.0), mm(6500.0), mm(2500.0)], [1.0, 0.0, 0.0], mm(50_000.0), &|_, k| k == Kind::Wall);
        assert!(hits.len() >= 2, "{hits:?}");
        assert!(hits.windows(2).all(|w| w[0].dist < w[1].dist));
        // the face of the first wall: half its width before its middle line
        let w = d.get(hits[0].id).unwrap();
        assert!((hits[0].at[0] - (w.pts[0].x - w.w * 0.5)).abs() < 1e-6, "{:?} {:?}", hits[0], w.pts);
        // nothing outside, and nothing behind
        assert!(s.ray([mm(-3000.0), mm(6500.0), mm(2500.0)], [-1.0, 0.0, 0.0], 100.0, &|_, _| true).is_empty());
    }

    #[test]
    fn rooms_know_their_neighbours() {
        let d = Doc::sample();
        let l = d.levels[0].id;
        let by = |n: &str| d.elems.iter().find(|e| e.kind == Kind::Room && e.text == n).unwrap().id;
        let (living, kitchen, bed) = (by("Living Room"), by("Kitchen"), by("Bedroom"));
        let g = beside(&d, l);
        let of = |a: Id, b: Id| g.get(&(a.min(b), a.max(b))).cloned().unwrap_or_default();
        assert_eq!(of(living, kitchen).doors.len(), 1);
        assert_eq!(of(living, bed).doors.len(), 1);
        assert!(of(kitchen, bed).doors.is_empty() && of(kitchen, bed).wall > mm(4000.0), "{:?}", of(kitchen, bed));
        assert_eq!(of(0, living).doors.len(), 1);
        assert_eq!(place_at(&places(&d, l), d.get(living).unwrap().pts[0]), Some(living));
    }

    #[test]
    fn a_proposed_box_finds_what_is_in_its_way() {
        let d = Doc::sample();
        let s = Scene::of(&d);
        let w = d.elems.iter().find(|e| e.kind == Kind::Wall).unwrap();
        let m = w.pts[0].lerp(w.pts[1], 0.5);
        let b = box_block([m.x - 0.5, m.y - 0.5, 1.0], [m.x + 0.5, m.y + 0.5, 3.0]);
        assert!(s.inside(&b, 0.01, &|_, _| true).contains(&w.id));
        let far = box_block([500.0, 500.0, 0.0], [510.0, 510.0, 5.0]);
        assert!(s.inside(&far, 0.01, &|_, _| true).is_empty());
    }
}
