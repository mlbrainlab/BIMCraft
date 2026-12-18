//! Railings by rule: rails at their heights, balusters that repeat in a pattern, and posts at
//! the ends. The rules of a type are a row of the table Railing Types; types that come with a
//! file bring their rows along.
use crate::geom::*;
use crate::model::*;
use crate::render::{hexa, solid_faces, Face, Solid};
use crate::units::*;

pub const TABLE: &str = "Railing Types";
const TOP_RAIL: f64 = 50.0;
const LOWER_RAIL: f64 = 30.0;
/// The most balusters one stretch of railing gets.
const MOST: usize = 1_000;

/// One baluster of a pattern, in mm: its size across and along, its distance from the one
/// before it, and between which heights it stands (none: from the floor to the top rail).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Baluster {
    pub along: f64,
    pub across: f64,
    pub space: f64,
    pub from: Option<f64>,
    pub to: Option<f64>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Left {
    #[default]
    Start,
    End,
    Centre,
    Spread,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    pub top: f64,
    pub rails: Vec<f64>,
    pub balusters: Vec<Baluster>,
    /// from the last baluster of the pattern to its end
    pub end: f64,
    /// the size of the posts at both ends (0: none)
    pub post: f64,
    pub left: Left,
}
fn short(x: f64) -> String {
    format!("{}", (x * 10.0).round() / 10.0)
}
impl Rule {
    /// The row of the table this rule is written as.
    pub fn row(&self, name: &str) -> Vec<String> {
        let one = |b: &Baluster| {
            let mut s = format!("{}x{} @ {}", short(b.along), short(b.across), short(b.space));
            if let Some(x) = b.from {
                s += &format!(" from {}", short(x));
            }
            if let Some(x) = b.to {
                s += &format!(" to {}", short(x));
            }
            s
        };
        let mut l: Vec<String> = self.balusters.iter().map(one).collect();
        if self.end > 0.05 {
            l.push(format!("end {}", short(self.end)));
        }
        let left = match self.left {
            Left::Start => "Beginning",
            Left::End => "End",
            Left::Centre => "Centre",
            Left::Spread => "Spread to fit",
        };
        vec![name.into(), short(self.top), self.rails.iter().map(|x| short(*x)).collect::<Vec<_>>().join(" "), l.join("; "), if self.post > 0.0 { short(self.post) } else { String::new() }, left.into()]
    }
    pub fn read(r: &[String]) -> Option<Rule> {
        let cell = |i: usize| r.get(i).map(|s| s.trim()).unwrap_or("");
        let num = |s: &str| s.trim().parse::<f64>().ok().filter(|x| x.is_finite());
        let mut out = Rule { top: num(cell(1))?, rails: cell(2).split_whitespace().filter_map(num).collect(), post: num(cell(4)).unwrap_or(0.0).max(0.0), ..Default::default() };
        out.left = match cell(5).to_lowercase().chars().next() {
            Some('e') => Left::End,
            Some('c') => Left::Centre,
            Some('s') => Left::Spread,
            _ => Left::Start,
        };
        for part in cell(3).split(';') {
            let w: Vec<&str> = part.split_whitespace().collect();
            let after = |n: &str| w.iter().position(|x| x.eq_ignore_ascii_case(n)).and_then(|i| w.get(i + 1)).and_then(|s| num(s));
            if let Some(x) = after("end") {
                out.end = x.max(0.0);
                continue;
            }
            let Some((a, b)) = w.first().and_then(|s| s.split_once(['x', 'X'])).and_then(|(a, b)| Some((num(a)?, num(b)?))) else { continue };
            out.balusters.push(Baluster { along: a, across: b, space: after("@").unwrap_or(0.0).max(0.0), from: after("from"), to: after("to") });
        }
        Some(out)
    }
    /// Where along a railing the balusters stand: which one of the pattern, and how far (mm).
    pub fn places(&self, len: f64) -> Vec<(usize, f64)> {
        let one: f64 = self.balusters.iter().map(|b| b.space).sum::<f64>() + self.end;
        if self.balusters.is_empty() || one < 1.0 || len <= 0.0 {
            return vec![];
        }
        let (mut n, mut k, mut at) = ((len / one + 1e-9).floor(), 1.0, 0.0);
        match self.left {
            Left::Spread => {
                n = (len / one).round().max(1.0);
                k = len / (n * one);
            }
            Left::End => at = len - n * one,
            Left::Centre => at = (len - n * one) * 0.5,
            Left::Start => {}
        }
        let mut out = vec![];
        // (what is left over at the beginning begins with the pattern's own end)
        for i in 0..=(n as usize).min(MOST) {
            let mut x = at + i as f64 * one * k;
            if matches!(self.left, Left::End | Left::Centre) && i == 0 && at > 1.0 {
                out.push((0, at));
            }
            for (j, b) in self.balusters.iter().enumerate() {
                x += b.space * k;
                if x <= len + 0.5 && out.len() < MOST {
                    out.push((j, x.min(len)));
                }
            }
        }
        out
    }
}
impl Doc {
    pub fn rail_rule(&self, e: &Element) -> Option<Rule> {
        if e.kind != Kind::Railing {
            return None;
        }
        let name = if e.prop("Railing Rule").is_empty() { e.ty.as_str() } else { e.prop("Railing Rule") };
        let t = self.kit.tables.get(TABLE)?;
        t.iter().find(|r| r.first().is_some_and(|n| n == name)).and_then(|r| Rule::read(r))
    }
    /// Keeps a rule as a row of the table, unless there is one of that name.
    pub fn add_rail_rule(&mut self, name: &str, rule: &Rule) {
        let mut t = self.table(TABLE);
        if t.iter().all(|r| r.first().is_none_or(|n| n != name)) {
            t.push(rule.row(name));
            self.kit.tables.insert(TABLE.into(), t);
        }
    }
}
/// The shape of a railing that has a rule.
pub fn shape(doc: &Doc, e: &Element) -> Option<(Vec<Solid>, Vec<Face>)> {
    if e.pts.len() < 2 || e.shape.is_some() {
        return None;
    }
    let r = doc.rail_rule(e)?;
    let (a, b) = (e.pts[0], e.pts[1]);
    let len = a.dist(b);
    if len < 1e-3 {
        return None;
    }
    let d = (b - a).norm();
    let rise = mm(e.num("Rise (mm)", 0.0));
    let z = doc.elev(e.level) + e.off;
    let col = doc.color_of(e);
    // (a railing made higher or lower than its type keeps the rails as far from the top)
    let more = e.h / MM - r.top;
    let (mut solids, mut faces) = (vec![], vec![]);
    let side = |p: P2, w: f64| d.perp() * (mm(w) * 0.5) + p;
    let mut bar = |from: f64, to: f64, w: f64, lo: f64, hi: f64| {
        // between two places along the railing, climbing with it
        let (p, q) = (a + d * from, a + d * to);
        let (zp, zq) = (z + rise * from / len, z + rise * to / len);
        let ring = [side(p, -w), side(q, -w), side(q, w), side(p, w)];
        if rise.abs() < 1e-6 {
            solids.push(Solid { id: e.id, poly: ring.to_vec(), z0: z + mm(lo), z1: z + mm(hi), color: col, alpha: 255 });
        } else {
            let at = |h: f64| [(0, zp), (1, zq), (2, zq), (3, zp)].map(|(i, z)| [ring[i].x, ring[i].y, z + mm(h)]);
            hexa(e.id, col, at(hi), at(lo), &mut faces);
        }
    };
    bar(0.0, len, TOP_RAIL, r.top + more - TOP_RAIL, r.top + more);
    for h in &r.rails {
        let h = (h + more).min(r.top + more - TOP_RAIL);
        if h > LOWER_RAIL {
            bar(0.0, len, LOWER_RAIL, h - LOWER_RAIL, h);
        }
    }
    let mut stand = |at: f64, along: f64, across: f64, lo: f64, hi: f64| {
        let half = (mm(along) * 0.5).min(len * 0.5);
        let at = mm(at).clamp(half, len - half);
        if hi - lo > 1.0 && along > 0.1 {
            bar(at - half, at + half, across.max(1.0), lo, hi);
        }
    };
    let under = r.top + more - TOP_RAIL;
    if r.post > 0.1 {
        stand(0.0, r.post, r.post, 0.0, under);
        stand(len / MM, r.post, r.post, 0.0, under);
    }
    for (j, x) in r.places(len / MM) {
        let b = &r.balusters[j];
        let post = if r.post > 0.1 { r.post * 0.5 + b.along * 0.5 } else { -1.0 };
        if x < post || x > len / MM - post {
            continue;
        }
        stand(x, b.along, b.across, b.from.unwrap_or(0.0), b.to.map(|t| t + more).unwrap_or(under).min(under));
    }
    for s in &solids {
        solid_faces(s, &mut faces);
    }
    Some((solids, faces))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_go_into_the_table_and_come_back() {
        let r = Rule {
            top: 1066.8,
            rails: vec![813.0, 711.0],
            balusters: vec![Baluster { along: 25.0, across: 25.0, space: 0.0, ..Default::default() }, Baluster { along: 400.0, across: 12.0, space: 406.4, from: Some(101.6), to: Some(711.0) }],
            end: 406.4,
            post: 38.1,
            left: Left::Centre,
        };
        assert_eq!(Rule::read(&r.row("Glass")), Some(r.clone()));
        assert!(Rule::read(&["x".into(), "nothing".into()]).is_none());
        let even = Rule { top: 900.0, balusters: vec![Baluster { along: 20.0, across: 20.0, space: 120.0, ..Default::default() }], ..Default::default() };
        let x = |left: Left| Rule { left, ..even.clone() }.places(1000.0).iter().map(|p| p.1.round()).collect::<Vec<_>>();
        assert_eq!(x(Left::Start), [120.0, 240.0, 360.0, 480.0, 600.0, 720.0, 840.0, 960.0]);
        assert_eq!(x(Left::End)[0], 40.0);
        assert_eq!(*x(Left::End).last().unwrap(), 1000.0);
        assert_eq!(x(Left::Centre)[..2], [20.0, 140.0]);
        assert_eq!(x(Left::Spread), [125.0, 250.0, 375.0, 500.0, 625.0, 750.0, 875.0, 1000.0]);
    }
    #[test]
    fn a_railing_follows_its_rule() {
        let mut d = Doc::new(UnitSys::Metric);
        let l = d.levels[0].id;
        let mut e = d.make(Kind::Railing, l, None);
        (e.pts, e.h, e.ty) = (vec![p2(0.0, 0.0), p2(mm(1000.0), 0.0)], mm(900.0), "Mine".into());
        let rule = Rule { top: 900.0, rails: vec![450.0], balusters: vec![Baluster { along: 20.0, across: 20.0, space: 100.0, ..Default::default() }], post: 40.0, ..Default::default() };
        d.add_rail_rule("Mine", &rule);
        let (s, f) = shape(&d, &e).unwrap();
        // the top rail, one below, two posts and nine balusters (the tenth falls on the post)
        assert_eq!((s.len(), f.len()), (2 + 2 + 9, 13 * 6));
        e.set_prop("Rise (mm)", 500);
        let (s, f) = shape(&d, &e).unwrap();
        assert_eq!((s.len(), f.len()), (0, 13 * 6));
        assert!(f.iter().flat_map(|f| &f.pts).any(|p| (p[2] - mm(1400.0)).abs() < 1e-6));
    }
}
