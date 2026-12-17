//! Dimensions that hold something in place: a locked one keeps its length, a row of equal ones
//! keeps its things evenly apart, and a radius goes along with the round thing it belongs to.

use crate::app::App;
use crate::family::{Body, Outline};
use crate::follow::{Hold, Link, Links};
use crate::geom::*;
use crate::model::*;
use crate::steps::{Got, Out};
use crate::units::*;
use std::collections::BTreeMap;

pub const LOCK: &str = "Locked";
pub const EQUAL: &str = "Equal";
/// How far from its length a held dimension may be (feet).
const CLOSE: f64 = 1e-5;

fn is_round(p: &[P2]) -> Option<(P2, f64)> {
    let n = p.len();
    if n < 8 {
        return None;
    }
    let c = p.iter().fold(p2(0.0, 0.0), |s, q| s + *q) * (1.0 / n as f64);
    let r = p.iter().map(|q| q.dist(c)).sum::<f64>() / n as f64;
    let side = poly_perimeter(p) / n as f64;
    (r > 1e-3 && p.iter().all(|q| (q.dist(c) - r).abs() < r * 1e-3) && (0..n).all(|i| (p[i].dist(p[(i + 1) % n]) - side).abs() < side * 0.02)).then_some((c, r))
}

impl Doc {
    /// The circles of a thing as seen from above: middle and radius of each, always in the same order.
    pub fn rounds_of(&self, e: &Element) -> Vec<(P2, f64)> {
        if e.kind.geo() == Geo::Poly {
            return is_round(&e.pts).into_iter().collect();
        }
        let Some(p) = e.pts.first().filter(|_| e.kind.geo() == Geo::Point) else { return vec![] };
        if let Some((f, t)) = self.family_of(e) {
            let Ok(n) = f.values(t, &e.props, mm(200.0)) else { return vec![] };
            let len = |s: &str| f.sum(s, &n).map(|x| x * f.unit()).unwrap_or(0.0);
            let mut out = vec![];
            for x in f.forms.iter().filter(|x| x.way == 0 && (x.show.trim().is_empty() || f.sum(&x.show, &n).is_ok_and(|s| s != 0.0))) {
                let at = *p + p2(len(&x.at[0]), len(&x.at[1])).rot(e.rot);
                let radii: Vec<f64> = match &x.body {
                    Body::Extrusion(Outline::Circle(r), _) => vec![len(r)],
                    Body::Blend(a, b, _) => [a, b].into_iter().filter_map(|o| if let Outline::Circle(r) = o { Some(len(r)) } else { None }).collect(),
                    Body::Revolve(o, _) => o.points(f, &n).map(|p| vec![p.iter().map(|q| q.x).fold(0.0, f64::max)]).unwrap_or_default(),
                    _ => vec![],
                };
                out.extend(radii.into_iter().filter(|r| *r > 1e-3).map(|r| (at, r)));
            }
            return out;
        }
        if e.kind == Kind::SiteComp && e.ty.contains("Tree") { vec![(*p, e.w * 0.5)] } else { vec![] }
    }
    fn round_things<'a>(&'a self, v: &'a View) -> impl Iterator<Item = (Id, u32, P2, f64)> + 'a {
        let plan = v.kind.is_plan();
        self.elems.iter().filter(move |e| plan && !e.linked && !e.kind.is_anno() && e.level == v.level).flat_map(|e| self.rounds_of(e).into_iter().enumerate().map(|(k, (c, r))| (e.id, k as u32, c, r)))
    }
    /// The round edge nearest to a place in a plan.
    pub fn round_at(&self, v: &View, p: P2, near: f64) -> Option<(P2, f64)> {
        self.round_things(v).map(|(_, _, c, r)| ((c.dist(p) - r).abs(), c, r)).filter(|x| x.0 < near).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| (x.1, x.2))
    }
    /// Brings the radius and diameter dimensions back to what they belong to. Gives those whose
    /// thing is gone.
    pub fn follow_rounds(&mut self) -> (bool, Vec<Id>) {
        let (mut any, mut gone) = (false, vec![]);
        let dims: Vec<usize> = (0..self.elems.len()).filter(|i| {
            let e = &self.elems[*i];
            e.kind == Kind::RadDim && !e.linked && e.file_id == 0 && e.pts.len() == 3
        }).collect();
        for i in dims {
            let e = &self.elems[i];
            let Some(l) = e.links.as_ref().filter(|l| l.of == e.id) else {
                let (c, r) = (e.pts[0], e.pts[0].dist(e.pts[1]));
                let to = e.view.and_then(|v| self.view(v)).and_then(|v| self.round_things(v).find(|x| x.2.dist(c) < 1e-3 && (x.3 - r).abs() < 1e-3));
                let links = Links { of: e.id, to: to.map(|x| Link { at: 0, id: x.0, on: Hold::Round(x.1) }).into_iter().collect() };
                self.elems[i].links = Some(Box::new(links));
                any = true;
                continue;
            };
            let Some(Link { id, on: Hold::Round(k), .. }) = l.to.first().copied() else { continue };
            let Some(h) = self.get(id) else {
                gone.push(e.id);
                continue;
            };
            // (one that is not round any more lets it go)
            let Some((c, r)) = self.rounds_of(h).get(k as usize).copied() else {
                self.elems[i].links.as_mut().unwrap().to.clear();
                any = true;
                continue;
            };
            let (o, d, was) = (e.pts[0], (e.pts[1] - e.pts[0]).norm(), e.pts[0].dist(e.pts[1]));
            if o.dist(c) > 1e-9 || (was - r).abs() > 1e-9 {
                let words = e.pts[2] + (c - o) + d * (r - was);
                self.elems[i].pts = vec![c, c + d * r, words];
                any = true;
            }
        }
        (any, gone)
    }
    fn held(&self) -> bool {
        self.elems.iter().any(|e| e.kind == Kind::Dim && (e.props.contains_key(LOCK) || e.props.contains_key(EQUAL)))
    }
    /// The rows of equal dimensions, each in its order. A copied row becomes one of its own, and
    /// what is left of a row that was broken up is let go.
    fn equal_rows(&mut self) -> Vec<Vec<Id>> {
        let mut rows: BTreeMap<String, BTreeMap<usize, Vec<Id>>> = BTreeMap::new();
        for e in self.elems.iter().filter(|e| e.kind == Kind::Dim) {
            if let Some((set, at)) = e.prop(EQUAL).split_once('/') {
                rows.entry(set.to_string()).or_default().entry(at.parse().unwrap_or(0)).or_default().push(e.id);
            }
        }
        let mut out = vec![];
        for (_, row) in rows {
            let many = row.values().map(|v| v.len()).max().unwrap_or(0);
            for k in 0..many {
                let ids: Vec<Id> = row.values().filter_map(|v| v.get(k).copied()).collect();
                let whole = ids.len() > 1 && ids.windows(2).all(|w| matches!((self.get(w[0]), self.get(w[1])), (Some(a), Some(b)) if a.pts.len() > 2 && b.pts.len() > 2 && a.pts[1].dist(b.pts[0]) < 0.05));
                if !whole {
                    ids.iter().for_each(|i| self.get_mut(*i).unwrap().set_prop(EQUAL, ""));
                    continue;
                }
                if k > 0 {
                    let set = ids[0];
                    ids.iter().enumerate().for_each(|(n, i)| self.get_mut(*i).unwrap().set_prop(EQUAL, format!("{}/{}", set, n)));
                }
                out.push(ids);
            }
        }
        out
    }
}

impl App {
    /// After anything changed: puts right what locked and equal dimensions hold. Tells whether
    /// something was moved for that.
    pub fn hold_ties(&mut self) -> bool {
        if !self.doc.held() {
            return false;
        }
        let mut any = false;
        // (one can disturb another: a few rounds bring them together)
        for _ in 0..6 {
            let mut still = true;
            let locked: Vec<(Id, f64)> = self.doc.elems.iter().filter(|e| e.kind == Kind::Dim && e.pts.len() >= 3).filter_map(|e| Some((e.id, e.prop(LOCK).parse().ok()?))).collect();
            for (id, want) in locked {
                let Some(e) = self.doc.get(id) else { continue };
                if (self.doc.dim_value(e) - want).abs() < CLOSE {
                    continue;
                }
                still = false;
                any = true;
                // what was moved stays where it is now; the other end comes along
                let gone = |k: usize| self.undo.last().and_then(|d| d.get(id)).and_then(|o| o.pts.get(k)).map(|p| p.dist(e.pts[k])).unwrap_or(0.0);
                let second_moved = gone(1) > gone(0);
                let mut done = self.drive_dim(id, want, second_moved);
                if done.is_err() {
                    done = self.drive_dim(id, want, !second_moved).or(done);
                }
                if let Err(why) = done {
                    if let Some(e) = self.doc.get_mut(id) {
                        e.set_prop(LOCK, "");
                    }
                    self.status = format!("A locked dimension can't keep its length any more, so it was unlocked. {}", why);
                }
            }
            for row in self.doc.equal_rows() {
                let each: Vec<f64> = row.iter().filter_map(|i| self.doc.get(*i)).map(|e| self.doc.dim_value(e)).collect();
                let want = each.iter().sum::<f64>() / each.len() as f64;
                if each.len() != row.len() || each.iter().all(|x| (x - want).abs() < CLOSE) {
                    continue;
                }
                still = false;
                any = true;
                let before = self.doc.clone();
                for id in &row[..row.len() - 1] {
                    if let Err(why) = self.drive_dim(*id, want, false) {
                        self.doc = before;
                        self.let_go(*id);
                        self.status = format!("This row can't be kept equal any more. {}", why);
                        break;
                    }
                }
            }
            if still {
                break;
            }
        }
        any
    }
    /// Lets the whole row a dimension belongs to go free.
    pub fn let_go(&mut self, id: Id) {
        let Some(set) = self.doc.get(id).and_then(|e| e.prop(EQUAL).split_once('/')).map(|s| format!("{}/", s.0)) else { return };
        for e in self.doc.elems.iter_mut().filter(|e| e.prop(EQUAL).starts_with(&set)) {
            e.set_prop(EQUAL, "");
        }
    }
    /// Gives a round thing the radius (or diameter) its dimension should say.
    pub fn drive_round(&mut self, id: Id, want: f64) -> Result<String, String> {
        let e = self.doc.get(id).ok_or("The dimension is gone.")?;
        if !want.is_finite() || want < 1e-3 {
            return Err("Type a length above zero.".into());
        }
        let r = if e.ty.contains("Diameter") { want * 0.5 } else { want };
        let Some(Link { id: host, on: Hold::Round(k), .. }) = e.links.as_ref().and_then(|l| l.to.first()).copied() else {
            return Err("This dimension is not on a round thing, so nothing can change with it. Draw a new one by clicking the thing's round edge.".into());
        };
        let h = self.doc.get(host).ok_or("What it measured is gone.")?.clone();
        if h.pinned || h.linked {
            return Err("What it measures is pinned or belongs to a linked file.".into());
        }
        let (c, was) = self.doc.rounds_of(&h).get(k as usize).copied().ok_or("What it measured is not round any more.")?;
        if h.kind.geo() == Geo::Poly {
            let grow = r / was;
            for p in &mut self.doc.get_mut(host).unwrap().pts {
                *p = c + (*p - c) * grow;
            }
            self.doc.follow_dims();
            return Ok("Changed its size.".into());
        }
        let Some((f, t)) = self.doc.family_of(&h) else { return Err("Change the size of this one in Properties.".into()) };
        // the named size behind this circle, when it is one that can be given a value
        let names: Vec<String> = f.forms.iter().filter(|x| x.way == 0).flat_map(|x| match &x.body {
            Body::Extrusion(Outline::Circle(r), _) => vec![r.clone()],
            Body::Blend(a, b, _) => [a, b].into_iter().filter_map(|o| if let Outline::Circle(r) = o { Some(r.clone()) } else { None }).collect(),
            Body::Revolve(..) => vec![String::new()],
            _ => vec![],
        }).collect();
        let name = names.get(k as usize).map(|n| n.trim().to_string()).unwrap_or_default();
        let Some(p) = f.params.iter().find(|p| p.name == name && p.formula.trim().is_empty()).cloned() else {
            return Err("This radius follows from other sizes of its family. Change those in Edit Family.".into());
        };
        let value = format!("{}", (r / f.unit() * 1e4).round() / 1e4);
        let (fid, all) = (f.id, f.full(&f.types[t]));
        if p.each {
            self.doc.get_mut(host).unwrap().set_prop(&p.name, &value);
        } else if let Some(f) = self.doc.kit.families.iter_mut().find(|f| f.id == fid) {
            f.types[t].values.insert(p.name.clone(), value);
        }
        self.doc.families_follow();
        self.doc.follow_dims();
        Ok(if p.each { "Changed its size.".into() } else { format!("Changed the size of every \"{}\".", all) })
    }
}

/// A row of dimensions that keeps what it measures evenly apart: the things one after another,
/// then the place of the line.
pub fn equal(a: &mut App, g: &Got) -> Out {
    let n = g.pts.len() - 1;
    let (p, at) = (&g.pts[..n], g.pts[n]);
    if n < 3 {
        return Err("Click at least three things in a row.".into());
    }
    let (first, last) = (p[0], p[n - 1]);
    let across = last - first;
    // straight along or up the sheet when it is nearly so
    let axis = if across.y.abs() < across.x.abs() * 0.35 { p2(across.x.signum(), 0.0) } else if across.x.abs() < across.y.abs() * 0.35 { p2(0.0, across.y.signum()) } else { across.norm() };
    let t: Vec<f64> = p.iter().map(|q| (*q - first).dot(axis)).collect();
    if t.windows(2).any(|w| w[1] - w[0] < 0.01) {
        return Err("Click them in order, from one side to the other.".into());
    }
    let mut ids = vec![];
    for k in 0..n - 1 {
        let (b, c) = (first + axis * t[k], first + axis * t[k + 1]);
        ids.push(a.put(Kind::Dim, None, g.view.level, vec![b, c, at], |e| e.view = Some(g.view.id)));
    }
    // (a thing that does not reach the common line is measured where it was clicked)
    a.doc.follow_dims();
    let loose = |a: &App, i: Id| a.doc.dim_ends(i).iter().any(|e| e.is_empty());
    if ids.iter().any(|i| loose(a, *i)) {
        a.doc.remove(&ids);
        ids.clear();
        for k in 0..n - 1 {
            ids.push(a.put(Kind::Dim, None, g.view.level, vec![p[k], p[k + 1], at], |e| {
                e.view = Some(g.view.id);
                e.flip = axis.x.abs() > 0.999 || axis.y.abs() > 0.999;
            }));
        }
        a.doc.follow_dims();
    }
    if ids.iter().any(|i| loose(a, *i)) {
        return finish_free(a, &ids);
    }
    let set = ids[0];
    for (k, i) in ids.iter().enumerate() {
        a.doc.get_mut(*i).unwrap().set_prop(EQUAL, format!("{}/{}", set, k));
    }
    let was = a.status.clone();
    a.hold_ties();
    if a.doc.get(set).is_some_and(|e| e.prop(EQUAL).is_empty()) {
        return Err(std::mem::replace(&mut a.status, was));
    }
    let each = a.doc.get(set).map(|e| a.doc.dim_value(e)).unwrap_or(0.0);
    a.sel = ids;
    Ok(format!("{} equal spaces of {}. They stay equal when the first or last one moves.", n - 1, fmt_len(each, a.doc.units)))
}
fn finish_free(a: &mut App, ids: &[Id]) -> Out {
    a.doc.remove(ids);
    Err("Each click has to be on a wall, door, column, grid line or level. Nothing was added.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Xf;

    /// Four walls, 3, 2 and 4 m apart, and their plan.
    fn walls() -> (App, Vec<Id>, View) {
        let mut d = Doc::sample();
        d.elems.clear();
        d.grids.clear();
        let v = d.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
        let mut ids = vec![];
        for x in [0.0, 3000.0, 5000.0, 9000.0] {
            let mut w = d.make(Kind::Wall, v.level, None);
            w.pts = vec![p2(mm(x), 0.0), p2(mm(x), mm(4000.0))];
            ids.push(w.id);
            d.elems.push(w);
        }
        (App::with(d, None), ids, v)
    }
    fn at(app: &App, id: Id) -> f64 {
        (app.doc.get(id).unwrap().pts[0].x * 304.8 * 10.0).round() / 10.0
    }
    fn change(app: &mut App, id: Id, by: f64, v: &View) {
        app.push_undo();
        app.xform(&[id], Xf::Move(p2(mm(by), 0.0)), v, true);
        app.doc.follow_dims();
        app.hold_ties();
        app.doc.follow_dims();
    }
    fn dim(app: &mut App, v: &View, a: f64, b: f64) -> Id {
        let id = app.put(Kind::Dim, None, v.level, vec![p2(mm(a), mm(1000.0)), p2(mm(b), mm(1000.0)), p2(mm(a), mm(2000.0))], |e| e.view = Some(v.id));
        app.doc.follow_dims();
        id
    }

    #[test]
    fn a_locked_dimension_keeps_its_length() {
        let (mut app, w, v) = walls();
        let d = dim(&mut app, &v, 0.0, 3000.0);
        app.doc.get_mut(d).unwrap().set_prop(LOCK, mm(3000.0));
        // either end takes the other along
        change(&mut app, w[0], 500.0, &v);
        assert_eq!((at(&app, w[0]), at(&app, w[1])), (500.0, 3500.0));
        change(&mut app, w[1], -700.0, &v);
        assert_eq!((at(&app, w[0]), at(&app, w[1])), (-200.0, 2800.0));
        // in many small steps, as when it is dragged
        app.push_undo();
        for _ in 0..10 {
            app.xform(&[w[1]], Xf::Move(p2(mm(20.0), 0.0)), &v, true);
            app.doc.follow_dims();
            app.hold_ties();
        }
        assert_eq!((at(&app, w[0]), at(&app, w[1])), (0.0, 3000.0));
        // a pinned wall holds both
        app.doc.get_mut(w[0]).unwrap().pinned = true;
        change(&mut app, w[1], 900.0, &v);
        assert_eq!((at(&app, w[0]), at(&app, w[1])), (0.0, 3000.0));
        // with both pinned, and one moved by its numbers, the lock gives way
        app.doc.get_mut(w[1]).unwrap().pinned = true;
        app.doc.get_mut(w[1]).unwrap().pts.iter_mut().for_each(|p| p.x += 1.0);
        app.doc.follow_dims();
        app.hold_ties();
        assert!(app.doc.get(d).unwrap().prop(LOCK).is_empty() && app.status.contains("unlocked"));
    }
    #[test]
    fn a_row_stays_evenly_apart() {
        let (mut app, w, v) = walls();
        let g = Got { pts: [(0.0, 1000.0), (3000.0, 1200.0), (5000.0, 900.0), (9000.0, 1000.0), (4000.0, 3000.0)].iter().map(|p| p2(mm(p.0), mm(p.1))).collect(), view: v.clone(), ..Default::default() };
        app.push_undo();
        let said = equal(&mut app, &g).unwrap();
        assert!(said.contains("3 equal") && said.contains("3000"), "{said}");
        let all = |app: &App| w.iter().map(|i| at(app, *i)).collect::<Vec<_>>();
        assert_eq!(all(&app), [0.0, 3000.0, 6000.0, 9000.0]);
        change(&mut app, w[3], 1500.0, &v);
        assert_eq!(all(&app), [0.0, 3500.0, 7000.0, 10500.0]);
        // one in the middle goes back to its place
        change(&mut app, w[1], 400.0, &v);
        assert_eq!(all(&app), [0.0, 3500.0, 7000.0, 10500.0]);
        // without one of its dimensions the row is free
        let d = app.doc.elems.iter().find(|e| e.prop(EQUAL).ends_with("/1")).unwrap().id;
        app.doc.remove(&[d]);
        change(&mut app, w[1], 400.0, &v);
        assert_eq!(at(&app, w[1]), 3900.0);
        assert!(app.doc.elems.iter().all(|e| e.prop(EQUAL).is_empty()));
        // clicks in empty space add nothing
        let g = Got { pts: [(0.0, 1000.0), (1500.0, 1200.0), (5000.0, 900.0), (4000.0, 3000.0)].iter().map(|p| p2(mm(p.0), mm(p.1))).collect(), view: v, ..Default::default() };
        let n = app.doc.elems.len();
        assert!(equal(&mut app, &g).is_err() && app.doc.elems.len() == n);
    }
    #[test]
    fn a_radius_follows_its_round_thing() {
        let (mut app, _, v) = walls();
        let c = p2(40.0, 40.0);
        let m = app.put(Kind::Floor, None, v.level, crate::kit::round_pts(c, 5.0, 32), |_| {});
        assert!(app.doc.round_at(&v, p2(45.1, 40.0), 0.3).is_some_and(|x| x.0.dist(c) < 1e-9) && app.doc.round_at(&v, p2(42.0, 40.0), 0.3).is_none());
        let d = app.put(Kind::RadDim, Some("Diameter"), v.level, vec![c, c + p2(5.0, 0.0), c + p2(8.0, 0.0)], |e| {
            e.ty = "Diameter".into();
            e.view = Some(v.id);
        });
        app.doc.follow_dims();
        assert!((app.doc.dim_value(app.doc.get(d).unwrap()) - 10.0).abs() < 1e-9);
        app.drive_dim(d, 14.0, false).unwrap();
        assert!((app.doc.rounds_of(app.doc.get(m).unwrap())[0].1 - 7.0).abs() < 1e-9);
        app.xform(&[m], Xf::Move(p2(3.0, 1.0)), &v, true);
        app.doc.follow_dims();
        let e = app.doc.get(d).unwrap();
        assert!(e.pts[0].dist(p2(43.0, 41.0)) < 1e-9 && e.pts[1].dist(p2(50.0, 41.0)) < 1e-9 && e.pts[2].dist(p2(53.0, 41.0)) < 1e-9, "{:?}", e.pts);
        app.doc.remove(&[m]);
        assert_eq!(app.doc.follow_dims().1, 1);
        assert!(app.doc.get(d).is_none());
        // the lamp shade that comes with the program: its radius is a size of its family
        let at = app.doc.add_family(crate::family::start("Lamp", false));
        app.doc.families_follow();
        let f = &app.doc.kit.families[at];
        let (kind, ty) = (f.kind, f.full(&f.types[0]));
        let lamp = app.put(kind, Some(&ty), v.level, vec![c], |_| {});
        app.doc.families_follow();
        let r = app.doc.rounds_of(app.doc.get(lamp).unwrap());
        assert!(r.iter().any(|x| (x.1 - mm(200.0)).abs() < 1e-9 && x.0 == c), "{r:?}");
        let d = app.put(Kind::RadDim, Some("Radial"), v.level, vec![c, c + p2(mm(200.0), 0.0), c + p2(2.0, 0.0)], |e| {
            e.ty = "Radial".into();
            e.view = Some(v.id);
        });
        app.doc.follow_dims();
        assert!(app.drive_dim(d, mm(350.0), false).unwrap().contains("every"));
        assert!((app.doc.dim_value(app.doc.get(d).unwrap()) - mm(350.0)).abs() < 1e-9 && (app.doc.get(lamp).unwrap().w - mm(700.0)).abs() < 1e-4);
        // a narrower one that follows from that size can't be given its own
        let inner = app.put(Kind::RadDim, Some("Radial"), v.level, vec![c, c + p2(mm(350.0 / 3.0), 0.0), c + p2(2.0, 0.0)], |e| e.view = Some(v.id));
        app.doc.follow_dims();
        assert!(app.drive_dim(inner, mm(50.0), false).unwrap_err().contains("family"));
    }
}
