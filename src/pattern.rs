//! Fill patterns of materials: lines on the surfaces of things and where they are cut. They
//! come with a file, or from the tables Fill Patterns and Material Assets of a project.
use crate::geom::*;
use crate::model::*;
use crate::render::{Face, Prim, Shape};
use crate::units::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::FRAC_PI_2;

type V3 = [f64; 3];
/// Lines closer together on paper than this (mm) would run into one grey and are not drawn.
const CLOSEST: f64 = 0.35;
/// The most lines of one surface, and of one drawing.
const ONE: usize = 12_000;
pub const ALL: usize = 250_000;

/// How a pattern line is told from others on its way to the screen: its fill is clear and says
/// how close the lines of its pattern come on paper, in tenths of a mm.
pub fn mark(apart: f64) -> Option<[u8; 4]> {
    Some([(apart * 10.0).clamp(1.0, 255.0) as u8, 1, 0, 0])
}
/// True for a pattern line whose neighbours would be less than three pixels away.
pub fn too_fine(p: &Prim, px_per_mm: f64) -> bool {
    matches!((&p.shape, p.fill), (Shape::Line(..), Some([a, 1, 0, 0])) if a < 255 && a as f64 * 0.1 * px_per_mm < 3.0)
}

/// One set of parallel lines: the way they run, a point of the first, where the next one
/// begins (along and across), and the dashes (positive: drawn, negative: left out).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub way: f64,
    pub at: [f64; 2],
    pub step: [f64; 2],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dashes: Vec<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    /// as large as the real thing (bricks), not as large as drawn on paper
    pub real: bool,
    /// none: the whole surface is filled
    pub rows: Vec<Row>,
}
/// Which patterns a material has, by name, and their colours.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatLook {
    pub surface: String,
    pub ink: [u8; 3],
    pub cut: String,
    pub cut_ink: [u8; 3],
}
/// The picture a material shows on its surfaces in the realistic style: the picture file as
/// the material names it (a name inside the folders where material pictures are kept, never a
/// whole path), and the real width and height one picture covers, in feet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatPic {
    pub file: String,
    pub w: f64,
    pub h: f64,
    /// a picture the project keeps itself (one a SketchUp model brought), as the bytes of a
    /// picture file written out as letters (base 64); then `file` is only its name
    #[serde(skip_serializing_if = "String::is_empty")]
    pub inline: String,
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// Bytes written out as letters, six bits to a letter (base 64).
pub fn to_letters(b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { LETTERS[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}
/// The bytes such letters stand for (none when they are not such letters).
pub fn from_letters(t: &str) -> Option<Vec<u8>> {
    let val = |c: u8| LETTERS.iter().position(|x| *x == c).map(|v| v as u32);
    let t = t.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(t.len() * 3 / 4);
    for c in t.chunks(4) {
        if c.len() == 1 {
            return None;
        }
        let mut n = 0;
        for (i, x) in c.iter().enumerate() {
            n |= val(*x)? << (18 - 6 * i);
        }
        out.extend_from_slice(&n.to_be_bytes()[1..c.len()]);
    }
    Some(out)
}

/// The number a material picture goes by among the pictures a window keeps ready.
pub fn pic_key(file: &str) -> Id {
    (1u64 << 63) | file.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// The folders material pictures are looked for in: the one named by BIMCRAFT_MATERIAL_PICTURES,
/// then those the original program installs its material pictures into.
pub fn picture_folders() -> Vec<std::path::PathBuf> {
    let mut roots: Vec<std::path::PathBuf> = std::env::var_os("BIMCRAFT_MATERIAL_PICTURES").map(std::path::PathBuf::from).into_iter().collect();
    for var in ["CommonProgramW6432", "CommonProgramFiles", "CommonProgramFiles(x86)"] {
        if let Some(r) = std::env::var_os(var) {
            let p = std::path::PathBuf::from(r).join("Autodesk Shared").join("Materials").join("Textures");
            if !roots.contains(&p) {
                roots.push(p);
            }
        }
    }
    roots
}

/// Where a material's picture is on this computer, if it is: in one of the picture folders,
/// or in its parts for small, medium and large pictures. A name that is a whole path or
/// climbs out of the folder is never followed: a project file must not make BIMCraft open
/// files anywhere else.
pub fn picture_file(name: &str) -> Option<std::path::PathBuf> {
    let name = name.replace('\\', "/");
    let rel = std::path::Path::new(&name);
    if name.is_empty() || name.starts_with('/') || name.contains(':') || rel.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
        return None;
    }
    picture_folders().into_iter().flat_map(|root| ["1", "2", "3", ""].map(|size| root.join(size).join(rel))).find(|f| f.is_file())
}

impl Doc {
    /// The file of the material picture that goes by this number.
    pub fn mat_pic_file(&self, key: Id) -> Option<std::path::PathBuf> {
        self.mat_pics.values().find(|p| pic_key(&p.file) == key).and_then(|p| picture_file(&p.file))
    }
    /// The material picture that goes by this number: the one the project keeps, else its file.
    pub fn mat_pic_image(&self, key: Id) -> Option<image::DynamicImage> {
        let p = self.mat_pics.values().find(|p| pic_key(&p.file) == key)?;
        if !p.inline.is_empty() {
            return from_letters(&p.inline).and_then(|b| image::load_from_memory(&b).ok());
        }
        picture_file(&p.file).and_then(|f| image::open(f).ok())
    }
}

/// A short number for a material's name, kept with the faces made of it (0: none).
pub fn key(name: &str) -> u32 {
    if name.is_empty() {
        return 0;
    }
    name.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)).max(1)
}

impl Pattern {
    /// The lines inside an outline. `k`: how many times larger than on paper the drawing is.
    pub fn lines(&self, poly: &[P2], k: f64, most: usize) -> Vec<(P2, P2)> {
        let k = if self.real { 1.0 } else { k };
        let mut out = vec![];
        let n = poly.len();
        if n < 3 {
            return out;
        }
        for row in &self.rows {
            let step = p2(row.step[0] * k, row.step[1] * k);
            if step.y.abs() < 1e-6 {
                continue;
            }
            let from = p2(row.at[0] * k, row.at[1] * k);
            let r: Vec<P2> = poly.iter().map(|p| (*p - from).rot(-row.way)).collect();
            let (lo, hi) = r.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
            let (a, b) = ((lo / step.y).min(hi / step.y).ceil() as i64, (lo / step.y).max(hi / step.y).floor() as i64);
            if b - a > most as i64 {
                continue;
            }
            let all: f64 = row.dashes.iter().map(|d| d.abs() * k).sum();
            for i in a..=b {
                let y = i as f64 * step.y + 1e-7;
                let mut xs: Vec<f64> = (0..n).filter_map(|j| {
                    let (p, q) = (r[j], r[(j + 1) % n]);
                    ((p.y > y) != (q.y > y)).then(|| p.x + (y - p.y) / (q.y - p.y) * (q.x - p.x))
                }).collect();
                xs.sort_by(f64::total_cmp);
                for s in xs.chunks_exact(2) {
                    let mut put = |x0: f64, x1: f64| {
                        if x1 - x0 > 1e-6 && out.len() < most {
                            out.push((p2(x0, y).rot(row.way) + from, p2(x1, y).rot(row.way) + from));
                        }
                    };
                    if row.dashes.len() < 2 || all < 1e-6 || (s[1] - s[0]) / all > most as f64 {
                        put(s[0], s[1]);
                        continue;
                    }
                    let start = i as f64 * step.x;
                    let mut x = start + ((s[0] - start) / all).floor() * all;
                    while x < s[1] {
                        for d in &row.dashes {
                            let l = d.abs() * k;
                            if *d >= 0.0 {
                                // (a dot is a very short line)
                                put(x.max(s[0]), (x + l.max(0.02 * all)).min(s[1]));
                            }
                            x += l;
                        }
                    }
                }
            }
        }
        out
    }
    /// How close its lines come on paper, in mm. `scale`: real size over drawn size.
    fn closest(&self, scale: f64) -> f64 {
        let k = if self.real { scale.max(1.0) } else { 1.0 };
        self.rows.iter().map(|r| r.step[1].abs() / MM / k).fold(f64::MAX, f64::min)
    }
}

/// The patterns of a project that show in one drawing.
pub struct Looks<'a> {
    doc: &'a Doc,
    scale: f64,
    surface: HashMap<u32, Option<(Pattern, [u8; 3])>>,
    by_key: HashMap<u32, String>,
    main: HashMap<(Kind, String), String>,
    pub left: usize,
}
impl<'a> Looks<'a> {
    pub fn new(doc: &'a Doc, scale: f64) -> Looks<'a> {
        let mut by_key: HashMap<u32, String> = doc.mat_looks.keys().map(|n| (key(n), n.clone())).collect();
        by_key.extend(doc.table("Material Assets").iter().filter_map(|r| r.first()).map(|n| (key(n), n.clone())));
        by_key.extend(doc.mat_pics.keys().map(|n| (key(n), n.clone())));
        Looks { doc, scale: scale.max(1.0), surface: HashMap::new(), by_key, main: HashMap::new(), left: ALL }
    }
    /// A pattern by its name, with its colour, unless its lines would lie too close.
    fn named(&self, name: &str, ink: [u8; 3]) -> Option<(Pattern, [u8; 3])> {
        let p = self.doc.pattern(name)?;
        (!p.0.rows.is_empty() && p.0.closest(self.scale) >= CLOSEST).then(|| (p.0, p.1.unwrap_or(ink)))
    }
    /// The material that shows on the outside of an element's own faces.
    fn main(&mut self, e: &Element) -> String {
        let doc = self.doc;
        self.main
            .entry((e.kind, e.ty.clone()))
            .or_insert_with(|| {
                let l = doc.layers.iter().find(|l| l.0 == e.kind && l.1 == e.ty);
                match l {
                    Some(l) => l.2.iter().find(|x| x.1 > 1e-4 && !x.0.is_empty()).map(|x| x.0.clone()).unwrap_or_default(),
                    None => doc.find_type(e.kind, &e.ty).map(|t| t.material.clone()).unwrap_or_default(),
                }
            })
            .clone()
    }
    fn surface(&mut self, mat: u32) -> Option<(Pattern, [u8; 3])> {
        if let Some(p) = self.surface.get(&mat) {
            return p.clone();
        }
        let p = self.by_key.get(&mat).and_then(|n| self.doc.mat_look(n)).filter(|l| !l.surface.is_empty()).and_then(|l| self.named(&l.surface, l.ink));
        self.surface.insert(mat, p.clone());
        p
    }
    /// The picture of the material on a face, and where the corners of one flat piece of the
    /// face lie on it (in picture widths and heights; the picture repeats). The picture runs
    /// level along the surface and upright on it; on a level surface it runs along x and y.
    pub fn picture(&mut self, e: &Element, f: &Face, piece: &[V3]) -> Option<(Id, Vec<[f32; 2]>)> {
        if self.doc.mat_pics.is_empty() || f.alpha < 250 || piece.len() < 3 {
            return None;
        }
        let mat = if f.mat != 0 { f.mat } else { key(&self.main(e)) };
        let pic = self.doc.mat_pics.get(self.by_key.get(&mat)?)?;
        if !(pic.w > 1e-6 && pic.h > 1e-6) || pic.file.is_empty() {
            return None;
        }
        // (laid on as its file says)
        if let Some(m) = &f.uv {
            let at = |q: &V3| [m[0][0] * q[0] + m[0][1] * q[1] + m[0][2] * q[2] + m[0][3], -(m[1][0] * q[0] + m[1][1] * q[1] + m[1][2] * q[2] + m[1][3])];
            let first = at(&piece[0]).map(f64::floor);
            return Some((pic_key(&pic.file), piece.iter().map(|q| at(q)).map(|t| [(t[0] - first[0]) as f32, (t[1] - first[1]) as f32]).collect()));
        }
        let n = f.normal();
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l < 1e-9 {
            return None;
        }
        let n = n.map(|x| x / l);
        let flat = (n[0] * n[0] + n[1] * n[1]).sqrt();
        let u = if flat > 1e-3 { [-n[1] / flat, n[0] / flat, 0.0] } else { [1.0, 0.0, 0.0] };
        let v = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]];
        let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let at = |q: &V3| [dot(*q, u) / pic.w, -dot(*q, v) / pic.h];
        // (counted from a whole picture near the piece, to keep the numbers small)
        let first = at(&piece[0]).map(f64::floor);
        Some((pic_key(&pic.file), piece.iter().map(|q| at(q)).map(|t| [(t[0] - first[0]) as f32, (t[1] - first[1]) as f32]).collect()))
    }
    /// The lines on one flat piece of a surface, in space.
    pub fn on_face(&mut self, e: &Element, f: &Face, piece: &[V3]) -> (Vec<(V3, V3)>, [u8; 3], Option<[u8; 4]>) {
        let none = (vec![], [0; 3], None);
        if self.left == 0 || f.alpha < 250 || self.by_key.is_empty() {
            return none;
        }
        let mat = if f.mat != 0 { f.mat } else { key(&self.main(e)) };
        let Some((p, ink)) = self.surface(mat) else { return none };
        let n = f.normal();
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l < 1e-9 {
            return none;
        }
        let n = n.map(|x| x / l);
        // along the surface, level; and up it
        let flat = (n[0] * n[0] + n[1] * n[1]).sqrt();
        let u = if flat > 1e-3 { [-n[1] / flat, n[0] / flat, 0.0] } else { [1.0, 0.0, 0.0] };
        let v = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]];
        let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let up = dot(piece[0], n);
        let poly: Vec<P2> = piece.iter().map(|q| p2(dot(*q, u), dot(*q, v))).collect();
        let lines = p.lines(&poly, self.scale, ONE.min(self.left));
        self.left -= lines.len();
        let at = |q: P2| -> V3 { std::array::from_fn(|i| u[i] * q.x + v[i] * q.y + n[i] * up) };
        (lines.into_iter().map(|(a, b)| (at(a), at(b))).collect(), ink, mark(p.closest(self.scale)))
    }
    /// Surface lines of something seen from straight above.
    pub fn from_above(&mut self, e: &Element, poly: &[P2], out: &mut Vec<Prim>) {
        let mat = key(&self.main(e));
        if let Some((p, ink)) = self.surface(mat) {
            self.put(e.id, &p, poly, ink, out);
        }
    }
    /// The lines (or the colour) of a cut through an element.
    pub fn cut(&mut self, e: &Element, poly: &[P2], out: &mut Vec<Prim>) {
        let name = self.doc.layers.iter().find(|l| l.0 == e.kind && l.1 == e.ty).and_then(|l| l.2.iter().filter(|x| !x.0.is_empty()).max_by(|a, b| a.1.total_cmp(&b.1))).map(|x| x.0.clone()).unwrap_or_else(|| self.main(e));
        let Some(look) = self.doc.mat_look(&name).filter(|l| !l.cut.is_empty()) else { return };
        if self.doc.pattern(&look.cut).is_some_and(|p| p.0.rows.is_empty()) {
            let c = look.cut_ink;
            out.push(Prim { id: e.id, shape: Shape::Poly(poly.to_vec()), pen: 0, color: c, fill: Some([c[0], c[1], c[2], 255]), dash: false });
        } else if let Some((p, ink)) = self.named(&look.cut, look.cut_ink) {
            self.put(e.id, &p, poly, ink, out);
        }
    }
    fn put(&mut self, id: Id, p: &Pattern, poly: &[P2], ink: [u8; 3], out: &mut Vec<Prim>) {
        let lines = p.lines(poly, self.scale, ONE.min(self.left));
        self.left -= lines.len();
        out.extend(lines.into_iter().map(|(a, b)| Prim { id, shape: Shape::Line(a, b), pen: 1, color: ink, fill: mark(p.closest(self.scale)), dash: false }));
    }
}

impl Doc {
    /// The patterns of another project's materials, where this one has none of that name.
    pub fn take_patterns(&mut self, o: &Doc) {
        for (k, p) in &o.patterns {
            self.patterns.entry(k.clone()).or_insert_with(|| p.clone());
        }
        for (k, l) in &o.mat_looks {
            self.mat_looks.entry(k.clone()).or_insert_with(|| l.clone());
        }
        for (k, p) in &o.mat_pics {
            self.mat_pics.entry(k.clone()).or_insert_with(|| p.clone());
        }
    }
    /// A pattern of a file, or one from the table Fill Patterns (with its own colour).
    pub fn pattern(&self, name: &str) -> Option<(Pattern, Option<[u8; 3]>)> {
        if let Some(p) = self.patterns.get(name) {
            return Some((p.clone(), None));
        }
        let r = self.table("Fill Patterns").into_iter().find(|r| r.first().is_some_and(|n| n == name))?;
        let gap = self.setting_num("Fill Patterns", name, 1, 2.0).max(0.3) * MM;
        let way = self.setting_num("Fill Patterns", name, 2, 45.0).to_radians();
        let row = |way: f64| Row { way, step: [0.0, gap], ..Default::default() };
        let mut rows = vec![row(way)];
        if r.get(3).is_some_and(|c| c == "Yes") {
            rows.push(row(way + FRAC_PI_2));
        }
        Some((Pattern { real: false, rows }, r.get(4).and_then(|c| crate::kit::color_text(c))))
    }
    /// The patterns of a material: those the project's own table names, else those of the file.
    pub fn mat_look(&self, name: &str) -> Option<MatLook> {
        let mut look = self.mat_looks.get(name).cloned();
        let t = self.table("Material Assets");
        if let Some(r) = t.iter().find(|r| r.first().is_some_and(|n| n == name)) {
            for (i, cut) in [(6, false), (7, true)] {
                let Some(p) = r.get(i).filter(|p| !p.trim().is_empty()) else { continue };
                let l = look.get_or_insert_with(|| MatLook { ink: [90; 3], cut_ink: [60; 3], ..Default::default() });
                *(if cut { &mut l.cut } else { &mut l.surface }) = p.trim().to_string();
            }
        }
        look
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brick() -> Pattern {
        // courses of 75 mm, stones of 225 mm, every other course moved by half a stone
        let m = |x: f64| x * MM;
        Pattern { real: true, rows: vec![Row { step: [0.0, m(75.0)], ..Default::default() }, Row { way: FRAC_PI_2, at: [0.0, 0.0], step: [m(75.0), m(112.5)], dashes: vec![m(75.0), m(-75.0)] }] }
    }
    #[test]
    fn lines_stay_inside_and_dashes_have_their_length() {
        let m = |x: f64| x * MM;
        let sq = [p2(0.0, 0.0), p2(m(900.0), 0.0), p2(m(900.0), m(600.0)), p2(0.0, m(600.0))];
        let l = brick().lines(&sq, 100.0, 10_000);
        assert!(l.iter().flat_map(|l| [l.0, l.1]).all(|p| p.x > -1e-5 && p.y > -1e-5 && p.x < m(900.0) + 1e-5 && p.y < m(600.0) + 1e-5));
        let upright: Vec<_> = l.iter().filter(|l| (l.0.x - l.1.x).abs() < 1e-6).collect();
        assert!(upright.len() >= 28 && upright.iter().all(|l| l.0.dist(l.1) < m(75.0) + 1e-6), "{}", upright.len());
        // half the height of every joint line is joint
        let long: f64 = upright.iter().map(|l| l.0.dist(l.1)).sum();
        assert!((long / m(300.0) - 8.0).abs() < 1.1, "{}", long / m(300.0));
    }
    /// In the realistic style a material's picture lies on its surfaces, as large as the
    /// material says; in the other styles it does not show.
    #[test]
    fn a_material_shows_its_picture_in_the_realistic_style() {
        use crate::render::Shape;
        let mut d = Doc::sample();
        let ty = d.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().ty.clone();
        let mat = d.layers.iter().find(|l| l.0 == Kind::Wall && l.1 == ty).and_then(|l| l.2.first().map(|x| x.0.clone())).unwrap_or_else(|| d.find_type(Kind::Wall, &ty).unwrap().material.clone());
        d.mat_pics.insert(mat.clone(), MatPic { file: "Mats/Brick_Non_Uniform_Running_Red.png".into(), w: 2.0, h: 1.0, ..Default::default() });
        let mut v = d.views.iter().find(|v| v.kind == ViewKind::ThreeD).unwrap().clone();
        let pictures = |d: &Doc, v: &View| -> Vec<(Id, Vec<P2>, Vec<[f32; 2]>, Id, [u8; 3])> {
            crate::render::view_prims(d, v, &Default::default()).into_iter().filter_map(|p| if let Shape::Tex { pts, uv, pic } = p.shape { Some((p.id, pts, uv, pic, p.color)) } else { None }).collect()
        };
        v.style = 2;
        assert!(pictures(&d, &v).is_empty());
        v.style = 4;
        let shown = pictures(&d, &v);
        let walls: std::collections::HashSet<Id> = d.elems.iter().filter(|e| e.kind == Kind::Wall && e.ty == ty).map(|e| e.id).collect();
        assert!(shown.len() >= 4 && shown.iter().all(|p| walls.contains(&p.0) && p.3 == pic_key("Mats/Brick_Non_Uniform_Running_Red.png") && p.1.len() == p.2.len() && p.1.len() >= 3 && p.4[0] >= 158 && p.4[0] == p.4[1]), "{}", shown.len());
        // on an upright face 4 ft long and 3 ft high the picture of 2 ft by 1 ft lies twice along and three times up
        let e = d.elems.iter().find(|e| walls.contains(&e.id)).unwrap().clone();
        let face = Face { uv: None, id: e.id, pts: vec![[1.0, 5.0, 0.0], [5.0, 5.0, 0.0], [5.0, 5.0, 3.0], [1.0, 5.0, 3.0]], color: [200; 3], alpha: 255, mat: key(&mat), edges: None };
        let (pic, uv) = Looks::new(&d, 100.0).picture(&e, &face, &face.pts).unwrap();
        let span = |k: usize| uv.iter().map(|t| t[k]).fold(f32::MIN, f32::max) - uv.iter().map(|t| t[k]).fold(f32::MAX, f32::min);
        assert!(pic == pic_key("Mats/Brick_Non_Uniform_Running_Red.png") && (span(0) - 2.0).abs() < 1e-5 && (span(1) - 3.0).abs() < 1e-5 && uv.iter().all(|t| t[0].abs() <= 3.0 && t[1].abs() <= 4.0), "{uv:?}");
        // upward on the wall is upward on the picture (whose rows run downward)
        assert!(uv[2][1] < uv[1][1]);
        // a see-through face shows none
        assert!(Looks::new(&d, 100.0).picture(&e, &Face { alpha: 120, ..face.clone() }, &face.pts).is_none());
        if let Ok(folder) = std::env::var("BIMCRAFT_LOOK") {
            if let Some(f) = d.elems.iter().find(|e| e.kind == Kind::Floor) {
                let floor = d.layers.iter().find(|l| l.0 == Kind::Floor && l.1 == f.ty).and_then(|l| l.2.first().map(|x| x.0.clone())).unwrap_or_else(|| d.find_type(Kind::Floor, &f.ty).unwrap().material.clone());
                d.mat_pics.insert(floor, MatPic { file: "Mats/Finishes.Flooring.Wood.Parquet.jpg".into(), w: 3.0, h: 3.0, ..Default::default() });
            }
            d.views.iter_mut().filter(|v| v.kind == ViewKind::ThreeD).for_each(|v| v.style = 4);
            std::fs::write(std::path::Path::new(&folder).join("pictures.bimcraft"), serde_json::to_string(&d).unwrap()).unwrap();
        }
    }

    /// A picture is only ever looked for inside the folders of material pictures.
    #[test]
    fn pictures_are_found_only_in_their_folders() {
        for name in ["C:/Windows/win.ini", "/etc/passwd", "//server/share/a.png", "\\\\server\\share\\a.png", "../a.png", "Mats/../../a.png", "", "C:a.png"] {
            assert!(picture_file(name).is_none(), "{name}");
        }
        // (one that is there, where the original's pictures are installed)
        if let Some(root) = picture_folders().into_iter().find(|r| r.join("1").join("Mats").is_dir()) {
            let any = std::fs::read_dir(root.join("1").join("Mats")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).find(|n| n.ends_with(".jpg") || n.ends_with(".png")).unwrap();
            assert!(picture_file(&format!("Mats/{any}")).is_some_and(|f| f.is_file()), "{any}");
            assert!(picture_file(&format!("Mats\\{any}")).is_some());
        }
    }

    #[test]
    fn a_material_shows_its_patterns() {
        let mut d = Doc::sample();
        d.views.iter_mut().for_each(|v| v.detail = 1);
        let v = |d: &Doc, k: ViewKind| d.views.iter().find(|v| v.kind == k).unwrap().clone();
        let n = |d: &Doc, k: ViewKind| crate::render::view_prims(d, &v(d, k), &Default::default()).len();
        let before = [ViewKind::Elevation, ViewKind::ThreeD, ViewKind::Plan].map(|k| n(&d, k));
        let ty = d.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().ty.clone();
        let mat = d.layers.iter().find(|l| l.0 == Kind::Wall && l.1 == ty).and_then(|l| l.2.first().map(|x| x.0.clone())).unwrap_or_else(|| d.find_type(Kind::Wall, &ty).unwrap().material.clone());
        assert!(!mat.is_empty());
        d.patterns.insert("Brick courses".into(), brick());
        d.mat_looks.insert(mat, MatLook { surface: "Brick courses".into(), ink: [120, 60, 50], cut: "Crosshatch".into(), cut_ink: [0; 3] });
        let after = [ViewKind::Elevation, ViewKind::ThreeD, ViewKind::Plan].map(|k| n(&d, k));
        assert!((0..3).all(|i| after[i] > before[i] + 50), "{before:?} {after:?}");
    }
}
