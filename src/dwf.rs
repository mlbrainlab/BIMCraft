//! Sheets as DWFx: the kind of DWF that is an XPS document, whose layout is a published
//! standard (ECMA-388). Written and read here with own code. (The older DWF keeps its drawings
//! in a form of its own; it is told apart and read in `dwf_old`.)
use crate::geom::*;
use crate::model::*;
use crate::read::{xml, Tag};
use crate::render::*;
use crate::units::*;
use ab_glyph::{Font, FontRef};
use std::collections::HashMap;
use std::io::{Read, Write};

const LETTERS: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
/// Page units (1/96 inch) in a foot of paper.
const PX: f64 = 1152.0;
/// Empty border around a drawing that is not a sheet (10 mm).
const BORDER: f64 = 10.0 / 304.8;

// ---------- packages ----------

/// A zip file made of named parts.
pub(crate) fn pack(parts: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut list) = (vec![], vec![]);
    for (name, data) in parts {
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
        let small = z.write_all(data).and_then(|_| z.finish()).unwrap_or_default();
        let at = out.len() as u32;
        let mut head = vec![];
        // version 2.0, squeezed, 1 January 2020
        for x in [20u16, 0x0800, 8, 0, 0x5021] {
            head.extend(x.to_le_bytes());
        }
        for x in [crc.sum(), small.len() as u32, data.len() as u32] {
            head.extend(x.to_le_bytes());
        }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(small);
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&head);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let (at, n) = (out.len() as u32, parts.len() as u16);
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend([n.to_le_bytes(), n.to_le_bytes()].concat());
    out.extend([(list.len() as u32).to_le_bytes(), at.to_le_bytes()].concat());
    out.extend([0, 0]);
    out
}
/// The parts of a zip file by name.
pub(crate) fn unpack(b: &[u8]) -> Option<HashMap<String, Vec<u8>>> {
    let w = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize);
    let d = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    let end = (0..=b.len().checked_sub(22)?).rev().take(70_000).find(|i| b[*i..].starts_with(b"PK\x05\x06"))?;
    let (n, mut i) = (w(end + 10)?, d(end + 16)?);
    let mut out = HashMap::new();
    let mut room = 400_000_000usize;
    for _ in 0..n {
        if !b.get(i..)?.starts_with(b"PK\x01\x02") {
            break;
        }
        let (how, small, full, long) = (w(i + 10)?, d(i + 20)?, d(i + 24)?, w(i + 28)?);
        let at = d(i + 42)?;
        let name = String::from_utf8_lossy(b.get(i + 46..i + 46 + long)?).replace('\\', "/");
        i += 46 + long + w(i + 30)? + w(i + 32)?;
        if !b.get(at..)?.starts_with(b"PK\x03\x04") {
            return None;
        }
        let from = at + 30 + w(at + 26)? + w(at + 28)?;
        let data = b.get(from..from + small)?;
        let data = if how == 0 {
            data.to_vec()
        } else {
            let mut v = vec![];
            flate2::read::DeflateDecoder::new(data).take(full.min(room) as u64).read_to_end(&mut v).ok()?;
            v
        };
        room = room.checked_sub(data.len())?;
        out.insert(name.trim_start_matches('/').to_lowercase(), data);
    }
    Some(out)
}

// ---------- writing ----------

fn safe(s: &str) -> String {
    let t: String = s.chars().filter(|c| !c.is_control()).collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    // (a bracket in front would mean something else)
    if t.starts_with('{') { format!("{{}}{t}") } else { t }
}
fn paint(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}
/// Drawings as one DWFx, a page each, at their own scale: a sheet fills its page, any other
/// drawing gets a page as large as it needs.
pub fn write(doc: &Doc, views: &[View], hides: &HashMap<Id, Hide>) -> Vec<u8> {
    let font = FontRef::try_from_slice(LETTERS).expect("the letters of the program");
    let em = font.units_per_em().unwrap_or(2048.0) as f64;
    let wide = |l: &str, size: f64| l.chars().map(|c| font.h_advance_unscaled(font.glyph_id(c)) as f64).sum::<f64>() * size / em;
    let mut pages: Vec<(String, Vec<Id>, bool)> = vec![];
    let mut sizes = vec![];
    let mut pics: HashMap<Id, Option<(u32, u32, Vec<u8>)>> = HashMap::new();
    for v in views {
        let prims = view_prims(doc, v, hides.get(&v.id).unwrap_or(&Hide::default()));
        // from the drawing's feet to the page, which counts downwards
        let (lo, size, k) = if v.kind == ViewKind::Sheet {
            let (w, h) = sheet_paper(doc, v);
            (p2(0.0, 0.0), p2(w, h), PX)
        } else {
            let (lo, hi) = prims_bbox(&prims).unwrap_or((p2(0.0, 0.0), p2(1.0, 1.0)));
            let scale = if v.kind == ViewKind::Schedule { 1.0 } else { v.scale.max(1.0) };
            let b = BORDER * scale;
            (lo - p2(b, b), hi - lo + p2(b * 2.0, b * 2.0), PX / scale)
        };
        let (w, h) = ((size.x * k).max(1.0), (size.y * k).max(1.0));
        let at = |p: P2| ((p.x - lo.x) * k, h - (p.y - lo.y) * k);
        let path = |pts: &[P2], shut: bool| {
            let mut t = String::new();
            for (i, p) in pts.iter().enumerate() {
                let (x, y) = at(*p);
                t += &format!("{}{:.2},{:.2} ", if i == 0 { "M " } else if i == 1 { "L " } else { "" }, x, y);
            }
            t += if shut { "Z" } else { "" };
            t.trim_end().to_string()
        };
        let mut s = format!("<FixedPage xmlns=\"http://schemas.microsoft.com/xps/2005/06\" xml:lang=\"en-US\" Width=\"{w:.2}\" Height=\"{h:.2}\">\n");
        let (mut used, mut letters) = (vec![], false);
        for p in &prims {
            let fill = p.fill.filter(|f| f[3] > 0);
            let mut look = fill.map(|c| format!(" Fill=\"#{:02X}{:02X}{:02X}{:02X}\"", c[3], c[0], c[1], c[2])).unwrap_or_default();
            if p.pen > 0 {
                let thick = pen_mm(p.pen) * 96.0 / 25.4;
                look += &format!(" Stroke=\"{}\" StrokeThickness=\"{thick:.2}\" StrokeStartLineCap=\"Round\" StrokeEndLineCap=\"Round\" StrokeLineJoin=\"Round\"", paint(p.color));
                if p.dash {
                    look += &format!(" StrokeDashArray=\"{:.2} {:.2}\"", 6.7 / thick, 4.0 / thick);
                }
            } else if let Some(c) = fill.filter(|c| c[3] >= 250 && c[..3].iter().any(|x| *x < 225)) {
                // a surface made of many pieces: a hairline of its own colour closes the seams
                look += &format!(" Stroke=\"{}\" StrokeThickness=\"0.4\"", paint([c[0], c[1], c[2]]));
            }
            match &p.shape {
                Shape::Line(a, b) if p.pen > 0 => s += &format!("<Path Data=\"{}\"{look}/>\n", path(&[*a, *b], false)),
                Shape::Open(l) if p.pen > 0 && l.len() > 1 => {
                    let only = &look[look.find(" Stroke=").unwrap_or(0)..];
                    s += &format!("<Path Data=\"{}\"{only}/>\n", path(l, false));
                }
                Shape::Poly(l) if l.len() > 2 && !look.is_empty() => s += &format!("<Path Data=\"{}\"{look}/>\n", path(l, true)),
                Shape::Circle(c, r) if !look.is_empty() => {
                    let ((x, y), r) = (at(*c), r * k);
                    s += &format!("<Path Data=\"M {:.2},{y:.2} A {r:.2},{r:.2} 0 0 1 {:.2},{y:.2} A {r:.2},{r:.2} 0 0 1 {:.2},{y:.2} Z\"{look}/>\n", x - r, x + r, x - r);
                }
                Shape::Text { p: q, s: text, h, center, rot, align } => {
                    let size = h * k;
                    if size < 0.05 {
                        continue;
                    }
                    let lines: Vec<&str> = text.split('\n').collect();
                    let block = lines.iter().map(|l| wide(l, size)).fold(0.0, f64::max);
                    let (x, y) = at(*q);
                    let (sn, cs) = rot.sin_cos();
                    for (i, l) in lines.iter().enumerate().filter(|l| !l.1.trim().is_empty()) {
                        let dx = if *center { -wide(l, size) * 0.5 } else { -block * 0.5 * (*align).min(2) as f64 };
                        let top = if *center { lines.len() as f64 * 0.56 * size } else { 0.0 };
                        let dy = top - (0.93 + 1.12 * i as f64) * size;
                        let (x, y) = (x + dx * cs - dy * sn, y - dx * sn - dy * cs);
                        letters = true;
                        s += &format!("<Glyphs Fill=\"{}\" FontUri=\"/Resources/Letters.ttf\" FontRenderingEmSize=\"{size:.3}\"", paint(p.color));
                        if rot.abs() < 1e-6 {
                            s += &format!(" OriginX=\"{x:.2}\" OriginY=\"{y:.2}\"");
                        } else {
                            s += &format!(" OriginX=\"0\" OriginY=\"0\" RenderTransform=\"{cs:.5},{:.5},{sn:.5},{cs:.5},{x:.2},{y:.2}\"", -sn);
                        }
                        s += &format!(" UnicodeString=\"{}\"/>\n", safe(l));
                    }
                }
                Shape::Image { p: q, w, h, rot, pic } => {
                    let got = pics.entry(*pic).or_insert_with(|| {
                        let pic = doc.pictures.iter().find(|p| p.id == *pic)?;
                        let img = image::load_from_memory(&from_base64(&pic.png)).ok()?.to_rgba8();
                        let mut png = std::io::Cursor::new(vec![]);
                        img.write_to(&mut png, image::ImageFormat::Png).ok()?;
                        Some((img.width(), img.height(), png.into_inner()))
                    });
                    let Some((iw, ih, _)) = got else { continue };
                    if !used.contains(pic) {
                        used.push(*pic);
                    }
                    let ((x, y), (w, h)) = (at(*q), (w * k, h * k));
                    let (sn, cs) = rot.sin_cos();
                    let (ox, oy) = (x - (w * cs + h * sn) * 0.5, y - (h * cs - w * sn) * 0.5);
                    s += &format!("<Path Data=\"M 0,0 L {w:.2},0 {w:.2},{h:.2} 0,{h:.2} Z\" RenderTransform=\"{cs:.5},{:.5},{sn:.5},{cs:.5},{ox:.2},{oy:.2}\"><Path.Fill><ImageBrush ImageSource=\"/Resources/Picture{pic}.png\" Viewbox=\"0,0,{iw},{ih}\" ViewboxUnits=\"Absolute\" Viewport=\"0,0,{w:.2},{h:.2}\" ViewportUnits=\"Absolute\" TileMode=\"None\"/></Path.Fill></Path>\n", -sn);
                }
                _ => {}
            }
        }
        s += "</FixedPage>";
        pages.push((s, used, letters));
        sizes.push((w, h));
    }
    const HEAD: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n";
    let kinds = "http://schemas.openxmlformats.org/package/2006/content-types";
    let ties = "http://schemas.openxmlformats.org/package/2006/relationships";
    let ms = "http://schemas.microsoft.com/xps/2005/06";
    let mut parts: Vec<(String, Vec<u8>)> = vec![
        ("[Content_Types].xml".into(), format!("{HEAD}<Types xmlns=\"{kinds}\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"fdseq\" ContentType=\"application/vnd.ms-package.xps-fixeddocumentsequence+xml\"/><Default Extension=\"fdoc\" ContentType=\"application/vnd.ms-package.xps-fixeddocument+xml\"/><Default Extension=\"fpage\" ContentType=\"application/vnd.ms-package.xps-fixedpage+xml\"/><Default Extension=\"ttf\" ContentType=\"application/vnd.ms-opentype\"/><Default Extension=\"png\" ContentType=\"image/png\"/></Types>").into_bytes()),
        ("_rels/.rels".into(), format!("{HEAD}<Relationships xmlns=\"{ties}\"><Relationship Id=\"R1\" Type=\"{ms}/fixedrepresentation\" Target=\"/Sheets.fdseq\"/></Relationships>").into_bytes()),
        ("Sheets.fdseq".into(), format!("{HEAD}<FixedDocumentSequence xmlns=\"{ms}\"><DocumentReference Source=\"/Documents/1/Sheets.fdoc\"/></FixedDocumentSequence>").into_bytes()),
    ];
    let list: String = sizes.iter().enumerate().map(|(i, (w, h))| format!("<PageContent Source=\"Pages/{}.fpage\" Width=\"{w:.2}\" Height=\"{h:.2}\"/>", i + 1)).collect();
    parts.push(("Documents/1/Sheets.fdoc".into(), format!("{HEAD}<FixedDocument xmlns=\"{ms}\">{list}</FixedDocument>").into_bytes()));
    let letters = pages.iter().any(|p| p.2);
    for (i, (s, used, words)) in pages.into_iter().enumerate() {
        parts.push((format!("Documents/1/Pages/{}.fpage", i + 1), s.into_bytes()));
        let mut needs: Vec<String> = used.iter().map(|p| format!("/Resources/Picture{p}.png")).collect();
        if words {
            needs.push("/Resources/Letters.ttf".into());
        }
        if !needs.is_empty() {
            let l: String = needs.iter().enumerate().map(|(i, n)| format!("<Relationship Id=\"R{}\" Type=\"{ms}/required-resource\" Target=\"{n}\"/>", i + 1)).collect();
            parts.push((format!("Documents/1/Pages/_rels/{}.fpage.rels", i + 1), format!("{HEAD}<Relationships xmlns=\"{ties}\">{l}</Relationships>").into_bytes()));
        }
    }
    if letters {
        parts.push(("Resources/Letters.ttf".into(), LETTERS.to_vec()));
    }
    let mut l: Vec<_> = pics.into_iter().filter_map(|(id, p)| p.map(|p| (id, p.2))).collect();
    l.sort_by_key(|p| p.0);
    parts.extend(l.into_iter().map(|(id, p)| (format!("Resources/Picture{id}.png"), p)));
    pack(&parts)
}

// ---------- reading ----------

type M = [f64; 6];
/// First by `b`, then by `a`.
fn then(a: M, b: M) -> M {
    [b[0] * a[0] + b[1] * a[2], b[0] * a[1] + b[1] * a[3], b[2] * a[0] + b[3] * a[2], b[2] * a[1] + b[3] * a[3], b[4] * a[0] + b[5] * a[2] + a[4], b[4] * a[1] + b[5] * a[3] + a[5]]
}
fn on(m: &M, p: P2) -> P2 {
    p2(p.x * m[0] + p.y * m[2] + m[4], p.x * m[1] + p.y * m[3] + m[5])
}
fn numbers(s: &str) -> Vec<f64> {
    s.split(|c: char| c == ',' || c.is_whitespace()).filter_map(|x| x.parse().ok()).collect()
}
fn text(b: &[u8]) -> String {
    let wide = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
    match b {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ => String::from_utf8_lossy(b).trim_start_matches('\u{feff}').to_string(),
    }
}
/// One bend as short lines, from where the pen is.
fn bend(out: &mut Vec<P2>, a: P2, b: P2, c: P2) {
    let o = *out.last().unwrap_or(&a);
    for i in 1..=12 {
        let t = i as f64 / 12.0;
        let u = 1.0 - t;
        out.push(o * (u * u * u) + a * (3.0 * u * u * t) + b * (3.0 * u * t * t) + c * (t * t * t));
    }
}
/// Part of an ellipse, told by its two ends.
fn arc(out: &mut Vec<P2>, r: P2, turn: f64, large: bool, way: bool, to: P2) {
    let Some(from) = out.last().copied() else { return };
    let (mut rx, mut ry) = (r.x.abs(), r.y.abs());
    if rx < 1e-9 || ry < 1e-9 || from.dist(to) < 1e-9 {
        out.push(to);
        return;
    }
    let a = turn.to_radians();
    let h = ((from - to) * 0.5).rot(-a);
    let over = (h.x / rx).powi(2) + (h.y / ry).powi(2);
    if over > 1.0 {
        (rx, ry) = (rx * over.sqrt(), ry * over.sqrt());
    }
    let d = (rx * h.y).powi(2) + (ry * h.x).powi(2);
    let s = (((rx * ry).powi(2) - d).max(0.0) / d).sqrt() * if large == way { -1.0 } else { 1.0 };
    let c = p2(s * rx * h.y / ry, -s * ry * h.x / rx);
    let mid = c.rot(a) + (from + to) * 0.5;
    let ang = |p: P2| ((p.y - c.y) / ry).atan2((p.x - c.x) / rx);
    let (t0, t1) = (ang(h), ang(h * -1.0));
    let full = std::f64::consts::TAU;
    let sweep = if way { (t1 - t0).rem_euclid(full) } else { -(t0 - t1).rem_euclid(full) };
    let n = ((sweep.abs() / full * 36.0).ceil() as usize).max(2);
    out.extend((1..=n).map(|i| t0 + sweep * i as f64 / n as f64).map(|t| p2(rx * t.cos(), ry * t.sin()).rot(a) + mid));
}
/// The short way to write a shape: letters that move the pen, each with its numbers.
fn shape(s: &str) -> Vec<Vec<P2>> {
    let mut out: Vec<Vec<P2>> = vec![];
    let mut parts: Vec<(char, String)> = vec![];
    for c in s.chars() {
        if c.is_ascii_alphabetic() && c != 'e' && c != 'E' {
            parts.push((c, String::new()));
        } else if let Some(p) = parts.last_mut() {
            p.1.push(c);
        }
    }
    let mut last: Option<P2> = None;
    for (c, n) in parts {
        let n = numbers(&n);
        let rel = c.is_ascii_lowercase();
        let pen = out.last().and_then(|l| l.last()).copied().unwrap_or(p2(0.0, 0.0));
        let mut here = pen;
        let up = c.to_ascii_uppercase();
        if up == 'M' {
            for (i, q) in n.chunks_exact(2).enumerate() {
                let p = p2(q[0], q[1]) + if rel { here } else { p2(0.0, 0.0) };
                here = p;
                if i == 0 {
                    out.push(vec![p]);
                } else {
                    out.last_mut().unwrap().push(p);
                }
            }
            last = None;
            continue;
        }
        let Some(l) = out.last_mut() else { continue };
        let size = match up {
            'L' => 2,
            'H' | 'V' => 1,
            'C' => 6,
            'S' | 'Q' => 4,
            'A' => 7,
            'Z' => {
                let first = l[0];
                l.push(first);
                out.push(vec![first]);
                continue;
            }
            _ => continue,
        };
        for q in n.chunks_exact(size) {
            let o = if rel { here } else { p2(0.0, 0.0) };
            let at = |i: usize| p2(q[i], q[i + 1]) + o;
            let mut led = None;
            match up {
                'L' => l.push(at(0)),
                'H' => l.push(p2(q[0] + o.x, here.y)),
                'V' => l.push(p2(here.x, q[0] + o.y)),
                'C' => {
                    led = Some(at(2));
                    bend(l, at(0), at(2), at(4));
                }
                'S' => {
                    let a = last.map(|p| here * 2.0 - p).unwrap_or(here);
                    led = Some(at(0));
                    bend(l, a, at(0), at(2));
                }
                'Q' => bend(l, here.lerp(at(0), 2.0 / 3.0), at(2).lerp(at(0), 2.0 / 3.0), at(2)),
                _ => arc(l, p2(q[0], q[1]), q[2], q[3] != 0.0, q[4] != 0.0, at(5)),
            }
            last = led;
            here = *l.last().unwrap();
        }
    }
    out.retain(|l| l.len() > 1);
    out
}
/// The long way: figures with their pieces.
fn figures(t: &Tag) -> Vec<Vec<P2>> {
    let mut out: Vec<Vec<P2>> = t.kids.iter().filter(|k| !k.attr("Figures").is_empty()).flat_map(|k| shape(k.attr("Figures"))).collect();
    let mut l = vec![];
    t.all("PathFigure", &mut l);
    let pts = |s: &str| -> Vec<P2> { numbers(s).chunks_exact(2).map(|q| p2(q[0], q[1])).collect() };
    for f in l {
        let mut line = pts(f.attr("StartPoint"));
        if line.is_empty() {
            continue;
        }
        for k in &f.kids {
            match k.name.as_str() {
                "PolyLineSegment" => line.extend(pts(k.attr("Points"))),
                "PolyBezierSegment" => pts(k.attr("Points")).chunks_exact(3).for_each(|q| bend(&mut line, q[0], q[1], q[2])),
                "ArcSegment" => {
                    if let (Some(r), Some(to)) = (pts(k.attr("Size")).first(), pts(k.attr("Point")).first()) {
                        arc(&mut line, *r, k.attr("RotationAngle").parse().unwrap_or(0.0), k.attr("IsLargeArc") == "true", k.attr("SweepDirection") == "Clockwise", *to);
                    }
                }
                _ => {}
            }
        }
        if f.attr("IsClosed") == "true" {
            line.push(line[0]);
        }
        out.push(line);
    }
    out
}
type Words = (P2, f64, f64, String);
fn walk(t: &Tag, m: M, lines: &mut Vec<(P2, P2)>, words: &mut Vec<Words>) {
    for k in &t.kids {
        let mut turn = numbers(k.attr("RenderTransform"));
        if turn.len() != 6 {
            let mut l = vec![];
            k.kids.iter().filter(|c| c.name.ends_with(".RenderTransform")).for_each(|c| c.all("MatrixTransform", &mut l));
            turn = l.first().map(|t| numbers(t.attr("Matrix"))).unwrap_or_default();
        }
        let m = <M>::try_from(turn).map(|t| then(m, t)).unwrap_or(m);
        match k.name.as_str() {
            "Canvas" => walk(k, m, lines, words),
            "Path" => {
                let mut l = shape(k.attr("Data"));
                k.kids.iter().filter(|c| c.name == "Path.Data").for_each(|c| l.extend(figures(c)));
                l.iter().for_each(|l| lines.extend(l.windows(2).map(|w| (on(&m, w[0]), on(&m, w[1])))));
            }
            "Glyphs" => {
                let s = k.attr("UnicodeString");
                let n = |a: &str| k.attr(a).parse::<f64>().unwrap_or(0.0);
                let (o, size) = (p2(n("OriginX"), n("OriginY")), n("FontRenderingEmSize"));
                let (foot, top, along) = (on(&m, o), on(&m, o - p2(0.0, size * 0.93)), on(&m, o + p2(size, 0.0)));
                let s = s.strip_prefix("{}").unwrap_or(s);
                if !s.trim().is_empty() {
                    words.push((top, along.dist(foot), (along - foot).angle(), s.to_string()));
                }
            }
            _ => {}
        }
    }
}
/// The lines and words of one page, in feet on the paper; also how many pages there are.
pub fn read(b: &[u8], page: usize) -> Result<(Vec<(P2, P2)>, Vec<Words>, usize), String> {
    if b.starts_with(b"(DWF") {
        return crate::dwf_old::read(b, page);
    }
    let parts = unpack(b).ok_or("This is not a DWFx or XPS file.")?;
    // (a part can be cut into pieces that follow each other)
    let part = |name: &str| -> Option<String> {
        let name = name.trim_start_matches('/').to_lowercase();
        if let Some(d) = parts.get(&name) {
            return Some(text(d));
        }
        let mut all = vec![];
        for i in 0.. {
            let Some(d) = parts.get(&format!("{name}/[{i}].piece")).or_else(|| parts.get(&format!("{name}/[{i}].last.piece"))) else { break };
            all.extend(d);
        }
        (!all.is_empty()).then(|| text(&all))
    };
    // where a name in a part leads
    let lead = |from: &str, to: &str| -> String {
        let mut l: Vec<&str> = if to.starts_with('/') { vec![] } else { from.trim_start_matches('/').split('/').collect() };
        l.pop();
        for p in to.split('/').filter(|p| !p.is_empty() && *p != ".") {
            if p == ".." {
                l.pop();
            } else {
                l.push(p);
            }
        }
        l.join("/")
    };
    let start = part("_rels/.rels").ok_or("This file holds no pages.")?;
    let start = xml(&start);
    let (mut rels, mut docs, mut pages) = (vec![], vec![], vec![]);
    start.all("Relationship", &mut rels);
    for r in rels.iter().filter(|r| r.attr("Type").ends_with("/fixedrepresentation")) {
        let seq = lead("", r.attr("Target"));
        let t = xml(&part(&seq).unwrap_or_default());
        let mut l = vec![];
        t.all("DocumentReference", &mut l);
        docs.extend(l.iter().map(|d| lead(&seq, d.attr("Source"))));
    }
    for d in docs {
        let t = xml(&part(&d).unwrap_or_default());
        let mut l = vec![];
        t.all("PageContent", &mut l);
        pages.extend(l.iter().map(|p| lead(&d, p.attr("Source"))));
    }
    let at = pages.get(page).ok_or("That page is not in the file.")?;
    let t = xml(&part(at).ok_or("That page is missing in the file.")?);
    let t = if t.name == "FixedPage" { &t } else { t.kid("FixedPage").ok_or("That page cannot be read.")? };
    let h = t.attr("Height").parse::<f64>().unwrap_or(0.0);
    let k = 1.0 / PX;
    let (mut lines, mut words) = (vec![], vec![]);
    walk(t, [k, 0.0, 0.0, -k, 0.0, h * k], &mut lines, &mut words);
    lines.retain(|(a, b)| a.dist(*b) > 1e-5);
    let mut seen = std::collections::HashSet::new();
    lines.retain(|(a, b)| {
        let q = |p: &P2| ((p.x * 1e5).round() as i64, (p.y * 1e5).round() as i64);
        let (x, y) = (q(a), q(b));
        seen.insert(if x < y { (x, y) } else { (y, x) })
    });
    Ok((lines, words, pages.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheets_come_back() {
        let doc = Doc::sample();
        let mut sheets: Vec<View> = doc.views.iter().filter(|v| v.kind == ViewKind::Sheet).cloned().collect();
        sheets.push(doc.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone());
        let b = write(&doc, &sheets, &HashMap::new());
        if let Ok(to) = std::env::var("BIMCRAFT_DWF_OUT") {
            std::fs::write(to, &b).unwrap();
        }
        let last = sheets.len() - 1;
        let (lines, words, n) = read(&b, last).unwrap();
        assert_eq!(n, sheets.len());
        // at the scale of the plan, the drawing has its size again
        let v = &sheets[last];
        let (lo, hi) = prims_bbox(&view_prims(&doc, v, &Hide::default())).unwrap();
        let (mut a, mut z) = (p2(f64::MAX, f64::MAX), p2(f64::MIN, f64::MIN));
        for p in lines.iter().flat_map(|l| [l.0, l.1]) {
            (a, z) = (p2(a.x.min(p.x), a.y.min(p.y)), p2(z.x.max(p.x), z.y.max(p.y)));
        }
        let size = (z - a) * v.scale;
        assert!(size.x <= hi.x - lo.x + 0.1 && size.x > (hi.x - lo.x) * 0.8 && size.y <= hi.y - lo.y + 0.1, "{size:?} {:?}", hi - lo);
        assert!(words.iter().any(|w| w.3.contains("Kitchen") && w.2.abs() < 1e-6));
        assert!(read(&b, n).is_err() && read(b"(DWF V06.00)PK", 0).is_err() && read(b"nothing", 0).is_err());
    }
    #[test]
    fn every_way_to_draw_is_followed() {
        let l = shape("F1 M 0,0 L 10,0 v 5 h-10 z m 1,1 c 0,0 1,0 1,1 S 3,3 4,4 q 1,1 2,0 A 2,2 0 0 1 10,2");
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].len(), 5);
        assert!(l[0][2].dist(p2(10.0, 5.0)) < 1e-9 && l[0][3].dist(p2(0.0, 5.0)) < 1e-9);
        assert!(l[1].last().unwrap().dist(p2(10.0, 2.0)) < 1e-6);
        // half a circle stays at its distance
        let half = &shape("M -2,0 A 2,2 0 0 1 2,0")[0];
        assert!(half.iter().all(|p| (p.len() - 2.0).abs() < 1e-9) && half.iter().any(|p| p.y < -1.99));
    }
}
