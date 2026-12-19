//! Drawings as pictures without a window: for assistants, which look at a plan or a 3D view
//! to check what they did.

use crate::geom::*;
use crate::model::*;
use crate::render::{pen_mm, prims_bbox, Prim, Shape};
use crate::units::MM;
use ab_glyph::{Font, FontRef, OutlineCurve};
use image::{Rgb, RgbImage};
use std::collections::HashMap;

const LETTERS: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
/// Rows each row of the picture is looked at in, for smooth edges.
const FINE: usize = 4;

/// What a picture shows beside the drawing itself.
#[derive(Default, Clone)]
pub struct Extras {
    /// things drawn in a colour of their own
    pub marks: HashMap<Id, [u8; 3]>,
    /// lines of a grid with the coordinates beside them: every so many feet (0: none)
    pub grid: f64,
    /// the number of every marked thing written on it
    pub numbers: bool,
    /// the part of the drawing to show
    pub part: Option<(P2, P2)>,
}

type Edge = [(f64, f64); 2];
struct Sheet {
    img: RgbImage,
    font: FontRef<'static>,
}
impl Sheet {
    /// Fills everything inside these edges (nonzero rule, or even-odd for outlines that may cross).
    fn fill(&mut self, edges: &[Edge], color: [u8; 3], alpha: f64, odd: bool) {
        let (w, h) = (self.img.width() as usize, self.img.height() as usize);
        let (mut y0, mut y1) = (f64::MAX, f64::MIN);
        for p in edges.iter().flatten() {
            if !p.0.is_finite() || !p.1.is_finite() {
                return;
            }
            (y0, y1) = (y0.min(p.1), y1.max(p.1));
        }
        if edges.is_empty() || y1 <= 0.0 || y0 >= h as f64 {
            return;
        }
        let mut row = vec![0.0f64; w];
        let mut hits: Vec<(f64, i32)> = vec![];
        for y in (y0.max(0.0) as usize)..(y1.ceil().min(h as f64) as usize) {
            row.iter_mut().for_each(|x| *x = 0.0);
            let mut any = false;
            for s in 0..FINE {
                let at = y as f64 + (s as f64 + 0.5) / FINE as f64;
                hits.clear();
                for [a, b] in edges {
                    if (a.1 <= at) != (b.1 <= at) {
                        hits.push((a.0 + (b.0 - a.0) * (at - a.1) / (b.1 - a.1), if b.1 > a.1 { 1 } else { -1 }));
                    }
                }
                hits.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut turn = 0;
                for k in 0..hits.len().saturating_sub(1) {
                    turn += hits[k].1;
                    if if odd { k % 2 == 0 } else { turn != 0 } {
                        let (l, r) = (hits[k].0.max(0.0), hits[k + 1].0.min(w as f64));
                        if r <= l {
                            continue;
                        }
                        any = true;
                        let (i, j) = (l as usize, (r as usize).min(w - 1));
                        if i == j {
                            row[i] += r - l;
                        } else {
                            row[i] += (i + 1) as f64 - l;
                            row[i + 1..j].iter_mut().for_each(|x| *x += 1.0);
                            row[j] += r - j as f64;
                        }
                    }
                }
            }
            if !any {
                continue;
            }
            for (x, c) in row.iter().enumerate().filter(|c| *c.1 > 0.0) {
                let a = (c / FINE as f64).min(1.0) * alpha;
                let p = self.img.get_pixel_mut(x as u32, y as u32);
                for k in 0..3 {
                    p.0[k] = (p.0[k] as f64 * (1.0 - a) + color[k] as f64 * a).round() as u8;
                }
            }
        }
    }
    fn line(&mut self, a: (f64, f64), b: (f64, f64), width: f64, color: [u8; 3], dash: f64) {
        let d = (b.0 - a.0, b.1 - a.1);
        let len = (d.0 * d.0 + d.1 * d.1).sqrt();
        // (lines far longer than the picture come from drawings that reach beyond it)
        if len < 1e-9 || !len.is_finite() {
            return;
        }
        let u = (d.0 / len, d.1 / len);
        let n = (-u.1 * width * 0.5, u.0 * width * 0.5);
        let mut piece = |s: f64, e: f64| {
            let (p, q) = ((a.0 + u.0 * s, a.1 + u.1 * s), (a.0 + u.0 * e, a.1 + u.1 * e));
            let c = [(p.0 + n.0, p.1 + n.1), (q.0 + n.0, q.1 + n.1), (q.0 - n.0, q.1 - n.1), (p.0 - n.0, p.1 - n.1)];
            self.fill(&ring(&c), color, 1.0, false);
        };
        if dash <= 0.0 || len > 20_000.0 {
            return piece(0.0, len);
        }
        let mut s = 0.0;
        while s < len {
            piece(s, (s + dash).min(len));
            s += dash * 1.7;
        }
    }
    /// Width of a line of text whose letters are `size` pixels high.
    fn wide(&self, s: &str, size: f64) -> f64 {
        let k = size / self.font.units_per_em().unwrap_or(1000.0) as f64;
        s.chars().map(|c| self.font.h_advance_unscaled(self.font.glyph_id(c)) as f64 * k).sum()
    }
    /// Text from a point at the left end of its base line, turned against the clock.
    fn text(&mut self, at: (f64, f64), s: &str, size: f64, turn: f64, color: [u8; 3]) {
        let k = size / self.font.units_per_em().unwrap_or(1000.0) as f64;
        let (sn, cs) = turn.sin_cos();
        let mut x = 0.0;
        for c in s.chars() {
            let id = self.font.glyph_id(c);
            if let Some(o) = self.font.outline(id) {
                let place = |p: ab_glyph::Point| {
                    let (px, py) = (x + p.x as f64 * k, p.y as f64 * k);
                    (at.0 + px * cs - py * sn, at.1 - px * sn - py * cs)
                };
                let mut edges: Vec<Edge> = vec![];
                for c in &o.curves {
                    match *c {
                        OutlineCurve::Line(a, b) => edges.push([place(a), place(b)]),
                        OutlineCurve::Quad(a, b, c) => {
                            let mut last = place(a);
                            for i in 1..=4 {
                                let t = i as f32 / 4.0;
                                let m = |a: f32, b: f32, c: f32| a * (1.0 - t) * (1.0 - t) + 2.0 * b * t * (1.0 - t) + c * t * t;
                                let q = place(ab_glyph::point(m(a.x, b.x, c.x), m(a.y, b.y, c.y)));
                                edges.push([last, q]);
                                last = q;
                            }
                        }
                        OutlineCurve::Cubic(a, b, c, d) => {
                            let mut last = place(a);
                            for i in 1..=6 {
                                let t = i as f32 / 6.0;
                                let u = 1.0 - t;
                                let m = |a: f32, b: f32, c: f32, d: f32| a * u * u * u + 3.0 * b * t * u * u + 3.0 * c * t * t * u + d * t * t * t;
                                let q = place(ab_glyph::point(m(a.x, b.x, c.x, d.x), m(a.y, b.y, c.y, d.y)));
                                edges.push([last, q]);
                                last = q;
                            }
                        }
                    }
                }
                self.fill(&edges, color, 1.0, false);
            }
            x += self.font.h_advance_unscaled(id) as f64 * k;
        }
    }
}
fn ring(p: &[(f64, f64)]) -> Vec<Edge> {
    (0..p.len()).map(|i| [p[i], p[(i + 1) % p.len()]]).collect()
}

/// Paints a drawing on white paper, `width` pixels wide at most and no higher than that.
pub fn paint(doc: &Doc, prims: &[Prim], per_mm: f64, width: u32, x: &Extras) -> Option<RgbImage> {
    let (mut lo, mut hi) = x.part.or_else(|| prims_bbox(prims))?;
    let room = (hi.x - lo.x).max(hi.y - lo.y).max(0.1) * if x.part.is_some() { 0.0 } else { 0.03 };
    (lo, hi) = (lo - p2(room, room), hi + p2(room, room));
    if !(lo.x.is_finite() && lo.y.is_finite() && hi.x.is_finite() && hi.y.is_finite()) {
        return None;
    }
    let (w, h) = ((hi.x - lo.x).max(1e-3), (hi.y - lo.y).max(1e-3));
    let k = width as f64 / w.max(h);
    let size = |x: f64| ((x * k).ceil() as u32).clamp(16, width);
    let mut s = Sheet { img: RgbImage::from_pixel(size(w), size(h), Rgb([255, 255, 255])), font: FontRef::try_from_slice(LETTERS).ok()? };
    let at = |p: P2| ((p.x - lo.x) * k, (hi.y - p.y) * k);
    for p in prims {
        let mark = x.marks.get(&p.id).filter(|_| p.id != 0).copied();
        let color = mark.unwrap_or(p.color);
        let thick = (pen_mm(p.pen) * per_mm * k).clamp(1.0, 12.0) * if mark.is_some() { 1.8 } else { 1.0 };
        let dash = if p.dash { 9.0 } else { 0.0 };
        match &p.shape {
            Shape::Line(a, b) => s.line(at(*a), at(*b), thick, color, dash),
            Shape::Poly(v) | Shape::Open(v) => {
                let q: Vec<(f64, f64)> = v.iter().map(|c| at(*c)).collect();
                let closed = matches!(p.shape, Shape::Poly(_));
                if let Some(f) = p.fill.filter(|_| closed) {
                    // (a marked thing keeps its light and shade, mixed with its colour)
                    let c = match mark {
                        Some(m) => [0, 1, 2].map(|i| ((f[i] as u32 + m[i] as u32 * 2) / 3) as u8),
                        None => [f[0], f[1], f[2]],
                    };
                    s.fill(&ring(&q), c, f[3] as f64 / 255.0, true);
                    // (pieces that lie side by side overlap by a hair, so that no line shows)
                    if f[3] == 255 && p.pen == 0 {
                        ring(&q).into_iter().for_each(|e| s.line(e[0], e[1], 0.9, c, 0.0));
                    }
                }
                if p.pen > 0 {
                    for i in 0..if closed { q.len() } else { q.len().saturating_sub(1) } {
                        s.line(q[i], q[(i + 1) % q.len()], thick, color, dash);
                    }
                }
            }
            Shape::Circle(c, r) => {
                let (c, r) = (at(*c), r * k);
                let n = ((r * 3.0) as usize).clamp(12, 90);
                let q: Vec<(f64, f64)> = (0..n).map(|i| (i as f64 / n as f64 * std::f64::consts::TAU).sin_cos()).map(|(a, b)| (c.0 + r * b, c.1 + r * a)).collect();
                if let Some(f) = p.fill {
                    s.fill(&ring(&q), [f[0], f[1], f[2]], f[3] as f64 / 255.0, true);
                }
                if p.pen > 0 {
                    ring(&q).into_iter().for_each(|e| s.line(e[0], e[1], thick, color, 0.0));
                }
            }
            Shape::Text { p: q, s: text, h, center, rot, align } => {
                let size = h * k;
                if size < 3.0 {
                    continue;
                }
                let lines: Vec<&str> = text.split('\n').collect();
                let tall = size * 1.21;
                let c = at(*q);
                let (sn, cs) = rot.sin_cos();
                for (i, l) in lines.iter().enumerate() {
                    let wide = s.wide(l, size);
                    let dx = if *center { -wide * 0.5 } else { -wide * 0.5 * (*align).min(2) as f64 };
                    // how far below the point the base line is
                    let dy = (i as f64 + 0.5) * tall + size * 0.36 - if *center { lines.len() as f64 * tall * 0.5 } else { 0.0 };
                    s.text((c.0 + dx * cs + dy * sn, c.1 - dx * sn + dy * cs), l, size, *rot, color);
                }
            }
            // (pictures of materials are left out here: the colour under them shows)
            Shape::Tex { .. } => {}
            Shape::Image { p: q, w, h, rot, pic } => {
                let Some(img) = doc.pictures.iter().find(|x| x.id == *pic).and_then(|x| image::load_from_memory(&from_base64(&x.png)).ok()).map(|i| i.to_rgba8()) else { continue };
                let (c, half) = (at(*q), (w * w + h * h).sqrt() * 0.5 * k);
                let (sn, cs) = rot.sin_cos();
                for y in (c.1 - half).max(0.0) as u32..((c.1 + half).max(0.0) as u32).min(s.img.height()) {
                    for x in (c.0 - half).max(0.0) as u32..((c.0 + half).max(0.0) as u32).min(s.img.width()) {
                        let d = (x as f64 + 0.5 - c.0, c.1 - y as f64 - 0.5);
                        let (u, v) = ((d.0 * cs + d.1 * sn) / (w * k) + 0.5, 0.5 - (d.1 * cs - d.0 * sn) / (h * k));
                        if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                            let f = img.get_pixel((u * img.width() as f64) as u32, (v * img.height() as f64) as u32).0;
                            let to = s.img.get_pixel_mut(x, y);
                            (0..3).for_each(|i| to.0[i] = ((to.0[i] as u32 * (255 - f[3] as u32) + f[i] as u32 * f[3] as u32) / 255) as u8);
                        }
                    }
                }
            }
        }
    }
    if x.grid > 0.0 && (w.max(h) / x.grid) < 200.0 {
        let small = (width as f64 / 90.0).clamp(10.0, 16.0);
        let tone = [120, 150, 200];
        for (from, to, up) in [(lo.x, hi.x, true), (lo.y, hi.y, false)] {
            for i in (from / x.grid).ceil() as i64..=(to / x.grid).floor() as i64 {
                let v = i as f64 * x.grid;
                let (a, b) = if up { (at(p2(v, lo.y)), at(p2(v, hi.y))) } else { (at(p2(lo.x, v)), at(p2(hi.x, v))) };
                s.line(a, b, 0.6, tone, 0.0);
                let name = format!("{}", (v / MM).round());
                let place = if up { (b.0 + 2.0, b.1 + small) } else { (a.0 + 2.0, a.1 - 2.0) };
                s.text(place, &name, small, 0.0, tone);
            }
        }
    }
    if x.numbers {
        let small = (width as f64 / 80.0).clamp(11.0, 18.0);
        for (id, c) in &x.marks {
            let mine: Vec<Prim> = prims.iter().filter(|p| p.id == *id).cloned().collect();
            let Some((a, b)) = prims_bbox(&mine) else { continue };
            let name = format!("{}", id);
            let (m, wide) = (at(a.lerp(b, 0.5)), s.wide(&name, small));
            let (l, t) = (m.0 - wide * 0.5 - 3.0, m.1 - small * 0.7);
            s.fill(&ring(&[(l, t), (l + wide + 6.0, t), (l + wide + 6.0, t + small * 1.4), (l, t + small * 1.4)]), [255, 255, 255], 0.85, true);
            s.text((l + 3.0, t + small * 1.06), &name, small, 0.0, c.map(|x| (x as f64 * 0.75) as u8));
        }
    }
    Some(s.img)
}
pub fn png(img: &RgbImage) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    let _ = img.write_to(&mut out, image::ImageFormat::Png);
    out.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{view_prims, Hide};

    #[test]
    fn a_plan_is_painted_without_a_window() {
        let d = Doc::sample();
        let v = d.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap();
        let prims = view_prims(&d, v, &Hide::default());
        let room = d.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().id;
        let x = Extras { marks: [(room, [255, 0, 0])].into(), grid: 10.0, numbers: true, part: None };
        let i = paint(&d, &prims, v.scale * MM, 900, &x).unwrap();
        assert!(i.width() == 900 || i.height() == 900);
        let red = i.pixels().filter(|p| p.0[0] > 200 && p.0[1] < 90 && p.0[2] < 90).count();
        let dark = i.pixels().filter(|p| p.0.iter().all(|c| *c < 90)).count();
        assert!(red > 300 && dark > 1000, "{red} {dark}");
        assert!(png(&i).starts_with(&[0x89, b'P', b'N', b'G']));
    }

    #[test]
    fn a_square_is_filled_to_its_edge() {
        let mut s = Sheet { img: RgbImage::from_pixel(10, 10, Rgb([255; 3])), font: FontRef::try_from_slice(LETTERS).unwrap() };
        s.fill(&ring(&[(2.0, 2.0), (6.5, 2.0), (6.5, 7.0), (2.0, 7.0)]), [0; 3], 1.0, false);
        assert_eq!((s.img.get_pixel(2, 2).0[0], s.img.get_pixel(5, 6).0[0], s.img.get_pixel(7, 4).0[0], s.img.get_pixel(3, 7).0[0]), (0, 0, 255, 255));
        assert!((120..=135).contains(&s.img.get_pixel(6, 4).0[0]));
    }
}
