//! MicroStation drawings (DGN) of version 7, whose layout is published: a chain of elements,
//! each with its kind, level, box and colour. Read and written here with own code. (Version 8
//! is a different kind of file; it is told apart and read in `dgn8`.)
use crate::geom::*;
use crate::model::*;
use crate::read::{Drawing, Frame};
use crate::render::*;
use crate::units::*;
use std::f64::consts::{PI, TAU};

type V3 = [f64; 3];
const FULL: f64 = 2147483648.0;
/// The most corners one line or shape holds.
const CORNERS: usize = 101;
/// The second word of a fill mark behind a shape.
const FILL: u16 = 0x41;

// ---------- numbers ----------

/// Whole numbers stand with their upper half first.
fn int(b: &[u8], i: usize) -> f64 {
    match b.get(i..i + 4) {
        Some(x) => i32::from_le_bytes([x[2], x[3], x[0], x[1]]) as f64,
        None => 0.0,
    }
}
fn word(b: &[u8], i: usize) -> usize {
    b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize).unwrap_or(0)
}
fn put_int(x: f64) -> [u8; 4] {
    let b = (x.round().clamp(-FULL, FULL - 1.0) as i32).to_le_bytes();
    [b[2], b[3], b[0], b[1]]
}
/// Broken numbers are in the old VAX form: a sign, 8 bits of power and 55 of the number.
fn real(b: &[u8], i: usize) -> f64 {
    let Some(x) = b.get(i..i + 8) else { return 0.0 };
    let w = (0..4).fold(0u64, |s, k| s << 16 | u16::from_le_bytes([x[k * 2], x[k * 2 + 1]]) as u64);
    let power = (w >> 55 & 255) as i32;
    if power == 0 {
        return 0.0;
    }
    let part = ((w & (1 << 55) - 1) | 1 << 55) as f64 / (1u64 << 56) as f64;
    part * 2f64.powi(power - 128) * if w >> 63 == 1 { -1.0 } else { 1.0 }
}
fn put_real(x: f64) -> [u8; 8] {
    let mut w = 0u64;
    if x != 0.0 && x.is_finite() {
        let (mut m, mut p) = (x.abs(), 128);
        while m >= 1.0 {
            (m, p) = (m * 0.5, p + 1);
        }
        while m < 0.5 {
            (m, p) = (m * 2.0, p - 1);
        }
        if (1..256).contains(&p) {
            w = ((x < 0.0) as u64) << 63 | (p as u64) << 55 | (m * (1u64 << 56) as f64) as u64 & (1 << 55) - 1;
        }
    }
    let mut out = [0; 8];
    for k in 0..4 {
        out[k * 2..k * 2 + 2].copy_from_slice(&((w >> (48 - 16 * k)) as u16).to_le_bytes());
    }
    out
}

// ---------- reading ----------

/// How a drawing counts: what one of its steps is in feet, and where its zero is.
struct Count {
    deep: bool,
    k: f64,
    zero: V3,
}
impl Count {
    fn at(&self, p: V3) -> V3 {
        std::array::from_fn(|i| (p[i] - self.zero[i]) * self.k)
    }
    /// `n` points of whole numbers from place `i` on.
    fn points(&self, b: &[u8], i: usize, n: usize) -> Vec<V3> {
        let w = if self.deep { 12 } else { 8 };
        (0..n).filter(|j| i + (j + 1) * w <= b.len()).map(|j| [int(b, i + j * w), int(b, i + j * w + 4), if self.deep { int(b, i + j * w + 8) } else { 0.0 }]).collect()
    }
    /// The directions of a thing turned in space (it is told by the turn back to flat).
    fn turned(&self, b: &[u8], i: usize) -> Frame {
        if !self.deep {
            let (s, c) = (int(b, i) / 360_000.0).to_radians().sin_cos();
            return Frame { x: [c, s, 0.0], y: [-s, c, 0.0], z: [0.0, 0.0, 1.0], o: [0.0; 3] };
        }
        let q: Vec<f64> = (0..4).map(|k| int(b, i + k * 4) / FULL).collect();
        let (w, x, y, z) = (q[0], -q[1], -q[2], -q[3]);
        Frame {
            x: [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)],
            y: [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)],
            z: [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y)],
            o: [0.0; 3],
        }
    }
}
/// What a unit's short name in a drawing means, in feet.
fn named(n: &[u8]) -> Option<f64> {
    Some(match String::from_utf8_lossy(n).trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_lowercase().as_str() {
        "m" | "me" | "mt" => 1.0 / 0.3048,
        "mm" => 1.0 / 304.8,
        "cm" => 1.0 / 30.48,
        "dm" => 1.0 / 3.048,
        "km" => 1000.0 / 0.3048,
        "ft" | "'" | "sf" => 1.0,
        "in" | "\"" | "si" => 1.0 / 12.0,
        "yd" => 3.0,
        "mi" => 5280.0,
        _ => return None,
    })
}
/// Reads a version 7 drawing. `k`: its unit in feet when it does not say. Gives also how many
/// things of kinds not read here were left out.
pub fn read(b: &[u8], k: f64) -> Result<(Drawing, usize), String> {
    if crate::dgn8::is_one(b) {
        return crate::dgn8::read(b, k);
    }
    if b.len() < 1540 || b[1] & 127 != 9 || word(b, 2) < 700 {
        return Err("This is not a DGN file of version 7.".into());
    }
    let deep = b[1214] & 0x40 != 0;
    let (subs, steps) = (int(b, 1112).max(1.0), int(b, 1116).max(1.0));
    let unit = named(&b[1120..1122]).or_else(|| named(&b[1122..1124]).map(|s| s * subs)).unwrap_or(k);
    let c = Count { deep, k: unit / (subs * steps), zero: [real(b, 1240), real(b, 1248), if deep { real(b, 1256) } else { 0.0 }] };
    let (mut out, mut left) = (Drawing::default(), 0);
    let mut solid = vec![];
    let mut knots: Vec<f64> = vec![];
    let mut order = 0;
    let mut i = 0;
    while i + 4 <= b.len() && word(b, i) != 0xffff {
        let n = word(b, i + 2) * 2 + 4;
        let Some(e) = b.get(i..i + n) else { break };
        i += n;
        let kind = e[1] & 127;
        // the inside of a stored symbol is not drawn where it is stored
        if kind == 34 {
            i += word(e, 36) * 2 - (word(e, 36) * 2).min(n - 38);
            continue;
        }
        if e[1] & 128 != 0 || n < 40 {
            continue;
        }
        let chain = |p: Vec<V3>, out: &mut Drawing| out.lines.extend(p.windows(2).map(|w| (c.at(w[0]), c.at(w[1]))));
        match kind {
            3 => {
                let p = c.points(e, 36, 2);
                if p.len() == 2 && p[0] == p[1] {
                    out.points.push(c.at(p[0]));
                } else {
                    chain(p, &mut out);
                }
            }
            4 => chain(c.points(e, 38, word(e, 36)), &mut out),
            6 => {
                let p = c.points(e, 38, word(e, 36));
                solid.push(p.iter().map(|q| c.at(*q)).collect::<Vec<_>>());
                chain(p, &mut out);
            }
            11 => {
                // two helping points stand before and behind the curve
                let p = c.points(e, 38, word(e, 36));
                if p.len() < 6 {
                    continue;
                }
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
                chain(l, &mut out);
            }
            15 | 16 => {
                let arc = kind == 16;
                let s = if arc { 44 } else { 36 };
                let turn = c.turned(e, s + 16);
                let o = s + 16 + if deep { 16 } else { 4 };
                let mid = [real(e, o), real(e, o + 8), if deep { real(e, o + 16) } else { 0.0 }];
                let (r, q) = (real(e, s), real(e, s + 8));
                let (from, way) = if arc {
                    // (the way round keeps its sign in a bit of its own)
                    let w = (word(e, 40) as u32) << 16 | word(e, 42) as u32;
                    let w = (w & 0x7fff_ffff) as f64 / 360_000.0 * if w >> 31 == 1 { -1.0 } else { 1.0 };
                    ((int(e, 36) / 360_000.0).to_radians(), if w == 0.0 { TAU } else { w.to_radians() })
                } else {
                    (0.0, TAU)
                };
                let m = ((way.abs() / PI * 18.0).ceil() as usize).clamp(2, 72);
                chain((0..=m).map(|j| from + way * j as f64 / m as f64).map(|t| (r * t.cos(), q * t.sin())).map(|(x, y)| std::array::from_fn(|a| mid[a] + turn.x[a] * x + turn.y[a] * y)).collect(), &mut out);
            }
            17 => {
                let turn = c.turned(e, 46);
                let o = if deep { 62 } else { 50 };
                let h = int(e, 42).abs() * 0.006 * c.k;
                let p = c.at([int(e, o), int(e, o + 4), if deep { int(e, o + 8) } else { 0.0 }]);
                let t = o + if deep { 12 } else { 8 };
                let Some(w) = e.get(t + 2..t + 2 + e[t.min(n - 1)] as usize) else { continue };
                let s: String = w.iter().map(|c| *c as char).filter(|c| !c.is_control()).collect();
                if !s.trim().is_empty() {
                    out.words.push((p2(p[0], p[1]) + p2(turn.y[0], turn.y[1]) * h, h, turn.x[1].atan2(turn.x[0]), s));
                }
            }
            27 => {
                order = (e[40] & 15) as usize + 2;
                knots.clear();
            }
            26 => knots = (0..(n - 36) / 4).map(|j| int(e, 36 + j * 4) / FULL).collect(),
            21 => {
                let p: Vec<P2> = c.points(e, 38, word(e, 36)).iter().map(|p| c.at(*p)).map(|p| p2(p[0], p[1])).collect();
                let l = even_spline(&p, &knots, order);
                out.lines.extend(l.windows(2).map(|w| ([w[0].x, w[0].y, 0.0], [w[1].x, w[1].y, 0.0])));
            }
            // heads of things whose parts follow, and what is not drawn at all
            0 | 1 | 2 | 5 | 7 | 8 | 9 | 10 | 12 | 14 | 18 | 19 | 24 | 25 | 28 | 33 | 37 | 38 | 66 => {}
            _ => left += 1,
        }
    }
    // in a drawing with heights, shapes are surfaces
    let high = |p: &V3| p[2].abs() > 1e-6;
    if deep && solid.iter().flatten().any(high) {
        let mut sides = std::collections::HashSet::new();
        let key = |p: &V3| p.map(|x| (x * 1e6).round() as i64);
        for f in &solid {
            f.windows(2).for_each(|w| drop(sides.insert((key(&w[0]), key(&w[1])))));
        }
        out.lines.retain(|(a, b)| !sides.contains(&(key(a), key(b))));
        out.faces = solid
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
/// A smooth curve: its own knots, or evenly spread ones between full ends.
fn even_spline(p: &[P2], inner: &[f64], order: usize) -> Vec<P2> {
    let (n, deg) = (p.len(), order.max(2) - 1);
    if n <= deg {
        return p.to_vec();
    }
    let m = n - deg - 1;
    let mut k = vec![0.0; deg + 1];
    k.extend((1..=m).map(|i| if inner.len() >= m { inner[i - 1] } else { i as f64 / (m + 1) as f64 }));
    k.extend(vec![1.0; deg + 1]);
    crate::read::spline(p, &k, deg)
}

// ---------- writing ----------

struct Out {
    b: Vec<u8>,
    deep: bool,
    /// steps in a foot
    k: f64,
    colors: Vec<[u8; 3]>,
    levels: Vec<String>,
    lo: V3,
    hi: V3,
}
impl Out {
    fn new(doc: &Doc, deep: bool) -> Out {
        // a hundredth of a millimetre, or a thousandth of an inch
        let k = if doc.units == UnitSys::Metric { 30480.0 } else { 12000.0 };
        Out { b: vec![], deep, k, colors: vec![[0; 3]], levels: vec![], lo: [f64::MAX; 3], hi: [f64::MIN; 3] }
    }
    fn point(&self, p: V3) -> Vec<u8> {
        p.iter().take(if self.deep { 3 } else { 2 }).flat_map(|x| put_int(x * self.k)).collect()
    }
    /// One element: what stands before its own data is the same for all.
    fn add(&mut self, kind: u8, look: &Look, around: &[V3], own: &[u8], fill: Option<u8>) {
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        for p in around {
            for i in 0..3 {
                (lo[i], hi[i]) = (lo[i].min(p[i]), hi[i].max(p[i]));
                (self.lo[i], self.hi[i]) = (self.lo[i].min(p[i]), self.hi[i].max(p[i]));
            }
        }
        let mut own = own.to_vec();
        own.resize(own.len().next_multiple_of(2), 0);
        let mut e = vec![look.level & 63 | if look.part { 128 } else { 0 }, kind, 0, 0];
        // boxes count from the lowest number there is
        for p in [lo, hi] {
            for (i, x) in p.iter().enumerate() {
                let mut q = put_int(if i == 2 && !self.deep { 0.0 } else { x * self.k });
                q[1] ^= 128;
                e.extend(if i == 2 && !self.deep { [0; 4] } else { q });
            }
        }
        e.extend((look.group as u16).to_le_bytes());
        e.extend(((own.len() + 4) as u16 / 2).to_le_bytes());
        // new; flat; with a fill behind it
        let mut props = 0x0200u16 | 0x2000;
        if fill.is_some() {
            props |= 0x0800;
        }
        e.extend(props.to_le_bytes());
        e.extend([look.dash as u8 * 3 | look.weight << 3, look.color]);
        e.extend(own);
        if let Some(c) = fill {
            for w in [0x1007, FILL, 0x0802, 0x0001, c as u16, 0, 0, 0] {
                e.extend((w as u16).to_le_bytes());
            }
        }
        let n = (e.len() as u16 - 4) / 2;
        e[2..4].copy_from_slice(&n.to_le_bytes());
        self.b.extend(e);
    }
    fn color(&mut self, c: [u8; 3]) -> u8 {
        if let Some(i) = self.colors.iter().position(|x| *x == c) {
            return i as u8;
        }
        if self.colors.len() < 255 {
            self.colors.push(c);
            return self.colors.len() as u8 - 1;
        }
        let far = |a: &[u8; 3]| a.iter().zip(&c).map(|(a, b)| (*a as i32 - *b as i32).pow(2)).sum::<i32>();
        (0..255).min_by_key(|i| far(&self.colors[*i])).unwrap_or(0) as u8
    }
    fn level(&mut self, doc: &Doc, id: Id) -> u8 {
        let name = match doc.get(id) {
            Some(e) => e.kind.label().to_string(),
            None => String::new(),
        };
        let i = self.levels.iter().position(|l| *l == name).unwrap_or_else(|| {
            self.levels.push(name);
            self.levels.len() - 1
        });
        (i % 63) as u8 + 1
    }
    /// A line through many points, or a closed shape.
    fn chain(&mut self, look: &Look, p: &[V3], shut: bool, fill: Option<u8>) {
        let mut p = p.to_vec();
        if shut {
            p.push(p[0]);
        }
        let points = |o: &Out, p: &[V3]| -> Vec<u8> { p.iter().flat_map(|q| o.point(*q)).collect() };
        if p.len() == 2 {
            let own = points(self, &p);
            return self.add(3, look, &p, &own, None);
        }
        if p.len() <= CORNERS {
            let mut own = (p.len() as u16).to_le_bytes().to_vec();
            own.extend(points(self, &p));
            return self.add(if shut { 6 } else { 4 }, look, &p, &own, fill);
        }
        // a longer one is a head with its pieces behind it
        let pieces: Vec<Vec<V3>> = (0..p.len() - 1).step_by(CORNERS - 1).map(|i| p[i..(i + CORNERS).min(p.len())].to_vec()).collect();
        let size = if self.deep { 12 } else { 8 };
        let words: usize = pieces.iter().map(|q| (38 + q.len() * size) / 2).sum::<usize>() + 5;
        let mut own = (words as u16).to_le_bytes().to_vec();
        own.extend((pieces.len() as u16).to_le_bytes());
        own.extend([0; 8]);
        self.add(if shut { 14 } else { 12 }, look, &p, &own, None);
        let part = Look { part: true, ..*look };
        for q in pieces {
            let mut own = (q.len() as u16).to_le_bytes().to_vec();
            own.extend(points(self, &q));
            self.add(4, &part, &q, &own, None);
        }
    }
    /// The turn about the upright: an angle in flat drawings, four numbers in space.
    fn turn(&self, a: f64) -> Vec<u8> {
        if self.deep {
            [(a * 0.5).cos(), 0.0, 0.0, -(a * 0.5).sin()].iter().flat_map(|x| put_int(x * (FULL - 1.0))).collect()
        } else {
            put_int(a.to_degrees().rem_euclid(360.0) * 360_000.0).to_vec()
        }
    }
    fn circle(&mut self, look: &Look, m: P2, r: f64, fill: Option<u8>) {
        let mut own: Vec<u8> = [put_real(r * self.k), put_real(r * self.k)].concat();
        own.extend(self.turn(0.0));
        own.extend([put_real(m.x * self.k), put_real(m.y * self.k)].concat());
        if self.deep {
            own.extend(put_real(0.0));
        }
        self.add(15, look, &[[m.x - r, m.y - r, 0.0], [m.x + r, m.y + r, 0.0]], &own, fill);
    }
    /// One line of words; `at` is the start of its foot.
    fn words(&mut self, look: &Look, at: P2, s: &str, h: f64, rot: f64) {
        let t: Vec<u8> = s.chars().map(|c| match c { '–' | '—' | '−' => b'-', '’' | '′' => b'\'', '″' | '“' | '”' => b'"', c if (c as u32) < 256 => c as u32 as u8, _ => b'?' }).take(255).collect();
        let wide = h * LETTER;
        let mut own = vec![1, 2];
        own.extend(put_int(wide * self.k / 0.006));
        own.extend(put_int(h * self.k / 0.006));
        own.extend(self.turn(rot));
        own.extend(self.point([at.x, at.y, 0.0]));
        own.extend([t.len() as u8, 0]);
        own.extend(&t);
        let w = wide * t.len() as f64;
        let around: Vec<V3> = [p2(0.0, 0.0), p2(w, 0.0), p2(w, h), p2(0.0, h)].iter().map(|p| at + p.rot(rot)).map(|p| [p.x, p.y, 0.0]).collect();
        self.add(17, look, &around, &own, None);
    }
    /// The whole file: settings, colours, then everything drawn.
    fn finish(mut self, doc: &Doc) -> Vec<u8> {
        if self.lo[0] > self.hi[0] {
            (self.lo, self.hi) = ([0.0; 3], [100.0; 3]);
        }
        let mut t = vec![0u8; 1536];
        t[..4].copy_from_slice(&[8, 9, 0xfe, 2]);
        let mut set = |i: usize, b: &[u8]| t[i..i + b.len()].copy_from_slice(b);
        // eight windows; the first shows everything from above
        let size: V3 = std::array::from_fn(|i| (self.hi[i] - self.lo[i]).max(1.0) * 1.05);
        for v in 0..8 {
            let at = 46 + v * 118;
            set(at, &0xb05cu16.to_le_bytes());
            set(at + 2, &[0xff; 8]);
            for i in 0..3 {
                let mid = (self.lo[i] + self.hi[i]) * 0.5;
                if self.deep || i < 2 {
                    set(at + 10 + i * 4, &put_int((mid - size[i] * 0.5) * self.k));
                    set(at + 22 + i * 4, &put_int(size[i] * self.k));
                }
                set(at + 34 + i * 32, &put_real(1.0));
            }
            set(at + 106, &put_real(1.0));
        }
        let metric = doc.units == UnitSys::Metric;
        let (subs, names) = if metric { (1000.0, *b"m\0mm") } else { (12.0, *b"ftin") };
        set(1112, &put_int(subs));
        set(1116, &put_int(self.k * if metric { 1.0 / 0.3048 } else { 1.0 } / subs));
        set(1120, &names);
        for i in [1130, 1138, 1146] {
            set(i, &put_real(1.0));
        }
        // everything turned on that shows what is drawn; with or without heights
        set(1212, &[0x88, 0x88, if self.deep { 0xda } else { 0x9a }, 1]);
        for i in 0..3 {
            set(1216 + i * 4, &put_int(FULL));
            set(1228 + i * 4, &put_int(-FULL));
        }
        let mut b = t;
        // a tablet that is not there, and the levels in their own colours
        for (kind, n) in [(8u8, 356usize), (10, 156)] {
            let mut e = vec![0u8; n];
            e[1] = kind;
            e[2..4].copy_from_slice(&((n as u16 - 4) / 2).to_le_bytes());
            b.extend(e);
        }
        // the colours: first that of the paper, then those of the numbers 0 to 254
        let mut e = vec![0u8; 38];
        (e[0], e[1]) = (1, 5);
        e.extend([255; 3]);
        (0..255).for_each(|i| e.extend(self.colors.get(i).copied().unwrap_or([128; 3])));
        e.resize(e.len().next_multiple_of(2), 0);
        let n = (e.len() as u16 - 4) / 2;
        e[2..4].copy_from_slice(&n.to_le_bytes());
        let own = (e.len() as u16 - 32) / 2;
        e[30..32].copy_from_slice(&own.to_le_bytes());
        b.extend(e);
        b.extend(&self.b);
        b.extend([0xff, 0xff]);
        b.resize(b.len().next_multiple_of(512), 0);
        b
    }
}
/// The room a letter takes, in parts of its height.
const LETTER: f64 = 0.6;
#[derive(Clone, Copy, Default)]
struct Look {
    level: u8,
    color: u8,
    weight: u8,
    dash: bool,
    group: usize,
    part: bool,
}

/// What a view or sheet shows, as a flat drawing at its true size.
pub fn flat(doc: &Doc, prims: &[Prim]) -> Vec<u8> {
    let mut o = Out::new(doc, false);
    let v = |p: &P2| [p.x, p.y, 0.0];
    let filled = |p: &Prim| p.fill.filter(|f| f[3] >= 30 && f[..3].iter().any(|c| *c <= 250)).map(|f| [f[0], f[1], f[2]]);
    // filled areas lie under the lines
    for p in prims {
        let (Some(f), Shape::Poly(pts)) = (filled(p), &p.shape) else { continue };
        if pts.len() < 3 {
            continue;
        }
        let c = o.color(f);
        let look = Look { level: o.level(doc, p.id), color: c, ..Default::default() };
        if pts.len() < CORNERS {
            o.chain(&look, &pts.iter().map(v).collect::<Vec<_>>(), true, Some(c));
        } else {
            for t in triangulate(pts) {
                o.chain(&look, &t.map(|i| v(&pts[i])), true, Some(c));
            }
        }
    }
    for p in prims {
        let words = matches!(p.shape, Shape::Text { .. });
        if p.pen == 0 && !words {
            continue;
        }
        let look = Look { level: o.level(doc, p.id), color: o.color(p.color), weight: if words { 0 } else { ((pen_mm(p.pen) / 0.13).round() as u8).min(31) }, dash: p.dash, ..Default::default() };
        match &p.shape {
            Shape::Line(a, b) => o.chain(&look, &[v(a), v(b)], false, None),
            Shape::Poly(l) if l.len() > 2 => o.chain(&look, &l.iter().map(v).collect::<Vec<_>>(), true, None),
            Shape::Poly(l) | Shape::Open(l) if l.len() > 1 => o.chain(&look, &l.iter().map(v).collect::<Vec<_>>(), false, None),
            Shape::Circle(m, r) => {
                let f = filled(p).map(|f| o.color(f));
                o.circle(&look, *m, *r, f);
            }
            Shape::Text { p: at, s, h, center, rot, align } => {
                let lines: Vec<&str> = s.split('\n').collect();
                let step = h * 1.4;
                for (i, t) in lines.iter().enumerate().filter(|(_, t)| !t.trim().is_empty()) {
                    let down = if *center { ((lines.len() - 1) as f64 * 0.5 - i as f64) * step - h * 0.5 } else { -(i as f64) * step - h };
                    let back = if *center { 0.5 } else { (*align).min(2) as f64 * 0.5 };
                    o.words(&look, *at + p2(-back * t.chars().count() as f64 * h * LETTER, down).rot(*rot), t, *h, *rot);
                }
            }
            _ => {}
        }
    }
    o.finish(doc)
}
/// The whole building as surfaces in space; the faces of one thing belong together.
pub fn model(doc: &Doc) -> Vec<u8> {
    let mut o = Out::new(doc, true);
    for (n, e) in doc.elems.iter().filter(|e| !e.kind.is_anno() && !e.linked).enumerate() {
        for f in elem_geometry(doc, e).1 {
            if f.pts.len() < 3 {
                continue;
            }
            let look = Look { level: o.level(doc, e.id), color: o.color(f.color), group: n % 65_000 + 1, ..Default::default() };
            if f.pts.len() < CORNERS {
                o.chain(&look, &f.pts, true, None);
            } else {
                for t in crate::files_out::triangles(&f.pts) {
                    o.chain(&look, &t, true, None);
                }
            }
        }
    }
    o.finish(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(p: impl Iterator<Item = V3>) -> (V3, V3) {
        p.fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| (std::array::from_fn(|i| lo[i].min(p[i])), std::array::from_fn(|i| hi[i].max(p[i]))))
    }
    #[test]
    fn old_numbers_go_both_ways() {
        assert_eq!(real(&[0x80, 0x40, 0, 0, 0, 0, 0, 0], 0), 1.0);
        for x in [0.0, 1.0, -1.0, 0.1, 12345.678, -9.9e-8, 4.2e11, 0.5, 0.75] {
            assert!((real(&put_real(x), 0) - x).abs() <= x.abs() * 1e-15, "{x}");
        }
        for x in [0.0, 1.0, -1.0, 70000.0, -70000.0, 2147483647.0] {
            assert_eq!(int(&put_int(x), 0), x);
        }
    }
    #[test]
    fn drawings_come_back() {
        for units in [UnitSys::Metric, UnitSys::Imperial] {
            let mut doc = Doc::sample();
            doc.units = units;
            let v = doc.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
            let prims = view_prims(&doc, &v, &Hide::default());
            let (d, left) = read(&flat(&doc, &prims), 1.0).unwrap();
            let size = span(prims.iter().filter(|p| p.pen > 0).flat_map(|p| match &p.shape {
                Shape::Line(a, b) => vec![*a, *b],
                Shape::Poly(v) | Shape::Open(v) => v.clone(),
                Shape::Circle(c, r) => vec![*c - p2(*r, *r), *c + p2(*r, *r)],
                _ => vec![],
            }).map(|p| [p.x, p.y, 0.0]));
            let s = span(d.lines.iter().flat_map(|l| [l.0, l.1]));
            assert!(left == 0 && d.faces.is_empty());
            assert!((0..2).all(|i| (s.0[i] - size.0[i]).abs() < 0.01 && (s.1[i] - size.1[i]).abs() < 0.01), "{s:?} {size:?}");
            assert!(d.words.iter().any(|w| w.3.contains("Kitchen")));
        }
    }
    #[test]
    fn buildings_come_back() {
        let doc = Doc::sample();
        let all = span(all_faces(&doc).into_iter().flat_map(|f| f.pts));
        let (d, _) = read(&model(&doc), 1.0).unwrap();
        let s = span(d.faces.iter().flatten().copied());
        assert!((0..3).all(|i| (s.0[i] - all.0[i]).abs() < 1e-3 && (s.1[i] - all.1[i]).abs() < 1e-3), "{s:?} {all:?}");
    }
    #[test]
    fn long_lines_turned_words_and_arcs() {
        let doc = Doc::new(UnitSys::Metric);
        for deep in [false, true] {
            let mut o = Out::new(&doc, deep);
            let p: Vec<V3> = (0..250).map(|i| [i as f64, (i % 7) as f64, 0.0]).collect();
            o.chain(&Look::default(), &p, false, None);
            o.words(&Look::default(), p2(3.0, 4.0), "Door 90°", 0.5, 0.7);
            o.circle(&Look::default(), p2(5.0, 5.0), 2.0, None);
            let (d, _) = read(&o.finish(&doc), 1.0).unwrap();
            assert_eq!(d.lines.len(), 249 + 36);
            let w = &d.words[0];
            assert!(w.3 == "Door 90°" && (w.2 - 0.7).abs() < 1e-5 && (w.1 - 0.5).abs() < 1e-4 && w.0.dist(p2(3.0, 4.0) + p2(0.0, 0.5).rot(0.7)) < 1e-3, "{w:?}");
        }
    }
    /// Drawings of other programs: BIMCRAFT_DGN names a folder of them.
    #[test]
    fn real_drawings_are_read() {
        let Ok(dir) = std::env::var("BIMCRAFT_DGN") else { return };
        for f in std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("dgn"))) {
            let b = std::fs::read(&f).unwrap();
            let mut kinds = std::collections::BTreeMap::new();
            let mut i = 0;
            while b[0] != 0xd0 && i + 4 <= b.len() && word(&b, i) != 0xffff {
                *kinds.entry(b[i + 1] & 127).or_insert(0) += 1;
                i += word(&b, i + 2) * 2 + 4;
            }
            println!("{} {kinds:?}", f.file_name().unwrap().to_string_lossy());
            match read(&b, 1.0) {
                Ok((d, left)) => println!("   {} lines, {:?}, {} faces, {left} left out, {:?}", d.lines.len(), d.words, d.faces.len(), span(d.lines.iter().flat_map(|l| [l.0, l.1]))),
                Err(e) => println!("   {e}"),
            }
        }
    }
    /// BIMCRAFT_DGN_OUT: where to leave drawings for other programs to look at.
    #[test]
    fn drawings_for_others() {
        let Ok(dir) = std::env::var("BIMCRAFT_DGN_OUT") else { return };
        let doc = Doc::sample();
        let v = doc.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
        std::fs::write(format!("{dir}/plan.dgn"), flat(&doc, &view_prims(&doc, &v, &Hide::default()))).unwrap();
        std::fs::write(format!("{dir}/house.dgn"), model(&doc)).unwrap();
    }
}

#[cfg(test)]
mod study8 {
    /// Lists the streams of a version 8 file (BIMCRAFT_STUDY_DGN8 = a file).
    #[test]
    fn study_dgn8_streams() {
        let Ok(file) = std::env::var("BIMCRAFT_STUDY_DGN8") else { return };
        let b = std::fs::read(&file).unwrap();
        let streams = crate::rvt::read_container(&b).unwrap();
        for s in &streams {
            let head: Vec<String> = s.data.iter().take(48).map(|b| format!("{b:02x}")).collect();
            println!("STREAM {:60} {:8} {}", s.name, s.data.len(), head.join(" "));
        }
        // with BIMCRAFT_STUDY_DGN8_OUT naming a folder: every stream unfolded into a file there
        if let Ok(out) = std::env::var("BIMCRAFT_STUDY_DGN8_OUT") {
            use std::io::Read;
            std::fs::create_dir_all(&out).unwrap();
            for s in &streams {
                let at = s.data.windows(2).take(24).position(|w| w[0] == 0x78 && (w[1] == 0x5e || w[1] == 0x9c || w[1] == 0xda || w[1] == 0x01));
                let mut v = vec![];
                if let Some(at) = at {
                    let _ = flate2::read::ZlibDecoder::new(&s.data[at..]).read_to_end(&mut v);
                }
                let name: String = s.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
                println!("UNFOLDED {name}: {} bytes from {} (starting at {:?})", v.len(), s.data.len(), at);
                std::fs::write(std::path::Path::new(&out).join(name), if v.is_empty() { &s.data } else { &v }).unwrap();
            }
        }
    }
}
