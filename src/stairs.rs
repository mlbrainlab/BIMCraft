//! Stairs that turn: flights along a path, with a landing or winding steps at every corner.

use crate::app::App;
use crate::geom::*;
use crate::model::*;
use crate::steps::{Got, Out};
use crate::units::*;

/// One place to set a foot: a tread, a landing or a winding step, and which step it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Tread {
    pub poly: Vec<P2>,
    /// how many risers are below it
    pub step: usize,
    pub landing: bool,
}
/// One straight flight: where it begins and ends along its middle, and the steps it spans.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub a: P2,
    pub b: P2,
    pub from: usize,
    pub to: usize,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub treads: Vec<Tread>,
    pub flights: Vec<Flight>,
    /// the way along its middle
    pub path: Vec<P2>,
    /// where a railing goes: each piece with how many steps up it begins and ends
    pub rails: Vec<(P2, P2, usize, usize)>,
    /// the post a narrow spiral winds about
    pub post: Option<(P2, f64)>,
}
impl Plan {
    pub fn length(&self) -> f64 {
        self.path.windows(2).map(|w| w[0].dist(w[1])).sum()
    }
}

/// The sharpest turn between two flights.
const TURN_MOST: f64 = 2.4;
/// How thick the steps of a turning stair are below a tread.
pub const UNDER: f64 = 250.0;

/// How a stair with a certain number of steps runs along a path. Flights before the last are as
/// long as they were drawn, to whole treads; the last one takes the steps that are left.
pub fn lay_out(pts: &[P2], n: usize, tread: f64, width: f64, winding: bool) -> Plan {
    let mut out = Plan::default();
    let mut way: Vec<P2> = vec![];
    for p in pts {
        if way.last().is_none_or(|q| q.dist(*p) > 1e-4) {
            way.push(*p);
        }
    }
    if way.len() < 2 || tread < 1e-4 {
        return out;
    }
    let (half, legs) = (width * 0.5, way.len() - 1);
    let dir: Vec<P2> = way.windows(2).map(|w| (w[1] - w[0]).norm()).collect();
    // how much of each corner belongs to the turn rather than to the flights beside it
    let turn: Vec<f64> = (0..legs - 1).map(|i| dir[i].cross(dir[i + 1]).atan2(dir[i].dot(dir[i + 1])).clamp(-TURN_MOST, TURN_MOST)).collect();
    let back: Vec<f64> = turn.iter().map(|t| half * (t.abs() * 0.5).tan()).collect();
    let fan: Vec<usize> = turn.iter().map(|t| if winding { (t.abs().to_degrees() / 30.0).round().max(1.0) as usize } else { 1 }).collect();
    // the treads of each flight; a flight with none lets two landings become one
    let all = n.saturating_sub(1);
    let mut left = all;
    let mut count = vec![0usize; legs];
    for i in 0..legs {
        if i == legs - 1 {
            count[i] = left;
            break;
        }
        let room = way[i].dist(way[i + 1]) - if i > 0 { back[i - 1] } else { 0.0 } - back[i];
        // (one tread and the corners still to come have to fit)
        let later: usize = fan[i..].iter().sum::<usize>() + 1;
        let want = (room / tread).round().max(if i == 0 { 1.0 } else { 0.0 }) as usize;
        count[i] = want.min(left.saturating_sub(later));
        left -= count[i];
        if winding || i == 0 || count[i] > 0 {
            left = left.saturating_sub(fan[i]);
        }
    }
    let mut at = way[0];
    let mut step = 0usize;
    out.path.push(at);
    let mut held: Option<usize> = None;
    for i in 0..legs {
        let (d, side) = (dir[i], dir[i].perp() * half);
        let from = step;
        let begin = at;
        for _ in 0..count[i] {
            let next = at + d * tread;
            step += 1;
            out.treads.push(Tread { poly: vec![at - side, next - side, next + side, at + side], step, landing: false });
            at = next;
        }
        if count[i] > 0 {
            out.flights.push(Flight { a: begin, b: at, from, to: step });
            out.rails.extend([(begin + side, at + side, from, step), (begin - side, at - side, from, step)]);
        }
        if i == legs - 1 {
            out.path.push(at);
            break;
        }
        // (a short piece between two corners keeps the length it was drawn with)
        let gap = if count[i] == 0 && i > 0 { (way[i].dist(way[i + 1]) - back[i - 1] - back[i]).max(0.0) } else { 0.0 };
        let near = at + d * gap;
        let corner = near + d * back[i];
        let e = dir[i + 1];
        let far = corner + e * back[i];
        let es = e.perp() * half;
        let lefts = turn[i] > 0.0;
        // the point both flights turn about, and the corner outside
        let (pivot, outer_a, outer_b) = if lefts { (near + side, near - side, far - es) } else { (near - side, near + side, far + es) };
        let outer = corner - (if lefts { side } else { side * -1.0 }) + d * back[i];
        let kite = if lefts { vec![pivot, outer_a, outer, outer_b] } else { vec![pivot, outer_b, outer, outer_a] };
        out.path.push(corner);
        let before = step;
        if winding {
            for k in 0..fan[i] {
                let ray = |t: f64| (outer_a - pivot).rot(turn[i] * t);
                let (a, b) = (ray(k as f64 / fan[i] as f64), ray((k + 1) as f64 / fan[i] as f64));
                let s = turn[i].signum();
                let wedge = clip_half(&clip_half(&kite, pivot, a.perp() * -s), pivot, b.perp() * s);
                step += 1;
                out.treads.push(Tread { poly: ccw(wedge), step, landing: false });
            }
            if gap > 1e-4 {
                let first = out.treads.len() - fan[i];
                // the short piece before the corner belongs to its first step
                let t = &mut out.treads[first];
                t.poly = hull(t.poly.iter().copied().chain([at - side, at + side, near + side, near - side]).collect());
            }
        } else if let (Some(t), 0) = (held, count[i]) {
            // two corners next to each other: one landing
            let more: Vec<P2> = out.treads[t].poly.iter().copied().chain(kite.iter().copied()).collect();
            out.treads[t].poly = hull(more);
        } else {
            step += 1;
            out.treads.push(Tread { poly: ccw(kite), step, landing: true });
        }
        held = (!winding).then_some(out.treads.len() - 1);
        // a railing goes round the outside of the corner
        let (low, high) = if winding { (before, step) } else { (step, step) };
        let mid = (low + high) / 2;
        if gap > 1e-4 {
            out.rails.extend([(at + side, near + side, low, low), (at - side, near - side, low, low)]);
        }
        out.rails.extend([(outer_a, outer, low, mid), (outer, outer_b, mid, high)]);
        at = far;
    }
    out
}
/// The narrowest inner end of a spiral's steps that stays open; under it there is a post.
const OPEN_FROM: f64 = 150.0;
/// A stair round a centre. The walking line is the middle of its steps; `way` points along the
/// first step and so tells which way round it goes.
pub fn round_stair(start: P2, centre: P2, way: P2, n: usize, tread: f64, width: f64) -> Plan {
    let mut out = Plan::default();
    let arm = start - centre;
    let r = arm.len();
    if r < 1e-4 || tread < 1e-4 || n < 2 {
        return out;
    }
    let turn = if arm.cross(way - start) < 0.0 { -1.0 } else { 1.0 };
    let each = tread / r * turn;
    let post = r - width * 0.5 < mm(OPEN_FROM);
    let inner = (r - width * 0.5).max(mm(50.0));
    let outer = r + width * 0.5;
    if post {
        out.post = Some((centre, inner));
    }
    let u = arm.norm();
    let at = |angle: f64, radius: f64| centre + u.rot(angle) * radius;
    // (arcs in pieces of at most 7.5 degrees)
    let bits = (each.abs().to_degrees() / 7.5).ceil().max(1.0) as usize;
    for k in 0..n - 1 {
        let a = |i: usize| each * (k as f64 + i as f64 / bits as f64);
        let mut poly: Vec<P2> = (0..=bits).map(|i| at(a(i), outer)).collect();
        poly.extend((0..=bits).rev().map(|i| at(a(i), inner)));
        out.treads.push(Tread { poly: ccw(poly), step: k + 1, landing: false });
        out.path.extend((0..bits).map(|i| at(a(i), r)));
    }
    let end = each * (n - 1) as f64;
    out.path.push(at(end, r));
    out.flights.push(Flight { a: at(0.0, r), b: at(end, r), from: 0, to: n - 1 });
    // a piece of railing for about every 15 degrees
    let hop = ((15.0 / each.abs().to_degrees()).round() as usize).max(1);
    let mut k = 0;
    while k < n - 1 {
        let next = (k + hop).min(n - 1);
        let (a, b) = (each * k as f64, each * next as f64);
        out.rails.push((at(a, outer), at(b, outer), k, next));
        if !post {
            out.rails.push((at(a, inner), at(b, inner), k, next));
        }
        k = next;
    }
    out
}
/// Is this stair curved?
pub fn is_round(e: &Element) -> bool {
    e.pts.len() == 3 && e.prop("Turns") == "Spiral"
}
/// The smallest outline without inward corners round some points.
fn hull(mut p: Vec<P2>) -> Vec<P2> {
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |l: &mut dyn Iterator<Item = &P2>| {
        let mut h: Vec<P2> = vec![];
        for q in l {
            while h.len() >= 2 && (h[h.len() - 1] - h[h.len() - 2]).cross(*q - h[h.len() - 1]) <= 1e-9 {
                h.pop();
            }
            h.push(*q);
        }
        h.pop();
        h
    };
    let mut a = half(&mut p.iter());
    a.extend(half(&mut p.iter().rev()));
    a
}

impl Doc {
    /// Where the steps of a stair are. One with two points is a straight flight.
    pub fn stair_plan(&self, e: &Element) -> Plan {
        let c = self.stair_calc(e);
        if is_round(e) {
            return round_stair(e.pts[0], e.pts[1], e.pts[2], c.n, c.tread, e.w);
        }
        lay_out(&e.pts, c.n, c.tread, e.w, e.prop("Turns") == "Winders")
    }
}

/// A stair drawn along a path: click its start, every corner and its end.
pub fn by_path(a: &mut App, g: &Got) -> Out {
    place(a, g.pts.clone(), g.view.level)
}
/// A stair that comes back beside itself, half of its steps each way.
pub fn u_shape(a: &mut App, g: &Got) -> Out {
    let (p, q) = (g.pts[0], g.pts[1]);
    if p.dist(q) < 0.1 {
        return Err("Click two points further apart.".into());
    }
    // (the number of steps is known once the stair stands between its levels)
    let ty = a.ty_of(Kind::Stair);
    let e = a.doc.make(Kind::Stair, g.view.level, ty.as_deref());
    let c = a.doc.stair_calc(&e);
    let d = (q - p).norm();
    let side = d.perp() * (e.w + a.num("Gap")) * if a.word("Turns to the") == "Left" { 1.0 } else { -1.0 };
    let up = (c.n.saturating_sub(2) / 2).max(1) as f64 * c.tread + e.w * 0.5;
    place(a, vec![p, p + d * up, p + d * up + side, p + side], g.view.level)
}
/// A stair round a centre, as tight as a spiral or as wide as a curve.
pub fn spiral(a: &mut App, g: &Got) -> Out {
    let (c, p) = (g.pts[0], g.pts[1]);
    let ty = a.ty_of(Kind::Stair);
    let e = a.doc.make(Kind::Stair, g.view.level, ty.as_deref());
    let least = e.w * 0.5 + mm(50.0);
    if c.dist(p) < least - 1e-6 {
        return Err(format!("Too tight: the middle of the steps has to be at least {} from the centre for this width.", fmt_len(least, a.doc.units)));
    }
    let left = a.word("Turns to the") == "Left";
    let way = (p - c).norm().perp() * if left { e.w } else { -e.w };
    let id = a.put(Kind::Stair, None, g.view.level, vec![p, c, p + way], |e| e.set_prop("Turns", "Spiral"));
    a.sel = vec![id];
    let e = a.doc.get(id).unwrap();
    let (k, u) = (a.doc.stair_calc(e), a.doc.units);
    let round = (k.run / c.dist(p)).to_degrees();
    // once round: is there room to walk under the steps above?
    let head = std::f64::consts::TAU * c.dist(p) / k.tread * k.riser - k.riser - mm(UNDER);
    let low = if round > 330.0 && head < mm(2000.0) { format!(" Only {} is left to walk under its own steps: start further from the centre for more.", fmt_len(head, u)) } else { String::new() };
    Ok(format!("Stair: {} risers of {}, {:.0}° round.{low}", k.n, fmt_len(k.riser, u), round))
}
fn place(a: &mut App, pts: Vec<P2>, level: Id) -> Out {
    for w in pts.windows(3) {
        let (d, e) = ((w[1] - w[0]).norm(), (w[2] - w[1]).norm());
        if d.cross(e).atan2(d.dot(e)).abs() > TURN_MOST {
            return Err("That corner is too sharp for a stair. For a stair that comes back beside itself, draw a short piece across, or use Stair: U-Shape.".into());
        }
    }
    let winding = a.word("Turns") == "Winders";
    let id = a.put(Kind::Stair, None, level, pts, |e| {
        if winding {
            e.set_prop("Turns", "Winders");
        }
    });
    a.sel = vec![id];
    let e = a.doc.get(id).unwrap();
    let (c, p, u) = (a.doc.stair_calc(e), a.doc.stair_plan(e), a.doc.units);
    let turns = p.treads.iter().filter(|t| t.landing).count();
    Ok(format!("Stair: {} risers of {}, {} flights{}.", c.n, fmt_len(c.riser, u), p.flights.len(), if turns > 0 { format!(", {} landing(s)", turns) } else { String::new() }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::convex_parts;

    /// Steps count up one by one, none lies on another, and each touches the one before.
    fn sound(p: &Plan, n: usize) {
        assert_eq!(p.treads.len(), n - 1, "{:?}", p.treads.iter().map(|t| t.step).collect::<Vec<_>>());
        for (i, t) in p.treads.iter().enumerate() {
            assert_eq!(t.step, i + 1);
            assert!(poly_area(&t.poly) > 1e-3, "step {} has no size: {:?}", i + 1, t.poly);
            for o in &p.treads[i + 1..] {
                for (a, b) in convex_parts(&t.poly).iter().flat_map(|a| convex_parts(&o.poly).into_iter().map(move |b| (a.clone(), b))) {
                    assert!(!convex_overlap(&a, &b, 1e-4), "{} lies on {}", t.step, o.step);
                }
            }
            if i > 0 {
                let q = &p.treads[i - 1].poly;
                let near = t.poly.iter().flat_map(|c| (0..q.len()).map(move |k| seg_dist(*c, q[k], q[(k + 1) % q.len()]))).fold(f64::MAX, f64::min);
                assert!(near < 1e-4, "{} is apart from the one before", t.step);
            }
        }
    }
    fn pts(l: &[(f64, f64)]) -> Vec<P2> {
        l.iter().map(|(x, y)| p2(*x, *y)).collect()
    }

    #[test]
    fn straight_stairs_stay_as_they_were() {
        let p = lay_out(&pts(&[(0.0, 0.0), (5.0, 0.0)]), 20, 1.0, 3.0, false);
        sound(&p, 20);
        assert!(p.flights.len() == 1 && (p.length() - 19.0).abs() < 1e-9);
    }
    #[test]
    fn round_stairs_go_either_way() {
        for (way, width, r) in [(1.0, 3.0, 8.0), (-1.0, 3.0, 8.0), (1.0, 3.0, 1.8)] {
            let p = round_stair(p2(r, 0.0), p2(0.0, 0.0), p2(r, way), 12, 0.9, width);
            assert_eq!(p.treads.len(), 11);
            // each step has the tread's length along the middle, and the whole one after another
            assert!((p.length() - 11.0 * 0.9).abs() < 0.03, "{}", p.length());
            assert!(p.path[1].y * way > 0.0 && p.post.is_some() == (r < 2.0));
            if r > 2.0 {
                sound(&p, 12);
            }
        }
    }
    #[test]
    fn turning_stairs_have_every_step_once() {
        for winding in [false, true] {
            for l in [
                pts(&[(0.0, 0.0), (9.0, 0.0), (9.0, 12.0)]),
                pts(&[(0.0, 0.0), (9.0, 0.0), (9.0, -12.0)]),
                pts(&[(0.0, 0.0), (9.0, 0.0), (9.0, 3.4), (0.0, 3.4)]),
                pts(&[(0.0, 0.0), (9.0, 0.0), (9.0, -3.4), (0.0, -3.4)]),
                pts(&[(0.0, 0.0), (7.0, 0.0), (7.0, 8.0), (0.0, 8.0)]),
                pts(&[(0.0, 0.0), (6.0, 0.0), (10.0, 4.0), (10.0, 14.0)]),
                // drawn far longer than the steps reach
                pts(&[(0.0, 0.0), (90.0, 0.0), (90.0, 50.0)]),
            ] {
                let p = lay_out(&l, 20, 11.0 / 12.0, 3.0, winding);
                sound(&p, 20);
                assert!(p.flights.iter().all(|f| f.to > f.from) && p.flights.last().unwrap().to == 19);
            }
        }
        // back beside itself: the two corners share one landing as wide as both flights
        let p = lay_out(&pts(&[(0.0, 0.0), (9.0, 0.0), (9.0, 3.4), (0.0, 3.4)]), 20, 1.0, 3.0, false);
        let l: Vec<&Tread> = p.treads.iter().filter(|t| t.landing).collect();
        assert!(l.len() == 1 && (poly_area(&l[0].poly) - 3.0 * 6.4).abs() < 1e-6, "{:?}", l);
    }
}
