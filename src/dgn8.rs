//! MicroStation drawings (DGN) of version 8. Their layout is not published: what is read
//! here was worked out by BIMCraft's own study of files the original program writes. The
//! file is a container of streams; the model's elements lie in streams squeezed in parts of
//! a thousand, each element with a head (kind, size, level, number, colours, box) and its own
//! numbers as reals. Read: lines, line strings, shapes, arcs, ellipses, curves, words, cells
//! and shared cells (a symbol kept once and placed many times); dimensions (sizes and places
//! along a line with their lengths, radii and diameters with the size of the circle they
//! touch, marks at the middle of circles, the lines of others); solids and surfaces made by
//! moving an outline (two outlines and the lines joining them), meshes (points and the
//! numbers of each face's points), and curves and surfaces kept as poles, knots and weights.
//! Other kinds (among them smart solids, whose shape is kept in another program's own form)
//! are counted as left out.
use crate::geom::*;
use crate::read::Drawing;
type V3 = [f64; 3];
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::io::Read;

/// The bytes of an element's head, counted from its kind.
const HEAD: usize = 104;
/// A bit of an element's marks: it is a part of a group whose head stands before it.
const IS_PART: u16 = 0x4000;
/// The number of the linkage that holds a name.
const NAME: u16 = 0x56d2;
/// How deep symbols inside symbols are followed, and the most lines one file may give.
const DEEP_MOST: usize = 6;
const LINES_MOST: usize = 4_000_000;
/// The most faces of solids, meshes and curved surfaces one file may give.
const FACES_MOST: usize = 2_000_000;
/// Whether the poles of a curve with weights are kept multiplied by them.
const POLES_WEIGHED: bool = false;

/// Two points that are the same but for the error of keeping them.
fn near(a: V3, b: V3) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() <= 1e-6 * (1.0 + a[i].abs().max(b[i].abs())))
}
/// A point with its weight back in space.
fn flat(p: [f64; 4]) -> V3 {
    let w = if p[3].abs() > 1e-12 { p[3] } else { 1.0 };
    [p[0] / w, p[1] / w, p[2] / w]
}
/// The whole run of knots of a curve of `n` poles and this order, from the ones the file
/// keeps: those inside, or those inside with the two ends. Even steps where it keeps none or
/// another number of them.
fn full_knots(kept: &[f64], n: usize, order: usize) -> Vec<f64> {
    let inside = n.saturating_sub(order);
    let (ends, mid): (usize, Vec<f64>) = if kept.len() == inside {
        (order, kept.to_vec())
    } else if kept.len() == inside + 2 {
        (order - 1, kept.to_vec())
    } else {
        (order, (1..=inside).map(|j| j as f64 / (inside + 1) as f64).collect())
    };
    let (a, z) = (mid.first().copied().unwrap_or(0.0).min(0.0), mid.last().copied().unwrap_or(1.0).max(1.0));
    let mut k = vec![a; ends];
    k.extend(mid);
    k.extend(std::iter::repeat_n(z, ends));
    k
}
/// The point of a curve at `t` (de Boor's way), its poles with their weights.
fn de_boor(k: &[f64], order: usize, poles: &[[f64; 4]], t: f64) -> [f64; 4] {
    let n = poles.len();
    if n == 0 || k.len() != n + order {
        return poles.first().copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
    }
    let p = order - 1;
    // the span holding t
    let mut s = p;
    while s + 1 < n && k[s + 1] <= t {
        s += 1;
    }
    let mut d: Vec<[f64; 4]> = (0..=p).map(|j| poles[(j + s).saturating_sub(p).min(n - 1)]).collect();
    for r in 1..=p {
        for j in (r..=p).rev() {
            let (lo, hi) = (k[j + s - p], k[j + 1 + s - r]);
            let a = if hi > lo { (t - lo) / (hi - lo) } else { 0.0 };
            d[j] = std::array::from_fn(|c| (1.0 - a) * d[j - 1][c] + a * d[j][c]);
        }
    }
    d[p]
}

struct El<'a> {
    kind: u16,
    marks: u16,
    own: &'a [u8],
    links: &'a [u8],
    /// the whole element, from its kind (parts of curved surfaces keep a shorter head)
    whole: &'a [u8],
}
impl El<'_> {
    /// A line that only joins the outlines of a solid or surface (its class says so).
    fn joins(&self) -> bool {
        matches!(word(self.whole, 40) & 15, 4 | 6)
    }
}

fn real(b: &[u8], i: usize) -> f64 {
    b.get(i..i + 8).map(|x| f64::from_le_bytes(x.try_into().unwrap())).filter(|v| v.is_finite()).unwrap_or(0.0)
}
fn word(b: &[u8], i: usize) -> usize {
    b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize).unwrap_or(0)
}
fn long(b: &[u8], i: usize) -> usize {
    b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize).unwrap_or(0)
}

/// The elements of one unfolded stream, one after another.
fn elements(d: &[u8]) -> Vec<El<'_>> {
    let (mut out, mut at) = (vec![], 0);
    while at + 16 <= d.len() {
        let (size, attr) = (long(d, at + 8) * 2, long(d, at + 12) * 2);
        let Some(e) = d.get(at + 4..at + 4 + size) else { break };
        if size < 32 {
            break;
        }
        let attr = attr.clamp(HEAD.min(size), size);
        out.push(El { kind: (word(e, 0) & 127) as u16, marks: word(e, 2) as u16, own: e.get(HEAD..attr).unwrap_or(&[]), links: &e[attr..], whole: e });
        at += 4 + size;
    }
    out
}
/// A stream unfolded: its squeezed part starts after a short head of its own.
fn unfold(d: &[u8], head: usize) -> Vec<u8> {
    let mut v = vec![];
    if let Some(z) = d.get(head..) {
        let _ = flate2::read::ZlibDecoder::new(z).take(1 << 30).read_to_end(&mut v);
    }
    v
}
/// Words as the file keeps them: two-byte letters after their mark, or one-byte ones.
fn words(b: &[u8]) -> String {
    let s = if let Some(r) = b.strip_prefix(&[0xff, 0xfe, 1, 0]) {
        r.iter().map(|c| *c as char).collect::<String>()
    } else if let Some(r) = b.strip_prefix(&[0xff, 0xfe]) {
        String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
    } else {
        b.iter().map(|c| *c as char).collect()
    };
    s.chars().filter(|c| !c.is_control()).collect()
}
/// The name kept with an element (a symbol's name).
fn name_of(links: &[u8]) -> Option<String> {
    let mut i = 0;
    while i + 4 <= links.len() {
        let size = (word(links, i) & 0xff) * 2 + 2;
        let l = links.get(i..i + size.max(4))?;
        if word(l, 2) as u16 == NAME && l.len() >= 12 {
            let n = long(l, 8);
            return l.get(12..12 + n).map(words);
        }
        i += size.max(4);
    }
    None
}

/// Where the points of a placed thing go: a turn and stretch, then a shift.
#[derive(Clone, Copy)]
struct Put {
    m: [[f64; 3]; 3],
    o: V3,
}
impl Put {
    const SAME: Put = Put { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], o: [0.0; 3] };
    fn at(&self, p: V3) -> V3 {
        std::array::from_fn(|i| self.o[i] + self.m[i][0] * p[0] + self.m[i][1] * p[1] + self.m[i][2] * p[2])
    }
    fn dir(&self, p: V3) -> V3 {
        std::array::from_fn(|i| self.m[i][0] * p[0] + self.m[i][1] * p[1] + self.m[i][2] * p[2])
    }
    fn then(&self, inner: &Put) -> Put {
        let mut m = [[0.0; 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|k| self.m[i][k] * inner.m[k][j]).sum();
            }
        }
        Put { m, o: self.at(inner.o) }
    }
}

struct Model<'a> {
    deep: bool,
    /// a step of the file in feet
    k: f64,
    /// steps to the file's own unit, in which dimensions give their lengths
    unit: f64,
    symbols: HashMap<String, Vec<El<'a>>>,
    /// the circles drawn in the model (middle, radius), for dimensions of radii
    circles: Vec<(V3, f64)>,
}

impl Model<'_> {
    fn point(&self, b: &[u8], i: usize) -> V3 {
        [real(b, i), real(b, i + 8), if self.deep { real(b, i + 16) } else { 0.0 }]
    }
    fn points(&self, b: &[u8]) -> Vec<V3> {
        let w = if self.deep { 24 } else { 16 };
        let n = long(b, 0).min(b.len().saturating_sub(8) / w);
        (0..n).map(|j| self.point(b, 8 + j * w)).collect()
    }
    /// The directions of a turned thing: four numbers in space (the turn back to flat), one
    /// angle in a flat drawing. Gives also where the numbers after it start.
    fn turned(&self, b: &[u8], i: usize) -> ([V3; 2], usize) {
        if !self.deep {
            let (s, c) = real(b, i).sin_cos();
            return ([[c, s, 0.0], [-s, c, 0.0]], i + 8);
        }
        let n = (0..4).map(|k| real(b, i + k * 8).powi(2)).sum::<f64>().sqrt();
        let n = if n > 1e-12 { n } else { 1.0 };
        let (w, x, y, z) = (real(b, i) / n, -real(b, i + 8) / n, -real(b, i + 16) / n, -real(b, i + 24) / n);
        if w == 0.0 && x == 0.0 && y == 0.0 && z == 0.0 {
            return ([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], i + 32);
        }
        ([[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)], [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)]], i + 32)
    }
    fn chain(&self, p: &[V3], put: &Put, out: &mut Drawing) {
        if out.lines.len() < LINES_MOST {
            let k = self.k;
            out.lines.extend(p.windows(2).map(|w| (put.at(w[0]).map(|x| x * k), put.at(w[1]).map(|x| x * k))));
        }
    }
    /// The points along an arc or ellipse.
    fn arc(&self, e: &El) -> Vec<V3> {
        let b = e.own;
        // an arc starts with where it begins and how far it goes round
        let s = if e.kind == 16 { 16 } else { 0 };
        let (from, way) = if e.kind == 16 { (real(b, 0), real(b, 8)) } else { (0.0, TAU) };
        let way = if way == 0.0 { TAU } else { way.clamp(-TAU, TAU) };
        let (r, q) = (real(b, s), real(b, s + 8));
        let (turn, o) = self.turned(b, s + 16);
        let mid = self.point(b, o);
        let m = ((way.abs() / PI * 18.0).ceil() as usize).clamp(2, 72);
        (0..=m).map(|j| from + way * j as f64 / m as f64).map(|t| (r * t.cos(), q * t.sin())).map(|(x, y)| std::array::from_fn(|a| mid[a] + turn[0][a] * x + turn[1][a] * y)).collect()
    }
    /// The middle and radius of a round arc or circle.
    fn circle(&self, e: &El) -> Option<(V3, f64)> {
        let b = e.own;
        let s = if e.kind == 16 { 16 } else { 0 };
        let (r, q) = (real(b, s), real(b, s + 8));
        let (_, o) = self.turned(b, s + 16);
        (r > 0.0 && (r - q).abs() <= 1e-9 * r).then(|| (self.point(b, o), r))
    }
    /// A length in the file's own unit, as dimensions write it.
    fn number(&self, steps: f64) -> String {
        format!("{:.4}", steps / self.unit).trim_end_matches('0').trim_end_matches('.').to_string()
    }
    /// The points along a plain outline: a line, a line string, a shape, an arc or ellipse.
    fn outline(&self, e: &El) -> Option<Vec<V3>> {
        let w = if self.deep { 24 } else { 16 };
        match e.kind {
            3 => Some(vec![self.point(e.own, 0), self.point(e.own, w)]),
            4 | 6 => Some(self.points(e.own)).filter(|p| p.len() >= 2),
            15 | 16 => Some(self.arc(e)),
            _ => None,
        }
    }
    /// A solid or surface made by moving an outline from one place to another (`parts`: what
    /// follows its head): the faces it sweeps, and the ends closed for a solid. None where its
    /// outlines are not plain or are joined by arcs (a turned solid), which are then drawn as
    /// lines as before.
    fn swept(&self, parts: &[El], closed: bool) -> Option<Vec<Vec<V3>>> {
        if parts.iter().any(|e| e.joins() && !matches!(e.kind, 3 | 4)) {
            return None;
        }
        let ends: Vec<Vec<V3>> = parts.iter().filter(|e| !e.joins()).map(|e| self.outline(e)).collect::<Option<_>>()?;
        let h = ends.len() / 2;
        if h == 0 || ends.len() % 2 != 0 {
            return None;
        }
        let mut faces = vec![];
        for (a, b) in ends[..h].iter().zip(&ends[h..]) {
            if a.len() != b.len() {
                return None;
            }
            for j in 0..a.len() - 1 {
                if a[j] != a[j + 1] || b[j] != b[j + 1] {
                    faces.push(vec![a[j], a[j + 1], b[j + 1], b[j]]);
                }
            }
        }
        if closed {
            for half in [&ends[..h], &ends[h..]] {
                // the outlines one after another, each joint once
                let mut ring: Vec<V3> = vec![];
                for o in half {
                    let skip = usize::from(ring.last().is_some_and(|l| near(*l, o[0])));
                    ring.extend(&o[skip..]);
                }
                if ring.len() > 3 && near(ring[0], ring[ring.len() - 1]) {
                    ring.pop();
                    faces.push(ring);
                }
            }
        }
        Some(faces)
    }
    /// A mesh (`parts`: the tables that follow its head): its faces, from points and the
    /// numbers of the points of each face. None where it is kept in a way not read here.
    fn mesh(&self, head: &El, parts: &[El]) -> Option<Vec<Vec<V3>>> {
        // faces given by the numbers of their points, from one, each ended by a nought
        if long(head.own, 4) != 1 {
            return None;
        }
        let table = |kind: u16| parts.iter().find(|e| e.kind == kind).map(|e| (e.own, long(e.own, 0).min(e.own.len().saturating_sub(16) / if kind == 103 { 8 } else { 4 })));
        let ((p, np), (q, nq)) = (table(103)?, table(102)?);
        let pts: Vec<V3> = (0..np / 3).map(|j| [real(p, 16 + j * 24), real(p, 24 + j * 24), real(p, 32 + j * 24)]).collect();
        let mut faces = vec![];
        let mut now = vec![];
        for j in 0..nq {
            // (a number below nought hides the edge that starts there)
            let i = (long(q, 16 + j * 4) as i32).unsigned_abs() as usize;
            if i == 0 {
                if now.len() > 2 {
                    faces.push(std::mem::take(&mut now));
                }
                now.clear();
            } else if let Some(p) = pts.get(i - 1) {
                now.push(*p);
            }
        }
        if now.len() > 2 {
            faces.push(now);
        }
        Some(faces)
    }
    /// A curve or curved surface kept as poles (`parts`: its knots, rows of poles and their
    /// weights): its points, row by row (one row for a curve).
    fn poles(&self, head: &El, parts: &[El]) -> Option<Vec<Vec<V3>>> {
        let h = head.own;
        let surface = head.kind == 24;
        let order = |props: u8| (props & 15) as usize + 2;
        let (ou, nu, ku) = (order(*h.get(4)?), long(h, 8), long(h, 12));
        let (ov, nv, kv) = if surface { (order(*h.get(20)?), long(h, 24), long(h, 28)) } else { (2, 1, 0) };
        let rational = |props: u8| props & 0x40 != 0;
        let weighed = rational(h[4]) || (surface && rational(h[20]));
        if nu < 2 || nu > 4096 || nv < 1 || nv > 4096 || ou > nu || (surface && (nv < 2 || ov > nv)) {
            return None;
        }
        let stored: Vec<f64> = parts.iter().find(|e| e.kind == 26).map(|e| (0..(e.whole.len().saturating_sub(32)) / 8).map(|j| real(e.whole, 32 + j * 8)).collect()).unwrap_or_default();
        let (su, sv) = (stored.get(..ku).unwrap_or(&[]), stored.get(ku..ku + kv).unwrap_or(&[]));
        let rows: Vec<&El> = parts.iter().filter(|e| e.kind == 21).collect();
        let weights: Vec<&El> = parts.iter().filter(|e| e.kind == 28).collect();
        if rows.len() < nv {
            return None;
        }
        // each pole with its weight; the poles are kept multiplied by it
        let net: Vec<Vec<[f64; 4]>> = rows[..nv]
            .iter()
            .enumerate()
            .map(|(r, e)| {
                let p = self.points(e.own);
                (0..nu)
                    .map(|j| {
                        let q = p.get(j).copied().unwrap_or([0.0; 3]);
                        let w = if weighed { weights.get(r).map(|e| real(e.whole, 32 + j * 8)).filter(|w| *w > 1e-9).unwrap_or(1.0) } else { 1.0 };
                        if POLES_WEIGHED { [q[0], q[1], q[2], w] } else { [q[0] * w, q[1] * w, q[2] * w, w] }
                    })
                    .collect()
            })
            .collect();
        let (tu, tv) = (full_knots(su, nu, ou), full_knots(sv, nv, ov));
        let steps = |n: usize, o: usize| if o == 2 { n - 1 } else { (n * 3).clamp(8, 96) };
        let (mu, mv) = (steps(nu, ou), if surface { steps(nv, ov) } else { 0 });
        let at = |k: &[f64], o: usize, i: usize, m: usize| {
            let (a, z) = (k[o - 1], k[k.len() - o]);
            a + (z - a) * i as f64 / m.max(1) as f64
        };
        // along each row first, then across the rows
        let along: Vec<Vec<[f64; 4]>> = net.iter().map(|row| (0..=mu).map(|i| de_boor(&tu, ou, row, at(&tu, ou, i, mu))).collect()).collect();
        let grid: Vec<Vec<V3>> = if surface {
            (0..=mv).map(|j| (0..=mu).map(|i| de_boor(&tv, ov, &along.iter().map(|r| r[i]).collect::<Vec<_>>(), at(&tv, ov, j, mv))).map(flat).collect()).collect()
        } else {
            vec![along[0].iter().map(|p| flat(*p)).collect()]
        };
        Some(grid)
    }
    /// Words written along `x` (and up along `y`), their middle at `mid` and their foot on
    /// it, `h` high.
    fn label(&self, s: String, mid: V3, x: V3, y: V3, h: f64, put: &Put, out: &mut Drawing) {
        let (x, y) = (put.dir(x), put.dir(y));
        let grow = (y[0] * y[0] + y[1] * y[1] + y[2] * y[2]).sqrt();
        let lx = (x[0] * x[0] + x[1] * x[1]).sqrt();
        if grow < 1e-12 || lx < 1e-12 {
            return;
        }
        let h = h * grow * self.k;
        // (about as wide as the letters of a plain font, to keep the words in the middle)
        let wide = h * 0.8 * s.chars().count() as f64;
        let p = put.at(mid).map(|v| v * self.k);
        let (ax, up) = (p2(x[0], x[1]) * (1.0 / lx), p2(y[0], y[1]) * (1.0 / grow));
        out.words.push((p2(p[0], p[1]) - ax * (wide / 2.0) + up * h, h, x[1].atan2(x[0]), s));
    }
    /// A dimension: its measured points, each with how far the dimension line stands off; its
    /// kind; its turn; the size of its words and ends.
    fn dimension(&self, b: &[u8], put: &Put, out: &mut Drawing) {
        let kind = b.get(29).copied().unwrap_or(0);
        let n = (b.get(31).copied().unwrap_or(0) as usize).min(b.len().saturating_sub(200) / 48);
        let p: Vec<V3> = (0..n).map(|j| [real(b, 200 + j * 48), real(b, 208 + j * 48), if self.deep { real(b, 216 + j * 48) } else { 0.0 }]).collect();
        if p.is_empty() {
            return;
        }
        let along = |a: V3, d: V3, t: f64| -> V3 { std::array::from_fn(|i| a[i] + d[i] * t) };
        let dot = |a: V3, d: V3| a[0] * d[0] + a[1] * d[1] + a[2] * d[2];
        let len = |a: V3| dot(a, a).sqrt();
        let unit = |a: V3, or: V3| if len(a) > 1e-12 { a.map(|v| v / len(a)) } else { or };
        let x = unit([real(b, 168), real(b, 176), 0.0], [1.0, 0.0, 0.0]);
        let y = unit([real(b, 184), real(b, 192), 0.0], [-x[1], x[0], 0.0]);
        let (text, end) = (real(b, 48), real(b, 88));
        let span = p.windows(2).map(|w| len(along(w[1], w[0], -1.0))).fold(0.0, f64::max);
        let text = if text > 0.0 { text } else { span / 12.0 };
        let end = if end > 0.0 { end } else { text / 2.0 };
        match kind {
            // sizes and places along a line
            1..=4 | 15 if n >= 2 => {
                let level = dot(p[0], y) + real(b, 224);
                let q: Vec<V3> = p.iter().map(|a| along(*a, y, level - dot(*a, y))).collect();
                for (a, c) in p.iter().zip(&q) {
                    if len(along(*c, *a, -1.0)) > 1e-9 {
                        let past = if dot(along(*c, *a, -1.0), y) >= 0.0 { 1.0 } else { -1.0 };
                        self.chain(&[*a, along(*c, y, past * end / 2.0)], put, out);
                    }
                }
                // a place is measured from the first point, a size from the one before
                let from = |j: usize| if matches!(kind, 3 | 4) { 0 } else { j - 1 };
                for j in 1..n {
                    let (a, c) = (q[j - 1], q[j]);
                    self.chain(&[a, c], put, out);
                    let way = if dot(along(c, a, -1.0), x) >= 0.0 { x } else { x.map(|v| -v) };
                    for (tip, back) in [(a, way), (c, way.map(|v| -v))] {
                        for side in [1.0, -1.0] {
                            let wing: V3 = std::array::from_fn(|i| tip[i] + (back[i] * 0.94 + y[i] * side * 0.34) * end);
                            self.chain(&[tip, wing], put, out);
                        }
                    }
                    let s = self.number(dot(along(p[j], p[from(j)], -1.0), x).abs());
                    self.label(s, along(along(a, along(c, a, -1.0), 0.5), y, text * 0.25), x, y, text, put, out);
                }
            }
            // a mark at the middle of a circle: a cross, as wide as the second point is far
            19 => {
                let arm = p.get(1).map(|c| len(along(*c, p[0], -1.0))).filter(|a| *a > 1e-9).unwrap_or(end);
                self.chain(&[along(p[0], x, -arm), along(p[0], x, arm)], put, out);
                self.chain(&[along(p[0], y, -arm), along(p[0], y, arm)], put, out);
            }
            // radii and diameters: the line through their points, and the size of the circle
            // the first point lies on, at the last
            11..=14 | 17 | 18 | 53 => {
                self.chain(&p, put, out);
                let on = |c: &(V3, f64)| (len(along(p[0], c.0, -1.0)) - c.1).abs() <= 1e-6 * c.1.max(1.0);
                if let Some((_, r)) = self.circles.iter().filter(|c| on(c)).min_by(|a, b| a.1.total_cmp(&b.1)) {
                    let s = if matches!(kind, 12 | 13 | 14 | 18) { format!("\u{2300}{}", self.number(2.0 * r)) } else { format!("R{}", self.number(*r)) };
                    // beside the far end of the leader, on the side away from the circle
                    let tip = *p.iter().max_by(|a, b| len(along(**a, p[0], -1.0)).total_cmp(&len(along(**b, p[0], -1.0)))).unwrap_or(&p[0]);
                    let side = if dot(along(tip, p[0], -1.0), x) >= 0.0 { 1.0 } else { -1.0 };
                    let wide = text * 0.8 * s.chars().count() as f64;
                    self.label(s, along(along(tip, x, side * (wide / 2.0 + text * 0.3)), y, -text / 2.0), x, y, text, put, out);
                }
            }
            // other kinds (angles, notes): the line through their points
            _ => self.chain(&p, put, out),
        }
    }
    /// Draws a run of elements; gives how many were of kinds not read. `faces`: shapes,
    /// which are surfaces only in a drawing with heights; `bodies`: faces of solids, meshes
    /// and curved surfaces.
    fn draw(&self, list: &[El], put: &Put, depth: usize, faces: &mut Vec<Vec<V3>>, bodies: &mut Vec<Vec<V3>>, out: &mut Drawing) -> usize {
        let mut left = 0;
        // (the insides of a symbol kept in the model itself are drawn only where it is placed)
        let mut inside_symbol = false;
        let mut i = 0;
        while i < list.len() {
            let e = &list[i];
            i += 1;
            let b = e.own;
            if e.kind == 34 {
                inside_symbol = true;
                continue;
            }
            if e.marks & IS_PART == 0 {
                inside_symbol = false;
            }
            if inside_symbol && depth == 0 {
                continue;
            }
            let room = bodies.len() < FACES_MOST;
            let placed = |f: Vec<V3>| -> Vec<V3> { f.into_iter().map(|q| put.at(q).map(|x| x * self.k)).collect() };
            // the parts that follow a head, as far as they go
            let parts = |most: usize, kinds: &[u16]| -> usize { list[i..].iter().take(most).take_while(|p| p.marks & IS_PART != 0 && (kinds.is_empty() || kinds.contains(&p.kind))).count() };
            match e.kind {
                18 | 19 => {
                    let n = parts(word(b, 0), &[]);
                    if let Some(f) = self.swept(&list[i..i + n], e.kind == 19) {
                        if room {
                            bodies.extend(f.into_iter().map(placed));
                        }
                        i += n;
                    }
                    continue;
                }
                105 => {
                    let n = parts(long(b, 0), &[101, 102, 103]);
                    match self.mesh(e, &list[i..i + n]) {
                        Some(f) if room => bodies.extend(f.into_iter().map(placed)),
                        Some(_) => {}
                        None => left += 1,
                    }
                    i += n;
                    continue;
                }
                24 | 27 => {
                    let n = parts(usize::MAX, &[21, 25, 26, 28]);
                    match self.poles(e, &list[i..i + n]) {
                        Some(g) if e.kind == 27 => self.chain(&g[0], put, out),
                        Some(g) if room => {
                            for (r, s) in g.iter().zip(g.iter().skip(1)) {
                                for j in 0..r.len().saturating_sub(1) {
                                    bodies.push(placed(vec![r[j], r[j + 1], s[j + 1], s[j]]));
                                }
                            }
                        }
                        Some(_) => {}
                        None => left += 1,
                    }
                    i += n;
                    continue;
                }
                _ => {}
            }
            match e.kind {
                3 => {
                    let w = if self.deep { 24 } else { 16 };
                    let (p, q) = (self.point(b, 0), self.point(b, w));
                    if p == q {
                        out.points.push(put.at(p).map(|x| x * self.k));
                    } else {
                        self.chain(&[p, q], put, out);
                    }
                }
                4 | 6 => {
                    let p = self.points(b);
                    if e.kind == 6 && p.len() > 2 {
                        faces.push(p.iter().map(|q| put.at(*q).map(|x| x * self.k)).collect());
                    }
                    self.chain(&p, put, out);
                }
                11 => {
                    // two helping points stand before and behind the curve
                    let p = self.points(b);
                    if p.len() >= 6 {
                        let mut l = vec![];
                        for j in 2..p.len() - 3 {
                            let tan = |j: usize| -> V3 { std::array::from_fn(|a| (p[j + 1][a] - p[j - 1][a]) * 0.5) };
                            let (a, z, u, v) = (p[j], p[j + 1], tan(j), tan(j + 1));
                            l.extend((0..8).map(|s| s as f64 / 8.0).map(|t| -> V3 {
                                let (t2, t3) = (t * t, t * t * t);
                                std::array::from_fn(|i| a[i] * (2.0 * t3 - 3.0 * t2 + 1.0) + u[i] * (t3 - 2.0 * t2 + t) + z[i] * (3.0 * t2 - 2.0 * t3) + v[i] * (t3 - t2))
                            }));
                        }
                        l.push(p[p.len() - 3]);
                        self.chain(&l, put, out);
                    }
                }
                15 | 16 => self.chain(&self.arc(e), put, out),
                33 => self.dimension(b, put, out),
                17 => {
                    let n = word(b, 6);
                    let (turn, o) = self.turned(b, 40);
                    let h = if real(b, 32) > 0.0 { real(b, 32) } else { real(b, 16).abs() * 0.006 };
                    let at = self.point(b, o);
                    let t = o + if self.deep { 24 } else { 16 } + 2;
                    let Some(w) = b.get(t..t + n) else { continue };
                    let s = words(w);
                    if !s.trim().is_empty() {
                        // (kept by the top of the first letter; sizes follow the placing)
                        let (x, y) = (put.dir(turn[0]), put.dir(turn[1]));
                        let grow = (y[0] * y[0] + y[1] * y[1] + y[2] * y[2]).sqrt();
                        let h = h * grow * self.k;
                        let p = put.at(at).map(|v| v * self.k);
                        let up = if grow > 1e-12 { p2(y[0], y[1]) * (1.0 / grow) } else { p2(0.0, 1.0) };
                        out.words.push((p2(p[0], p[1]) + up * h, h, x[1].atan2(x[0]), s));
                    }
                }
                35 if depth < DEEP_MOST => {
                    let Some(parts) = name_of(e.links).and_then(|n| self.symbols.get(&n)) else {
                        left += 1;
                        continue;
                    };
                    let mut m = [[0.0; 3]; 3];
                    for (i, row) in m.iter_mut().enumerate() {
                        for (j, v) in row.iter_mut().enumerate() {
                            *v = real(b, 56 + (i * 3 + j) * 8);
                        }
                    }
                    let inner = Put { m, o: [real(b, 128), real(b, 136), real(b, 144)] };
                    left += self.draw(parts, &put.then(&inner), depth + 1, faces, bodies, out);
                }
                // heads of things whose parts follow, and what is not drawn at all
                0 | 1 | 2 | 5 | 7 | 8 | 9 | 10 | 12 | 14 | 18 | 19 | 66 | 95 | 96 | 97 | 98 | 100 => {}
                _ => left += 1,
            }
        }
        left
    }
}

/// Whether these bytes are a drawing of version 8.
pub fn is_one(b: &[u8]) -> bool {
    b.starts_with(&[0xd0, 0xcf, 0x11, 0xe0])
}

/// Reads a version 8 drawing: its first model. `k`: (not used; the file says its unit.)
/// Gives also how many things of kinds not read here were left out.
pub fn read(b: &[u8], _k: f64) -> Result<(Drawing, usize), String> {
    let streams = crate::rvt::read_container(b).map_err(|_| "This DGN file could not be opened: its container is damaged.".to_string())?;
    from_streams(&streams.iter().map(|s| (s.name.as_str(), s.data.as_slice())).collect::<Vec<_>>())
}
/// The same from the file's streams (name and bytes).
fn from_streams(streams: &[(&str, &[u8])]) -> Result<(Drawing, usize), String> {
    // the parts of a stream family, in their order
    let parts = |start: &str| -> Vec<Vec<u8>> {
        let mut l: Vec<(usize, &[u8])> = streams.iter().filter_map(|s| s.0.strip_prefix(start).and_then(|n| n.strip_prefix('$')).and_then(|n| n.parse().ok()).map(|n| (n, s.1))).collect();
        l.sort_by_key(|x| x.0);
        l.iter().map(|(_, s)| unfold(s, 16)).collect()
    };
    // the first model that holds drawn things
    let mut models: Vec<&str> = streams.iter().filter_map(|s| s.0.strip_prefix("Dgn-Md/")).filter(|n| n.contains("/Dgn^G/$")).filter_map(|n| n.split('/').next()).collect();
    models.sort();
    models.dedup();
    let Some(model) = models.first() else {
        if streams.iter().any(|s| s.0.starts_with("Dgn")) {
            return Err("This DGN file holds no drawn things in its first model.".into());
        }
        return Err("This is not a DGN file of version 8.".into());
    };
    let drawn = parts(&format!("Dgn-Md/{model}/Dgn^G/"));
    let shared = parts("Dgn^Nm/");
    // the model's units: steps to a unit of keeping, and how many such units make a metre
    let (mut k, mut unit) = (1.0 / 304_800.0, 304_800.0);
    if let Some(h) = streams.iter().find(|s| s.0 == format!("Dgn-Md/{model}/Dgn~Mh")) {
        let h = unfold(h.1, 0);
        if let Some(s) = (0..h.len().saturating_sub(0x100)).step_by(4).find(|s| word(&h, s + 4) == 66 && s + 4 + long(&h, s + 8) * 2 == h.len()) {
            let (steps, n, d) = (real(&h, s + 4 + 0xE0), real(&h, s + 4 + 0xE8), real(&h, s + 4 + 0xF0));
            if steps > 0.0 && n > 0.0 && d > 0.0 {
                k = d / n / 0.3048 / steps;
                unit = steps;
            }
        }
    }
    let lists: Vec<Vec<El>> = drawn.iter().map(|d| elements(d)).collect();
    let kept: Vec<Vec<El>> = shared.iter().map(|d| elements(d)).collect();
    // a flat file keeps two numbers to a point: seen from the size of its lines
    let mut deep = true;
    'find: for e in lists.iter().chain(&kept).flatten() {
        match e.kind {
            3 if e.own.len() == 32 || e.own.len() == 48 => {
                deep = e.own.len() == 48;
                break 'find;
            }
            4 | 6 if long(e.own, 0) > 0 && e.own.len() >= 8 => {
                deep = (e.own.len() - 8) / long(e.own, 0) >= 24;
                break 'find;
            }
            // an ellipse or arc keeps a turn of four numbers in space, one in a flat drawing
            15 | 16 if matches!(e.own.len(), 40 | 56 | 72 | 88) => {
                deep = e.own.len() >= 72;
                break 'find;
            }
            _ => {}
        }
    }
    // symbols kept once: a head with a name, then its parts
    let mut symbols: HashMap<String, Vec<El>> = HashMap::new();
    for list in kept.iter().chain(&lists) {
        let mut name: Option<String> = None;
        for e in list {
            if e.kind == 34 {
                name = name_of(e.links);
                if let Some(n) = &name {
                    symbols.entry(n.clone()).or_default();
                }
            } else if e.marks & IS_PART == 0 {
                name = None;
            } else if let Some(n) = &name {
                symbols.entry(n.clone()).or_default().push(El { kind: e.kind, marks: e.marks, own: e.own, links: e.links, whole: e.whole });
            }
        }
    }
    let mut m = Model { deep, k, unit, symbols, circles: vec![] };
    m.circles = lists.iter().flatten().filter(|e| matches!(e.kind, 15 | 16)).filter_map(|e| m.circle(e)).collect();
    let (mut out, mut left, mut faces, mut bodies) = (Drawing::default(), 0, vec![], vec![]);
    for list in &lists {
        left += m.draw(list, &Put::SAME, 0, &mut faces, &mut bodies, &mut out);
    }
    // in a drawing with heights, shapes are surfaces; solids, meshes and curved surfaces
    // always are
    let high = |p: &V3| p[2].abs() > 1e-6;
    if !(deep && faces.iter().flatten().any(high)) {
        faces.clear();
    }
    faces.extend(bodies);
    if !faces.is_empty() {
        let mut sides = std::collections::HashSet::new();
        let key = |p: &V3| p.map(|x| (x * 1e6).round() as i64);
        for f in &faces {
            f.windows(2).for_each(|w| drop(sides.insert((key(&w[0]), key(&w[1])))));
        }
        out.lines.retain(|(a, b)| !sides.contains(&(key(a), key(b))));
        out.faces = faces
            .into_iter()
            .map(|mut f| {
                if f.len() > 3 && f.first() == f.last() {
                    f.pop();
                }
                f
            })
            .filter(|f| f.len() > 2)
            .collect();
    }
    Ok((out, left))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// An element as the file keeps it.
    fn el(kind: u16, marks: u16, own: &[u8], links: &[u8]) -> Vec<u8> {
        let mut e = vec![0u8; 4];
        e.extend(kind.to_le_bytes());
        e.extend(marks.to_le_bytes());
        let size = HEAD + own.len() + links.len();
        e.extend(((size / 2) as u32).to_le_bytes());
        e.extend((((HEAD + own.len()) / 2) as u32).to_le_bytes());
        e.resize(4 + HEAD, 0);
        e.extend(own);
        e.extend(links);
        e
    }
    fn reals(v: &[f64]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }
    /// A name as an element carries it.
    fn named(n: &str) -> Vec<u8> {
        let mut text = vec![0xff, 0xfe, 1, 0];
        text.extend(n.bytes());
        let mut l = vec![];
        l.extend(1u32.to_le_bytes());
        l.extend((text.len() as u32).to_le_bytes());
        l.extend(&text);
        while l.len() % 2 != 0 || (l.len() + 4) % 4 != 0 {
            l.push(0);
        }
        let mut out = vec![(l.len() / 2 + 1) as u8, 0x10];
        out.extend(NAME.to_le_bytes());
        out.extend(l);
        out
    }
    fn folded(elements: &[Vec<u8>], head: usize) -> Vec<u8> {
        let mut out = vec![0u8; head];
        if head >= 4 {
            out[..4].copy_from_slice(&(elements.len() as u32).to_le_bytes());
        }
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        z.write_all(&elements.concat()).unwrap();
        out.extend(z.finish().unwrap());
        out
    }
    fn text(font_h: f64, quat: [f64; 4], at: [f64; 3], s: &[u8]) -> Vec<u8> {
        let mut own = vec![0u8; 8];
        own[6..8].copy_from_slice(&(s.len() as u16).to_le_bytes());
        own.extend(reals(&[font_h / 0.006, font_h / 0.006, 0.0, font_h]));
        own.extend(reals(&quat));
        own.extend(reals(&at));
        own.extend([0, 0]);
        own.extend(s);
        if own.len() % 2 != 0 {
            own.push(0);
        }
        own
    }

    /// A line that joins the outlines of a solid (its class says so).
    fn joining(mut e: Vec<u8>) -> Vec<u8> {
        e[44] = 4;
        e
    }
    /// A part with the short head: its numbers start at the 32nd byte from its kind.
    fn short(kind: u16, marks: u16, v: &[f64]) -> Vec<u8> {
        let size = 32 + v.len() * 8;
        let mut e = vec![0u8; 4];
        e.extend(kind.to_le_bytes());
        e.extend(marks.to_le_bytes());
        e.extend(((size / 2) as u32).to_le_bytes());
        e.extend(((size / 2) as u32).to_le_bytes());
        e.resize(4 + 32, 0);
        e.extend(reals(v));
        e
    }
    fn longs(v: &[i32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }
    /// Points as a line string or shape keeps them: their number, then the points.
    fn pts(p: &[[f64; 3]]) -> Vec<u8> {
        let mut own = longs(&[p.len() as i32, 0]);
        own.extend(reals(&p.concat()));
        own
    }
    fn drawn_alone(drawn: &[Vec<u8>]) -> (Drawing, usize) {
        let g = folded(drawn, 16);
        from_streams(&[("Dgn-Md/#000000/Dgn^G/$1", g.as_slice())]).unwrap()
    }

    #[test]
    fn version_8_solids_meshes_and_curved_surfaces_are_read() {
        // (a step of the file is a foot here: the file says no unit)
        let f = 304_800.0;
        let sq = |z: f64| -> Vec<[f64; 3]> { [[0.0, 0.0], [f, 0.0], [f, 2.0 * f], [0.0, 2.0 * f], [0.0, 0.0]].iter().map(|p| [p[0], p[1], z]).collect() };
        let line = |a: [f64; 3], b: [f64; 3]| reals(&[a, b].concat());
        // a box made by moving a shape up 3 ft: its two outlines, then the lines joining them
        let solid = |kind: u16| -> Vec<Vec<u8>> {
            let mut v = vec![el(kind, 0x3080, &[6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], &[]), el(6, 0x5080, &pts(&sq(0.0)), &[]), el(6, 0x5080, &pts(&sq(3.0 * f)), &[])];
            for c in &sq(0.0)[..4] {
                v.push(joining(el(3, 0x5080, &line(*c, [c[0], c[1], 3.0 * f]), &[])));
            }
            v
        };
        let (d, left) = drawn_alone(&solid(19));
        // four sides and the two ends; no loose lines
        assert_eq!((d.faces.len(), left, d.lines.len()), (6, 0, 0), "{:?}", d.faces);
        assert!(d.faces.iter().any(|p| p.len() == 4 && p.iter().all(|q| (q[2] - 3.0).abs() < 1e-9)));
        let span = |i: usize| d.faces.iter().flatten().map(|p| p[i]).fold(0.0_f64, f64::max);
        assert!((span(0) - 1.0).abs() < 1e-9 && (span(1) - 2.0).abs() < 1e-9 && (span(2) - 3.0).abs() < 1e-9);
        // a surface made the same way has no ends
        let (d, _) = drawn_alone(&solid(18));
        assert_eq!(d.faces.len(), 4);
        assert!(!d.faces.iter().any(|p| p.iter().all(|q| q[2].abs() < 1e-9)));
        // a solid made by turning (joined by arcs) is drawn as its lines, as before
        let mut turned = solid(19);
        turned[3] = joining(el(15, 0x5080, &reals(&[f, f, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]), &[]));
        let (d, _) = drawn_alone(&turned);
        assert!(!d.lines.is_empty());

        // a mesh: four points, a square and a triangle by their numbers from one, each ended
        // by a nought (a number below nought only hides an edge)
        let corners = [[0.0, 0.0, 0.0], [f, 0.0, 0.0], [f, f, 0.0], [0.0, f, f]];
        let mut p_tab = longs(&[12, 12, 0, 0]);
        p_tab.extend(reals(&corners.concat()));
        let mut i_tab = longs(&[9, 9, 0, 0]);
        i_tab.extend(longs(&[1, 2, -3, 4, 0, 1, 2, 4, 0]));
        let mesh = vec![
            el(105, 0x3080, &longs(&[4, 1]), &[]),
            el(101, 0x6080, &longs(&[0, 3, 1, 2, 0, 1]), &[]),
            el(103, 0x4080, &p_tab, &[]),
            el(101, 0x6080, &longs(&[0, 1, 1, 1, -1, 0]), &[]),
            el(102, 0x4080, &i_tab, &[]),
        ];
        let (d, left) = drawn_alone(&mesh);
        assert_eq!(left, 0);
        assert_eq!(d.faces.iter().map(|p| p.len()).collect::<Vec<_>>(), vec![4, 3]);
        assert!((d.faces[0][3][2] - 1.0).abs() < 1e-9);
        // a mesh kept another way is counted as left out
        let mut other = mesh.clone();
        other[0] = el(105, 0x3080, &longs(&[4, 2]), &[]);
        assert_eq!(drawn_alone(&other).1, 1);

        // a curve with weights: a quarter of a circle of 1 ft from three poles; its points lie
        // on the circle only if the poles are kept as they are, not multiplied by the weights
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let mut head = longs(&[1]);
        head.extend([0x41, 0, 0, 0]);
        head.extend(longs(&[3, 0]));
        let curve = vec![el(27, 0x3080, &head, &[]), el(21, 0x5080, &pts(&[[f, 0.0, 0.0], [f, f, 0.0], [0.0, f, 0.0]]), &[]), short(28, 0x4080, &[1.0, h, 1.0])];
        let (d, left) = drawn_alone(&curve);
        assert_eq!(left, 0);
        assert!(d.lines.len() > 4 && d.lines.iter().all(|l| ((l.0[0].powi(2) + l.0[1].powi(2)).sqrt() - 1.0).abs() < 1e-9), "{:?}", d.lines);
        assert!(d.lines.first().unwrap().0[1].abs() < 1e-9 && d.lines.last().unwrap().1[0].abs() < 1e-9);
        // a curved surface: two rows of three poles, straight across and bent along; the
        // knots kept with both ends
        let mut head = longs(&[15]);
        head.extend([0x41, 0, 0, 0]);
        head.extend(longs(&[3, 2, 0]));
        head.extend([0x00, 0, 0, 0]);
        head.extend(longs(&[2, 0, 0, 0]));
        let row = |z: f64| pts(&[[f, 0.0, z], [f, f, z], [0.0, f, z]]);
        let surface = vec![
            el(24, 0x3080, &head, &[]),
            short(26, 0x4080, &[0.0, 1.0]),
            el(21, 0x5080, &row(0.0), &[]),
            short(28, 0x4080, &[1.0, h, 1.0]),
            el(21, 0x5080, &row(2.0 * f), &[]),
            short(28, 0x4080, &[1.0, h, 1.0]),
        ];
        let (d, left) = drawn_alone(&surface);
        assert_eq!(left, 0);
        assert!(d.faces.len() >= 8 && d.faces.iter().flatten().all(|p| ((p[0].powi(2) + p[1].powi(2)).sqrt() - 1.0).abs() < 1e-9 && p[2] > -1e-9 && p[2] < 2.0 + 1e-9));
        // smart solids (kept in another program's own form) are counted as left out
        assert_eq!(drawn_alone(&[el(106, 0x1080, &[0; 8], &[])]).1, 1);
        // broken files: no crash
        for cut_drawn in [solid(19), mesh, curve, surface] {
            let raw = folded(&cut_drawn, 16);
            for cut in 0..raw.len() {
                let _ = from_streams(&[("Dgn-Md/#000000/Dgn^G/$1", &raw[..cut])]);
            }
            let all = cut_drawn.concat();
            for cut in 0..all.len() {
                let mut part = all[..cut].to_vec();
                part.resize(all.len(), 0xff);
                let _ = from_streams(&[("Dgn-Md/#000000/Dgn^G/$1", &folded(&[part], 16))]);
            }
        }
    }

    /// A dimension of this kind through these points (the first with the dimension line
    /// standing `off` from it), its words `h` high.
    fn dim(kind: u8, p: &[[f64; 3]], off: f64, h: f64) -> Vec<u8> {
        let mut own = vec![0u8; 200];
        own[29] = kind;
        own[31] = p.len() as u8;
        for (at, v) in [(48, h), (88, h / 2.0), (168, 1.0), (176, 0.0), (184, 0.0), (192, 1.0)] {
            own[at..at + 8].copy_from_slice(&v.to_le_bytes());
        }
        for (j, q) in p.iter().enumerate() {
            own.extend(reals(&[q[0], q[1], q[2], if j == 0 { off } else { 0.0 }, 0.0, 0.0]));
        }
        own.extend(reals(&[0.0, 1.0, 0.0, 0.0, 1.0]));
        el(33, 0x1080, &own, &[])
    }

    #[test]
    fn version_8_dimensions_are_drawn() {
        let f = 304_800.0;
        // a size of 1.5 ft along x, its line 2 ft above the points
        let (d, left) = drawn_alone(&[dim(1, &[[f, f, 0.0], [2.5 * f, f, 0.0]], 2.0 * f, 0.25 * f)]);
        assert_eq!(left, 0);
        let has = |a: [f64; 2], b: [f64; 2]| d.lines.iter().any(|l| (l.0[0] - a[0]).abs() < 1e-6 && (l.0[1] - a[1]).abs() < 1e-6 && (l.1[0] - b[0]).abs() < 1e-6 && (l.1[1] - b[1]).abs() < 1e-6);
        // the dimension line, and the lines up to it from both points (a little past it)
        assert!(has([1.0, 3.0], [2.5, 3.0]), "{:?}", d.lines);
        assert!(has([1.0, 1.0], [1.0, 3.0625]) && has([2.5, 1.0], [2.5, 3.0625]), "{:?}", d.lines);
        // its ends: two short strokes at each end, pointing out
        assert_eq!(d.lines.iter().filter(|l| (l.0[0] - 1.0).abs() < 1e-6 && (l.0[1] - 3.0).abs() < 1e-6 && l.1[0] > 1.0 && (l.1[1] - 3.0).abs() > 1e-6).count(), 2);
        // its words: the length in the file's unit, over the middle of the line
        assert_eq!(d.words.len(), 1);
        let w = &d.words[0];
        assert_eq!(w.3, "1.5");
        assert!((w.1 - 0.25).abs() < 1e-9 && w.2.abs() < 1e-9 && w.0.y > 3.0 && w.0.x < 1.75 && w.0.x > 1.0, "{w:?}");
        // places along a line are measured from the first point
        let (d, _) = drawn_alone(&[dim(3, &[[0.0, 0.0, 0.0], [f, 0.0, 0.0], [3.0 * f, 0.0, 0.0]], f, 0.1 * f)]);
        assert_eq!(d.words.iter().map(|w| w.3.as_str()).collect::<Vec<_>>(), vec!["1", "3"]);
        // a mark at the middle of a circle: a cross
        let (d, _) = drawn_alone(&[dim(19, &[[f, f, 0.0], [1.5 * f, f, 0.0]], 0.0, 0.1 * f)]);
        assert!(d.lines.len() == 2 && d.words.is_empty());
        // other kinds (angles): the line through their points
        let (d, _) = drawn_alone(&[dim(9, &[[0.0, 0.0, 0.0], [f, f, 0.0], [f, 2.0 * f, 0.0]], 0.0, 0.1 * f)]);
        assert_eq!((d.lines.len(), d.words.len()), (2, 0));
        // a radius: its leader, and the radius of the circle its first point lies on, at the
        // leader's end; a diameter gives twice that
        let circle = el(15, 0x1080, &reals(&[2.0 * f, 2.0 * f, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]), &[]);
        let far = el(15, 0x1080, &reals(&[0.5 * f, 0.5 * f, 0.0, 0.0, 0.0, 0.0, 0.0, 9.0 * f, 0.0]), &[]);
        for (kind, want) in [(53, "R2"), (11, "R2"), (12, "\u{2300}4")] {
            let (d, _) = drawn_alone(&[circle.clone(), far.clone(), dim(kind, &[[2.0 * f, 0.0, 0.0], [4.0 * f, -f, 0.0]], 0.0, 0.1 * f)]);
            assert_eq!(d.words.iter().map(|w| w.3.as_str()).collect::<Vec<_>>(), vec![want]);
            // (beside the far end, to its right, its middle about level with it)
            assert!(d.words[0].0.x > 4.0 && (d.words[0].0.y + 1.0 - 0.05).abs() < 1e-6, "{:?}", d.words);
        }
        // no circle there: the leader only
        let (d, _) = drawn_alone(&[far.clone(), dim(53, &[[2.0 * f, 0.0, 0.0], [4.0 * f, -f, 0.0]], 0.0, 0.1 * f)]);
        assert!(d.words.is_empty());
        // a flat drawing that holds only an arc is known by the arc's size
        let (d, _) = drawn_alone(&[el(15, 0x1080, &reals(&[f, f, 0.0, 5.0 * f, 7.0 * f]), &[])]);
        assert!(d.lines.iter().all(|l| ((l.0[0] - 5.0).powi(2) + (l.0[1] - 7.0).powi(2)).sqrt() - 1.0 < 1e-6), "{:?}", &d.lines[..2]);
        // broken ones: no crash
        let raw = dim(1, &[[f, f, 0.0], [2.5 * f, f, 0.0]], 2.0 * f, 0.25 * f);
        for cut in 0..raw.len() {
            let _ = drawn_alone(&[raw[..cut].to_vec()]);
            let mut part = raw[..cut].to_vec();
            part.resize(raw.len(), 0xff);
            let _ = drawn_alone(&[part]);
        }
    }

    #[test]
    fn a_version_8_drawing_is_read() {
        // a foot is 304,800 steps, as the original program writes it
        let f = 304_800.0;
        let mut head = vec![0u8; 4];
        head.extend(66u16.to_le_bytes());
        head.extend([0x40, 0]);
        head.resize(4 + 0x130 * 2, 0);
        head[8..12].copy_from_slice(&0x130u32.to_le_bytes());
        for (at, v) in [(0xE0, f), (0xE8, 10000.0), (0xF0, 3048.0)] {
            head[4 + at..4 + at + 8].copy_from_slice(&f64::to_le_bytes(v));
        }
        let quarter = [std::f64::consts::FRAC_1_SQRT_2, 0.0, 0.0, -std::f64::consts::FRAC_1_SQRT_2];
        let mut count3 = 3u32.to_le_bytes().to_vec();
        count3.extend([0; 4]);
        let mut cell = vec![0u8; 8];
        cell.extend(reals(&[0.0; 6]));
        // placed turned a quarter and twice as large, at 10 ft, 20 ft
        cell.extend(reals(&[0.0, -2.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0]));
        cell.extend(reals(&[10.0 * f, 20.0 * f, 0.0]));
        let drawn = vec![
            el(3, 0x1080, &reals(&[0.0, 0.0, 0.0, f, 0.0, 0.0]), &[]),
            el(4, 0x1080, &[count3.clone(), reals(&[0.0, 0.0, 0.0, 0.0, 2.0 * f, 0.0, 3.0 * f, 2.0 * f, 0.0])].concat(), &[]),
            // a quarter arc of 5 ft around 0,0 from the east to the north
            el(16, 0x1080, &reals(&[0.0, std::f64::consts::FRAC_PI_2, 5.0 * f, 5.0 * f, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]), &[]),
            el(17, 0x1080, &text(0.5 * f, [1.0, 0.0, 0.0, 0.0], [f, f, 0.0], b"\xff\xfe\x01\x00Hall"), &[]),
            el(17, 0x1080, &text(0.5 * f, quarter, [4.0 * f, f, 0.0], &[0xff, 0xfe, 0xe8, 0x90, 0x4b, 0x5c]), &[]),
            el(35, 0x1080, &cell, &named("Mark")),
            el(35, 0x1080, &cell, &named("Not there")),
            el(90, 0x1080, &[0; 16], &[]),
        ];
        let kept = vec![
            el(34, 0x3480, &[0; 152], &named("Mark")),
            el(3, 0x5080, &reals(&[0.0, 0.0, 0.0, f, 0.0, 0.0]), &[]),
            el(17, 0x5080, &text(0.25 * f, [1.0, 0.0, 0.0, 0.0], [0.0, f, 0.0], b"\xff\xfe\x01\x00M"), &[]),
            el(34, 0x3480, &[0; 152], &named("Other")),
            el(3, 0x5080, &reals(&[0.0, 0.0, 0.0, 9.0 * f, 9.0 * f, 0.0]), &[]),
        ];
        let (g, n, h) = (folded(&drawn, 16), folded(&kept, 16), folded(&[head], 0));
        let streams: Vec<(&str, &[u8])> = vec![("Dgn-Md/#000000/Dgn^G/$1", &g), ("Dgn^Nm/$1", &n), ("Dgn-Md/#000000/Dgn~Mh", &h), ("Dgn~H", &[1, 0, 4, 0])];
        let (d, left) = from_streams(&streams).unwrap();
        let has = |a: [f64; 2], b: [f64; 2]| d.lines.iter().any(|l| (l.0[0] - a[0]).abs() < 1e-6 && (l.0[1] - a[1]).abs() < 1e-6 && (l.1[0] - b[0]).abs() < 1e-6 && (l.1[1] - b[1]).abs() < 1e-6);
        assert!(has([0.0, 0.0], [1.0, 0.0]) && has([0.0, 0.0], [0.0, 2.0]) && has([0.0, 2.0], [3.0, 2.0]), "{:?}", d.lines);
        // the arc starts in the east and ends in the north
        assert!(d.lines.iter().any(|l| (l.0[0] - 5.0).abs() < 1e-6 && l.0[1].abs() < 1e-6) && d.lines.iter().any(|l| l.1[0].abs() < 1e-6 && (l.1[1] - 5.0).abs() < 1e-6));
        assert!(d.lines.iter().all(|l| l.0[0] > -1e-6 && l.0[1] > -1e-6));
        // the symbol's line runs north from 10,20 and is twice as long; the other symbol is not drawn
        assert!(has([10.0, 20.0], [10.0, 22.0]), "{:?}", d.lines);
        assert!(!d.lines.iter().any(|l| (l.1[0] - 9.0).abs() < 1e-6));
        // words: by the top of the first letter; the second in other letters and turned a quarter
        let w = |s: &str| d.words.iter().find(|w| w.3 == s).unwrap_or_else(|| panic!("{s}: {:?}", d.words));
        assert!((w("Hall").0.x - 1.0).abs() < 1e-6 && (w("Hall").0.y - 1.5).abs() < 1e-6 && (w("Hall").1 - 0.5).abs() < 1e-6 && w("Hall").2.abs() < 1e-6);
        assert!((w("部屋").2 - std::f64::consts::FRAC_PI_2).abs() < 1e-6 && (w("部屋").0.x - 3.5).abs() < 1e-6, "{:?}", w("部屋"));
        // the symbol's letter: twice as large, turned with it
        assert!((w("M").1 - 0.5).abs() < 1e-6 && (w("M").2 - std::f64::consts::FRAC_PI_2).abs() < 1e-6 && (w("M").0.x - 7.5).abs() < 1e-6 && (w("M").0.y - 20.0).abs() < 1e-6, "{:?}", w("M"));
        // the placed symbol that is not in the file and the unknown kind are counted
        assert_eq!(left, 2);
        // broken files: no crash
        assert!(from_streams(&[("Dgn~H", &[1, 0, 4, 0])]).is_err());
        assert!(read(&[0xd0, 0xcf, 0x11, 0xe0, 1, 2, 3], 1.0).is_err());
        for cut in (0..g.len()).step_by(11) {
            let _ = from_streams(&[("Dgn-Md/#000000/Dgn^G/$1", &g[..cut]), ("Dgn^Nm/$1", &n[..cut.min(n.len())])]);
        }
        let raw = drawn.concat();
        for cut in (0..raw.len()).step_by(13) {
            let _ = elements(&raw[..cut]);
        }
    }

    /// Counts the kinds of elements of a real file (BIMCRAFT_STUDY_DGN8_KINDS = a file):
    /// kind, whether a part of another, how many, and the sizes of their own numbers.
    #[test]
    fn study_dgn8_kinds() {
        let Ok(file) = std::env::var("BIMCRAFT_STUDY_DGN8_KINDS") else { return };
        let b = std::fs::read(&file).unwrap();
        let streams = crate::rvt::read_container(&b).unwrap();
        let mut count: std::collections::BTreeMap<(String, u16, bool), (usize, std::collections::BTreeSet<usize>)> = Default::default();
        for st in &streams {
            let fam = if st.name.contains("/Dgn^G/") { "model" } else if st.name.starts_with("Dgn^Nm/") { "shared" } else { continue };
            for e in elements(&unfold(&st.data, 16)) {
                let c = count.entry((fam.into(), e.kind as u16, e.marks & IS_PART != 0)).or_default();
                c.0 += 1;
                if c.1.len() < 6 {
                    c.1.insert(e.own.len());
                }
            }
        }
        for (k, v) in count {
            println!("KIND {k:?}: {} sizes {:?}", v.0, v.1);
        }
    }

    /// Prints the model's elements one by one (BIMCRAFT_STUDY_DGN8_DUMP = a file; the first
    /// BIMCRAFT_STUDY_DGN8_MOST, 200 unless set): kind, marks, the size of its own numbers,
    /// its first words as numbers, and its numbers as reals.
    #[test]
    fn study_dgn8_dump() {
        let Ok(file) = std::env::var("BIMCRAFT_STUDY_DGN8_DUMP") else { return };
        let most: usize = std::env::var("BIMCRAFT_STUDY_DGN8_MOST").ok().and_then(|s| s.parse().ok()).unwrap_or(200);
        let b = std::fs::read(&file).unwrap();
        let streams = crate::rvt::read_container(&b).unwrap();
        let mut n = 0;
        for st in &streams {
            println!("HAS {} [{}]", st.name, st.data.len());
            if st.name.ends_with("A/$1") {
                let d = unfold(&st.data, 16);
                let text: String = d.iter().map(|c| if c.is_ascii_graphic() { *c as char } else { '.' }).collect();
                println!("   unfolded {}: {}", d.len(), text.chars().take(3000).collect::<String>());
            }
        }
        for st in &streams {
            if !st.name.contains("/Dgn^G/") {
                continue;
            }
            println!("STREAM {}", st.name);
            let d = unfold(&st.data, 16);
            let mut at = 0;
            while at + 16 <= d.len() && n < most {
                let (size, attr) = (long(&d, at + 8) * 2, long(&d, at + 12) * 2);
                let Some(e) = d.get(at + 4..at + 4 + size) else { break };
                if size < 32 {
                    break;
                }
                let kind = word(e, 0) & 127;
                let attr = attr.clamp(HEAD.min(size), size);
                let own = &e[HEAD.min(size)..attr];
                let head: Vec<usize> = (4..HEAD.min(size)).step_by(2).map(|i| word(e, i)).collect();
                println!("#{n} kind {kind} marks {:04x} own {} links {} head {:?}", word(e, 2), own.len(), size - attr, head);
                println!("   words {:?}", (0..own.len().min(32)).step_by(2).map(|i| word(own, i)).collect::<Vec<_>>());
                let r: Vec<String> = (0..own.len() / 8).take(80).map(|i| format!("{:.4}", real(own, i * 8))).collect();
                println!("   reals {}", r.join(" "));
                if matches!(kind, 101 | 102 | 105 | 106 | 24 | 21 | 26 | 28 | 27 | 19 | 18) {
                    println!("   ints {:?}", (0..own.len() / 4).take(120).map(|i| long(own, i * 4) as i32).collect::<Vec<_>>());
                }
                if matches!(kind, 21 | 24 | 26 | 27 | 28) {
                    for start in [0, 4] {
                        let r: Vec<String> = (0..(size - start) / 8).take(70).map(|i| format!("{:.4}", real(e, start + i * 8))).collect();
                        println!("   whole+{start} {}", r.join(" "));
                    }
                    println!("   whole ints {:?}", (0..size / 4).take(40).map(|i| long(e, i * 4) as i32).collect::<Vec<_>>());
                }
                if size > attr {
                    println!("   links {}", e[attr..].iter().take(400).map(|c| format!("{c:02x}")).collect::<String>());
                }
                n += 1;
                at += 4 + size;
            }
        }
    }

    /// The curved surfaces of a real file (BIMCRAFT_STUDY_DGN8_POLES = a file): for each, how
    /// smooth its rows of points are (the sharpest turn between steps, in degrees) and a few
    /// of its points.
    #[test]
    fn study_dgn8_poles() {
        let Ok(file) = std::env::var("BIMCRAFT_STUDY_DGN8_POLES") else { return };
        let b = std::fs::read(&file).unwrap();
        let streams = crate::rvt::read_container(&b).unwrap();
        let m = Model { deep: true, k: 1.0, unit: 1.0, symbols: HashMap::new(), circles: vec![] };
        for st in streams.iter().filter(|s| s.name.contains("/Dgn^G/")) {
            let d = unfold(&st.data, 16);
            let list = elements(&d);
            for (i, e) in list.iter().enumerate() {
                if e.kind != 24 && e.kind != 27 {
                    continue;
                }
                let n = list[i + 1..].iter().take_while(|p| p.marks & IS_PART != 0 && matches!(p.kind, 21 | 25 | 26 | 28)).count();
                let Some(g) = m.poles(e, &list[i + 1..i + 1 + n]) else {
                    println!("kind {} not read", e.kind);
                    continue;
                };
                let turn = |r: &[V3]| -> f64 {
                    r.windows(3)
                        .map(|w| {
                            let (a, b): (V3, V3) = (std::array::from_fn(|c| w[1][c] - w[0][c]), std::array::from_fn(|c| w[2][c] - w[1][c]));
                            let (la, lb) = ((a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt(), (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt());
                            if la < 1e-9 || lb < 1e-9 { 0.0 } else { ((a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / la / lb).clamp(-1.0, 1.0).acos().to_degrees() }
                        })
                        .fold(0.0, f64::max)
                };
                let across: Vec<Vec<V3>> = (0..g[0].len()).map(|j| g.iter().map(|r| r[j]).collect()).collect();
                println!("kind {} grid {}x{}; sharpest turn along {:.1}, across {:.1}", e.kind, g.len(), g[0].len(), g.iter().map(|r| turn(r)).fold(0.0, f64::max), across.iter().map(|r| turn(r)).fold(0.0, f64::max));
                for r in g.iter().step_by((g.len() / 3).max(1)) {
                    println!("   row {:?}", r.iter().step_by((r.len() / 6).max(1)).map(|p| p.map(|x| (x / 1000.0).round())).collect::<Vec<_>>());
                }
            }
        }
    }

    /// Says what a real file gives (BIMCRAFT_STUDY_DGN8 = a file).
    #[test]
    fn study_dgn8_read() {
        let Ok(file) = std::env::var("BIMCRAFT_STUDY_DGN8") else { return };
        let b = std::fs::read(&file).unwrap();
        let (d, left) = read(&b, 1.0).unwrap();
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for p in d.lines.iter().flat_map(|l| [l.0, l.1]) {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        println!("READ {} lines, {} words, {} faces, {} points, {} left out; from {:.2?} to {:.2?} ft", d.lines.len(), d.words.len(), d.faces.len(), d.points.len(), left, lo, hi);
        // where the faces lie, by tens of feet
        let mut at: std::collections::BTreeMap<[i64; 3], usize> = Default::default();
        for f in &d.faces {
            let c: Vec<i64> = (0..3).map(|i| (f.iter().map(|p| p[i]).sum::<f64>() / f.len() as f64 / 100.0).floor() as i64).collect();
            *at.entry([c[0], c[1], c[2]]).or_default() += 1;
        }
        println!("faces by hundreds of feet: {at:?}");
        println!("words such as {:?}", d.words.iter().take(12).map(|w| (&w.3, (w.1 * 1000.0).round() / 1000.0, (w.2.to_degrees() * 10.0).round() / 10.0)).collect::<Vec<_>>());
        let turned: Vec<_> = d.words.iter().filter(|w| w.2.abs() > 0.01).take(6).map(|w| (&w.3, (w.2.to_degrees() * 10.0).round() / 10.0)).collect();
        println!("turned words {turned:?}");
        let mut turns: std::collections::BTreeMap<i64, (usize, String)> = Default::default();
        for x in &d.words {
            let e = turns.entry((x.2.to_degrees() * 10.0).round() as i64).or_default();
            e.0 += 1;
            e.1 = x.3.clone();
        }
        println!("turns of words (tenths of a degree, how many, one of them): {turns:?}");
    }
}
