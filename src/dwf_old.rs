//! The older DWF (version 6: a zip of pages; before that, one stream). Its drawings are
//! streams of short commands, some written as text and some as bytes. The layout came with
//! its maker's own toolkit; the reading here is BIMCraft's own, tried on files the original
//! program writes. The lines, curves and words of the flat pages are read, and filled areas
//! as their outlines; pictures and the 3D pages are passed over.
use crate::geom::*;
use crate::read::xml;
use std::collections::BTreeMap;
use std::io::Read;

type Words = (P2, f64, f64, String);

/// What one drawing stream holds, in its own whole-number units.
#[derive(Default)]
pub struct Drawing {
    pub lines: Vec<([f64; 2], [f64; 2])>,
    /// the foot of the first letter, the letter height, the turn, the words
    pub words: Vec<([f64; 2], f64, f64, String)>,
    /// how often each command came
    pub tally: BTreeMap<String, usize>,
    /// a command that could not be read, and where it stands
    pub stopped: Option<(usize, String)>,
}

/// Steps of a full circle.
const ROUND: usize = 48;
/// The most points one command may bring.
const POINTS_MOST: usize = 2_000_000;

struct Reader<'a> {
    d: &'a [u8],
    i: usize,
    /// the last point read: every point is told from the one before it
    at: (i64, i64),
    fill: bool,
    seen: bool,
    white: bool,
    high: f64,
    turn: f64,
    map: Vec<[u8; 4]>,
    /// the window of the page that is being drawn in, when it is an upright box
    clip: Option<[f64; 4]>,
    out: Drawing,
}

/// The part of a line inside an upright box.
fn inside(a: [f64; 2], b: [f64; 2], c: &[f64; 4]) -> Option<([f64; 2], [f64; 2])> {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let d = [b[0] - a[0], b[1] - a[1]];
    for (p, q) in [(-d[0], a[0] - c[0]), (d[0], c[2] - a[0]), (-d[1], a[1] - c[1]), (d[1], c[3] - a[1])] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    (t0 <= t1).then(|| ([a[0] + d[0] * t0, a[1] + d[1] * t0], [a[0] + d[0] * t1, a[1] + d[1] * t1]))
}

impl Reader<'_> {
    fn u8(&mut self) -> Option<u8> {
        let b = *self.d.get(self.i)?;
        self.i += 1;
        Some(b)
    }
    fn u16(&mut self) -> Option<u16> {
        let b = self.d.get(self.i..self.i + 2)?;
        self.i += 2;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }
    fn i16(&mut self) -> Option<i16> {
        self.u16().map(|v| v as i16)
    }
    fn i32(&mut self) -> Option<i32> {
        let b = self.d.get(self.i..self.i + 4)?;
        self.i += 4;
        Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn pt32(&mut self) -> Option<[f64; 2]> {
        let (x, y) = (self.i32()?, self.i32()?);
        self.at = (self.at.0 + x as i64, self.at.1 + y as i64);
        Some([self.at.0 as f64, self.at.1 as f64])
    }
    fn pt16(&mut self) -> Option<[f64; 2]> {
        let (x, y) = (self.i16()?, self.i16()?);
        self.at = (self.at.0 + x as i64, self.at.1 + y as i64);
        Some([self.at.0 as f64, self.at.1 as f64])
    }
    /// How many points follow: one byte, or nothing in it and two bytes more.
    fn count(&mut self) -> Option<usize> {
        match self.u8()? {
            0 => Some(256 + self.u16()? as usize),
            n => Some(n as usize),
        }
    }
    fn points(&mut self, wide: bool) -> Option<Vec<[f64; 2]>> {
        let n = self.count()?;
        if n > POINTS_MOST || self.d.len() - self.i < n * if wide { 8 } else { 4 } {
            return None;
        }
        (0..n).map(|_| if wide { self.pt32() } else { self.pt16() }).collect()
    }
    fn draws(&self) -> bool {
        self.seen && !self.white
    }
    fn path(&mut self, pts: &[[f64; 2]], closed: bool) {
        if !self.draws() {
            return;
        }
        let mut l: Vec<([f64; 2], [f64; 2])> = pts.windows(2).map(|w| (w[0], w[1])).collect();
        if closed && pts.len() > 2 {
            l.push((pts[pts.len() - 1], pts[0]));
        }
        match &self.clip {
            Some(c) => self.out.lines.extend(l.into_iter().filter_map(|(a, b)| inside(a, b, c))),
            None => self.out.lines.extend(l),
        }
    }
    /// Part of an ellipse: angles as 65536 to the full turn.
    fn curve(&mut self, c: [f64; 2], major: f64, minor: f64, start: u16, end: u16, tilt: u16) {
        let full = 65536.0;
        let (a, mut b) = (start as f64, end as f64);
        if b <= a {
            b += full;
        }
        let steps = (((b - a) / full * ROUND as f64).ceil() as usize).clamp(2, ROUND);
        let t = tilt as f64 / full * std::f64::consts::TAU;
        let pts: Vec<[f64; 2]> = (0..=steps)
            .map(|k| {
                let w = (a + (b - a) * k as f64 / steps as f64) / full * std::f64::consts::TAU;
                let (x, y) = (major * w.cos(), minor * w.sin());
                [c[0] + x * t.cos() - y * t.sin(), c[1] + x * t.sin() + y * t.cos()]
            })
            .collect();
        self.path(&pts, false);
    }
    /// Words: in quotes, as a counted run of two-byte letters, or bare up to the next gap.
    fn string(&mut self) -> Option<String> {
        while self.d.get(self.i).is_some_and(|b| b.is_ascii_whitespace()) {
            self.i += 1;
        }
        match *self.d.get(self.i)? {
            q @ (b'\'' | b'"') => {
                self.i += 1;
                let mut v = vec![];
                loop {
                    match self.u8()? {
                        b'\\' => v.push(self.u8()?),
                        b if b == q => break,
                        b => v.push(b),
                    }
                }
                Some(String::from_utf8_lossy(&v).into_owned())
            }
            b'{' => {
                self.i += 1;
                let n = self.i32()?;
                if !(0..1 << 20).contains(&n) {
                    return None;
                }
                let l: Vec<u16> = (0..n).map(|_| self.u16()).collect::<Option<_>>()?;
                (self.u8()? == b'}').then(|| String::from_utf16_lossy(&l))
            }
            _ => {
                let s = self.i;
                while self.d.get(self.i).is_some_and(|b| !b.is_ascii_whitespace() && *b != b'(' && *b != b')') {
                    self.i += 1;
                }
                Some(String::from_utf8_lossy(&self.d[s..self.i]).into_owned())
            }
        }
    }
    fn word(&mut self, at: [f64; 2], s: String) {
        let out = self.clip.is_some_and(|c| at[0] < c[0] || at[0] > c[2] || at[1] < c[1] || at[1] > c[3]);
        if self.draws() && !out && !s.trim().is_empty() && self.high > 0.0 {
            self.out.words.push((at, self.high, self.turn, s));
        }
    }
    /// Passes over a group in brackets whose opening bracket was read; gives what stood in it.
    fn group(&mut self) -> Option<&[u8]> {
        let (start, mut deep) = (self.i, 1);
        while deep > 0 {
            match self.u8()? {
                b'(' => deep += 1,
                b')' => deep -= 1,
                q @ (b'\'' | b'"') => loop {
                    match self.u8()? {
                        b'\\' => self.i += 1,
                        b if b == q => break,
                        _ => {}
                    }
                },
                b'{' => {
                    // a counted run of two-byte letters, when it truly is one
                    let n = self.d.get(self.i..self.i + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(-1);
                    if (0..1 << 20).contains(&n) && self.d.get(self.i + 4 + 2 * n as usize) == Some(&b'}') {
                        self.i += 5 + 2 * n as usize;
                    }
                }
                _ => {}
            }
        }
        self.d.get(start..self.i - 1)
    }
    fn colour(&mut self, c: [u8; 4]) {
        self.white = c[0] >= 250 && c[1] >= 250 && c[2] >= 250;
    }
    /// One command. `None`: the stream ends here or cannot be followed further.
    fn step(&mut self) -> Option<bool> {
        let op = self.u8()?;
        let name = match op {
            b' ' | b'\t' | b'\r' | b'\n' | 0 => return Some(true),
            b'(' => {
                let s = self.i;
                while self.d.get(self.i).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') {
                    self.i += 1;
                }
                let name = String::from_utf8_lossy(&self.d[s..self.i]).into_owned();
                let inner = String::from_utf8_lossy(self.group()?).into_owned();
                let numbers = |t: &str| -> Vec<f64> { t.split(|c: char| c == ',' || c.is_whitespace()).filter_map(|x| x.parse().ok()).collect() };
                let after = |key: &str| -> Option<f64> { inner.split(key).nth(1).and_then(|t| numbers(t.split(')').next().unwrap_or("")).first().copied()) };
                match name.as_str() {
                    "EndOfDWF" => return Some(false),
                    "Color" | "Colour" => {
                        let n = numbers(&inner);
                        if n.len() >= 3 {
                            self.colour([n[0] as u8, n[1] as u8, n[2] as u8, 255]);
                        }
                    }
                    "ColorMap" => {
                        let n = numbers(&inner);
                        self.map = n.get(1..).unwrap_or(&[]).chunks_exact(4).map(|c| [c[0] as u8, c[1] as u8, c[2] as u8, c[3] as u8]).collect();
                    }
                    "Viewport" => {
                        // (one outline of four corners that is an upright box cuts what is drawn after it)
                        let n = inner.split("(Contour").nth(1).map(|t| numbers(t.split(')').next().unwrap_or(""))).unwrap_or_default();
                        self.clip = None;
                        if n.len() == 10 && n[0] == 1.0 && n[1] == 4.0 {
                            let (xs, ys): (Vec<f64>, Vec<f64>) = n[2..].chunks_exact(2).map(|c| (c[0], c[1])).unzip();
                            let b = [xs.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MAX, f64::min), xs.iter().cloned().fold(f64::MIN, f64::max), ys.iter().cloned().fold(f64::MIN, f64::max)];
                            if xs.iter().all(|x| *x == b[0] || *x == b[2]) && ys.iter().all(|y| *y == b[1] || *y == b[3]) && b[2] > b[0] && b[3] > b[1] {
                                self.clip = Some(b);
                            }
                        }
                    }
                    "Font" => {
                        if let Some(h) = after("(Height") {
                            self.high = h;
                        }
                        if let Some(r) = after("(Rotation") {
                            self.turn = r / 65536.0 * std::f64::consts::TAU;
                        }
                    }
                    _ => {}
                }
                format!("({name})")
            }
            b'{' => {
                let size = self.i32()?;
                let from = self.i;
                let kind = self.u16()?;
                if kind == 0x0010 || kind == 0x0011 {
                    // (what follows is squeezed; the caller unfolds it where it can)
                    self.i = from - 5;
                    return None;
                }
                if size < 3 || from + size as usize > self.d.len() {
                    return None;
                }
                if kind == 0x0001 {
                    let n = match self.u8()? {
                        0 => 256,
                        n => n as usize,
                    };
                    self.map = self.d.get(self.i..self.i + 4 * n)?.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
                }
                if (0x0002..=0x000D).contains(&kind) {
                    // a picture: its size in dots, then two corners, which move the place on
                    self.u16()?;
                    self.u16()?;
                    self.pt32()?;
                    self.pt32()?;
                }
                self.i = from + size as usize;
                if (0x0002..=0x000D).contains(&kind) { "picture".into() } else { format!("{{{kind:04x}}}") }
            }
            0x03 => {
                let c = self.d.get(self.i..self.i + 4)?;
                let c = [c[0], c[1], c[2], c[3]];
                self.i += 4;
                self.colour(c);
                "colour".into()
            }
            b'c' => {
                let k = self.u8()? as usize;
                let c = self.map.get(k).copied().unwrap_or([0, 0, 0, 255]);
                self.colour(c);
                "colour by number".into()
            }
            0x17 => {
                self.i32()?;
                "line weight".into()
            }
            0x06 => {
                let mask = self.u16()?;
                if mask & 1 != 0 {
                    self.string()?;
                }
                for bit in [2, 4, 8, 0x10] {
                    if mask & bit != 0 {
                        self.u8()?;
                    }
                }
                if mask & 0x20 != 0 {
                    self.high = self.i32()? as f64;
                }
                if mask & 0x40 != 0 {
                    self.turn = self.u16()? as f64 / 65536.0 * std::f64::consts::TAU;
                }
                for bit in [0x80, 0x100, 0x200] {
                    if mask & bit != 0 {
                        self.u16()?;
                    }
                }
                if mask & 0x400 != 0 {
                    self.i32()?;
                }
                "font".into()
            }
            b'F' => {
                self.fill = true;
                "fill on".into()
            }
            b'f' => {
                self.fill = false;
                "fill off".into()
            }
            b'V' => {
                self.seen = true;
                "shown".into()
            }
            b'v' => {
                self.seen = false;
                "hidden".into()
            }
            b'l' => {
                let (a, b) = (self.pt32()?, self.pt32()?);
                self.path(&[a, b], false);
                "line".into()
            }
            0x0C => {
                let (a, b) = (self.pt16()?, self.pt16()?);
                self.path(&[a, b], false);
                "line (short)".into()
            }
            b'p' | 0x10 => {
                let pts = self.points(op == b'p')?;
                let fill = self.fill;
                self.path(&pts, fill);
                if fill { "outline" } else { "polyline" }.into()
            }
            b't' | 0x14 | b'm' | 0x8D => {
                // (filled triangles and point marks: passed over, but the place moves on)
                self.points(op == b't' || op == b'm')?;
                if op == b't' || op == 0x14 { "triangles" } else { "marks" }.into()
            }
            b'g' | 0x07 | b'q' | 0x11 => {
                let n = self.count()?;
                for _ in 0..n.min(POINTS_MOST) {
                    if op == b'g' || op == b'q' {
                        self.pt32()?;
                    } else {
                        self.pt16()?;
                    }
                    self.i32()?;
                }
                "shaded".into()
            }
            b'r' => {
                let c = self.pt32()?;
                let r = self.i32()? as f64;
                self.curve(c, r, r, 0, 0, 0);
                "circle".into()
            }
            0x12 => {
                let c = self.pt16()?;
                let r = self.u16()? as f64;
                self.curve(c, r, r, 0, 0, 0);
                "circle (short)".into()
            }
            0x92 => {
                let c = self.pt32()?;
                let r = self.i32()? as f64;
                let (a, b) = (self.u16()?, self.u16()?);
                self.curve(c, r, r, a, b, 0);
                "arc".into()
            }
            b'e' => {
                let c = self.pt32()?;
                let (major, minor) = (self.i32()? as f64, self.i32()? as f64);
                let (a, b, tilt) = (self.u16()?, self.u16()?, self.u16()?);
                self.curve(c, major, minor, a, b, tilt);
                "ellipse".into()
            }
            b'x' => {
                let at = self.pt32()?;
                let s = self.string()?;
                self.word(at, s);
                "words".into()
            }
            0x18 => {
                let at = self.pt32()?;
                let s = self.string()?;
                // lines over and under the words (how many, then where), the box around them
                // (none, or four corners), and a run kept for later use
                for _ in 0..2 {
                    let n = self.count_or_none()?;
                    self.i += 2 * n;
                }
                if self.u8()? != 0 {
                    let back = self.at;
                    for _ in 0..4 {
                        self.pt32()?;
                    }
                    self.at = back;
                }
                let n = self.count_or_none()?;
                self.i += 2 * n;
                self.word(at, s);
                "words (with more)".into()
            }
            b'k' | 0x0B => {
                // several outlines of one filled area: how many, how many corners each, the corners
                let n = self.count()?;
                let sizes: Vec<usize> = (0..n.min(POINTS_MOST)).map(|_| self.count()).collect::<Option<_>>()?;
                for s in sizes {
                    if s > POINTS_MOST || self.d.len() - self.i < s * 4 {
                        return None;
                    }
                    let pts: Vec<[f64; 2]> = (0..s).map(|_| if op == b'k' { self.pt32() } else { self.pt16() }).collect::<Option<_>>()?;
                    self.path(&pts, true);
                }
                "outlines of an area".into()
            }
            b'o' | b'O' => {
                let (x, y) = (self.i32()?, self.i32()?);
                self.at = (x as i64, y as i64);
                "start point".into()
            }
            0x0E => "next thing".into(),
            b'n' => {
                self.i16()?;
                "thing".into()
            }
            0xAE | b'N' => {
                self.i32()?;
                "thing".into()
            }
            0xAC | 0xCC | 0x87 => {
                self.count()?;
                "layer or pattern".into()
            }
            0xD3 | b's' => {
                self.i32()?;
                "size".into()
            }
            b'L' | b'P' | b'R' | b'C' | b'S' | b'G' | b'T' | b'M' | b'E' | b'B' => {
                // the same commands written as text: numbers up to the end of the line
                let s = self.i;
                while self.d.get(self.i).is_some_and(|b| b.is_ascii_digit() || matches!(*b, b' ' | b',' | b'-' | b'.' | b'\t')) {
                    self.i += 1;
                }
                let n: Vec<f64> = String::from_utf8_lossy(&self.d[s..self.i]).split(|c: char| c == ',' || c.is_whitespace()).filter_map(|x| x.parse().ok()).collect();
                let mut pts = vec![];
                let from = if matches!(op, b'P' | b'T' | b'M') { 1 } else { 0 };
                if matches!(op, b'L' | b'P' | b'R' | b'T' | b'M' | b'E') {
                    for c in n.get(from..).unwrap_or(&[]).chunks_exact(2) {
                        if op == b'R' && !pts.is_empty() {
                            break;
                        }
                        self.at = (self.at.0 + c[0] as i64, self.at.1 + c[1] as i64);
                        pts.push([self.at.0 as f64, self.at.1 as f64]);
                    }
                }
                match op {
                    b'L' => self.path(&pts, false),
                    b'P' => {
                        let fill = self.fill;
                        self.path(&pts, fill)
                    }
                    b'R' if !pts.is_empty() && n.len() >= 3 => self.curve(pts[0], n[2], n[2], 0, 0, 0),
                    b'C' => {
                        let c = self.map.get(n.first().copied().unwrap_or(0.0) as usize).copied().unwrap_or([0, 0, 0, 255]);
                        self.colour(c);
                    }
                    _ => {}
                }
                format!("{} as text", op as char)
            }
            _ => {
                self.i -= 1;
                self.out.stopped = Some((self.i, format!("command {op:#04x}")));
                return None;
            }
        };
        #[cfg(test)]
        if std::env::var("BIMCRAFT_STUDY_DWF_TRACE").is_ok() && self.out.tally.values().sum::<usize>() < std::env::var("BIMCRAFT_STUDY_DWF_TRACE").ok().and_then(|v| v.parse().ok()).unwrap_or(400) {
            println!("      {:>7} {name}: at {:?}", self.i, self.at);
        }
        *self.out.tally.entry(name).or_default() += 1;
        Some(true)
    }
    /// A count kept in two bytes.
    fn count_or_none(&mut self) -> Option<usize> {
        let n = self.u16()? as usize;
        (self.d.len() - self.i >= 2 * n).then_some(n)
    }
}

/// Reads one drawing stream.
pub fn stream(d: &[u8]) -> Drawing {
    let start = if d.starts_with(b"(DWF V") || d.starts_with(b"(W2D V") { 12 } else { 0 };
    run(Reader { d, i: start, at: (0, 0), fill: false, seen: true, white: false, high: 0.0, turn: 0.0, map: vec![], clip: None, out: Drawing::default() }, 0)
}
fn run(mut r: Reader, deep: usize) -> Drawing {
    while r.step() == Some(true) {}
    let d = r.d;
    let rest = d.get(r.i..).unwrap_or(&[]);
    // a squeezed rest (the usual squeezing): unfold it and go on with what it holds
    if deep < 8 && rest.len() > 8 && rest[0] == b'{' && rest[5] == 0x11 && rest[6] == 0 {
        let mut v = vec![];
        let _ = flate2::read::ZlibDecoder::new(&rest[7..]).take(600_000_000).read_to_end(&mut v);
        if v.is_empty() {
            let _ = flate2::read::DeflateDecoder::new(&rest[7..]).take(600_000_000).read_to_end(&mut v);
        }
        if !v.is_empty() {
            *r.out.tally.entry("squeezed part".into()).or_default() += 1;
            return run(Reader { d: &v, i: 0, at: r.at, fill: r.fill, seen: r.seen, white: r.white, high: r.high, turn: r.turn, map: r.map, clip: r.clip, out: r.out }, deep + 1);
        }
    }
    if rest.len() > 8 && rest[0] == b'{' && rest[5] == 0x10 && rest[6] == 0 {
        r.out.stopped = Some((r.i, "a part squeezed in an old way".into()));
    } else if r.out.stopped.is_none() && rest.iter().any(|b| !b.is_ascii_whitespace()) {
        r.out.stopped = Some((r.i, "a cut-off command".into()));
    }
    r.out
}

/// A page of the file: its name, and whether it is a flat drawing.
pub struct Page {
    pub name: String,
    pub flat: bool,
    list: String,
}

fn parts_of(b: &[u8]) -> Option<std::collections::HashMap<String, Vec<u8>>> {
    let at = b.windows(4).take(64).position(|w| w == b"PK\x03\x04")?;
    crate::dwf::unpack(&b[at..]).filter(|p| p.contains_key("manifest.xml")).or_else(|| crate::dwf::unpack(b))
}
fn pages_of(parts: &std::collections::HashMap<String, Vec<u8>>) -> Vec<Page> {
    let key = |s: &str| s.replace('\\', "/").trim_start_matches('/').to_lowercase();
    let m = xml(&String::from_utf8_lossy(parts.get("manifest.xml").map(|v| v.as_slice()).unwrap_or(&[])));
    let mut l = vec![];
    m.all("Section", &mut l);
    let mut out = vec![];
    for s in l {
        let kind = s.attr("type");
        if kind.ends_with("Global") {
            continue;
        }
        let mut res = vec![];
        s.all("Resource", &mut res);
        let list = res.iter().find(|r| r.attr("role") == "descriptor").map(|r| key(r.attr("href"))).unwrap_or_default();
        let flat = res.iter().any(|r| r.attr("mime").ends_with("w2d") || r.attr("role") == "2d streaming graphics");
        let name = if s.attr("title").is_empty() { s.attr("name") } else { s.attr("title") };
        out.push(Page { name: letters(name), flat, list });
    }
    out
}

/// Letters written as their numbers ("&#x30EB;") become letters again.
fn letters(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("&#") {
        out += &rest[..i];
        let end = rest[i..].find(';').map(|e| i + e);
        let code = end.and_then(|e| {
            let t = &rest[i + 2..e];
            match t.strip_prefix('x').or_else(|| t.strip_prefix('X')) {
                Some(h) => u32::from_str_radix(h, 16).ok(),
                None => t.parse().ok(),
            }
        });
        match (end, code.and_then(char::from_u32)) {
            (Some(e), Some(c)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out += "&#";
                rest = &rest[i + 2..];
            }
        }
    }
    out + rest
}

/// The lines and words of one page, in feet on the paper; also how many pages there are.
pub fn read(b: &[u8], page: usize) -> Result<(Vec<(P2, P2)>, Vec<Words>, usize), String> {
    let key = |s: &str| s.replace('\\', "/").trim_start_matches('/').to_lowercase();
    let (mut lines, mut words) = (vec![], vec![]);
    let mut stopped = None;
    let count;
    let mut take = |d: &Drawing, m: [f64; 6], unit: f64| {
        let on = |p: [f64; 2]| p2((p[0] * m[0] + p[1] * m[2] + m[4]) * unit, (p[0] * m[1] + p[1] * m[3] + m[5]) * unit);
        let k = (m[0] * m[3] - m[1] * m[2]).abs().sqrt() * unit;
        lines.extend(d.lines.iter().map(|(a, b)| (on(*a), on(*b))));
        for (at, h, turn, s) in &d.words {
            // (words are kept by the top of their first letter)
            let up = p2(-turn.sin(), turn.cos()) * (h * k * 0.93);
            words.push((on(*at) + up, h * k, *turn, s.clone()));
        }
    };
    if let Some(parts) = parts_of(b) {
        let pages = pages_of(&parts);
        count = pages.len();
        let p = pages.get(page).ok_or("That page is not in the file.")?;
        if !p.flat {
            return Err(format!("Page {} (\"{}\") is a 3D model, which BIMCraft cannot read from a DWF file. Bring the model in as IFC, DWG or DGN instead.", page + 1, p.name));
        }
        let t = xml(&String::from_utf8_lossy(parts.get(&p.list).ok_or("That page is missing in the file.")?));
        let mut paper = vec![];
        t.all("Paper", &mut paper);
        let unit = match paper.first().map(|p| p.attr("units")) {
            Some("in") => 1.0 / 12.0,
            _ => 1.0 / 304.8,
        };
        let mut res = vec![];
        t.all("GraphicResource", &mut res);
        for r in res.iter().filter(|r| r.attr("mime").ends_with("w2d") || r.attr("role") == "2d streaming graphics") {
            let Some(d) = parts.get(&key(r.attr("href"))) else { continue };
            let n: Vec<f64> = r.attr("transform").split_whitespace().filter_map(|x| x.parse().ok()).collect();
            let m = if n.len() == 16 { [n[0], n[1], n[4], n[5], n[12], n[13]] } else { [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] };
            let d = stream(d);
            take(&d, m, unit);
            stopped = stopped.or(d.stopped);
        }
    } else {
        // one stream by itself: nothing says how large it prints, so it is laid on a sheet 420 mm wide
        count = 1;
        if page != 0 {
            return Err("That page is not in the file.".into());
        }
        let d = stream(b);
        let all = d.lines.iter().flat_map(|l| [l.0, l.1]).chain(d.words.iter().map(|w| w.0));
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in all {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let wide = (hi[0] - lo[0]).max(hi[1] - lo[1]);
        if wide > 0.0 {
            let k = 420.0 / wide;
            take(&d, [k, 0.0, 0.0, k, -lo[0] * k, -lo[1] * k], 1.0 / 304.8);
        }
        stopped = d.stopped;
    }
    lines.retain(|(a, b): &(P2, P2)| a.dist(*b) > 1e-5 && a.x.is_finite() && b.x.is_finite());
    let mut seen = std::collections::HashSet::new();
    lines.retain(|(a, b)| {
        let q = |p: &P2| ((p.x * 1e5).round() as i64, (p.y * 1e5).round() as i64);
        let (x, y) = (q(a), q(b));
        seen.insert(if x < y { (x, y) } else { (y, x) })
    });
    if lines.is_empty() && words.is_empty() {
        if let Some((_, why)) = stopped {
            return Err(format!("This older DWF could not be read: it holds {why} that BIMCraft does not know. Save it as DWFx or PDF first."));
        }
    }
    Ok((lines, words, count))
}

/// A small file of this kind, made by hand for the tests: one flat page of 420 x 297 mm and
/// one 3D page. A unit of the drawing is a thousandth of a millimetre.
#[cfg(test)]
pub fn sample() -> Vec<u8> {
    let mut w: Vec<u8> = b"(W2D V06.01)(NamedView 0,0 420000,297000 'Plan')(Viewport 'all' (Contour 1 4 0,297000 0,0 420000,0 420000,297000))".to_vec();
    let pt = |w: &mut Vec<u8>, x: i32, y: i32| {
        w.extend(x.to_le_bytes());
        w.extend(y.to_le_bytes());
    };
    // black; a line from 10,10 to 110,10 mm
    w.extend([0x03, 0, 0, 0, 255, b'l']);
    pt(&mut w, 10_000, 10_000);
    pt(&mut w, 100_000, 0);
    // an open run of three points going up and left, then a filled white box that hides nothing here
    w.extend([b'p', 3]);
    pt(&mut w, 0, 0);
    pt(&mut w, 0, 50_000);
    pt(&mut w, -100_000, 0);
    w.extend([0x03, 255, 255, 255, 255, b'F', b'p', 4]);
    for (x, y) in [(1000, 1000), (5000, 0), (0, 5000), (-5000, 0)] {
        pt(&mut w, x, y);
    }
    w.extend([b'f', 0x03, 0, 0, 0, 255]);
    // a picture, whose corners move the place on; then a short line told from its far corner
    let mut pic = vec![];
    pic.extend(0x000Cu16.to_le_bytes());
    pic.extend([2, 0, 2, 0]);
    pt(&mut pic, 189_000, 134_000);
    pt(&mut pic, 10_000, 10_000);
    pic.extend([0u8; 12]);
    pic.push(b'}');
    w.push(b'{');
    w.extend((pic.len() as u32).to_le_bytes());
    w.extend(pic);
    w.extend([0x0C]);
    for v in [0i16, 0, 1000, 2000] {
        w.extend(v.to_le_bytes());
    }
    // a quarter circle of 20 mm around 300,100; a full circle of 5 mm around 300,200
    w.push(0x92);
    pt(&mut w, 300_000 - 211_000, 100_000 - 212_000);
    w.extend(20_000i32.to_le_bytes());
    w.extend([0, 0, 0, 0x40]);
    w.push(b'r');
    pt(&mut w, 0, 100_000);
    w.extend(5_000i32.to_le_bytes());
    // two outlines of one area
    w.extend([b'F', b'k', 2, 3, 3]);
    for (x, y) in [(-200_000, -100_000), (10_000, 0), (0, 10_000), (20_000, 0), (10_000, 0), (0, 10_000)] {
        pt(&mut w, x, y);
    }
    w.push(b'f');
    // letters 5 mm high, turned a quarter; words in quotes, then as two-byte letters
    w.extend([0x06, 0x60, 0]);
    w.extend(5_000i32.to_le_bytes());
    w.extend(0x4000u16.to_le_bytes());
    w.push(b'x');
    pt(&mut w, 0, 100_000);
    w.extend(b"'Hall \\'A\\''");
    w.extend(b"{\x04\x00\x00\x00s\x01\x00}");
    w.push(b'x');
    pt(&mut w, 10_000, 0);
    w.push(b'{');
    w.extend(2i32.to_le_bytes());
    for c in "部屋".encode_utf16() {
        w.extend(c.to_le_bytes());
    }
    w.push(b'}');
    // off the page: cut away
    w.push(b'l');
    pt(&mut w, 500_000, 0);
    pt(&mut w, 10_000, 0);
    w.extend(b"(EndOfDWF)\r\n");
    let manifest = "<dwf:Manifest xmlns:dwf=\"DWF-Manifest:6.0\" version=\"6.0\"><dwf:Sections>\
        <dwf:Section type=\"com.autodesk.dwf.ePlotGlobal\" name=\"com.autodesk.dwf.ePlotGlobal\"><dwf:Toc><dwf:Resource role=\"descriptor\" mime=\"text/xml\" href=\"com.autodesk.dwf.ePlotGlobal\\descriptor.xml\"/></dwf:Toc></dwf:Section>\
        <dwf:Section type=\"com.autodesk.dwf.ePlot\" name=\"p1\" title=\"Plan &#x90E8;\"><dwf:Toc><dwf:Resource role=\"2d streaming graphics\" mime=\"application/x-w2d\" href=\"p1\\a.w2d\"/><dwf:Resource role=\"descriptor\" mime=\"text/xml\" href=\"p1\\descriptor.xml\"/></dwf:Toc></dwf:Section>\
        <dwf:Section type=\"com.autodesk.dwf.eModel\" name=\"m1\" title=\"Model\"><dwf:Toc><dwf:Resource role=\"3d streaming graphics\" mime=\"model/vnd.dwf+w3d\" href=\"m1\\a.w3d\"/><dwf:Resource role=\"descriptor\" mime=\"text/xml\" href=\"m1\\descriptor.xml\"/></dwf:Toc></dwf:Section>\
        </dwf:Sections></dwf:Manifest>";
    let page = "<ePlot:Page xmlns:ePlot=\"DWF-ePlot:1.2\" name=\"Plan\"><ePlot:Paper units=\"mm\" width=\"420\" height=\"297\"/><ePlot:Resources>\
        <ePlot:GraphicResource role=\"2d streaming graphics\" mime=\"application/x-w2d\" href=\"p1\\a.w2d\" transform=\"0.001 0 0 0 0 0.001 0 0 0 0 1 0 0 0 0 1\"/></ePlot:Resources></ePlot:Page>";
    let mut out = b"(DWF V06.00)".to_vec();
    out.extend(crate::dwf::pack(&[
        ("manifest.xml".to_string(), manifest.as_bytes().to_vec()),
        ("p1\\descriptor.xml".to_string(), page.as_bytes().to_vec()),
        ("p1\\a.w2d".to_string(), w),
        ("m1\\descriptor.xml".to_string(), b"<eModel:Space/>".to_vec()),
        ("m1\\a.w3d".to_string(), vec![1, 2, 3]),
    ]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_older_dwf_is_read() {
        let b = sample();
        let (lines, words, pages) = read(&b, 0).unwrap();
        assert_eq!(pages, 2);
        let mm = |p: P2| ((p.x * 304.8).round() as i64, (p.y * 304.8).round() as i64);
        let has = |a: (i64, i64), b: (i64, i64)| lines.iter().any(|l| (mm(l.0), mm(l.1)) == (a, b) || (mm(l.0), mm(l.1)) == (b, a));
        // the line, and the run that goes on from where the line ended
        assert!(has((10, 10), (110, 10)) && has((110, 10), (110, 60)) && has((110, 60), (10, 60)), "{:?}", lines.iter().map(|l| (mm(l.0), mm(l.1))).collect::<Vec<_>>());
        // nothing of the white box; the short line starts at the picture's far corner
        assert!(!lines.iter().any(|l| mm(l.0) == (11, 61) || mm(l.1) == (11, 61)));
        assert!(has((210, 210), (211, 212)));
        // the quarter circle runs from 320,100 to 300,120; the full one passes 305,200 and 295,200
        let near = |x: f64, y: f64| lines.iter().any(|l| (l.0.x * 304.8 - x).abs() < 0.01 && (l.0.y * 304.8 - y).abs() < 0.01);
        assert!(near(320.0, 100.0) && near(305.0, 200.0) && near(295.0, 200.0) && !near(300.0, 80.0));
        assert!(lines.iter().all(|l| (l.0.dist(p2(300.0 / 304.8, 100.0 / 304.8)) * 304.8 - 20.0).abs() > 0.5 || l.0.x * 304.8 >= 299.9 && l.0.y * 304.8 >= 99.9));
        // both outlines of the area, each closed
        assert!(has((100, 100), (110, 100)) && has((110, 110), (100, 100)) && has((130, 110), (140, 110)) && has((140, 120), (130, 110)));
        // the words: 5 mm high, turned a quarter, the second in other letters
        assert_eq!(words.len(), 2);
        assert_eq!((words[0].3.as_str(), words[1].3.as_str()), ("Hall 'A'", "部屋"));
        assert!((words[0].1 * 304.8 - 5.0).abs() < 1e-6 && (words[0].2 - std::f64::consts::FRAC_PI_2).abs() < 1e-6);
        // (kept by the top of the first letter: to the left of its foot when turned a quarter)
        assert!((words[0].0.x * 304.8 - (140.0 - 4.65)).abs() < 0.01 && (words[0].0.y * 304.8 - 220.0).abs() < 0.01, "{:?}", words[0].0);
        // what lies off the page is cut away
        assert!(lines.iter().all(|l| l.0.x * 304.8 <= 420.001 && l.1.x * 304.8 <= 420.001));
        // the 3D page says what it is
        let e = read(&b, 1).unwrap_err();
        assert!(e.contains("3D model") && e.contains("Model"), "{e}");
        assert!(read(&b, 2).is_err());
        assert_eq!(pages_of(&parts_of(&b).unwrap())[0].name, "Plan 部");
        // a stream by itself, and one that breaks off: no crash, and what was read stays
        let d = stream(b"(DWF V00.55)\x03\x00\x00\x00\xffl\x00\x00\x00\x00\x00\x00\x00\x00\x10\x27\x00\x00\x00\x00\x00\x00\xfe");
        assert_eq!(d.lines.len(), 1);
        assert!(d.stopped.is_some());
        for cut in [13, 40, 200, b.len() / 2, b.len() - 30] {
            let _ = read(&b[..cut], 0);
        }
        let w = &parts_of(&b).unwrap()["p1/a.w2d"];
        for cut in (12..w.len()).step_by(7) {
            let _ = stream(&w[..cut]);
        }
    }

    /// Lists what the drawing streams of real files hold (BIMCRAFT_STUDY_DWF = a file).
    #[test]
    fn study_old_dwf() {
        let Ok(file) = std::env::var("BIMCRAFT_STUDY_DWF") else { return };
        let b = std::fs::read(&file).unwrap();
        let Some(parts) = parts_of(&b) else {
            let d = stream(&b);
            println!("one stream: {} lines, {} words, stopped {:?}\n{:?}", d.lines.len(), d.words.len(), d.stopped, d.tally);
            return;
        };
        let pages = pages_of(&parts);
        println!("{} pages: {:?}", pages.len(), pages.iter().map(|p| (&p.name, p.flat)).collect::<Vec<_>>());
        let mut names: Vec<&String> = parts.keys().filter(|k| k.ends_with(".w2d")).collect();
        names.sort();
        for n in names {
            let d = stream(&parts[n]);
            println!("STREAM {} ({} bytes): {} lines, {} words, stopped {:?}", &n[n.len().saturating_sub(18)..], parts[n].len(), d.lines.len(), d.words.len(), d.stopped);
            println!("   {:?}", d.tally);
            if let Some((at, _)) = d.stopped {
                let s = &parts[n][at.saturating_sub(24)..(at + 40).min(parts[n].len())];
                println!("   around: {}", s.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "));
            }
            println!("   words such as {:?}", d.words.iter().take(6).map(|w| (&w.3, w.1, w.2)).collect::<Vec<_>>());
        }
        for k in 0..pages.len() {
            match read(&b, k) {
                Ok((l, w, _)) => {
                    let mut turns: std::collections::BTreeMap<i64, (usize, String)> = Default::default();
                    for x in &w {
                        let e = turns.entry((x.2.to_degrees() * 10.0).round() as i64).or_default();
                        e.0 += 1;
                        e.1 = x.3.clone();
                    }
                    println!("   turns of words (tenths of a degree, how many, one of them): {turns:?}");
                    let (mut lo, mut hi) = (p2(f64::MAX, f64::MAX), p2(f64::MIN, f64::MIN));
                    for p in l.iter().flat_map(|l| [l.0, l.1]) {
                        lo = p2(lo.x.min(p.x), lo.y.min(p.y));
                        hi = p2(hi.x.max(p.x), hi.y.max(p.y));
                    }
                    println!("PAGE {} {:?}: {} lines, {} words, from {:.1},{:.1} to {:.1},{:.1} mm", k + 1, pages[k].name, l.len(), w.len(), lo.x * 304.8, lo.y * 304.8, hi.x * 304.8, hi.y * 304.8)
                }
                Err(e) => println!("PAGE {} {:?}: {e}", k + 1, pages[k].name),
            }
        }
    }
}
