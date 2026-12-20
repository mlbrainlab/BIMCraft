//! Dimensions that follow what they measure: each measured point remembers the wall, grid line,
//! door, column or level it was taken from, and goes along when that changes.
use crate::geom::*;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// The place on a thing that a measured point belongs to.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Hold {
    /// The line of a wall, beam or grid line, or one side of an outline (which one), and beside
    /// it by how many half thicknesses: 0 its middle, -1 and 1 the faces of a wall.
    Line(u32, i8),
    /// One end of such a line: its start, or (true) its end.
    End(u32, bool),
    Middle(u32),
    /// Across its wall through a door or window: -1 and 1 at its edges, 0 at its middle.
    Opening(i8),
    /// The point something stands on.
    Centre,
    /// The height of a level.
    Level,
    /// One of the circles of a round thing (see `tie.rs`).
    Round(u32),
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Link {
    /// which measured point of the dimension
    pub at: u8,
    pub id: Id,
    pub on: Hold,
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Links {
    /// The dimension these belong to. A copy of it has another number, and finds its own.
    pub of: Id,
    pub to: Vec<Link>,
}

/// How near a point has to lie to something to belong to it (feet; a thirtieth of a millimetre).
const NEAR: f64 = 1e-4;

/// How many of a dimension's points are measured (the one after them places its line).
fn measured_points(k: Kind) -> usize {
    match k {
        Kind::Dim => 2,
        Kind::AngDim => 3,
        _ => 0,
    }
}
/// The lines of an element that can be measured to, each with half the thickness around it.
fn lines_of(e: &Element) -> Vec<(u32, P2, P2, f64)> {
    let half = if e.kind == Kind::Wall { e.w * 0.5 } else { 0.0 };
    match e.kind.geo() {
        Geo::Line if e.pts.len() >= 2 => vec![(0, e.pts[0], e.pts[1], half)],
        Geo::Poly => (0..e.pts.len()).map(|i| (i as u32, e.pts[i], e.pts[(i + 1) % e.pts.len()], 0.0)).collect(),
        _ => vec![],
    }
}
fn apart(a: (P2, P2), b: (P2, P2)) -> bool {
    (a.1 - a.0).norm().cross((b.1 - b.0).norm()).abs() > 0.02
}

impl Doc {
    /// The faces of the walls and the edges and middles of the doors and windows of a plan, as
    /// lines a dimension can be taken from.
    pub fn measure_lines(&self, v: &View) -> Vec<(P2, P2)> {
        let mut out = vec![];
        if !v.kind.is_plan() {
            return out;
        }
        let mut walls: HashMap<Id, &Element> = HashMap::new();
        for e in self.elems.iter().filter(|e| e.kind == Kind::Wall && e.level == v.level && e.pts.len() >= 2) {
            walls.insert(e.id, e);
            let n = (e.pts[1] - e.pts[0]).norm();
            let (long, side) = (n * (e.w * 0.5), n.perp() * (e.w * 0.5));
            out.push((e.pts[0] - long + side, e.pts[1] + long + side));
            out.push((e.pts[0] - long - side, e.pts[1] + long - side));
        }
        for e in self.elems.iter().filter(|e| e.kind.geo() == Geo::Hosted) {
            let Some(w) = e.host.and_then(|h| walls.get(&h)) else { continue };
            for k in [-1, 0, 1] {
                out.extend(opening_line(w, e, k));
            }
        }
        out
    }

    /// What a point of a drawing lies on, at most two lines that cross there.
    fn holds_at(&self, v: &View, p: P2) -> Vec<(Id, Hold)> {
        if matches!(v.kind, ViewKind::Elevation | ViewKind::Section) {
            return self.levels.iter().find(|l| (l.elev - p.y).abs() < NEAR).map(|l| (l.id, Hold::Level)).into_iter().collect();
        }
        if !v.kind.is_plan() {
            return vec![];
        }
        // (line, whose, how, and whether the point is at its end or middle)
        let mut on: Vec<((P2, P2), Id, Hold, Option<Hold>)> = vec![];
        let mut walls: HashMap<Id, &Element> = HashMap::new();
        for e in self.elems.iter().filter(|e| !e.linked && !e.kind.is_anno() && e.level == v.level && e.kind.geo() != Geo::Hosted) {
            if e.kind == Kind::Wall && e.pts.len() >= 2 {
                walls.insert(e.id, e);
            }
            if e.kind.geo() == Geo::Point && !matches!(e.kind, Kind::Room | Kind::Space) && e.pts.first().is_some_and(|q| q.dist(p) < NEAR) {
                return vec![(e.id, Hold::Centre)];
            }
            for (seg, a, b, half) in lines_of(e) {
                let len = a.dist(b);
                if len < 1e-6 {
                    continue;
                }
                let d = (b - a).norm();
                let (along, across) = ((p - a).dot(d), (p - a).dot(d.perp()));
                // (past its end by half its thickness: the outer corner of two walls)
                if along < -half - NEAR || along > len + half + NEAR {
                    continue;
                }
                for side in if half > 0.0 { &[0i8, -1, 1][..] } else { &[0i8][..] } {
                    let off = half * *side as f64;
                    if (across - off).abs() < NEAR {
                        let exact = if *side != 0 {
                            None
                        } else if along.abs() < NEAR || (along - len).abs() < NEAR {
                            Some(Hold::End(seg, along > len * 0.5))
                        } else if (along - len * 0.5).abs() < NEAR {
                            Some(Hold::Middle(seg))
                        } else {
                            None
                        };
                        let n = d.perp() * off;
                        on.push(((a + n, b + n), e.id, Hold::Line(seg, *side), exact));
                    }
                }
            }
        }
        // the edge or middle of a door or window, with the line of its wall
        for e in self.elems.iter().filter(|e| e.kind.geo() == Geo::Hosted && !e.linked) {
            let Some(w) = e.host.and_then(|h| walls.get(&h)) else { continue };
            for k in [-1i8, 1, 0] {
                let Some((a, b)) = opening_line(w, e, k) else { continue };
                if seg_dist(p, a, b) < NEAR {
                    let mut out = vec![(e.id, Hold::Opening(k))];
                    out.extend(on.iter().find(|o| o.1 == w.id).map(|o| (o.1, o.2)));
                    return out;
                }
            }
        }
        // (walls come before other things)
        on.sort_by_key(|o| !walls.contains_key(&o.1));
        let grids: Vec<((P2, P2), Id)> = self.grids.iter().filter(|g| g.mid.is_none() && seg_dist(p, g.a, g.b) < NEAR).map(|g| ((g.a, g.b), g.id)).collect();
        if let Some(first) = on.first() {
            if let Some(second) = on.iter().find(|o| o.1 != first.1 && apart(o.0, first.0)).or_else(|| on.iter().find(|o| apart(o.0, first.0))) {
                return vec![(first.1, first.2), (second.1, second.2)];
            }
            if let Some(o @ (_, id, _, Some(end @ Hold::End(..)))) = on.iter().find(|o| matches!(o.3, Some(Hold::End(..)))) {
                let _ = o;
                return vec![(*id, *end)];
            }
            if let Some(g) = grids.iter().find(|g| apart(g.0, first.0)) {
                return vec![(first.1, first.2), (g.1, Hold::Line(0, 0))];
            }
            return vec![(first.1, first.3.unwrap_or(first.2))];
        }
        let Some(first) = grids.first() else { return vec![] };
        let second = grids.iter().find(|g| apart(g.0, first.0));
        std::iter::once(first).chain(second).map(|g| (g.1, Hold::Line(0, 0))).collect()
    }

    /// Where a measured point belongs now; nothing when none of what it held on to is left.
    fn held_point(&self, old: P2, holds: &[(Id, Hold)], get: &dyn Fn(Id) -> Option<usize>) -> Option<P2> {
        let mut lines: Vec<(P2, P2)> = vec![];
        for (id, on) in holds {
            let seg = |n: u32| -> Option<(P2, P2, f64)> {
                match get(*id).map(|i| &self.elems[i]) {
                    Some(e) => lines_of(e).into_iter().find(|l| l.0 == n).map(|l| (l.1, l.2, l.3)),
                    None => self.grids.iter().find(|g| g.id == *id).map(|g| (g.a, g.b, 0.0)),
                }
            };
            match *on {
                Hold::Line(n, side) => {
                    if let Some((a, b, half)) = seg(n).filter(|s| s.0.dist(s.1) > 1e-6) {
                        let off = (b - a).norm().perp() * (half * side as f64);
                        lines.push((a + off, b + off));
                    }
                }
                Hold::End(n, last) => {
                    if let Some((a, b, _)) = seg(n) {
                        return Some(if last { b } else { a });
                    }
                }
                Hold::Middle(n) => {
                    if let Some((a, b, _)) = seg(n) {
                        return Some(a.lerp(b, 0.5));
                    }
                }
                Hold::Opening(k) => {
                    let e = get(*id).map(|i| &self.elems[i]);
                    let line = e.and_then(|e| e.host.and_then(|h| get(h).map(|i| &self.elems[i]).or_else(|| self.get(h))).and_then(|w| opening_line(w, e, k)));
                    lines.extend(line);
                }
                Hold::Centre => {
                    if let Some(p) = get(*id).and_then(|i| self.elems[i].pts.first()) {
                        return Some(*p);
                    }
                }
                Hold::Level => {
                    if let Some(l) = self.level(*id) {
                        return Some(p2(old.x, l.elev));
                    }
                }
                Hold::Round(_) => {}
            }
        }
        let first = *lines.first()?;
        if let Some(second) = lines.get(1).filter(|l| apart(**l, first)) {
            if let Some((x, _, _)) = line_isect(first.0, first.1, second.0, second.1) {
                return Some(x);
            }
        }
        // the point of the line nearest to where it was
        let d = (first.1 - first.0).norm();
        Some(first.0 + d * (old - first.0).dot(d))
    }

    /// Brings every dimension back to what it measures. A dimension that does not know yet (a new
    /// one, a copy, one from an older project) looks at what its points lie on; one that has
    /// lost something it measured goes, as in the original. Tells whether anything changed, and
    /// how many went.
    pub fn follow_dims(&mut self) -> (bool, usize) {
        let (round, lost) = self.follow_rounds();
        if !lost.is_empty() {
            self.remove(&lost);
        }
        let (any, gone) = self.follow_straight();
        (any || round || !lost.is_empty(), gone + lost.len())
    }
    fn follow_straight(&mut self) -> (bool, usize) {
        let dims: Vec<usize> = (0..self.elems.len()).filter(|i| {
            let e = &self.elems[*i];
            // (dimensions read from the original's files keep their places)
            measured_points(e.kind) > 0 && !e.linked && e.file_id == 0 && e.pts.len() > measured_points(e.kind)
        }).collect();
        if dims.is_empty() {
            return (false, 0);
        }
        // where the things they hold on to are
        let mut need: HashSet<Id> = dims.iter().filter_map(|i| self.elems[*i].links.as_ref()).flat_map(|l| l.to.iter().map(|t| t.id)).collect();
        let hosts: Vec<Id> = self.elems.iter().filter(|e| need.contains(&e.id)).filter_map(|e| e.host).collect();
        need.extend(hosts);
        let place: HashMap<Id, usize> = self.elems.iter().enumerate().filter(|(_, e)| need.contains(&e.id)).map(|(i, e)| (e.id, i)).collect();
        let get = |id: Id| place.get(&id).copied();
        let mut changes: Vec<(usize, Element)> = vec![];
        let mut gone: Vec<Id> = vec![];
        for i in dims {
            let e = &self.elems[i];
            let n = measured_points(e.kind);
            let view = e.view.and_then(|v| self.view(v));
            let find = |at: usize, p: P2| -> Vec<Link> { view.map(|v| self.holds_at(v, p)).unwrap_or_default().into_iter().map(|(id, on)| Link { at: at as u8, id, on }).collect() };
            let mut new = e.clone();
            let known = e.links.as_ref().filter(|l| l.of == e.id);
            let mut links: Vec<Link> = match known {
                Some(l) => l.to.clone(),
                None => (0..n).flat_map(|k| find(k, e.pts[k])).collect(),
            };
            let mut lost = false;
            if known.is_some() {
                for k in 0..n {
                    let mine: Vec<(Id, Hold)> = links.iter().filter(|l| l.at as usize == k).map(|l| (l.id, l.on)).collect();
                    if mine.is_empty() {
                        continue;
                    }
                    let there = |id: &Id| place.contains_key(id) || self.grids.iter().any(|g| g.id == *id) || self.level(*id).is_some();
                    if mine.iter().any(|m| !there(&m.0)) {
                        // one that was split, joined or made anew may still be there under another number
                        let again = find(k, e.pts[k]);
                        links.retain(|l| l.at as usize != k || there(&l.id));
                        if !links.iter().any(|l| l.at as usize == k) {
                            if again.is_empty() {
                                lost = true;
                            }
                            links.extend(again);
                        }
                        continue;
                    }
                    if let Some(p) = self.held_point(e.pts[k], &mine, &get) {
                        if p.dist(e.pts[k]) > 1e-9 {
                            new.pts[k] = p;
                        }
                    }
                }
            }
            if lost {
                gone.push(e.id);
                continue;
            }
            // the line of the dimension keeps its place beside what it measures
            let by = |k: usize| new.pts[k] - e.pts[k];
            let step = if n == 3 || by(0).dist(by(1)) < 1e-9 {
                by(0)
            } else {
                let d = if e.flip { dim_axis(e).0 } else { (e.pts[1] - e.pts[0]).norm() };
                d * ((by(0) + by(1)) * 0.5).dot(d)
            };
            new.pts[n] = new.pts[n] + step;
            new.links = Some(Box::new(Links { of: e.id, to: links }));
            if new != *e {
                changes.push((i, new));
            }
        }
        let any = !changes.is_empty() || !gone.is_empty();
        for (i, e) in changes {
            self.elems[i] = e;
        }
        if !gone.is_empty() {
            self.remove(&gone);
        }
        (any, gone.len())
    }

    /// How many of an element's points move along when these elements are moved: all of them,
    /// except for a dimension whose measured points belong to something that stays.
    pub fn free_from(&self, e: &Element, moving: &HashSet<Id>) -> usize {
        let Some(l) = e.links.as_ref().filter(|l| l.of == e.id) else { return 0 };
        let goes = |id: Id| moving.contains(&id) || self.get(id).and_then(|x| x.host).is_some_and(|h| moving.contains(&h));
        if l.to.iter().all(|t| goes(t.id)) { 0 } else if e.kind == Kind::RadDim { 2 } else { measured_points(e.kind) }
    }
    /// After one measured point of a dimension was dragged: it belongs to what it lies on now.
    pub fn take_hold(&mut self, id: Id, at: usize) {
        if let Some(e) = self.get_mut(id).filter(|e| e.kind == Kind::RadDim && at < 2) {
            e.links = None;
            return;
        }
        let Some(e) = self.get(id).filter(|e| at < measured_points(e.kind) && at < e.pts.len()) else { return };
        let found = e.view.and_then(|v| self.view(v)).map(|v| self.holds_at(v, e.pts[at])).unwrap_or_default();
        if let Some(l) = self.get_mut(id).and_then(|e| e.links.as_mut()) {
            l.to.retain(|t| t.at as usize != at);
            l.to.extend(found.into_iter().map(|(id, on)| Link { at: at as u8, id, on }));
        }
    }
}

/// The line across a wall through an edge or the middle of its door or window.
fn opening_line(w: &Element, e: &Element, k: i8) -> Option<(P2, P2)> {
    if w.pts.len() < 2 {
        return None;
    }
    let d = (w.pts[1] - w.pts[0]).norm();
    let c = w.pts[0] + d * (e.pts.first()?.x + e.w * 0.5 * k as f64);
    let n = d.perp() * (w.w * 0.5).max(0.01);
    Some((c - n, c + n))
}

/// What the field for a dimension's value remembers.
#[derive(Default)]
pub struct DimEdit {
    pub id: Id,
    pub text: String,
    /// the value the words stand for; another one means they are out of date
    pub shown: f64,
    /// the first end moves rather than the second
    pub first: bool,
    /// the window was just opened: typing goes into its field at once
    pub focus: bool,
    pub said: String,
}

impl Doc {
    /// What each end of a dimension belongs to, in words ("" when to nothing).
    pub fn dim_ends(&self, id: Id) -> [String; 2] {
        let mut out = [String::new(), String::new()];
        let Some(l) = self.get(id).and_then(|e| e.links.as_ref()) else { return out };
        for (k, o) in out.iter_mut().enumerate() {
            let Some(t) = l.to.iter().find(|t| t.at as usize == k) else { continue };
            *o = match self.get(t.id) {
                Some(e) => e.kind.label().trim_end_matches('s').to_string(),
                None => match self.grids.iter().find(|g| g.id == t.id) {
                    Some(g) => format!("Grid {}", g.name),
                    None => self.level_name(t.id),
                },
            };
        }
        out
    }
}
impl crate::app::App {
    /// Moves what one end of a dimension measures (the first or the second) so that the
    /// dimension says `want`. Nothing is changed when that can't be done; the words say why.
    pub fn drive_dim(&mut self, id: Id, want: f64, first: bool) -> Result<String, String> {
        if self.doc.get(id).is_some_and(|e| e.kind == Kind::RadDim) {
            return self.drive_round(id, want);
        }
        let e = self.doc.get(id).filter(|e| e.kind == Kind::Dim && e.pts.len() >= 3).ok_or("This is not a dimension between two points.")?;
        if e.file_id != 0 || e.linked {
            return Err("This dimension came from a file and stays as it is. Draw a new one at the same place to move things with it.".into());
        }
        if !want.is_finite() || want < 1e-4 {
            return Err("Type a length above zero.".into());
        }
        let v = e.view.and_then(|v| self.doc.view(v)).cloned().ok_or("The view of this dimension is gone.")?;
        let before = self.doc.clone();
        let close = 1e-5;
        let mut what = String::new();
        let mut left = f64::MAX;
        // (walls that cut one another at an angle need more than one step)
        for _ in 0..12 {
            let e = self.doc.get(id).ok_or("The dimension went with what it measured.")?.clone();
            let axis = if e.flip { dim_axis(&e).0 } else { (e.pts[1] - e.pts[0]).norm() };
            let now = (e.pts[1] - e.pts[0]).dot(axis);
            let axis = if now < 0.0 { axis * -1.0 } else { axis };
            let by = want - now.abs();
            if by.abs() < close {
                return Ok(if what.is_empty() { "It already has that length.".into() } else { format!("Moved the {}.", what) });
            }
            if by.abs() > left * 0.9 {
                break;
            }
            left = by.abs();
            match self.drive_step(&e, if first { 0 } else { 1 }, axis, if first { -by } else { by }, &v) {
                Ok(w) => what = w,
                Err(w) => {
                    self.doc = before;
                    return Err(w);
                }
            }
            self.doc.follow_dims();
        }
        self.doc = before;
        Err("Both ends go along together, so this length can't be changed from here. Change the size of the thing itself in Properties.".into())
    }
    /// Moves what one measured point belongs to, so that the point goes `by` along the axis.
    fn drive_step(&mut self, dim: &Element, at: usize, axis: P2, by: f64, v: &View) -> Result<String, String> {
        let loose = "That end of the dimension is not on anything that can move. Drag its point onto a wall, door, grid line or level first.";
        let mine: Vec<(Id, Hold)> = dim.links.iter().flat_map(|l| l.to.iter()).filter(|t| t.at as usize == at).map(|t| (t.id, t.on)).collect();
        // the line of each thing the point lies on, and which of them it can be moved along best
        let line = |id: Id, on: Hold| -> Option<(P2, P2)> {
            match (self.doc.get(id), on) {
                (Some(e), Hold::Line(n, _) | Hold::End(n, _) | Hold::Middle(n)) => lines_of(e).into_iter().find(|l| l.0 == n).map(|l| (l.1, l.2)),
                (Some(e), Hold::Opening(k)) => opening_line(self.doc.get(e.host?)?, e, k),
                (None, Hold::Line(..)) => self.doc.grids.iter().find(|g| g.id == id).map(|g| (g.a, g.b)),
                _ => None,
            }
        };
        let across = |h: &(Id, Hold)| line(h.0, h.1).map(|(a, b)| (b - a).norm().perp().dot(axis).abs()).unwrap_or(1.0);
        let (id, on) = mine.iter().copied().max_by(|a, b| across(a).total_cmp(&across(b))).ok_or(loose)?;
        let name = self.doc.get(id).map(|e| e.kind.label().trim_end_matches('s').to_lowercase()).unwrap_or(if on == Hold::Level { "level".into() } else { "grid line".into() });
        if let Some(e) = self.doc.get(id) {
            if e.linked {
                return Err(format!("The {} belongs to a linked file and can't be moved here.", name));
            }
            if e.pinned || e.host.and_then(|h| self.doc.get(h)).is_some_and(|h| h.pinned && e.kind.geo() != Geo::Hosted) {
                return Err(format!("The {} is pinned. Unpin it first (UP).", name));
            }
        }
        // all of a group goes together
        let group = self.doc.get(id).map(|e| e.group).filter(|g| *g != 0);
        let all: Vec<Id> = match group {
            Some(g) => self.doc.elems.iter().filter(|e| e.group == g && e.id != dim.id).map(|e| e.id).collect(),
            None => vec![id],
        };
        if on == Hold::Level {
            self.xform(&[id], crate::app::Xf::Move(p2(0.0, if axis.y.abs() > 0.5 { by * axis.y } else { return Err(loose.into()) })), v, true);
            return Ok(name);
        }
        if on == Hold::Centre {
            self.xform(&all, crate::app::Xf::Move(axis * by), v, true);
            return Ok(name);
        }
        let (a, b) = line(id, on).filter(|l| l.0.dist(l.1) > 1e-6).ok_or(loose)?;
        let (d, len) = ((b - a).norm(), a.dist(b));
        let n = d.perp();
        if let Hold::Opening(_) = on {
            let e = self.doc.get(id).ok_or(loose)?;
            let (w, half) = (e.host.and_then(|h| self.doc.get(h)).ok_or(loose)?, e.w * 0.5);
            let along = (w.pts[1] - w.pts[0]).norm().dot(axis);
            if along.abs() < 0.2 {
                return Err(loose.into());
            }
            let x = e.pts[0].x + by / along;
            if x < half - 1e-6 || x > w.pts[0].dist(w.pts[1]) - half + 1e-6 {
                return Err(format!("The {} would not fit in its wall there.", name));
            }
            self.doc.get_mut(id).ok_or(loose)?.pts[0].x = x;
            return Ok(name);
        }
        if let (Hold::End(_, last), true, None) = (on, d.dot(axis).abs() > 0.7, group) {
            // the end of a wall or line goes out or in
            let step = by / d.dot(axis);
            let size = if last { len + step } else { len - step };
            let shift = if last { 0.0 } else { step };
            let tight = self.doc.elems.iter().any(|o| o.kind.geo() == Geo::Hosted && o.host == Some(id) && o.pts.first().is_some_and(|p| p.x - shift < o.w * 0.5 - 1e-6 || p.x - shift > size - o.w * 0.5 + 1e-6));
            if size < 0.05 || tight {
                return Err(format!("The {} would become too short for what is in it.", name));
            }
            let e = self.doc.get_mut(id).ok_or(loose)?;
            let k = if last { 1 } else { 0 };
            e.pts[k] = e.pts[k] + d * step;
            for o in self.doc.elems.iter_mut().filter(|o| o.kind.geo() == Geo::Hosted && o.host == Some(id)) {
                if let Some(p) = o.pts.first_mut() {
                    p.x -= shift;
                }
            }
            return Ok(name);
        }
        let lean = n.dot(axis);
        if lean.abs() < 0.1 {
            // (its middle, measured along it)
            if matches!(on, Hold::Middle(_)) {
                self.xform(&all, crate::app::Xf::Move(axis * by), v, true);
                return Ok(name);
            }
            return Err(loose.into());
        }
        // a point where two lines cross slides along the other one
        let other = mine.iter().find(|h| h.0 != id).and_then(|h| line(h.0, h.1)).map(|(a, b)| (b - a).norm()).filter(|o| o.dot(n).abs() > 0.1 && o.dot(axis).abs() > 0.1);
        let step = match other {
            Some(o) => by * o.dot(n) / o.dot(axis),
            None => by / lean,
        };
        let seg = match on {
            Hold::Line(s, _) | Hold::End(s, _) | Hold::Middle(s) => s as usize,
            _ => 0,
        };
        let poly = self.doc.get(id).filter(|e| e.kind.geo() == Geo::Poly && group.is_none()).map(|e| e.pts.clone());
        if let Some(mut p) = poly {
            // one side of an outline: its neighbours get longer or shorter and keep their direction
            let m = p.len();
            let was = poly_area(&p);
            let (i, j) = (seg % m, (seg + 1) % m);
            let (q, r) = (a + n * step, b + n * step);
            let cut = |x: P2, y: P2, else_at: P2| line_isect(q, r, x, y).map(|c| c.0).filter(|c| c.dist(else_at) < step.abs() * 5.0 + 1e-9).unwrap_or(else_at);
            let new = (cut(p[(i + m - 1) % m], p[i], q), cut(p[j], p[(j + 1) % m], r));
            (p[i], p[j]) = new;
            if poly_area(&p) * was <= 1e-6 || (p[j] - p[i]).dot(d) <= 1e-6 {
                return Err(format!("The {} would turn inside out.", name));
            }
            self.doc.get_mut(id).ok_or(loose)?.pts = p;
            return Ok(name);
        }
        self.xform(&all, crate::app::Xf::Move(n * step), v, true);
        Ok(name)
    }
    /// The value of a dimension as a field, with which of its ends moves. True once it was set.
    pub fn dim_edit(&mut self, ui: &mut eframe::egui::Ui, id: Id, window: bool) -> bool {
        use eframe::egui;
        let u = self.doc.units;
        let Some(e) = self.doc.get(id) else { return true };
        let now = self.doc.dim_value(e);
        let (round, even, mut kept) = (e.kind == Kind::RadDim, !e.prop(crate::tie::EQUAL).is_empty(), !e.prop(crate::tie::LOCK).is_empty());
        if even {
            ui.add_space(6.0);
            ui.add(egui::Label::new("This is one of a row that stays evenly apart. Move the first or last thing to change the spacing.").wrap());
            if ui.button("Let the Row Go").clicked() {
                self.let_go(id);
                return true;
            }
            return false;
        }
        let ends = self.doc.dim_ends(id);
        let s = &mut self.kit.dim;
        let new = s.id != id;
        if new || (s.shown - now).abs() > 1e-6 {
            let first = if new { ends[1].is_empty() && !ends[0].is_empty() } else { s.first };
            *s = DimEdit { id, text: crate::units::fmt_len(now, u), shown: now, first, focus: s.focus, said: String::new() };
        }
        ui.add_space(6.0);
        let mut go = false;
        ui.horizontal(|ui| {
            ui.label("New value");
            let r = ui.add(egui::TextEdit::singleline(&mut s.text).desired_width(if window { 130.0 } else { 90.0 }));
            if window && std::mem::take(&mut s.focus) {
                r.request_focus();
            }
            go = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            go |= ui.button("Move").clicked();
        });
        if !round {
            ui.label("What moves:");
        }
        for (k, end) in ends.iter().enumerate().filter(|_| !round) {
            let words = format!("{} ({} point)", if end.is_empty() { "Nothing" } else { end }, if k == 0 { "first" } else { "second" });
            if ui.add_enabled(!end.is_empty(), egui::RadioButton::new(s.first == (k == 0), words)).clicked() {
                s.first = k == 0;
            }
        }
        if !s.said.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new(&s.said).color(crate::ui::pick(0xB3261E, 0xFFB4AB))).wrap());
        }
        let holds = ends.iter().all(|e| !e.is_empty());
        if !round && ui.add_enabled(holds || kept, egui::Checkbox::new(&mut kept, "Locked")).on_hover_text("It keeps this length: when one end moves, the other comes along").on_disabled_hover_text("Both ends have to be on a wall, door, column, grid line or level").changed() {
            if let Some(e) = self.doc.get_mut(id) {
                e.set_prop(crate::tie::LOCK, if kept { format!("{now}") } else { String::new() });
            }
            self.status = if kept { "Locked: both ends keep this distance." } else { "Unlocked." }.into();
            return false;
        }
        if !go {
            return false;
        }
        let (text, first) = (s.text.clone(), s.first);
        let said = match crate::units::parse_len(&text, u) {
            Some(x) => self.drive_dim(id, x, first),
            None => Err("That is not a length.".into()),
        };
        match said {
            Ok(w) => {
                let now = self.doc.get(id).map(|e| self.doc.dim_value(e)).unwrap_or(0.0);
                if let Some(e) = self.doc.get_mut(id).filter(|_| kept) {
                    e.set_prop(crate::tie::LOCK, now);
                }
                self.status = w;
                self.kit.dim.said.clear();
                true
            }
            Err(w) => {
                self.kit.dim.said = w;
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, Xf};
    use crate::units::mm;

    /// Two walls that stand 5 m apart, a door in the first, and the plan they are in.
    fn two_walls() -> (App, Id, Id, Id, View) {
        let mut d = Doc::sample();
        d.elems.clear();
        d.grids.clear();
        let v = d.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
        let mut ids = vec![];
        for x in [0.0, 5000.0] {
            let mut w = d.make(Kind::Wall, v.level, None);
            w.pts = vec![p2(mm(x), 0.0), p2(mm(x), mm(4000.0))];
            w.w = mm(200.0);
            ids.push(w.id);
            d.elems.push(w);
        }
        let mut door = d.make(Kind::Door, v.level, None);
        door.host = Some(ids[0]);
        door.pts = vec![p2(mm(1500.0), 0.0)];
        door.w = mm(900.0);
        let did = door.id;
        d.elems.push(door);
        (App::with(d, None), ids[0], ids[1], did, v)
    }
    fn dim(app: &mut App, v: &View, a: (f64, f64), b: (f64, f64), at: (f64, f64)) -> Id {
        let mut e = app.doc.make(Kind::Dim, v.level, None);
        e.view = Some(v.id);
        e.flip = true;
        e.pts = [a, b, at].iter().map(|p| p2(mm(p.0), mm(p.1))).collect();
        let id = e.id;
        app.doc.elems.push(e);
        app.doc.follow_dims();
        id
    }
    fn says(app: &App, id: Id) -> f64 {
        (app.doc.dim_value(app.doc.get(id).unwrap()) * 304.8 * 10.0).round() / 10.0
    }

    #[test]
    fn a_dimension_follows_its_walls() {
        let (mut app, a, b, _, v) = two_walls();
        // from face to face, and from middle to middle
        let faces = dim(&mut app, &v, (100.0, 2500.0), (4900.0, 2500.0), (2500.0, 3000.0));
        let middles = dim(&mut app, &v, (0.0, 0.0), (5000.0, 0.0), (2500.0, -1000.0));
        assert_eq!((says(&app, faces), says(&app, middles)), (4800.0, 5000.0));
        app.xform(&[b], Xf::Move(p2(mm(1000.0), 0.0)), &v, true);
        assert!(app.doc.follow_dims().0);
        assert_eq!((says(&app, faces), says(&app, middles)), (5800.0, 6000.0));
        // the line stays at its height, its middle goes along
        let at = app.doc.get(faces).unwrap().pts[2];
        assert!((at.y - mm(3000.0)).abs() < 1e-9 && (at.x - mm(3000.0)).abs() < 1e-9);
        // a thicker wall moves its face only
        app.doc.get_mut(b).unwrap().w = mm(300.0);
        app.doc.follow_dims();
        assert_eq!((says(&app, faces), says(&app, middles)), (5750.0, 6000.0));
        // nothing more to do the second time
        assert_eq!(app.doc.follow_dims(), (false, 0));
        // both walls and the dimension moved together keep their places to one another
        app.xform(&[a, b, faces], Xf::Move(p2(mm(10.0), mm(700.0))), &v, true);
        app.doc.follow_dims();
        let e = app.doc.get(faces).unwrap();
        assert!((e.pts[0].y - mm(3200.0)).abs() < 1e-9 && (e.pts[2].y - mm(3700.0)).abs() < 1e-9 && says(&app, faces) == 5750.0);
        // moving only the dimension moves its line, not what it measures
        app.xform(&[faces], Xf::Move(p2(mm(50.0), mm(400.0))), &v, true);
        app.doc.follow_dims();
        let e = app.doc.get(faces).unwrap();
        assert!((e.pts[0].x - mm(110.0)).abs() < 1e-9 && (e.pts[2].y - mm(4100.0)).abs() < 1e-9 && says(&app, faces) == 5750.0);
    }

    #[test]
    fn it_follows_doors_grids_and_levels_and_goes_with_them() {
        let (mut app, a, b, door, v) = two_walls();
        // from the wall's end to the door's edge
        let edge = dim(&mut app, &v, (0.0, 0.0), (0.0, 1050.0), (-900.0, 500.0));
        assert_eq!(says(&app, edge), 1050.0);
        app.doc.get_mut(door).unwrap().pts[0].x = mm(2000.0);
        app.doc.get_mut(door).unwrap().w = mm(1000.0);
        app.doc.follow_dims();
        assert_eq!(says(&app, edge), 1500.0);
        // between a wall and a grid line
        let g = app.doc.new_id();
        app.doc.grids.push(Grid { id: g, name: "7".into(), file_id: 0, a: p2(mm(8000.0), mm(-1000.0)), b: p2(mm(8000.0), mm(5000.0)), mid: None, words: vec![] });
        let grid = dim(&mut app, &v, (5000.0, 2000.0), (8000.0, 2000.0), (6000.0, 2500.0));
        app.xform(&[g], Xf::Move(p2(mm(-500.0), 0.0)), &v, true);
        app.doc.follow_dims();
        assert_eq!(says(&app, grid), 2500.0);
        // a copy finds what it lies on itself
        let copy = app.insert_copies(vec![app.doc.get(grid).unwrap().clone()], None)[0];
        app.doc.follow_dims();
        assert_eq!(app.doc.get(copy).unwrap().links.as_ref().unwrap().of, copy);
        app.doc.remove(&[copy]);
        // levels in an elevation
        let el = app.doc.views.iter().find(|v| v.kind == ViewKind::Elevation).unwrap().clone();
        let (l0, l1) = (app.doc.levels[0].clone(), app.doc.levels[1].clone());
        let high = dim(&mut app, &el, (0.0, l0.elev * 304.8), (0.0, l1.elev * 304.8), (-500.0, 1000.0));
        let was = says(&app, high);
        app.doc.levels[1].elev += mm(250.0);
        app.doc.follow_dims();
        assert!((says(&app, high) - was - 250.0).abs() < 0.05);
        // without its wall or its grid line there is nothing left to measure
        app.doc.remove(&[b]);
        assert_eq!(app.doc.follow_dims().1, 1);
        assert!(app.doc.get(grid).is_none() && app.doc.get(edge).is_some() && app.doc.get(high).is_some());
        app.doc.remove(&[a]);
        app.doc.follow_dims();
        assert!(app.doc.get(edge).is_none());
        // (kept with the project)
        let text = serde_json::to_string(&app.doc).unwrap();
        assert!(serde_json::from_str::<Doc>(&text).unwrap() == app.doc);
    }

    #[test]
    fn corners_follow_both_walls_and_free_points_stay() {
        let mut d = Doc::sample();
        let n = d.elems.iter().filter(|e| e.kind == Kind::Dim).count();
        d.follow_dims();
        // every dimension of the sample knows both its ends, and none has moved
        let mut sample = Doc::sample();
        sample.elems.iter_mut().zip(&d.elems).for_each(|(a, b)| a.links = b.links.clone());
        assert!(d == sample);
        assert!(n == 3 && d.elems.iter().filter(|e| e.kind == Kind::Dim).all(|e| (0..2).all(|k| e.links.as_ref().unwrap().to.iter().any(|l| l.at == k))));
        // one in empty space stays where it is
        let v = d.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
        let mut e = d.make(Kind::Dim, v.level, None);
        e.view = Some(v.id);
        e.pts = vec![p2(200.0, 200.0), p2(210.0, 200.0), p2(205.0, 203.0)];
        let id = e.id;
        d.elems.push(e.clone());
        d.follow_dims();
        let walls: Vec<Id> = d.elems.iter().filter(|e| e.kind == Kind::Wall).map(|e| e.id).collect();
        d.remove(&walls);
        d.follow_dims();
        assert_eq!(d.get(id).unwrap().pts, e.pts);
    }

    #[test]
    fn typing_a_value_moves_what_is_measured() {
        let (mut app, a, b, door, v) = two_walls();
        let x = |app: &App, id: Id| (app.doc.get(id).unwrap().pts[0].x * 304.8).round();
        let faces = dim(&mut app, &v, (100.0, 2500.0), (4900.0, 2500.0), (2500.0, 3000.0));
        // the second wall, then the first
        assert!(app.drive_dim(faces, mm(6000.0), false).unwrap().contains("wall"));
        assert_eq!((says(&app, faces), x(&app, a), x(&app, b)), (6000.0, 0.0, 6200.0));
        app.drive_dim(faces, mm(5500.0), true).unwrap();
        assert_eq!((says(&app, faces), x(&app, a), x(&app, b)), (5500.0, 500.0, 6200.0));
        // a door along its wall, but not out of it
        let edge = dim(&mut app, &v, (500.0, 0.0), (500.0, 1050.0), (-900.0, 500.0));
        app.drive_dim(edge, mm(800.0), false).unwrap();
        assert_eq!((says(&app, edge), x(&app, door)), (800.0, 1250.0));
        let was = app.doc.clone();
        assert!(app.drive_dim(edge, mm(3500.0), false).unwrap_err().contains("fit") && app.doc == was);
        assert!(app.drive_dim(edge, 0.0, false).is_err() && app.doc == was);
        // both edges of the door go along together
        let wide = dim(&mut app, &v, (500.0, 800.0), (500.0, 1700.0), (-900.0, 1200.0));
        let was = app.doc.clone();
        assert!(app.drive_dim(wide, mm(1000.0), false).unwrap_err().contains("together") && app.doc == was);
        // the length of a wall: its end goes out, and what is in it stays where it is
        let long = dim(&mut app, &v, (500.0, 0.0), (500.0, 4000.0), (-1500.0, 2000.0));
        app.drive_dim(long, mm(5000.0), false).unwrap();
        assert_eq!((says(&app, long), says(&app, edge)), (5000.0, 800.0));
        app.drive_dim(long, mm(5200.0), true).unwrap();
        assert_eq!((says(&app, long), says(&app, edge), x(&app, door)), (5200.0, 1000.0, 1450.0));
        assert!(app.drive_dim(long, mm(600.0), false).is_err());
        // pinned ones stay
        app.doc.get_mut(b).unwrap().pinned = true;
        assert!(app.drive_dim(faces, mm(7000.0), false).unwrap_err().contains("pinned") && says(&app, faces) == 5500.0);
        // a grid line and a level
        let g = app.doc.new_id();
        app.doc.grids.push(Grid { id: g, name: "7".into(), file_id: 0, a: p2(mm(8000.0), mm(-1000.0)), b: p2(mm(8000.0), mm(5000.0)), mid: None, words: vec![] });
        let grid = dim(&mut app, &v, (6200.0, 2000.0), (8000.0, 2000.0), (7000.0, 2500.0));
        app.drive_dim(grid, mm(3000.0), false).unwrap();
        assert_eq!((app.doc.grids[0].a.x * 304.8).round(), 9200.0);
        let el = app.doc.views.iter().find(|v| v.kind == ViewKind::Elevation).unwrap().clone();
        let (l0, l1) = (app.doc.levels[0].clone(), app.doc.levels[1].clone());
        let high = dim(&mut app, &el, (0.0, l0.elev * 304.8), (0.0, l1.elev * 304.8), (-500.0, 1000.0));
        app.drive_dim(high, mm(4321.0), false).unwrap();
        assert!((app.doc.level(l1.id).unwrap().elev - l0.elev - mm(4321.0)).abs() < 1e-4);
        // the window for it draws, and changes nothing by being open
        let ctx = eframe::egui::Context::default();
        let was = app.doc.clone();
        app.dlg = crate::app::Dlg::DimValue(grid);
        app.kit.dim.focus = true;
        for _ in 0..3 {
            let _ = ctx.run_pass(Default::default(), |ctx| app.dialogs(ctx));
        }
        assert!(app.dlg == crate::app::Dlg::DimValue(grid) && app.doc == was && app.kit.dim.text == "3000");
        // nothing to hold on to
        let free = dim(&mut app, &v, (20000.0, 0.0), (21000.0, 0.0), (20500.0, 500.0));
        assert!(app.drive_dim(free, mm(500.0), false).is_err());
    }

    #[test]
    fn one_side_of_an_outline_and_a_slanted_wall_move_too() {
        let (mut app, _, b, _, v) = two_walls();
        let mut f = app.doc.make(Kind::Floor, v.level, None);
        f.pts = [(10000.0, 0.0), (14000.0, 0.0), (14000.0, 3000.0), (10000.0, 3000.0)].iter().map(|p| p2(mm(p.0), mm(p.1))).collect();
        let id = f.id;
        app.doc.elems.push(f);
        let d = dim(&mut app, &v, (10000.0, 1400.0), (14000.0, 1400.0), (12000.0, 4000.0));
        app.drive_dim(d, mm(5000.0), false).unwrap();
        let area = poly_area(&app.doc.get(id).unwrap().pts).abs() * 0.3048 * 0.3048;
        assert!(says(&app, d) == 5000.0 && (area - 15.0).abs() < 1e-6, "{area}");
        // a wall that leans over: the distance across is what was asked for
        app.doc.get_mut(b).unwrap().pts[1].x = mm(6500.0);
        let t = 2500.0 / 4000.0;
        let d = dim(&mut app, &v, (0.0, 2500.0), (5000.0 + 1500.0 * t, 2500.0), (2500.0, 3000.0));
        app.drive_dim(d, mm(7000.0), false).unwrap();
        assert_eq!(says(&app, d), 7000.0);
    }
}
