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
