//! Roofs that slope in from the sides of any outline. The sloping sides move inwards together as
//! the height grows and a gable side stands still; where two of them meet is a hip, a valley or
//! a ridge.

use crate::geom::*;
use crate::model::*;

/// One side's part of a roof: its corners, each with its height above the eaves.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// the side of the outline it rises from (its place in the element's points)
    pub side: usize,
    pub gable: bool,
    pub pts: Vec<(P2, f64)>,
}

const EPS: f64 = 1e-6;

/// A corner of the shrinking outline: the side that arrives in it and the one that leaves.
#[derive(Clone, Copy)]
struct Corner {
    l: usize,
    r: usize,
    p: P2,
    v: P2,
    /// nothing but a fold: both its sides lie on each other
    fold: bool,
    node: usize,
}

struct Shrink {
    /// direction, inward normal and speed of every side
    d: Vec<P2>,
    n: Vec<P2>,
    w: Vec<f64>,
    now: f64,
    nodes: Vec<(P2, f64)>,
    /// for every side the lines its part is bounded by, in order round it
    lines: Vec<Vec<(usize, usize)>>,
}
impl Shrink {
    fn node(&mut self, p: P2) -> usize {
        if let Some(i) = self.nodes.iter().position(|q| q.0.dist(p) < 1e-5 && (q.1 - self.now).abs() < 1e-5) {
            return i;
        }
        self.nodes.push((p, self.now));
        self.nodes.len() - 1
    }
    fn corner(&mut self, l: usize, r: usize, p: P2) -> Option<Corner> {
        let node = self.node(p);
        let (a, b) = (self.n[l], self.n[r]);
        let det = a.cross(b);
        if det.abs() < 1e-9 {
            if a.dot(b) < 0.0 {
                return Some(Corner { l, r, p, v: p2(0.0, 0.0), fold: true, node });
            }
            // two sides in one line: they have to go on together
            return ((self.w[l] - self.w[r]).abs() < 1e-9).then(|| Corner { l, r, p, v: a * self.w[l], fold: false, node });
        }
        let v = p2((self.w[l] * b.y - self.w[r] * a.y) / det, (a.x * self.w[r] - b.x * self.w[l]) / det);
        Some(Corner { l, r, p, v, fold: false, node })
    }
    /// The way a corner went becomes a line between the parts of its two sides.
    fn end(&mut self, c: &Corner, at: usize) {
        self.line(c.l, c.node, at);
        self.line(c.r, at, c.node);
    }
    fn line(&mut self, side: usize, a: usize, b: usize) {
        if a != b {
            self.lines[side].push((a, b));
        }
    }

    /// Takes sides without a length, folds and closed pieces out of one outline.
    fn tidy(&mut self, mut c: Vec<Corner>) -> Option<Vec<Corner>> {
        for _ in 0..10_000 {
            let k = c.len();
            if k <= 2 {
                let at: Vec<usize> = c.iter().map(|x| self.node(x.p)).collect();
                for i in 0..k {
                    self.end(&c[i], at[i]);
                    self.line(c[i].r, at[(i + 1) % k], at[i]);
                }
                return Some(vec![]);
            }
            let none = (0..k).find(|i| {
                let (a, b) = (&c[*i], &c[(i + 1) % k]);
                !a.fold && !b.fold && a.p.dist(b.p) < EPS && (b.v - a.v).dot(self.d[a.r]) < 1e-9
            });
            if let Some(i) = none {
                let j = (i + 1) % k;
                let at = self.node(c[i].p);
                let (a, b) = (c[i], c[j]);
                self.end(&a, at);
                self.end(&b, at);
                c[i] = self.corner(a.l, b.r, a.p)?;
                c.remove(j);
                continue;
            }
            let Some(i) = (0..k).find(|i| c[*i].fold) else { return Some(c) };
            let (h, j) = ((i + k - 1) % k, (i + 1) % k);
            let (a, t, b) = (c[h], c[i], c[j]);
            let (la, lb) = (a.p.dist(t.p), t.p.dist(b.p));
            let (na, nt, nb) = (self.node(a.p), self.node(t.p), self.node(b.p));
            self.end(&t, nt);
            if (la - lb).abs() < EPS {
                self.end(&a, na);
                self.end(&b, nb);
                self.line(t.l, nt, na);
                self.line(t.r, nb, nt);
                if k == 3 {
                    return Some(vec![]);
                }
                c[i] = self.corner(a.l, b.r, a.p)?;
                let mut gone = [h, j];
                gone.sort();
                c.remove(gone[1]);
                c.remove(gone[0]);
            } else if la < lb {
                self.end(&a, na);
                self.line(t.l, nt, na);
                self.line(t.r, na, nt);
                c[i] = self.corner(a.l, t.r, a.p)?;
                c.remove(h);
            } else {
                self.end(&b, nb);
                self.line(t.r, nb, nt);
                self.line(t.l, nt, nb);
                c[i] = self.corner(t.l, b.r, b.p)?;
                c.remove(j);
            }
        }
        None
    }
    /// When the next thing happens to an outline: a side runs out (None), or a corner reaches
    /// another side (which corner, and which corner that side begins at).
    fn next(&self, c: &[Corner]) -> Option<(f64, Option<(usize, usize)>)> {
        let k = c.len();
        let mut best: Option<(f64, Option<(usize, usize)>)> = None;
        for i in 0..k {
            let (a, b) = (&c[i], &c[(i + 1) % k]);
            let d = self.d[a.r];
            let (len, rate) = ((b.p - a.p).dot(d), (b.v - a.v).dot(d));
            if rate < -1e-12 {
                let t = (len / -rate).max(0.0);
                if best.is_none_or(|x| t < x.0) {
                    best = Some((t, None));
                }
            }
        }
        for (i, v) in c.iter().enumerate() {
            if self.d[v.l].cross(self.d[v.r]) > -1e-9 {
                continue;
            }
            for j in 0..k {
                if j == i || (j + 1) % k == i {
                    continue;
                }
                let (a, b) = (&c[j], &c[(j + 1) % k]);
                let e = a.r;
                let (s, ds) = ((v.p - a.p).dot(self.n[e]), v.v.dot(self.n[e]) - self.w[e]);
                if ds > -1e-12 || s < -EPS {
                    continue;
                }
                let t = (s / -ds).max(0.0);
                if best.is_some_and(|x| t > x.0 - 1e-9) {
                    continue;
                }
                let (x, p, q) = (v.p + v.v * t, a.p + a.v * t, b.p + b.v * t);
                if (x - p).dot(self.d[e]) > -EPS && (q - x).dot(self.d[e]) > -EPS {
                    best = Some((t, Some((i, j))));
                }
            }
        }
        best
    }
}

/// The parts of a roof over an outline: each side with how far it moves in for every foot of
/// height (0: a gable). Nothing when the sides never close it, or don't fit together.
pub fn shrink(outline: &[P2], speed: &[f64]) -> Option<Vec<Vec<(P2, f64)>>> {
    let m = outline.len();
    if m < 3 || speed.len() != m || poly_area(outline) <= 0.0 || (0..m).any(|i| outline[i].dist(outline[(i + 1) % m]) < 1e-4) {
        return None;
    }
    let d: Vec<P2> = (0..m).map(|i| (outline[(i + 1) % m] - outline[i]).norm()).collect();
    let mut s = Shrink { n: d.iter().map(|d| d.perp()).collect(), d, w: speed.to_vec(), now: 0.0, nodes: vec![], lines: vec![vec![]; m] };
    let first: Vec<Corner> = (0..m).map(|i| s.corner((i + m - 1) % m, i, outline[i])).collect::<Option<_>>()?;
    for i in 0..m {
        s.lines[i].push((first[i].node, first[(i + 1) % m].node));
    }
    let mut loops = vec![first];
    for _ in 0..20 * m + 100 {
        let mut kept = vec![];
        for c in std::mem::take(&mut loops) {
            let c = s.tidy(c)?;
            if !c.is_empty() {
                kept.push(c);
            }
        }
        loops = kept;
        if loops.is_empty() {
            break;
        }
        let (which, (dt, hit)) = loops.iter().enumerate().filter_map(|(i, c)| Some((i, s.next(c)?))).min_by(|a, b| a.1 .0.total_cmp(&b.1 .0))?;
        s.now += dt;
        for c in loops.iter_mut().flatten() {
            c.p = c.p + c.v * dt;
        }
        if let Some((i, j)) = hit {
            let c = loops.remove(which);
            let k = c.len();
            let (v, e) = (c[i], c[j].r);
            let at = s.node(v.p);
            s.end(&v, at);
            let mut one = vec![s.corner(e, v.r, v.p)?];
            let mut n = (i + 1) % k;
            while n != (j + 1) % k {
                one.push(c[n]);
                n = (n + 1) % k;
            }
            let mut two = vec![s.corner(v.l, e, v.p)?];
            while n != i {
                two.push(c[n]);
                n = (n + 1) % k;
            }
            loops.push(one);
            loops.push(two);
        }
    }
    if !loops.is_empty() {
        return None;
    }
    // the lines round each part, one after another
    let mut out = vec![];
    let mut sum = 0.0;
    for i in 0..m {
        let mut left = std::mem::take(&mut s.lines[i]);
        let first = left.remove(0);
        let (mut ring, mut at) = (vec![first.0], first.1);
        while at != ring[0] {
            ring.push(at);
            let k = left.iter().position(|l| l.0 == at)?;
            at = left.remove(k).1;
        }
        // (out along a line and back again is nothing)
        loop {
            let k = ring.len();
            if k < 3 {
                break;
            }
            let Some(x) = (0..k).find(|x| ring[*x] == ring[(x + 2) % k]) else { break };
            let mut gone = [(x + 1) % k, (x + 2) % k];
            gone.sort();
            ring.remove(gone[1]);
            ring.remove(gone[0]);
        }
        let part: Vec<(P2, f64)> = ring.iter().map(|n| s.nodes[*n]).collect();
        sum += poly_area(&part.iter().map(|p| p.0).collect::<Vec<_>>());
        out.push(part);
    }
    let all = poly_area(outline);
    ((sum - all).abs() < 1e-4 * all.max(1.0)).then_some(out)
}

/// The sides of a roof that stand up as gables, by their place in its points.
pub fn gables(e: &Element) -> Vec<usize> {
    e.prop("Gable Sides").split([',', ' ']).filter_map(|s| s.trim().parse::<usize>().ok()).filter(|n| *n >= 1 && *n <= e.pts.len()).map(|n| n - 1).collect()
}
/// The sides with a slope of their own, by their place in its points, and how steep they are.
pub fn own_slopes(e: &Element) -> Vec<(usize, f64)> {
    let one = |s: &str| {
        let (n, deg) = s.split_once('=')?;
        let (n, deg) = (n.trim().parse::<usize>().ok()?, deg.trim().trim_end_matches('°').parse::<f64>().ok()?);
        (n >= 1 && n <= e.pts.len() && deg > 0.5 && deg < 88.0).then_some((n - 1, deg.to_radians()))
    };
    e.prop(OWN).split([',', ' ']).filter_map(one).collect()
}
pub const OWN: &str = "Side Slopes";
/// Writes them down, as "2=45 4=20" (side and degrees).
pub fn set_own_slopes(e: &mut Element, list: &[(usize, f64)]) {
    let mut l = list.to_vec();
    l.sort_by_key(|x| x.0);
    let words: Vec<String> = l.iter().map(|(i, s)| format!("{}={}", i + 1, (s.to_degrees() * 100.0).round() / 100.0)).collect();
    e.set_prop(OWN, words.join(" "));
}
/// The slope of one side: its own, or the roof's.
pub fn slope_at(e: &Element, side: usize) -> f64 {
    own_slopes(e).iter().find(|x| x.0 == side).map(|x| x.1).unwrap_or(e.slope.abs())
}
/// The true size of the sloping faces, when some side has a slope of its own.
pub fn sloped_area(e: &Element) -> Option<f64> {
    if e.prop(OWN).is_empty() {
        return None;
    }
    let l = parts(e);
    (!l.is_empty()).then(|| l.iter().filter(|p| !p.gable).map(|p| poly_area(&p.pts.iter().map(|q| q.0).collect::<Vec<_>>()).abs() / slope_at(e, p.side).cos()).sum())
}
/// The parts of a roof whose sides slope; none for a flat one, or one that can't be closed.
pub fn parts(e: &Element) -> Vec<Part> {
    let m = e.pts.len();
    if m < 3 || e.slope.abs() < 1e-6 || e.slope >= 1.55 {
        return vec![];
    }
    let turned = poly_area(&e.pts) < 0.0;
    let up = gables(e);
    // the place of a side once the outline runs against the clock
    let side = |i: usize| if turned { (2 * m - 2 - i) % m } else { i };
    let own = own_slopes(e);
    let steep = |i: usize| own.iter().find(|x| x.0 == i).map(|x| x.1).unwrap_or(e.slope.abs());
    let speed: Vec<f64> = (0..m).map(|i| if up.contains(&side(i)) { 0.0 } else { 1.0 / steep(side(i)).tan() }).collect();
    let Some(list) = shrink(&ccw(e.pts.clone()), &speed) else { return vec![] };
    let down = e.slope.signum();
    list.into_iter().enumerate().filter(|(_, p)| p.len() >= 3).map(|(i, p)| Part { side: side(i), gable: speed[i] == 0.0, pts: p.into_iter().map(|(q, h)| (q, h * down)).collect() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::round_pts;

    fn whole(p: &[P2], gable: &[usize]) -> Vec<Vec<(P2, f64)>> {
        let speed: Vec<f64> = (0..p.len()).map(|i| if gable.contains(&i) { 0.0 } else { 1.0 }).collect();
        shrink(p, &speed).unwrap_or_else(|| panic!("{p:?} {gable:?} did not close"))
    }
    /// Every part is flat, rises from its side at 45 degrees, and nothing is left over.
    fn check(p: &[P2], gable: &[usize]) -> f64 {
        let parts = whole(p, gable);
        for (i, part) in parts.iter().enumerate() {
            let (a, n) = (p[i], (p[(i + 1) % p.len()] - p[i]).norm().perp());
            for (q, h) in part {
                let far = (*q - a).dot(n);
                assert!(if gable.contains(&i) { far.abs() < 1e-4 } else { (far - h).abs() < 1e-4 }, "side {i}: {q:?} at {h}, {far} from it");
            }
        }
        parts.iter().flatten().map(|x| x.1).fold(0.0, f64::max)
    }
    fn pts(l: &[(f64, f64)]) -> Vec<P2> {
        l.iter().map(|(x, y)| p2(*x, *y)).collect()
    }

    #[test]
    fn hips_gables_and_sheds() {
        let r = pts(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)]);
        assert!((check(&r, &[]) - 5.0).abs() < 1e-6);
        assert!((check(&r, &[1, 3]) - 5.0).abs() < 1e-6);
        assert!((check(&r, &[0, 2]) - 10.0).abs() < 1e-6);
        assert!((check(&r, &[3]) - 5.0).abs() < 1e-6);
        // one sloping side alone is a shed
        assert!((check(&r, &[1, 2, 3]) - 10.0).abs() < 1e-6);
        assert!(shrink(&r, &[0.0; 4]).is_none());
        check(&round_pts(p2(3.0, 4.0), 12.0, 24), &[]);
    }
    #[test]
    fn inward_corners_make_valleys() {
        let l = pts(&[(0.0, 0.0), (20.0, 0.0), (20.0, 8.0), (8.0, 8.0), (8.0, 20.0), (0.0, 20.0)]);
        assert!((check(&l, &[]) - 4.0).abs() < 1e-6);
        check(&l, &[1]);
        check(&l, &[1, 4]);
        let uneven = pts(&[(0.0, 0.0), (24.0, 0.0), (24.0, 6.0), (10.0, 6.0), (10.0, 21.0), (0.0, 21.0)]);
        assert!((check(&uneven, &[]) - 5.0).abs() < 1e-6);
        check(&uneven, &[1, 4]);
        let u = pts(&[(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (22.0, 20.0), (22.0, 8.0), (8.0, 8.0), (8.0, 20.0), (0.0, 20.0)]);
        check(&u, &[]);
        check(&u, &[2, 6]);
        let t = pts(&[(0.0, 0.0), (30.0, 0.0), (30.0, 8.0), (19.0, 8.0), (19.0, 20.0), (11.0, 20.0), (11.0, 8.0), (0.0, 8.0)]);
        check(&t, &[]);
        check(&t, &[1, 4, 7]);
        let plus = pts(&[(8.0, 0.0), (14.0, 0.0), (14.0, 8.0), (22.0, 8.0), (22.0, 14.0), (14.0, 14.0), (14.0, 22.0), (8.0, 22.0), (8.0, 14.0), (0.0, 14.0), (0.0, 8.0), (8.0, 8.0)]);
        check(&plus, &[]);
        check(&plus, &[0, 3, 6, 9]);
        let h = pts(&[(0.0, 0.0), (8.0, 0.0), (8.0, 9.0), (20.0, 9.0), (20.0, 0.0), (28.0, 0.0), (28.0, 24.0), (20.0, 24.0), (20.0, 15.0), (8.0, 15.0), (8.0, 24.0), (0.0, 24.0)]);
        check(&h, &[]);
    }
    #[test]
    fn crooked_outlines_close() {
        // a star-shaped outline with corners at chance distances, the same ones every time
        let mut seed = 7u64;
        let mut chance = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / (1u64 << 31) as f64
        };
        let mut bad = 0;
        for k in 0..400 {
            let n = 4 + k % 9;
            let p: Vec<P2> = (0..n).map(|i| p2(8.0 + 14.0 * chance(), 0.0).rot((i as f64 + 0.6 * chance()) * std::f64::consts::TAU / n as f64)).collect();
            if shrink(&p, &vec![1.0; n]).is_none() {
                bad += 1;
            } else {
                check(&p, &[]);
            }
        }
        assert_eq!(bad, 0);
    }
    #[test]
    fn every_side_can_have_its_own_slope() {
        // 45 degrees on three sides of 20 x 10, 26.565 (1 in 2) on the long one at the bottom:
        // the ridge lies twice as far from that side as from the other
        let mut d = Doc::new(crate::units::UnitSys::Metric);
        let level = d.levels[0].id;
        let mut e = d.make(Kind::Roof, level, None);
        e.pts = pts(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)]);
        e.slope = 45f64.to_radians();
        let half = 0.5f64.atan();
        set_own_slopes(&mut e, &[(0, half)]);
        assert_eq!(e.prop(OWN), "1=26.57");
        let l = parts(&e);
        let top = l.iter().flat_map(|p| &p.pts).fold((0.0, 0.0), |m: (f64, f64), p| if p.1 > m.1 { (p.0.y, p.1) } else { m });
        assert!((top.0 - 20.0 / 3.0).abs() < 2e-3 && (top.1 - 10.0 / 3.0).abs() < 2e-3, "{top:?}");
        for p in &l {
            let (a, n) = (e.pts[p.side], (e.pts[(p.side + 1) % 4] - e.pts[p.side]).norm().perp());
            assert!(p.pts.iter().all(|(q, h)| ((*q - a).dot(n) * slope_at(&e, p.side).tan() - h).abs() < 1e-3));
        }
        let by_hand: f64 = l.iter().map(|p| poly_area(&p.pts.iter().map(|q| q.0).collect::<Vec<_>>()) / slope_at(&e, p.side).cos()).sum();
        assert!((sloped_area(&e).unwrap() - by_hand).abs() < 1e-6 && by_hand < 200.0 / 45f64.to_radians().cos());
        // crooked outlines with chance slopes close as well
        let mut seed = 11u64;
        let mut chance = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / (1u64 << 31) as f64
        };
        let mut bad = vec![];
        for k in 0..400 {
            let n = 4 + k % 7;
            let p: Vec<P2> = (0..n).map(|i| p2(8.0 + 14.0 * chance(), 0.0).rot((i as f64 + 0.6 * chance()) * std::f64::consts::TAU / n as f64)).collect();
            let speed: Vec<f64> = (0..n).map(|_| 0.5 + 2.0 * chance()).collect();
            match shrink(&p, &speed) {
                None => bad.push(k),
                Some(l) => {
                    for (i, part) in l.iter().enumerate() {
                        let (a, n) = (p[i], (p[(i + 1) % n] - p[i]).norm().perp());
                        assert!(part.iter().all(|(q, h)| ((*q - a).dot(n) - h * speed[i]).abs() < 1e-4));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} did not close: {:?}", bad.len(), &bad[..bad.len().min(9)]);
    }
    #[test]
    fn sides_keep_their_places_in_a_turned_outline() {
        let mut d = Doc::new(crate::units::UnitSys::Metric);
        let level = d.levels[0].id;
        let mut e = d.make(Kind::Roof, level, None);
        e.pts = pts(&[(0.0, 0.0), (0.0, 10.0), (20.0, 10.0), (20.0, 0.0)]);
        e.set_prop("Gable Sides", "1");
        let l = parts(&e);
        let up: Vec<&Part> = l.iter().filter(|p| p.gable).collect();
        assert!(l.len() == 4 && up.len() == 1 && up[0].side == 0 && up[0].pts.iter().all(|p| p.0.x.abs() < 1e-6));
    }
}
