//! Add-on to the reader in `rvt.rs`: what sits on the sheets and in the drawings of the original
//! program's project files: views placed on a sheet, text notes and labels, drawn lines,
//! pictures, placed schedules, title blocks, crop boxes, linked files and the project's details.
//! Own code, written from looking at the records of sample files. Lengths are in feet; places
//! on a sheet are measured on the paper.

use crate::rvt::{find_bytes, Layout, Obj, Record, Val};
use std::collections::BTreeMap;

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

/// A text note or a label, in a view, on a sheet or inside a family (a title block, say).
#[derive(Clone, Debug, Default)]
pub struct RvtNote {
    /// the note's own number in the file
    pub id: i64,
    pub view_id: i64,
    /// the family it is part of (-1 when it stands in the project itself)
    pub family_id: i64,
    /// the top corner the text hangs from: left, middle or right, as `align` says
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
    /// 0 left, 1 middle, 2 right
    pub align: u8,
    /// the note's flags as stored (which corner it hangs from is in here)
    pub flags: i64,
    /// true for a label: its text is a stand-in for a value of the project or the sheet
    pub label: bool,
}

/// A drawn line or arc that belongs to one view, a sheet or a family. Arcs come as a row of
/// points.
#[derive(Clone, Debug, Default)]
pub struct RvtLine {
    pub view_id: i64,
    pub family_id: i64,
    pub pts: Vec<[f64; 2]>,
}

/// A picture placed in a view, on a sheet or inside a family.
#[derive(Clone, Debug, Default)]
pub struct RvtPicture {
    pub view_id: i64,
    pub family_id: i64,
    /// its middle
    pub at: [f64; 2],
    pub along: [f64; 2],
    pub width: f64,
    pub height: f64,
    /// which stored picture it shows (see `Sheets::pixels`)
    pub pixels_id: i64,
}

/// A schedule placed on a sheet; `at` is its top left corner.
#[derive(Clone, Debug, Default)]
pub struct RvtPlacedSchedule {
    pub sheet_id: i64,
    pub schedule_id: i64,
    pub at: [f64; 2],
}

/// The box a view is cropped to: a zero point, the view's right and up directions, and how
/// far the box reaches along each (low and high).
#[derive(Clone, Debug, Default)]
pub struct RvtCrop {
    pub view_id: i64,
    pub origin: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub lo: [f64; 2],
    pub hi: [f64; 2],
}

/// A family placed in a view or on a sheet (a title block, a stamp).
#[derive(Clone, Debug, Default)]
pub struct RvtInstance {
    pub view_id: i64,
    /// the family this one sits inside (-1 for one placed in the project)
    pub family_id: i64,
    pub symbol_id: i64,
    pub at: [f64; 2],
    pub along: [f64; 2],
    pub title_block: bool,
}

/// Another project file shown inside this one.
#[derive(Clone, Debug, Default)]
pub struct RvtLink {
    pub name: String,
    /// the linked file's name, without its folder
    pub file: String,
    pub origin: [f64; 3],
    pub x: [f64; 3],
    pub y: [f64; 3],
}

/// A schedule the way the file sets it up: what it lists and its columns. (The values in
/// its rows are not kept in the file; the original works them out from the elements.)
#[derive(Debug, Clone)]
pub struct RvtSchedule {
    pub id: i64,
    pub name: String,
    /// the category of the things it lists
    pub category: i64,
    /// its columns in order
    pub cols: Vec<RvtScheduleCol>,
    /// the columns its rows are sorted by, the most important first
    pub sort: Vec<RvtScheduleSort>,
    pub filters: Vec<RvtScheduleFilter>,
    /// one row for every element; when off, elements that agree in all the sorted columns
    /// share a row
    pub itemized: bool,
    /// the area scheme whose areas it lists, -1 for none
    pub scheme_id: i64,
    /// a row for each material of each element rather than for the element itself
    pub by_material: bool,
    /// a last row for the whole schedule: its title ("" for none) and whether it counts
    pub grand_total: Option<(String, bool)>,
    /// how many rows the body of the table had when the original last showed it (headings
    /// and the empty row under them included)
    pub shown_rows: usize,
    /// the phase of work the schedule shows (the phase's own number in the file), -1 for none
    pub phase_id: i64,
    /// the heading rows the original last showed: column and words of each filled cell
    pub head_rows: Vec<Vec<(usize, String)>>,
}

#[derive(Debug, Clone)]
pub struct RvtScheduleCol {
    pub heading: String,
    /// the number of the value shown
    pub value: i64,
    /// kept out of sight (still used for sorting and filters)
    pub hidden: bool,
    /// its numbers are added up in total rows and in shared rows
    pub totals: bool,
    /// for a worked-out column: its formula, and what the result measures
    pub formula: Option<(crate::model::Formula, String)>,
}

/// A formula the way the file keeps it: one object for each sum, number, column and
/// function. None when it holds something whose meaning is not known.
fn formula_of(objs: &[Obj], at: usize, column_of: &dyn Fn(&Obj) -> Option<usize>, deep: usize) -> Option<crate::model::Formula> {
    use crate::model::Formula;
    let o = objs.get(at).filter(|_| deep < 40)?;
    let part = |name: &str| o.link(name).and_then(|i| formula_of(objs, i, column_of, deep + 1)).map(Box::new);
    if let Some(op) = o.int("m_binaryOperator") {
        let sign = match op {
            1 => '+',
            2 => '-',
            3 => '*',
            4 => '/',
            _ => return None,
        };
        return Some(Formula::Sum(sign, part("m_pLeftSubexpression")?, part("m_pRightSubexpression")?));
    }
    if let Some(function) = o.int("m_function") {
        let inner = part("m_subexpressions")?;
        return match function {
            18 => Some(Formula::Round(inner)),
            19 => Some(Formula::RoundUp(inner)),
            20 => Some(Formula::RoundDown(inner)),
            _ => None,
        };
    }
    if o.get("m_fieldId").is_some() {
        return column_of(o).map(Formula::Column);
    }
    if let Some(x) = o.num("m_value") {
        return Some(Formula::Number(x));
    }
    part("m_pSubexpression").filter(|_| o.get("m_unaryOperator").is_none()).map(|b| *b)
}

#[derive(Debug, Clone)]
pub struct RvtScheduleSort {
    /// the column's place in `cols`
    pub col: usize,
    /// what marks a new group: 2 a heading row, 4 a total row, 16 an empty row between
    /// groups, 32 and 64 the group's name and count in the total row
    pub grouping: i64,
    pub downwards: bool,
}

#[derive(Debug, Clone)]
pub struct RvtScheduleFilter {
    /// the column's place in `cols`, when it could be told
    pub col: Option<usize>,
    /// how the value is compared: 2 equal, 3 not equal, 8 contains, 9 does not contain,
    /// 10 begins with, 13 does not end with (others in between by their order)
    pub how: i64,
    pub value: RvtFilterValue,
}

/// A boundary line of an area plan. It runs along the middle of its wall; `shifts` says how
/// far to its right each stretch of it counts (from, to as parts of its length, then feet).
#[derive(Debug, Clone)]
pub struct RvtAreaLine {
    pub scheme_id: i64,
    pub level_id: i64,
    pub pts: Vec<[f64; 2]>,
    pub shifts: Vec<[f64; 3]>,
}

#[derive(Debug, Clone)]
pub enum RvtFilterValue {
    Words(String),
    Whole(i64),
    Number(f64),
    Element(i64),
    Unknown,
}

#[derive(Default)]
pub struct Sheets {
    /// every schedule's set-up
    pub lists: Vec<RvtSchedule>,
    found_lists: BTreeMap<i64, RvtSchedule>,
    pub placed: Vec<RvtPlaced>,
    pub notes: Vec<RvtNote>,
    pub lines: Vec<RvtLine>,
    /// the boundary lines of area plans
    pub area_lines: Vec<RvtAreaLine>,
    found_area_lines: BTreeMap<i64, RvtAreaLine>,
    pub pictures: Vec<RvtPicture>,
    /// stored pictures: id, name and the picture file's bytes (a TIFF file)
    pub pixels: Vec<(i64, String, Vec<u8>)>,
    pub schedules: Vec<RvtPlacedSchedule>,
    pub crops: Vec<RvtCrop>,
    pub instances: Vec<RvtInstance>,
    pub links: Vec<RvtLink>,
    /// the ids of all families, lowest first; a family's parts have ids between its own and
    /// the next family's
    pub families: Vec<i64>,
    /// the project's details: the number of each detail and its words
    pub project: Vec<(i64, String)>,
    found_placed: BTreeMap<i64, RvtPlaced>,
    found_notes: BTreeMap<i64, RvtNote>,
    /// the number of the element that holds the project's details
    pub project_id: i64,
    found_lines: BTreeMap<i64, Option<RvtLine>>,
    /// picture, the id of its symbol, the two scales
    found_pictures: BTreeMap<i64, (RvtPicture, i64, f64, f64)>,
    /// symbol id -> width, height, holder id
    found_symbols: BTreeMap<i64, (f64, f64, i64)>,
    found_pixels: BTreeMap<i64, (String, Vec<u8>)>,
    found_schedules: BTreeMap<i64, RvtPlacedSchedule>,
    found_crops: BTreeMap<i64, Option<RvtCrop>>,
    found_instances: BTreeMap<i64, RvtInstance>,
    /// link, symbol id
    found_links: BTreeMap<i64, (RvtLink, i64)>,
    found_link_files: BTreeMap<i64, String>,
    /// the line style that is never drawn
    invisible: Option<i64>,
    classes: Option<Classes>,
}

struct Classes {
    viewport: u16,
    note: u16,
    label: u16,
    curve: u16,
    line: u16,
    arc: u16,
    picture: u16,
    picture_symbol: u16,
    picture_holder: u16,
    schedule: u16,
    viewer: u16,
    viewer3d: u16,
    instance: u16,
    title_block: u16,
    family: u16,
    link: u16,
    link_symbol: u16,
    project: u16,
    drafting: u16,
    schedule_view: u16,
    schema: u16,
}

/// The words of a formatted-text block ("{\rtf1 ...}"), and the letter size in points it asks
/// for (0 when it does not say).
pub fn plain_text(rtf: &[u8]) -> (String, f64) {
    let (letters, points) = letters(rtf);
    let text: String = letters.iter().map(|l| l.0).collect();
    (text.trim_end_matches(['\n', ' ']).to_string(), points)
}

/// The letters 0x80 to 0x9F of the Western code page, which differ from the plain Latin ones.
const WESTERN: &str = "\u{20ac}\u{81}\u{201a}\u{192}\u{201e}\u{2026}\u{2020}\u{2021}\u{2c6}\u{2030}\u{160}\u{2039}\u{152}\u{8d}\u{17d}\u{8f}\u{90}\u{2018}\u{2019}\u{201c}\u{201d}\u{2022}\u{2013}\u{2014}\u{2dc}\u{2122}\u{161}\u{203a}\u{153}\u{9d}\u{17e}\u{178}";
fn western(b: u8) -> char {
    if (0x80..0xA0).contains(&b) { WESTERN.chars().nth(b as usize - 0x80).unwrap_or(b as char) } else { b as char }
}

/// Every letter of a formatted-text block with the bytes it stands in (from, up to), and the
/// letter size in points.
pub fn letters(rtf: &[u8]) -> (Vec<(char, usize, usize)>, f64) {
    let mut out: Vec<(char, usize, usize)> = vec![];
    let mut points = 0.0;
    let mut i = 0;
    // groups that hold tables and hidden data, not words: skipped whole
    let mut skip_depth: Option<i32> = None;
    let mut depth = 0;
    let mut skip_after_unicode = 0;
    while i < rtf.len() {
        let c = rtf[i];
        // (the letter before ends where this piece starts)
        if let Some(l) = out.last_mut().filter(|l| l.2 == 0) {
            l.2 = i;
        }
        let from = i;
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
                        out.push((n as char, from, 0));
                    }
                    i += 1;
                } else if n == b'\'' {
                    // one letter given as two hex digits (Western European code page)
                    let hex = rtf.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
                    i += 3;
                    if skip_after_unicode > 0 {
                        skip_after_unicode -= 1;
                        if let Some(l) = out.last_mut() {
                            l.2 = 0;
                        }
                    } else if let (Some(b), None) = (hex, skip_depth) {
                        out.push((western(b), from, 0));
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
                            b"par" | b"line" => out.push(('\n', from, 0)),
                            b"tab" => out.push(('\t', from, 0)),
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
                                        out.push((ch, from, 0));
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
                        out.push((' ', from, 0));
                    }
                    i += 1;
                }
            }
            b'\r' | b'\n' | 0 => i += 1,
            _ => {
                if skip_after_unicode > 0 {
                    skip_after_unicode -= 1;
                    if let Some(l) = out.last_mut() {
                        l.2 = 0;
                    }
                } else if skip_depth.is_none() && depth > 0 {
                    out.push((western(c), from, 0));
                }
                i += 1;
            }
        }
    }
    if let Some(l) = out.last_mut().filter(|l| l.2 == 0) {
        l.2 = i.min(rtf.len());
    }
    (out, points)
}

/// The formatted-text block inside a record, whether stored one byte or two bytes a letter.
pub fn formatted_text(data: &[u8]) -> Option<Vec<u8>> {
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

fn xy(v: &[f64]) -> [f64; 2] {
    [v[0], v[1]]
}
fn xyz(v: &[f64]) -> [f64; 3] {
    [v[0], v[1], v[2]]
}
fn sane(v: &[f64], limit: f64) -> bool {
    v.iter().all(|x| x.is_finite() && x.abs() < limit)
}

/// Text stored two bytes a letter that ends in `ending`, found anywhere in a record: the
/// letters before the ending, back to the first sign that is not part of a file name.
fn file_name_ending(data: &[u8], ending: &str) -> Option<String> {
    let wide: Vec<u8> = ending.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let at = find_bytes(data, &wide)?;
    let mut start = at;
    while start >= 2 {
        let c = u16::from_le_bytes([data[start - 2], data[start - 1]]);
        let ch = char::from_u32(c as u32)?;
        if c < 32 || c > 0x2fff || "\\/:*?\"<>|".contains(ch) {
            break;
        }
        start -= 2;
    }
    let units: Vec<u16> = data[start..at + wide.len()].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let name = String::from_utf16(&units).ok()?;
    if name.len() > ending.len() { Some(name) } else { None }
}

/// The project's details: each is the detail's number (a negative number of eight bytes), the
/// count of letters and the letters, two bytes each.
fn details(data: &[u8]) -> Vec<(i64, String)> {
    let mut out = vec![];
    let mut i = 0;
    while i + 12 <= data.len() {
        let id = i64::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3], data[i + 4], data[i + 5], data[i + 6], data[i + 7]]);
        let n = u32::from_le_bytes([data[i + 8], data[i + 9], data[i + 10], data[i + 11]]) as usize;
        if (-2_000_000..-1_000_000).contains(&id) && n < 2000 && i + 12 + n * 2 <= data.len() {
            let units: Vec<u16> = data[i + 12..i + 12 + n * 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            if let Ok(text) = String::from_utf16(&units) {
                if text.chars().all(|c| !c.is_control() || c == '\r' || c == '\n') {
                    out.push((id, text.replace('\r', "")));
                    i += 12 + n * 2;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

impl Sheets {
    pub fn new() -> Sheets {
        Sheets::default()
    }

    pub fn take(&mut self, layout: &Layout, rec: &Record) {
        if self.classes.is_none() {
            let n = |name: &str| layout.number(name);
            self.classes = Some(Classes {
                viewport: n("Viewport"),
                note: n("TextNote"),
                label: n("TagNote"),
                curve: n("CurveElem"),
                line: n("GLine"),
                arc: n("GArc"),
                picture: n("ImageInstance"),
                picture_symbol: n("ImageSymbol"),
                picture_holder: n("ImageHolder"),
                schedule: n("ScheduleInstance"),
                viewer: n("Viewer"),
                viewer3d: n("Viewer3d"),
                instance: n("FamilyInstance"),
                title_block: n("FamInstTitleBlock"),
                family: n("Family"),
                link: n("RvtLinkInstance"),
                link_symbol: n("RvtLinkSymbol"),
                project: n("ProjectInfo"),
                drafting: n("DBViewDrafting"),
                schedule_view: n("DBViewSchedule"),
                schema: n("ScheduleSchema"),
            });
        }
        let Some(c) = self.classes.as_ref() else { return };
        let k = rec.class;
        if k == 0 || rec.header {
            return;
        }
        let known = [c.viewport, c.note, c.label, c.curve, c.picture, c.picture_symbol, c.picture_holder, c.schedule, c.viewer, c.viewer3d, c.instance, c.family, c.link, c.link_symbol, c.project, c.drafting, c.schedule_view];
        if !known.contains(&k) {
            return;
        }
        if k == c.family {
            if !self.families.contains(&rec.id) {
                self.families.push(rec.id);
            }
            return;
        }
        if k == c.link_symbol {
            if let Some(name) = file_name_ending(rec.data, ".rvt") {
                self.found_link_files.insert(rec.id, name);
            }
            return;
        }
        if k == c.project {
            let found = details(rec.data);
            if !found.is_empty() {
                self.project_id = rec.id;
                self.project = found;
            }
            return;
        }
        if k == c.drafting && self.invisible.is_some() {
            return;
        }
        // the element's own fields come first, so they are usable even when something it
        // points at further on is stored in a way this reader does not know
        let (objs, _whole) = layout.graph(rec);
        let Some(e) = objs.first() else { return };
        if k == c.drafting {
            self.invisible = objs.iter().find_map(|o| o.int("m_invisibleGStyleId")).filter(|i| *i > 0);
            return;
        }
        if k == c.schedule_view {
            // a schedule's set-up: the category it lists, its columns and how it is sorted
            if e.int("m_id") != Some(rec.id) {
                return;
            }
            let Some(schema) = e.link("m_pSchema").and_then(|i| objs.get(i)).filter(|o| o.class == c.schema).or_else(|| objs.iter().find(|o| o.class == c.schema)) else { return };
            let (Some(name), Some(category)) = (e.text("m_viewName"), schema.int("m_categoryId")) else { return };
            let fields: Vec<&Obj> = schema.links.iter().filter(|(n, _)| n == "m_pFields").filter_map(|(_, i)| objs.get(*i)).collect();
            let mut cols: Vec<RvtScheduleCol> = fields
                .iter()
                .map(|f| RvtScheduleCol {
                    heading: f.text("m_columnHeading").unwrap_or("").to_string(),
                    value: f.int("m_paramElemId").unwrap_or(-1),
                    hidden: f.flag("m_hidden"),
                    totals: f.int("m_displayType").unwrap_or(0) != 0,
                    formula: None,
                })
                .collect();
            let n_cols = cols.len();
            // each column has a number of its own; sorting and filters name columns by that number
            let numbers: Vec<i64> = match schema.get("m_fieldIds") {
                Some(Val::Rows(rows)) => rows.iter().filter_map(|r| r.iter().find_map(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None })).collect(),
                _ => vec![],
            };
            let column_of = |o: &Obj| -> Option<usize> {
                let number = o.get("m_fieldId").and_then(|v| match v {
                    Val::Int(i) => Some(*i),
                    Val::Rows(rows) => rows.first().and_then(|r| r.iter().find_map(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None })),
                    _ => None,
                })?;
                if numbers.len() != n_cols {
                    return None;
                }
                numbers.iter().position(|x| *x == number)
            };
            // worked-out columns
            for (col, f) in cols.iter_mut().zip(&fields) {
                let Some(formula) = f.link("m_pExpression").and_then(|i| formula_of(&objs, i, &column_of, 0)) else { continue };
                let def = f.link("m_pParamDef").and_then(|i| objs.get(i));
                let kind = def.and_then(|d| d.text("m_specTypeId")).unwrap_or("").to_string();
                let measure = if def.map(|d| d.get("m_lowBound").is_some()).unwrap_or(false) {
                    "whole"
                } else if kind.contains(":length-") {
                    "length"
                } else if kind.contains(":area-") {
                    "area"
                } else if kind.contains(":volume-") {
                    "volume"
                } else {
                    "number"
                };
                col.formula = Some((formula, measure.to_string()));
            }
            let mut sort = vec![];
            for by in schema.links.iter().filter(|(n, _)| n == "m_sortFieldArr").filter_map(|(_, i)| objs.get(*i)) {
                if let Some(at) = column_of(by) {
                    sort.push(RvtScheduleSort { col: at, grouping: by.int("m_groupingFlags").unwrap_or(0), downwards: by.int("m_sortOrder").unwrap_or(0) != 0 });
                }
            }
            // filters: a column, a way of comparing and a value (words, a whole number, a
            // number or an element)
            let mut filters = vec![];
            for by in schema.links.iter().filter(|(n, _)| n == "m_filterArr").filter_map(|(_, i)| objs.get(*i)) {
                let value = match (by.part("m_value", "m_storageType"), by.part("m_value", "m_str"), by.part("m_value", "m_int"), by.part("m_value", "m_dbl"), by.part("m_value", "m_elemId")) {
                    (Some(Val::Int(3)), Some(Val::Text(t)), ..) => RvtFilterValue::Words(t.clone()),
                    (Some(Val::Int(1)), _, Some(Val::Int(i)), ..) => RvtFilterValue::Whole(*i),
                    (Some(Val::Int(2)), _, _, Some(Val::Num(x)), _) => RvtFilterValue::Number(*x),
                    (Some(Val::Int(4)), _, _, _, Some(Val::Int(id))) => RvtFilterValue::Element(*id),
                    _ => RvtFilterValue::Unknown,
                };
                filters.push(RvtScheduleFilter { col: column_of(by), how: by.int("m_filterType").unwrap_or(-1), value });
            }
            let grand_total = match (schema.flag("m_showGrandTotal"), schema.flag("m_showGrandTotalTitle"), schema.flag("m_showGrandTotalCount")) {
                (false, ..) => None,
                (true, title, count) => Some((if title { schema.text("m_grandTotalTitle").unwrap_or("").to_string() } else { String::new() }, count)),
            };
            let itemized = schema.flag("m_bInstanceSchedule");
            // the table the original last showed: how many rows its body had (headings and
            // the empty row under them included)
            // the phase is among the view's own settings: setting -1012102, an element's number
            let phase_id = objs
                .iter()
                .filter_map(|o| match o.get("m_paramSet") {
                    Some(Val::Rows(rows)) => rows.iter().find_map(|row| {
                        let id = row.iter().find(|(k, _)| k == "m_paramId").and_then(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None });
                        let value = row.iter().find(|(k, _)| k == "m_value").and_then(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None });
                        if id == Some(-1012102) { value } else { None }
                    }),
                    _ => None,
                })
                .next()
                .unwrap_or(-1);
            let shown_rows = objs.iter().filter(|o| o.links.iter().any(|(n, _)| n == "m_tableCells") && o.int("m_index") == Some(1)).map(|sec| sec.links.iter().filter(|(n, _)| n == "m_rows").count()).next().unwrap_or(0);
            // the heading rows the original last showed (down to the first empty row): titles
            // above groups of columns are only kept here
            let head_rows: Vec<Vec<(usize, String)>> = objs
                .iter()
                .filter(|o| o.links.iter().any(|(n, _)| n == "m_tableCells") && o.int("m_index") == Some(1))
                .take(1)
                .flat_map(|sec| sec.links.iter().filter(|(n, _)| n == "m_tableCells").filter_map(|(_, i)| objs.get(*i)))
                .map(|row| row.links.iter().filter(|(n, _)| n == "m_arrCells").filter_map(|(_, i)| objs.get(*i)).filter_map(|o| Some((o.int("m_column")?.max(0) as usize, o.text("m_text").filter(|t| !t.is_empty())?.to_string()))).collect::<Vec<_>>())
                .take_while(|cells| !cells.is_empty())
                .take(6)
                .collect();
            if std::env::var("BIMCRAFT_STUDY_SCHED").is_ok() && category != -2006070 {
                let flags: Vec<String> = schema.vals.iter().filter_map(|(k, v)| if let Val::Flag(b) = v { Some(format!("{}={}", k.trim_start_matches("m_"), *b as u8)) } else { None }).collect();
                println!("SCHED {:?} cat {} room-filter {:?} flags {}", name, category, schema.int("m_roomScheduleFilter"), flags.join(" "));
                for (n, i) in schema.links.iter().filter(|(n, _)| n == "m_sortFieldArr" || n == "m_filterArr") {
                    if let Some(o) = objs.get(*i) {
                        println!("   {} {:?}", n, o.vals.iter().filter(|(_, v)| !matches!(v, Val::Other)).collect::<Vec<_>>());
                    }
                }
                println!("   field numbers {:?} headings {:?}", numbers, cols.iter().zip(fields.iter()).map(|(c, f)| (c.heading.as_str(), c.value, c.hidden, f.int("m_displayType"))).collect::<Vec<_>>());
                for sec in objs.iter().filter(|o| o.links.iter().any(|(n, _)| n == "m_tableCells")) {
                    let rows = sec.links.iter().filter(|(n, _)| n == "m_rows").count();
                    let texts: Vec<String> = sec
                        .links
                        .iter()
                        .filter(|(n, _)| n == "m_tableCells")
                        .filter_map(|(_, i)| objs.get(*i))
                        .enumerate()
                        .map(|(r, row)| {
                            let cells: Vec<String> = row.links.iter().filter(|(n, _)| n == "m_arrCells").filter_map(|(_, i)| objs.get(*i)).filter_map(|o| o.text("m_text").filter(|t| !t.is_empty()).map(|t| format!("{}:{}", o.int("m_column").unwrap_or(0), t))).collect();
                            format!("r{}[{}]", r, cells.join("|"))
                        })
                        .take(400)
                        .collect();
                    println!("   section {:?}: {} rows, {} columns; words {}", sec.int("m_index"), rows, sec.links.iter().filter(|(n, _)| n == "m_cols").count(), if sec.int("m_index") == Some(1) { texts.join(" ") } else { String::new() });
                }
            }
            self.found_lists.insert(rec.id, RvtSchedule { id: rec.id, name: name.to_string(), category, cols, sort, filters, itemized, by_material: schema.flag("m_bMaterialSchedule"), scheme_id: schema.int("m_areaSchemeId").unwrap_or(-1), grand_total, shown_rows, phase_id, head_rows });
            return;
        }
        if e.int("m_id") != Some(rec.id) || !e.own(true) {
            return;
        }
        let family_id = e.int("m_famId").unwrap_or(-1);
        let view_id = e.int("m_ownerDBViewId").unwrap_or(-1);
        let pair = |o: &Obj, n: &str| o.nums(n, 3).filter(|v| sane(v, 100_000.0)).map(xy);
        if k == c.viewport {
            let (Some(view), Some(at)) = (e.int("m_dbViewId"), pair(e, "m_viewPosition")) else { return };
            if view_id <= 0 || view <= 0 || family_id != -1 {
                return;
            }
            self.found_placed.insert(rec.id, RvtPlaced { sheet_id: view_id, view_id: view, at, label: pair(e, "m_labelOrigin") });
        } else if k == c.note || k == c.label {
            let Some(at) = pair(e, "m_orig") else { return };
            let (text, points) = if k == c.note {
                let Some(block) = formatted_text(rec.data) else { return };
                plain_text(&block)
            } else {
                let mut words = String::new();
                if let Some(Val::Rows(rows)) = e.get("m_arrTextFragments") {
                    for row in rows {
                        if let Some((_, Val::Text(t))) = row.iter().find(|(n, _)| n == "m_text") {
                            words += t;
                        }
                    }
                }
                (words, 0.0)
            };
            if text.trim().is_empty() || view_id <= 0 {
                return;
            }
            let along = pair(e, "m_baseVec").filter(|v| (v[0] * v[0] + v[1] * v[1]) > 0.25).unwrap_or([1.0, 0.0]);
            let size = |n: &str| e.num(n).filter(|v| v.is_finite() && *v > 0.0 && *v < 100.0).unwrap_or(0.0);
            // two bits of the note's flags say which corner it hangs from
            let align = match (e.int("m_flags").unwrap_or(0) >> 7) & 3 {
                0 => 0,
                1 => 1,
                _ => 2,
            };
            self.found_notes.insert(rec.id, RvtNote { id: rec.id, view_id, family_id, at, along, box_height: size("m_height"), box_width: size("m_lineWidth").max(size("m_maxWidth")), points, text, align, flags: e.int("m_flags").unwrap_or(0), label: k == c.label });
        } else if k == c.curve {
            let scheme = e.int("m_areaSchemeId").filter(|s| *s > 0 && family_id == -1);
            if view_id <= 0 && scheme.is_none() {
                return;
            }
            let Some(curve) = e.link("m_pCurveDriver").and_then(|i| objs.get(i)).and_then(|d| d.link("m_pCrv")).and_then(|i| objs.get(i)) else { return };
            let style = match curve.part("m_GInfo", "m_categoryId") {
                Some(Val::Int(i)) => *i,
                _ => -1,
            };
            if scheme.is_none() && self.invisible.is_some() && self.invisible == Some(style) {
                // a line in the style that is never drawn
                self.found_lines.insert(rec.id, None);
                return;
            }
            let mut pts = vec![];
            if curve.class == c.line {
                let (Some(t), Some(o), Some(d)) = (curve.nums("m_endParams", 2), curve.nums("m_origin", 3), curve.nums("m_dirVec", 3)) else { return };
                pts.push([o[0] + d[0] * t[0], o[1] + d[1] * t[0]]);
                pts.push([o[0] + d[0] * t[1], o[1] + d[1] * t[1]]);
            } else if curve.class == c.arc {
                let (Some(t), Some(o), Some(x), Some(y), Some(r)) = (curve.nums("m_endParams", 2), curve.nums("m_center", 3), curve.nums("m_xVec", 3), curve.nums("m_yVec", 3), curve.num("m_radius")) else { return };
                let steps = (((t[1] - t[0]).abs() / (std::f64::consts::PI / 16.0)).ceil() as usize).clamp(2, 64);
                for i in 0..=steps {
                    let a = t[0] + (t[1] - t[0]) * i as f64 / steps as f64;
                    pts.push([o[0] + r * (a.cos() * x[0] + a.sin() * y[0]), o[1] + r * (a.cos() * x[1] + a.sin() * y[1])]);
                }
            } else {
                return;
            }
            if let Some(scheme) = scheme {
                if pts.iter().all(|p| sane(p, 100_000.0)) {
                    let mut shifts = vec![];
                    for o in &objs {
                        if let Some(Val::Rows(rows)) = o.get("m_schemeSegments") {
                            for row in rows.iter().take(100) {
                                let num = |n: &str| row.iter().find_map(|(k, v)| if let (true, Val::Num(x)) = (k == n, v) { Some(*x) } else { None });
                                if let (Some(a), Some(b), Some(by)) = (num("m_startParam"), num("m_endParam"), num("m_offset")) {
                                    if b > a && by.abs() < 10.0 {
                                        shifts.push([a, b, by]);
                                    }
                                }
                            }
                        }
                    }
                    self.found_area_lines.insert(rec.id, RvtAreaLine { scheme_id: scheme, level_id: e.int("m_assocLevelId").unwrap_or(-1), pts, shifts });
                }
            } else if pts.iter().all(|p| sane(p, 100_000.0)) {
                self.found_lines.insert(rec.id, Some(RvtLine { view_id, family_id, pts }));
            }
        } else if k == c.picture {
            let Some(info) = e.link("m_pImageInfo").and_then(|i| objs.get(i)) else { return };
            let (Some(at), Some(symbol)) = (info.part_nums("m_Trf", "m_or", 3).filter(|v| sane(v, 100_000.0)).map(xy), info.int("m_symbolId")) else { return };
            if view_id <= 0 {
                return;
            }
            let along = pair(info, "m_baseVec").filter(|v| (v[0] * v[0] + v[1] * v[1]) > 0.25).unwrap_or([1.0, 0.0]);
            let scale = |n: &str| info.num(n).filter(|v| v.is_finite() && *v > 0.0 && *v < 1000.0).unwrap_or(1.0);
            let picture = RvtPicture { view_id, family_id, at, along, width: info.num("m_dWidth").unwrap_or(0.0), height: info.num("m_dHeight").unwrap_or(0.0), pixels_id: -1 };
            self.found_pictures.insert(rec.id, (picture, symbol, scale("m_dWidthScale"), scale("m_dHeightScale")));
        } else if k == c.picture_symbol {
            let (Some(w), Some(h), Some(holder)) = (e.num("m_widthInFeet"), e.num("m_heightInFeet"), e.int("m_idImageHolder")) else { return };
            self.found_symbols.insert(rec.id, (w, h, holder));
        } else if k == c.picture_holder {
            let Some(raster) = e.link("m_pRasterImage").and_then(|i| objs.get(i)) else { return };
            let Some(Val::Span(start, len)) = raster.get("m_compressedImage") else { return };
            let Some(bytes) = rec.data.get(*start..*start + *len) else { return };
            let name = e.link("m_symbolInfo").and_then(|i| objs.get(i)).and_then(|s| s.text("m_name")).unwrap_or("").to_string();
            if *len > 16 && *len < 64 << 20 {
                self.found_pixels.insert(rec.id, (name, bytes.to_vec()));
            }
        } else if k == c.schedule {
            let (Some(at), Some(schedule_id)) = (pair(e, "origin_XYZ"), e.int("m_scheduleId")) else { return };
            if view_id > 0 && family_id == -1 {
                self.found_schedules.insert(rec.id, RvtPlacedSchedule { sheet_id: view_id, schedule_id, at });
            }
        } else if k == c.viewer || k == c.viewer3d {
            let Some(view) = e.int("m_dbViewId").filter(|v| *v > 0) else { return };
            if family_id != -1 {
                return;
            }
            let (Some(o), Some(b), Some(reach), Some(on)) = (e.part_nums("m_boundedSpace", "m_orig", 3), e.part_nums("m_boundedSpace", "m_basis", 9), e.part_nums("m_boundedSpace", "m_boundOffset", 6), e.part_nums("m_boundedSpace", "m_boundActive", 6)) else { return };
            // the reach is stored high then low for each direction; the box only counts when
            // it is switched on to the left, right, bottom and top
            if !sane(o, 1.0e6) || !sane(reach, 1.0e6) || on[..4].iter().any(|x| *x != 1.0) || reach[0] <= reach[1] || reach[2] <= reach[3] {
                self.found_crops.insert(view, None);
                return;
            }
            self.found_crops.insert(view, Some(RvtCrop { view_id: view, origin: xyz(o), right: xyz(&b[0..3]), up: xyz(&b[3..6]), lo: [reach[1], reach[3]], hi: [reach[0], reach[2]] }));
        } else if k == c.instance {
            if view_id <= 0 {
                return;
            }
            let (Some(at), Some(symbol_id)) = (pair(e, "m_instOrigin"), e.int("m_masterSymbolId").filter(|s| *s > 0)) else { return };
            let along = pair(e, "m_RefDir").filter(|v| (v[0] * v[0] + v[1] * v[1]) > 0.25).unwrap_or([1.0, 0.0]);
            let title_block = objs.iter().any(|o| o.class == c.title_block);
            self.found_instances.insert(rec.id, RvtInstance { view_id, family_id, symbol_id, at, along, title_block });
        } else if k == c.link {
            let Some(info) = e.link("m_pInstanceInfo").and_then(|i| objs.get(i)) else { return };
            let (Some(o), Some(b), Some(symbol)) = (info.part_nums("m_Trf", "m_or", 3), info.part_nums("m_Trf", "m_3x3", 9), info.int("m_symbolId")) else { return };
            if family_id != -1 || !sane(o, 1.0e7) || !sane(b, 10.0) {
                return;
            }
            let link = RvtLink { name: e.text("m_name").unwrap_or("").to_string(), file: String::new(), origin: xyz(o), x: xyz(&b[0..3]), y: xyz(&b[3..6]) };
            self.found_links.insert(rec.id, (link, symbol));
        }
    }

    pub fn finish(&mut self) {
        self.placed = std::mem::take(&mut self.found_placed).into_values().collect();
        self.notes = std::mem::take(&mut self.found_notes).into_values().collect();
        self.lines = std::mem::take(&mut self.found_lines).into_values().flatten().collect();
        self.area_lines = std::mem::take(&mut self.found_area_lines).into_values().collect();
        self.schedules = std::mem::take(&mut self.found_schedules).into_values().collect();
        self.lists = std::mem::take(&mut self.found_lists).into_values().collect();
        self.crops = std::mem::take(&mut self.found_crops).into_values().flatten().collect();
        self.instances = std::mem::take(&mut self.found_instances).into_values().collect();
        self.families.sort();
        // a placed picture shows a symbol; the symbol gives the size and names the stored picture
        let mut used: Vec<i64> = vec![];
        for (mut p, symbol, sx, sy) in std::mem::take(&mut self.found_pictures).into_values() {
            let Some((w, h, holder)) = self.found_symbols.get(&symbol).copied() else { continue };
            if p.width <= 0.0 || p.height <= 0.0 {
                p.width = w * sx;
                p.height = h * sy;
            }
            if !(p.width > 1e-6 && p.height > 1e-6 && p.width < 10_000.0 && p.height < 10_000.0) || !self.found_pixels.contains_key(&holder) {
                continue;
            }
            p.pixels_id = holder;
            if !used.contains(&holder) {
                used.push(holder);
            }
            self.pictures.push(p);
        }
        let all = std::mem::take(&mut self.found_pixels);
        for (id, (name, bytes)) in all {
            if used.contains(&id) {
                self.pixels.push((id, name, bytes));
            }
        }
        for (mut link, symbol) in std::mem::take(&mut self.found_links).into_values() {
            if let Some(file) = self.found_link_files.get(&symbol) {
                link.file = file.clone();
                self.links.push(link);
            }
        }
    }

    /// The family a symbol (a type of a family) belongs to: the family with the nearest id
    /// below the symbol's.
    pub fn family_of(&self, symbol_id: i64) -> Option<i64> {
        self.families.iter().copied().filter(|f| *f < symbol_id).last()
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

    /// For study (BIMCRAFT_STUDY_SCHED=1): prints how the sample's schedules are set up.
    #[test]
    fn study_schedules() {
        let arch = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\Snowdon Towers Sample Architectural.rvt");
        if !arch.exists() || std::env::var("BIMCRAFT_STUDY_SCHED").is_err() {
            return;
        }
        let mut s = Sheets::new();
        crate::rvt::scan_records(arch, &mut |l, r| s.take(l, r)).unwrap();
        s.finish();
        println!("{} schedules", s.lists.len());
        let want = std::env::var("BIMCRAFT_STUDY_SCHED").unwrap_or_default();
        for l in s.lists.iter().filter(|l| l.name.contains(&want)) {
            println!("LIST {:?} id {} category {} itemized {} shown rows {} phase {} scheme {}", l.name, l.id, l.category, l.itemized, l.shown_rows, l.phase_id, l.scheme_id);
            for (i, c) in l.cols.iter().enumerate() {
                println!("   column {i}: {:?} value {} hidden {} totals {} formula {}", c.heading, c.value, c.hidden, c.totals, c.formula.is_some());
            }
            for f in &l.filters {
                println!("   filter: column {:?} how {} value {:?}", f.col, f.how, f.value);
            }
            for by in &l.sort {
                println!("   sorted by column {} grouping {} downwards {}", by.col, by.grouping, by.downwards);
            }
        }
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
        if std::env::var("BIMCRAFT_SHOW").is_ok() {
            for p in s.placed.iter().filter(|p| p.sheet_id == cover.id) {
                let v = f.views.iter().find(|v| v.id == p.view_id);
                println!("placed {:?} at {:?} label {:?}", v.map(|v| (&v.name, &v.kind, v.scale, v.origin, v.right, v.up, v.toward)), p.at, p.label);
            }
            for n in s.notes.iter().filter(|n| n.view_id == cover.id) {
                println!("note at {:?} along {:?} box {} x {} pts {} {:?}", n.at, n.along, n.box_width, n.box_height, n.points, n.text);
            }
            println!("lines {} (on cover {}), pictures {} (on cover {}), stored pictures {:?}", s.lines.len(), s.lines.iter().filter(|l| l.view_id == cover.id).count(), s.pictures.len(), s.pictures.iter().filter(|p| p.view_id == cover.id).count(), s.pixels.iter().map(|p| (p.0, p.1.clone(), p.2.len(), p.2[..4].to_vec())).collect::<Vec<_>>());
            for p in s.pictures.iter().filter(|p| p.view_id == cover.id) {
                println!("picture {:?}", p);
            }
            println!("schedules {:?}", s.schedules.iter().filter(|x| x.sheet_id == cover.id).map(|x| (x.at, f.views.iter().find(|v| v.id == x.schedule_id).map(|v| v.name.clone()))).collect::<Vec<_>>());
            for n in s.notes.iter().filter(|n| n.family_id == 1420161) {
                println!("strip note {:?} at {:?} h {:.4} w {:.4} pt {} flags {:#x} label {} align {}", n.text.chars().take(30).collect::<String>(), n.at, n.box_height, n.box_width, n.points, n.flags, n.label, n.align);
            }
            for i in s.instances.iter().filter(|i| i.view_id == cover.id) {
                let fam = s.family_of(i.symbol_id).unwrap_or(-1);
                println!("instance {:?} family {} lines {} notes {:?} pictures {} nested {}", i, fam, s.lines.iter().filter(|l| l.family_id == fam).count(), s.notes.iter().filter(|n| n.family_id == fam).map(|n| (n.text.chars().take(18).collect::<String>(), n.at, n.box_height, n.box_width, n.points, format!("{:#x}", n.flags), n.label)).collect::<Vec<_>>(), s.pictures.iter().filter(|p| p.family_id == fam).count(), s.instances.iter().filter(|x| x.family_id == fam).count());
            }
            for v in f.views.iter().filter(|v| v.name == "Cover" || v.name == "L2" || v.kind == "drafting view" || v.kind == "legend") {
                println!("view {:?} {:?} id {} crop {:?}", v.name, v.kind, v.id, s.crops.iter().find(|c| c.view_id == v.id));
            }
            println!("links {:?}", s.links);
            println!("project {:?}", s.project);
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
