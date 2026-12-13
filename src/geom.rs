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
