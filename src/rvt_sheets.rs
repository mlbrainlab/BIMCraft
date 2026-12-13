//! Add-on to the reader in `rvt.rs`: what sits on the sheets of the original program's project
//! files (views placed on a sheet, and text notes). Own code, written from looking at the
//! records of sample files. Lengths are in feet; places on a sheet are measured on the paper.

use crate::rvt::{find_bytes, Layout, Record};

/// A view placed on a sheet.
#[derive(Clone, Debug, Default)]
pub struct RvtPlaced {
    pub sheet_id: i64,
    pub view_id: i64,
    /// where the view's own zero point lands on the paper (x, y from the sheet's zero)
    pub at: [f64; 2],
    /// where the view's title sits on the paper
    pub label: Option<[f64; 2]>,
}

/// A text note in a view or on a sheet.
#[derive(Clone, Debug, Default)]
pub struct RvtNote {
    pub view_id: i64,
    /// the top left corner of the note
    pub at: [f64; 2],
    /// the direction the lines of text run in
    pub along: [f64; 2],
    /// height of the whole box of text
    pub box_height: f64,
    /// width of the box (0 when not known)
    pub box_width: f64,
    /// letter height in points when the note's own formatting says so (0 otherwise)
    pub points: f64,
    pub text: String,
}

#[derive(Default)]
pub struct Sheets {
    pub placed: Vec<RvtPlaced>,
    pub notes: Vec<RvtNote>,
    found_placed: Vec<(i64, RvtPlaced)>,
    found_notes: Vec<(i64, RvtNote)>,
    classes: Option<(u16, u16)>,
}

/// The words of a formatted-text block ("{\rtf1 ...}"), and the letter size in points it asks
/// for (0 when it does not say).
pub fn plain_text(rtf: &[u8]) -> (String, f64) {
    let mut out = String::new();
    let mut points = 0.0;
    let mut i = 0;
    // groups that hold tables and hidden data, not words: skipped whole
    let mut skip_depth: Option<i32> = None;
    let mut depth = 0;
    let mut skip_after_unicode = 0;
    while i < rtf.len() {
        let c = rtf[i];
        match c {
            b'{' => {
                depth += 1;
                i += 1;
                if skip_depth.is_none() {
                    let rest = &rtf[i..];
                    if rest.starts_with(b"\\*") || rest.starts_with(b"\\fonttbl") || rest.starts_with(b"\\colortbl") || rest.starts_with(b"\\stylesheet") || rest.starts_with(b"\\info") || rest.starts_with(b"\\pict") {
                        skip_depth = Some(depth);
                    }
                }
            }
            b'}' => {
                if skip_depth == Some(depth) {
                    skip_depth = None;
                }
                depth -= 1;
                i += 1;
                if depth <= 0 {
                    break;
                }
            }
            b'\\' => {
                i += 1;
                let Some(&n) = rtf.get(i) else { break };
                if n == b'\\' || n == b'{' || n == b'}' {
                    if skip_depth.is_none() {
                        out.push(n as char);
                    }
                    i += 1;
                } else if n == b'\'' {
                    // one letter given as two hex digits (Western European code page)
                    let hex = rtf.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
                    i += 3;
                    if skip_after_unicode > 0 {
                        skip_after_unicode -= 1;
                    } else if let (Some(b), None) = (hex, skip_depth) {
                        out.push(b as char);
                    }
                } else if n.is_ascii_alphabetic() {
                    let start = i;
                    while i < rtf.len() && rtf[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word = &rtf[start..i];
                    let num_start = i;
                    if i < rtf.len() && (rtf[i] == b'-' || rtf[i].is_ascii_digit()) {
                        i += 1;
                        while i < rtf.len() && rtf[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                    let num: Option<i64> = std::str::from_utf8(&rtf[num_start..i]).ok().and_then(|s| s.parse().ok());
                    if i < rtf.len() && rtf[i] == b' ' {
                        i += 1;
                    }
                    if skip_depth.is_none() {
                        match word {
                            b"par" | b"line" => out.push('\n'),
                            b"tab" => out.push('\t'),
                            b"fs" => {
                                // half points
                                if let Some(n) = num.filter(|n| *n > 0 && *n < 2000) {
                                    if points == 0.0 {
                                        points = n as f64 / 2.0;
                                    }
                                }
                            }
                            b"u" => {
                                if let Some(n) = num {
                                    let code = if n < 0 { (n + 65536) as u32 } else { n as u32 };
                                    if let Some(ch) = char::from_u32(code) {
                                        out.push(ch);
                                    }
                                    skip_after_unicode = 1;
                                }
                            }
                            _ => {}
                        }
                    }
                } else {
                    // a one-sign command ("\~", "\-" and the like)
                    if n == b'~' && skip_depth.is_none() {
                        out.push(' ');
                    }
                    i += 1;
                }
            }
            b'\r' | b'\n' | 0 => i += 1,
            _ => {
                if skip_after_unicode > 0 {
                    skip_after_unicode -= 1;
                } else if skip_depth.is_none() && depth > 0 {
                    out.push(c as char);
                }
                i += 1;
            }
        }
    }
    let text = out.trim_end_matches(|c: char| c == '\n' || c == ' ').to_string();
    (text, points)
}

/// The formatted-text block inside a record, whether stored one byte or two bytes a letter.
fn formatted_text(data: &[u8]) -> Option<Vec<u8>> {
    if let Some(at) = find_bytes(data, b"{\\rtf") {
        let end = data[at..].iter().position(|b| *b == 0).map(|n| at + n).unwrap_or(data.len());
        return Some(data[at..end].to_vec());
    }
    let wide: Vec<u8> = b"{\\rtf".iter().flat_map(|b| [*b, 0]).collect();
    let at = find_bytes(data, &wide)?;
    let mut out = vec![];
    let mut i = at;
    while i + 1 < data.len() {
        let (lo, hi) = (data[i], data[i + 1]);
        if lo == 0 && hi == 0 {
            break;
        }
        out.push(if hi == 0 { lo } else { b'?' });
        i += 2;
    }
    Some(out)
}

impl Sheets {
    pub fn new() -> Sheets {
        Sheets::default()
    }

    pub fn take(&mut self, layout: &Layout, rec: &Record) {
        if self.classes.is_none() {
            self.classes = Some((layout.number("Viewport"), layout.number("TextNote")));
        }
        let Some((viewport, note)) = self.classes else { return };
        if rec.class == 0 || rec.header || (rec.class != viewport && rec.class != note) {
            return;
        }
        // the element's own fields come first, so they are usable even when something it
        // points at further on is stored in a way this reader does not know
        let (objs, _whole) = layout.graph(rec);
        let Some(e) = objs.first() else { return };
        if e.int("m_id") != Some(rec.id) || !e.own(false) {
            return;
        }
        let pair = |n: &str| e.nums(n, 3).filter(|v| v.iter().all(|x| x.is_finite() && x.abs() < 1000.0)).map(|v| [v[0], v[1]]);
        if rec.class == viewport {
            let (Some(sheet_id), Some(view_id), Some(at)) = (e.int("m_ownerDBViewId"), e.int("m_dbViewId"), pair("m_viewPosition")) else { return };
            if sheet_id <= 0 || view_id <= 0 {
                return;
            }
            let item = RvtPlaced { sheet_id, view_id, at, label: pair("m_labelOrigin") };
            match self.found_placed.iter_mut().find(|x| x.0 == rec.id) {
                Some(x) => x.1 = item,
                None => self.found_placed.push((rec.id, item)),
            }
        } else {
            let (Some(view_id), Some(at)) = (e.int("m_ownerDBViewId"), pair("m_orig")) else { return };
            let Some(block) = formatted_text(rec.data) else { return };
            let (text, points) = plain_text(&block);
            if text.trim().is_empty() || view_id <= 0 {
                return;
            }
            let along = pair("m_baseVec").filter(|v| (v[0] * v[0] + v[1] * v[1]) > 0.25).unwrap_or([1.0, 0.0]);
            let size = |n: &str| e.num(n).filter(|v| v.is_finite() && *v > 0.0 && *v < 100.0).unwrap_or(0.0);
            let item = RvtNote { view_id, at, along, box_height: size("m_height"), box_width: size("m_lineWidth").max(size("m_maxWidth")), points, text };
            match self.found_notes.iter_mut().find(|x| x.0 == rec.id) {
                Some(x) => x.1 = item,
                None => self.found_notes.push((rec.id, item)),
            }
        }
    }

    pub fn finish(&mut self) {
        self.placed = self.found_placed.drain(..).map(|x| x.1).collect();
        self.notes = self.found_notes.drain(..).map(|x| x.1).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn formatted_text_becomes_plain_words() {
        let (t, pts) = plain_text(b"{\\rtf1\\ansi{\\fonttbl{\\f0 Arial;}}{\\colortbl;\\red0\\green0\\blue0;}\\f0\\fs50 Project Location:\\par Line \\'e9 two\\u8364?\\par }");
        assert_eq!(t, "Project Location:\nLine \u{e9} two\u{20ac}");
        assert_eq!(pts, 25.0);
        assert_eq!(plain_text(b"").0, "");
        assert_eq!(plain_text(b"{\\rtf1 \\{a\\}").0, "{a}");
    }

    #[test]
    fn sample_sheets_hold_views_and_notes() {
        let hvac = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\Snowdon Towers Sample HVAC.rvt");
        if !hvac.exists() {
            return;
        }
        let mut s = Sheets::new();
        let f = crate::rvt::read_with(hvac, &mut |l, r| s.take(l, r)).unwrap();
        s.finish();
        assert!(s.placed.len() > 10, "{} placed views", s.placed.len());
        assert!(s.notes.len() > 5, "{} notes", s.notes.len());
        let cover = f.sheets.iter().find(|x| x.number == "M000").expect("cover sheet");
        if std::env::var("ATRIUM_SHOW").is_ok() {
            for p in s.placed.iter().filter(|p| p.sheet_id == cover.id) {
                let v = f.views.iter().find(|v| v.id == p.view_id);
                println!("placed {:?} at {:?} label {:?}", v.map(|v| (&v.name, &v.kind, v.scale, v.origin, v.right, v.up, v.toward)), p.at, p.label);
            }
            for n in s.notes.iter().filter(|n| n.view_id == cover.id) {
                println!("note at {:?} along {:?} box {} x {} pts {} {:?}", n.at, n.along, n.box_width, n.box_height, n.points, n.text);
            }
            let (mut hi_x, mut hi_y) = (0.0f64, 0.0f64);
            for p in &s.placed {
                hi_x = hi_x.max(p.at[0]);
                hi_y = hi_y.max(p.at[1]);
            }
            println!("largest placed position {} {}", hi_x, hi_y);
            let mut kinds: Vec<(String, usize)> = vec![];
            for v in f.views.iter().filter(|v| !v.template) {
                match kinds.iter_mut().find(|k| k.0 == v.kind) {
                    Some(k) => k.1 += 1,
                    None => kinds.push((v.kind.clone(), 1)),
                }
            }
            println!("views {:?} sheets {}", kinds, f.sheets.len());
            for v in f.views.iter().filter(|v| !v.template && v.kind != "floor plan" && v.kind != "ceiling plan").take(40) {
                println!("view {:?} {:?} 1:{} level {} toward {:?} up {:?}", v.name, v.kind, v.scale, v.level_id, v.toward, v.up);
            }
        }
        assert!(s.placed.iter().any(|p| p.sheet_id == cover.id));
        assert!(s.notes.iter().any(|n| n.view_id == cover.id && n.text.contains("Project")));
    }
}
