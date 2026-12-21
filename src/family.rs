//! Families made here: a component with named sizes, types that give those sizes values, and
//! shapes whose every measure can be a sum of them. Placed elements follow their family.
use crate::geom::*;
use crate::kit::convex_parts;
use crate::model::*;
use crate::script::number;
use crate::units::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{Hash, Hasher};

pub type Names = BTreeMap<String, f64>;
type V3 = [f64; 3];
/// A corner, across and along; each a number or a sum of named sizes.
pub type Corner = [String; 2];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum What {
    #[default]
    Length,
    Number,
    YesNo,
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Param {
    pub name: String,
    pub what: What,
    /// worked out from others; empty when the types give its value
    pub formula: String,
    /// every placed one can have its own value
    pub each: bool,
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FamType {
    pub name: String,
    pub values: BTreeMap<String, String>,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Outline {
    /// width and depth around the middle
    Rect(String, String),
    /// its radius
    Circle(String),
    Points(Vec<Corner>),
}
impl Default for Outline {
    fn default() -> Self {
        Outline::Rect("500".into(), "500".into())
    }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Body {
    /// an outline and how far it is pulled
    Extrusion(Outline, String),
    /// from one outline to another, and how far apart they are
    Blend(Outline, Outline, String),
    /// an outline beside an upright axis (distance from it, height), and how many degrees round
    Revolve(Outline, String),
    /// an outline (to the side, up) led along a path on the ground; whether the path is closed
    Sweep(Outline, Vec<Corner>, bool),
    /// the same, changing into a second outline on the way
    SweptBlend(Outline, Outline, Vec<Corner>),
    /// another family of the project: its name, its type, and sums for those of its sizes
    /// that this one sets
    Nested(String, String, BTreeMap<String, String>),
}
/// A line or area of a plan symbol.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Draw {
    /// corners, and whether the last joins the first
    Lines(Vec<Corner>, bool),
    Rect(String, String),
    Circle(String),
    /// its radius, and the degrees where it begins and ends (0 to the right, 90 to the back)
    Arc(String, String, String),
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    pub draw: Draw,
    pub at: Corner,
    pub turn: String,
    pub show: String,
    pub pen: u8,
    pub dash: bool,
    pub fill: Option<[u8; 3]>,
}
impl Default for Mark {
    fn default() -> Self {
        Mark { draw: Draw::Lines(vec![], false), at: Default::default(), turn: String::new(), show: String::new(), pen: 1, dash: false, fill: None }
    }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Form {
    pub name: String,
    pub body: Body,
    /// takes away from the solid shapes before it in the list instead of adding
    pub void: bool,
    pub color: Option<[u8; 3]>,
    pub glass: bool,
    /// shown when this is not 0 (empty: always)
    pub show: String,
    pub at: [String; 3],
    /// turned by this many degrees, seen from above
    pub turn: String,
    /// which way it is pulled: 0 up, 1 to the back, 2 to the right
    pub way: u8,
    pub copies: String,
    pub step: [String; 3],
}
impl Default for Form {
    fn default() -> Self {
        Form { name: "Shape".into(), body: Body::Extrusion(Outline::default(), "500".into()), void: false, color: None, glass: false, show: String::new(), at: Default::default(), turn: String::new(), way: 0, copies: String::new(), step: Default::default() }
    }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Family {
    pub id: Id,
    pub name: String,
    pub kind: Kind,
    /// plain numbers are feet rather than millimetres
    pub feet: bool,
    pub params: Vec<Param>,
    pub types: Vec<FamType>,
    pub forms: Vec<Form>,
    /// its symbol in plans; empty: the shape seen from above
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub plan: Vec<Mark>,
    /// the shape seen from above is drawn under the symbol
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub both: bool,
    /// only in a file of its own: the families inside it
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inside: Vec<Family>,
}
impl Default for Family {
    fn default() -> Self {
        Family { id: 0, name: "Family".into(), kind: Kind::Furniture, feet: false, params: vec![], types: vec![FamType { name: "Standard".into(), ..Default::default() }], forms: vec![], plan: vec![], both: false, inside: vec![] }
    }
}
/// How deep families may stand inside one another.
const DEEP_MOST: usize = 6;
/// A closed solid of a family with its own colour, and whether it is glass.
type Piece = (Faces, Option<[u8; 3]>, bool);

/// The categories a family can belong to.
pub const KINDS: [Kind; 12] = [Kind::Furniture, Kind::Door, Kind::Window, Kind::Plumbing, Kind::Light, Kind::ElecFixture, Kind::ElecEquip, Kind::MechEquip, Kind::AirTerminal, Kind::Sprinkler, Kind::SiteComp, Kind::Generic];
/// A size doors and windows can use: how thick the wall around them is.
pub const WALL: &str = "Wall Thickness";
const COPIES_MOST: f64 = 200.0;
const FACES_MOST: usize = 20_000;
/// The most faces a shape may have where others are cut out of it.
const CUT_MOST: usize = 1_500;
/// Corners of a whole circle.
const ROUND: usize = 32;

// ---------- sums ----------
/// Writes lengths with units (`3' 6 1/2"`, `900 mm`, `2.4 m`) as plain numbers of the family's unit.
fn plain(text: &str, feet: bool) -> String {
    let c: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let blank = |mut i: usize| {
        while i < c.len() && c[i] == ' ' {
            i += 1;
        }
        i
    };
    let digits = |mut i: usize| {
        let s = i;
        while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
            i += 1;
        }
        (i > s).then(|| (c[s..i].iter().collect::<String>().parse::<f64>().unwrap_or(f64::NAN), i))
    };
    // inches with a fraction, up to their mark
    let inches = |i: usize| -> Option<(f64, usize)> {
        let (mut x, mut i) = digits(blank(i))?;
        if c.get(i) == Some(&'/') {
            let (d, j) = digits(i + 1)?;
            (x, i) = (x / d, j);
        } else if let Some((n, j)) = digits(blank(i)).filter(|(_, j)| c.get(*j) == Some(&'/')) {
            let (d, k) = digits(j + 1)?;
            (x, i) = (x + n / d, k);
        }
        let i = blank(i);
        (c.get(i) == Some(&'"')).then_some((x, i + 1))
    };
    let mut i = 0;
    while i < c.len() {
        let word = i > 0 && (c[i - 1].is_alphanumeric() || c[i - 1] == '_');
        let start = c[i].is_ascii_digit() || c[i] == '.';
        if word || !start {
            out.push(c[i]);
            i += 1;
            continue;
        }
        let foot = if feet { 1.0 } else { 304.8 };
        if let Some((x, j)) = inches(i) {
            out += &format!("({})", x / 12.0 * foot);
            i = j;
            continue;
        }
        let Some((x, j)) = digits(i) else { break };
        let k = blank(j);
        if c.get(k) == Some(&'\'') {
            let dash = blank(k + 1);
            let more = inches(if c.get(dash) == Some(&'-') { dash + 1 } else { k + 1 });
            let (add, end) = more.unwrap_or((0.0, k + 1));
            out += &format!("({})", (x + add / 12.0) * foot);
            i = end;
            continue;
        }
        let unit = |w: &str| c[k..].starts_with(&w.chars().collect::<Vec<_>>()) && !c.get(k + w.len()).is_some_and(|x| x.is_alphanumeric());
        if let Some((w, size)) = [("mm", 1.0), ("cm", 10.0), ("m", 1000.0)].into_iter().find(|(w, _)| unit(w)) {
            out += &format!("({})", x * size / 304.8 * foot);
            i = k + w.len();
            continue;
        }
        out.extend(&c[i..j]);
        i = j;
    }
    out
}
/// The first problem found is told in plain words.
pub type Said<T> = Result<T, String>;

pub fn good_name(name: &str) -> bool {
    let n = name.trim();
    n == name && n.chars().next().is_some_and(|c| c.is_alphabetic()) && n.chars().all(|c| c.is_alphanumeric() || c == ' ' || c == '_') && !["mm", "cm", "m", "pi", "if", "and", "or", "not", "min", "max", "round", "roundup", "rounddown", "sqrt", "abs", "sin", "cos", "tan", "yes", "no"].contains(&n.to_lowercase().as_str()) && n != WALL
}
/// Puts another name in place of a name in a sum, where it stands as a whole.
pub fn rename_in(text: &str, names: &[String], from: &str, to: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let part = |x: char| x.is_alphanumeric() || x == '_';
    while i < c.len() {
        if i > 0 && part(c[i - 1]) && part(c[i]) {
            out.push(c[i]);
            i += 1;
            continue;
        }
        // (the longest name that fits here, as the sums are read)
        let best = names.iter().filter(|n| {
            let w: Vec<char> = n.chars().collect();
            !w.is_empty() && c[i..].starts_with(&w) && !c.get(i + w.len()).is_some_and(|x| part(*x))
        }).max_by_key(|n| n.chars().count());
        match best {
            Some(n) => {
                out += if n == from { to } else { n };
                i += n.chars().count();
            }
            None => {
                out.push(c[i]);
                i += 1;
            }
        }
    }
    out
}

// ---------- solids ----------
type Faces = Vec<Vec<V3>>;
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn far(a: V3, b: V3) -> f64 {
    dot(sub(a, b), sub(a, b)).sqrt()
}
fn mix(a: V3, b: V3, t: f64) -> V3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
/// The direction a face looks; nothing for one without a size.
fn facing(p: &[V3]) -> Option<V3> {
    let mut n = [0.0; 3];
    for i in 0..p.len() {
        let c = cross(sub(p[i], p[0]), sub(p[(i + 1) % p.len()], p[0]));
        n = [n[0] + c[0], n[1] + c[1], n[2] + c[2]];
    }
    let l = dot(n, n).sqrt();
    (l > 1e-12).then(|| [n[0] / l, n[1] / l, n[2] / l])
}
/// The volume inside closed faces (negative when they look inwards).
pub fn volume(f: &[Vec<V3>]) -> f64 {
    f.iter().flat_map(|p| (2..p.len()).map(move |i| dot(p[0], cross(p[i - 1], p[i])) / 6.0)).sum()
}
/// Adds a face: without doubled corners, in flat pieces.
fn put(out: &mut Faces, pts: &[V3]) {
    let mut p: Vec<V3> = vec![];
    for q in pts {
        if p.last().is_none_or(|l| far(*l, *q) > 1e-7) {
            p.push(*q);
        }
    }
    while p.len() > 1 && far(p[0], p[p.len() - 1]) <= 1e-7 {
        p.pop();
    }
    let Some(n) = facing(&p).filter(|_| p.len() >= 3) else { return };
    if p.iter().all(|q| dot(sub(*q, p[0]), n).abs() < 1e-6) {
        out.push(p);
    } else {
        for i in 2..p.len() {
            put(out, &[p[0], p[i - 1], p[i]]);
        }
    }
}
/// Walls between outlines that have equally many corners, one after another.
fn walls(out: &mut Faces, rings: &[Vec<V3>], round: bool) {
    let n = rings.len();
    for i in 0..if round { n } else { n - 1 } {
        let (a, b) = (&rings[i], &rings[(i + 1) % n]);
        for k in 0..a.len() {
            let j = (k + 1) % a.len();
            put(out, &[a[k], a[j], b[j], b[k]]);
        }
    }
}
fn lid(out: &mut Faces, outline: &[P2], up: bool, at: &dyn Fn(P2) -> V3) {
    for mut part in convex_parts(outline) {
        if !up {
            part.reverse();
        }
        let p: Vec<V3> = part.into_iter().map(at).collect();
        put(out, &p);
    }
}
fn turned_out(mut f: Faces) -> Faces {
    if volume(&f) < 0.0 {
        f.iter_mut().for_each(|p| p.reverse());
    }
    f
}
/// Two outlines with equally many corners each, so that walls can stand between them.
fn matched(a: &[P2], b: &[P2]) -> (Vec<P2>, Vec<P2>) {
    if a.len() == b.len() {
        return (a.to_vec(), b.to_vec());
    }
    // how far round each corner is, and the point that far round
    let rounds = |p: &[P2]| -> (Vec<f64>, f64) {
        let mut at = vec![0.0];
        for i in 0..p.len() {
            at.push(at[i] + p[i].dist(p[(i + 1) % p.len()]));
        }
        let all = at[p.len()];
        (at.iter().map(|x| x / all).collect(), all)
    };
    let (ra, rb) = (rounds(a).0, rounds(b).0);
    let point = |p: &[P2], r: &[f64], t: f64| {
        let t = t.rem_euclid(1.0);
        let i = (0..p.len()).rev().find(|i| r[*i] <= t + 1e-12).unwrap_or(0);
        p[i].lerp(p[(i + 1) % p.len()], ((t - r[i]) / (r[i + 1] - r[i]).max(1e-12)).clamp(0.0, 1.0))
    };
    // the second begins where it lies in the same direction as the first corner of the first
    let (ca, cb) = (poly_centroid(a), poly_centroid(b));
    let want = (a[0] - ca).norm();
    let from = (0..720).map(|i| i as f64 / 720.0).max_by(|x, y| (point(b, &rb, *x) - cb).norm().dot(want).total_cmp(&(point(b, &rb, *y) - cb).norm().dot(want))).unwrap_or(0.0);
    let from = rb.iter().copied().find(|r| (r - from).abs() < 1.0 / 400.0).unwrap_or(from);
    let mut t: Vec<f64> = ra[..a.len()].iter().copied().chain(rb[..b.len()].iter().map(|r| (r - from).rem_euclid(1.0))).collect();
    t.sort_by(f64::total_cmp);
    t.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    (t.iter().map(|x| point(a, &ra, *x)).collect(), t.iter().map(|x| point(b, &rb, x + from)).collect())
}

/// One half of space, what is in front of it and behind it.
#[derive(Default)]
struct Split {
    plane: Option<(V3, f64)>,
    here: Faces,
    front: Option<Box<Split>>,
    back: Option<Box<Split>>,
}
const FLAT: f64 = 1e-6;
impl Split {
    fn of(f: Faces) -> Split {
        let mut s = Split::default();
        s.add(f);
        s
    }
    /// Sorts a face to the sides of the plane, cut in two where it passes through it.
    fn sort(plane: (V3, f64), p: Vec<V3>, same: &mut Faces, other: &mut Faces, front: &mut Faces, back: &mut Faces) {
        let side: Vec<i8> = p.iter().map(|q| dot(*q, plane.0) - plane.1).map(|d| if d > FLAT { 1 } else if d < -FLAT { -1 } else { 0 }).collect();
        match (side.contains(&1), side.contains(&-1)) {
            (false, false) => if facing(&p).is_some_and(|n| dot(n, plane.0) > 0.0) { same.push(p) } else { other.push(p) },
            (true, false) => front.push(p),
            (false, true) => back.push(p),
            _ => {
                let (mut f, mut b) = (vec![], vec![]);
                for i in 0..p.len() {
                    let j = (i + 1) % p.len();
                    if side[i] >= 0 {
                        f.push(p[i]);
                    }
                    if side[i] <= 0 {
                        b.push(p[i]);
                    }
                    if side[i] * side[j] < 0 {
                        let (a, c) = (dot(p[i], plane.0) - plane.1, dot(p[j], plane.0) - plane.1);
                        let q = mix(p[i], p[j], a / (a - c));
                        f.push(q);
                        b.push(q);
                    }
                }
                for (l, part) in [(front, f), (back, b)] {
                    if part.len() >= 3 && facing(&part).is_some() {
                        l.push(part);
                    }
                }
            }
        }
    }
    fn add(&mut self, f: Faces) {
        let Some(first) = f.first() else { return };
        if self.plane.is_none() {
            self.plane = facing(first).map(|n| (n, dot(n, first[0])));
        }
        let Some(plane) = self.plane else { return };
        let (mut same, mut other, mut front, mut back) = (vec![], vec![], vec![], vec![]);
        for p in f {
            Self::sort(plane, p, &mut same, &mut other, &mut front, &mut back);
        }
        self.here.extend(same);
        self.here.extend(other);
        if !front.is_empty() {
            self.front.get_or_insert_with(Default::default).add(front);
        }
        if !back.is_empty() {
            self.back.get_or_insert_with(Default::default).add(back);
        }
    }
    fn turn(&mut self) {
        self.here.iter_mut().for_each(|p| p.reverse());
        if let Some((n, w)) = &mut self.plane {
            *n = [-n[0], -n[1], -n[2]];
            *w = -*w;
        }
        for s in [&mut self.front, &mut self.back].into_iter().flatten() {
            s.turn();
        }
        std::mem::swap(&mut self.front, &mut self.back);
    }
    /// What of these faces lies outside this solid.
    fn outside(&self, f: Faces) -> Faces {
        let Some(plane) = self.plane else { return f };
        let (mut same, mut other, mut front, mut back) = (vec![], vec![], vec![], vec![]);
        for p in f {
            Self::sort(plane, p, &mut same, &mut other, &mut front, &mut back);
        }
        front.extend(same);
        back.extend(other);
        let mut out = match &self.front {
            Some(s) => s.outside(front),
            None => front,
        };
        if let Some(s) = &self.back {
            out.extend(s.outside(back));
        }
        out
    }
    fn clip(&mut self, by: &Split) {
        self.here = by.outside(std::mem::take(&mut self.here));
        for s in [&mut self.front, &mut self.back].into_iter().flatten() {
            s.clip(by);
        }
    }
    fn all(self, out: &mut Faces) {
        out.extend(self.here);
        for s in [self.front, self.back].into_iter().flatten() {
            s.all(out);
        }
    }
}
/// A solid with another taken out of it.
fn without(a: Faces, b: Faces) -> Faces {
    let (mut a, mut b) = (Split::of(a), Split::of(b));
    a.turn();
    a.clip(&b);
    b.clip(&a);
    b.turn();
    b.clip(&a);
    b.turn();
    let mut rest = vec![];
    b.all(&mut rest);
    a.add(rest);
    a.turn();
    let mut out = vec![];
    a.all(&mut out);
    out
}
/// A side where a rounded surface goes on, and the way the next piece of it looks.
type Soft = ([V3; 2], V3);
/// The sides of each face that are real edges: not where the surface goes on beyond them.
/// Beside them, the sides where it goes on in a slightly other direction.
fn real_edges(f: &[Vec<V3>]) -> Vec<(Vec<[V3; 2]>, Vec<Soft>)> {
    let n: Vec<V3> = f.iter().map(|p| facing(p).unwrap_or([0.0; 3])).collect();
    let boxes: Vec<(V3, V3)> = f.iter().map(|p| p.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), q| (std::array::from_fn(|k| lo[k].min(q[k] - 1e-4)), std::array::from_fn(|k| hi[k].max(q[k] + 1e-4))))).collect();
    let meet = |a: usize, b: usize| (0..3).all(|k| boxes[a].0[k] <= boxes[b].1[k] && boxes[b].0[k] <= boxes[a].1[k]);
    (0..f.len())
        .map(|i| {
            let near: Vec<usize> = (0..f.len()).filter(|j| *j != i && dot(n[i], n[*j]) > 0.94 && meet(i, *j)).collect();
            let (mut out, mut soft) = (vec![], vec![]);
            for k in 0..f[i].len() {
                let (a, b) = (f[i][k], f[i][(k + 1) % f[i].len()]);
                let len = far(a, b);
                if len < 1e-7 {
                    continue;
                }
                let d = sub(b, a).map(|x| x / len);
                let mut rest: Vec<(f64, f64)> = vec![(0.0, len)];
                for j in &near {
                    for m in 0..f[*j].len() {
                        let (p, q) = (f[*j][m], f[*j][(m + 1) % f[*j].len()]);
                        let (s, t) = (dot(sub(p, a), d), dot(sub(q, a), d));
                        let on = |p: V3, s: f64| far(p, [a[0] + d[0] * s, a[1] + d[1] * s, a[2] + d[2] * s]) < 1e-5;
                        if !on(p, s) || !on(q, t) {
                            continue;
                        }
                        let (s, t) = (s.min(t), s.max(t));
                        let (x, y) = (s.max(0.0), t.min(len));
                        if y - x > 1e-5 && dot(n[i], n[*j]) < 0.99999 {
                            soft.push(([mix(a, b, x / len), mix(a, b, y / len)], n[*j]));
                        }
                        rest = rest.into_iter().flat_map(|(x, y)| [(x, y.min(s)), (x.max(t), y)]).filter(|(x, y)| y - x > 1e-5).collect();
                    }
                }
                out.extend(rest.into_iter().map(|(x, y)| [mix(a, b, x / len), mix(a, b, y / len)]));
            }
            (out, soft)
        })
        .collect()
}

impl Outline {
    pub fn points(&self, f: &Family, n: &Names) -> Said<Vec<P2>> {
        let p = match self {
            Outline::Rect(w, d) => {
                let (w, d) = (f.length(w, n)? * 0.5, f.length(d, n)? * 0.5);
                if w <= 1e-6 || d <= 1e-6 {
                    return Err("a rectangle needs a width and a depth above zero".into());
                }
                vec![p2(-w, -d), p2(w, -d), p2(w, d), p2(-w, d)]
            }
            Outline::Circle(r) => {
                let r = f.length(r, n)?;
                if r <= 1e-6 {
                    return Err("a circle needs a radius above zero".into());
                }
                crate::kit::round_pts(p2(0.0, 0.0), r, ROUND)
            }
            Outline::Points(l) => {
                let mut p: Vec<P2> = vec![];
                for c in l {
                    let q = p2(f.length(&c[0], n)?, f.length(&c[1], n)?);
                    if p.last().is_none_or(|l| l.dist(q) > 1e-6) {
                        p.push(q);
                    }
                }
                while p.len() > 1 && p[0].dist(p[p.len() - 1]) <= 1e-6 {
                    p.pop();
                }
                p
            }
        };
        if p.len() < 3 || poly_area(&p).abs() < 1e-9 {
            return Err("an outline needs at least three corners that are not on one line".into());
        }
        for i in 0..p.len() {
            for j in i + 2..p.len() {
                if i == 0 && j == p.len() - 1 {
                    continue;
                }
                if let Some((_, t, u)) = line_isect(p[i], p[i + 1], p[j], p[(j + 1) % p.len()]) {
                    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                        return Err("the sides of an outline cross each other".into());
                    }
                }
            }
        }
        Ok(ccw(p))
    }
    fn sums(&mut self) -> Vec<&mut String> {
        match self {
            Outline::Rect(a, b) => vec![a, b],
            Outline::Circle(a) => vec![a],
            Outline::Points(l) => l.iter_mut().flatten().collect(),
        }
    }
}
impl Form {
    /// Every sum of the form.
    fn sums(&mut self) -> Vec<&mut String> {
        let mut l: Vec<&mut String> = match &mut self.body {
            Body::Extrusion(o, h) | Body::Revolve(o, h) => o.sums().into_iter().chain([h]).collect(),
            Body::Blend(a, b, h) => a.sums().into_iter().chain(b.sums()).chain([h]).collect(),
            Body::Sweep(o, p, _) => o.sums().into_iter().chain(p.iter_mut().flatten()).collect(),
            Body::SweptBlend(a, b, p) => a.sums().into_iter().chain(b.sums()).chain(p.iter_mut().flatten()).collect(),
            Body::Nested(_, _, own) => own.values_mut().collect(),
        };
        l.extend([&mut self.show, &mut self.turn, &mut self.copies]);
        l.extend(self.at.iter_mut());
        l.extend(self.step.iter_mut());
        l
    }
}
impl Mark {
    fn sums(&mut self) -> Vec<&mut String> {
        let mut l: Vec<&mut String> = match &mut self.draw {
            Draw::Lines(l, _) => l.iter_mut().flatten().collect(),
            Draw::Rect(a, b) => vec![a, b],
            Draw::Circle(r) => vec![r],
            Draw::Arc(a, b, c) => vec![a, b, c],
        };
        l.extend(self.at.iter_mut());
        l.extend([&mut self.turn, &mut self.show]);
        l
    }
}

impl Family {
    /// The names of the families right inside this one.
    pub fn nested(&self) -> impl Iterator<Item = &String> {
        self.forms.iter().filter_map(|f| if let Body::Nested(n, _, _) = &f.body { Some(n) } else { None })
    }
    /// Whether another family stands somewhere inside this one (or is this one).
    pub fn holds(&self, name: &str, all: &[Family]) -> bool {
        fn look(f: &Family, name: &str, all: &[Family], seen: &mut BTreeSet<String>) -> bool {
            f.name == name || f.nested().any(|n| n == name || (seen.insert(n.clone()) && all.iter().find(|x| x.name == *n).is_some_and(|x| look(x, name, all, seen))))
        }
        look(self, name, all, &mut BTreeSet::new())
    }
    /// All that decides what it looks like, besides the values of its sizes.
    fn ways(&self, all: &[Family]) -> String {
        let mut out = format!("{:?}{}{:?}{}", self.forms, self.feet, self.plan, self.both);
        let mut seen = BTreeSet::from([self.name.clone()]);
        let mut wait: Vec<String> = self.nested().cloned().collect();
        while let Some(n) = wait.pop() {
            if seen.insert(n.clone()) {
                if let Some(f) = all.iter().find(|f| f.name == n) {
                    out += &format!("{n}{:?}{:?}{:?}{}", f.forms, f.params, f.types, f.feet);
                    wait.extend(f.nested().cloned());
                }
            }
        }
        out
    }
    /// Its plan symbol with the named sizes worked out, in feet.
    pub fn marks(&self, n: &Names) -> Said<Vec<PlanMark>> {
        let mut out = vec![];
        for (i, k) in self.plan.iter().enumerate() {
            let one = || -> Said<Option<PlanMark>> {
                if !k.show.trim().is_empty() && self.sum(&k.show, n)? == 0.0 {
                    return Ok(None);
                }
                let (mut pts, closed) = match &k.draw {
                    Draw::Lines(l, round) => {
                        let mut p = vec![];
                        for c in l {
                            p.push(p2(self.length(&c[0], n)?, self.length(&c[1], n)?));
                        }
                        if p.len() < 2 {
                            return Err("a line needs two points".into());
                        }
                        let round = *round && p.len() > 2;
                        (p, round)
                    }
                    Draw::Rect(w, d) => (Outline::Rect(w.clone(), d.clone()).points(self, n)?, true),
                    Draw::Circle(r) => {
                        let r = self.length(r, n)?;
                        if r <= 1e-6 {
                            return Err("a circle needs a radius above zero".into());
                        }
                        (crate::kit::round_pts(p2(0.0, 0.0), r, 48), true)
                    }
                    Draw::Arc(r, a, b) => {
                        let (r, a, b) = (self.length(r, n)?, self.sum(a, n)?, self.sum(b, n)?);
                        if r.abs() <= 1e-6 || (b - a).abs() < 1e-3 {
                            return Err("an arc needs a radius, and two different angles".into());
                        }
                        let b = b.clamp(a - 360.0, a + 360.0);
                        let m = ((b - a).abs() / 7.5).ceil().max(2.0);
                        ((0..=m as usize).map(|i| (a + (b - a) * i as f64 / m).to_radians()).map(|t| p2(r * t.cos(), r * t.sin())).collect(), false)
                    }
                };
                let at = p2(self.length(&k.at[0], n)?, self.length(&k.at[1], n)?);
                let turn = self.sum(&k.turn, n)?.to_radians();
                pts.iter_mut().for_each(|p| *p = at + p.rot(turn));
                Ok(Some(PlanMark { pts: pts.into_iter().map(|p| [p.x, p.y]).collect(), closed, pen: k.pen.clamp(1, 16), dash: k.dash, fill: k.fill, levels: 0 }))
            };
            out.extend(one().map_err(|e| format!("Plan symbol, part {}: {e}.", i + 1))?);
        }
        Ok(out)
    }
    /// One of its units in feet.
    pub fn unit(&self) -> f64 {
        if self.feet { 1.0 } else { MM }
    }
    pub fn full(&self, t: &FamType) -> String {
        format!("{} : {}", self.name, t.name)
    }
    /// A sum, in the family's own unit.
    pub fn sum(&self, text: &str, n: &Names) -> Said<f64> {
        let t = text.trim();
        match t.to_lowercase().as_str() {
            "" | "no" => return Ok(0.0),
            "yes" => return Ok(1.0),
            _ => {}
        }
        number(&plain(t, self.feet), n).ok_or(format!("\"{t}\" can't be worked out: check the names in it"))
    }
    /// A sum that is a length, in feet.
    fn length(&self, text: &str, n: &Names) -> Said<f64> {
        let x = self.sum(text, n)? * self.unit();
        if x.abs() > 3300.0 { Err(format!("\"{}\" gives more than a kilometre", text.trim())) } else { Ok(x) }
    }
    /// The value of every named size for one of its types, with what a placed one has of its own.
    pub fn values(&self, ty: usize, own: &BTreeMap<String, String>, wall: f64) -> Said<Names> {
        let t = self.types.get(ty).ok_or("it has no types")?;
        let mut n = Names::new();
        if self.kind.geo() == Geo::Hosted {
            n.insert(WALL.into(), wall / self.unit());
        }
        for p in self.params.iter().filter(|p| p.formula.trim().is_empty()) {
            let text = own.get(&p.name).filter(|v| p.each && !v.trim().is_empty()).or_else(|| t.values.get(&p.name)).map(|s| s.as_str()).unwrap_or("");
            // (a value is a number, not a sum of other sizes: those belong in a formula)
            n.insert(p.name.clone(), self.sum(text, &Names::new()).map_err(|_| format!("the value \"{text}\" of {} is not a number", p.name))?);
        }
        let mut left: Vec<&Param> = self.params.iter().filter(|p| !p.formula.trim().is_empty()).collect();
        while !left.is_empty() {
            let was = left.len();
            left.retain(|p| match self.sum(&p.formula, &n) {
                Ok(x) => {
                    n.insert(p.name.clone(), x);
                    false
                }
                Err(_) => true,
            });
            if left.len() == was {
                return Err(format!("the formula \"{}\" of {} can't be worked out", left[0].formula, left[0].name));
            }
        }
        Ok(n)
    }
    fn faces_of(&self, f: &Form, n: &Names) -> Said<Faces> {
        let mut out: Faces = vec![];
        let path = |l: &[Corner]| -> Said<Vec<P2>> {
            let mut p: Vec<P2> = vec![];
            for c in l {
                let q = p2(self.length(&c[0], n)?, self.length(&c[1], n)?);
                if p.last().is_none_or(|l| l.dist(q) > 1e-6) {
                    p.push(q);
                }
            }
            if p.len() < 2 { Err("a path needs at least two points".into()) } else { Ok(p) }
        };
        match &f.body {
            Body::Extrusion(o, h) => {
                let (o, h) = (o.points(self, n)?, self.length(h, n)?);
                if h.abs() < 1e-6 {
                    return Err("it is pulled by nothing".into());
                }
                let ring = |z: f64| o.iter().map(|p| [p.x, p.y, z]).collect::<Vec<V3>>();
                walls(&mut out, &[ring(0.0), ring(h)], false);
                lid(&mut out, &o, false, &|p| [p.x, p.y, 0.0]);
                lid(&mut out, &o, true, &|p| [p.x, p.y, h]);
            }
            Body::Blend(a, b, h) => {
                let (a, b, h) = (a.points(self, n)?, b.points(self, n)?, self.length(h, n)?);
                if h.abs() < 1e-6 {
                    return Err("its two outlines are at the same height".into());
                }
                let (p, q) = matched(&a, &b);
                walls(&mut out, &[p.iter().map(|p| [p.x, p.y, 0.0]).collect(), q.iter().map(|p| [p.x, p.y, h]).collect()], false);
                lid(&mut out, &a, false, &|p| [p.x, p.y, 0.0]);
                lid(&mut out, &b, true, &|p| [p.x, p.y, h]);
            }
            Body::Revolve(o, turn) => {
                let o = o.points(self, n)?;
                if o.iter().any(|p| p.x < -1e-6) {
                    return Err("the outline crosses the axis it is turned about (distances must not be below zero)".into());
                }
                let deg = if turn.trim().is_empty() { 360.0 } else { self.sum(turn, n)? };
                if deg.abs() < 0.1 {
                    return Err("it is turned by nothing".into());
                }
                let deg = deg.clamp(-360.0, 360.0);
                let round = deg.abs() > 359.99;
                let steps = ((deg.abs() / 360.0 * ROUND as f64).ceil() as usize).max(if round { 3 } else { 1 });
                let at = |p: P2, a: f64| [p.x.max(0.0) * a.cos(), p.x.max(0.0) * a.sin(), p.y];
                let angle = |i: usize| (deg * i as f64 / steps as f64).to_radians();
                let rings: Vec<Vec<V3>> = (0..if round { steps } else { steps + 1 }).map(|i| o.iter().map(|p| at(*p, angle(i))).collect()).collect();
                walls(&mut out, &rings, round);
                if !round {
                    lid(&mut out, &o, false, &|p| at(p, 0.0));
                    lid(&mut out, &o, true, &|p| at(p, angle(steps)));
                }
            }
            Body::Sweep(..) | Body::SweptBlend(..) => {
                let (a, b, mut line, round) = match &f.body {
                    Body::Sweep(o, p, round) => (o.points(self, n)?, None, path(p)?, *round),
                    Body::SweptBlend(a, b, p) => (a.points(self, n)?, Some(b.points(self, n)?), path(p)?, false),
                    _ => return Ok(out),
                };
                if round && line.len() > 2 && line[0].dist(line[line.len() - 1]) < 1e-6 {
                    line.pop();
                }
                let round = round && line.len() > 2;
                let (p, q) = match &b {
                    Some(b) => matched(&a, b),
                    None => (a.clone(), a.clone()),
                };
                let m = line.len();
                let all: f64 = line.windows(2).map(|w| w[0].dist(w[1])).sum();
                let mut gone = 0.0;
                let mut rings: Vec<Vec<V3>> = vec![];
                for i in 0..m {
                    if i > 0 {
                        gone += line[i - 1].dist(line[i]);
                    }
                    let into = (i > 0 || round).then(|| (line[i] - line[(i + m - 1) % m]).norm());
                    let on = (i + 1 < m || round).then(|| (line[(i + 1) % m] - line[i]).norm());
                    let (x, y) = (into.or(on).unwrap_or(p2(1.0, 0.0)), on.or(into).unwrap_or(p2(1.0, 0.0)));
                    // to the right of the path, cut half and half at a corner
                    let side = (x.perp() + y.perp()) * -0.5;
                    let l2 = side.dot(side);
                    if l2 < 0.02 {
                        return Err("the path turns back on itself".into());
                    }
                    let side = side * (1.0 / l2);
                    let t = gone / all;
                    rings.push(p.iter().zip(&q).map(|(p, q)| p.lerp(*q, t)).map(|c| [line[i].x + side.x * c.x, line[i].y + side.y * c.x, c.y]).collect());
                }
                walls(&mut out, &rings, round);
                if !round {
                    let (d0, d1) = ((line[1] - line[0]).norm(), (line[m - 1] - line[m - 2]).norm());
                    let put_lid = |out: &mut Faces, o: &[P2], up: bool, i: usize, d: P2| {
                        let at = line[i];
                        lid(out, o, up, &|c| [at.x - d.perp().x * c.x, at.y - d.perp().y * c.x, c.y]);
                    };
                    put_lid(&mut out, &a, false, 0, d0);
                    put_lid(&mut out, b.as_ref().unwrap_or(&a), true, m - 1, d1);
                }
            }
            // (put together in `pieces`)
            Body::Nested(..) => {}
        }
        self.set_down(f, n, &mut out)?;
        Ok(turned_out(out))
    }
    /// The way a form is pulled, then its turn and place.
    fn set_down(&self, f: &Form, n: &Names, out: &mut Faces) -> Said<()> {
        let turn = self.sum(&f.turn, n)?.to_radians();
        let at = [self.length(&f.at[0], n)?, self.length(&f.at[1], n)?, self.length(&f.at[2], n)?];
        let (s, c) = turn.sin_cos();
        // (another family stands upright as it is)
        let way = if matches!(f.body, Body::Nested(..)) { 0 } else { f.way };
        for p in out.iter_mut().flatten() {
            let q = match way {
                1 => [p[0], p[2], p[1]],
                2 => [p[2], p[0], p[1]],
                _ => *p,
            };
            *p = [q[0] * c - q[1] * s + at[0], q[0] * s + q[1] * c + at[1], q[2] + at[2]];
        }
        Ok(())
    }
    /// The solids of a family that stands inside this one.
    fn inner(&self, f: &Form, n: &Names, all: &[Family], deep: usize) -> Said<Vec<Piece>> {
        let Body::Nested(name, ty, own) = &f.body else { return Ok(vec![]) };
        let x = all.iter().find(|x| x.name == *name).ok_or(format!("there is no family called \"{name}\" in the project"))?;
        if deep >= DEEP_MOST || x.holds(&self.name, all) {
            return Err(format!("\"{name}\" can't stand in it: it has this family inside, or they are more than {DEEP_MOST} deep"));
        }
        let t = x.types.iter().position(|t| t.name == *ty).ok_or(format!("\"{name}\" has no type called \"{ty}\""))?;
        // the sizes set from here, in the other family's own unit
        let mut x2 = Family { name: x.name.clone(), kind: x.kind, feet: x.feet, params: x.params.clone(), types: vec![x.types[t].clone()], forms: x.forms.clone(), ..Default::default() };
        for p in x.params.iter().filter(|p| p.formula.trim().is_empty()) {
            if let Some(s) = own.get(&p.name).filter(|s| !s.trim().is_empty()) {
                let v = self.sum(s, n)? * if p.what == What::Length { self.unit() / x.unit() } else { 1.0 };
                x2.types[0].values.insert(p.name.clone(), format!("{v}"));
            }
        }
        let wall = n.get(WALL).map(|w| w * self.unit()).unwrap_or(mm(200.0));
        let m = x2.values(0, &BTreeMap::new(), wall)?;
        x2.pieces(&m, all, deep + 1)
    }
    /// Its faces (in feet) with the named sizes worked out; `all` are the families of the
    /// project, some of which may stand inside it.
    pub fn build(&self, n: &Names, all: &[Family]) -> Said<Vec<ShapeFace>> {
        let mut out = vec![];
        for (s, paint, glass) in self.pieces(n, all, 0)? {
            let small = |q: &V3| q.map(|x| x as f32);
            for (p, (l, soft)) in s.iter().zip(real_edges(&s)) {
                let soft = soft.iter().map(|([a, b], n)| ([small(a), small(b)], small(n))).collect();
                out.push(ShapeFace { uv: vec![], mat: 0, pts: p.iter().map(small).collect(), lines: Some(l.iter().map(|[a, b]| [small(a), small(b)]).collect()), glass, paint, soft });
            }
        }
        if out.is_empty() { Err("Nothing is left to see: add a solid shape.".into()) } else { Ok(out) }
    }
    fn pieces(&self, n: &Names, all: &[Family], deep: usize) -> Said<Vec<Piece>> {
        let mut solids: Vec<(Piece, &Form, usize)> = vec![];
        let mut holes: Vec<Faces> = vec![];
        let mut many = 0;
        for f in &self.forms {
            let said = |e: String| format!("{}: {}.", f.name, e);
            if !f.show.trim().is_empty() && self.sum(&f.show, n).map_err(said)? == 0.0 {
                continue;
            }
            let copies = if f.copies.trim().is_empty() { 1.0 } else { self.sum(&f.copies, n).map_err(said)?.round() };
            if copies > COPIES_MOST {
                return Err(said(format!("{copies} copies are too many (at most {COPIES_MOST})")));
            }
            if copies < 1.0 {
                continue;
            }
            let parts: Vec<Piece> = if matches!(f.body, Body::Nested(..)) {
                let mut l = self.inner(f, n, all, deep).map_err(said)?;
                for x in &mut l {
                    self.set_down(f, n, &mut x.0).map_err(said)?;
                    (x.1, x.2) = (x.1.or(f.color), x.2 || f.glass);
                }
                l
            } else {
                vec![(self.faces_of(f, n).map_err(said)?, f.color, f.glass)]
            };
            let mut step = [0.0; 3];
            for k in 0..3 {
                step[k] = self.length(&f.step[k], n).map_err(said)?;
            }
            many += parts.iter().map(|p| p.0.len()).sum::<usize>() * copies as usize;
            if many > FACES_MOST {
                return Err("The family has too many faces. Use fewer copies or corners.".into());
            }
            for i in 0..copies as usize {
                for (faces, paint, glass) in &parts {
                    let moved = faces.iter().map(|p| p.iter().map(|q| std::array::from_fn(|k| q[k] + step[k] * i as f64)).collect()).collect();
                    if f.void { holes.push(moved) } else { solids.push(((moved, *paint, *glass), f, holes.len())) }
                }
            }
        }
        let span = |f: &Faces| f.iter().flatten().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi): (V3, V3), q| (std::array::from_fn(|k| lo[k].min(q[k])), std::array::from_fn(|k| hi[k].max(q[k]))));
        let mut out = vec![];
        for ((mut s, paint, glass), f, after) in solids {
            // (only what was there before it is cut)
            for h in &holes[after..] {
                let ((a, b), (c, d)) = (span(&s), span(h));
                if s.is_empty() || (0..3).any(|k| a[k] >= d[k] - 1e-7 || c[k] >= b[k] - 1e-7) {
                    continue;
                }
                if s.len() + h.len() > CUT_MOST {
                    return Err(format!("{}: it has too many faces to cut something out of it.", f.name));
                }
                s = without(s, h.clone());
            }
            if !s.is_empty() {
                out.push((s, paint, glass));
            }
        }
        Ok(out)
    }
    /// Whether any sum of the family has this named size in it.
    pub fn uses(&self, name: &str) -> bool {
        let names: Vec<String> = self.params.iter().map(|p| p.name.clone()).chain([WALL.to_string()]).collect();
        let mut f = self.clone();
        let mut l: Vec<String> = f.forms.iter_mut().flat_map(|f| f.sums()).map(|s| s.clone()).collect();
        l.extend(f.plan.iter_mut().flat_map(|k| k.sums()).map(|s| s.clone()));
        l.extend(self.params.iter().map(|p| p.formula.clone()));
        l.iter().any(|s| rename_in(s, &names, name, "?") != *s)
    }
    /// Gives a named size another name wherever it is used.
    pub fn rename_param(&mut self, at: usize, to: &str) -> Said<()> {
        if !good_name(to) {
            return Err(format!("\"{to}\" can't be a name: start with a letter, and use only letters, digits and spaces."));
        }
        if self.params.iter().enumerate().any(|(i, p)| i != at && p.name.eq_ignore_ascii_case(to)) {
            return Err(format!("There is already a size called \"{to}\"."));
        }
        let names: Vec<String> = self.params.iter().map(|p| p.name.clone()).chain([WALL.to_string()]).collect();
        let from = std::mem::replace(&mut self.params[at].name, to.to_string());
        let fix = |s: &mut String| *s = rename_in(s, &names, &from, to);
        self.params.iter_mut().for_each(|p| fix(&mut p.formula));
        self.forms.iter_mut().flat_map(|f| f.sums()).for_each(fix);
        self.plan.iter_mut().flat_map(|k| k.sums()).for_each(fix);
        for t in &mut self.types {
            if let Some(v) = t.values.remove(&from) {
                t.values.insert(to.to_string(), v);
            }
        }
        Ok(())
    }
}

// ---------- in a project ----------
/// How large a shape is, from its lowest corner to its highest.
pub fn span(f: &[ShapeFace]) -> (V3, V3) {
    f.iter().flat_map(|f| f.pts.iter()).fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi): (V3, V3), q| (std::array::from_fn(|k| lo[k].min(q[k] as f64)), std::array::from_fn(|k| hi[k].max(q[k] as f64))))
}
impl Doc {
    /// The family and type an element was placed from.
    pub fn family_of(&self, e: &Element) -> Option<(&Family, usize)> {
        if e.linked || e.file_id != 0 {
            return None;
        }
        let (name, ty) = e.ty.split_once(" : ")?;
        let f = self.kit.families.iter().find(|f| f.kind == e.kind && f.name == name)?;
        f.types.iter().position(|t| t.name == ty).map(|t| (f, t))
    }
    /// What a family says about one of its elements: the value of a named size, as words.
    pub fn family_value(&self, e: &Element, name: &str) -> Option<(String, f64)> {
        let (f, t) = self.family_of(e)?;
        let p = f.params.iter().find(|p| p.name == name)?;
        let wall = e.host.and_then(|h| self.get(h)).map(|h| h.w).unwrap_or(mm(200.0));
        let x = *f.values(t, &e.props, wall).ok()?.get(name)?;
        Some(match p.what {
            What::YesNo => (if x != 0.0 { "Yes" } else { "No" }.into(), x),
            What::Number => (format!("{}", (x * 1000.0).round() / 1000.0), x),
            What::Length => (fmt_len(x * f.unit(), self.units), x * f.unit()),
        })
    }
    /// Brings the types and the placed elements of every family up to date. Tells whether
    /// anything changed. A family that can't be worked out leaves its elements as they were.
    pub fn families_follow(&mut self) -> bool {
        if self.kit.families.is_empty() && self.kit.family_shapes.0.is_empty() && !self.elems.iter().any(|e| e.shape.as_ref().is_some_and(|s| s.family)) {
            return false;
        }
        let families = std::mem::take(&mut self.kit.families);
        let mut store = std::mem::take(&mut self.kit.family_shapes);
        let mut changed = false;
        let mut used: BTreeSet<u64> = BTreeSet::new();
        // the number of a shape follows from all that makes it
        let number_of = |ways: u64, n: &Names| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            ways.hash(&mut h);
            n.iter().for_each(|(k, x)| (k, x.to_bits()).hash(&mut h));
            h.finish() >> 1
        };
        let mut make = |f: &Family, ways: u64, n: &Names| -> Option<(u64, V3, V3)> {
            let key = number_of(ways, n);
            if !store.0.contains_key(&key) {
                let faces = f.build(n, &families).ok()?;
                let plan = f.marks(n).ok()?;
                std::sync::Arc::make_mut(&mut store.0).insert(key, ShapeDef { faces, plan, both: f.both, cuts: vec![] });
            }
            used.insert(key);
            let (lo, hi) = span(&store.0[&key].faces);
            Some((key, lo, hi))
        };
        // the width, depth and height a family gives
        let size = |f: &Family, n: &Names, lo: V3, hi: V3| {
            let named = |w: &str| n.get(w).filter(|_| f.kind.geo() == Geo::Hosted).map(|x| x * f.unit()).filter(|x| *x > 1e-3);
            [named("Width").unwrap_or(hi[0] - lo[0]), hi[1] - lo[1], named("Height").unwrap_or(hi[2].max(0.01))]
        };
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let mut by_name: HashMap<(Kind, String), (usize, usize, u64)> = HashMap::new();
        for (i, f) in families.iter().enumerate() {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            f.ways(&families).hash(&mut h);
            let ways = h.finish();
            for (k, t) in f.types.iter().enumerate() {
                let name = f.full(t);
                by_name.insert((f.kind, name.clone()), (i, k, ways));
                let Ok(n) = f.values(k, &BTreeMap::new(), mm(200.0)) else { continue };
                let Some((_, lo, hi)) = make(f, ways, &n) else { continue };
                let [w, d, h] = size(f, &n, lo, hi);
                let d = if f.kind.geo() == Geo::Hosted { 0.0 } else { d };
                match self.types.iter_mut().find(|t| t.kind == f.kind && t.name == name) {
                    Some(t) if near(t.w, w) && near(t.d, d) && near(t.h, h) => {}
                    Some(t) => {
                        (t.w, t.d, t.h) = (w, d, h);
                        changed = true;
                    }
                    None => {
                        self.types.push(ElemType { kind: f.kind, name, w, h, d, material: String::new() });
                        changed = true;
                    }
                }
            }
        }
        let mut known: HashMap<(usize, usize, u64, Vec<String>), Option<([f64; 3], u64, f64)>> = HashMap::new();
        let walls: HashMap<Id, f64> = self.elems.iter().filter(|e| e.kind == Kind::Wall).map(|e| (e.id, e.w)).collect();
        for e in self.elems.iter_mut().filter(|e| !e.linked && e.file_id == 0) {
            let of = if KINDS.contains(&e.kind) && e.ty.contains(" : ") { by_name.get(&(e.kind, e.ty.clone())) } else { None };
            let Some((i, k, ways)) = of else {
                // (another type was chosen, which has its own look)
                if e.shape.as_ref().is_some_and(|s| s.family) {
                    e.shape = None;
                    changed = true;
                }
                continue;
            };
            let f = &families[*i];
            for p in f.params.iter().filter(|p| p.each && p.formula.trim().is_empty()) {
                if !e.props.contains_key(&p.name) {
                    e.props.insert(p.name.clone(), f.types[*k].values.get(&p.name).cloned().unwrap_or_default());
                    changed = true;
                }
            }
            let wall = e.host.and_then(|h| walls.get(&h)).copied().unwrap_or(mm(200.0));
            let own: Vec<String> = f.params.iter().filter(|p| p.each).map(|p| e.prop(&p.name).to_string()).collect();
            let made = *known.entry((*i, *k, if f.kind.geo() == Geo::Hosted { wall.to_bits() } else { 0 }, own)).or_insert_with(|| {
                let n = f.values(*k, &e.props, wall).ok()?;
                let (key, lo, hi) = make(f, *ways, &n)?;
                Some((size(f, &n, lo, hi), key, hi[2].max(0.0)))
            });
            let Some(([w, d, h], key, top)) = made else { continue };
            let (x, y) = if f.kind.geo() == Geo::Hosted { (if e.flip { -1.0 } else { 1.0 }, if e.flip2 { -1.0 } else { 1.0 }) } else { (1.0, 1.0) };
            let shape = ShapeUse { def: key, m: [x, 0.0, 0.0, 0.0, y, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0], top, family: true, wall: None, hole: None };
            if e.shape.as_ref() != Some(&shape) || !near(e.w, w) || !near(e.h, h) || (f.kind.geo() != Geo::Hosted && !near(e.d, d)) {
                e.shape = Some(shape);
                (e.w, e.h) = (w, h);
                if f.kind.geo() != Geo::Hosted {
                    e.d = d;
                }
                changed = true;
            }
        }
        // shapes nothing uses any more go
        used.extend(self.elems.iter().filter_map(|e| e.shape.as_ref()).filter(|s| s.family).map(|s| s.def));
        if store.0.keys().any(|k| !used.contains(k)) {
            std::sync::Arc::make_mut(&mut store.0).retain(|k, _| used.contains(k));
        }
        self.kit.families = families;
        self.kit.family_shapes = store;
        changed
    }
    /// Puts a changed family in place of the one it was; its types and elements keep to it by
    /// their place in the list of types, whatever they are called now.
    pub fn set_family(&mut self, at: usize, new: Family) {
        let old = std::mem::replace(&mut self.kit.families[at], new);
        let new = self.kit.families[at].clone();
        // the families it stands in call it and its types by their new names
        for f in &mut self.kit.families {
            for x in &mut f.forms {
                if let Body::Nested(n, t, _) = &mut x.body {
                    if *n == old.name {
                        n.clone_from(&new.name);
                        if let Some((_, b)) = old.types.iter().zip(&new.types).find(|(a, _)| a.name == *t).filter(|_| old.types.len() == new.types.len()) {
                            t.clone_from(&b.name);
                        }
                    }
                }
            }
        }
        if old.types.len() != new.types.len() || (old.name == new.name && old.kind == new.kind && old.types.iter().zip(&new.types).all(|(a, b)| a.name == b.name)) {
            return;
        }
        for (a, b) in old.types.iter().zip(&new.types) {
            let (from, to) = (old.full(a), new.full(b));
            if from == to && old.kind == new.kind {
                continue;
            }
            self.types.retain(|t| !(t.kind == old.kind && t.name == from));
            for e in self.elems.iter_mut().filter(|e| e.kind == old.kind && e.ty == from && !e.linked && e.file_id == 0) {
                (e.kind, e.ty) = (new.kind, to.clone());
            }
        }
    }
    /// The names of the named sizes are kept with the elements that have their own value.
    pub fn rename_family_param(&mut self, at: usize, param: usize, to: &str) -> Said<()> {
        let from = self.kit.families[at].params[param].name.clone();
        self.kit.families[at].rename_param(param, to)?;
        let f = self.kit.families[at].clone();
        for x in self.kit.families.iter_mut().flat_map(|x| &mut x.forms) {
            if let Body::Nested(n, _, own) = &mut x.body {
                if *n == f.name {
                    if let Some(v) = own.remove(&from) {
                        own.insert(to.to_string(), v);
                    }
                }
            }
        }
        let mine: Vec<Id> = self.elems.iter().filter(|e| self.family_of(e).is_some_and(|(x, _)| x.id == f.id)).map(|e| e.id).collect();
        for e in self.elems.iter_mut().filter(|e| mine.contains(&e.id)) {
            if let Some(v) = e.props.remove(&from) {
                e.props.insert(to.to_string(), v);
            }
        }
        Ok(())
    }
    /// Takes families over from another project: all of them, or those these elements (numbers
    /// here) were placed from. One this project already has stays as it is here, with the types
    /// it lacked.
    pub fn bring_families(&mut self, o: &Doc, ids: Option<&[Id]>) {
        let placed = |f: &Family| {
            let wanted = |e: &Element| e.kind == f.kind && !e.linked && e.ty.split_once(" : ").is_some_and(|(n, _)| n == f.name);
            ids.is_none_or(|l| l.iter().filter_map(|i| self.get(*i)).any(wanted))
        };
        let outer: Vec<&Family> = o.kit.families.iter().filter(|f| placed(f)).collect();
        // (with those that stand inside them)
        let want: Vec<&Family> = o.kit.families.iter().filter(|f| outer.iter().any(|x| x.holds(&f.name, &o.kit.families))).collect();
        for f in want {
            if let Some(at) = self.kit.families.iter().position(|x| x.kind == f.kind && x.name == f.name) {
                let mine = &mut self.kit.families[at];
                for t in &f.types {
                    if !mine.types.iter().any(|x| x.name == t.name) {
                        mine.types.push(t.clone());
                    }
                }
            } else {
                let id = self.new_id();
                self.kit.families.push(Family { id, ..f.clone() });
            }
        }
    }
    /// The names of the families that have this one (or this type of it) right inside them.
    pub fn families_around(&self, name: &str, ty: Option<&str>) -> Vec<String> {
        self.kit.families.iter().filter(|f| f.forms.iter().any(|x| matches!(&x.body, Body::Nested(n, t, _) if n == name && ty.is_none_or(|y| y == t)))).map(|f| f.name.clone()).collect()
    }
    /// A family as it goes into a file of its own: with all that stand inside it.
    pub fn family_whole(&self, at: usize) -> Family {
        let all = &self.kit.families;
        let f = &all[at];
        Family { inside: all.iter().filter(|x| x.name != f.name && f.holds(&x.name, all)).cloned().collect(), ..f.clone() }
    }
    /// Adds a family from a file, with those inside it. One of those that the project already
    /// has under the same name, but made differently, comes in under another name.
    pub fn add_whole(&mut self, mut f: Family) -> usize {
        let mut inside = std::mem::take(&mut f.inside);
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        for x in &mut inside {
            x.inside.clear();
            let same = |y: &Family| (&y.name, y.kind, y.feet, &y.params, &y.types, &y.forms) == (&x.name, x.kind, x.feet, &x.params, &x.types, &x.forms);
            if self.kit.families.iter().any(same) {
                continue;
            }
            let at = self.add_family(x.clone());
            names.insert(x.name.clone(), self.kit.families[at].name.clone());
        }
        let at = self.add_family(f);
        let new: Vec<String> = names.values().cloned().chain([self.kit.families[at].name.clone()]).collect();
        for y in self.kit.families.iter_mut().filter(|y| new.contains(&y.name)) {
            for x in &mut y.forms {
                if let Body::Nested(n, _, _) = &mut x.body {
                    if let Some(to) = names.get(n) {
                        n.clone_from(to);
                    }
                }
            }
        }
        at
    }
    /// How many elements stand in the project from a family, or from one of its types.
    pub fn family_uses(&self, f: &Family, ty: Option<usize>) -> usize {
        let names: Vec<String> = f.types.iter().enumerate().filter(|(i, _)| ty.is_none_or(|t| t == *i)).map(|(_, t)| f.full(t)).collect();
        self.elems.iter().filter(|e| e.kind == f.kind && !e.linked && e.file_id == 0 && names.contains(&e.ty)).count()
    }
    /// Adds a family under a name nothing else has; gives its place in the list.
    pub fn add_family(&mut self, mut f: Family) -> usize {
        let base = if f.name.trim().is_empty() { "Family".to_string() } else { f.name.trim().replace(" : ", " ") };
        f.name = base.clone();
        let mut n = 2;
        while self.kit.families.iter().any(|x| x.name == f.name) || self.types.iter().any(|t| t.name.starts_with(&format!("{} : ", f.name))) {
            f.name = format!("{base} {n}");
            n += 1;
        }
        f.id = self.new_id();
        self.kit.families.push(f);
        self.kit.families.len() - 1
    }
}

// ---------- to start from ----------
pub const STARTS: [&str; 8] = ["Blank", "Table", "Shelves", "Bollard", "Bench", "Lamp", "Panel Door", "Framed Window"];
/// A family to start from, with sizes in millimetres (or the same in feet).
pub fn start(which: &str, feet: bool) -> Family {
    // (in a project of feet the numbers are written as feet, rounded to a 1/16 inch)
    let l = |x: f64| if feet { format!("{}", (x / 304.8 * 192.0).round() / 192.0).chars().take(8).collect() } else { format!("{x}") };
    let r = |a: &str, b: &str| Outline::Rect(a.into(), b.into());
    let s = |t: &str| t.to_string();
    let mut f = Family { name: if which == "Blank" { s("New Family") } else { which.into() }, feet, ..Default::default() };
    let sizes = |f: &mut Family, list: &[(&str, f64)], types: &[(&str, &[f64])]| {
        f.params = list.iter().map(|p| Param { name: p.0.into(), ..Default::default() }).collect();
        f.types = types.iter().map(|(n, v)| FamType { name: n.to_string(), values: list.iter().enumerate().map(|(i, p)| (p.0.to_string(), l(v.get(i).copied().unwrap_or(p.1)))).collect() }).collect();
    };
    let wood = Some([196, 156, 108]);
    let dark = Some([90, 94, 100]);
    let form = |name: &str, body: Body, at: [&str; 3]| Form { name: name.into(), body, at: at.map(String::from), ..Default::default() };
    match which {
        "Table" => {
            sizes(&mut f, &[("Width", 1600.0), ("Depth", 800.0), ("Height", 740.0), ("Top", 30.0), ("Leg", 60.0)], &[("1600 x 800", &[]), ("2000 x 1000", &[2000.0, 1000.0])]);
            let legs = |name: &str, y: &str| Form { copies: s("2"), step: [s("Width - 2 * Leg"), s(""), s("")], color: dark, ..form(name, Body::Extrusion(r("Leg", "Leg"), s("Height - Top")), ["Leg - Width / 2", y, ""]) };
            f.forms = vec![Form { color: wood, ..form("Top", Body::Extrusion(r("Width", "Depth"), s("Top")), ["", "", "Height - Top"]) }, legs("Front legs", "Leg - Depth / 2"), legs("Back legs", "Depth / 2 - Leg")];
        }
        "Shelves" => {
            sizes(&mut f, &[("Width", 900.0), ("Depth", 300.0), ("Height", 1800.0), ("Board", 20.0)], &[("900 wide", &[]), ("1200 wide", &[1200.0])]);
            f.params.push(Param { name: s("Shelves"), what: What::Number, each: true, ..Default::default() });
            f.params.push(Param { name: s("Spacing"), formula: s("(Height - Board) / (Shelves - 1)"), ..Default::default() });
            f.types.iter_mut().for_each(|t| drop(t.values.insert(s("Shelves"), s("5"))));
            f.forms = vec![
                Form { color: wood, copies: s("2"), step: [s("Width - Board"), s(""), s("")], ..form("Sides", Body::Extrusion(r("Board", "Depth"), s("Height")), ["(Board - Width) / 2", "", ""]) },
                Form { color: wood, copies: s("Shelves"), step: [s(""), s(""), s("Spacing")], ..form("Boards", Body::Extrusion(r("Width - 2 * Board", "Depth"), s("Board")), ["", "", ""]) },
            ];
        }
        "Bollard" => {
            f.kind = Kind::SiteComp;
            sizes(&mut f, &[("Radius", 100.0), ("Height", 900.0)], &[("900 high", &[]), ("1100 high", &[120.0, 1100.0])]);
            let c = |x: &str, y: &str| [s(x), s(y)];
            f.forms = vec![Form { color: dark, ..form("Post", Body::Revolve(Outline::Points(vec![c("0", "0"), c("Radius", "0"), c("Radius", "Height - Radius"), c("Radius * 0.87", "Height - Radius * 0.5"), c("Radius * 0.5", "Height - Radius * 0.13"), c("0", "Height")]), s("360")), ["", "", ""]) }];
        }
        "Bench" => {
            f.kind = Kind::SiteComp;
            sizes(&mut f, &[("Width", 2000.0), ("Depth", 1200.0), ("Height", 450.0), ("Seat", 400.0), ("Board", 60.0)], &[("Corner bench", &[])]);
            let c = |x: &str, y: &str| [s(x), s(y)];
            f.forms = vec![
                Form { color: wood, ..form("Seat", Body::Sweep(r("Seat", "Board"), vec![c("0", "Depth"), c("0", "0"), c("Width", "0")], false), ["", "", "Height - Board / 2"]) },
                Form { color: dark, ..form("Foot", Body::Sweep(r("Seat / 3", "Height - Board"), vec![c("0", "Depth * 0.9"), c("0", "0"), c("Width * 0.9", "0")], false), ["", "", "(Height - Board) / 2"]) },
            ];
        }
        "Lamp" => {
            f.kind = Kind::Light;
            sizes(&mut f, &[("Radius", 200.0), ("Height", 250.0), ("Cord", 500.0)], &[("400 wide", &[]), ("600 wide", &[300.0, 300.0])]);
            f.forms = vec![
                Form { color: Some([245, 235, 200]), ..form("Shade", Body::Blend(Outline::Circle(s("Radius")), Outline::Circle(s("Radius / 3")), s("Height")), ["", "", ""]) },
                Form { void: true, ..form("Hollow", Body::Blend(Outline::Circle(s("Radius * 0.95")), Outline::Circle(s("Radius * 0.28")), s("Height * 0.95")), ["", "", "0 - Height * 0.001"]) },
                Form { color: dark, ..form("Cord", Body::Extrusion(Outline::Circle(s("Radius / 40")), s("Cord")), ["", "", "Height"]) },
            ];
        }
        "Panel Door" => {
            f.kind = Kind::Door;
            sizes(&mut f, &[("Width", 900.0), ("Height", 2100.0), ("Frame", 50.0), ("Leaf", 45.0), ("Glass Height", 900.0)], &[("900 x 2100", &[]), ("800 x 2100", &[800.0])]);
            f.params.push(Param { name: s("Glazed"), what: What::YesNo, each: true, ..Default::default() });
            f.types.iter_mut().for_each(|t| drop(t.values.insert(s("Glazed"), s("Yes"))));
            f.forms = vec![
                Form { color: dark, ..form("Frame", Body::Extrusion(r("Width", WALL), s("Height")), ["", "", ""]) },
                Form { void: true, ..form("Opening", Body::Extrusion(r("Width - 2 * Frame", "Wall Thickness * 2"), s("Height")), ["", "", "0 - Frame"]) },
                Form { color: wood, show: s("not(Glazed)"), ..form("Leaf", Body::Extrusion(r("Width - 2.1 * Frame", "Leaf"), s("Height - 1.1 * Frame")), ["", "", ""]) },
                Form { color: wood, show: s("Glazed"), copies: s("2"), step: [s("Width * 0.78 - 2.1 * Frame"), s(""), s("")], ..form("Stiles", Body::Extrusion(r("Width * 0.22", "Leaf"), s("Height - 1.1 * Frame")), ["Width * 0.11 + 1.05 * Frame - Width / 2", "", ""]) },
                Form { color: wood, show: s("Glazed"), ..form("Lower panel", Body::Extrusion(r("Width * 0.56 - 2.1 * Frame", "Leaf"), s("Height - 4 * Frame - Glass Height")), ["", "", ""]) },
                Form { color: wood, show: s("Glazed"), ..form("Top rail", Body::Extrusion(r("Width * 0.56 - 2.1 * Frame", "Leaf"), s("2.9 * Frame")), ["", "", "Height - 4 * Frame"]) },
                Form { glass: true, show: s("Glazed"), ..form("Glass", Body::Extrusion(r("Width * 0.56 - 2.1 * Frame", "Leaf / 4"), s("Glass Height")), ["", "", "Height - 4 * Frame - Glass Height"]) },
            ];
        }
        "Framed Window" => {
            f.kind = Kind::Window;
            sizes(&mut f, &[("Width", 1200.0), ("Height", 1200.0), ("Frame", 60.0), ("Frame Depth", 90.0)], &[("1200 x 1200", &[]), ("1800 x 1200", &[1800.0])]);
            f.params.push(Param { name: s("Bars"), what: What::Number, each: true, ..Default::default() });
            f.types.iter_mut().for_each(|t| drop(t.values.insert(s("Bars"), s("1"))));
            f.forms = vec![
                Form { color: Some([236, 234, 228]), ..form("Frame", Body::Extrusion(r("Width", "Frame Depth"), s("Height")), ["", "", ""]) },
                Form { void: true, ..form("Light", Body::Extrusion(r("Width - 2 * Frame", "Frame Depth * 2"), s("Height - 2 * Frame")), ["", "", "Frame"]) },
                Form { glass: true, ..form("Glass", Body::Extrusion(r("Width - 2 * Frame", "Frame Depth / 6"), s("Height - 2 * Frame")), ["", "", "Frame"]) },
                Form { color: Some([236, 234, 228]), show: s("Bars > 0"), copies: s("Bars"), step: [s("Width / (Bars + 1)"), s(""), s("")], ..form("Upright bars", Body::Extrusion(r("Frame * 0.7", "Frame Depth * 0.8"), s("Height - 2 * Frame")), ["Width / (Bars + 1) - Width / 2", "", "Frame"]) },
            ];
        }
        _ => {
            sizes(&mut f, &[("Width", 600.0), ("Depth", 600.0), ("Height", 600.0)], &[("Standard", &[])]);
            f.forms = vec![form("Block", Body::Extrusion(r("Width", "Depth"), s("Height")), ["", "", ""])];
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wide(f: &[ShapeFace]) -> Faces {
        f.iter().map(|f| f.pts.iter().map(|p| p.map(|x| x as f64)).collect()).collect()
    }
    /// Litres of a family's shape with the sizes of its first type.
    fn litres(f: &Family) -> f64 {
        let n = f.values(0, &BTreeMap::new(), mm(200.0)).unwrap();
        volume(&wide(&f.build(&n, &[]).unwrap())) * 28.316846592
    }
    fn one(body: Body) -> Family {
        Family { forms: vec![Form { body, ..Default::default() }], ..Default::default() }
    }
    fn near(a: f64, b: f64, by: f64) {
        assert!((a - b).abs() <= by, "{a} is not {b}");
    }
    fn s(x: &str) -> String {
        x.into()
    }
    fn pts(l: &[(&str, &str)]) -> Vec<Corner> {
        l.iter().map(|(x, y)| [s(x), s(y)]).collect()
    }

    #[test]
    fn lengths_are_read_with_and_without_units() {
        let n: Names = [("Width".to_string(), 900.0)].into_iter().collect();
        let (m, f) = (Family::default(), Family { feet: true, ..Default::default() });
        for (t, x) in [("Width / 2 + 10", 460.0), ("2.4 m", 2400.0), ("1\"", 25.4), ("900 mm - 10 cm", 800.0), ("", 0.0), ("Yes", 1.0), ("if(Width > 800, 3, 2)", 3.0)] {
            near(m.sum(t, &n).unwrap(), x, 1e-9);
        }
        for (t, x) in [("3' 6\"", 3.5), ("3' - 6 1/2\"", 3.0 + 6.5 / 12.0), ("1/2\"", 0.5 / 12.0), ("2' * 2", 4.0), ("1.5", 1.5), ("304.8 mm", 1.0), ("5' - 1", 4.0)] {
            near(f.sum(t, &n).unwrap(), x, 1e-9);
        }
        assert!(m.sum("Depth", &n).is_err() && m.sum("2 +", &n).is_err());
        assert_eq!(rename_in("Width + Width 2 - aWidth", &[s("Width"), s("Width 2")], "Width", "W"), "W + Width 2 - aWidth");
    }

    #[test]
    fn every_kind_of_shape_is_closed_and_has_its_volume() {
        near(litres(&one(Body::Extrusion(Outline::Rect(s("1000"), s("500")), s("200")))), 100.0, 1e-3);
        // an L is not convex
        let l = Outline::Points(pts(&[("0", "0"), ("200", "0"), ("200", "100"), ("100", "100"), ("100", "300"), ("0", "300")]));
        near(litres(&one(Body::Extrusion(l.clone(), s("-1000")))), 40.0, 1e-3);
        for way in 0..3 {
            let mut f = one(Body::Extrusion(l.clone(), s("1000")));
            (f.forms[0].way, f.forms[0].turn) = (way, s("30"));
            near(litres(&f), 40.0, 1e-3);
        }
        // a cut pyramid: h/3 (A + B + sqrt(AB))
        near(litres(&one(Body::Blend(Outline::Rect(s("400"), s("400")), Outline::Rect(s("200"), s("200")), s("300")))), 28.0, 1e-3);
        // from square to round: between the two
        let v = litres(&one(Body::Blend(Outline::Rect(s("400"), s("400")), Outline::Circle(s("200")), s("300"))));
        assert!(v > 37.0 && v < 48.0, "{v}");
        // a cylinder turned from a rectangle, a ring, and half of it
        let part = ROUND as f64 / std::f64::consts::TAU * (std::f64::consts::TAU / ROUND as f64).sin();
        let o = |a: &str, b: &str| Outline::Points(pts(&[(a, "0"), (b, "0"), (b, "100"), (a, "100")]));
        near(litres(&one(Body::Revolve(o("0", "200"), s("360")))), std::f64::consts::PI * 4.0 * part, 1e-3);
        near(litres(&one(Body::Revolve(o("100", "200"), s("")))), std::f64::consts::PI * 3.0 * part, 1e-3);
        near(litres(&one(Body::Revolve(o("100", "200"), s("180")))), std::f64::consts::PI * 1.5 * part, 1e-3);
        // along a path with a corner: the same length inside and outside of it
        let along = pts(&[("0", "0"), ("1000", "0"), ("1000", "1000")]);
        near(litres(&one(Body::Sweep(Outline::Rect(s("100"), s("50")), along.clone(), false))), 10.0, 1e-3);
        let square = pts(&[("0", "0"), ("1000", "0"), ("1000", "1000"), ("0", "1000")]);
        near(litres(&one(Body::Sweep(Outline::Rect(s("100"), s("50")), square, true))), 20.0, 1e-3);
        let v = litres(&one(Body::SweptBlend(Outline::Rect(s("100"), s("100")), Outline::Rect(s("50"), s("50")), pts(&[("0", "0"), ("300", "0")]))));
        near(v, 1.75, 1e-3);
        for bad in [Body::Extrusion(Outline::Rect(s("0"), s("5")), s("5")), Body::Extrusion(Outline::Points(pts(&[("0", "0"), ("9", "9"), ("9", "0"), ("0", "9")])), s("5")), Body::Revolve(Outline::Rect(s("5"), s("5")), s("360")), Body::Sweep(Outline::default(), pts(&[("0", "0")]), false), Body::Sweep(Outline::default(), pts(&[("0", "0"), ("900", "0"), ("0", "0")]), false), Body::Extrusion(Outline::Circle(s("Nope")), s("5"))] {
            let f = one(bad);
            assert!(f.build(&Names::new(), &[]).is_err(), "{:?}", f.forms[0].body);
        }
    }

    #[test]
    fn cutting_takes_out_the_right_volume_and_leaves_clean_edges() {
        let mut f = one(Body::Extrusion(Outline::Rect(s("1000"), s("1000")), s("100")));
        // a square hole through, and one that only goes halfway at the edge
        f.forms.push(Form { void: true, at: [s(""), s(""), s("-50")], ..Form { body: Body::Extrusion(Outline::Rect(s("200"), s("200")), s("300")), ..Default::default() } });
        near(litres(&f), 96.0, 1e-3);
        let n = Names::new();
        let faces = f.build(&n, &[]).unwrap();
        let long: f64 = faces.iter().flat_map(|f| f.lines.iter().flatten()).map(|[a, b]| far(a.map(|x| x as f64), b.map(|x| x as f64))).sum::<f64>() * 304.8;
        // (every edge belongs to two faces: 8 of 1000, 4 of 100, 8 of 200, 4 of 100)
        near(long, 2.0 * (8000.0 + 400.0 + 1600.0 + 400.0), 1.0);
        f.forms.push(Form { void: true, at: [s("500"), s("0"), s("50")], ..Form { body: Body::Extrusion(Outline::Rect(s("200"), s("200")), s("300")), ..Default::default() } });
        near(litres(&f), 95.0, 1e-3);
        // a round hole, and a hole that takes everything
        let mut f = one(Body::Extrusion(Outline::Circle(s("500")), s("100")));
        let all = litres(&f);
        f.forms.push(Form { void: true, at: [s("0"), s("0"), s("-1")], ..Form { body: Body::Extrusion(Outline::Circle(s("250")), s("300")), ..Default::default() } });
        near(litres(&f), all * 0.75, 1e-2);
        f.forms[1].body = Body::Extrusion(Outline::Circle(s("900")), s("300"));
        assert!(f.build(&n, &[]).is_err());
    }

    #[test]
    fn families_stand_inside_families() {
        let mut d = Doc::sample();
        let litres = |d: &Doc, name: &str| {
            let f = d.kit.families.iter().find(|f| f.name == name).unwrap();
            f.values(0, &BTreeMap::new(), mm(200.0)).and_then(|n| f.build(&n, &d.kit.families)).map(|l| volume(&wide(&l)) * 28.316846592)
        };
        // a leg in feet inside a stool in millimetres, four times, one size set from outside
        let leg = Family { name: s("Leg"), feet: true, params: vec![Param { name: s("Tall"), ..Default::default() }, Param { name: s("Thick"), ..Default::default() }], types: vec![FamType { name: s("Thin"), values: [(s("Tall"), s("1")), (s("Thick"), s("100 mm"))].into() }], forms: vec![Form { body: Body::Extrusion(Outline::Rect(s("Thick"), s("Thick")), s("Tall")), ..Default::default() }], ..Default::default() };
        let leg = d.add_family(leg);
        let nested = |name: &str, own: &[(&str, &str)]| Body::Nested(s(name), s("Thin"), own.iter().map(|(a, b)| (s(a), s(b))).collect());
        let row = Family { name: s("Row"), types: vec![FamType { name: s("Thin"), values: [(s("High"), s("500"))].into() }], params: vec![Param { name: s("High"), ..Default::default() }], forms: vec![Form { body: nested("Leg", &[("Tall", "High")]), copies: s("2"), step: [s("400"), s(""), s("")], color: Some([1, 2, 3]), ..Default::default() }], ..Default::default() };
        let row = d.add_family(row);
        near(litres(&d, "Row").unwrap(), 10.0, 1e-3);
        let stool = Family { name: s("Stool"), forms: vec![
            Form { body: nested("Row", &[]), turn: s("90"), copies: s("2"), step: [s("0"), s("0"), s("500")], ..Default::default() },
            // what is cut out goes through what stands inside as well
            Form { body: Body::Extrusion(Outline::Rect(s("5000"), s("5000")), s("250")), void: true, ..Default::default() },
        ], ..Default::default() };
        let stool = d.add_family(stool);
        near(litres(&d, "Stool").unwrap(), 15.0, 1e-3);
        assert!(d.kit.families[stool].holds("Leg", &d.kit.families) && !d.kit.families[leg].holds("Stool", &d.kit.families) && d.families_around("Leg", None) == ["Row"]);
        // a placed one follows a change two families down, and new names reach the others
        d.families_follow();
        let mut e = d.make(Kind::Furniture, d.levels[0].id, Some("Stool : Standard"));
        e.pts = vec![p2(5.0, 5.0)];
        let id = e.id;
        d.elems.push(e);
        d.families_follow();
        let was = d.get(id).unwrap().w;
        let mut f = d.kit.families[leg].clone();
        f.types[0].values.insert(s("Thick"), s("200 mm"));
        (f.name, f.types[0].name) = (s("Post"), s("Fat"));
        d.set_family(leg, f);
        d.rename_family_param(leg, 0, "Long").unwrap();
        assert!(d.families_follow());
        assert!((d.get(id).unwrap().w - was).abs() > mm(99.0), "{} {was}", d.get(id).unwrap().w);
        assert_eq!(d.kit.families[row].forms[0].body, Body::Nested(s("Post"), s("Fat"), [(s("Long"), s("High"))].into()));
        // through a file into another project, where that name means something else
        let text = serde_json::to_string(&d.family_whole(stool)).unwrap();
        let f: Family = serde_json::from_str(&text).unwrap();
        assert_eq!(f.inside.len(), 2);
        let mut o = Doc::sample();
        o.add_family(Family { name: s("Post"), ..start("Blank", false) });
        let at = o.add_whole(f.clone());
        near(litres(&o, "Stool").unwrap(), 60.0, 1e-3);
        assert!(o.kit.families.len() == 4 && o.kit.families[at].inside.is_empty());
        // (a second time nothing inside it comes again)
        o.add_whole(f);
        assert!(o.kit.families.iter().filter(|f| f.name.starts_with("Post")).count() <= 3);
        let mut o = Doc::sample();
        let new = o.merge_elements(&d, &|e| e.id == id);
        o.bring_families(&d, Some(&new));
        assert_eq!(o.kit.families.len(), 3);
        // none can stand in itself, however far round
        d.kit.families[leg].forms.push(Form { body: Body::Nested(s("Stool"), s("Standard"), Default::default()), ..Default::default() });
        assert!(litres(&d, "Stool").is_err() && litres(&d, "Post").is_err());
        d.families_follow();
    }

    #[test]
    fn a_plan_symbol_is_drawn_instead_of_the_shape() {
        use crate::render::{view_prims, Hide, Shape};
        let mut d = Doc::sample();
        let at = d.add_family(start("Blank", false));
        d.families_follow();
        let v = d.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
        let mut e = d.make(Kind::Furniture, v.level, Some("New Family : Standard"));
        (e.pts, e.rot) = (vec![p2(5.0, 5.0)], std::f64::consts::FRAC_PI_2);
        let id = e.id;
        d.elems.push(e);
        d.families_follow();
        let drawn = |d: &Doc| view_prims(d, &v, &Hide::default()).into_iter().filter(|p| p.id == id).collect::<Vec<_>>();
        let plain = drawn(&d).len();
        assert!(plain > 0);
        let f = &mut d.kit.families[at];
        f.plan = vec![Mark { draw: Draw::Lines(vec![[s(""), s("")], [s("Width"), s("")]], false), pen: 3, dash: true, ..Default::default() }, Mark { draw: Draw::Arc(s("Width"), s("0"), s("90")), ..Default::default() }, Mark { draw: Draw::Circle(s("Depth / 2")), fill: Some([9, 9, 9]), show: s("Width > 700"), ..Default::default() }];
        assert!(d.families_follow());
        let l = drawn(&d);
        assert_eq!(l.len(), 2);
        let Shape::Open(p) = &l[0].shape else { panic!() };
        assert!(p[1].dist(p2(5.0, 5.0 + mm(600.0))) < 1e-6 && l[0].dash && l[0].pen == 3, "{p:?}");
        d.kit.families[at].types[0].values.insert(s("Width"), s("800"));
        d.kit.families[at].both = true;
        d.families_follow();
        assert_eq!(drawn(&d).len(), plain + 3);
        let w = d.kit.families[at].params.iter().position(|p| p.name == "Width").unwrap();
        d.rename_family_param(at, w, "Wide").unwrap();
        assert!(d.kit.families[at].plan[2].show == "Wide > 700" && d.kit.families[at].uses("Depth"));
        // one that can't be worked out leaves the placed ones as they are
        d.kit.families[at].plan[1].draw = Draw::Circle(s("Nope"));
        assert!(d.kit.families[at].marks(&d.kit.families[at].values(0, &BTreeMap::new(), 1.0).unwrap()).is_err() && !d.families_follow());
    }

    #[test]
    fn every_start_builds_in_both_units() {
        for feet in [false, true] {
            for name in STARTS {
                let f = start(name, feet);
                for t in 0..f.types.len() {
                    let n = f.values(t, &BTreeMap::new(), mm(200.0)).unwrap_or_else(|e| panic!("{name}: {e}"));
                    f.marks(&n).unwrap_or_else(|e| panic!("{name}: {e}"));
                    let faces = f.build(&n, &[]).unwrap_or_else(|e| panic!("{name}: {e}"));
                    let (lo, hi) = span(&faces);
                    assert!(volume(&wide(&faces)) > 0.0 && (0..3).all(|k| hi[k] - lo[k] > 0.1 && hi[k] - lo[k] < 9.0), "{name} {lo:?} {hi:?}");
                }
            }
        }
    }

    #[test]
    fn placed_ones_follow_their_family() {
        let mut d = Doc::sample();
        let at = d.add_family(start("Shelves", false));
        assert!(d.families_follow() && !d.families_follow());
        let level = d.levels[0].id;
        let mut e = d.make(Kind::Furniture, level, Some("Shelves : 900 wide"));
        e.pts = vec![p2(5.0, 5.0)];
        let id = e.id;
        d.elems.push(e);
        assert!(d.families_follow());
        let size = |d: &Doc| { let e = d.get(id).unwrap(); [e.w, e.d, e.h].map(|x| (x * 304.8).round()) };
        assert_eq!(size(&d), [900.0, 300.0, 1800.0]);
        let many = |d: &Doc| d.shape_faces(d.get(id).unwrap()).unwrap().len();
        assert_eq!((many(&d), d.get(id).unwrap().prop("Shelves")), (42, "5"));
        // its own number of shelves, then another type, then a change of the family itself
        d.get_mut(id).unwrap().set_prop("Shelves", "7");
        d.families_follow();
        assert_eq!(many(&d), 54);
        d.set_type(id, "Shelves : 1200 wide");
        d.families_follow();
        assert_eq!(size(&d), [1200.0, 300.0, 1800.0]);
        let mut f = d.kit.families[at].clone();
        f.types[1].values.insert("Height".into(), "2000".into());
        (f.types[1].name, f.name) = ("Tall".into(), "Rack".into());
        d.set_family(at, f);
        d.families_follow();
        assert!(size(&d) == [1200.0, 300.0, 2000.0] && d.get(id).unwrap().ty == "Rack : Tall" && d.find_type(Kind::Furniture, "Shelves : 1200 wide").is_none());
        // a mistake leaves it as it was; names change everywhere
        let good = d.kit.families[at].clone();
        d.kit.families[at].params[4].formula = "Nope * 2".into();
        d.kit.families[at].forms[0].at[0] = "Nope".into();
        assert!(!d.families_follow() && many(&d) == 54);
        d.kit.families[at] = good;
        let shelves = d.kit.families[at].params.iter().position(|p| p.name == "Shelves").unwrap();
        assert!(d.rename_family_param(at, shelves, "Width").is_err() && d.rename_family_param(at, shelves, "2x").is_err());
        d.rename_family_param(at, shelves, "Boards Number").unwrap();
        d.families_follow();
        assert!(many(&d) == 54 && d.get(id).unwrap().prop("Boards Number") == "7" && d.kit.families[at].forms[1].copies == "Boards Number");
        assert_eq!(d.family_value(d.get(id).unwrap(), "Width").unwrap().0, "1200");
        // kept in a project file: the shapes are made again
        let mut back: Doc = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        back.families_follow();
        assert!(many(&back) == 54 && back.kit.families == d.kit.families);
        // another type without a family looks as it did before
        let plain = d.types.iter().find(|t| t.kind == Kind::Furniture && !t.name.contains(" : ")).unwrap().name.clone();
        d.set_type(id, &plain);
        d.families_follow();
        assert!(d.get(id).unwrap().shape.is_none());
    }

    #[test]
    fn nearer_pieces_are_painted_later() {
        use crate::render::back_to_front;
        // seen from above: a small plate over a large one whose middle is higher up
        let low: Vec<V3> = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 8.0], [0.0, 10.0, 8.0]];
        let small: Vec<V3> = vec![[1.0, 1.0, 1.5], [2.0, 1.0, 1.5], [2.0, 1.5, 1.5], [1.0, 1.5, 1.5]];
        let (r, u, f) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]);
        assert_eq!(back_to_front(&[&small, &low], r, u, f), vec![1, 0]);
        assert_eq!(back_to_front(&[&low, &small], r, u, f), vec![0, 1]);
        // every piece comes out once, also when they cover one another in a ring
        let bar = |a: f64| -> Vec<V3> {
            let (s, c) = (a * 1.0472f64).sin_cos();
            [(-3.0, -0.5, 0.0), (3.0, -0.5, 1.0), (3.0, 0.5, 1.0), (-3.0, 0.5, 0.0)].map(|(x, y, z): (f64, f64, f64)| [x * c - y * s, 1.0 + x * s + y * c, z]).to_vec()
        };
        let (a, b, c) = (bar(0.0), bar(2.0), bar(4.0));
        let mut l = back_to_front(&[&a, &b, &c], r, u, f);
        l.sort();
        assert_eq!(l, vec![0, 1, 2]);
    }

    #[test]
    fn a_door_family_fits_its_wall() {
        let mut d = Doc::sample();
        d.add_family(start("Panel Door", false));
        d.families_follow();
        let id = d.elems.iter().find(|e| e.kind == Kind::Door).unwrap().id;
        d.set_type(id, "Panel Door : 900 x 2100");
        d.families_follow();
        let e = d.get(id).unwrap();
        assert!((e.w - mm(900.0)).abs() < 1e-6 && (e.h - mm(2100.0)).abs() < 1e-6);
        // the frame is as deep as the wall around it
        let wall = d.get(e.host.unwrap()).unwrap().w;
        let (lo, hi) = span(&d.kit.family_shapes.0[&e.shape.as_ref().unwrap().def].faces);
        assert!((hi[1] - lo[1] - wall).abs() < 1e-5, "{} {}", hi[1] - lo[1], wall);
        let glass = |d: &Doc| d.shape_faces(d.get(id).unwrap()).unwrap().iter().any(|f| f.2);
        assert!(glass(&d));
        d.get_mut(id).unwrap().set_prop("Glazed", "No");
        d.families_follow();
        assert!(!glass(&d));
    }
}
