//! MicroStation drawings (DGN) of version 8. Their layout is not published: what is read
//! here was worked out by BIMCraft's own study of files the original program writes. The
//! file is a container of streams; the model's elements lie in streams squeezed in parts of
//! a thousand, each element with a head (kind, size, level, number, colours, box) and its own
//! numbers as reals. Read: lines, line strings, shapes, arcs, ellipses, curves, words, cells
//! and shared cells (a symbol kept once and placed many times). Other kinds are counted as
//! left out.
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

struct El<'a> {
    kind: u16,
    marks: u16,
    own: &'a [u8],
    links: &'a [u8],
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
        out.push(El { kind: (word(e, 0) & 127) as u16, marks: word(e, 2) as u16, own: e.get(HEAD..attr).unwrap_or(&[]), links: &e[attr..] });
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
    symbols: HashMap<String, Vec<El<'a>>>,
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
    /// Draws a run of elements; gives how many were of kinds not read.
    fn draw(&self, list: &[El], put: &Put, depth: usize, faces: &mut Vec<Vec<V3>>, out: &mut Drawing) -> usize {
        let mut left = 0;
        // (the insides of a symbol kept in the model itself are drawn only where it is placed)
        let mut inside_symbol = false;
        for e in list {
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
                15 | 16 => {
                    // an arc starts with where it begins and how far it goes round
                    let s = if e.kind == 16 { 16 } else { 0 };
                    let (from, way) = if e.kind == 16 { (real(b, 0), real(b, 8)) } else { (0.0, TAU) };
                    let way = if way == 0.0 { TAU } else { way.clamp(-TAU, TAU) };
                    let (r, q) = (real(b, s), real(b, s + 8));
                    let (turn, o) = self.turned(b, s + 16);
                    let mid = self.point(b, o);
                    let m = ((way.abs() / PI * 18.0).ceil() as usize).clamp(2, 72);
                    let l: Vec<V3> = (0..=m).map(|j| from + way * j as f64 / m as f64).map(|t| (r * t.cos(), q * t.sin())).map(|(x, y)| std::array::from_fn(|a| mid[a] + turn[0][a] * x + turn[1][a] * y)).collect();
                    self.chain(&l, put, out);
                }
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
                    left += self.draw(parts, &put.then(&inner), depth + 1, faces, out);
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
    let mut k = 1.0 / 304_800.0;
    if let Some(h) = streams.iter().find(|s| s.0 == format!("Dgn-Md/{model}/Dgn~Mh")) {
        let h = unfold(h.1, 0);
        if let Some(s) = (0..h.len().saturating_sub(0x100)).step_by(4).find(|s| word(&h, s + 4) == 66 && s + 4 + long(&h, s + 8) * 2 == h.len()) {
            let (steps, n, d) = (real(&h, s + 4 + 0xE0), real(&h, s + 4 + 0xE8), real(&h, s + 4 + 0xF0));
            if steps > 0.0 && n > 0.0 && d > 0.0 {
                k = d / n / 0.3048 / steps;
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
                symbols.entry(n.clone()).or_default().push(El { kind: e.kind, marks: e.marks, own: e.own, links: e.links });
            }
        }
    }
    let m = Model { deep, k, symbols };
    let (mut out, mut left, mut faces) = (Drawing::default(), 0, vec![]);
    for list in &lists {
        left += m.draw(list, &Put::SAME, 0, &mut faces, &mut out);
    }
    // in a drawing with heights, shapes are surfaces
    let high = |p: &V3| p[2].abs() > 1e-6;
    if deep && faces.iter().flatten().any(high) {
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
