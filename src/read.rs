//! Reading files other programs write: IFC building models, DXF drawings, OBJ and STL shapes,
//! PDF line work, points with heights, point clouds and gbXML. Everything comes back in feet.

use crate::geom::*;
use crate::kit::*;
use crate::model::*;
use crate::render::{solid_faces, Face, Solid};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

const FT: f64 = 1.0 / 0.3048;

/// A thing with a shape: what it is, its name, and its faces where it stands.
#[derive(Clone, Debug, Default)]
pub struct Body {
    pub class: String,
    pub name: String,
    pub faces: Vec<ShapeFace>,
}
fn plus(a: V3, b: V3, k: f64) -> V3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l < 1e-12 { [1.0, 0.0, 0.0] } else { [a[0] / l, a[1] / l, a[2] / l] }
}
pub fn to_shape(f: &Face) -> ShapeFace {
    let g = |p: &V3| [p[0] as f32, p[1] as f32, p[2] as f32];
    ShapeFace { uv: vec![], mat: 0, pts: f.pts.iter().map(g).collect(), lines: f.edges.as_ref().map(|l| l.iter().map(|(a, b)| [g(a), g(b)]).collect()), glass: f.alpha < 200, paint: Some(f.color), soft: vec![] }
}
/// The smallest convex outline round some points.
pub fn hull(pts: &[P2]) -> Vec<P2> {
    let mut p = pts.to_vec();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup_by(|a, b| a.dist(*b) < 1e-9);
    if p.len() < 3 {
        return p;
    }
    let half = |it: &mut dyn Iterator<Item = P2>| {
        let mut h: Vec<P2> = vec![];
        for q in it {
            while h.len() >= 2 && (h[h.len() - 1] - h[h.len() - 2]).cross(q - h[h.len() - 1]) <= 1e-12 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    };
    let mut a = half(&mut p.iter().copied());
    a.extend(half(&mut p.iter().rev().copied()));
    a
}

// ---------- IFC ----------

#[derive(Clone, Debug)]
enum A {
    Ref(usize),
    Num(f64),
    Str(String),
    Word(String),
    List(Vec<A>),
    Typed(String, Vec<A>),
    Nil,
}
impl A {
    fn id(&self) -> Option<usize> {
        if let A::Ref(i) = self { Some(*i) } else { None }
    }
    fn num(&self) -> Option<f64> {
        match self {
            A::Num(x) => Some(*x),
            A::Typed(_, v) => v.first()?.num(),
            _ => None,
        }
    }
    fn list(&self) -> &[A] {
        if let A::List(l) = self { l } else { &[] }
    }
    fn text(&self) -> String {
        match self {
            A::Str(s) | A::Word(s) => s.clone(),
            A::Typed(_, v) => v.first().map(|x| x.text()).unwrap_or_default(),
            _ => String::new(),
        }
    }
}
fn step_args(b: &[u8], i: &mut usize) -> Vec<A> {
    let mut out = vec![];
    while *i < b.len() {
        match b[*i] {
            b')' => {
                *i += 1;
                return out;
            }
            b',' | b' ' | b'\n' | b'\r' | b'\t' => *i += 1,
            b'(' => {
                *i += 1;
                out.push(A::List(step_args(b, i)));
            }
            b'$' | b'*' => {
                out.push(A::Nil);
                *i += 1;
            }
            b'#' => {
                let s = *i + 1;
                *i = s;
                while *i < b.len() && b[*i].is_ascii_digit() {
                    *i += 1;
                }
                out.push(A::Ref(std::str::from_utf8(&b[s..*i]).ok().and_then(|s| s.parse().ok()).unwrap_or(0)));
            }
            b'\'' => {
                let mut s = vec![];
                *i += 1;
                while *i < b.len() {
                    if b[*i] == b'\'' {
                        if b.get(*i + 1) == Some(&b'\'') {
                            *i += 1;
                        } else {
                            break;
                        }
                    }
                    s.push(b[*i]);
                    *i += 1;
                }
                *i += 1;
                out.push(A::Str(step_text(&String::from_utf8_lossy(&s))));
            }
            b'.' if b.get(*i + 1).map(|c| c.is_ascii_alphabetic()).unwrap_or(false) => {
                let s = *i + 1;
                *i = s;
                while *i < b.len() && b[*i] != b'.' {
                    *i += 1;
                }
                out.push(A::Word(String::from_utf8_lossy(&b[s..*i]).into()));
                *i += 1;
            }
            c if c.is_ascii_alphabetic() => {
                let s = *i;
                while *i < b.len() && (b[*i].is_ascii_alphanumeric() || b[*i] == b'_') {
                    *i += 1;
                }
                let name = String::from_utf8_lossy(&b[s..*i]).to_uppercase();
                while *i < b.len() && b[*i] != b'(' {
                    *i += 1;
                }
                *i += 1;
                out.push(A::Typed(name, step_args(b, i)));
            }
            _ => {
                let s = *i;
                while *i < b.len() && !b",) \r\n".contains(&b[*i]) {
                    *i += 1;
                }
                if *i == s {
                    *i += 1;
                }
                out.push(std::str::from_utf8(&b[s..*i]).ok().and_then(|s| s.parse().ok()).map(A::Num).unwrap_or(A::Nil));
            }
        }
    }
    out
}
/// Letters beyond the plain ones are written by number: \X2\00E9\X0\ and \X\E9.
fn step_text(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("\\X") {
        out += &rest[..i];
        let t = &rest[i..];
        if let Some(h) = t.strip_prefix("\\X2\\") {
            let end = h.find("\\X0\\").unwrap_or(h.len());
            let u: Vec<u16> = h.as_bytes()[..end].chunks(4).filter_map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect();
            out += &String::from_utf16_lossy(&u);
            rest = h.get(end + 4..).unwrap_or("");
        } else if let (Some(h), true) = (t.strip_prefix("\\X\\"), t.is_char_boundary(t.len().min(5))) {
            if let Some(c) = h.get(..2).and_then(|x| u8::from_str_radix(x, 16).ok()) {
                out.push(c as char);
            }
            rest = h.get(2..).unwrap_or("");
        } else {
            out += "\\X";
            rest = &t[2..];
        }
    }
    out + rest
}
#[derive(Clone, Copy)]
pub struct Frame {
    pub x: V3,
    pub y: V3,
    pub z: V3,
    pub o: V3,
}
impl Frame {
    const ONE: Frame = Frame { x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0], o: [0.0; 3] };
    fn dir(&self, p: V3) -> V3 {
        plus(plus(plus([0.0; 3], self.x, p[0]), self.y, p[1]), self.z, p[2])
    }
    fn at(&self, p: V3) -> V3 {
        plus(self.dir(p), self.o, 1.0)
    }
    /// This frame, then another that is measured in it.
    fn then(&self, b: &Frame) -> Frame {
        Frame { x: self.dir(b.x), y: self.dir(b.y), z: self.dir(b.z), o: self.at(b.o) }
    }
}
type Profile = (Vec<P2>, Vec<Vec<P2>>);
struct Ifc {
    ents: HashMap<usize, (String, Vec<A>)>,
    /// file length to feet
    k: f64,
    /// angles to radians
    turn: f64,
    style: HashMap<usize, ([u8; 3], bool)>,
}
/// What an item of a shape comes to: solids standing upright (which openings can be cut out
/// of) and plain faces.
#[derive(Default)]
struct Piece {
    solids: Vec<Solid>,
    faces: Vec<Face>,
}
impl Ifc {
    fn ent(&self, i: usize) -> (&str, &[A]) {
        self.ents.get(&i).map(|e| (e.0.as_str(), e.1.as_slice())).unwrap_or(("", &[]))
    }
    fn vec3(&self, a: &A) -> Option<V3> {
        let (_, v) = self.ent(a.id()?);
        let c: Vec<f64> = v.first()?.list().iter().filter_map(|x| x.num()).collect();
        Some([*c.first()?, *c.get(1)?, c.get(2).copied().unwrap_or(0.0)])
    }
    fn place3(&self, a: &A) -> Frame {
        let Some((t, v)) = a.id().map(|i| self.ent(i)) else { return Frame::ONE };
        let o = v.first().and_then(|a| self.vec3(a)).unwrap_or([0.0; 3]);
        let mut f = Frame { o, ..Frame::ONE };
        if t == "IFCAXIS2PLACEMENT3D" {
            f.z = v.get(1).and_then(|a| self.vec3(a)).map(unit).unwrap_or([0.0, 0.0, 1.0]);
            let x = v.get(2).and_then(|a| self.vec3(a)).unwrap_or(if f.z[0].abs() > 0.99 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] });
            f.x = unit(plus(x, f.z, -dot(x, f.z)));
            f.y = cross(f.z, f.x);
        } else if t == "IFCAXIS2PLACEMENT2D" {
            f.x = v.get(1).and_then(|a| self.vec3(a)).map(unit).unwrap_or([1.0, 0.0, 0.0]);
            f.y = [-f.x[1], f.x[0], 0.0];
        }
        f
    }
    fn placed(&self, a: &A, deep: usize) -> Frame {
        let Some((t, v)) = a.id().map(|i| self.ent(i)) else { return Frame::ONE };
        if t != "IFCLOCALPLACEMENT" || deep > 60 {
            return Frame::ONE;
        }
        self.placed(v.first().unwrap_or(&A::Nil), deep + 1).then(&self.place3(v.get(1).unwrap_or(&A::Nil)))
    }
    fn arc(c: P2, r: f64, a0: f64, a1: f64) -> Vec<P2> {
        let n = (((a1 - a0).abs() / (PI / 12.0)).ceil() as usize).clamp(1, 48);
        (0..=n).map(|i| c + p2(r, 0.0).rot(a0 + (a1 - a0) * i as f64 / n as f64)).collect()
    }
    /// An arc through three points.
    fn arc3(a: P2, b: P2, c: P2) -> Vec<P2> {
        let (m, n) = (a.lerp(b, 0.5), b.lerp(c, 0.5));
        let Some((o, _, _)) = line_isect(m, m + (b - a).perp(), n, n + (c - b).perp()) else { return vec![a, b, c] };
        let a0 = (a - o).angle();
        let way = if (b - a).cross(c - b) > 0.0 { 1.0 } else { -1.0 };
        let sweep = ((c - o).angle() - a0) * way;
        Self::arc(o, a.dist(o), a0, a0 + way * sweep.rem_euclid(TAU))
    }
    fn curve(&self, a: &A, deep: usize) -> Vec<P2> {
        let Some((t, v)) = a.id().map(|i| self.ent(i)) else { return vec![] };
        if deep > 12 {
            return vec![];
        }
        let flat = |p: V3| p2(p[0], p[1]);
        match t {
            "IFCPOLYLINE" => v.first().map(|l| l.list().iter().filter_map(|p| self.vec3(p)).map(flat).collect()).unwrap_or_default(),
            "IFCINDEXEDPOLYCURVE" => {
                let pts: Vec<P2> = v.first().and_then(|p| p.id()).map(|i| self.ent(i).1).and_then(|p| p.first()).map(|l| l.list().iter().filter_map(|q| Some(p2(q.list().first()?.num()?, q.list().get(1)?.num()?))).collect()).unwrap_or_default();
                let segs = v.get(1).map(|s| s.list()).unwrap_or(&[]);
                if segs.is_empty() {
                    return pts;
                }
                let mut out: Vec<P2> = vec![];
                for s in segs {
                    let A::Typed(name, l) = s else { continue };
                    let idx: Vec<P2> = l.first().map(|l| l.list()).unwrap_or(&[]).iter().filter_map(|x| pts.get(x.num()? as usize - 1).copied()).collect();
                    let add = if name == "IFCARCINDEX" && idx.len() == 3 { Self::arc3(idx[0], idx[1], idx[2]) } else { idx };
                    out.extend(add);
                }
                out
            }
            "IFCCOMPOSITECURVE" | "IFCCOMPOSITECURVEONSURFACE" | "IFCOUTERBOUNDARYCURVE" => {
                let mut out: Vec<P2> = vec![];
                for s in v.first().map(|l| l.list()).unwrap_or(&[]) {
                    let Some((_, sv)) = s.id().map(|i| self.ent(i)) else { continue };
                    let mut p = self.curve(sv.get(2).unwrap_or(&A::Nil), deep + 1);
                    if sv.get(1).map(|x| x.text() == "F").unwrap_or(false) {
                        p.reverse();
                    }
                    out.extend(p);
                }
                out
            }
            "IFCCIRCLE" => {
                let f = self.place3(&v[0]);
                let r = v.get(1).and_then(|x| x.num()).unwrap_or(1.0);
                (0..24).map(|i| i as f64 * TAU / 24.0).map(|t| flat(f.at([r * t.cos(), r * t.sin(), 0.0]))).collect()
            }
            "IFCTRIMMEDCURVE" => {
                let Some((bt, bv)) = v.first().and_then(|b| b.id()).map(|i| self.ent(i)) else { return vec![] };
                let ends: Vec<(Option<P2>, Option<f64>)> = [1, 2].iter().map(|k| v.get(*k).map(|l| l.list()).unwrap_or(&[])).map(|l| (l.iter().find_map(|x| self.vec3(x)).map(flat), l.iter().find_map(|x| x.num()))).collect();
                if bt == "IFCCIRCLE" {
                    let f = self.place3(&bv[0]);
                    let r = bv.get(1).and_then(|x| x.num()).unwrap_or(1.0);
                    let o = flat(f.o);
                    let first = p2(f.x[0], f.x[1]).angle();
                    let at = |e: &(Option<P2>, Option<f64>)| e.1.map(|a| a * self.turn + first).or(e.0.map(|p| (p - o).angle())).unwrap_or(0.0);
                    let (a0, a1) = (at(&ends[0]), at(&ends[1]));
                    let fwd = v.get(3).map(|x| x.text() != "F").unwrap_or(true);
                    let sweep = if fwd { (a1 - a0).rem_euclid(TAU) } else { -(a0 - a1).rem_euclid(TAU) };
                    return Self::arc(o, r, a0, a0 + sweep);
                }
                if let (Some(a), Some(b)) = (ends[0].0, ends[1].0) {
                    return vec![a, b];
                }
                if bt == "IFCLINE" {
                    let p = self.vec3(&bv[0]).unwrap_or([0.0; 3]);
                    let (_, d) = bv.get(1).and_then(|x| x.id()).map(|i| self.ent(i)).unwrap_or(("", &[]));
                    let way = d.first().and_then(|x| self.vec3(x)).map(unit).unwrap_or([1.0, 0.0, 0.0]);
                    let m = d.get(1).and_then(|x| x.num()).unwrap_or(1.0);
                    return ends.iter().filter_map(|e| e.1).map(|t| flat(plus(p, way, t * m))).collect();
                }
                vec![]
            }
            _ => vec![],
        }
    }
    fn profile(&self, a: &A) -> Option<Profile> {
        let (t, v) = self.ent(a.id()?);
        let clean = |mut p: Vec<P2>| {
            p.dedup_by(|a, b| a.dist(*b) < 1e-6);
            while p.len() > 1 && p[0].dist(p[p.len() - 1]) < 1e-6 {
                p.pop();
            }
            ccw(p)
        };
        if t == "IFCARBITRARYCLOSEDPROFILEDEF" || t == "IFCARBITRARYPROFILEDEFWITHVOIDS" {
            let holes = v.get(3).map(|l| l.list().iter().map(|c| clean(self.curve(c, 0))).filter(|h| h.len() > 2).collect()).unwrap_or_default();
            let p = clean(self.curve(v.get(2)?, 0));
            return (p.len() > 2).then_some((p, holes));
        }
        let f = v.get(2).map(|a| self.place3(a)).unwrap_or(Frame::ONE);
        let n = |i: usize| v.get(i).and_then(|x| x.num()).unwrap_or(0.0);
        let bx = |x: f64, y: f64| vec![p2(-x, -y) * 0.5, p2(x, -y) * 0.5, p2(x, y) * 0.5, p2(-x, y) * 0.5];
        let mut holes = vec![];
        let p = match t {
            "IFCRECTANGLEPROFILEDEF" | "IFCROUNDEDRECTANGLEPROFILEDEF" => bx(n(3), n(4)),
            "IFCRECTANGLEHOLLOWPROFILEDEF" => {
                holes.push(bx(n(3) - 2.0 * n(5), n(4) - 2.0 * n(5)));
                bx(n(3), n(4))
            }
            "IFCCIRCLEPROFILEDEF" => round_pts(p2(0.0, 0.0), n(3), 24),
            "IFCCIRCLEHOLLOWPROFILEDEF" => {
                holes.push(round_pts(p2(0.0, 0.0), n(3) - n(4), 24));
                round_pts(p2(0.0, 0.0), n(3), 24)
            }
            "IFCISHAPEPROFILEDEF" => {
                let (w, h, tw, tf) = (n(3) * 0.5, n(4) * 0.5, n(5) * 0.5, n(6));
                vec![p2(-w, -h), p2(w, -h), p2(w, tf - h), p2(tw, tf - h), p2(tw, h - tf), p2(w, h - tf), p2(w, h), p2(-w, h), p2(-w, h - tf), p2(-tw, h - tf), p2(-tw, tf - h), p2(-w, tf - h)]
            }
            "IFCLSHAPEPROFILEDEF" => {
                let (h, w, t) = (n(3) * 0.5, if n(4) > 0.0 { n(4) } else { n(3) } * 0.5, n(5));
                vec![p2(-w, -h), p2(w, -h), p2(w, t - h), p2(t - w, t - h), p2(t - w, h), p2(-w, h)]
            }
            "IFCUSHAPEPROFILEDEF" => {
                let (h, w, tw, tf) = (n(3) * 0.5, n(4) * 0.5, n(5), n(6));
                vec![p2(-w, -h), p2(w, -h), p2(w, tf - h), p2(tw - w, tf - h), p2(tw - w, h - tf), p2(w, h - tf), p2(w, h), p2(-w, h)]
            }
            "IFCTSHAPEPROFILEDEF" => {
                let (h, w, tw, tf) = (n(3) * 0.5, n(4) * 0.5, n(5) * 0.5, n(6));
                vec![p2(-tw, -h), p2(tw, -h), p2(tw, h - tf), p2(w, h - tf), p2(w, h), p2(-w, h), p2(-w, h - tf), p2(-tw, h - tf)]
            }
            _ => return None,
        };
        let m = |l: Vec<P2>| -> Vec<P2> { l.into_iter().map(|q| f.at([q.x, q.y, 0.0])).map(|q| p2(q[0], q[1])).collect() };
        Some((m(p), holes.into_iter().map(m).collect()))
    }
    fn item(&self, a: &A, at: &Frame, look: ([u8; 3], bool), out: &mut Piece, deep: usize) {
        let Some(i) = a.id() else { return };
        if deep > 12 {
            return;
        }
        let look = self.style.get(&i).copied().unwrap_or(look);
        let (color, alpha) = (look.0, if look.1 { 110 } else { 255 });
        let (t, v) = self.ent(i);
        let face = |pts: Vec<V3>, edges| Face { mat: 0, uv: None, id: 0, pts, color, alpha, edges };
        let w = |p: V3| {
            let q = at.at(p);
            [q[0] * self.k, q[1] * self.k, q[2] * self.k]
        };
        match t {
            "IFCEXTRUDEDAREASOLID" => {
                let Some((poly, holes)) = v.first().and_then(|p| self.profile(p)) else { return };
                let f = at.then(&self.place3(v.get(1).unwrap_or(&A::Nil)));
                let d = v.get(2).and_then(|d| self.vec3(d)).map(unit).unwrap_or([0.0, 0.0, 1.0]);
                let by = v.get(3).and_then(|d| d.num()).unwrap_or(0.0);
                let up = f.dir([d[0] * by, d[1] * by, d[2] * by]);
                let low = |q: P2| f.at([q.x, q.y, 0.0]);
                let ft = |p: V3| [p[0] * self.k, p[1] * self.k, p[2] * self.k];
                // standing straight up on a level outline: a solid that can be cut
                if up[0].hypot(up[1]) < 1e-6 * up[2].abs() && f.z[2].abs() > 0.999999 {
                    let z = [ft(low(poly[0]))[2], ft(plus(low(poly[0]), up, 1.0))[2]];
                    let g = |p: &Vec<P2>| -> Vec<P2> { p.iter().map(|q| ft(low(*q))).map(|q| p2(q[0], q[1])).collect() };
                    let (p, h) = (g(&poly), holes.iter().map(g).collect::<Vec<_>>());
                    let parts = if h.is_empty() { vec![ccw(p)] } else { poly_without(&p, &h) };
                    out.solids.extend(parts.into_iter().map(|poly| Solid { id: 0, poly, z0: z[0].min(z[1]), z1: z[0].max(z[1]), color, alpha }));
                    return;
                }
                let inside_out = dot(up, f.z) < 0.0;
                let mut put = |mut p: Vec<V3>, e: Option<Vec<(V3, V3)>>, turn: bool| {
                    if turn != inside_out {
                        p.reverse();
                    }
                    out.faces.push(face(p.into_iter().map(ft).collect(), e.map(|l| l.into_iter().map(|(a, b)| (ft(a), ft(b))).collect())));
                };
                for ring in std::iter::once(&poly).chain(&holes) {
                    let hole = !std::ptr::eq(ring, &poly);
                    for i in 0..ring.len() {
                        let (a, b) = (low(ring[i]), low(ring[(i + 1) % ring.len()]));
                        put(vec![a, b, plus(b, up, 1.0), plus(a, up, 1.0)], None, hole);
                    }
                }
                let caps = if holes.is_empty() { vec![poly.clone()] } else { poly_without(&poly, &holes) };
                for c in caps {
                    let l: Vec<V3> = c.iter().map(|q| low(*q)).collect();
                    let e = if holes.is_empty() { None } else { Some(vec![]) };
                    put(l.iter().map(|p| plus(*p, up, 1.0)).collect(), e.clone(), false);
                    put(l, e, true);
                }
            }
            "IFCFACETEDBREP" | "IFCFACETEDBREPWITHVOIDS" => self.item(v.first().unwrap_or(&A::Nil), at, look, out, deep + 1),
            "IFCSHELLBASEDSURFACEMODEL" | "IFCFACEBASEDSURFACEMODEL" | "IFCCLOSEDSHELL" | "IFCOPENSHELL" | "IFCCONNECTEDFACESET" | "IFCGEOMETRICSET" => {
                for s in v.first().map(|l| l.list()).unwrap_or(&[]) {
                    self.item(s, at, look, out, deep + 1);
                }
            }
            "IFCFACE" | "IFCFACESURFACE" => {
                let mut rings: Vec<(bool, Vec<V3>)> = vec![];
                for b in v.first().map(|l| l.list()).unwrap_or(&[]) {
                    let Some((bt, bv)) = b.id().map(|i| self.ent(i)) else { continue };
                    let Some((_, l)) = bv.first().and_then(|x| x.id()).map(|i| self.ent(i)) else { continue };
                    let mut p: Vec<V3> = l.first().map(|l| l.list()).unwrap_or(&[]).iter().filter_map(|q| self.vec3(q)).map(w).collect();
                    if bv.get(1).map(|x| x.text() == "F").unwrap_or(false) {
                        p.reverse();
                    }
                    if p.len() > 2 {
                        rings.push((bt == "IFCFACEOUTERBOUND", p));
                    }
                }
                let Some(outer) = rings.iter().position(|r| r.0).or((!rings.is_empty()).then_some(0)) else { return };
                let outline = rings.remove(outer).1;
                let whole = face(outline, None);
                if rings.is_empty() {
                    out.faces.push(whole);
                    return;
                }
                // a face with holes: worked out flat, in its own plane
                let (n, o) = (whole.normal(), whole.pts[0]);
                let x = unit(plus(whole.pts[1], o, -1.0));
                let y = cross(n, x);
                let flat = |p: &V3| {
                    let d = plus(*p, o, -1.0);
                    p2(dot(d, x), dot(d, y))
                };
                let edges: Vec<(V3, V3)> = rings.iter().map(|r| &r.1).chain([&whole.pts]).flat_map(|p| (0..p.len()).map(move |i| (p[i], p[(i + 1) % p.len()]))).collect();
                let holes: Vec<Vec<P2>> = rings.iter().map(|r| r.1.iter().map(flat).collect()).collect();
                for (k, part) in poly_without(&whole.pts.iter().map(flat).collect::<Vec<_>>(), &holes).into_iter().enumerate() {
                    out.faces.push(face(part.iter().map(|q| plus(plus(o, x, q.x), y, q.y)).collect(), Some(if k == 0 { edges.clone() } else { vec![] })));
                }
            }
            "IFCTRIANGULATEDFACESET" | "IFCPOLYGONALFACESET" | "IFCTRIANGULATEDIRREGULARNETWORK" => {
                let pts: Vec<V3> = v.first().and_then(|p| p.id()).map(|i| self.ent(i).1).and_then(|p| p.first()).map(|l| l.list()).unwrap_or(&[]).iter().filter_map(|q| Some(w([q.list().first()?.num()?, q.list().get(1)?.num()?, q.list().get(2)?.num()?]))).collect();
                let ix = |l: &[A]| -> Vec<V3> { l.iter().filter_map(|x| pts.get((x.num()? as usize).checked_sub(1)?).copied()).collect() };
                if t == "IFCPOLYGONALFACESET" {
                    for f in v.get(2).map(|l| l.list()).unwrap_or(&[]) {
                        let p = f.id().map(|i| self.ent(i).1).and_then(|f| f.first()).map(|l| ix(l.list())).unwrap_or_default();
                        if p.len() > 2 {
                            out.faces.push(face(p, None));
                        }
                    }
                } else {
                    let tris: Vec<Vec<V3>> = v.get(3).map(|l| l.list()).unwrap_or(&[]).iter().map(|t| ix(t.list())).filter(|t| t.len() == 3).collect();
                    out.faces.extend(with_creases(&tris).into_iter().map(|(p, e)| face(p, Some(e))));
                }
            }
            "IFCMAPPEDITEM" => {
                let Some((_, m)) = v.first().and_then(|x| x.id()).map(|i| self.ent(i)) else { return };
                let o = self.place3(m.first().unwrap_or(&A::Nil));
                let Some((_, c)) = v.get(1).and_then(|x| x.id()).map(|i| self.ent(i)) else { return };
                let s = c.get(3).and_then(|x| x.num()).unwrap_or(1.0);
                let x = c.first().and_then(|a| self.vec3(a)).map(unit).unwrap_or([1.0, 0.0, 0.0]);
                let y = c.get(1).and_then(|a| self.vec3(a)).map(unit).unwrap_or([0.0, 1.0, 0.0]);
                let z = c.get(4).and_then(|a| self.vec3(a)).map(unit).unwrap_or_else(|| cross(x, y));
                let k = |a: V3| [a[0] * s, a[1] * s, a[2] * s];
                let f = at.then(&Frame { x: k(x), y: k(y), z: k(z), o: c.get(2).and_then(|a| self.vec3(a)).unwrap_or([0.0; 3]) }).then(&o);
                let Some((_, r)) = m.get(1).and_then(|x| x.id()).map(|i| self.ent(i)) else { return };
                for s in r.get(3).map(|l| l.list()).unwrap_or(&[]) {
                    self.item(s, &f, look, out, deep + 1);
                }
            }
            "IFCBOOLEANRESULT" | "IFCBOOLEANCLIPPINGRESULT" => {
                let mut p = Piece::default();
                self.item(v.get(1).unwrap_or(&A::Nil), at, look, &mut p, deep + 1);
                let cut = v.get(2).and_then(|x| x.id()).map(|i| self.ent(i));
                if let Some((ct, cv)) = cut.filter(|c| c.0.contains("HALFSPACE") && v.first().map(|x| x.text() == "DIFFERENCE").unwrap_or(false)) {
                    let _ = ct;
                    let (_, pl) = cv.first().and_then(|x| x.id()).map(|i| self.ent(i)).unwrap_or(("", &[]));
                    let f = at.then(&self.place3(pl.first().unwrap_or(&A::Nil)));
                    // what is taken away lies against the plane's direction when the sides agree
                    let n = if cv.get(1).map(|x| x.text() == "F").unwrap_or(false) { [-f.z[0], -f.z[1], -f.z[2]] } else { f.z };
                    let o = [f.o[0] * self.k, f.o[1] * self.k, f.o[2] * self.k];
                    for s in &p.solids {
                        solid_faces(s, &mut p.faces);
                    }
                    out.faces.extend(slice(&p.faces, o, unit(n)));
                } else if let (Some(_), true) = (cut, v.first().map(|x| x.text() == "DIFFERENCE").unwrap_or(false)) {
                    let mut c = Piece::default();
                    self.item(&v[2], at, look, &mut c, deep + 1);
                    let holes = prisms(&c);
                    out.solids.extend(cut_solids(p.solids, &holes));
                    out.faces.extend(p.faces);
                } else {
                    out.solids.extend(p.solids);
                    out.faces.extend(p.faces);
                    if v.first().map(|x| x.text() == "UNION").unwrap_or(false) {
                        self.item(&v[2], at, look, out, deep + 1);
                    }
                }
            }
            _ => {}
        }
    }
    fn shape_of(&self, v: &[A], look: ([u8; 3], bool)) -> Piece {
        let mut out = Piece::default();
        let at = self.placed(v.get(5).unwrap_or(&A::Nil), 0);
        let reps = v.get(6).and_then(|r| r.id()).map(|i| self.ent(i).1).and_then(|r| r.get(2)).map(|l| l.list()).unwrap_or(&[]);
        for r in reps {
            let Some((_, rv)) = r.id().map(|i| self.ent(i)) else { continue };
            let kind = rv.get(1).map(|x| x.text()).unwrap_or_default();
            if ["Axis", "FootPrint", "Box", "Annotation", "Plan"].contains(&kind.as_str()) {
                continue;
            }
            for item in rv.get(3).map(|l| l.list()).unwrap_or(&[]) {
                self.item(item, &at, look, &mut out, 0);
            }
        }
        out
    }
}
/// Upright prisms round what an opening takes away.
fn prisms(p: &Piece) -> Vec<(Vec<P2>, f64, f64)> {
    let mut out: Vec<(Vec<P2>, f64, f64)> = p.solids.iter().map(|s| (s.poly.clone(), s.z0, s.z1)).collect();
    let all: Vec<V3> = p.faces.iter().flat_map(|f| f.pts.iter().copied()).collect();
    if !all.is_empty() {
        let h = hull(&all.iter().map(|q| p2(q[0], q[1])).collect::<Vec<_>>());
        if h.len() > 2 {
            out.push((h, all.iter().map(|q| q[2]).fold(f64::MAX, f64::min), all.iter().map(|q| q[2]).fold(f64::MIN, f64::max)));
        }
    }
    out
}
/// A body of faces without what lies behind a plane, closed again where it was cut.
pub fn slice(faces: &[Face], o: V3, n: V3) -> Vec<Face> {
    let mut out = vec![];
    let mut rim: Vec<(V3, V3)> = vec![];
    let side = |p: V3| dot(plus(p, o, -1.0), n);
    for f in faces {
        let m = f.pts.len();
        if f.pts.iter().all(|p| side(*p) >= -1e-7) {
            out.push(f.clone());
            continue;
        }
        let (mut pts, mut ends) = (vec![], vec![]);
        for i in 0..m {
            let (a, b) = (f.pts[i], f.pts[(i + 1) % m]);
            let (da, db) = (side(a), side(b));
            if da >= 0.0 {
                pts.push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                let c = plus(a, plus(b, a, -1.0), da / (da - db));
                pts.push(c);
                ends.push(c);
            }
        }
        if ends.len() == 2 {
            rim.push((ends[0], ends[1]));
        }
        if pts.len() > 2 {
            out.push(Face { pts, edges: None, ..f.clone() });
        }
    }
    // the ends of the cut lines, one after another, make the closing faces
    let near = |a: V3, b: V3| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5);
    while let Some((first, mut at)) = rim.pop() {
        let mut ring = vec![first, at];
        while let Some(i) = rim.iter().position(|r| near(r.0, at) || near(r.1, at)) {
            let r = rim.swap_remove(i);
            at = if near(r.0, at) { r.1 } else { r.0 };
            if near(at, first) {
                break;
            }
            ring.push(at);
        }
        if ring.len() > 2 {
            let mut f = Face { mat: 0, uv: None, id: 0, pts: ring, color: faces[0].color, alpha: faces[0].alpha, edges: None };
            if dot(f.normal(), n) > 0.0 {
                f.pts.reverse();
            }
            out.push(f);
        }
    }
    out
}
/// Triangles with only those sides as lines where the surface bends or ends.
pub fn with_creases(tris: &[Vec<V3>]) -> Vec<(Vec<V3>, Vec<(V3, V3)>)> {
    let key = |p: &V3| p.map(|x| (x * 2000.0).round() as i64);
    // (the way a face looks, from all its corners, so that three in a row do no harm)
    let normal = |t: &[V3]| -> V3 {
        let mut n = [0.0; 3];
        for i in 0..t.len() {
            let (a, b) = (t[i], t[(i + 1) % t.len()]);
            n[0] += (a[1] - b[1]) * (a[2] + b[2]);
            n[1] += (a[2] - b[2]) * (a[0] + b[0]);
            n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        unit(n)
    };
    let mut sides: HashMap<([i64; 3], [i64; 3]), Vec<V3>> = HashMap::new();
    let pair = |a: &V3, b: &V3| {
        let (x, y) = (key(a), key(b));
        if x < y { (x, y) } else { (y, x) }
    };
    for t in tris {
        for i in 0..t.len() {
            sides.entry(pair(&t[i], &t[(i + 1) % t.len()])).or_default().push(normal(t));
        }
    }
    tris.iter()
        .map(|t| {
            let n = normal(t);
            let e = (0..t.len()).map(|i| (t[i], t[(i + 1) % t.len()])).filter(|(a, b)| sides[&pair(a, b)].iter().filter(|m| dot(**m, n).abs() > 0.94).count() < 2).collect();
            (t.clone(), e)
        })
        .collect()
}
/// What an IFC file holds: its storeys (name, height) and everything with a shape.
pub fn ifc(text: &str) -> Result<(Vec<(String, f64)>, Vec<Body>), String> {
    let data = text.find("DATA;").map(|i| &text[i + 5..]).ok_or("This is not an IFC file.")?;
    let b = data.as_bytes();
    let mut ents: HashMap<usize, (String, Vec<A>)> = HashMap::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'#' {
            if b[i..].starts_with(b"ENDSEC") {
                break;
            }
            i += 1;
            continue;
        }
        let s = i + 1;
        i = s;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let id: usize = data[s..i].parse().unwrap_or(0);
        while i < b.len() && !b[i].is_ascii_alphabetic() && b[i] != b';' {
            i += 1;
        }
        let s = i;
        while i < b.len() && b[i] != b'(' && b[i] != b';' {
            i += 1;
        }
        let name = String::from_utf8_lossy(&b[s..i]).trim().to_uppercase();
        if i < b.len() && b[i] == b'(' {
            i += 1;
            let args = step_args(b, &mut i);
            ents.insert(id, (name, args));
        }
    }
    let mut f = Ifc { ents, k: FT, turn: 1.0, style: HashMap::new() };
    // lengths and angles
    let (mut k, mut turn) = (f.k, f.turn);
    for (t, v) in f.ents.values().filter(|e| e.0 == "IFCUNITASSIGNMENT").flat_map(|e| e.1.first().map(|l| l.list()).unwrap_or(&[]).iter().filter_map(|u| u.id())).map(|i| f.ent(i)).collect::<Vec<_>>() {
        let what = v.get(1).map(|x| x.text()).unwrap_or_default();
        let si = |v: &[A]| match v.get(2).map(|x| x.text()).unwrap_or_default().as_str() {
            "MILLI" => 0.001,
            "CENTI" => 0.01,
            "DECI" => 0.1,
            "KILO" => 1000.0,
            _ => 1.0,
        };
        let m = if t == "IFCSIUNIT" {
            si(v)
        } else if t == "IFCCONVERSIONBASEDUNIT" {
            let (_, c) = v.get(3).and_then(|x| x.id()).map(|i| f.ent(i)).unwrap_or(("", &[]));
            let base = c.get(1).and_then(|x| x.id()).map(|i| si(f.ent(i).1)).unwrap_or(1.0);
            c.first().and_then(|x| x.num()).unwrap_or(1.0) * base
        } else {
            continue;
        };
        if what == "LENGTHUNIT" {
            k = m * FT;
        } else if what == "PLANEANGLEUNIT" {
            turn = m;
        }
    }
    (f.k, f.turn) = (k, turn);
    // colours
    let mut style = HashMap::new();
    for (t, v) in f.ents.values() {
        if t != "IFCSTYLEDITEM" {
            continue;
        }
        let Some(of) = v.first().and_then(|x| x.id()) else { continue };
        let mut todo: Vec<(usize, usize)> = v.get(1).map(|l| l.list()).unwrap_or(&[]).iter().filter_map(|x| x.id()).map(|i| (i, 0)).collect();
        let mut glass = false;
        while let Some((i, deep)) = todo.pop() {
            let (t, v) = f.ent(i);
            if t == "IFCCOLOURRGB" {
                let c = [1, 2, 3].map(|k| (v.get(k).and_then(|x| x.num()).unwrap_or(0.8).clamp(0.0, 1.0) * 255.0) as u8);
                style.insert(of, (c, glass));
                break;
            }
            if t == "IFCSURFACESTYLERENDERING" || t == "IFCSURFACESTYLESHADING" {
                glass |= v.get(1).and_then(|x| x.num()).map(|x| x > 0.3).unwrap_or(false);
            }
            if deep < 5 {
                // (the first named colour is found first)
                let mut next: Vec<(usize, usize)> = v.iter().flat_map(|x| if let A::List(l) = x { l.iter().collect::<Vec<_>>() } else { vec![x] }).filter_map(|x| x.id()).map(|i| (i, deep + 1)).collect();
                next.reverse();
                todo.extend(next);
            }
        }
    }
    f.style = style;
    let mut cuts: HashMap<usize, Vec<usize>> = HashMap::new();
    for (t, v) in f.ents.values() {
        if t == "IFCRELVOIDSELEMENT" {
            if let (Some(a), Some(b)) = (v.get(4).and_then(|x| x.id()), v.get(5).and_then(|x| x.id())) {
                cuts.entry(a).or_default().push(b);
            }
        }
    }
    let mut storeys: Vec<(String, f64)> = f
        .ents
        .values()
        .filter(|e| e.0 == "IFCBUILDINGSTOREY")
        .map(|(_, v)| (v.get(2).map(|x| x.text()).unwrap_or_default(), v.get(9).and_then(|x| x.num()).unwrap_or_else(|| f.placed(v.get(5).unwrap_or(&A::Nil), 0).o[2]) * f.k))
        .collect();
    storeys.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut ids: Vec<usize> = f.ents.iter().filter(|(_, e)| e.1.len() >= 7 && e.1.get(6).and_then(|r| r.id()).map(|r| f.ent(r).0 == "IFCPRODUCTDEFINITIONSHAPE").unwrap_or(false)).map(|e| *e.0).collect();
    ids.sort();
    let mut out = vec![];
    for id in ids {
        let (t, v) = f.ent(id);
        if ["IFCOPENINGELEMENT", "IFCSPACE", "IFCGRID", "IFCANNOTATION", "IFCVIRTUALELEMENT", "IFCSITE"].contains(&t) {
            continue;
        }
        let look = (class_color(t), t == "IFCWINDOW" || t == "IFCPLATE");
        let mut p = f.shape_of(v, look);
        if let Some(c) = cuts.get(&id) {
            let holes: Vec<(Vec<P2>, f64, f64)> = c.iter().flat_map(|o| prisms(&f.shape_of(f.ent(*o).1, look))).collect();
            p.solids = cut_solids(p.solids, &holes);
        }
        let mut faces: Vec<ShapeFace> = if p.solids.len() == 1 {
            let mut one = vec![];
            solid_faces(&p.solids[0], &mut one);
            one.iter().map(to_shape).collect()
        } else {
            skin(&p.solids).iter().map(to_shape).collect()
        };
        faces.extend(p.faces.iter().map(to_shape));
        if !faces.is_empty() {
            let name = v.get(2).map(|x| x.text()).unwrap_or_default();
            out.push(Body { class: t.to_string(), name, faces });
        }
    }
    Ok((storeys, out))
}
fn class_color(t: &str) -> [u8; 3] {
    let k = |x: Kind| x.color();
    match t {
        _ if t.contains("WALL") => k(Kind::Wall),
        _ if t.contains("SLAB") => k(Kind::Floor),
        _ if t.contains("ROOF") => k(Kind::Roof),
        _ if t.contains("DOOR") => k(Kind::Door),
        _ if t.contains("WINDOW") || t.contains("PLATE") => [185, 215, 235],
        _ if t.contains("COLUMN") => k(Kind::StructColumn),
        _ if t.contains("BEAM") || t.contains("MEMBER") => k(Kind::Beam),
        _ if t.contains("STAIR") => k(Kind::Stair),
        _ if t.contains("RAILING") => k(Kind::Railing),
        _ if t.contains("FURNI") => k(Kind::Furniture),
        _ if t.contains("FLOW") || t.contains("DUCT") => k(Kind::Duct),
        _ if t.contains("PIPE") => k(Kind::Pipe),
        _ => [200, 200, 204],
    }
}

// ---------- DXF ----------

#[derive(Clone, Debug, Default)]
pub struct Drawing {
    pub lines: Vec<(V3, V3)>,
    /// words with their place, height and turn
    pub words: Vec<(P2, f64, f64, String)>,
    pub faces: Vec<Vec<V3>>,
    pub points: Vec<V3>,
}
type Pairs<'a> = Vec<(i32, &'a str)>;
/// Reads a DXF drawing, blocks and all. `k`: its unit in feet when the file does not say.
pub fn dxf(text: &str, k: f64) -> Drawing {
    let mut it = text.lines();
    let mut pairs: Pairs = vec![];
    while let (Some(a), Some(b)) = (it.next(), it.next()) {
        pairs.push((a.trim().parse().unwrap_or(-1), b.trim_end_matches('\r')));
    }
    let mut k = k;
    if let Some(i) = pairs.iter().position(|p| p.0 == 9 && p.1.trim() == "$INSUNITS") {
        k = match pairs.get(i + 1).and_then(|p| p.1.trim().parse::<i32>().ok()).unwrap_or(0) {
            1 => 1.0 / 12.0,
            2 => 1.0,
            4 => 0.001 * FT,
            5 => 0.01 * FT,
            6 => FT,
            _ => k,
        };
    }
    // things of the blocks by name, and those of the drawing
    let mut blocks: HashMap<String, (V3, Vec<Pairs>)> = HashMap::new();
    let mut main: Vec<Pairs> = vec![];
    let (mut section, mut block) = (String::new(), None::<String>);
    let mut i = 0;
    while i < pairs.len() {
        if pairs[i].0 != 0 {
            i += 1;
            continue;
        }
        let s = i;
        i += 1;
        while i < pairs.len() && pairs[i].0 != 0 {
            i += 1;
        }
        let e: Pairs = pairs[s..i].to_vec();
        let get = |c: i32| e.iter().find(|p| p.0 == c).map(|p| p.1.trim());
        match e[0].1.trim() {
            "SECTION" => section = get(2).unwrap_or("").to_string(),
            "ENDSEC" => section.clear(),
            "BLOCK" => {
                let n = |c: i32| get(c).and_then(|x| x.parse().ok()).unwrap_or(0.0);
                let name = get(2).unwrap_or("").to_string();
                blocks.insert(name.clone(), ([n(10), n(20), n(30)], vec![]));
                block = Some(name);
            }
            "ENDBLK" => block = None,
            _ if section == "BLOCKS" => {
                if let Some(b) = block.as_ref().and_then(|b| blocks.get_mut(b)) {
                    b.1.push(e);
                }
            }
            // (what is drawn on the sheets of a drawing is not part of it)
            _ if section == "ENTITIES" && get(67) == Some("1") => {}
            _ if section == "ENTITIES" => main.push(e),
            _ => {}
        }
    }
    let mut out = Drawing::default();
    draw(&main, &blocks, &Frame { x: [k, 0.0, 0.0], y: [0.0, k, 0.0], z: [0.0, 0.0, k], o: [0.0; 3] }, &mut out, 0);
    out
}
fn draw(list: &[Pairs], blocks: &HashMap<String, (V3, Vec<Pairs>)>, at: &Frame, out: &mut Drawing, deep: usize) {
    let mut poly: Option<(Vec<(V3, f64)>, bool)> = None;
    for e in list {
        let all = |c: i32| -> Vec<f64> { e.iter().filter(|p| p.0 == c).filter_map(|p| p.1.trim().parse().ok()).collect() };
        let n = |c: i32, usual: f64| all(c).first().copied().unwrap_or(usual);
        let pt = |c: i32| [n(c, 0.0), n(c + 10, 0.0), n(c + 20, 0.0)];
        // things drawn looking from below have their first direction turned round
        let flip = if n(230, 1.0) < 0.0 { -1.0 } else { 1.0 };
        let chain = |pts: Vec<V3>, out: &mut Drawing| {
            for w in pts.windows(2) {
                out.lines.push((at.at(w[0]), at.at(w[1])));
            }
        };
        let arc = |c: V3, r: f64, a0: f64, a1: f64| -> Vec<V3> { Ifc::arc(p2(c[0], c[1]), r, a0, a1).iter().map(|p| [p.x * flip, p.y, c[2]]).collect() };
        match e[0].1.trim() {
            "LINE" => chain(vec![pt(10), pt(11)], out),
            "POINT" => out.points.push(at.at(pt(10))),
            "CIRCLE" => chain(arc(pt(10), n(40, 1.0), 0.0, TAU), out),
            "ARC" => {
                let (a, b) = (n(50, 0.0).to_radians(), n(51, 360.0).to_radians());
                chain(arc(pt(10), n(40, 1.0), a, a + (b - a).rem_euclid(TAU)), out);
            }
            "ELLIPSE" => {
                let (c, m, r) = (pt(10), p2(n(11, 1.0), n(21, 0.0)), n(40, 1.0));
                let (a, b) = (n(41, 0.0), n(42, TAU));
                chain((0..=36).map(|i| a + (b - a) * i as f64 / 36.0).map(|t| p2(c[0], c[1]) + m * t.cos() + m.perp() * (r * t.sin())).map(|p| [p.x, p.y, c[2]]).collect(), out);
            }
            "SPLINE" => {
                // through its fit points, else a smooth curve led by its control points
                let (fx, fy) = (all(11), all(21));
                let pts: Vec<P2> = if fx.len() > 1 { fx.iter().zip(&fy).map(|(x, y)| p2(*x, *y)).collect() } else { spline(&all(10).iter().zip(&all(20)).map(|(x, y)| p2(*x, *y)).collect::<Vec<_>>(), &all(40), n(71, 3.0) as usize) };
                chain(pts.iter().map(|p| [p.x, p.y, 0.0]).collect(), out);
            }
            "LWPOLYLINE" => {
                let mut v: Vec<(V3, f64)> = vec![];
                let z = n(38, 0.0);
                for (c, x) in e.iter() {
                    let x: f64 = x.trim().parse().unwrap_or(0.0);
                    match c {
                        10 => v.push(([x * flip, 0.0, z], 0.0)),
                        20 => v.last_mut().into_iter().for_each(|l| l.0[1] = x),
                        42 => v.last_mut().into_iter().for_each(|l| l.1 = x * flip),
                        _ => {}
                    }
                }
                chain(bulges(&v, n(70, 0.0) as i32 & 1 == 1), out);
            }
            "POLYLINE" => poly = Some((vec![], n(70, 0.0) as i32 & 1 == 1)),
            "VERTEX" => {
                if let Some(p) = &mut poly {
                    p.0.push((pt(10), n(42, 0.0)));
                }
                out.points.push(at.at(pt(10)));
            }
            "SEQEND" => {
                if let Some((v, shut)) = poly.take() {
                    chain(bulges(&v, shut), out);
                }
            }
            "3DFACE" | "SOLID" => {
                let mut p = vec![pt(10), pt(11), pt(12), pt(13)];
                if e[0].1.trim() == "SOLID" {
                    p.swap(2, 3);
                }
                p.dedup();
                if p.len() > 2 {
                    out.faces.push(p.into_iter().map(|q| at.at(q)).collect());
                }
            }
            "TEXT" | "MTEXT" | "ATTRIB" => {
                let words: String = e.iter().filter(|p| p.0 == 3 || p.0 == 1).map(|p| p.1).collect();
                let p = at.at(pt(10));
                let size = (at.x[0].powi(2) + at.x[1].powi(2)).sqrt();
                let turn = if e[0].1.trim() == "MTEXT" && !all(11).is_empty() { p2(n(11, 1.0), n(21, 0.0)).angle() } else { n(50, 0.0).to_radians() };
                let h = n(40, 2.5) * size;
                // TEXT stands on its point, MTEXT hangs from it
                let up = if e[0].1.trim() == "MTEXT" { 0.0 } else { h };
                let turn = turn + at.x[1].atan2(at.x[0]);
                let q = p2(p[0], p[1]) + p2(0.0, up).rot(turn);
                let t = plain_words(&words);
                if !t.trim().is_empty() {
                    out.words.push((q, h, turn, t));
                }
            }
            // a dimension brings its lines and number along as a block
            "DIMENSION" if deep < 8 => {
                let name = e.iter().find(|p| p.0 == 2).map(|p| p.1.trim()).unwrap_or("");
                if let Some((_, body)) = blocks.get(name) {
                    draw(body, blocks, at, out, deep + 1);
                }
            }
            "INSERT" if deep < 8 => {
                let name = e.iter().find(|p| p.0 == 2).map(|p| p.1.trim()).unwrap_or("");
                let Some((base, body)) = blocks.get(name) else { continue };
                let (s, c) = n(50, 0.0).to_radians().sin_cos();
                let (sx, sy, sz) = (n(41, 1.0), n(42, 1.0), n(43, 1.0));
                let (cols, rows) = ((n(70, 1.0) as usize).clamp(1, 100), (n(71, 1.0) as usize).clamp(1, 100));
                for i in 0..cols * rows {
                    let (dx, dy) = (n(44, 0.0) * (i % cols) as f64, n(45, 0.0) * (i / cols) as f64);
                    let o = pt(10);
                    let f = Frame { x: [c * sx * flip, s * sx, 0.0], y: [-s * sy * flip, c * sy, 0.0], z: [0.0, 0.0, sz], o: [(o[0] + dx * c - dy * s) * flip, o[1] + dx * s + dy * c, o[2]] };
                    draw(body, blocks, &at.then(&f).then(&Frame { o: [-base[0], -base[1], -base[2]], ..Frame::ONE }), out, deep + 1);
                }
            }
            _ => {}
        }
    }
}
/// The corners of a line with arcs: each corner says how round the way to the next one is.
fn bulges(v: &[(V3, f64)], shut: bool) -> Vec<V3> {
    let mut out: Vec<V3> = vec![];
    let n = v.len();
    for i in 0..n {
        let (a, b) = v[i];
        out.push(a);
        if i + 1 == n && !shut {
            break;
        }
        let c = v[(i + 1) % n].0;
        if b.abs() > 1e-6 {
            let (p, q) = (p2(a[0], a[1]), p2(c[0], c[1]));
            let mid = p.lerp(q, 0.5) - (q - p).perp() * (b * 0.5);
            let arc = Ifc::arc3(p, mid, q);
            out.extend(arc[1..arc.len() - 1].iter().map(|p| [p.x, p.y, a[2]]));
        }
    }
    if shut && n > 1 {
        out.push(v[0].0);
    }
    out
}
pub fn spline(p: &[P2], knots: &[f64], deg: usize) -> Vec<P2> {
    let n = p.len();
    if n < 3 || knots.len() != n + deg + 1 || deg < 1 {
        return p.to_vec();
    }
    let (a, b) = (knots[deg], knots[n]);
    let steps = (n * 8).min(400);
    (0..=steps)
        .map(|i| {
            let t = a + (b - a) * i as f64 / steps as f64;
            let k = (deg..n).rev().find(|k| knots[*k] <= t).unwrap_or(deg);
            let mut d: Vec<P2> = (0..=deg).map(|j| p[j + k - deg]).collect();
            for r in 1..=deg {
                for j in (r..=deg).rev() {
                    let (l, h) = (knots[j + k - deg], knots[j + 1 + k - r]);
                    let w = if h - l > 1e-12 { (t - l) / (h - l) } else { 0.0 };
                    d[j] = d[j - 1].lerp(d[j], w);
                }
            }
            d[deg]
        })
        .collect()
}
/// The words of a drawing note without the marks for fonts, colours and line ends.
fn plain_words(s: &str) -> String {
    let mut out = String::new();
    let c: Vec<char> = s.replace("%%c", "Ø").replace("%%C", "Ø").replace("%%d", "°").replace("%%D", "°").replace("%%p", "±").replace("%%P", "±").chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '\\' => {
                match c.get(i + 1) {
                    Some('P') => out.push('\n'),
                    Some('~') => out.push(' '),
                    Some(x @ ('\\' | '{' | '}')) => out.push(*x),
                    Some('A' | 'C' | 'F' | 'f' | 'H' | 'Q' | 'T' | 'W' | 'p' | 'S') => {
                        while i < c.len() && c[i] != ';' {
                            i += 1;
                        }
                        i += 1;
                        continue;
                    }
                    _ => {}
                }
                i += 2;
                continue;
            }
            '{' | '}' => {}
            x => out.push(x),
        }
        i += 1;
    }
    out
}

// ---------- meshes ----------

/// A Wavefront OBJ file: its groups. `k`: its unit in feet. Heights are its second number.
pub fn obj(text: &str, k: f64) -> Vec<Body> {
    let mut v: Vec<V3> = vec![];
    let mut out: Vec<(String, Vec<Vec<V3>>)> = vec![(String::new(), vec![])];
    for l in text.lines() {
        let mut w = l.split_whitespace();
        match w.next() {
            Some("v") => {
                let n: Vec<f64> = w.filter_map(|x| x.parse().ok()).collect();
                if n.len() >= 3 {
                    v.push([n[0] * k, -n[2] * k, n[1] * k]);
                }
            }
            Some("g" | "o") => out.push((w.collect::<Vec<_>>().join(" "), vec![])),
            Some("f") => {
                let p: Vec<V3> = w.filter_map(|x| x.split('/').next()?.parse::<i64>().ok()).filter_map(|i| v.get(if i < 0 { (v.len() as i64 + i) as usize } else { i as usize - 1 }).copied()).collect();
                if p.len() > 2 {
                    out.last_mut().unwrap().1.push(p);
                }
            }
            _ => {}
        }
    }
    out.into_iter().filter(|g| !g.1.is_empty()).map(|(name, f)| mesh(name, f)).collect()
}
/// A body from loose faces: they lose the lines between faces that lie flat or bend only
/// a little to each other (inside flat parts, and across curved ones).
pub fn mesh(name: String, f: Vec<Vec<V3>>) -> Body {
    let g = |p: &V3| [p[0] as f32, p[1] as f32, p[2] as f32];
    let f: Vec<Vec<V3>> = f.into_iter().filter(|t| t.len() >= 3).collect();
    let faces = with_creases(&f).into_iter().map(|(p, e)| ShapeFace { uv: vec![], mat: 0, pts: p.iter().map(g).collect(), lines: Some(e.iter().map(|(a, b)| [g(a), g(b)]).collect()), glass: false, paint: None, soft: vec![] }).collect();
    Body { class: "Mesh".into(), name, faces }
}
pub fn stl(b: &[u8], k: f64) -> Vec<Body> {
    let mut tris: Vec<Vec<V3>> = vec![];
    let count = b.get(80..84).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize).unwrap_or(0);
    if count > 0 && b.len() >= 84 + count * 50 {
        for t in b[84..84 + count * 50].chunks(50) {
            let n: Vec<f64> = t[12..48].chunks(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64 * k).collect();
            tris.push(n.chunks(3).map(|p| [p[0], p[1], p[2]]).collect());
        }
    } else {
        let mut now: Vec<V3> = vec![];
        for l in String::from_utf8_lossy(b).lines() {
            if let Some(r) = l.trim().strip_prefix("vertex") {
                let n: Vec<f64> = r.split_whitespace().filter_map(|x| x.parse::<f64>().ok()).map(|x| x * k).collect();
                if n.len() == 3 {
                    now.push([n[0], n[1], n[2]]);
                }
                if now.len() == 3 {
                    tris.push(std::mem::take(&mut now));
                }
            }
        }
    }
    if tris.is_empty() { vec![] } else { vec![mesh("Mesh".into(), tris)] }
}

// ---------- points ----------

/// Places with heights from lines of numbers (the first three on each line that has them;
/// a number in front that only counts the lines is left out).
pub fn points(text: &str, k: f64) -> Vec<V3> {
    let rows: Vec<Vec<f64>> = text.lines().map(|l| l.split([',', ';', '\t', ' ']).filter(|s| !s.is_empty()).map_while(|x| x.trim().trim_matches('"').parse().ok()).collect::<Vec<f64>>()).filter(|r| r.len() >= 3).collect();
    let counted = rows.len() > 2 && rows.iter().all(|r| r.len() >= 4) && rows.windows(2).all(|w| (w[1][0] - w[0][0] - 1.0).abs() < 1e-9);
    rows.iter().map(|r| if counted { &r[1..] } else { &r[..] }).map(|r| [r[0] * k, r[1] * k, r[2] * k]).collect()
}
/// A point cloud: text lines (x y z, perhaps brightness, then colour) or a PLY file.
pub fn cloud(b: &[u8], k: f64) -> Vec<([f32; 3], [u8; 3])> {
    let head = String::from_utf8_lossy(&b[..b.len().min(8000)]).to_string();
    if head.starts_with("ply") {
        return ply(b, &head, k);
    }
    let text = String::from_utf8_lossy(b);
    text.lines()
        .filter_map(|l| {
            let n: Vec<f64> = l.split([',', ';', '\t', ' ']).filter(|s| !s.is_empty()).filter_map(|x| x.parse().ok()).collect();
            if n.len() < 3 {
                return None;
            }
            let c = if n.len() >= 6 { &n[n.len() - 3..] } else { &[140.0, 140.0, 145.0][..] };
            Some(([(n[0] * k) as f32, (n[1] * k) as f32, (n[2] * k) as f32], [c[0] as u8, c[1] as u8, c[2] as u8]))
        })
        .collect()
}
fn ply(b: &[u8], head: &str, k: f64) -> Vec<([f32; 3], [u8; 3])> {
    let Some(end) = head.find("end_header").and_then(|i| head[i..].find('\n').map(|j| i + j + 1)) else { return vec![] };
    let mut cols: Vec<(String, String)> = vec![];
    let (mut n, mut on) = (0usize, false);
    for l in head[..end].lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        match w.as_slice() {
            ["element", what, c] => {
                on = *what == "vertex";
                if on {
                    n = c.parse().unwrap_or(0);
                }
            }
            ["property", ty, name] if on => cols.push((ty.to_string(), name.to_string())),
            _ => {}
        }
    }
    let size = |t: &str| match t {
        "char" | "uchar" | "int8" | "uint8" => 1,
        "short" | "ushort" | "int16" | "uint16" => 2,
        "double" | "float64" => 8,
        _ => 4,
    };
    let find = |names: &[&str]| cols.iter().position(|c| names.contains(&c.1.as_str()));
    let (Some(x), Some(y), Some(z)) = (find(&["x"]), find(&["y"]), find(&["z"])) else { return vec![] };
    let rgb = (find(&["red", "r", "diffuse_red"]), find(&["green", "g", "diffuse_green"]), find(&["blue", "b", "diffuse_blue"]));
    let make = |v: &[f64]| {
        let c = |i: Option<usize>| i.map(|i| v[i] as u8).unwrap_or(140);
        ([(v[x] * k) as f32, (v[y] * k) as f32, (v[z] * k) as f32], [c(rgb.0), c(rgb.1), c(rgb.2)])
    };
    if head.contains("format ascii") {
        return String::from_utf8_lossy(&b[end..]).lines().take(n).filter_map(|l| {
            let v: Vec<f64> = l.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            (v.len() >= cols.len()).then(|| make(&v))
        }).collect();
    }
    let big = head.contains("binary_big_endian");
    let row: usize = cols.iter().map(|c| size(&c.0)).sum();
    b[end..]
        .chunks_exact(row.max(1))
        .take(n)
        .map(|r| {
            let mut at = 0;
            let v: Vec<f64> = cols
                .iter()
                .map(|(t, _)| {
                    let s = size(t);
                    let mut d = r[at..at + s].to_vec();
                    at += s;
                    if big {
                        d.reverse();
                    }
                    match (t.as_str(), s) {
                        ("char" | "int8", _) => d[0] as i8 as f64,
                        (_, 1) => d[0] as f64,
                        ("short" | "int16", _) => i16::from_le_bytes([d[0], d[1]]) as f64,
                        (_, 2) => u16::from_le_bytes([d[0], d[1]]) as f64,
                        (_, 8) => f64::from_le_bytes([d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]]),
                        ("int" | "int32", _) => i32::from_le_bytes([d[0], d[1], d[2], d[3]]) as f64,
                        ("uint" | "uint32", _) => u32::from_le_bytes([d[0], d[1], d[2], d[3]]) as f64,
                        _ => f32::from_le_bytes([d[0], d[1], d[2], d[3]]) as f64,
                    }
                })
                .collect();
            make(&v)
        })
        .collect()
}
/// At most `most` of the points, spread evenly through the list.
pub fn thin<T: Clone>(v: &[T], most: usize) -> Vec<T> {
    let every = v.len().div_ceil(most.max(1)).max(1);
    v.iter().step_by(every).cloned().collect()
}

// ---------- PDF ----------

#[derive(Clone, Debug)]
enum P {
    Num(f64),
    Name(String),
    Ref(usize),
    Arr(Vec<P>),
    Dict(HashMap<String, P>),
    Other,
}
struct PdfIn {
    objs: HashMap<usize, (P, Option<(usize, usize)>)>,
    data: Vec<u8>,
}
fn pdf_value(b: &[u8], i: &mut usize) -> Option<P> {
    let white = |c: u8| matches!(c, b' ' | b'\n' | b'\r' | b'\t' | 0 | 12);
    loop {
        while *i < b.len() && white(b[*i]) {
            *i += 1;
        }
        if *i < b.len() && b[*i] == b'%' {
            while *i < b.len() && b[*i] != b'\n' && b[*i] != b'\r' {
                *i += 1;
            }
            continue;
        }
        break;
    }
    let c = *b.get(*i)?;
    match c {
        b'/' => {
            let s = *i + 1;
            *i = s;
            while *i < b.len() && !white(b[*i]) && !b"/[]<>()%{}".contains(&b[*i]) {
                *i += 1;
            }
            Some(P::Name(String::from_utf8_lossy(&b[s..*i]).into()))
        }
        b'[' => {
            *i += 1;
            let mut v = vec![];
            loop {
                while *i < b.len() && white(b[*i]) {
                    *i += 1;
                }
                if *b.get(*i)? == b']' {
                    *i += 1;
                    return Some(P::Arr(v));
                }
                v.push(pdf_value(b, i)?);
            }
        }
        b'<' if b.get(*i + 1) == Some(&b'<') => {
            *i += 2;
            let mut m = HashMap::new();
            loop {
                while *i < b.len() && white(b[*i]) {
                    *i += 1;
                }
                if *b.get(*i)? == b'>' {
                    *i += 2;
                    return Some(P::Dict(m));
                }
                let P::Name(k) = pdf_value(b, i)? else { return Some(P::Dict(m)) };
                let v = pdf_value(b, i)?;
                m.insert(k, v);
            }
        }
        b'<' => {
            while *i < b.len() && b[*i] != b'>' {
                *i += 1;
            }
            *i += 1;
            Some(P::Other)
        }
        b'(' => {
            let mut deep = 0;
            while *i < b.len() {
                match b[*i] {
                    b'\\' => *i += 1,
                    b'(' => deep += 1,
                    b')' => {
                        deep -= 1;
                        if deep == 0 {
                            *i += 1;
                            break;
                        }
                    }
                    _ => {}
                }
                *i += 1;
            }
            Some(P::Other)
        }
        b'0'..=b'9' | b'+' | b'-' | b'.' => {
            let s = *i;
            *i += 1;
            while *i < b.len() && (b[*i].is_ascii_digit() || b[*i] == b'.' || b[*i] == b'-') {
                *i += 1;
            }
            let t = std::str::from_utf8(&b[s..*i]).unwrap_or("0");
            // "12 0 R" points at another thing
            if t.bytes().all(|c| c.is_ascii_digit()) {
                let mut j = *i;
                while j < b.len() && white(b[j]) {
                    j += 1;
                }
                let g = j;
                while j < b.len() && b[j].is_ascii_digit() {
                    j += 1;
                }
                if j > g {
                    while j < b.len() && white(b[j]) {
                        j += 1;
                    }
                    if b.get(j) == Some(&b'R') && b.get(j + 1).map(|c| !c.is_ascii_alphanumeric()).unwrap_or(true) {
                        *i = j + 1;
                        return Some(P::Ref(t.parse().unwrap_or(0)));
                    }
                }
            }
            Some(P::Num(t.parse().unwrap_or(0.0)))
        }
        _ => {
            let s = *i;
            while *i < b.len() && b[*i].is_ascii_alphanumeric() {
                *i += 1;
            }
            if *i == s {
                *i += 1;
            }
            Some(P::Other)
        }
    }
}
fn find(b: &[u8], what: &[u8], from: usize) -> Option<usize> {
    b.get(from..)?.windows(what.len()).position(|w| w == what).map(|i| i + from)
}
impl PdfIn {
    fn read(data: Vec<u8>) -> PdfIn {
        let mut objs = HashMap::new();
        let mut at = 0;
        while let Some(i) = find(&data, b" obj", at) {
            at = i + 4;
            // the number stands before: "12 0 obj"
            let mut j = i;
            while j > 0 && data[j - 1].is_ascii_digit() {
                j -= 1;
            }
            let mut e = j;
            while e > 0 && data[e - 1] == b' ' {
                e -= 1;
            }
            let mut s = e;
            while s > 0 && data[s - 1].is_ascii_digit() {
                s -= 1;
            }
            let Some(id) = std::str::from_utf8(&data[s..e]).ok().and_then(|t| t.parse::<usize>().ok()) else { continue };
            let mut p = at;
            let Some(v) = pdf_value(&data, &mut p) else { continue };
            let mut q = p;
            while q < data.len() && data[q].is_ascii_whitespace() {
                q += 1;
            }
            let mut body = None;
            if data[q..].starts_with(b"stream") {
                q += 6;
                if data.get(q) == Some(&b'\r') {
                    q += 1;
                }
                if data.get(q) == Some(&b'\n') {
                    q += 1;
                }
                let said = if let P::Dict(d) = &v { if let Some(P::Num(n)) = d.get("Length") { Some(q + *n as usize) } else { None } } else { None };
                let end = said.filter(|e| *e <= data.len() && find(&data[..data.len().min(*e + 20)], b"endstream", *e).is_some()).or_else(|| find(&data, b"endstream", q)).unwrap_or(data.len());
                body = Some((q, end));
                at = end;
            } else {
                at = at.max(p.min(data.len()));
            }
            objs.insert(id, (v, body));
        }
        let mut f = PdfIn { objs, data };
        // things packed together in streams
        let packs: Vec<usize> = f.objs.iter().filter(|(_, o)| matches!(f.get(&o.0, "Type"), Some(P::Name(n)) if n == "ObjStm")).map(|o| *o.0).collect();
        for id in packs {
            let Some(b) = f.stream(id) else { continue };
            let d = f.objs[&id].0.clone();
            let (Some(P::Num(n)), Some(P::Num(first))) = (f.get(&d, "N"), f.get(&d, "First")) else { continue };
            let mut i = 0;
            let mut heads = vec![];
            for _ in 0..n as usize {
                if let (Some(P::Num(a)), Some(P::Num(o))) = (pdf_value(&b, &mut i), pdf_value(&b, &mut i)) {
                    heads.push((a as usize, o as usize + first as usize));
                }
            }
            for (a, mut o) in heads {
                if let Some(v) = pdf_value(&b, &mut o) {
                    f.objs.entry(a).or_insert((v, None));
                }
            }
        }
        f
    }
    fn look(&self, p: &P) -> P {
        match p {
            P::Ref(i) => self.objs.get(i).map(|o| o.0.clone()).unwrap_or(P::Other),
            x => x.clone(),
        }
    }
    fn get(&self, p: &P, key: &str) -> Option<P> {
        if let P::Dict(d) = self.look(p) { d.get(key).map(|x| self.look(x)) } else { None }
    }
    fn stream(&self, id: usize) -> Option<Vec<u8>> {
        use std::io::Read;
        let (d, body) = self.objs.get(&id)?;
        let (a, b) = (*body)?;
        let raw = &self.data[a..b];
        let filter = match self.get(d, "Filter") {
            Some(P::Name(n)) => vec![n],
            Some(P::Arr(l)) => l.iter().filter_map(|x| if let P::Name(n) = x { Some(n.clone()) } else { None }).collect(),
            _ => vec![],
        };
        if filter.is_empty() {
            return Some(raw.to_vec());
        }
        if filter.len() > 1 || filter[0] != "FlateDecode" {
            return None;
        }
        let mut out = vec![];
        let _ = flate2::read::ZlibDecoder::new(raw).read_to_end(&mut out);
        Some(out)
    }
    fn numbers(&self, p: Option<P>) -> Vec<f64> {
        if let Some(P::Arr(l)) = p { l.iter().filter_map(|x| if let P::Num(n) = self.look(x) { Some(n) } else { None }).collect() } else { vec![] }
    }
    fn run(&self, code: &[u8], res: &P, start: [f64; 6], out: &mut Vec<(P2, P2)>, deep: usize) {
        let mut m = start;
        let mut kept = vec![];
        let mut st: Vec<P> = vec![];
        let (mut path, mut from, mut at): (Vec<(P2, P2)>, P2, P2) = (vec![], p2(0.0, 0.0), p2(0.0, 0.0));
        let mut i = 0;
        while i < code.len() {
            let c = code[i];
            if c.is_ascii_whitespace() || c == 0 {
                i += 1;
                continue;
            }
            if !(c.is_ascii_alphabetic() || c == b'\'' || c == b'"') {
                let was = i;
                match pdf_value(code, &mut i) {
                    Some(v) => st.push(v),
                    None => break,
                }
                if i == was {
                    i += 1;
                }
                continue;
            }
            let s = i;
            while i < code.len() && (code[i].is_ascii_alphanumeric() || b"*'\"".contains(&code[i])) {
                i += 1;
            }
            let op = &code[s..i];
            let n: Vec<f64> = st.iter().filter_map(|x| if let P::Num(n) = x { Some(*n) } else { None }).collect();
            let pt = |k: usize, m: &[f64; 6]| n.get(k).zip(n.get(k + 1)).map(|(x, y)| p2(m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])).unwrap_or(p2(0.0, 0.0));
            match op {
                b"q" => kept.push(m),
                b"Q" => m = kept.pop().unwrap_or(start),
                b"cm" if n.len() >= 6 => m = [n[0] * m[0] + n[1] * m[2], n[0] * m[1] + n[1] * m[3], n[2] * m[0] + n[3] * m[2], n[2] * m[1] + n[3] * m[3], n[4] * m[0] + n[5] * m[2] + m[4], n[4] * m[1] + n[5] * m[3] + m[5]],
                b"m" => {
                    at = pt(0, &m);
                    from = at;
                }
                b"l" => {
                    let q = pt(0, &m);
                    path.push((at, q));
                    at = q;
                }
                b"c" | b"v" | b"y" => {
                    let (a, b, e) = match op {
                        b"c" => (pt(0, &m), pt(2, &m), pt(4, &m)),
                        b"v" => (at, pt(0, &m), pt(2, &m)),
                        _ => (pt(0, &m), pt(2, &m), pt(2, &m)),
                    };
                    let o = at;
                    for k in 1..=10 {
                        let t = k as f64 / 10.0;
                        let u = 1.0 - t;
                        let q = o * (u * u * u) + a * (3.0 * u * u * t) + b * (3.0 * u * t * t) + e * (t * t * t);
                        path.push((at, q));
                        at = q;
                    }
                }
                b"h" => {
                    path.push((at, from));
                    at = from;
                }
                b"re" if n.len() >= 4 => {
                    let c = [(0.0, 0.0), (n[2], 0.0), (n[2], n[3]), (0.0, n[3])].map(|(x, y)| p2(m[0] * (n[0] + x) + m[2] * (n[1] + y) + m[4], m[1] * (n[0] + x) + m[3] * (n[1] + y) + m[5]));
                    path.extend((0..4).map(|k| (c[k], c[(k + 1) % 4])));
                    (at, from) = (c[0], c[0]);
                }
                b"S" | b"B" | b"B*" => out.append(&mut path),
                b"s" | b"b" | b"b*" => {
                    path.push((at, from));
                    out.append(&mut path);
                }
                // thin filled shapes are often lines; large areas are not drawn
                b"f" | b"F" | b"f*" => out.append(&mut path),
                b"n" => path.clear(),
                b"BI" => i = find(code, b"EI", i).map(|e| e + 2).unwrap_or(code.len()),
                b"Do" if deep < 5 => {
                    if let Some(P::Name(name)) = st.last() {
                        let x = self.get(res, "XObject").and_then(|d| if let P::Dict(d) = d { d.get(name).cloned() } else { None });
                        if let Some(P::Ref(id)) = x {
                            let d = P::Ref(id);
                            if matches!(self.get(&d, "Subtype"), Some(P::Name(n)) if n == "Form") {
                                let k = self.numbers(self.get(&d, "Matrix"));
                                let k = if k.len() == 6 { k } else { vec![1.0, 0.0, 0.0, 1.0, 0.0, 0.0] };
                                let t = [k[0] * m[0] + k[1] * m[2], k[0] * m[1] + k[1] * m[3], k[2] * m[0] + k[3] * m[2], k[2] * m[1] + k[3] * m[3], k[4] * m[0] + k[5] * m[2] + m[4], k[4] * m[1] + k[5] * m[3] + m[5]];
                                let r = self.get(&d, "Resources").unwrap_or(res.clone());
                                if let Some(b) = self.stream(id) {
                                    self.run(&b, &r, t, out, deep + 1);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
            st.clear();
        }
    }
}
/// The lines of one page of a PDF, in feet on the paper (a point is 1/864 foot).
/// Also gives how many pages there are.
pub fn pdf(data: Vec<u8>, page: usize) -> Result<(Vec<(P2, P2)>, usize), String> {
    if !data.starts_with(b"%PDF") && find(&data[..data.len().min(2000)], b"%PDF", 0).is_none() {
        return Err("This is not a PDF file.".into());
    }
    if find(&data, b"/Encrypt", 0).is_some() {
        return Err("This PDF is locked with a password, so its lines cannot be read.".into());
    }
    let f = PdfIn::read(data);
    let mut pages = vec![];
    let root = f.objs.values().map(|o| &o.0).find(|o| matches!(f.get(o, "Type"), Some(P::Name(n)) if n == "Catalog"));
    let mut todo: Vec<(P, P)> = root.and_then(|r| if let P::Dict(d) = r { d.get("Pages").cloned() } else { None }).map(|p| vec![(p, P::Other)]).unwrap_or_default();
    while let Some((p, res)) = todo.pop() {
        let res = f.get(&p, "Resources").unwrap_or(res);
        if let Some(P::Arr(k)) = f.get(&p, "Kids") {
            if pages.len() + todo.len() < 20000 {
                todo.extend(k.into_iter().rev().map(|x| (x, res.clone())));
            }
        } else {
            pages.push((f.look(&p), res));
        }
    }
    let (p, res) = pages.get(page).ok_or("That page is not in the file.")?;
    let parts: Vec<usize> = match if let P::Dict(d) = p { d.get("Contents").cloned() } else { None } {
        Some(P::Ref(i)) => match f.look(&P::Ref(i)) {
            P::Arr(l) => l.iter().filter_map(|x| if let P::Ref(i) = x { Some(*i) } else { None }).collect(),
            _ => vec![i],
        },
        Some(P::Arr(l)) => l.iter().filter_map(|x| if let P::Ref(i) = x { Some(*i) } else { None }).collect(),
        _ => vec![],
    };
    let mut code = vec![];
    for i in parts {
        code.extend(f.stream(i).unwrap_or_default());
        code.push(b'\n');
    }
    let mut out = vec![];
    let k = 1.0 / 864.0;
    f.run(&code, res, [k, 0.0, 0.0, k, 0.0, 0.0], &mut out, 0);
    out.retain(|(a, b)| a.dist(*b) > 1e-5);
    let mut seen = std::collections::HashSet::new();
    out.retain(|(a, b)| {
        let q = |p: &P2| ((p.x * 1e5).round() as i64, (p.y * 1e5).round() as i64);
        let (x, y) = (q(a), q(b));
        seen.insert(if x < y { (x, y) } else { (y, x) })
    });
    Ok((out, pages.len()))
}

// ---------- XML ----------

#[derive(Clone, Debug, Default)]
pub struct Tag {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub kids: Vec<Tag>,
}
impl Tag {
    pub fn attr(&self, n: &str) -> &str {
        self.attrs.iter().find(|a| a.0 == n).map(|a| a.1.as_str()).unwrap_or("")
    }
    pub fn kid(&self, n: &str) -> Option<&Tag> {
        self.kids.iter().find(|k| k.name == n)
    }
    /// All tags of this name, however deep.
    pub fn all<'a>(&'a self, n: &str, out: &mut Vec<&'a Tag>) {
        for k in &self.kids {
            if k.name == n {
                out.push(k);
            }
            k.all(n, out);
        }
    }
}
pub fn xml(s: &str) -> Tag {
    let plain = |t: &str| t.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
    let mut stack = vec![Tag::default()];
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        stack.last_mut().unwrap().text += &plain(rest[..i].trim());
        rest = &rest[i..];
        if rest.starts_with("<!--") {
            rest = rest.find("-->").map(|j| &rest[j + 3..]).unwrap_or("");
            continue;
        }
        let Some(j) = rest.find('>') else { break };
        let t = &rest[1..j];
        rest = &rest[j + 1..];
        if t.starts_with(['?', '!']) {
            continue;
        }
        if t.starts_with('/') {
            if stack.len() > 1 {
                let k = stack.pop().unwrap();
                stack.last_mut().unwrap().kids.push(k);
            }
            continue;
        }
        let alone = t.ends_with('/');
        let t = t.trim_end_matches('/');
        let (name, mut a) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
        let mut tag = Tag { name: name.rsplit(':').next().unwrap_or(name).to_string(), ..Default::default() };
        while let Some((k, r)) = a.split_once('=') {
            let r = r.trim_start();
            let Some(q) = r.chars().next().filter(|c| *c == '"' || *c == '\'') else { break };
            let Some(e) = r[1..].find(q) else { break };
            tag.attrs.push((k.trim().to_string(), plain(&r[1..1 + e])));
            a = &r[e + 2..];
        }
        if alone { stack.last_mut().unwrap().kids.push(tag) } else { stack.push(tag) }
    }
    while stack.len() > 1 {
        let k = stack.pop().unwrap();
        stack.last_mut().unwrap().kids.push(k);
    }
    stack.pop().unwrap()
}
/// The spaces of a gbXML file: name, outline seen from above, floor height, height.
pub fn gbxml(text: &str) -> Vec<(String, Vec<P2>, f64, f64)> {
    let root = xml(text);
    let mut heads = vec![];
    root.all("gbXML", &mut heads);
    let Some(head) = heads.first() else { return vec![] };
    let k = match head.attr("lengthUnit") {
        "Feet" => 1.0,
        "Inches" => 1.0 / 12.0,
        "Millimeters" => 0.001 * FT,
        "Centimeters" => 0.01 * FT,
        _ => FT,
    };
    let mut spaces = vec![];
    root.all("Space", &mut spaces);
    spaces
        .iter()
        .filter_map(|s| {
            let mut loops = vec![];
            s.all("PolyLoop", &mut loops);
            let rings: Vec<Vec<V3>> = loops.iter().map(|l| l.kids.iter().filter(|c| c.name == "CartesianPoint").filter_map(|c| {
                let n: Vec<f64> = c.kids.iter().filter_map(|x| x.text.trim().parse::<f64>().ok()).map(|x| x * k).collect();
                (n.len() >= 3).then(|| [n[0], n[1], n[2]])
            }).collect()).filter(|r: &Vec<V3>| r.len() > 2).collect();
            let all: Vec<V3> = rings.iter().flatten().copied().collect();
            let (lo, hi) = (all.iter().map(|p| p[2]).fold(f64::MAX, f64::min), all.iter().map(|p| p[2]).fold(f64::MIN, f64::max));
            // the floor is the largest level face at the bottom
            let floor = rings.iter().filter(|r| r.iter().all(|p| (p[2] - lo).abs() < 0.05)).map(|r| r.iter().map(|p| p2(p[0], p[1])).collect::<Vec<_>>()).max_by(|a, b| poly_area(a).abs().total_cmp(&poly_area(b).abs()))?;
            let name = s.kid("Name").map(|n| n.text.clone()).filter(|n| !n.is_empty()).unwrap_or(s.attr("id").to_string());
            Some((name, ccw(floor), lo, if hi - lo > 0.1 { hi - lo } else { 10.0 }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn box_of(b: &Body) -> ([f32; 3], [f32; 3]) {
        b.faces.iter().flat_map(|f| &f.pts).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| ([0, 1, 2].map(|k| l[k].min(p[k])), [0, 1, 2].map(|k| h[k].max(p[k]))))
    }
    #[test]
    fn what_we_write_as_ifc_reads_back() {
        let d = Doc::sample();
        let (levels, bodies) = ifc(&crate::files_out::ifc(&d)).unwrap();
        assert_eq!(levels.len(), d.levels.len());
        assert!(bodies.len() > 10, "{}", bodies.len());
        let walls = d.elems.iter().filter(|e| e.kind == Kind::Wall).count();
        assert_eq!(bodies.iter().filter(|b| b.class.contains("WALL")).count(), walls);
        // the walls stand where they stood
        let (lo, hi) = bodies.iter().filter(|b| b.class.contains("WALL")).map(box_of).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), (a, b)| ([0, 1, 2].map(|k| l[k].min(a[k])), [0, 1, 2].map(|k| h[k].max(b[k]))));
        let pts: Vec<P2> = d.elems.iter().filter(|e| e.kind == Kind::Wall).flat_map(|e| crate::render::elem_geometry(&d, e).0).flat_map(|s| s.poly).collect();
        let (a, b) = bounds(&pts);
        assert!((lo[0] as f64 - a.x).abs() < 0.01 && (hi[1] as f64 - b.y).abs() < 0.01, "{:?} {:?} {:?} {:?}", lo, hi, a, b);
    }
    #[test]
    fn ifc_shapes_cuts_and_colours() {
        let t = "ISO-10303-21;\nDATA;\n#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);\n#2=IFCUNITASSIGNMENT((#1));\n#3=IFCCARTESIANPOINT((0.,0.,0.));\n#4=IFCAXIS2PLACEMENT3D(#3,$,$);\n#5=IFCLOCALPLACEMENT($,#4);\n\
#10=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,3048.,304.8);\n#11=IFCDIRECTION((0.,0.,1.));\n#12=IFCEXTRUDEDAREASOLID(#10,#4,#11,3048.);\n#13=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#12));\n#14=IFCPRODUCTDEFINITIONSHAPE($,$,(#13));\n#15=IFCWALL('a',$,'Caf\\X2\\00E9\\X0\\ wall',$,$,#5,#14,$);\n\
#20=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,1000.,1000.);\n#21=IFCEXTRUDEDAREASOLID(#20,#4,#11,1000.);\n#22=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#21));\n#23=IFCPRODUCTDEFINITIONSHAPE($,$,(#22));\n#24=IFCOPENINGELEMENT('b',$,'o',$,$,#5,#23,$);\n#25=IFCRELVOIDSELEMENT('c',$,$,$,#15,#24);\n\
#30=IFCCOLOURRGB($,1.,0.,0.);\n#31=IFCSURFACESTYLERENDERING(#30,0.,$,$,$,$,$,$,.FLAT.);\n#32=IFCSURFACESTYLE('x',.BOTH.,(#31));\n#33=IFCSTYLEDITEM(#12,(#32),$);\nENDSEC;";
        let (_, b) = ifc(t).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].name, "Café wall");
        assert!(b[0].faces.iter().all(|f| f.paint == Some([255, 0, 0])));
        let (lo, hi) = box_of(&b[0]);
        assert!((hi[0] - lo[0] - 10.0).abs() < 1e-4 && (hi[2] - 10.0).abs() < 1e-4);
        // the opening leaves an underside at its top
        assert!(b[0].faces.iter().any(|f| f.pts.iter().all(|p| (p[2] - 1000.0 / 304.8).abs() < 1e-3)));
    }
    #[test]
    fn a_body_cut_by_a_plane_is_closed_again() {
        let mut f = vec![];
        solid_faces(&Solid { id: 0, poly: rect_pts(p2(0.0, 0.0), 2.0, 2.0, 0.0), z0: 0.0, z1: 2.0, color: [1; 3], alpha: 255 }, &mut f);
        let s = slice(&f, [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]);
        assert_eq!(s.len(), 6);
        assert!(s.iter().flat_map(|f| &f.pts).all(|p| p[2] < 1.0 + 1e-9));
    }
    #[test]
    fn drawings_with_blocks_arcs_and_words() {
        let t = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nB\n10\n0\n20\n0\n0\nLINE\n10\n0\n20\n0\n11\n304.8\n21\n0\n0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nINSERT\n2\nB\n10\n304.8\n20\n0\n50\n90\n0\nLWPOLYLINE\n70\n0\n10\n0\n20\n0\n42\n1\n10\n609.6\n20\n0\n0\nTEXT\n10\n0\n20\n0\n40\n304.8\n1\nHi%%d\n0\nENDSEC\n0\nEOF\n";
        let d = dxf(t, 1.0);
        let (a, b) = d.lines[0];
        assert!((a[0] - 1.0).abs() < 1e-9 && (b[0] - 1.0).abs() < 1e-9 && (b[1] - 1.0).abs() < 1e-9, "{:?} {:?}", a, b);
        // a half circle from the first corner to the next bows to the right of the way
        let low = d.lines[1..].iter().map(|l| l.1[1]).fold(f64::MAX, f64::min);
        assert!((low + 1.0).abs() < 0.02, "{}", low);
        assert_eq!(d.words[0].3, "Hi°");
    }
    #[test]
    fn our_own_pdf_lines_read_back() {
        let d = Doc::sample();
        let v = d.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
        let file = crate::files_out::pdf(&d, &[v.clone()], &HashMap::new());
        let (l, n) = pdf(file, 0).unwrap();
        assert_eq!(n, 1);
        assert!(l.len() > 40, "{}", l.len());
    }
    #[test]
    fn points_clouds_meshes_and_gbxml() {
        assert_eq!(points("id,x,y,z\n1,10,20,30\n2,11,21,31\n3,12,22,32\n", 1.0)[1], [11.0, 21.0, 31.0]);
        assert_eq!(cloud(b"1 2 3 255 0 9\n4 5 6 1 2 3", 1.0)[0].1, [255, 0, 9]);
        let p = b"ply\nformat binary_little_endian 1.0\nelement vertex 1\nproperty float x\nproperty float y\nproperty float z\nend_header\n".to_vec();
        let p: Vec<u8> = p.into_iter().chain([1.0f32, 2.0, 3.0].iter().flat_map(|x| x.to_le_bytes())).collect();
        assert_eq!(cloud(&p, 1.0)[0].0, [1.0, 2.0, 3.0]);
        let d = Doc::sample();
        assert!(!obj(&crate::export::obj(&d), FT).is_empty());
        assert_eq!(stl(&crate::files_out::stl(&d), 0.001 * FT).len(), 1);
        let g = gbxml("<gbXML lengthUnit=\"Feet\"><Space id=\"s\"><Name>Hall &amp; way</Name><PolyLoop><CartesianPoint><Coordinate>0</Coordinate><Coordinate>0</Coordinate><Coordinate>0</Coordinate></CartesianPoint><CartesianPoint><Coordinate>4</Coordinate><Coordinate>0</Coordinate><Coordinate>0</Coordinate></CartesianPoint><CartesianPoint><Coordinate>4</Coordinate><Coordinate>3</Coordinate><Coordinate>0</Coordinate></CartesianPoint></PolyLoop></Space></gbXML>");
        assert_eq!(g[0].0, "Hall & way");
        assert!((poly_area(&g[0].1) - 6.0).abs() < 1e-9);
    }
}
