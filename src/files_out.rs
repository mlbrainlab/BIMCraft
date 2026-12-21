//! Writing drawings as PDF, the model as STL (for 3D printing) and the building as IFC (the
//! open format building programs exchange). Own code, written from the published formats.
use crate::geom::*;
use crate::model::*;
use crate::render::*;
use crate::units::*;
use std::collections::HashMap;
use std::io::Write;

/// Points (1/72 inch) in a foot of paper.
const PT: f64 = 864.0;
/// Empty border around a drawing that is not a sheet (10 mm).
const BORDER: f64 = 10.0 / 304.8;

// ---------- PDF ----------

/// The letters of exported drawings: Instrument Sans at its normal weight, with the signs it
/// lacks taken from Inter (made by make-letters.py). PDFs carry them inside.
pub const LETTERS: &[u8] = include_bytes!("../assets/fonts/InstrumentSans-Export.ttf");

/// The letter a byte stands for in the code PDF text uses here (WinAnsi), as `letter` writes it.
fn from_letter(b: u8) -> char {
    const HIGH: [char; 32] = ['€', ' ', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', ' ', 'Ž', ' ', ' ', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', ' ', 'ž', 'Ÿ'];
    if (0x80..0xa0).contains(&b) { HIGH[(b - 0x80) as usize] } else { b as char }
}

/// The font objects of a PDF: the font, what it is like, and the font file itself.
fn put_letters(f: &mut Pdf, font: usize) -> [f64; 224] {
    use ab_glyph::Font;
    let (about, file) = (f.new_number(), f.new_number());
    let mut wide = [500.0; 224];
    let Ok(g) = ab_glyph::FontRef::try_from_slice(LETTERS) else { return wide };
    let em = g.units_per_em().unwrap_or(1000.0) as f64;
    for (i, w) in wide.iter_mut().enumerate() {
        *w = g.h_advance_unscaled(g.glyph_id(from_letter(i as u8 + 32))) as f64 * 1000.0 / em;
    }
    let k = |v: f32| (v as f64 * 1000.0 / em).round();
    let cap = g.outline(g.glyph_id('H')).map_or(700.0, |o| k(o.bounds.max.y));
    // the outer box of all the letters, from the font's own heading
    let bbox = table(LETTERS, b"head").filter(|h| h.len() >= 44).map(|h| [36, 38, 40, 42].map(|o| k(i16::from_be_bytes([h[o], h[o + 1]]) as f32))).unwrap_or([-500.0, -300.0, 1500.0, 1000.0]);
    let widths: Vec<String> = wide.iter().map(|w| format!("{}", w.round())).collect();
    f.put(font, format!("<< /Type /Font /Subtype /TrueType /BaseFont /InstrumentSans-Regular /FirstChar 32 /LastChar 255 /Widths [{}] /Encoding /WinAnsiEncoding /FontDescriptor {about} 0 R >>", widths.join(" ")).as_bytes());
    f.put(
        about,
        format!("<< /Type /FontDescriptor /FontName /InstrumentSans-Regular /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {cap} /StemV 80 /FontFile2 {file} 0 R >>", bbox[0], bbox[1], bbox[2], bbox[3], k(g.ascent_unscaled()), k(g.descent_unscaled())).as_bytes(),
    );
    f.put_packed(file, &format!("/Length1 {}", LETTERS.len()), LETTERS);
    wide
}

/// A table of a font file, by its name.
fn table<'a>(font: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let n = u16::from_be_bytes([*font.get(4)?, *font.get(5)?]) as usize;
    (0..n).find_map(|i| {
        let r = font.get(12 + i * 16..28 + i * 16)?;
        let at = u32::from_be_bytes([r[8], r[9], r[10], r[11]]) as usize;
        let len = u32::from_be_bytes([r[12], r[13], r[14], r[15]]) as usize;
        (&r[..4] == tag).then(|| font.get(at..at + len)).flatten()
    })
}

/// A letter in the code PDF text uses here (WinAnsi); a question mark for one it does not have.
fn letter(c: char) -> u8 {
    match c {
        ' '..='~' | '\u{a0}'..='\u{ff}' => c as u32 as u8,
        '€' => 0x80,
        '…' => 0x85,
        '‘' | '′' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' | '″' => 0x94,
        '•' => 0x95,
        '–' | '‐' | '‑' | '−' => 0x96,
        '—' => 0x97,
        '™' => 0x99,
        '⌀' => 0xd8,
        '\t' => b' ',
        _ => b'?',
    }
}

struct Pdf {
    out: Vec<u8>,
    at: Vec<usize>,
}
impl Pdf {
    fn new_number(&mut self) -> usize {
        self.at.push(0);
        self.at.len()
    }
    fn put(&mut self, n: usize, body: &[u8]) {
        self.at[n - 1] = self.out.len();
        self.out.extend(format!("{} 0 obj\n", n).as_bytes());
        self.out.extend(body);
        self.out.extend(b"\nendobj\n");
    }
    fn put_packed(&mut self, n: usize, about: &str, data: &[u8]) {
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
        let packed = z.write_all(data).and_then(|_| z.finish()).unwrap_or_default();
        let mut body = format!("<< {} /Filter /FlateDecode /Length {} >>\nstream\n", about, packed.len()).into_bytes();
        body.extend(&packed);
        body.extend(b"\nendstream");
        self.put(n, &body);
    }
}

/// Drawings as one PDF, a page each, at their own scale: a sheet fills its page, any other
/// drawing gets a page as large as it needs.
pub fn pdf(doc: &Doc, views: &[View], hides: &HashMap<Id, Hide>) -> Vec<u8> {
    let mut f = Pdf { out: b"%PDF-1.5\n%\xe2\xe3\xcf\xd3\n".to_vec(), at: vec![] };
    let (catalog, tree, font) = (f.new_number(), f.new_number(), f.new_number());
    let widths = put_letters(&mut f, font);
    let mut pages = vec![];
    let mut pictures: HashMap<Id, Option<usize>> = HashMap::new();
    for v in views {
        let prims = view_prims(doc, v, hides.get(&v.id).unwrap_or(&Hide::default()));
        // from the drawing's feet to points on the page
        let (lo, size, mut k) = if v.kind == ViewKind::Sheet {
            let (w, h) = sheet_paper(doc, v);
            (p2(0.0, 0.0), p2(w, h), PT)
        } else {
            let (lo, hi) = prims_bbox(&prims).unwrap_or((p2(0.0, 0.0), p2(1.0, 1.0)));
            // (a schedule is laid out in paper sizes already)
            let scale = if v.kind == ViewKind::Schedule { 1.0 } else { v.scale.max(1.0) };
            let b = BORDER * scale;
            (lo - p2(b, b), hi - lo + p2(b * 2.0, b * 2.0), PT / scale)
        };
        // (a page can be at most 200 inches long)
        let long = size.x.max(size.y) * k;
        if long > 14400.0 {
            k *= 14400.0 / long;
        }
        let at = |p: P2| ((p.x - lo.x) * k, (p.y - lo.y) * k);
        let mut s = String::from("1 J 1 j\n");
        let mut used: Vec<(Id, usize)> = vec![];
        let mut fades: Vec<u8> = vec![];
        let path = |pts: &[P2], closed: bool| {
            let mut t = String::new();
            for (i, p) in pts.iter().enumerate() {
                let (x, y) = at(*p);
                t += &format!("{:.2} {:.2} {} ", x, y, if i == 0 { "m" } else { "l" });
            }
            if closed {
                t += "h ";
            }
            t
        };
        let rgb = |c: [u8; 3]| format!("{:.3} {:.3} {:.3}", c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0);
        let mut last = String::new();
        for p in &prims {
            let fill = p.fill.filter(|f| f[3] > 0);
            let mut setup = String::new();
            if p.pen > 0 {
                setup += &format!("{} RG {:.2} w {} ", rgb(p.color), pen_mm(p.pen) * 72.0 / 25.4, if p.dash { "[5 3] 0 d" } else { "[] 0 d" });
            }
            let body = match &p.shape {
                Shape::Line(a, b) if p.pen > 0 => format!("{}S", path(&[*a, *b], false)),
                Shape::Open(pts) if p.pen > 0 && pts.len() > 1 => format!("{}S", path(pts, false)),
                Shape::Poly(pts) if pts.len() > 2 => {
                    let how = match (fill, p.pen > 0) {
                        (Some(_), true) => "B",
                        // a surface made of many pieces: a hairline of its own colour closes the seams
                        // (not a white one: it would eat into the lines around it)
                        (Some(c), false) if c[3] >= 250 && c[..3].iter().any(|x| *x < 225) => {
                            setup += &format!("{} RG 0.30 w [] 0 d ", rgb([c[0], c[1], c[2]]));
                            "B"
                        }
                        (Some(_), false) => "f",
                        (None, true) => "S",
                        _ => continue,
                    };
                    format!("{}{}", path(pts, true), how)
                }
                Shape::Circle(c, r) => {
                    let how = match (fill.is_some(), p.pen > 0) {
                        (true, true) => "B",
                        (true, false) => "f",
                        (false, true) => "S",
                        _ => continue,
                    };
                    // four curves make a circle
                    let ((x, y), r) = (at(*c), r * k);
                    let q = r * 0.552_284_75;
                    format!(
                        "{:.2} {:.2} m {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c h {}",
                        x + r, y, x + r, y + q, x + q, y + r, x, y + r, x - q, y + r, x - r, y + q, x - r, y, x - r, y - q, x - q, y - r, x, y - r, x + q, y - r, x + r, y - q, x + r, y, how
                    )
                }
                Shape::Text { p: q, s: text, h, center, rot, align } => {
                    let size = h * k;
                    let lines: Vec<Vec<u8>> = text.split('\n').map(|l| l.chars().map(letter).collect()).collect();
                    let wide = |l: &[u8]| l.iter().map(|b| widths.get((*b as usize).wrapping_sub(32)).copied().unwrap_or(500.0)).sum::<f64>() * size / 1000.0;
                    let block = lines.iter().map(|l| wide(l)).fold(0.0, f64::max);
                    let (x, y) = at(*q);
                    let (sn, cs) = rot.sin_cos();
                    let mut t = format!("{} rg BT /F1 {:.2} Tf ", rgb(p.color), size);
                    for (i, l) in lines.iter().enumerate().filter(|l| !l.1.is_empty()) {
                        let dx = if *center { -wide(l) * 0.5 } else { -block * 0.5 * (*align).min(2) as f64 };
                        let top = if *center { lines.len() as f64 * 0.56 * size } else { 0.0 };
                        let dy = top - (0.93 + 1.12 * i as f64) * size;
                        t += &format!("{:.4} {:.4} {:.4} {:.4} {:.2} {:.2} Tm <", cs, sn, -sn, cs, x + dx * cs - dy * sn, y + dx * sn + dy * cs);
                        l.iter().for_each(|b| t += &format!("{:02x}", b));
                        t += "> Tj ";
                    }
                    s += &t;
                    s += "ET\n";
                    last.clear();
                    continue;
                }
                Shape::Image { p: q, w, h, rot, pic } => {
                    let n = match pictures.get(pic) {
                        Some(n) => *n,
                        None => {
                            let n = picture(&mut f, doc, *pic);
                            pictures.insert(*pic, n);
                            n
                        }
                    };
                    let Some(n) = n else { continue };
                    if !used.iter().any(|u| u.0 == *pic) {
                        used.push((*pic, n));
                    }
                    let ((x, y), (w, h)) = (at(*q), (w * k, h * k));
                    let (sn, cs) = rot.sin_cos();
                    let (ox, oy) = (x - (w * cs - h * sn) * 0.5, y - (w * sn + h * cs) * 0.5);
                    s += &format!("q {:.3} {:.3} {:.3} {:.3} {:.2} {:.2} cm /P{} Do Q\n", w * cs, w * sn, -h * sn, h * cs, ox, oy, n);
                    continue;
                }
                _ => continue,
            };
            if let Some(c) = fill {
                setup += &format!("{} rg ", rgb([c[0], c[1], c[2]]));
            }
            let fade = fill.map(|c| c[3]).filter(|a| *a < 250);
            if let Some(a) = fade {
                if !fades.contains(&a) {
                    fades.push(a);
                }
                s += &format!("q /A{} gs {}{} Q\n", a, setup, body);
                last.clear();
                continue;
            }
            // (pens and colours are only written when they change)
            if setup != last {
                s += &setup;
                last = setup;
            }
            s += &body;
            s.push('\n');
        }
        let (content, page) = (f.new_number(), f.new_number());
        f.put_packed(content, "", s.as_bytes());
        let pics: String = used.iter().map(|u| format!("/P{} {} 0 R ", u.1, u.1)).collect();
        let states: String = fades.iter().map(|a| format!("/A{} << /ca {:.3} >> ", a, *a as f64 / 255.0)).collect();
        let body = format!(
            "<< /Type /Page /Parent {} 0 R /MediaBox [0 0 {:.2} {:.2}] /Contents {} 0 R /Resources << /Font << /F1 {} 0 R >> /XObject << {}>> /ExtGState << {}>> >> >>",
            tree, size.x * k, size.y * k, content, font, pics, states
        );
        f.put(page, body.as_bytes());
        pages.push(page);
    }
    let kids: String = pages.iter().map(|p| format!("{} 0 R ", p)).collect();
    f.put(tree, format!("<< /Type /Pages /Kids [ {}] /Count {} >>", kids, pages.len()).as_bytes());
    f.put(catalog, format!("<< /Type /Catalog /Pages {} 0 R >>", tree).as_bytes());
    let table = f.out.len();
    let mut end = format!("xref\n0 {}\n0000000000 65535 f \n", f.at.len() + 1);
    for a in &f.at {
        end += &format!("{:010} 00000 n \n", a);
    }
    end += &format!("trailer\n<< /Size {} /Root {} 0 R >>\nstartxref\n{}\n%%EOF\n", f.at.len() + 1, catalog, table);
    f.out.extend(end.as_bytes());
    f.out
}

/// Stores a picture of the project in the file; what is see-through in it stays so.
fn picture(f: &mut Pdf, doc: &Doc, id: Id) -> Option<usize> {
    let pic = doc.pictures.iter().find(|p| p.id == id)?;
    let img = image::load_from_memory(&from_base64(&pic.png)).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let colors: Vec<u8> = img.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let cover: Vec<u8> = img.pixels().map(|p| p[3]).collect();
    let mask = f.new_number();
    f.put_packed(mask, &format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8", w, h), &cover);
    let n = f.new_number();
    f.put_packed(n, &format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask {} 0 R", w, h, mask), &colors);
    Some(n)
}

// ---------- 3D ----------

/// A face cut into triangles that keep its way round.
pub fn triangles(pts: &[[f64; 3]]) -> Vec<[[f64; 3]; 3]> {
    if pts.len() < 3 {
        return vec![];
    }
    if pts.len() == 3 {
        return vec![[pts[0], pts[1], pts[2]]];
    }
    let mut n = [0.0f64; 3];
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        for k in 0..3 {
            let (u, v) = ((k + 1) % 3, (k + 2) % 3);
            n[k] += (a[u] - b[u]) * (a[v] + b[v]);
        }
    }
    // looked at along the axis it faces most, from outside
    let k = (0..3).max_by(|a, b| n[*a].abs().partial_cmp(&n[*b].abs()).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(2);
    let (u, v) = if n[k] >= 0.0 { ((k + 1) % 3, (k + 2) % 3) } else { ((k + 2) % 3, (k + 1) % 3) };
    let flat: Vec<P2> = pts.iter().map(|p| p2(p[u], p[v])).collect();
    triangulate(&flat).into_iter().map(|t| [pts[t[0]], pts[t[1]], pts[t[2]]]).collect()
}

/// The model as an STL file (the short, binary kind), in millimetres or inches.
pub fn stl(doc: &Doc) -> Vec<u8> {
    let k = if doc.units == UnitSys::Metric { 304.8 } else { 12.0 };
    let all: Vec<[[f64; 3]; 3]> = all_faces(doc).iter().flat_map(|f| triangles(&f.pts)).collect();
    let mut out = vec![b' '; 80];
    let head = b"BIMCraft model";
    out[..head.len()].copy_from_slice(head);
    out.extend((all.len() as u32).to_le_bytes());
    for t in all {
        let (a, b, c) = (t[0], t[1], t[2]);
        let (p, q) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let n = [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        n.iter().for_each(|x| out.extend(((x / l) as f32).to_le_bytes()));
        t.iter().flatten().for_each(|x| out.extend(((x * k) as f32).to_le_bytes()));
        out.extend([0, 0]);
    }
    out
}

// ---------- IFC ----------

/// Words the way the format wants them: quotes doubled, other than plain letters by number.
fn words(s: &str) -> String {
    let mut out = String::from("'");
    let mut far = false;
    for u in s.encode_utf16() {
        let plain = (32..127).contains(&u);
        if plain == far {
            out += if plain { "\\X0\\" } else { "\\X2\\" };
            far = !plain;
        }
        match u {
            39 => out += "''",
            92 => out += "\\\\",
            _ if plain => out.push(u as u8 as char),
            _ => out += &format!("{:04X}", u),
        }
    }
    if far {
        out += "\\X0\\";
    }
    out + "'"
}

/// A lasting 22-letter name for a thing of the project: the same each time it is written.
fn lasting_id(project: &str, what: &str, id: Id) -> String {
    const ABC: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";
    let hash = |start: u128| format!("{}|{}|{}", project, what, id).bytes().fold(start, |h, b| (h ^ b as u128).wrapping_mul(0x0000000001000000000000000000013B));
    let mut n = hash(0x6c62272e07bb014262b821756295c58d);
    let mut s = vec![0u8; 22];
    for c in s.iter_mut().rev() {
        *c = ABC[(n & 63) as usize];
        n >>= 6;
    }
    String::from_utf8(s).unwrap_or_default()
}

/// Today's date and time (world time) as "2026-01-31T12:00:00".
/// Writes a file only the person can read (on Windows, the folder of their own settings keeps
/// others out already). It is made so from the start, and narrowed if it was there before.
pub fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        o.mode(0o600);
        let f = o.open(path)?;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        let mut f = f;
        return f.write_all(bytes);
    }
    #[allow(unreachable_code)]
    o.open(path)?.write_all(bytes)
}
/// Writes the bytes into a new file beside `path` that nothing else had made (a name of its
/// own, never a file or link already there), and gives its place, for renaming over `path`.
pub fn write_beside(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<std::path::PathBuf> {
    use std::io::Write;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    for _ in 0..20 {
        let draw = std::collections::hash_map::RandomState::new();
        let n = std::hash::BuildHasher::hash_one(&draw, (&name, std::process::id()));
        let t = path.with_file_name(format!(".{name}.{n:016x}.part"));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&t) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
                    drop(f);
                    let _ = std::fs::remove_file(&t);
                    return Err(e);
                }
                return Ok(t);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("no free name for a new file"))
}
pub fn now_text() -> String {
    time_text(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64)
}
/// Seconds since 1970 (world time) as "2026-01-31T12:00:00".
pub fn time_text(t: i64) -> String {
    let (days, secs) = (t / 86400, t % 86400);
    // days since 1970 to a date, by whole 400-year rounds
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let d = z.rem_euclid(146_097);
    let y = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let day = d - (365 * y + y / 4 - y / 100);
    let m = (5 * day + 2) / 153;
    let (month, year) = (if m < 10 { m + 3 } else { m - 9 }, y + era * 400);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", year + (month <= 2) as i64, month, day - (153 * m + 2) / 5 + 1, secs / 3600, secs / 60 % 60, secs % 60)
}

/// What an element is called in the exchange format, and what comes after its tag.
fn ifc_class(doc: &Doc, e: &Element) -> (&'static str, String) {
    use Kind::*;
    let size = || format!("{:.4},{:.4},", e.h * 0.3048, e.w * 0.3048);
    let (class, rest) = match e.kind {
        Wall => ("IFCWALL", ".STANDARD."),
        CurtainWall => ("IFCCURTAINWALL", "$"),
        Door => return ("IFCDOOR", size() + ".DOOR.,$,$"),
        Window => return ("IFCWINDOW", size() + ".WINDOW.,$,$"),
        Floor if doc.find_type(Floor, &e.ty).map(|t| t.name.contains("Foundation")).unwrap_or(false) => ("IFCSLAB", ".BASESLAB."),
        Floor => ("IFCSLAB", ".FLOOR."),
        Roof => ("IFCROOF", "$"),
        Ceiling => ("IFCCOVERING", ".CEILING."),
        Column | StructColumn => ("IFCCOLUMN", ".COLUMN."),
        Beam => ("IFCBEAM", ".BEAM."),
        Brace => ("IFCMEMBER", ".BRACE."),
        Foundation => ("IFCFOOTING", ".PAD_FOOTING."),
        WallFooting => ("IFCFOOTING", ".STRIP_FOOTING."),
        Stair => ("IFCSTAIR", "$"),
        Ramp => ("IFCRAMP", "$"),
        Railing => ("IFCRAILING", "$"),
        Furniture => ("IFCFURNITURE", "$"),
        Plumbing => ("IFCSANITARYTERMINAL", "$"),
        MechEquip => ("IFCUNITARYEQUIPMENT", "$"),
        AirTerminal => ("IFCAIRTERMINAL", "$"),
        Sprinkler => ("IFCFIRESUPPRESSIONTERMINAL", ".SPRINKLER."),
        Light => ("IFCLIGHTFIXTURE", "$"),
        ElecFixture => ("IFCOUTLET", "$"),
        ElecEquip => ("IFCELECTRICDISTRIBUTIONBOARD", "$"),
        Duct => ("IFCDUCTSEGMENT", "$"),
        Pipe => ("IFCPIPESEGMENT", "$"),
        CableTray => ("IFCCABLECARRIERSEGMENT", ".CABLETRAYSEGMENT."),
        Conduit => ("IFCCABLECARRIERSEGMENT", ".CONDUITSEGMENT."),
        Topo => ("IFCGEOGRAPHICELEMENT", ".TERRAIN."),
        _ => ("IFCBUILDINGELEMENTPROXY", "$"),
    };
    (class, rest.to_string())
}

struct Ifc {
    out: String,
    n: usize,
}
impl Ifc {
    fn add(&mut self, text: String) -> usize {
        self.n += 1;
        self.out += &format!("#{}={};\n", self.n, text);
        self.n
    }
}
fn list(ids: &[usize]) -> String {
    ids.iter().map(|i| format!("#{}", i)).collect::<Vec<_>>().join(",")
}

/// The building as an IFC4 file: levels, rooms and every building element with its shape,
/// colour, type name and mark. Lengths in metres.
pub fn ifc(doc: &Doc) -> String {
    const M: f64 = 0.3048;
    let name = &doc.info.name;
    let guid = |what: &str, id: Id| lasting_id(name, what, id);
    let mut f = Ifc { out: String::new(), n: 0 };
    let zero = f.add("IFCCARTESIANPOINT((0.,0.,0.))".into());
    let axes = f.add(format!("IFCAXIS2PLACEMENT3D(#{},$,$)", zero));
    let context = f.add(format!("IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#{},$)", axes));
    let body = f.add(format!("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,#{},$,.MODEL_VIEW.,$)", context));
    let units = [("LENGTHUNIT", "METRE"), ("AREAUNIT", "SQUARE_METRE"), ("VOLUMEUNIT", "CUBIC_METRE"), ("PLANEANGLEUNIT", "RADIAN")].map(|(a, b)| f.add(format!("IFCSIUNIT(*,.{}.,$,.{}.)", a, b)));
    let units = f.add(format!("IFCUNITASSIGNMENT(({}))", list(&units)));
    let project = f.add(format!("IFCPROJECT('{}',$,{},$,$,{},{},(#{}),#{})", guid("project", 0), words(&doc.info.number), words(name), words(&doc.info.status), context, units));
    let place = f.add(format!("IFCLOCALPLACEMENT($,#{})", axes));
    let site = f.add(format!("IFCSITE('{}',$,'Site',{},$,#{},$,$,.ELEMENT.,$,$,$,$,$)", guid("site", 0), words(&doc.info.address), place));
    let place = f.add(format!("IFCLOCALPLACEMENT(#{},#{})", place, axes));
    let building = f.add(format!("IFCBUILDING('{}',$,{},$,$,#{},$,$,.ELEMENT.,$,$,$)", guid("building", 0), words(name), place));
    f.add(format!("IFCRELAGGREGATES('{}',$,$,$,#{},(#{}))", guid("in project", 0), project, site));
    f.add(format!("IFCRELAGGREGATES('{}',$,$,$,#{},(#{}))", guid("in site", 0), site, building));
    let mut styles: HashMap<([u8; 3], u8), usize> = HashMap::new();
    let mut storeys = vec![];
    for l in &doc.levels {
        let up = f.add(format!("IFCCARTESIANPOINT((0.,0.,{:.5}))", l.elev * M));
        let ax = f.add(format!("IFCAXIS2PLACEMENT3D(#{},$,$)", up));
        let here = f.add(format!("IFCLOCALPLACEMENT(#{},#{})", place, ax));
        let storey = f.add(format!("IFCBUILDINGSTOREY('{}',$,{},$,$,#{},$,$,.ELEMENT.,{:.5})", guid("level", l.id), words(&l.name), here, l.elev * M));
        storeys.push(storey);
        let (mut things, mut rooms) = (vec![], vec![]);
        for e in doc.elems.iter().filter(|e| !e.linked && !e.demolished && e.gone == 0 && !e.kind.is_anno()) {
            // (a door stands on the level of its wall)
            let level = if e.kind.geo() == Geo::Hosted { e.host.and_then(|h| doc.get(h)).map(|h| h.level).unwrap_or(e.level) } else { e.level };
            let level = if doc.level(level).is_some() { level } else { doc.levels[0].id };
            if level != l.id {
                continue;
            }
            if e.kind == Kind::Room {
                let Some(mut p) = doc.room_poly(e).filter(|p| p.len() >= 3) else { continue };
                p = ccw(p);
                let pts: Vec<String> = p.iter().map(|q| format!("({:.5},{:.5})", q.x * M, q.y * M)).collect();
                let pts = f.add(format!("IFCCARTESIANPOINTLIST2D(({}))", pts.join(",")));
                let edge: Vec<String> = (1..=p.len()).chain([1]).map(|i| i.to_string()).collect();
                let edge = f.add(format!("IFCINDEXEDPOLYCURVE(#{},(IFCLINEINDEX(({}))),.F.)", pts, edge.join(",")));
                let area = f.add(format!("IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#{})", edge));
                let up = f.add("IFCDIRECTION((0.,0.,1.))".into());
                let (z0, z1) = doc.z_range(e);
                let high = if z1 - z0 > 0.1 { z1 - z0 } else { 8.0 };
                let solid = f.add(format!("IFCEXTRUDEDAREASOLID(#{},#{},#{},{:.5})", area, axes, up, high * M));
                let rep = f.add(format!("IFCSHAPEREPRESENTATION(#{},'Body','SweptSolid',(#{}))", body, solid));
                let rep = f.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{}))", rep));
                let at = f.add(format!("IFCLOCALPLACEMENT(#{},#{})", here, axes));
                rooms.push(f.add(format!("IFCSPACE('{}',$,{},$,$,#{},#{},{},.ELEMENT.,.INTERNAL.,$)", guid("element", e.id), words(&e.mark), at, rep, words(&e.text))));
                continue;
            }
            // the faces of one colour make one body
            let faces = elem_geometry(doc, e).1;
            let mut looks: Vec<([u8; 3], u8)> = vec![];
            for x in &faces {
                if !looks.contains(&(x.color, x.alpha)) {
                    looks.push((x.color, x.alpha));
                }
            }
            let mut bodies = vec![];
            for look in looks {
                let mut points: Vec<String> = vec![];
                let mut known: HashMap<[i64; 3], usize> = HashMap::new();
                let mut sides = vec![];
                for x in faces.iter().filter(|x| (x.color, x.alpha) == look) {
                    let mut ring: Vec<usize> = vec![];
                    for p in &x.pts {
                        let q = [p[0] * M, p[1] * M, (p[2] - l.elev) * M];
                        let key = q.map(|v| (v * 1e5).round() as i64);
                        let i = *known.entry(key).or_insert_with(|| {
                            points.push(format!("({:.5},{:.5},{:.5})", q[0], q[1], q[2]));
                            points.len()
                        });
                        if ring.last() != Some(&i) {
                            ring.push(i);
                        }
                    }
                    while ring.len() > 1 && ring.first() == ring.last() {
                        ring.pop();
                    }
                    if ring.len() >= 3 {
                        sides.push(ring);
                    }
                }
                if sides.is_empty() {
                    continue;
                }
                let pts = f.add(format!("IFCCARTESIANPOINTLIST3D(({}))", points.join(",")));
                let sides: Vec<usize> = sides.iter().map(|r| f.add(format!("IFCINDEXEDPOLYGONALFACE(({}))", r.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")))).collect();
                let set = f.add(format!("IFCPOLYGONALFACESET(#{},$,({}),$)", pts, list(&sides)));
                let style = *styles.entry(look).or_insert_with(|| {
                    let c = look.0.map(|x| x as f64 / 255.0);
                    let c = f.add(format!("IFCCOLOURRGB($,{:.4},{:.4},{:.4})", c[0], c[1], c[2]));
                    let s = f.add(format!("IFCSURFACESTYLERENDERING(#{},{:.3},$,$,$,$,$,$,.NOTDEFINED.)", c, 1.0 - look.1 as f64 / 255.0));
                    f.add(format!("IFCSURFACESTYLE($,.BOTH.,(#{}))", s))
                });
                f.add(format!("IFCSTYLEDITEM(#{},(#{}),$)", set, style));
                bodies.push(set);
            }
            if bodies.is_empty() {
                continue;
            }
            let rep = f.add(format!("IFCSHAPEREPRESENTATION(#{},'Body','Tessellation',({}))", body, list(&bodies)));
            let rep = f.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{}))", rep));
            let at = f.add(format!("IFCLOCALPLACEMENT(#{},#{})", here, axes));
            let (class, rest) = ifc_class(doc, e);
            let called = if e.mark.is_empty() { e.ty.clone() } else { format!("{} {}", e.ty, e.mark) };
            let note = if e.comments.is_empty() { "$".to_string() } else { words(&e.comments) };
            things.push(f.add(format!("{}('{}',$,{},{},{},#{},#{},'{}',{})", class, guid("element", e.id), words(&called), note, words(&e.ty), at, rep, e.id, rest)));
        }
        if !things.is_empty() {
            f.add(format!("IFCRELCONTAINEDINSPATIALSTRUCTURE('{}',$,$,$,({}),#{})", guid("on level", l.id), list(&things), storey));
        }
        if !rooms.is_empty() {
            f.add(format!("IFCRELAGGREGATES('{}',$,$,$,#{},({}))", guid("rooms of level", l.id), storey, list(&rooms)));
        }
    }
    f.add(format!("IFCRELAGGREGATES('{}',$,$,$,#{},({}))", guid("in building", 0), building, list(&storeys)));
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition [ReferenceView_V1.2]'),'2;1');\nFILE_NAME({},'{}',({}),(''),'BIMCraft','BIMCraft','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n",
        words(&format!("{}.ifc", name)), now_text(), words(&doc.info.author), f.out
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The values between the outer brackets of one line of an IFC file.
    fn values(line: &str) -> Vec<String> {
        let inner = &line[line.find('(').unwrap() + 1..line.rfind(')').unwrap()];
        let (mut out, mut now, mut deep, mut quoted) = (vec![], String::new(), 0, false);
        for c in inner.chars() {
            match c {
                '\'' => quoted = !quoted,
                '(' if !quoted => deep += 1,
                ')' if !quoted => deep -= 1,
                ',' if !quoted && deep == 0 => {
                    out.push(std::mem::take(&mut now));
                    continue;
                }
                _ => {}
            }
            now.push(c);
        }
        assert!(deep == 0 && !quoted, "{line}");
        out.push(now);
        out
    }

    #[test]
    fn ifc_files_hold_together() {
        let mut d = Doc::sample();
        d.info.name = "Haus Nº 1 'Süd'".into();
        let text = ifc(&d);
        // (how many values the published format gives each kind of line)
        let want = [("IFCWALL", 9), ("IFCDOOR", 13), ("IFCWINDOW", 13), ("IFCSLAB", 9), ("IFCROOF", 9), ("IFCSTAIR", 9), ("IFCFURNITURE", 9), ("IFCSPACE", 11), ("IFCSITE", 14), ("IFCBUILDING", 12), ("IFCBUILDINGSTOREY", 10), ("IFCPROJECT", 9), ("IFCPOLYGONALFACESET", 4), ("IFCSURFACESTYLERENDERING", 9), ("IFCRELCONTAINEDINSPATIALSTRUCTURE", 6), ("IFCRELAGGREGATES", 6), ("IFCGEOMETRICREPRESENTATIONSUBCONTEXT", 10), ("IFCSTYLEDITEM", 3)];
        let mut counts: HashMap<String, usize> = HashMap::new();
        let mut names = std::collections::HashSet::new();
        let mut known = 0usize;
        for line in text.lines().filter(|l| l.starts_with('#')) {
            let (n, rest) = line[1..].split_once('=').unwrap();
            known += 1;
            assert_eq!(n.parse::<usize>().unwrap(), known);
            let class = rest[..rest.find('(').unwrap()].to_string();
            let vals = values(rest);
            if let Some(w) = want.iter().find(|w| w.0 == class) {
                assert_eq!(vals.len(), w.1, "{line}");
            }
            // every line only points at lines before it
            let mut quoted = false;
            let mut num = String::new();
            for c in rest.chars().chain([' ']) {
                if c == '\'' {
                    quoted = !quoted;
                }
                if !num.is_empty() {
                    if c.is_ascii_digit() {
                        num.push(c);
                        continue;
                    }
                    assert!(num[1..].parse::<usize>().unwrap() < known, "{line}");
                    num.clear();
                }
                if c == '#' && !quoted {
                    num.push(c);
                }
            }
            if vals[0].len() == 24 && vals[0].starts_with('\'') {
                assert!(names.insert(vals[0].clone()) && vals[0].as_bytes()[1] <= b'3', "{line}");
            }
            *counts.entry(class).or_default() += 1;
        }
        let of = |k: Kind| d.elems.iter().filter(|e| e.kind == k).count();
        assert!(counts["IFCWALL"] == of(Kind::Wall) && counts["IFCDOOR"] == of(Kind::Door) && counts["IFCWINDOW"] == of(Kind::Window) && counts["IFCSPACE"] == of(Kind::Room) && counts["IFCBUILDINGSTOREY"] == d.levels.len(), "{counts:?}");
        assert!(text.contains("Haus N\\X2\\00BA\\X0\\ 1 ''S\\X2\\00FC\\X0\\d''"));
        // written again, everything keeps its lasting name
        assert_eq!(text.lines().filter(|l| l.starts_with('#')).collect::<Vec<_>>(), ifc(&d).lines().filter(|l| l.starts_with('#')).collect::<Vec<_>>());
    }

    #[test]
    fn stl_files_hold_the_whole_model() {
        let d = Doc::sample();
        let s = stl(&d);
        let n = u32::from_le_bytes([s[80], s[81], s[82], s[83]]) as usize;
        assert!(n > 100 && s.len() == 84 + n * 50);
        // a flat square with a notch: the triangles cover its area and face the same way
        let t = triangles(&[[0.0, 0.0, 5.0], [4.0, 0.0, 5.0], [4.0, 4.0, 5.0], [2.0, 1.0, 5.0], [0.0, 4.0, 5.0]]);
        let area: f64 = t.iter().map(|t| ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])) * 0.5).sum();
        assert!((area - 10.0).abs() < 1e-9 && t.len() == 3, "{area}");
    }

    #[test]
    fn pdf_files_hold_together() {
        let d = Doc::sample();
        let views: Vec<View> = d.views.iter().filter(|v| matches!(v.kind, ViewKind::Sheet | ViewKind::Plan | ViewKind::ThreeD | ViewKind::Schedule)).cloned().collect();
        let f = pdf(&d, &views, &HashMap::new());
        let text = String::from_utf8_lossy(&f).to_string();
        assert!(text.starts_with("%PDF-1.5") && text.ends_with("%%EOF\n") && text.contains(&format!("/Count {}", views.len())));
        // the table at the end says where each part begins
        let find = |hay: &[u8], what: &[u8]| hay.windows(what.len()).rposition(|w| w == what).unwrap();
        let start = find(&f, b"startxref\n") + 10;
        let table: usize = std::str::from_utf8(&f[start..]).unwrap().lines().next().unwrap().parse().unwrap();
        let lines: Vec<&str> = std::str::from_utf8(&f[table..]).unwrap().lines().collect();
        assert_eq!(lines[0], "xref");
        for (i, l) in lines[3..].iter().take_while(|l| l.ends_with(" n ")).enumerate() {
            let at: usize = l[..10].parse().unwrap();
            assert!(f[at..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "{i}");
        }
        // an A1 sheet is 841 by 594 mm
        assert!(text.contains("/MediaBox [0 0 2383.94 1683.78]"), "{:?}", text.match_indices("/MediaBox").map(|m| &text[m.0..m.0 + 40]).collect::<Vec<_>>());
        // the letters go inside, with the widths of their own letters: the ² of m² among them
        assert!(text.contains("/Subtype /TrueType /BaseFont /InstrumentSans-Regular") && text.contains("/FontFile2"));
        let mut g = Pdf { out: vec![], at: vec![] };
        let n = g.new_number();
        let wide = put_letters(&mut g, n);
        assert!(wide[(letter('²') - 32) as usize] > 100.0 && wide[(letter('m') - 32) as usize] > wide[(letter('i') - 32) as usize]);
        if let Ok(to) = std::env::var("BIMCRAFT_WRITE") {
            std::fs::write(format!("{to}/sample.pdf"), &f).unwrap();
            std::fs::write(format!("{to}/sample.ifc"), ifc(&d)).unwrap();
        }
    }
}
