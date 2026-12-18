//! Small 2D geometry toolkit. All lengths are in feet (the internal unit).
use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct P2 {
    pub x: f64,
    pub y: f64,
}
pub fn p2(x: f64, y: f64) -> P2 {
    P2 { x, y }
}
impl Add for P2 {
    type Output = P2;
    fn add(self, o: P2) -> P2 {
        p2(self.x + o.x, self.y + o.y)
    }
}
impl Sub for P2 {
    type Output = P2;
    fn sub(self, o: P2) -> P2 {
        p2(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f64> for P2 {
    type Output = P2;
    fn mul(self, s: f64) -> P2 {
        p2(self.x * s, self.y * s)
    }
}
impl P2 {
    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }
    pub fn norm(self) -> P2 {
        let l = self.len();
        if l < 1e-12 {
            p2(1.0, 0.0)
        } else {
            self * (1.0 / l)
        }
    }
    /// Rotated 90 degrees counter-clockwise.
    pub fn perp(self) -> P2 {
        p2(-self.y, self.x)
    }
    pub fn dot(self, o: P2) -> f64 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: P2) -> f64 {
        self.x * o.y - self.y * o.x
    }
    pub fn dist(self, o: P2) -> f64 {
        (self - o).len()
    }
    pub fn lerp(self, o: P2, t: f64) -> P2 {
        self + (o - self) * t
    }
    pub fn rot(self, a: f64) -> P2 {
        let (s, c) = a.sin_cos();
        p2(self.x * c - self.y * s, self.x * s + self.y * c)
    }
    pub fn angle(self) -> f64 {
        self.y.atan2(self.x)
    }
    pub fn rot_about(self, c: P2, a: f64) -> P2 {
        c + (self - c).rot(a)
    }
}

/// Closest point on segment a-b and its parameter (0..1).
pub fn seg_closest(p: P2, a: P2, b: P2) -> (P2, f64) {
    let d = b - a;
    let l2 = d.dot(d);
    if l2 < 1e-18 {
        return (a, 0.0);
    }
    let t = ((p - a).dot(d) / l2).clamp(0.0, 1.0);
    (a + d * t, t)
}
pub fn seg_dist(p: P2, a: P2, b: P2) -> f64 {
    seg_closest(p, a, b).0.dist(p)
}
/// The centre of the circle through three points (none when they lie in a line).
pub fn circle_centre(a: P2, m: P2, b: P2) -> Option<P2> {
    let (p, q) = (a.lerp(m, 0.5), m.lerp(b, 0.5));
    let o = line_isect(p, p + (m - a).perp(), q, q + (b - m).perp())?.0;
    (o.x.is_finite() && o.y.is_finite() && a.dist(o) < 1.0e7).then_some(o)
}
/// Points along the arc from `a` through `m` to `b` (both ends included): a piece for at
/// most every `step` of turn. Three points in a line give the straight line.
pub fn arc_through(a: P2, m: P2, b: P2, step: f64) -> Vec<P2> {
    let Some(o) = circle_centre(a, m, b) else { return vec![a, b] };
    let (r, a0) = (a.dist(o), (a - o).angle());
    let way = if (m - a).cross(b - m) > 0.0 { 1.0 } else { -1.0 };
    let sweep = (((b - o).angle() - a0) * way).rem_euclid(std::f64::consts::TAU);
    let n = ((sweep / step.max(1e-3)).ceil() as usize).clamp(2, 96);
    (0..=n).map(|i| if i == 0 { a } else if i == n { b } else { o + p2(r, 0.0).rot(a0 + way * sweep * i as f64 / n as f64) }).collect()
}
/// Intersection of infinite lines a-b and c-d: point and the two parameters.
pub fn line_isect(a: P2, b: P2, c: P2, d: P2) -> Option<(P2, f64, f64)> {
    let r = b - a;
    let s = d - c;
    let den = r.cross(s);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = (c - a).cross(s) / den;
    let u = (c - a).cross(r) / den;
    Some((a + r * t, t, u))
}
pub fn poly_area(p: &[P2]) -> f64 {
    let n = p.len();
    let mut a = 0.0;
    for i in 0..n {
        a += p[i].cross(p[(i + 1) % n]);
    }
    a * 0.5
}
pub fn poly_perimeter(p: &[P2]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i].dist(p[(i + 1) % n])).sum()
}
pub fn poly_centroid(p: &[P2]) -> P2 {
    let a = poly_area(p);
    if a.abs() < 1e-9 || p.len() < 3 {
        let n = p.len().max(1) as f64;
        return p.iter().fold(p2(0.0, 0.0), |s, q| s + *q) * (1.0 / n);
    }
    let n = p.len();
    let (mut cx, mut cy) = (0.0, 0.0);
    for i in 0..n {
        let (q, r) = (p[i], p[(i + 1) % n]);
        let c = q.cross(r);
        cx += (q.x + r.x) * c;
        cy += (q.y + r.y) * c;
    }
    p2(cx / (6.0 * a), cy / (6.0 * a))
}
pub fn pt_in_poly(q: P2, p: &[P2]) -> bool {
    let n = p.len();
    let mut inside = false;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        if (p[i].y > q.y) != (p[j].y > q.y) && q.x < (p[j].x - p[i].x) * (q.y - p[i].y) / (p[j].y - p[i].y) + p[i].x {
            inside = !inside;
        }
        j = i;
    }
    inside
}
pub fn is_convex(p: &[P2]) -> bool {
    let n = p.len();
    if n < 3 {
        return false;
    }
    let mut sign = 0.0;
    for i in 0..n {
        let c = (p[(i + 1) % n] - p[i]).cross(p[(i + 2) % n] - p[(i + 1) % n]);
        if c.abs() > 1e-9 {
            if sign == 0.0 {
                sign = c.signum();
            } else if c.signum() != sign {
                return false;
            }
        }
    }
    true
}
/// Makes the polygon counter-clockwise.
pub fn ccw(mut p: Vec<P2>) -> Vec<P2> {
    if poly_area(&p) < 0.0 {
        p.reverse();
    }
    p
}
/// Keeps the part of a convex polygon where (q - o).dot(n) <= 0.
pub fn clip_half(p: &[P2], o: P2, n: P2) -> Vec<P2> {
    let mut out = Vec::new();
    let m = p.len();
    for i in 0..m {
        let (a, b) = (p[i], p[(i + 1) % m]);
        let (da, db) = ((a - o).dot(n), (b - o).dot(n));
        if da <= 0.0 {
            out.push(a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            out.push(a.lerp(b, da / (da - db)));
        }
    }
    out
}
/// Ear-clipping triangulation; returns index triples.
pub fn triangulate(p: &[P2]) -> Vec<[usize; 3]> {
    let n = p.len();
    let mut out = Vec::new();
    if n < 3 {
        return out;
    }
    let mut idx: Vec<usize> = (0..n).collect();
    if poly_area(p) < 0.0 {
        idx.reverse();
    }
    let mut guard = 0;
    while idx.len() > 3 && guard < 10000 {
        guard += 1;
        let m = idx.len();
        let mut cut = false;
        for i in 0..m {
            let (a, b, c) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            if (p[b] - p[a]).cross(p[c] - p[b]) <= 1e-12 {
                continue;
            }
            let tri = [p[a], p[b], p[c]];
            if idx.iter().any(|&k| k != a && k != b && k != c && pt_in_poly(p[k], &tri)) {
                continue;
            }
            out.push([a, b, c]);
            idx.remove(i);
            cut = true;
            break;
        }
        if !cut {
            break;
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}
pub fn rect_pts(c: P2, w: f64, d: f64, rot: f64) -> Vec<P2> {
    [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].iter().map(|(x, y)| c + p2(x * w, y * d).rot(rot)).collect()
}
/// Separating-axis overlap test for convex polygons.
pub fn convex_overlap(a: &[P2], b: &[P2], tol: f64) -> bool {
    for poly in [a, b] {
        let n = poly.len();
        for i in 0..n {
            let ax = (poly[(i + 1) % n] - poly[i]).perp().norm();
            let pr = |q: &[P2]| q.iter().fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v.dot(ax)), hi.max(v.dot(ax))));
            let (a0, a1) = pr(a);
            let (b0, b1) = pr(b);
            if a1 - tol <= b0 || b1 - tol <= a0 {
                return false;
            }
        }
    }
    true
}

/// The regions a set of lines closes in, each anticlockwise. Every line has a half width: the
/// edges of a region are moved inwards by it (a wall is as thick as twice that; 0 for a bare line).
pub fn enclosed(segs: &[(P2, P2, f64)]) -> Vec<Vec<P2>> {
    enclosed_within(segs, None)
}

/// The same; `reach` says how far each line may be drawn out beyond its two ends to meet
/// another (without it: to the far side of the other line's thickness).
pub fn enclosed_within(segs: &[(P2, P2, f64)], reach: Option<&[[f64; 2]]>) -> Vec<Vec<P2>> {
    use std::collections::{HashMap, HashSet};
    let n = segs.len();
    let mut cuts: Vec<Vec<P2>> = segs.iter().map(|s| vec![s.0, s.1]).collect();
    for i in 0..n {
        for j in i + 1..n {
            let (a, b, hi) = segs[i];
            let (c, d, hj) = segs[j];
            if let Some((x, t, u)) = line_isect(a, b, c, d) {
                let (ri, rj) = reach.map(|r| (r[i], r[j])).unwrap_or(([hj + 0.1; 2], [hi + 0.1; 2]));
                let (li, lj) = (a.dist(b), c.dist(d));
                if t >= -ri[0] / li && t <= 1.0 + ri[1] / li && u >= -rj[0] / lj && u <= 1.0 + rj[1] / lj {
                    cuts[i].push(x);
                    cuts[j].push(x);
                }
            }
        }
    }
    if reach.is_some() {
        // lines that lie on each other are cut at each other's ends
        for i in 0..n {
            for j in 0..n {
                for p in [segs[j].0, segs[j].1] {
                    if i != j && seg_dist(p, segs[i].0, segs[i].1) < 1e-3 {
                        cuts[i].push(p);
                    }
                }
            }
        }
    }
    let mut nodes: Vec<P2> = vec![];
    let mut index: HashMap<(i64, i64), usize> = HashMap::new();
    let mut adj: Vec<Vec<(usize, f64)>> = vec![];
    let mut node = |p: P2, nodes: &mut Vec<P2>, adj: &mut Vec<Vec<(usize, f64)>>| -> usize {
        let key = ((p.x * 500.0).round() as i64, (p.y * 500.0).round() as i64);
        *index.entry(key).or_insert_with(|| {
            nodes.push(p);
            adj.push(vec![]);
            nodes.len() - 1
        })
    };
    for (i, c) in cuts.iter_mut().enumerate() {
        let (a, b, hw) = segs[i];
        let dir = (b - a).norm();
        c.sort_by(|p, q| (*p - a).dot(dir).partial_cmp(&(*q - a).dot(dir)).unwrap());
        let ids: Vec<usize> = c.iter().map(|p| node(*p, &mut nodes, &mut adj)).collect();
        for w in ids.windows(2) {
            if w[0] != w[1] && !adj[w[0]].iter().any(|x| x.0 == w[1]) {
                adj[w[0]].push((w[1], hw));
                adj[w[1]].push((w[0], hw));
            }
        }
    }
    // drop dangling ends
    loop {
        let Some(k) = (0..adj.len()).find(|&k| adj[k].len() == 1) else { break };
        let o = adj[k][0].0;
        adj[k].clear();
        adj[o].retain(|x| x.0 != k);
    }
    for k in 0..adj.len() {
        let c = nodes[k];
        adj[k].sort_by(|a, b| (nodes[a.0] - c).angle().partial_cmp(&(nodes[b.0] - c).angle()).unwrap());
    }
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    let mut faces = vec![];
    for u0 in 0..adj.len() {
        for k in 0..adj[u0].len() {
            let v0 = adj[u0][k].0;
            if seen.contains(&(u0, v0)) {
                continue;
            }
            let (mut u, mut v) = (u0, v0);
            let mut pts = vec![];
            let mut hws = vec![];
            let mut guard = 0;
            loop {
                seen.insert((u, v));
                pts.push(nodes[u]);
                hws.push(adj[u].iter().find(|x| x.0 == v).map(|x| x.1).unwrap_or(0.0));
                let Some(idx) = adj[v].iter().position(|x| x.0 == u) else { break };
                let nx = adj[v][(idx + adj[v].len() - 1) % adj[v].len()].0;
                u = v;
                v = nx;
                guard += 1;
                if (u == u0 && v == v0) || guard > 5000 {
                    break;
                }
            }
            if pts.len() >= 3 && poly_area(&pts) > 1e-4 {
                // move every edge inwards by half its wall's thickness
                let m = pts.len();
                let lines: Vec<(P2, P2)> = (0..m)
                    .map(|i| {
                        let d = (pts[(i + 1) % m] - pts[i]).norm();
                        let o = d.perp() * hws[i];
                        (pts[i] + o, pts[(i + 1) % m] + o)
                    })
                    .collect();
                let inset: Vec<P2> = (0..m)
                    .map(|i| {
                        let (a, b) = lines[(i + m - 1) % m];
                        let (c, d) = lines[i];
                        line_isect(a, b, c, d).map(|x| x.0).unwrap_or(c)
                    })
                    .collect();
                if poly_area(&inset) > 1e-4 {
                    faces.push(inset);
                } else {
                    faces.push(pts);
                }
            }
        }
    }
    faces
}
