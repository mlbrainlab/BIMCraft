//! SketchUp models (SKP) as saved by SketchUp 2021 and later. Read here with own code from a
//! study of public sample files: after a short head the file is a packed folder; its
//! `model.dat` holds the model as nested parts, each with a kind, a length and its data, and
//! each material has a small text file with its colour. Lengths are inches.
//!
//! Read: faces with their holes, their edges (hidden ones not drawn, softened ones drawn only
//! at the rim), groups and components where they are placed, colours of materials and their
//! pictures (a picture file in the material's folder, with the size one picture covers, and
//! where it was placed on each face). Not read: words, dimensions, guides, section planes and
//! edges that bound no face.
//! The form SketchUp used before 2021 is told apart and refused.

use crate::model::ShapeFace;
use crate::read::Body;
use std::collections::HashMap;
use std::io::Read;

type V3 = [f64; 3];

/// How every SketchUp file starts: the words "SketchUp Model" in two-byte letters.
const HEAD: [u8; 4] = [0xff, 0xfe, 0xff, 0x0e];
const HEAD_WORDS: &str = "SketchUp Model";
/// The most a packed part may unfold to, and the most faces one file may bring.
const ROOM: u64 = 1 << 30;
const FACES_MOST: usize = 1_500_000;
/// The most shapes that stay apart; more are joined to one.
const BODIES_MOST: usize = 3_000;
/// How deep parts may be placed in parts.
const DEEP_MOST: usize = 24;

// The kinds of parts (numbers as they stand in the file).
const MODEL: u16 = 0x01f4;
const MODEL_THINGS: u16 = 0x01f6;
const MATERIALS: u16 = 0x01f7;
const DEFINITIONS: u16 = 0x01f9;
const ENTITY: u16 = 0x05dc;
const ENTITY_NUMBER: u16 = 0x05de;
const DRAWN: u16 = 0x07d0;
const DRAWN_MATERIAL: u16 = 0x07d1;
const DRAWN_MARKS: u16 = 0x07d3;
const VERTEX: u16 = 0x09c4;
const VERTEX_PLACE: u16 = 0x09c5;
const EDGE: u16 = 0x0bb8;
const EDGE_START: u16 = 0x0bb9;
const EDGE_END: u16 = 0x0bba;
const FACE: u16 = 0x0dac;
const FACE_PLANE: u16 = 0x0dad;
const FACE_LOOPS: u16 = 0x0dae;
const EDGE_USE: u16 = 0x0fa0;
const EDGE_USE_EDGE: u16 = 0x0fa1;
const EDGE_USE_BACKWARDS: u16 = 0x0fa2;
const LOOP: u16 = 0x1194;
const LOOP_USES: u16 = 0x1195;
const THINGS: u16 = 0x1388;
const THINGS_VERTICES: u16 = 0x1389;
const THINGS_EDGES: u16 = 0x138a;
const THINGS_FACES: u16 = 0x138b;
const THINGS_ORDER: u16 = 0x138e;
const DEFINITION: u16 = 0x157c;
const DEFINITION_NAME: u16 = 0x157e;
const PLACED: u16 = 0x1964;
const PLACED_TURN: u16 = 0x1966;
const PLACED_WHAT: u16 = 0x1967;
const MATERIAL: u16 = 0x32c8;
const MATERIAL_NAME: u16 = 0x32cc;
/// Marks of a drawn thing: it is hidden; an edge is softened or smoothed.
const HIDDEN: u64 = 1;
const SOFT: u64 = 8 | 16;

/// Is it a SketchUp file?
pub fn is_one(b: &[u8]) -> bool {
    b.starts_with(&HEAD) && b.len() > 32 && b[4..32].chunks(2).map(|c| c[0] as char).eq(HEAD_WORDS.chars()) && b[4..32].chunks(2).all(|c| c[1] == 0)
}
/// Is it of the newer form (a packed folder after the head)?
fn newer(b: &[u8]) -> bool {
    // the version follows as a second string of two-byte letters
    let n = b.get(35).copied().unwrap_or(0) as usize;
    b.get(32..35) == Some(&[0xff, 0xfe, 0xff]) && b.get(36 + 2 * n..39 + 2 * n) == Some(b"VFF")
}

/// The parts of a stretch of bytes: kind, data.
struct Parts<'a>(&'a [u8]);
impl<'a> Iterator for Parts<'a> {
    type Item = (u16, &'a [u8]);
    fn next(&mut self) -> Option<Self::Item> {
        let b = self.0;
        if b.len() < 6 {
            return None;
        }
        let n = u32::from_le_bytes([b[2], b[3], b[4], b[5]]) as usize;
        let data = b.get(6..6usize.checked_add(n)?)?;
        self.0 = &b[6 + n..];
        Some((u16::from_le_bytes([b[0], b[1]]), data))
    }
}
/// The first part of that kind; then along a path of kinds.
fn part(b: &[u8], kind: u16) -> Option<&[u8]> {
    Parts(b).find(|p| p.0 == kind).map(|p| p.1)
}
fn along<'a>(mut b: &'a [u8], path: &[u16]) -> Option<&'a [u8]> {
    for k in path {
        b = part(b, *k)?;
    }
    Some(b)
}
/// A whole number of one to eight bytes.
fn number(b: &[u8]) -> u64 {
    b.iter().take(8).enumerate().fold(0, |x, (i, c)| x | (*c as u64) << (8 * i))
}
fn reals(b: &[u8]) -> Vec<f64> {
    b.chunks_exact(8).map(|c| f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])).collect()
}
/// The number of a drawn thing, its material and its marks.
fn drawn(b: &[u8]) -> (u64, u64, u64) {
    let Some(d) = part(b, DRAWN) else { return (0, 0, 0) };
    (along(d, &[ENTITY, ENTITY_NUMBER]).map(number).unwrap_or(0), part(d, DRAWN_MATERIAL).map(number).unwrap_or(0), part(d, DRAWN_MARKS).map(number).unwrap_or(0))
}

/// The wanted files of the packed folder that follows the head.
fn unpack(b: &[u8]) -> HashMap<String, Vec<u8>> {
    let mut out = HashMap::new();
    let Some(mut i) = b.windows(4).position(|w| w == b"PK\x03\x04") else { return out };
    let w = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize);
    let d = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as u64);
    let q = |i: usize| b.get(i..i + 8).map(|x| u64::from_le_bytes([x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7]]));
    let mut room = ROOM;
    while b.get(i..i + 4) == Some(b"PK\x03\x04") {
        let (Some(how), Some(mut small), Some(mut large), Some(name_len), Some(more_len)) = (w(i + 8), d(i + 18), d(i + 22), w(i + 26), w(i + 28)) else { break };
        let Some(name) = b.get(i + 30..i + 30 + name_len) else { break };
        let start = i + 30 + name_len + more_len;
        // sizes too large for their four bytes stand in an added field
        let mut at = i + 30 + name_len;
        while at + 4 <= start {
            let (Some(id), Some(n)) = (w(at), w(at + 2)) else { break };
            if id == 1 {
                let mut p = at + 4;
                if large == 0xffff_ffff {
                    large = q(p).unwrap_or(0);
                    p += 8;
                }
                if small == 0xffff_ffff {
                    small = q(p).unwrap_or(0);
                }
            }
            at += 4 + n;
        }
        let Some(end) = start.checked_add(small as usize).filter(|e| *e <= b.len()) else { break };
        let name = String::from_utf8_lossy(name).to_string();
        let picture = |n: &str| [".png", ".jpg", ".jpeg", ".bmp", ".tif", ".tiff"].iter().any(|x| n.to_ascii_lowercase().ends_with(x));
        if name == "model.dat" || (name.starts_with("materials/") && (name.ends_with("/material.xml") || picture(&name))) {
            let mut data = vec![];
            let ok = match how {
                0 => {
                    data = b[start..end].to_vec();
                    true
                }
                8 => flate2::read::DeflateDecoder::new(&b[start..end]).take(room.min(large.max(1))).read_to_end(&mut data).is_ok(),
                _ => false,
            };
            if ok {
                room = room.saturating_sub(data.len() as u64);
                out.insert(name, data);
            }
        }
        i = end;
    }
    out
}

/// The value of a named setting in a line of the materials' text.
fn setting(text: &str, name: &str) -> Option<String> {
    let at = text.find(&format!(" {name}=\""))? + name.len() + 3;
    let end = text[at..].find('"')?;
    Some(text[at..at + end].replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
}

/// A colour of a material, and whether one sees through it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Paint {
    rgb: [u8; 3],
    glass: bool,
    /// the short number of its name (`crate::pattern::key`), which its picture goes by
    mat: u32,
    /// how wide and high one picture is, in inches
    size: [f64; 2],
}

// Where a picture lies on a face: a face keeps, for its front, whether its picture was placed
// by hand, and a matrix that takes a point of the picture (in inches) to the face's plane.
const PICTURE_PLACES: [u16; 5] = [0x05dd, 0x36b1, 0x36b2, 0x2710, 0x2711];
const PLACING: u16 = 0x2713;
const PLACING_SET: u16 = 0x2714;
const PLACING_MATRIX: u16 = 0x2715;

/// The axes SketchUp lays a face's plane out on (those of the "arbitrary axis" rule): the
/// first runs level, unless the face is close to level.
fn plane_axes(n: V3) -> (V3, V3) {
    let x = if n[0].abs() < 1.0 / 64.0 && n[1].abs() < 1.0 / 64.0 { unit(cross([0.0, 1.0, 0.0], n)) } else { unit(cross([0.0, 0.0, 1.0], n)) };
    (x, unit(cross(n, x)))
}
/// A matrix that takes the face's plane to the picture: the turned round one of the face's own
/// (three columns of three), when it can be turned round.
fn picture_of_plane(m: &[f64]) -> Option<[[f64; 3]; 3]> {
    let a = |r: usize, c: usize| m[c * 3 + r];
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1)) - a(0, 1) * (a(1, 0) * a(2, 2) - a(1, 2) * a(2, 0)) + a(0, 2) * (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0));
    if m.len() != 9 || !m.iter().all(|x| x.is_finite()) || det.abs() < 1e-12 {
        return None;
    }
    let co = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        a(r1, c1) * a(r2, c2) - a(r1, c2) * a(r2, c1)
    };
    Some(std::array::from_fn(|r| std::array::from_fn(|c| co(c, r) / det)))
}

/// The most pixels across a material's picture is kept at (as large as the window draws it).
const PICTURE_MOST: u32 = 512;

/// One face in the lengths of its own part.
struct Face {
    outer: Vec<V3>,
    holes: Vec<Vec<V3>>,
    normal: V3,
    material: u64,
    /// its sides that are drawn; those that are softened, with the edge's number
    lines: Vec<(V3, V3)>,
    soft: Vec<(V3, V3, u64)>,
    /// are all its sides drawn and has it no hole?
    plain: bool,
    /// the axes of its plane, and where its picture was placed by hand
    axes: (V3, V3),
    placed: Option<[[f64; 3]; 3]>,
}
/// A group, component or picture placed in a part.
struct Placed {
    turn: Turn,
    what: u64,
    material: u64,
}
/// What one part holds.
#[derive(Default)]
struct Things {
    faces: Vec<Face>,
    placed: Vec<Placed>,
    /// softened edges: the faces they lie between
    between: HashMap<u64, Vec<usize>>,
}
/// What was passed over.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Left {
    /// edges that bound no face
    pub edges: usize,
    /// hidden faces, groups and components
    pub hidden: usize,
    /// faces that could not be put together
    pub broken: usize,
    /// was the reading stopped because the file is too large?
    pub cut: bool,
}

/// A placing: three rows that turn and stretch, a shift, and one number that shrinks all.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn {
    m: [V3; 3],
    t: V3,
}
impl Turn {
    const SAME: Turn = Turn { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };
    fn of(n: &[f64]) -> Turn {
        if n.len() < 12 || n.iter().any(|x| !x.is_finite()) {
            return Turn::SAME;
        }
        let w = n.get(12).copied().filter(|w| w.abs() > 1e-12).unwrap_or(1.0);
        Turn { m: [[n[0] / w, n[1] / w, n[2] / w], [n[3] / w, n[4] / w, n[5] / w], [n[6] / w, n[7] / w, n[8] / w]], t: [n[9] / w, n[10] / w, n[11] / w] }
    }
    fn dir(&self, p: V3) -> V3 {
        std::array::from_fn(|i| self.m[i][0] * p[0] + self.m[i][1] * p[1] + self.m[i][2] * p[2])
    }
    fn at(&self, p: V3) -> V3 {
        let d = self.dir(p);
        [d[0] + self.t[0], d[1] + self.t[1], d[2] + self.t[2]]
    }
    /// First `inner`, then this one.
    fn then(&self, inner: &Turn) -> Turn {
        let col = |j: usize| self.dir([inner.m[0][j], inner.m[1][j], inner.m[2][j]]);
        let (a, b, c) = (col(0), col(1), col(2));
        Turn { m: std::array::from_fn(|i| [a[i], b[i], c[i]]), t: self.at(inner.t) }
    }
    /// Does it turn things inside out (a mirror)?
    fn mirrors(&self) -> bool {
        dot(cross(self.m[0], self.m[1]), self.m[2]) < 0.0
    }
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l < 1e-300 { [0.0, 0.0, 1.0] } else { [a[0] / l, a[1] / l, a[2] / l] }
}
/// The way an outline looks: twice its area as an arrow (anticlockwise seen against it).
fn looks(p: &[V3]) -> V3 {
    let mut n = [0.0; 3];
    for (i, a) in p.iter().enumerate() {
        let b = p[(i + 1) % p.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
}

/// Reads what a part holds: its faces and what is placed in it.
fn things(b: &[u8], left: &mut Left) -> Things {
    let mut out = Things::default();
    let mut points: HashMap<u64, V3> = HashMap::new();
    for (_, v) in Parts(part(b, THINGS_VERTICES).unwrap_or(&[])).filter(|p| p.0 == VERTEX) {
        let p = reals(part(v, VERTEX_PLACE).unwrap_or(&[]));
        if p.len() == 3 && p.iter().all(|x| x.is_finite() && x.abs() < 1e12) {
            points.insert(along(v, &[ENTITY, ENTITY_NUMBER]).map(number).unwrap_or(0), [p[0], p[1], p[2]]);
        }
    }
    // an edge: its two ends, its marks, and whether a face uses it
    let mut edges: HashMap<u64, (V3, V3, u64, bool)> = HashMap::new();
    for (_, e) in Parts(part(b, THINGS_EDGES).unwrap_or(&[])).filter(|p| p.0 == EDGE) {
        let (id, _, marks) = drawn(e);
        let end = |k: u16| part(e, k).map(number).and_then(|n| points.get(&n)).copied();
        if let (Some(a), Some(z)) = (end(EDGE_START), end(EDGE_END)) {
            edges.insert(id, (a, z, marks, false));
        }
    }
    for (_, f) in Parts(part(b, THINGS_FACES).unwrap_or(&[])).filter(|p| p.0 == FACE) {
        let (_, material, marks) = drawn(f);
        let mut loops: Vec<Vec<V3>> = vec![];
        let (mut lines, mut soft, mut whole) = (vec![], vec![], true);
        for (_, l) in Parts(part(f, FACE_LOOPS).unwrap_or(&[])).filter(|p| p.0 == LOOP) {
            let mut pts = vec![];
            for (_, u) in Parts(part(l, LOOP_USES).unwrap_or(&[])).filter(|p| p.0 == EDGE_USE) {
                let id = part(u, EDGE_USE_EDGE).map(number).unwrap_or(0);
                let Some(e) = edges.get_mut(&id) else {
                    whole = false;
                    continue;
                };
                e.3 = true;
                pts.push(if part(u, EDGE_USE_BACKWARDS).map(number).unwrap_or(0) != 0 { e.1 } else { e.0 });
                if e.2 & HIDDEN != 0 {
                } else if e.2 & SOFT != 0 {
                    soft.push((e.0, e.1, id));
                } else {
                    lines.push((e.0, e.1));
                }
            }
            if pts.len() >= 3 {
                loops.push(pts);
            } else {
                whole = false;
            }
        }
        if marks & HIDDEN != 0 {
            left.hidden += 1;
            continue;
        }
        if loops.is_empty() || !whole {
            left.broken += 1;
            continue;
        }
        let plane = reals(part(f, FACE_PLANE).unwrap_or(&[]));
        let mut outer = loops.remove(0);
        // seen from its front the outline runs anticlockwise
        let mut normal = unit(looks(&outer));
        if plane.len() >= 3 && plane.iter().all(|x| x.is_finite()) && dot(normal, [plane[0], plane[1], plane[2]]) < 0.0 {
            outer.reverse();
            normal = [-normal[0], -normal[1], -normal[2]];
        }
        let edges_all = outer.len() + loops.iter().map(|l| l.len()).sum::<usize>();
        for s in &soft {
            out.between.entry(s.2).or_default().push(out.faces.len());
        }
        let axes = plane_axes(if plane.len() >= 3 && plane.iter().all(|x| x.is_finite()) { unit([plane[0], plane[1], plane[2]]) } else { normal });
        let placing = part(f, DRAWN).and_then(|d| part(d, ENTITY)).and_then(|e| along(e, &PICTURE_PLACES)).and_then(|p| part(p, PLACING));
        let placed = placing.filter(|p| part(p, PLACING_SET).map(number).unwrap_or(0) != 0).and_then(|p| picture_of_plane(&reals(part(p, PLACING_MATRIX).unwrap_or(&[]))));
        out.faces.push(Face { plain: loops.is_empty() && lines.len() == edges_all, outer, holes: loops, normal, material, lines, soft, axes, placed });
    }
    left.edges += edges.values().filter(|e| !e.3 && e.2 & HIDDEN == 0).count();
    // what is placed: components stand in a list, groups and pictures each in a cover of their own
    fn placed(b: &[u8], deep: usize, out: &mut Vec<Placed>, left: &mut Left) {
        for (k, v) in Parts(b) {
            if k == PLACED {
                let (_, material, marks) = drawn(v);
                if marks & HIDDEN != 0 {
                    left.hidden += 1;
                } else {
                    out.push(Placed { turn: Turn::of(&reals(part(v, PLACED_TURN).unwrap_or(&[]))), what: part(v, PLACED_WHAT).map(number).unwrap_or(0), material });
                }
            } else if deep < 3 && !matches!(k, DRAWN | ENTITY | THINGS | THINGS_VERTICES | THINGS_EDGES | THINGS_FACES | THINGS_ORDER) {
                placed(v, deep + 1, out, left);
            }
        }
    }
    placed(b, 0, &mut out.placed, left);
    out
}

/// A hole is joined to the outline around it by a cut there and back, so that one outline
/// remains. Works in the flat of the face.
fn joined(outer: Vec<V3>, holes: &[Vec<V3>], normal: V3) -> Vec<V3> {
    if holes.is_empty() {
        return outer;
    }
    // two ways across the face
    let u = unit(cross(normal, if normal[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    let v = cross(normal, u);
    let flat = |p: &V3| [dot(*p, u), dot(*p, v)];
    let crosses = |a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]| {
        let side = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
        let (s1, s2, s3, s4) = (side(a, b, c), side(a, b, d), side(c, d, a), side(c, d, b));
        s1 * s2 < -1e-12 && s3 * s4 < -1e-12
    };
    let mut ring = outer;
    // the holes from the right to the left
    let mut order: Vec<&Vec<V3>> = holes.iter().collect();
    let right = |h: &Vec<V3>| h.iter().map(|p| flat(p)[0]).fold(f64::MIN, f64::max);
    order.sort_by(|a, b| right(b).total_cmp(&right(a)));
    for (n, hole) in order.iter().enumerate() {
        // a hole runs the other way round than the outline
        let mut hole: Vec<V3> = (*hole).clone();
        if dot(looks(&hole), normal) > 0.0 {
            hole.reverse();
        }
        let r2: Vec<[f64; 2]> = ring.iter().map(flat).collect();
        let h2: Vec<[f64; 2]> = hole.iter().map(flat).collect();
        // the sides nothing may cross: the outline so far and the holes still to come
        let mut walls: Vec<([f64; 2], [f64; 2])> = (0..r2.len()).map(|i| (r2[i], r2[(i + 1) % r2.len()])).collect();
        for other in order.iter().skip(n + 1).chain(std::iter::once(&&hole)) {
            let o: Vec<[f64; 2]> = other.iter().map(flat).collect();
            walls.extend((0..o.len()).map(|i| (o[i], o[(i + 1) % o.len()])));
        }
        // the shortest free way between a corner of the hole and one of the outline
        let mut pairs: Vec<(f64, usize, usize)> = vec![];
        for (i, a) in h2.iter().enumerate() {
            for (j, b) in r2.iter().enumerate() {
                pairs.push(((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2), i, j));
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let best = pairs.iter().take(4000).find(|(_, i, j)| !walls.iter().any(|w| crosses(h2[*i], r2[*j], w.0, w.1))).or(pairs.first()).copied();
        let Some((_, i, j)) = best else { continue };
        let mut next = Vec::with_capacity(ring.len() + hole.len() + 2);
        next.extend_from_slice(&ring[..=j]);
        next.extend_from_slice(&hole[i..]);
        next.extend_from_slice(&hole[..=i]);
        next.extend_from_slice(&ring[j..]);
        ring = next;
    }
    ring
}

/// Everything the file needs for laying its parts out.
struct File {
    parts: HashMap<u64, (String, Things)>,
    paints: HashMap<u64, Paint>,
}
impl File {
    /// Lays a part's faces out where it is placed, and those of the parts placed in it.
    fn lay(&self, t: &Things, turn: &Turn, material: u64, deep: usize, out: &mut Vec<ShapeFace>, left: &mut Left) {
        // inches to feet
        let g = |p: V3| {
            let q = turn.at(p);
            [(q[0] / 12.0) as f32, (q[1] / 12.0) as f32, (q[2] / 12.0) as f32]
        };
        let mirror = turn.mirrors();
        for f in &t.faces {
            if out.len() >= FACES_MOST {
                left.cut = true;
                return;
            }
            let local = joined(f.outer.clone(), &f.holes, f.normal);
            let shown = if f.material != 0 { f.material } else { material };
            let paint = self.paints.get(&shown);
            // where each corner lies on the picture: as placed on the face by hand (only for
            // its own material), else its plane's own place, picture by picture
            let mut uv: Vec<[f32; 2]> = match paint.filter(|p| p.mat != 0) {
                Some(p) => local
                    .iter()
                    .map(|q| {
                        let (x, y) = (dot(*q, f.axes.0), dot(*q, f.axes.1));
                        let (u, v) = match f.placed.filter(|_| f.material != 0) {
                            Some(m) => {
                                let h: [f64; 3] = std::array::from_fn(|r| m[r][0] * x + m[r][1] * y + m[r][2]);
                                if h[2].abs() > 1e-12 { (h[0] / h[2], h[1] / h[2]) } else { (x, y) }
                            }
                            None => (x, y),
                        };
                        [(u / p.size[0]) as f32, (v / p.size[1]) as f32]
                    })
                    .collect(),
                None => vec![],
            };
            let mut pts: Vec<[f32; 3]> = local.into_iter().map(g).collect();
            if mirror {
                pts.reverse();
                uv.reverse();
            }
            let lines = if f.plain { None } else { Some(f.lines.iter().map(|l| [g(l.0), g(l.1)]).collect()) };
            // a softened side shows only where the face beside it looks away
            let mut soft = vec![];
            for s in &f.soft {
                let beside = t.between.get(&s.2).and_then(|l| l.iter().map(|i| &t.faces[*i]).find(|o| !std::ptr::eq(*o, f)));
                if let Some(o) = beside {
                    let n = unit(turn.dir(o.normal));
                    let n = if mirror { [-n[0], -n[1], -n[2]] } else { n };
                    soft.push(([g(s.0), g(s.1)], [n[0] as f32, n[1] as f32, n[2] as f32]));
                }
            }
            out.push(ShapeFace { pts, lines, glass: paint.is_some_and(|p| p.glass), paint: paint.map(|p| p.rgb), mat: paint.map_or(0, |p| p.mat), soft, uv });
        }
        for p in &t.placed {
            let Some((_, inner)) = self.parts.get(&p.what) else { continue };
            if deep >= DEEP_MOST {
                left.cut = true;
                continue;
            }
            self.lay(inner, &turn.then(&p.turn), if p.material != 0 { p.material } else { material }, deep + 1, out, left);
        }
    }
}

/// Reads a SketchUp model: its shapes (the loose faces as one, then each group and component
/// placed in the model) with lengths in feet, and what was passed over.
pub fn read(b: &[u8]) -> Result<(Vec<Body>, Left), String> {
    read_all(b).map(|(bodies, left, _)| (bodies, left))
}

/// The same, with the pictures of its materials: each material's name and its picture, made
/// at most `PICTURE_MOST` pixels across and kept in the project, at the real size one picture
/// covers (the faces made of it name it).
pub fn read_all(b: &[u8]) -> Result<(Vec<Body>, Left, Vec<(String, crate::pattern::MatPic)>), String> {
    if !is_one(b) {
        return Err("This is not a SketchUp file.".into());
    }
    if !newer(b) {
        return Err("This SketchUp file is in the form used before SketchUp 2021, which BIMCraft cannot read. Open it in SketchUp 2021 or later and save it again, or save it there as COLLADA, DWG or IFC.".into());
    }
    let files = unpack(b);
    let model = files.get("model.dat").and_then(|m| part(m, MODEL)).ok_or("This SketchUp file could not be opened: its model part is missing or damaged.")?;
    // colours by the materials' names, and their pictures
    let mut by_name: HashMap<String, Paint> = HashMap::new();
    let mut pictures: Vec<(String, crate::pattern::MatPic)> = vec![];
    for (name, data) in files.iter().filter(|f| f.0 != "model.dat" && f.0.ends_with("/material.xml")) {
        let text = String::from_utf8_lossy(data);
        let n = |k: &str| setting(&text, k).and_then(|v| v.trim().parse::<f64>().ok());
        if let (Some(r), Some(g), Some(bl)) = (n("colorRed"), n("colorGreen"), n("colorBlue")) {
            let glass = n("useTrans").unwrap_or(0.0) != 0.0 && n("trans").unwrap_or(1.0) < 0.75;
            let folder = name.trim_start_matches("materials/").trim_end_matches("/material.xml").to_string();
            let own = setting(&text, "name").unwrap_or(folder.clone());
            let mut paint = Paint { rgb: [r.clamp(0.0, 255.0) as u8, g.clamp(0.0, 255.0) as u8, bl.clamp(0.0, 255.0) as u8], glass, mat: 0, size: [12.0, 12.0] };
            // its picture: a file in the material's own folder, and the size one picture covers
            // (inches; set as the picture's width and height in SketchUp)
            if n("hasTexture").unwrap_or(0.0) != 0.0 {
                let file = setting(&text, "path").map(|p| format!("materials/{folder}/{}", p.trim_start_matches("./")));
                if let Some(img) = file.and_then(|f| files.get(&f)).and_then(|b| image::load_from_memory(b).ok()) {
                    let img = if img.width().max(img.height()) > PICTURE_MOST { img.thumbnail(PICTURE_MOST, PICTURE_MOST) } else { img };
                    let mut out = std::io::Cursor::new(vec![]);
                    let (made, ext) = if img.color().has_alpha() { (img.write_to(&mut out, image::ImageFormat::Png), "png") } else { (img.to_rgb8().write_to(&mut out, image::ImageFormat::Jpeg), "jpg") };
                    let (w, h) = (n("xScale").filter(|v| *v > 1e-6).unwrap_or(12.0) / 12.0, n("yScale").filter(|v| *v > 1e-6).unwrap_or(12.0) / 12.0);
                    if made.is_ok() {
                        let bytes = out.into_inner();
                        // (named after the model's material and what it shows, so that two
                        // models' pictures of one name stay apart)
                        let tag = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3));
                        // (a name no material of the project has, so that none of its patterns
                        // or pictures shows here instead; one picture, one name)
                        let named = format!("{own} (SketchUp {:06x})", tag >> 40);
                        paint.mat = crate::pattern::key(&named);
                        paint.size = [w * 12.0, h * 12.0];
                        pictures.push((named, crate::pattern::MatPic { file: format!("SketchUp/{tag:016x}.{ext}"), w, h, inline: crate::pattern::to_letters(&bytes) }));
                    }
                }
            }
            by_name.insert(own, paint);
            by_name.entry(folder).or_insert(paint);
        }
    }
    let mut left = Left::default();
    let mut file = File { parts: HashMap::new(), paints: HashMap::new() };
    fn materials(b: &[u8], deep: usize, by_name: &HashMap<String, Paint>, out: &mut HashMap<u64, Paint>) {
        for (k, v) in Parts(b) {
            if k == MATERIAL {
                let name = String::from_utf8_lossy(part(v, MATERIAL_NAME).unwrap_or(&[])).to_string();
                if let Some(p) = by_name.get(&name) {
                    out.insert(along(v, &[ENTITY, ENTITY_NUMBER]).map(number).unwrap_or(0), *p);
                }
            } else if deep < 3 {
                materials(v, deep + 1, by_name, out);
            }
        }
    }
    materials(part(model, MATERIALS).unwrap_or(&[]), 0, &by_name, &mut file.paints);
    fn definitions(b: &[u8], deep: usize, out: &mut HashMap<u64, (String, Things)>, left: &mut Left) {
        for (k, v) in Parts(b) {
            if k == DEFINITION {
                if let Some(t) = part(v, THINGS) {
                    let name = String::from_utf8_lossy(part(v, DEFINITION_NAME).unwrap_or(&[])).to_string();
                    out.insert(along(t, &[DRAWN, ENTITY, ENTITY_NUMBER]).map(number).unwrap_or(0), (name, things(t, left)));
                }
            } else if deep < 3 {
                definitions(v, deep + 1, out, left);
            }
        }
    }
    // what the parts leave out counts once, however often they are placed
    definitions(part(model, DEFINITIONS).unwrap_or(&[]), 0, &mut file.parts, &mut left);
    let top = things(along(model, &[MODEL_THINGS, THINGS]).ok_or("This SketchUp file could not be opened: its model part is missing or damaged.")?, &mut left);
    let mut out: Vec<Body> = vec![];
    let mut loose = vec![];
    file.lay(&Things { faces: top.faces, placed: vec![], between: top.between }, &Turn::SAME, 0, 0, &mut loose, &mut left);
    if !loose.is_empty() {
        out.push(Body { class: "Mesh".into(), name: "Model".into(), faces: loose });
    }
    let mut count = loose_count(&out);
    for p in &top.placed {
        let Some((name, inner)) = file.parts.get(&p.what) else { continue };
        let mut faces = vec![];
        file.lay(inner, &p.turn, p.material, 1, &mut faces, &mut left);
        count += faces.len();
        if !faces.is_empty() {
            // a group's name is a long number of its own: plain words instead
            let name = if name.is_empty() || (name.len() >= 36 && name.chars().take(36).all(|c| c.is_ascii_hexdigit() || c == '-')) { "Group".to_string() } else { name.clone() };
            out.push(Body { class: "Mesh".into(), name, faces });
        }
        if count >= FACES_MOST {
            left.cut = true;
            break;
        }
    }
    if out.len() > BODIES_MOST {
        let faces = out.into_iter().flat_map(|b| b.faces).collect();
        out = vec![Body { class: "Mesh".into(), name: "Model".into(), faces }];
    }
    // (only the pictures some face shows)
    let used: std::collections::HashSet<u32> = out.iter().flat_map(|b| &b.faces).map(|f| f.mat).collect();
    pictures.retain(|(n, _)| used.contains(&crate::pattern::key(n)));
    Ok((out, left, pictures))
}
fn loose_count(b: &[Body]) -> usize {
    b.iter().map(|b| b.faces.len()).sum()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn p(kind: u16, data: &[u8]) -> Vec<u8> {
        let mut out = kind.to_le_bytes().to_vec();
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }
    fn all(l: &[Vec<u8>]) -> Vec<u8> {
        l.concat()
    }
    fn base(id: u16, material: u16, marks: u8) -> Vec<u8> {
        let mut inner = p(ENTITY, &p(ENTITY_NUMBER, &id.to_le_bytes()));
        if material != 0 {
            inner.extend(p(DRAWN_MATERIAL, &material.to_le_bytes()));
        }
        inner.extend(p(DRAWN_MARKS, &[marks]));
        p(DRAWN, &inner)
    }
    fn vertex(id: u16, at: V3) -> Vec<u8> {
        p(VERTEX, &all(&[p(ENTITY, &p(ENTITY_NUMBER, &id.to_le_bytes())), p(VERTEX_PLACE, &at.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>())]))
    }
    fn edge(id: u16, a: u16, b: u16, marks: u8) -> Vec<u8> {
        p(EDGE, &all(&[base(id, 0, marks), p(EDGE_START, &a.to_le_bytes()), p(EDGE_END, &b.to_le_bytes())]))
    }
    fn face(id: u16, material: u16, marks: u8, normal: V3, loops: &[&[(u16, u8)]]) -> Vec<u8> {
        let l: Vec<Vec<u8>> = loops.iter().map(|l| p(LOOP, &p(LOOP_USES, &all(&l.iter().map(|(e, back)| p(EDGE_USE, &all(&[p(EDGE_USE_EDGE, &e.to_le_bytes()), p(EDGE_USE_BACKWARDS, &[*back])]))).collect::<Vec<_>>())))).collect();
        let plane: Vec<u8> = normal.iter().chain(&[0.0]).flat_map(|x| x.to_le_bytes()).collect();
        p(FACE, &all(&[base(id, material, marks), p(FACE_PLANE, &plane), p(FACE_LOOPS, &all(&l))]))
    }
    fn placed(id: u16, what: u16, turn: [f64; 13], material: u16, marks: u8) -> Vec<u8> {
        p(PLACED, &all(&[base(id, material, marks), p(PLACED_TURN, &turn.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()), p(PLACED_WHAT, &what.to_le_bytes())]))
    }
    /// A file as SketchUp lays it out, around a model part.
    pub fn file(model: &[u8], materials: &[(&str, &str)]) -> Vec<u8> {
        let mut out = HEAD.to_vec();
        out.extend(HEAD_WORDS.encode_utf16().flat_map(|c| c.to_le_bytes()));
        out.extend([0xff, 0xfe, 0xff, 8]);
        out.extend("{21.0.0}".encode_utf16().flat_map(|c| c.to_le_bytes()));
        out.extend(b"VFF\x08\x00\x01\x00\x08\x00\x01\x02\x03\x04");
        let mut parts: Vec<(String, Vec<u8>)> = materials.iter().map(|(n, t)| (format!("materials/{n}/material.xml"), t.as_bytes().to_vec())).collect();
        parts.push(("model.dat".into(), p(MODEL, model)));
        out.extend(crate::dwf::pack(&parts));
        out
    }
    /// A model for tests: a red square of 10 ft lying loose; a part with a 4 ft square that
    /// has a 2 ft hole, placed three times (as it is; turned a quarter, twice as large and
    /// moved; mirrored inside a group), a hidden face, a hidden placing and a loose edge.
    pub fn sample() -> Vec<u8> {
        let i = 12.0;
        let square = |first: u16, lo: f64, hi: f64| -> Vec<Vec<u8>> { vec![vertex(first, [lo, lo, 0.0]), vertex(first + 1, [hi, lo, 0.0]), vertex(first + 2, [hi, hi, 0.0]), vertex(first + 3, [lo, hi, 0.0])] };
        let ring = |first: u16, v: u16, marks: u8| -> Vec<Vec<u8>> { (0..4).map(|k| edge(first + k, v + k, v + (k + 1) % 4, marks)).collect() };
        // the part with the hole: numbers 100 and up
        let part_things = p(
            THINGS,
            &all(&[
                base(100, 0, 6),
                p(THINGS_VERTICES, &all(&[square(101, 0.0, 4.0 * i), square(111, 1.0 * i, 3.0 * i)].concat())),
                p(THINGS_EDGES, &all(&[ring(121, 101, 6), ring(131, 111, 6)].concat())),
                p(THINGS_FACES, &face(141, 0, 6, [0.0, 0.0, 1.0], &[&[(121, 0), (122, 0), (123, 0), (124, 0)], &[(134, 1), (133, 1), (132, 1), (131, 1)]])),
            ]),
        );
        // a group that holds the part mirrored: numbers 200 and up
        let group_things = p(THINGS, &all(&[base(200, 0, 6), p(0x138d, &p(0x1d4c, &placed(201, 100, [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], 0, 6)))]));
        let definitions = p(DEFINITIONS, &p(0x1770, &p(0x1771, &all(&[p(DEFINITION, &all(&[part_things, p(DEFINITION_NAME, b"Plate")])), p(DEFINITION, &all(&[group_things, p(DEFINITION_NAME, b"e11686e2-0c1b-4fe3-91c4-020887c23961")]))]))));
        let materials = p(MATERIALS, &p(0x30d4, &p(0x30d5, &all(&[p(MATERIAL, &all(&[p(ENTITY, &p(ENTITY_NUMBER, &[7])), p(MATERIAL_NAME, b"Red & more")])), p(MATERIAL, &all(&[p(ENTITY, &p(ENTITY_NUMBER, &[8])), p(MATERIAL_NAME, b"Pane")]))]))));
        let quarter = [0.0, -2.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 20.0 * i, 0.0, 5.0 * i, 1.0];
        let same = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let far = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, -30.0 * i, 0.0, 0.0, 1.0];
        let top = p(
            THINGS,
            &all(&[
                base(1, 0, 6),
                p(THINGS_VERTICES, &all(&[square(11, 0.0, 10.0 * i), vec![vertex(15, [0.0, 0.0, 9.0]), vertex(16, [0.0, 0.0, 99.0])]].concat())),
                p(THINGS_EDGES, &all(&[ring(21, 11, 6), vec![edge(25, 15, 16, 6)]].concat())),
                p(THINGS_FACES, &all(&[face(31, 7, 6, [0.0, 0.0, 1.0], &[&[(21, 0), (22, 0), (23, 0), (24, 0)]]), face(32, 0, 7, [0.0, 0.0, 1.0], &[&[(21, 0), (22, 0), (23, 0), (24, 0)]])])),
                p(0x138c, &all(&[placed(41, 100, same, 8, 6), placed(42, 100, quarter, 0, 6), placed(43, 100, same, 0, 7)])),
                p(0x138d, &p(0x1d4c, &placed(44, 200, far, 0, 6))),
                p(THINGS_ORDER, &[2, 1, 1]),
            ]),
        );
        let red = "<?xml version=\"1.0\"?>\n<materialDocument>\n  <mat:material name=\"Red &amp; more\" type=\"0\" colorRed=\"200\" colorGreen=\"10\" colorBlue=\"20\" trans=\"1\" useTrans=\"0\" hasTexture=\"0\" />\n</materialDocument>";
        let pane = "<materialDocument><mat:material name=\"Pane\" colorRed=\"1\" colorGreen=\"2\" colorBlue=\"3\" trans=\"0.3\" useTrans=\"1\" /></materialDocument>";
        file(&all(&[materials, definitions, p(MODEL_THINGS, &top)]), &[("Red_more", red), ("Pane", pane)])
    }

    #[test]
    fn a_sketchup_model_is_read() {
        let b = sample();
        assert!(is_one(&b) && newer(&b));
        let (bodies, left) = read(&b).unwrap();
        assert_eq!(bodies.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Model", "Plate", "Plate", "Group"]);
        assert_eq!(left, Left { edges: 1, hidden: 2, broken: 0, cut: false });
        let span = |b: &Body| b.faces.iter().flat_map(|f| &f.pts).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| (std::array::from_fn(|i| lo[i].min(p[i])), std::array::from_fn(|i| hi[i].max(p[i]))));
        let near = |a: ([f32; 3], [f32; 3]), lo: [f32; 3], hi: [f32; 3]| (0..3).all(|i| (a.0[i] - lo[i]).abs() < 1e-4 && (a.1[i] - hi[i]).abs() < 1e-4);
        // the loose square: 10 ft, red, every side drawn
        let m = &bodies[0].faces;
        assert!(m.len() == 1 && m[0].pts.len() == 4 && m[0].lines.is_none() && m[0].paint == Some([200, 10, 20]) && !m[0].glass);
        assert!(near(span(&bodies[0]), [0.0; 3], [10.0, 10.0, 0.0]));
        // the plate as it is: the hole is cut in (4 + 4 corners and the cut there and back),
        // its 8 sides are drawn, and it takes the see-through material of its placing
        let f = &bodies[1].faces[0];
        assert!(f.pts.len() == 10 && f.lines.as_ref().unwrap().len() == 8 && f.glass && f.paint == Some([1, 2, 3]), "{f:?}");
        assert!(near(span(&bodies[1]), [0.0; 3], [4.0, 4.0, 0.0]));
        let area = |f: &ShapeFace| {
            let n = looks(&f.pts.iter().map(|p| p.map(|x| x as f64)).collect::<Vec<_>>());
            n[2] * 0.5
        };
        assert!((area(f) - 12.0).abs() < 1e-4, "{}", area(f));
        // turned a quarter, twice as large, at 20 ft and 5 ft up: it reaches to the left of 20 ft
        assert!(near(span(&bodies[2]), [12.0, 0.0, 5.0], [20.0, 8.0, 5.0]), "{:?}", span(&bodies[2]));
        assert!((area(&bodies[2].faces[0]) - 48.0).abs() < 1e-3);
        // mirrored in its group and moved: still seen from above
        assert!(near(span(&bodies[3]), [-34.0, 0.0, 0.0], [-30.0, 4.0, 0.0]), "{:?}", span(&bodies[3]));
        assert!((area(&bodies[3].faces[0]) - 12.0).abs() < 1e-4, "{}", area(&bodies[3].faces[0]));
        // the older form is told apart; broken files do not crash
        let mut old = b[..60].to_vec();
        old[52..55].copy_from_slice(b"abc");
        assert!(read(&old).unwrap_err().contains("before SketchUp 2021"));
        assert!(read(b"nothing").is_err() && read(&b[..80]).is_err());
        for cut in (60..b.len()).step_by(37) {
            let _ = read(&b[..cut]);
        }
        let mut odd = b.clone();
        for i in (70..odd.len()).step_by(53) {
            odd[i] ^= 0x5a;
            let _ = read(&odd);
        }
    }

    /// A picture placed by hand on a face (a study file of SketchUp's own, where the private
    /// samples are): its one face of 30 by 60 inches shows 3 by 3 pictures, as in SketchUp.
    #[test]
    fn a_picture_placed_on_a_face_keeps_its_place() {
        let Ok(b) = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/skp/uv.skp")) else { return };
        let (bodies, _, pictures) = read_all(&b).unwrap();
        let f = &bodies[0].faces[0];
        assert_eq!(pictures.len(), 1);
        assert_eq!(f.mat, crate::pattern::key(&pictures[0].0));
        assert_eq!(f.uv.len(), f.pts.len());
        let span = |k: usize| f.uv.iter().map(|t| t[k]).fold(f32::MIN, f32::max) - f.uv.iter().map(|t| t[k]).fold(f32::MAX, f32::min);
        assert!((span(0) - 3.0).abs() < 1e-4 && (span(1) - 3.0).abs() < 1e-4, "{:?}", f.uv);
        // the corner at (10, 20) inches is where a picture starts
        let at = f.pts.iter().position(|p| (p[0] - 10.0 / 12.0).abs() < 1e-4 && (p[1] - 20.0 / 12.0).abs() < 1e-4).unwrap();
        assert!(f.uv[at].iter().all(|x| (x - x.round()).abs() < 1e-4), "{:?}", f.uv[at]);
        // placed, the map gives the same places
        let pts: Vec<[f64; 3]> = f.pts.iter().map(|p| p.map(|x| x as f64)).collect();
        let m = crate::model::picture_map(&pts, &f.uv).unwrap();
        for (p, t) in pts.iter().zip(&f.uv) {
            for k in 0..2 {
                assert!((m[k][0] * p[0] + m[k][1] * p[1] + m[k][2] * p[2] + m[k][3] - t[k] as f64).abs() < 1e-4);
            }
        }
    }

    /// Only for study: BIMCRAFT_STUDY_SKP_UV names a SketchUp file; for each loose face with a
    /// picture placed on it: its plane, its corners in the plane's own axes (the rule of an
    /// arbitrary axis), and the pins and matrix of its picture.
    #[test]
    fn study_skp_uv() {
        let Ok(file) = std::env::var("BIMCRAFT_STUDY_SKP_UV") else { return };
        let b = std::fs::read(&file).unwrap();
        let files = unpack(&b);
        let model = part(&files["model.dat"], MODEL).unwrap();
        let t = along(model, &[MODEL_THINGS, THINGS]).unwrap();
        let mut points: HashMap<u64, V3> = HashMap::new();
        for (_, v) in Parts(part(t, THINGS_VERTICES).unwrap_or(&[])).filter(|p| p.0 == VERTEX) {
            let p = reals(part(v, VERTEX_PLACE).unwrap());
            points.insert(along(v, &[ENTITY, ENTITY_NUMBER]).map(number).unwrap_or(0), [p[0], p[1], p[2]]);
        }
        let mut edges: HashMap<u64, (V3, V3)> = HashMap::new();
        for (_, e) in Parts(part(t, THINGS_EDGES).unwrap_or(&[])).filter(|p| p.0 == EDGE) {
            let end = |k: u16| part(e, k).map(number).and_then(|n| points.get(&n)).copied();
            if let (Some(a), Some(z)) = (end(EDGE_START), end(EDGE_END)) {
                edges.insert(drawn(e).0, (a, z));
            }
        }
        for (_, f) in Parts(part(t, THINGS_FACES).unwrap_or(&[])).filter(|p| p.0 == FACE) {
            let plane = reals(part(f, FACE_PLANE).unwrap());
            let n = [plane[0], plane[1], plane[2]];
            let ax = if n[0].abs() < 1.0 / 64.0 && n[1].abs() < 1.0 / 64.0 { unit(cross([0.0, 1.0, 0.0], n)) } else { unit(cross([0.0, 0.0, 1.0], n)) };
            let ay = unit(cross(n, ax));
            let mut corners = vec![];
            for (_, l) in Parts(part(f, FACE_LOOPS).unwrap()).filter(|p| p.0 == LOOP).take(1) {
                for (_, u) in Parts(part(l, LOOP_USES).unwrap()).filter(|p| p.0 == EDGE_USE) {
                    let e = edges[&part(u, EDGE_USE_EDGE).map(number).unwrap()];
                    let q = if part(u, EDGE_USE_BACKWARDS).map(number).unwrap_or(0) != 0 { e.1 } else { e.0 };
                    corners.push(([dot(q, ax), dot(q, ay)].map(|x| (x * 100.0).round() / 100.0), q.map(|x| (x * 100.0).round() / 100.0)));
                }
            }
            println!("FACE n {:.3?} corners (plane; model) {:?}", n, corners);
            let Some(d) = part(f, DRAWN) else { continue };
            let Some(e) = part(d, ENTITY) else { continue };
            let Some(m) = along(e, &[0x05dd, 0x36b1, 0x36b2, 0x2710]) else { continue };
            for side in [0x2711u16, 0x2712] {
                let Some(s) = along(m, &[side, 0x2713]) else { continue };
                let mat = reals(part(s, 0x2715).unwrap_or(&[]));
                let pins: Vec<_> = Parts(part(s, 0x2717).unwrap_or(&[])).map(|(_, p)| (reals(part(p, 0x2719).unwrap_or(&[])), reals(part(p, 0x271a).unwrap_or(&[])))).collect();
                println!("   side {side:04x} on {} matrix {:.3?} pins (picture, plane) {:.2?}", part(s, 0x2714).map(number).unwrap_or(9), mat, pins);
            }
        }
    }

    /// Only for study: BIMCRAFT_STUDY_SKP_TREE names a SketchUp file; prints the parts of its
    /// model, each kind and size, with words and numbers where a part holds no parts.
    #[test]
    fn study_skp_tree() {
        let Ok(file) = std::env::var("BIMCRAFT_STUDY_SKP_TREE") else { return };
        let b = std::fs::read(&file).unwrap();
        let files = unpack(&b);
        let m = &files["model.dat"];
        fn whole(b: &[u8]) -> bool {
            let mut rest = b;
            let mut n = 0;
            while rest.len() >= 6 {
                let len = u32::from_le_bytes([rest[2], rest[3], rest[4], rest[5]]) as usize;
                if len > rest.len() - 6 {
                    return false;
                }
                rest = &rest[6 + len..];
                n += 1;
            }
            rest.is_empty() && n > 0
        }
        fn show(b: &[u8], depth: usize) {
            for (k, d) in Parts(b) {
                let pad = "  ".repeat(depth);
                if d.len() >= 6 && whole(d) {
                    println!("{pad}{k:04x} [{}]", d.len());
                    show(d, depth + 1);
                } else {
                    let text: String = if d.len() >= 2 && d.iter().skip(1).step_by(2).all(|c| *c == 0) && d.iter().step_by(2).all(|c| c.is_ascii_graphic() || *c == b' ') {
                        format!(" w\"{}\"", d.iter().step_by(2).map(|c| *c as char).collect::<String>())
                    } else if !d.is_empty() && d.iter().all(|c| c.is_ascii_graphic() || *c == b' ') {
                        format!(" \"{}\"", String::from_utf8_lossy(d))
                    } else if d.len() % 8 == 0 && d.len() <= 96 && d.len() >= 16 {
                        format!(" {:.3?}", reals(d))
                    } else {
                        format!(" {}", d.iter().take(24).map(|c| format!("{c:02x}")).collect::<String>())
                    };
                    println!("{pad}{k:04x} [{}]{text}", d.len());
                }
            }
        }
        show(m, 0);
    }

    /// Only for study: BIMCRAFT_STUDY_SKP names a SketchUp file; prints what was read.
    #[test]
    fn study_skp() {
        let Ok(file) = std::env::var("BIMCRAFT_STUDY_SKP") else { return };
        let b = std::fs::read(&file).unwrap();
        match read(&b) {
            Err(e) => println!("SKP {file}: {e}"),
            Ok((bodies, left)) => {
                let faces: usize = bodies.iter().map(|b| b.faces.len()).sum();
                let (lo, hi) = bodies.iter().flat_map(|b| &b.faces).flat_map(|f| &f.pts).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| (std::array::from_fn(|i| lo[i].min(p[i])), std::array::from_fn(|i| hi[i].max(p[i]))));
                let painted = bodies.iter().flat_map(|b| &b.faces).filter(|f| f.paint.is_some()).count();
                println!("SKP {file}: {} shapes, {faces} faces ({painted} with a colour), from {lo:?} to {hi:?} ft, left {left:?}", bodies.len());
                for b in bodies.iter().take(12) {
                    println!("   {} ({} faces)", b.name, b.faces.len());
                }
                let marked = bodies.iter().flat_map(|b| &b.faces).filter(|f| f.mat != 0 || !f.uv.is_empty()).count();
                println!("   faces with a picture's material or places: {marked}");
                for (n, p) in read_all(&b).unwrap().2 {
                    let faces = bodies.iter().flat_map(|b| &b.faces).filter(|f| f.mat == crate::pattern::key(&n)).count();
                    println!("   picture of {n}: {} at {:.2} x {:.2} ft, {} letters, on {faces} faces", p.file, p.w, p.h, p.inline.len());
                }
            }
        }
    }
}
