//! Turns what the reader (`rvt.rs`) found in one of the original program's files into a BIMCraft
//! project, or into types added to the open project (for family files).

use crate::geom::*;
use crate::model::*;
use crate::rvt::{RvtFamily, RvtFile};
use crate::rvt_mep::RvtRun;
use crate::rvt_parts::Parts;
use crate::rvt_sheets::{RvtFilterValue, RvtInstance, RvtLink, Sheets};
use crate::units::*;

/// Millimetres or feet and inches? Judged from the scales of the file's own views
/// (1:100, 1:50 ... against 1:96, 1:48 ...), then from its wall type widths.
pub fn guess_units(f: &RvtFile) -> UnitSys {
    // the file says which unit lengths are written in, when its units were read
    if let Some(length) = f.rounding.iter().find(|r| r.0 == "length") {
        let unit = length.1.to_lowercase();
        if unit.contains("feet") || unit.contains("inch") {
            return UnitSys::Imperial;
        }
        if unit.contains("meter") {
            return UnitSys::Metric;
        }
    }
    let (mut metric, mut imperial) = (0, 0);
    for v in f.views.iter().filter(|v| !v.template && v.scale >= 1.0) {
        let s = v.scale.round() as i64;
        if s % 12 == 0 || [16, 32, 64, 128].contains(&s) {
            imperial += 1;
        } else if s % 5 == 0 || s <= 2 {
            metric += 1;
        }
    }
    if metric == imperial {
        // widths that are whole millimetres point to a metric file, whole 1/8 inches to an imperial one
        for t in f.wall_types.iter().filter(|t| t.width > 1e-6) {
            let (mm_w, eighths) = (t.width * 304.8, t.width * 96.0);
            if (mm_w - mm_w.round()).abs() < 1e-3 {
                metric += 1;
            } else if (eighths - eighths.round()).abs() < 1e-3 {
                imperial += 1;
            }
        }
    }
    if imperial > metric {
        UnitSys::Imperial
    } else {
        UnitSys::Metric
    }
}
/// What the add-on readers found in a file, and what was read from the files linked into it.
#[derive(Default)]
pub struct Extras {
    pub runs: Vec<RvtRun>,
    pub sheets: Sheets,
    pub notes: Vec<String>,
    /// linked files found next to the opened one, with what was read from them
    pub linked: Vec<(RvtLink, RvtFile)>,
    /// floors, ceilings, roofs, rooms and placed families of the opened file
    pub parts: Parts,
    /// the same for each linked file, in the order of `linked`
    pub linked_parts: Vec<Parts>,
    /// true shapes of the opened file's types, floors and roofs, by element number
    pub shapes: std::collections::HashMap<i64, crate::rvt_shapes::RvtShape>,
}

/// Reads a linked file: its walls and the like, and its floors and roofs.
fn read_linked(path: &std::path::Path) -> Option<(RvtFile, Parts)> {
    let mut parts = Parts::new();
    let f = crate::rvt::read_with(path, &mut |l, r| parts.take(l, r)).ok()?;
    parts.finish_with(&f.main_options, &f.side_wall_ids);
    Some((f, parts))
}

/// Reads one of the original program's files with everything the add-on readers know about:
/// the file itself, its ducts and pipes, what sits on its sheets, and the walls of the files
/// linked into it (when those files lie in the same folder).
pub fn read_all(path: &std::path::Path) -> Result<(RvtFile, Extras), String> {
    let mut mep = crate::rvt_mep::Mep::new();
    let mut sheets = Sheets::new();
    let mut parts = Parts::new();
    let f = crate::rvt::read_with(path, &mut |l, r| {
        mep.take(l, r);
        sheets.take(l, r);
        parts.take(l, r);
    })?;
    // things inside design options other than the main ones are alternatives, not part of
    // the building: they are left out, as the original leaves them out of its views
    let side = mep.finish_with(&f.main_options) + parts.finish_with(&f.main_options, &f.side_wall_ids) + f.side_walls;
    if side > 0 {
        mep.notes.push(format!("{side} things that belong to design alternatives other than the main ones were left out."));
    }
    if !parts.areas.is_empty() {
        mep.notes.push(format!("{} areas of area plans and heating and cooling spaces came in for the schedules that list them; they are not drawn.", parts.areas.len()));
    }
    sheets.finish();
    // a second look at the file, beside the reading of linked files: the true shapes of the
    // types that are placed, and of floors and roofs
    // (also: stairs, railings and wall trims, which are known by their shapes only, the
    // records those show inside themselves, and placed things that keep a shape of their own)
    let wanted: std::collections::HashSet<i64> = parts.instances.iter().map(|i| i.symbol_id).chain(parts.slabs.iter().map(|s| s.id)).chain(parts.others.iter().map(|o| o.id)).chain(parts.shape_symbols.iter().cloned()).chain(parts.instance_ids.iter().cloned()).chain(parts.rooms.iter().chain(parts.areas.iter()).map(|r| r.id)).collect();
    let styles = parts.styles.clone();
    let style_mats = parts.style_mats.clone();
    let placed_ids: std::collections::HashSet<i64> = parts.instance_ids.iter().cloned().collect();
    // (doors and windows: their types' plan lines too)
    let plan_of: std::collections::HashSet<i64> = parts.instances.iter().map(|i| i.symbol_id).filter(|s| matches!(parts.category_of(*s), -2000023 | -2000014)).collect();
    let own = path.to_path_buf();
    let read_shapes = move || {
        let mut s = crate::rvt_shapes::Shapes::new(wanted);
        s.own_only = placed_ids;
        s.plan_of = plan_of;
        s.styles = styles;
        s.style_mats = style_mats;
        let _ = crate::rvt::scan_records(&own, &mut |l, r| s.take(l, r));
        s.finish();
        s.found
    };
    // A large file takes a great deal of memory while it is unpacked (the sample building,
    // 183 MB, about 1.6 GB): its second look is finished before the linked files are read.
    // A smaller one is looked at beside them, which is quicker.
    let large = std::fs::metadata(path).map(|m| m.len() > LARGE_FILE).unwrap_or(false);
    let mut shapes_first = None;
    let mut shape_job = None;
    if large {
        shapes_first = Some(read_shapes());
    } else {
        shape_job = Some(std::thread::spawn(read_shapes));
    }
    let mut linked = vec![];
    let mut linked_parts = vec![];
    if let Some(folder) = path.parent() {
        let mut wanted: Vec<(RvtLink, std::path::PathBuf)> = vec![];
        for l in sheets.links.iter().filter(|l| !l.file.is_empty()).take(8) {
            let p = folder.join(&l.file);
            if p.is_file() && p != path && !wanted.iter().any(|w| w.1 == p && w.0.origin == l.origin) {
                wanted.push((l.clone(), p));
            }
        }
        // the linked files are read side by side, two at a time (each one read takes several
        // times the file's size in memory while it lasts; all at once, beside the second look
        // at the file itself, took 2.6 GB with the sample building)
        let mut results: Vec<Option<(RvtFile, Parts)>> = vec![];
        for pair in wanted.chunks(2) {
            let mut got: Vec<Option<(RvtFile, Parts)>> = std::thread::scope(|s| {
                let jobs: Vec<_> = pair.iter().map(|(_, p)| s.spawn(move || read_linked(p))).collect();
                jobs.into_iter().map(|j| j.join().ok().flatten()).collect()
            });
            results.append(&mut got);
        }
        for ((link, _), file) in wanted.into_iter().zip(results) {
            match file {
                Some((file, found)) if !file.walls.is_empty() => {
                    linked.push((link, file));
                    linked_parts.push(found);
                }
                _ => {}
            }
        }
    }
    let shapes = match (shapes_first, shape_job) {
        (Some(s), _) => s,
        (None, Some(job)) => job.join().unwrap_or_default(),
        _ => Default::default(),
    };
    Ok((f, Extras { runs: mep.runs, sheets, notes: mep.notes, linked, parts, linked_parts, shapes }))
}

/// A new project holding what the reader understood of the file itself: levels, grids, straight
/// walls, wall types, stair types, views and sheets.
pub fn to_doc(f: &RvtFile, name: &str) -> (Doc, Vec<String>) {
    to_doc_with(f, name, &Extras::default())
}

/// How a drawing turns a point of the model into a point of the drawing.
#[derive(Clone, Copy)]
enum Proj {
    Plan,
    ThreeD(f64, f64),
    Elevation(f64),
}
fn project(pr: Proj, p: [f64; 3]) -> P2 {
    match pr {
        Proj::Plan => p2(p[0], p[1]),
        Proj::ThreeD(yaw, pitch) => {
            let (sy, cy) = yaw.sin_cos();
            let (sp, cp) = pitch.sin_cos();
            p2(p[0] * sy - p[1] * cy, p[0] * cy * sp + p[1] * sy * sp + p[2] * cp)
        }
        Proj::Elevation(dir) => p2(p[0] * dir.sin() - p[1] * dir.cos(), p[2]),
    }
}

/// A move and a turn: where the parts of a family land when the family is placed.
#[derive(Clone, Copy)]
struct Place {
    at: P2,
    along: P2,
}
impl Place {
    fn none() -> Place {
        Place { at: p2(0.0, 0.0), along: p2(1.0, 0.0) }
    }
    fn point(&self, p: [f64; 2]) -> P2 {
        self.at + self.along * p[0] + p2(-self.along.y, self.along.x) * p[1]
    }
    fn dir(&self, v: [f64; 2]) -> P2 {
        self.along * v[0] + p2(-self.along.y, self.along.x) * v[1]
    }
    fn then(&self, inner: &RvtInstance) -> Place {
        Place { at: self.point(inner.at), along: self.dir(inner.along) }
    }
}

/// What a label stands for on a given sheet.
struct LabelValues<'a> {
    project: &'a [(i64, String)],
    sheet_no: &'a str,
    sheet_name: &'a str,
    scale: String,
}
impl LabelValues<'_> {
    /// The words a label shows. Labels are stored with a stand-in text that names what they
    /// show; the ones not known here keep that text.
    fn value(&self, stand_in: &str) -> String {
        let detail = |id: i64| self.project.iter().find(|p| p.0 == id).map(|p| p.1.clone());
        let t = stand_in.trim();
        let found = match t {
            "Client Name" => detail(-1006319),
            "Project Name" => detail(-1006317),
            "Project Number" | "2000.01" => detail(-1006316),
            "Project Address" | "Enter address here" => detail(-1006318),
            "Project Status" => detail(-1006320),
            "Project Issue Date" | "Issue Date" | "01 January, 2000" => detail(-1006321),
            "Organization Name" => detail(-1019008),
            "Organization Description" => detail(-1019007),
            "Building Name" => detail(-1019006),
            "Sheet Number" | "A101" | "A-0001" => Some(self.sheet_no.to_string()),
            "Sheet Name" | "Unnamed" => Some(self.sheet_name.to_string()),
            "Scale" | "1/8\" = 1'-0\"" | "1 : 100" => Some(self.scale.clone()),
            _ => None,
        };
        found.unwrap_or_else(|| t.to_string())
    }
}

/// Stored pictures of the file, turned into pictures of the project the first time one is used.
struct Pictures<'a> {
    stored: &'a [(i64, String, Vec<u8>)],
    made: Vec<(i64, Option<Id>)>,
}
impl Pictures<'_> {
    fn get(&mut self, d: &mut Doc, pixels_id: i64) -> Option<Id> {
        if let Some(m) = self.made.iter().find(|m| m.0 == pixels_id) {
            return m.1;
        }
        let made = self.stored.iter().find(|s| s.0 == pixels_id).and_then(|(_, name, bytes)| {
            let img = image::load_from_memory(bytes).ok()?;
            // large pictures are made smaller: sheets show them at a few inches
            let img = if img.width().max(img.height()) > 1400 { img.thumbnail(1400, 1400) } else { img };
            let mut png = std::io::Cursor::new(vec![]);
            img.write_to(&mut png, image::ImageFormat::Png).ok()?;
            let id = d.new_id();
            d.pictures.push(Picture { id, name: name.clone(), w: img.width(), h: img.height(), png: to_base64(png.get_ref()) });
            Some(id)
        });
        self.made.push((pixels_id, made));
        made
    }
}

/// Roughly how wide a letter is, as a share of the letter size (a plain sans-serif face).
fn letter_width(ch: char) -> f64 {
    match ch {
        ' ' | 'i' | 'j' | 'l' | 't' | 'f' | 'r' | 'I' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' | '(' | ')' | '-' | '/' => 0.3,
        'm' | 'w' | 'M' | 'W' | '@' => 0.85,
        c if c.is_uppercase() => 0.67,
        c if c.is_ascii_digit() => 0.56,
        _ => 0.5,
    }
}

/// Breaks the lines of a note so none is wider than its box (sizes in feet on paper).
fn wrap_text(text: &str, size: f64, width: f64) -> String {
    let wide = |s: &str| s.chars().map(letter_width).sum::<f64>() * size;
    let mut out: Vec<String> = vec![];
    for para in text.split('\n') {
        if wide(para) <= width * 1.03 {
            out.push(para.to_string());
            continue;
        }
        let mut line = String::new();
        for word in para.split(' ') {
            if !line.is_empty() && wide(&line) + wide(" ") + wide(word) > width * 1.03 {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        out.push(line);
    }
    out.join("\n")
}

/// Adds the notes, labels, lines and pictures of one drawing (or of one family, placed) to the
/// drawing `owner`. `family` is -1 for what stands in the project itself; then `file_view`
/// says which of the file's views is meant. Returns how many notes, lines and pictures were added.
#[allow(clippy::too_many_arguments)]
fn add_annotations(d: &mut Doc, owner: Id, level: Id, s: &Sheets, family: i64, file_view: i64, place: Place, labels: &LabelValues, pictures: &mut Pictures, depth: u32) -> (usize, usize, usize) {
    let mine = |fam: i64, view: i64| if family == -1 { fam == -1 && view == file_view } else { fam == family };
    let (mut n_notes, mut n_lines, mut n_pictures) = (0, 0, 0);
    for l in s.lines.iter().filter(|l| mine(l.family_id, l.view_id)) {
        for w in l.pts.windows(2) {
            let (a, b) = (place.point(w[0]), place.point(w[1]));
            if a.dist(b) < 1e-9 {
                continue;
            }
            let id = d.new_id();
            d.elems.push(Element { id, kind: Kind::DetailLine, level, view: Some(owner), pts: vec![a, b], pinned: family != -1, ..Default::default() });
        }
        n_lines += 1;
    }
    for p in s.pictures.iter().filter(|p| mine(p.family_id, p.view_id)) {
        let Some(pic) = pictures.get(d, p.pixels_id) else { continue };
        let along = place.dir(p.along);
        let id = d.new_id();
        d.elems.push(Element { id, kind: Kind::Image, level, view: Some(owner), pts: vec![place.point(p.at)], host: Some(pic), w: p.width, h: p.height, rot: along.y.atan2(along.x), pinned: family != -1, ..Default::default() });
        n_pictures += 1;
    }
    for n in s.notes.iter().filter(|n| mine(n.family_id, n.view_id)) {
        let text = if n.label { labels.value(&n.text) } else { n.text.clone() };
        if text.trim().is_empty() {
            continue;
        }
        let rows = n.text.split('\n').count().max(1) as f64;
        // letter size
        // the box is as high as its rows; a row is 1.2 letter sizes high. The size written in the text itself
        // is only believed where it is the smaller of the two (it can be scaled by the text style).
        let by_box = if n.box_height > 0.0 { n.box_height / (rows * 1.2) } else { 0.0 };
        let by_points = n.points / 72.0 / 12.0;
        let size = match (by_box > 0.0, by_points > 0.0) {
            (true, true) => by_box.min(by_points),
            (true, false) => by_box,
            (false, true) => by_points,
            _ => mm(2.5),
        };
        let along = place.dir(n.along);
        // a note with a box breaks its lines at the width of the box
        let text = if !n.label && n.box_width > 0.0 { wrap_text(&text, size, n.box_width) } else { text };
        // most texts hang from their top edge; one bit of the flags says "stands on its bottom edge"
        let mut at = place.point(n.at);
        if n.flags & 0x800 != 0 {
            let tall = if n.box_height > 0.0 { n.box_height } else { size * 1.2 * text.split('\n').count() as f64 };
            at = at + p2(-along.y, along.x) * tall;
        }
        let id = d.new_id();
        let file_id = if family == -1 && !n.label { n.id } else { 0 };
        d.elems.push(Element { id, kind: Kind::Text, file_id, level, view: Some(owner), pts: vec![at], h: size, rot: along.y.atan2(along.x), text, align: n.align, pinned: family != -1, ..Default::default() });
        n_notes += 1;
    }
    if depth < 3 {
        // families placed here (a title block on a sheet, a family inside a family)
        for i in s.instances.iter().filter(|i| mine(i.family_id, i.view_id)) {
            let Some(fam) = s.family_of(i.symbol_id) else { continue };
            if fam == family {
                continue;
            }
            let (a, b, c) = add_annotations(d, owner, level, s, fam, -1, place.then(i), labels, pictures, depth + 1);
            n_notes += a;
            n_lines += b;
            n_pictures += c;
        }
    }
    (n_notes, n_lines, n_pictures)
}

/// The same, with what the add-on readers found: ducts and pipes, the views placed on the
/// sheets, title blocks, notes, lines, pictures, crop boxes and the walls of linked files.
/// Also returns plain-words lines on what came across.
pub fn to_doc_with(f: &RvtFile, name: &str, x: &Extras) -> (Doc, Vec<String>) {
    let runs = &x.runs;
    let (placed, s) = (&x.sheets.placed, &x.sheets);
    let units = guess_units(f);
    let mut d = Doc::with_levels(units, &f.levels);
    d.info.name = name.to_string();
    for l in &mut d.levels {
        let at = f.levels.iter().position(|x| x.0 == l.name);
        if let Some(words) = at.and_then(|i| f.level_words.get(i)) {
            l.words = words.clone();
        }
        l.file_id = at.and_then(|i| f.level_ids.get(i)).copied().unwrap_or(0);
    }
    d.phases = f.phases.iter().take(255).map(|p| p.1.clone()).collect();
    // areas are rounded the way the file says, when it writes them in the unit BIMCraft shows
    let shown = if units == UnitSys::Imperial { "squareFeet" } else { "squareMeters" };
    if let Some(area) = f.rounding.iter().find(|r| r.0 == "area" && r.1 == shown) {
        d.area_step = area.2;
    }
    let phase_no = |id: i64| -> u8 { f.phases.iter().position(|p| p.0 == id).map(|i| (i + 1).min(255) as u8).unwrap_or(0) };
    // the phase filters, and the one a view of the file uses
    let as_filter = |p: &(i64, String, Vec<i64>)| -> Option<(String, [u8; 4])> { if p.2.len() == 4 { Some((p.1.clone(), [p.2[0] as u8, p.2[1] as u8, p.2[2] as u8, p.2[3] as u8])) } else { None } };
    d.phase_filters = f.phase_filters.iter().filter_map(as_filter).collect();
    let filter_of = |id: i64| -> Option<(String, [u8; 4])> { f.phase_filters.iter().find(|p| p.0 == id).and_then(as_filter) };
    let mut lines = vec![];

    // types from the file go in front of BIMCraft's own, so they are the ones offered first
    for (id, (color, _)) in &x.parts.paints {
        if let Some(name) = x.parts.materials.get(id) {
            d.paints.insert(name.clone(), *color);
        }
    }
    for (id, (file, w, h)) in &x.parts.pics {
        if let Some(name) = x.parts.materials.get(id) {
            d.mat_pics.insert(name.clone(), crate::pattern::MatPic { file: file.clone(), w: *w, h: *h, ..Default::default() });
        }
    }
    for (id, l) in &x.parts.looks {
        let Some(name) = x.parts.materials.get(id) else { continue };
        let mut named = |id: i64| match x.parts.patterns.get(&id) {
            Some((n, p)) => {
                d.patterns.entry(n.clone()).or_insert_with(|| p.clone());
                n.clone()
            }
            None => String::new(),
        };
        let (surface, cut) = (named(l.0), named(l.1));
        if !surface.is_empty() || !cut.is_empty() {
            d.mat_looks.insert(name.clone(), crate::pattern::MatLook { surface, cut, ink: l.2, cut_ink: l.3 });
        }
    }
    let mut front: Vec<ElemType> = vec![];
    for t in &f.wall_types {
        let curtain = t.width <= 1e-6;
        let kind = if curtain { Kind::CurtainWall } else { Kind::Wall };
        if t.name.is_empty() || front.iter().any(|x| x.kind == kind && x.name == t.name) {
            continue;
        }
        let layers: Vec<(String, f64)> = t.layers.iter().zip(t.materials.iter()).map(|(w, m)| (x.parts.materials.get(m).cloned().unwrap_or_default(), *w)).collect();
        let material = main_material(&layers).unwrap_or_else(|| match t.layers.len() {
            0 => "Glass".to_string(),
            1 => "1 layer".to_string(),
            n => format!("{} layers", n),
        });
        if !layers.is_empty() {
            d.layers.push((kind, t.name.clone(), layers));
        }
        front.push(ElemType { kind, name: t.name.clone(), w: if curtain { mm(50.0) } else { t.width }, h: mm(8000.0), d: 0.0, material });
    }
    for t in &f.stair_types {
        if t.name.is_empty() || t.max_riser <= 1e-6 || t.min_tread <= 1e-6 || front.iter().any(|x| x.kind == Kind::Stair && x.name == t.name) {
            continue;
        }
        front.push(ElemType { kind: Kind::Stair, name: t.name.clone(), w: t.min_run_width.max(mm(600.0)), h: t.max_riser, d: t.min_tread, material: String::new() });
    }
    let (n_wall_types, n_stair_types) = (front.iter().filter(|t| t.kind != Kind::Stair).count(), front.iter().filter(|t| t.kind == Kind::Stair).count());
    d.types.retain(|t| !front.iter().any(|x| x.kind == t.kind && x.name == t.name));
    front.append(&mut d.types);
    d.types = front;

    for (i, (name, g)) in f.grids.iter().enumerate() {
        if g.iter().all(|v| v.is_finite()) {
            let id = d.new_id();
            d.grids.push(Grid { id, name: name.clone(), file_id: f.grid_ids.get(i).copied().unwrap_or(0), a: p2(g[0], g[1]), b: p2(g[2], g[3]), mid: f.grid_mids.get(i).copied().flatten().map(|m| p2(m[0], m[1])), words: f.grid_words.get(i).cloned().unwrap_or_default() });
        }
    }

    let mut walls = 0;
    for w in &f.walls {
        let ok = [w.from[0], w.from[1], w.to[0], w.to[1], w.base, w.height].iter().all(|v| v.is_finite() && v.abs() < 1.0e6);
        if !ok || w.height <= 1e-6 || d.levels.is_empty() {
            continue;
        }
        // the level it stands on: the one the file names, else the nearest one at or below its bottom
        let level = d.levels.iter().find(|l| l.name == w.base_level).or_else(|| d.levels.iter().filter(|l| l.elev <= w.base + 1e-6).last()).unwrap_or(&d.levels[0]).clone();
        let curtain = f.wall_types.iter().any(|t| t.name == w.type_name && t.width <= 1e-6);
        let kind = if curtain { Kind::CurtainWall } else { Kind::Wall };
        let mut e = d.make(kind, level.id, Some(&w.type_name));
        e.file_id = w.id;
        e.pts = vec![p2(w.from[0], w.from[1]), p2(w.to[0], w.to[1])];
        e.off = w.base - level.elev;
        e.h = w.height;
        e.flip = w.flipped;
        if w.lean != [0.0; 2] {
            e.set_prop(crate::lean::ANGLE, format!("{:.3}", crate::lean::angle_of(e.pts[0], e.pts[1], e.flip, p2(w.lean[0], w.lean[1]))));
        }
        e.top = None;
        if !curtain {
            if let Some(top) = d.levels.iter().find(|l| !w.top_level.is_empty() && l.name == w.top_level) {
                e.top = Some(top.id);
                e.d = w.base + w.height - top.elev;
            } else {
                e.d = 0.0;
            }
        }
        // the words that came with the wall, then those of its type, and what its top is tied to
        e.params = w.texts.clone();
        if let Some(t) = f.wall_types.iter().find(|t| t.name == w.type_name) {
            for x in &t.texts {
                if !e.params.iter().any(|p| p.0 == x.0) {
                    e.params.push(x.clone());
                }
            }
        }
        e.params.push((-1001103, if w.top_level.is_empty() { "Unconnected".to_string() } else { format!("Up to level: {}", w.top_level) }));
        e.phase = phase_no(w.phase_id);
        e.gone = phase_no(w.gone_id);
        d.elems.push(e);
        walls += 1;
    }

    // ducts, pipes, cable trays and conduits: straight runs, each on its level, drawn in the
    // colour of what it carries
    let level_of = |d: &Doc, id: i64| -> Option<Level> {
        let name = f.level_ids.iter().position(|x| *x == id).and_then(|i| f.levels.get(i)).map(|l| l.0.clone())?;
        d.levels.iter().find(|l| l.name == name).cloned()
    };
    let (mut ducts, mut pipes, mut trays, mut fittings) = (0, 0, 0, 0);
    let mut flexible = std::collections::HashSet::new();
    if !d.levels.is_empty() {
        let mut named: Vec<(Kind, &str, f64, f64)> = vec![];
        for r in runs {
            let (kind, ty) = match (r.kind.as_str(), r.diameter > 0.0) {
                ("duct", _) if r.flex != 0 => (Kind::Duct, "Flexible Duct"),
                ("pipe", _) if r.flex != 0 => (Kind::Pipe, "Flexible Pipe"),
                ("duct", false) => (Kind::Duct, "Rectangular Duct"),
                ("duct", true) => (Kind::Duct, "Round Duct"),
                ("pipe", _) => (Kind::Pipe, "Pipe"),
                ("cable tray", _) => (Kind::CableTray, "Cable Tray"),
                _ => (Kind::Conduit, "Conduit"),
            };
            if !named.iter().any(|n| n.0 == kind && n.1 == ty) {
                named.push((kind, ty, r.width, r.height));
            }
        }
        for (i, (kind, ty, w, h)) in named.iter().enumerate() {
            if d.find_type(*kind, ty).is_none() {
                d.types.insert(i, ElemType { kind: *kind, name: ty.to_string(), w: *w, h: *h, d: 0.0, material: String::new() });
            }
        }
        for r in runs {
            let (kind, ty) = match (r.kind.as_str(), r.diameter > 0.0) {
                ("duct", _) if r.flex != 0 => (Kind::Duct, "Flexible Duct"),
                ("pipe", _) if r.flex != 0 => (Kind::Pipe, "Flexible Pipe"),
                ("duct", false) => (Kind::Duct, "Rectangular Duct"),
                ("duct", true) => (Kind::Duct, "Round Duct"),
                ("pipe", _) => (Kind::Pipe, "Pipe"),
                ("cable tray", _) => (Kind::CableTray, "Cable Tray"),
                _ => (Kind::Conduit, "Conduit"),
            };
            let (a, b) = (p2(r.from[0], r.from[1]), p2(r.to[0], r.to[1]));
            let (mid, rise) = ((r.from[2] + r.to[2]) * 0.5, (r.to[2] - r.from[2]).abs());
            let level = level_of(&d, r.level_id).or_else(|| d.levels.iter().filter(|l| l.elev <= mid + 1e-6).last().cloned()).unwrap_or_else(|| d.levels[0].clone());
            let mut e = d.make(kind, level.id, Some(ty));
            let run = a.dist(b);
            if run < 1e-3 || rise > run * 3.0 {
                // a riser: drawn as a short piece as tall as the run is long
                let c = a.lerp(b, 0.5);
                e.pts = vec![c - p2(r.width * 0.5, 0.0), c + p2(r.width * 0.5, 0.0)];
                e.w = r.height;
                e.h = rise.max(r.height);
            } else {
                e.pts = vec![a, b];
                e.w = r.width;
                e.h = r.height;
            }
            e.off = mid - level.elev;
            e.comments = r.system.clone();
            d.elems.push(e);
            match kind {
                _ if r.fitting => fittings += 1,
                _ if r.flex != 0 => {
                    flexible.insert(r.flex);
                }
                Kind::Duct => ducts += 1,
                Kind::Pipe => pipes += 1,
                _ => trays += 1,
            }
        }
    }

    // walls of the linked files: shown in grey, on the level they stand nearest above
    let mut n_linked = 0;
    for (link, lf) in &x.linked {
        if d.levels.is_empty() {
            break;
        }
        let at = |p: [f64; 2]| p2(link.origin[0] + link.x[0] * p[0] + link.y[0] * p[1], link.origin[1] + link.x[1] * p[0] + link.y[1] * p[1]);
        for w in &lf.walls {
            let ok = [w.from[0], w.from[1], w.to[0], w.to[1], w.base, w.height].iter().all(|v| v.is_finite() && v.abs() < 1.0e6);
            if !ok || w.height <= 1e-6 {
                continue;
            }
            let base = w.base + link.origin[2];
            let level = d.levels.iter().filter(|l| l.elev <= base + 0.5).last().unwrap_or(&d.levels[0]).clone();
            let width = lf.wall_types.iter().find(|t| t.name == w.type_name).map(|t| t.width).unwrap_or(0.0);
            let id = d.new_id();
            d.elems.push(Element {
                id,
                kind: Kind::Wall,
                ty: format!("Linked: {}", w.type_name),
                level: level.id,
                pts: vec![at(w.from), at(w.to)],
                w: width.max(mm(50.0)),
                h: w.height,
                off: base - level.elev,
                comments: link.name.clone(),
                pinned: true,
                room_bounding: false,
                linked: true,
                ..Default::default()
            });
            n_linked += 1;
        }
    }

    // floors, ceilings, roofs, rooms, doors, windows and other placed families of the file
    // itself, then the floors and roofs of the linked files
    // (of the values families give, those a schedule of the file shows are kept, and always
    // thickness, fire rating, wattage, model and description)
    let mut wanted: std::collections::BTreeSet<i64> = s.lists.iter().flat_map(|l| l.cols.iter().map(|c| c.value)).collect();
    wanted.extend(FAMILY_VALUES.iter().map(|v| v.0));
    let got = add_parts(&mut d, f, &x.parts, None, &x.shapes, &wanted);
    let mut n_linked_slabs = 0;
    for ((link, lf), found) in x.linked.iter().zip(&x.linked_parts) {
        let c = add_parts(&mut d, lf, found, Some(link), &Default::default(), &Default::default());
        n_linked_slabs += c.floors + c.roofs;
    }
    // areas of area plans and spaces: kept for the schedules that list them. (An area has no
    // shape of its own: it is what the boundary lines of its scheme close in around its point
    // on its level, less what stands apart inside it.)
    let mut closed: std::collections::HashMap<(i64, i64), Vec<Vec<P2>>> = Default::default();
    for a in &x.parts.areas {
        let level = level_of(&d, a.level_id);
        let (outline, holes) = if a.scheme_id > 0 {
            let faces = closed.entry((a.scheme_id, a.level_id)).or_insert_with(|| {
                area_faces(s.area_lines.iter().filter(|l| l.scheme_id == a.scheme_id && l.level_id == a.level_id))
            });
            let at = p2(a.at[0], a.at[1]);
            let own = faces.iter().enumerate().filter(|(_, f)| pt_in_poly(at, f)).min_by(|a, b| poly_area(a.1).abs().partial_cmp(&poly_area(b.1).abs()).unwrap_or(std::cmp::Ordering::Equal)).map(|f| f.0);
            match own {
                Some(i) => {
                    let inside = |f: &Vec<P2>| f.iter().all(|p| pt_in_poly(*p, &faces[i]));
                    (faces[i].clone(), faces.iter().enumerate().filter(|(k, f)| *k != i && inside(f)).map(|(_, f)| f.clone()).collect())
                }
                None => Default::default(),
            }
        } else {
            x.shapes.get(&a.id).map(room_outline).unwrap_or_default()
        };
        let size = (poly_area(&outline).abs() - holes.iter().map(|h| poly_area(h).abs()).sum::<f64>()).max(0.0);
        // (for study: BIMCRAFT_STUDY_OUTLINE = the name of an area prints its outline, what
        // stands apart inside it, and the boundary lines of its plan)
        if cfg!(test) && std::env::var("BIMCRAFT_STUDY_OUTLINE").ok().as_deref() == Some(a.name.as_str()) {
            let row = |p: &Vec<P2>| p.iter().map(|q| format!("{:.2},{:.2}", q.x, q.y)).collect::<Vec<_>>().join(" ");
            println!("OUTLINE {:?} {} at {:.2},{:.2} size {:.1} of outline {:.1}", a.name, a.number, a.at[0], a.at[1], size, poly_area(&outline).abs());
            println!("   {}", row(&outline));
            for h in &holes {
                println!("   apart inside: {}", row(h));
            }
            for l in s.area_lines.iter().filter(|l| l.scheme_id == a.scheme_id && l.level_id == a.level_id) {
                println!("   LINE {:?} shifts {:?}", l.pts.iter().map(|p| format!("{:.2},{:.2}", p[0], p[1])).collect::<Vec<_>>(), l.shifts);
            }
        }
        let around = poly_perimeter(&outline) + holes.iter().map(|h| poly_perimeter(h)).sum::<f64>();
        let mut words: Vec<(i64, String)> = a.texts.iter().filter_map(|(id, raw)| plain_value(*id, raw, &x.parts.defs, &x.parts.materials, d.units, d.area_step).map(|w| (*id, w))).collect();
        if a.scheme_id > 0 {
            let word = match x.parts.area_uses.get(&a.use_id) {
                Some(0) => "Gross Building Area",
                Some(1) | Some(3) => "Exterior Area",
                Some(2) => "Building Common Area",
                Some(4) => "Floor Area",
                Some(5) => "Major Vertical Penetration",
                Some(6) => "Office Area",
                Some(7) => "Store Area",
                _ => "",
            };
            if !word.is_empty() {
                words.push((AREA_TYPE, word.to_string()));
            }
        }
        if a.scheme_id <= 0 {
            words.push((-1006920, fmt_len(a.height, units)));
            if let Some(l) = level_of(&d, a.upper_level_id) {
                words.push((-1006922, l.name));
            }
            words.push((-1006924, fmt_len(a.upper_offset, units)));
            words.push((-1006925, fmt_len(a.lower_offset, units)));
        }
        d.areas.push(AreaInfo {
            scheme: if a.scheme_id > 0 { x.parts.area_schemes.get(&a.scheme_id).cloned().unwrap_or_default() } else { String::new() },
            level: level.map(|l| l.id).unwrap_or(0),
            number: a.number.clone(),
            name: a.name.clone(),
            area: size,
            around: if size > 0.0 { around } else { 0.0 },
            phase: phase_no(a.phase_id),
            words,
        });
    }
    // placed groups, for the schedules that list them: the words of the type, then its own
    for g in &x.parts.groups {
        let Some((ty, of_type)) = x.parts.group_types.get(&g.type_id).filter(|t| !t.0.is_empty()) else { continue };
        let mut words: Vec<(i64, String)> = vec![(GROUP_OFFSET, fmt_len(g.offset, units))];
        for (id, raw) in g.texts.iter().chain(of_type) {
            if !words.iter().any(|w| w.0 == *id) {
                if let Some(w) = plain_value(*id, raw, &x.parts.defs, &x.parts.materials, d.units, d.area_step) {
                    words.push((*id, w));
                }
            }
        }
        d.groups.push(GroupInfo { ty: ty.clone(), level: level_of(&d, g.level_id).map(|l| l.id).unwrap_or(0), words });
    }
    // numbers that came with elements are written out now that their measures are known
    write_out_values(&mut d, &x.parts.defs, &x.parts.materials);
    // the mark and the comments the file gives show as the element's own
    for e in d.elems.iter_mut().filter(|e| e.file_id != 0 && e.kind != Kind::Room) {
        let word = |n: i64| e.params.iter().find(|p| p.0 == n).map(|p| p.1.clone());
        let (mark, comments) = (word(-1001203), word(-1010106));
        if e.mark.is_empty() {
            e.mark = mark.unwrap_or_default();
        }
        if let Some(c) = comments {
            e.comments = c;
        }
    }

    // the project's own details
    let detail = |id: i64| s.project.iter().find(|p| p.0 == id).map(|p| p.1.clone()).filter(|t| !t.is_empty());
    if let Some(t) = detail(-1006316) {
        d.info.number = t;
    }
    if let Some(t) = detail(-1006319) {
        d.info.client = t;
    }
    if let Some(t) = detail(-1006318) {
        d.info.address = t;
    }
    if let Some(t) = detail(-1006320) {
        d.info.status = t;
    }
    if let Some(t) = detail(-1006321) {
        d.info.issue_date = t;
    }

    // the file's own drawings take the place of the ones a new project starts with
    let default_scale = d.default_scale();
    let usable = move |s: f64| if s >= 1.0 { s } else { default_scale };
    let first_scale = f.views.iter().find(|v| !v.template && v.kind == "floor plan" && v.scale >= 1.0).map(|v| v.scale);
    if let Some(s) = first_scale {
        let detail = crate::app::detail_for_scale(units, s);
        for v in &mut d.views {
            v.scale = s;
            v.detail = detail;
        }
    }
    // file view number -> (BIMCraft view, the point of that drawing where the file's view has its zero)
    let mut made: Vec<(i64, Id, Option<P2>)> = vec![];
    let mut fresh: Vec<View> = vec![];
    let (mut any_plan, mut any_3d, mut any_elev) = (false, false, false);
    let flat = |v: &[f64; 3]| v.iter().all(|x| x.is_finite());
    for v in f.views.iter().filter(|v| !v.template && !v.name.is_empty()).take(600) {
        let scale = usable(v.scale);
        let detail = crate::app::detail_for_scale(units, scale);
        let origin = v.origin.filter(flat);
        let id = d.new_id();
        // how this drawing sees the model, and whether its right and up are the usual ones
        let (kind, proj, straight) = match v.kind.as_str() {
            "floor plan" | "ceiling plan" => {
                let Some(level) = level_of(&d, v.level_id) else { continue };
                let straight = matches!((v.right, v.up), (Some(r), Some(u)) if (r[0] - 1.0).abs() < 1e-6 && (u[1] - 1.0).abs() < 1e-6);
                let kind = if v.kind == "floor plan" { ViewKind::Plan } else { ViewKind::Ceiling };
                // (its view range, each plane measured from the level it names: kept as heights
                // above its own level; one with no limit, far above or below it)
                let above = d.levels.iter().filter(|l| l.elev > level.elev + 1e-6).map(|l| l.elev).fold(f64::NAN, f64::min);
                let plane = |k: usize, up: bool| -> Option<f64> {
                    let (l, h) = v.range[k]?;
                    match l {
                        -3 => Some(h),
                        -2 if above.is_finite() => Some(above + h - level.elev),
                        -2 | -4 | -1 => Some(if up { crate::model::UNLIMITED } else { -crate::model::UNLIMITED }),
                        _ => level_of(&d, l).map(|from| from.elev + h - level.elev),
                    }
                };
                let cut = plane(0, true).filter(|c| c.abs() < crate::model::UNLIMITED);
                let range = match (plane(1, true), plane(2, false), plane(3, false)) {
                    (Some(t), Some(b), Some(dp)) => Some([t, b, dp]),
                    _ => None,
                };
                fresh.push(View { id, kind, name: v.name.clone(), level: level.id, scale, detail, cut, range, ..Default::default() });
                any_plan = true;
                (kind, Proj::Plan, straight)
            }
            "3D view" => {
                let Some(t) = v.toward.filter(flat) else { continue };
                let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
                if len < 1e-6 {
                    continue;
                }
                // BIMCraft looks along the opposite of the file's "toward the eye" direction
                let fwd = [-t[0] / len, -t[1] / len, -t[2] / len];
                let pitch = (-fwd[2]).clamp(-1.0, 1.0).asin();
                let yaw = if fwd[0].abs() + fwd[1].abs() < 1e-9 { 0.0 } else { fwd[1].atan2(fwd[0]) };
                fresh.push(View { id, kind: ViewKind::ThreeD, name: v.name.clone(), scale, detail, yaw, pitch, ..Default::default() });
                any_3d = true;
                (ViewKind::ThreeD, Proj::ThreeD(yaw, pitch), true)
            }
            "section or elevation" => {
                let Some(t) = v.toward.filter(flat) else { continue };
                let len = (t[0] * t[0] + t[1] * t[1]).sqrt();
                if len < 0.99 || t[2].abs() > 0.01 {
                    continue;
                }
                let dir = (-t[1] / len).atan2(-t[0] / len);
                fresh.push(View { id, kind: ViewKind::Elevation, name: v.name.clone(), dir, scale, detail, ..Default::default() });
                any_elev = true;
                (ViewKind::Elevation, Proj::Elevation(dir), true)
            }
            "drafting view" | "legend" => {
                fresh.push(View { id, kind: if v.kind == "legend" { ViewKind::Legend } else { ViewKind::Drafting }, name: v.name.clone(), scale, detail, ..Default::default() });
                (ViewKind::Drafting, Proj::Plan, true)
            }
            _ => continue,
        };
        // what the file says about the drawing itself: how much detail it shows, and the
        // words lists of views show (its kind as "family: type", discipline, title on a
        // sheet, view template and phase filter)
        if let Some(view) = fresh.last_mut() {
            view.file_id = v.id;
            if (1..=3).contains(&v.detail) {
                view.detail = (v.detail - 1) as u8;
            }
            view.style = match v.surfaces {
                1 => 0,
                2 => 1,
                3 | 4 => 2,
                5 | 6 | 8 => 4,
                7 => 3,
                _ => view.style,
            };
            if let Some(t) = f.view_types.iter().find(|t| t.0 == v.type_id) {
                view.words.push((-1139998, format!("{}: {}", t.1, t.2)));
            }
            let discipline = match v.discipline {
                1 => "Architectural",
                2 => "Structural",
                4 => "Mechanical",
                8 => "Electrical",
                16 => "Plumbing",
                4095 => "Coordination",
                _ => "",
            };
            if !discipline.is_empty() {
                view.words.push((-1005163, discipline.to_string()));
            }
            if !v.title.is_empty() {
                view.words.push((-1005114, v.title.clone()));
            }
            let template = f.views.iter().find(|t| t.template && t.id == v.template_id).map(|t| t.name.clone()).unwrap_or_else(|| "<None>".to_string());
            view.words.push((-1005199, template));
            if let Some(p) = f.phase_filters.iter().find(|p| p.0 == v.phase_filter_id) {
                view.words.push((-1012103, p.1.clone()));
            }
            view.words.push((-1012202, f.scope_boxes.iter().find(|b| b.0 == v.scope_box_id).map(|b| b.1.clone()).unwrap_or_else(|| "None".to_string())));
            // (the collection of the sheet the view is on)
            let sheet = placed.iter().find(|p| p.view_id == v.id).and_then(|p| f.sheets.iter().find(|s| s.id == p.sheet_id));
            if let Some(c) = sheet.and_then(|s| f.collections.iter().find(|c| c.0 == s.collection_id)) {
                view.words.push((-1005221, c.1.clone()));
            }
            // a view through a camera is kept with a picture larger than life: it has no scale
            view.no_scale = v.kind == "3D view" && v.scale > 0.0 && v.scale < 1.0;
        }
        // the phase of work the drawing shows (a drafting view or legend shows none)
        if kind != ViewKind::Drafting {
            if let Some(view) = fresh.last_mut() {
                view.phase = phase_no(v.phase_id);
                view.phase_filter = filter_of(v.phase_filter_id);
            }
        }
        made.push((v.id, id, origin.filter(|_| straight).map(|o| project(proj, o))));
        // the box the drawing is cropped to
        if let Some(c) = s.crops.iter().find(|c| c.view_id == v.id).filter(|_| straight && kind != ViewKind::Drafting && !(v.kind == "3D view" && v.scale > 0.0 && v.scale < 1.0)) {
            // (the box of a view through a camera lies on the camera's picture, not in the
            // drawing: such a view shows whole)
            let base = project(proj, c.origin);
            if let Some(view) = fresh.last_mut() {
                view.crop = Some((base + p2(c.lo[0], c.lo[1]), base + p2(c.hi[0], c.hi[1])));
            }
        }
    }
    d.views.retain(|v| match v.kind {
        ViewKind::Plan | ViewKind::Ceiling => !any_plan,
        ViewKind::ThreeD => !any_3d,
        ViewKind::Elevation => !any_elev,
        _ => true,
    });
    // plans in the order of their levels, lowest first
    let elev_of = |d: &Doc, v: &View| d.levels.iter().find(|l| l.id == v.level).map(|l| l.elev).unwrap_or(0.0);
    fresh.sort_by(|a, b| elev_of(&d, a).partial_cmp(&elev_of(&d, b)).unwrap_or(std::cmp::Ordering::Equal));
    let n_views = fresh.len();
    d.views.extend(fresh);

    // schedules that list the sheets are made again from the sheets; the others are not read
    let mut lists: Vec<(i64, Id)> = vec![];
    for sch in &s.schedules {
        if lists.iter().any(|l| l.0 == sch.schedule_id) {
            continue;
        }
        let Some(v) = f.views.iter().find(|v| v.id == sch.schedule_id && v.kind == "schedule") else { continue };
        if s.lists.iter().any(|l| l.id == sch.schedule_id && l.category == SHEETS) {
            // (one that lists sheets by its own columns is made below, with the others)
            continue;
        }
        let lower = v.name.to_lowercase();
        if lower.contains("sheet") && (lower.contains("index") || lower.contains("list")) {
            let id = d.new_id();
            d.views.push(View { id, kind: ViewKind::Schedule, file_id: sch.schedule_id, name: v.name.clone(), scale: 1.0, sheet_list: true, ..Default::default() });
            lists.push((sch.schedule_id, id));
        }
    }
    // the other schedules come in with their own name and columns when they list something
    // BIMCraft keeps; the rows are filled from the project (the file does not keep them)
    let (mut n_schedules, mut n_schedules_out, mut n_filters_out) = (0, 0, 0);
    // which kinds of thing came with words under which numbers
    let has_words: std::collections::HashSet<(Kind, i64)> = d.elems.iter().flat_map(|e| e.params.iter().map(move |p| (e.kind, p.0))).collect();
    let cat_words: std::collections::HashSet<(i64, i64)> = d.elems.iter().filter(|e| e.cat != 0).flat_map(|e| e.params.iter().flat_map(move |p| [(e.cat, p.0), (-1, p.0)])).collect();
    let view_words: std::collections::HashSet<i64> = d.views.iter().flat_map(|v| v.words.iter().map(|p| p.0)).collect();
    // what the sheets say about themselves: typed-in values, collection and date of issue
    let sheet_words: Vec<(i64, Vec<(i64, String)>)> = f
        .sheets
        .iter()
        .map(|s| {
            let mut words: Vec<(i64, String)> = vec![];
            for (id, raw) in &s.words {
                if let Some(w) = plain_value(*id, raw, &x.parts.defs, &x.parts.materials, d.units, d.area_step) {
                    words.push((*id, w));
                }
            }
            words.push((-1007421, f.collections.iter().find(|c| c.0 == s.collection_id).map(|c| c.1.clone()).unwrap_or_else(|| "<None>".to_string())));
            if !s.issued.is_empty() && !words.iter().any(|w| w.0 == -1006322) {
                words.push((-1006322, s.issued.clone()));
            }
            (s.id, words)
        })
        .collect();
    let area_words: std::collections::HashSet<i64> = d.areas.iter().flat_map(|a| a.words.iter().map(|w| w.0)).collect();
    let group_words: std::collections::HashSet<i64> = d.groups.iter().flat_map(|g| g.words.iter().map(|w| w.0)).collect();
    let has_other = |of: &str, id: i64| match of {
        "views" => view_words.contains(&id),
        "areas" | "spaces" => area_words.contains(&id),
        "groups" => group_words.contains(&id),
        "sheets" => sheet_words.iter().any(|s| s.1.iter().any(|w| w.0 == id)),
        "levels" => f.level_words.iter().any(|l| l.iter().any(|w| w.0 == id)),
        "grids" => f.grid_words.iter().any(|g| g.iter().any(|w| w.0 == id)),
        _ => false,
    };
    for sch in &s.lists {
        if lists.iter().any(|l| l.0 == sch.id) || sch.category == REVISIONS || sch.name.starts_with('<') {
            continue;
        }
        if !f.views.iter().any(|v| v.id == sch.id && v.kind == "schedule") {
            continue;
        }
        let (kind, of) = match schedule_lists(sch.category) {
            Some(Listed::Kind(k)) => (Some(k), ""),
            Some(Listed::Other(of)) => (None, of),
            Some(Listed::Category) => (None, "category"),
            None => {
                n_schedules_out += 1;
                continue;
            }
        };
        // a column shows a value only where BIMCraft keeps it for the things listed; the
        // others stay blank
        let mut cols: Vec<SchedCol> = sch
            .cols
            .iter()
            .map(|c| {
                // (first the values BIMCraft keeps itself, then the words that came with the
                // file under the column's own number)
                let what = Some(schedule_value(c.value))
                    .filter(|w| !w.is_empty() && (schedule_keeps(kind, of, w) || (sch.by_material && *w == "material") || (sch.category == PANELS && matches!(*w, "width" | "height" | "area"))))
                    .map(|w| w.to_string())
                    .or_else(|| kind.filter(|k| has_words.contains(&(*k, c.value))).map(|_| format!("#{}", c.value)))
                    .or_else(|| Some(format!("#{}", c.value)).filter(|_| kind.is_none() && (has_other(of, c.value) || (of == "category" && cat_words.contains(&(sch.category, c.value))))))
                    .unwrap_or_default();
                let (formula, measure) = c.formula.clone().map(|(f, m)| (Some(f), m)).unwrap_or_default();
                SchedCol { head: c.heading.clone(), what: if formula.is_some() { "formula".to_string() } else { what }, hidden: c.hidden, total: c.totals, formula, measure }
            })
            .collect();
        if cols.iter().all(|c| c.hidden) {
            n_schedules_out += 1;
            continue;
        }
        let mut sort: Vec<usize> = sch.sort.iter().map(|by| by.col).collect();
        // a column without values cannot start groups: no heading or total rows for it
        let mut group: Vec<u8> = sch.sort.iter().map(|by| if cols[by.col].what.is_empty() { 0 } else { (by.grouping & (2 | 4 | 16 | 32 | 64)) as u8 } | by.downwards as u8).collect();
        // rows are shared by elements that agree in the sorted columns; where one of those
        // is a value BIMCraft does not keep, the type stands in for it (estimated), so that
        // different types do not fall into one row
        if !sch.itemized && sort.iter().any(|c| cols[*c].what.is_empty()) && schedule_keeps(kind, of, "family and type") {
            cols.push(SchedCol { head: String::new(), what: "family and type".to_string(), hidden: true, total: false, ..Default::default() });
            sort.push(cols.len() - 1);
            group.push(0);
        }
        // filters are kept where BIMCraft has the column's values and the way of comparing is
        // one for words; a filter on a level names the level by its number in the file
        let mut filters = vec![];
        for by in &sch.filters {
            let how = match by.how {
                2 => "equal",
                3 => "not equal",
                8 => "contains",
                9 => "not contains",
                10 => "begins",
                11 => "not begins",
                12 => "ends",
                13 => "not ends",
                _ => "",
            };
            // (only on words BIMCraft has as the file had them)
            let col = by.col.filter(|c| matches!(cols[*c].what.as_str(), "mark" | "type" | "family" | "family and type" | "material" | "level" | "name" | "number" | "scale" | "sheet number" | "sheet name" | "phase" | "detail") || cols[*c].what.starts_with('#'));
            let text = match (&by.value, col.map(|c| cols[c].what.as_str())) {
                (RvtFilterValue::Words(t), Some(_)) => Some(t.clone()),
                // (a scale is compared as the whole number it is written as)
                (RvtFilterValue::Whole(n), Some("scale")) => Some(n.to_string()),
                // (a collection of sheets is named by its number, -1 for sheets in none; a
                // family and type by the number of the type)
                (RvtFilterValue::Element(id), Some("#-1007421")) => Some(f.collections.iter().find(|c| c.0 == *id).map(|c| c.1.clone()).unwrap_or_else(|| "<None>".to_string())),
                (RvtFilterValue::Element(id), Some("family and type")) => x.parts.symbols.get(id).map(|s| format!("{}: {}", x.parts.families.get(&s.family_id).map(|f| f.name.as_str()).unwrap_or(""), s.name)),
                (RvtFilterValue::Element(id), Some("level")) => f.level_ids.iter().position(|l| l == id).and_then(|i| f.levels.get(i)).map(|l| l.0.clone()),
                _ => None,
            };
            match (col, text) {
                (Some(col), Some(text)) if !how.is_empty() => filters.push(SchedFilter { col, how: how.to_string(), text }),
                _ => n_filters_out += 1,
            }
        }
        // titles above groups of columns: the heading rows the original last showed, less
        // the columns' own headings (those rows count the shown columns only)
        let heads: Vec<Vec<String>> = {
            let shown: Vec<&SchedCol> = cols.iter().filter(|c| !c.hidden).collect();
            sch.head_rows
                .iter()
                .map(|row| {
                    let mut line = vec![String::new(); shown.len()];
                    for (c, text) in row {
                        if shown.get(*c).map(|col| col.head != *text).unwrap_or(false) {
                            line[*c] = text.clone();
                        }
                    }
                    line
                })
                .filter(|line| line.iter().any(|t| !t.is_empty()))
                .collect()
        };
        let id = d.new_id();
        d.views.push(View {
            id,
            kind: ViewKind::Schedule,
            file_id: sch.id,
            name: sch.name.clone(),
            scale: 1.0,
            sched_kind: kind,
            sched_of: of.to_string(),
            sched_cat: if of == "category" { sch.category } else { 0 },
            sched_by_material: sch.by_material,
            sched_scheme: x.parts.area_schemes.get(&sch.scheme_id).cloned().unwrap_or_default(),
            sched_cols: cols,
            sched_sort: sort,
            sched_group: group,
            sched_fold: !sch.itemized,
            sched_total: sch.grand_total.clone(),
            sched_filters: filters,
            sched_heads: heads,
            phase: f.phases.iter().position(|p| p.0 == sch.phase_id).map(|i| (i + 1).min(255) as u8).unwrap_or(0),
            // (a schedule is a view too: its phase filter is kept with it the same way)
            phase_filter: f.views.iter().find(|v| v.id == sch.id).and_then(|v| filter_of(v.phase_filter_id)),
            ..Default::default()
        });
        lists.push((sch.id, id));
        n_schedules += 1;
    }

    // paper for sheets without a title block: the smallest usual size that holds everything
    // the file puts on its sheets
    let on_sheet = |id: i64| f.sheets.iter().any(|s| s.id == id);
    let (mut far_x, mut far_y) = (0.0f64, 0.0f64);
    for p in placed.iter().filter(|p| on_sheet(p.sheet_id)) {
        far_x = far_x.max(p.at[0]);
        far_y = far_y.max(p.at[1]);
    }
    for n in s.notes.iter().filter(|n| n.family_id == -1 && on_sheet(n.view_id)) {
        far_x = far_x.max(n.at[0] + n.box_width * n.along[0].abs());
        far_y = far_y.max(n.at[1]);
    }
    let papers: &[(f64, f64)] = match units {
        UnitSys::Metric => &[(841.0 / 304.8, 594.0 / 304.8), (1189.0 / 304.8, 841.0 / 304.8)],
        UnitSys::Imperial => &[(3.0, 2.0), (3.5, 2.5), (4.0, 3.0)],
    };
    let guessed = papers.iter().find(|p| far_x <= p.0 && far_y <= p.1).or(papers.last()).copied();

    let mut pictures = Pictures { stored: &s.pixels, made: vec![] };
    let first_level = d.levels.first().map(|l| l.id).unwrap_or(0);
    let (mut sheets, mut on_sheets, mut n_notes, mut n_lines, mut n_pictures, mut n_blocks) = (0, 0, 0, 0, 0, 0);
    for sh in f.sheets.iter().take(300) {
        let id = d.new_id();
        let mut list = vec![];
        let mut scales: Vec<f64> = vec![];
        for p in placed.iter().filter(|p| p.sheet_id == sh.id) {
            let Some((_, view, anchor)) = made.iter().find(|m| m.0 == p.view_id) else { continue };
            let pid = d.new_id();
            list.push(Placed { id: pid, view: *view, pos: p2(p.at[0], p.at[1]), anchor: *anchor, label: p.label.map(|l| p2(l[0], l[1])) });
            if let Some(v) = d.views.iter().find(|v| v.id == *view).filter(|v| !matches!(v.kind, ViewKind::Drafting | ViewKind::Legend)) {
                if !scales.contains(&v.scale) {
                    scales.push(v.scale);
                }
            }
            on_sheets += 1;
        }
        for sch in s.schedules.iter().filter(|x| x.sheet_id == sh.id) {
            let Some((_, view)) = lists.iter().find(|l| l.0 == sch.schedule_id) else { continue };
            let pid = d.new_id();
            list.push(Placed { id: pid, view: *view, pos: p2(sch.at[0], sch.at[1]), anchor: None, label: None });
            on_sheets += 1;
        }
        // the title block: a family placed on the sheet; its lines give the paper's size
        let mut paper = guessed;
        let mut bare = false;
        for i in s.instances.iter().filter(|i| i.family_id == -1 && i.view_id == sh.id && i.title_block) {
            let Some(fam) = s.family_of(i.symbol_id) else { continue };
            let place = Place::none().then(i);
            let (mut hi_x, mut hi_y, mut any) = (0.0f64, 0.0f64, false);
            for l in s.lines.iter().filter(|l| l.family_id == fam) {
                for p in &l.pts {
                    let q = place.point(*p);
                    hi_x = hi_x.max(q.x);
                    hi_y = hi_y.max(q.y);
                    any = true;
                }
            }
            if any && hi_x > 0.5 && hi_y > 0.5 {
                paper = Some((hi_x, hi_y));
                bare = true;
                n_blocks += 1;
            }
        }
        let scale = match scales.as_slice() {
            [] => String::new(),
            [one] => crate::ui::scale_text(*one, units),
            _ => "As indicated".to_string(),
        };
        let words = sheet_words.iter().find(|s| s.0 == sh.id).map(|s| s.1.clone()).unwrap_or_default();
        d.views.push(View { id, kind: ViewKind::Sheet, file_id: sh.id, words, unlisted: sh.unlisted, name: sh.name.clone(), sheet_no: sh.number.clone(), scale: 1.0, placed: list, paper, bare, ..Default::default() });
        let labels = LabelValues { project: &s.project, sheet_no: &sh.number, sheet_name: &sh.name, scale };
        let (a, b, c) = add_annotations(&mut d, id, first_level, s, -1, sh.id, Place::none(), &labels, &mut pictures, 0);
        n_notes += a;
        n_lines += b;
        n_pictures += c;
        sheets += 1;
    }

    // notes, lines and pictures in plans and drafting views
    let labels = LabelValues { project: &s.project, sheet_no: "", sheet_name: "", scale: String::new() };
    for (file_view, view, _) in &made {
        if !d.views.iter().any(|v| v.id == *view && matches!(v.kind, ViewKind::Plan | ViewKind::Ceiling | ViewKind::Drafting | ViewKind::Legend)) {
            continue;
        }
        let (a, b, c) = add_annotations(&mut d, *view, first_level, s, -1, *file_view, Place::none(), &labels, &mut pictures, 0);
        n_notes += a;
        n_lines += b;
        n_pictures += c;
    }

    lines.push(format!("Brought in: {} levels, {} grids, {} walls, {} wall types, {} stair types.", d.levels.len(), d.grids.len(), walls, n_wall_types, n_stair_types));
    if ducts + pipes + trays + flexible.len() > 0 {
        lines.push(format!("Building services: {} ducts, {} pipes, {} cable trays and conduits (straight runs, coloured by what they carry), {} flexible ducts and pipes (drawn as chains of short pieces along their curves), and {} pieces of fittings and equipment (elbows, tees and the ways through units, drawn as short runs).", ducts, pipes, trays, flexible.len(), fittings));
    }
    lines.push(format!("Drawings: {} of the file's own views, {} sheets ({} with their own title block) with {} views and schedules placed on them, {} text notes and labels, {} drawn lines, {} pictures.", n_views, sheets, n_blocks, on_sheets, n_notes, n_lines, n_pictures));
    if got.floors + got.ceilings + got.roofs + got.rooms + got.doors + got.windows + got.others > 0 {
        lines.push(format!(
            "Also brought in: {} floors, {} ceilings, {} roofs, {} rooms, {} doors and {} windows in their walls, {} other placed families (furniture, fixtures, equipment, planting). {} of these are drawn in their true shapes (roof slopes, holes in floors, frames and glass, the real outlines of furniture); the rest as plain slabs and boxes of their real size.",
            got.floors, got.ceilings, got.roofs, got.rooms, got.doors, got.windows, got.others, got.shaped
        ));
    }
    if got.stairs + got.railings + got.trims + got.panels + got.mullions > 0 {
        lines.push(format!(
            "Brought in by their true shapes: {} stair parts (runs, landings, supports), {} railings and rails, {} wall trims, {} curtain panels and {} mullions, in the colours of their materials.",
            got.stairs, got.railings, got.trims, got.panels, got.mullions
        ));
    }
    if got.left_out > 0 {
        lines.push(format!("{} placed families and outlines were left out: their kind is not drawn here, their type could not be read, or no wall was found for them.", got.left_out));
    }
    if n_linked > 0 {
        let names: Vec<String> = x.linked.iter().map(|l| l.0.file.clone()).collect();
        lines.push(format!("Linked files shown in grey: {} walls, {} floors and roofs from {}.", n_linked, n_linked_slabs, names.join(", ")));
    }
    let missing: Vec<String> = s.links.iter().filter(|l| !x.linked.iter().any(|k| k.0.file == l.file)).map(|l| l.file.clone()).collect();
    if !missing.is_empty() {
        lines.push(format!("Linked files not shown (not found next to this file, or nothing readable in them): {}.", missing.join(", ")));
    }
    if n_schedules + n_schedules_out > 0 {
        lines.push(format!(
            "Schedules: {} came in with their own names, columns, sorting, group headings, totals and shared rows; their rows are filled from what BIMCraft keeps (columns for values it does not keep stay blank). {} of their filters could not be applied (they compare values BIMCraft does not keep), so those schedules list more than the original's. {} schedules of things BIMCraft does not list apart (revisions, typed-in lists, seating and the like) were left out. Areas are measured from their boundary lines; a few can differ from the original's by some percent.",
            n_schedules, n_filters_out, n_schedules_out
        ));
    }
    lines.push("Not brought in yet: the true shapes of fittings (shown as short runs); pictures of materials (their colours and line patterns are used); small details of shapes (handles, bevels) are left out to keep drawing fast; title block parts that are switched on and off by the sheet's type are all shown.".to_string());
    lines.push(format!("Lengths are shown in {}.", if units == UnitSys::Metric { "millimetres" } else { "feet and inches" }));
    lines.extend(f.notes.iter().cloned());
    (d, lines)
}

/// "762.00 mm", "2' 6\"", "30 in" and plain numbers, as feet. Plain numbers count in `fallback`.
/// (Family files often give the unit twice, the second time written out: "36\" &quot;",
/// "150 mm mm"; that counts once.)
pub(crate) fn family_len(text: &str, fallback: UnitSys) -> Option<f64> {
    let t = text.trim().replace("&quot;", "\"");
    let t = t.as_str();
    let split = t.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(t.len());
    let unit = t[split..].trim().to_lowercase();
    let words: Vec<&str> = unit.split_whitespace().collect();
    let unit = if words.len() > 1 && words.iter().all(|w| *w == words[0]) { words[0].to_string() } else { unit };
    let (num, unit) = (t[..split].parse::<f64>().ok()?, unit);
    let feet = match unit.as_str() {
        "mm" | "millimeters" | "millimetres" => num / 304.8,
        "cm" | "centimeters" | "centimetres" => num / 30.48,
        "m" | "meters" | "metres" => num / 0.3048,
        "in" | "inches" | "\"" => num / 12.0,
        "ft" | "feet" | "'" => num,
        "" => match fallback {
            UnitSys::Metric => num / 304.8,
            UnitSys::Imperial => num,
        },
        // (feet and inches, as in 2' - 10 1/2", whatever units the project uses)
        _ if t.contains('\'') || t.contains('"') => return parse_len(t, UnitSys::Imperial),
        _ => return parse_len(t, fallback),
    };
    Some(feet)
}

/// Adds a family file's types to the project as types of the matching kind. Returns how many
/// were added and what kind they became.
pub fn add_family(d: &mut Doc, fam: &RvtFamily) -> (usize, Kind) {
    add_family_with(d, fam, None)
}
/// The same, with the shape the family file was saved with: things placed with the new
/// types show it. A door or window shows it fitted to each of its sizes (`reshape_opening`).
/// How much each type of a family file stretches the shape the file was saved with, along
/// x, y and z. A family file keeps the shape of one size only. When the sizes one of its
/// types lists (width, depth or length, height, diameter) fit the box around that shape,
/// that type is the one the shape was saved for, and it tells which size runs along which
/// side: every other type then shows the shape stretched to its own sizes. Sides no listed
/// size fits stay as they are. (Own rule: the rules inside the family are not followed.)
pub fn family_stretch(fam: &RvtFamily, shape: &crate::rvt_shapes::RvtShape, units: UnitSys) -> Vec<[f64; 3]> {
    const SIZES: [&str; 5] = ["Width", "Depth", "Length", "Height", "Diameter"];
    let sizes: Vec<Vec<Option<f64>>> = fam.types.iter().map(|(_, params)| SIZES.iter().map(|s| params.iter().find(|(n, _)| n.eq_ignore_ascii_case(s)).and_then(|(_, v)| family_len(v, units)).filter(|v| *v > 1e-6 && *v < 1000.0)).collect()).collect();
    let side = [0, 1, 2].map(|k| shape.hi[k] - shape.lo[k]);
    let fits = |v: f64, e: f64| e > 1e-6 && (v - e).abs() <= (0.01 * e).max(mm(1.0));
    // the type that fits best, and for each side the size that runs along it
    let mut best: Option<(usize, [Option<usize>; 3], usize)> = None;
    for (t, s) in sizes.iter().enumerate() {
        let (mut used, mut along, mut n) = ([false; 5], [None; 3], 0);
        for a in [2, 0, 1] {
            // (a height runs upward, the others sideways; a diameter runs along both sides)
            let found = (0..5).find(|p| (*p == 3) == (a == 2) && (!used[*p] || *p == 4) && s[*p].is_some_and(|v| fits(v, side[a])));
            if let Some(p) = found {
                used[p] = true;
                along[a] = Some(p);
                n += 1;
            }
        }
        if n > best.map(|b| b.2).unwrap_or(0) {
            best = Some((t, along, n));
        }
    }
    let Some((saved, along, _)) = best else { return vec![[1.0; 3]; fam.types.len()] };
    sizes.iter().map(|s| [0, 1, 2].map(|a| along[a].and_then(|p| Some((s[p]? / sizes[saved][p]?).clamp(0.02, 50.0))).unwrap_or(1.0))).collect()
}

/// Which of a door or window family's sizes its file's shape was saved at, and the height in
/// the family where its opening starts: (width, height, bottom of the opening). The shape is the
/// opening with frame and trim around it, the same width at every size; the size saved is the
/// first listed whose opening fits inside the shape that way. A door opens from the family's
/// floor; a window's opening is taken to sit in the middle of the shape's height (its sill
/// height in the family is not among the sizes the file lists). Own rule, worked out from the
/// sample families against the shapes a project keeps for each of their sizes.
pub fn opening_fit(fam: &RvtFamily, s: &crate::rvt_shapes::RvtShape, kind: Kind, units: UnitSys) -> Option<(f64, f64, f64)> {
    let half = s.hi[0].max(-s.lo[0]);
    let span = s.hi[2] - s.lo[2];
    fam.types.iter().find_map(|(_, params)| {
        let get = |n: &str| params.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).and_then(|(_, v)| family_len(v, units)).filter(|v| *v > 0.1 && *v < 100.0);
        let (w, h) = (get("Width")?, get("Height")?);
        let tx = half - w * 0.5;
        if !(-1e-3..=1.0).contains(&tx) {
            return None;
        }
        if kind == Kind::Door {
            let tz = s.hi[2] - h;
            (s.lo[2].abs() < 0.05 && (-1e-3..=1.0).contains(&tz)).then_some((w, h, 0.0))
        } else {
            let rest = span - h;
            (-1e-3..=2.0).contains(&rest).then_some((w, h, s.lo[2] + rest.max(0.0) * 0.5))
        }
    })
}

/// A door or window family's shape, saved at `w0` x `h0` with its opening starting at `z0`,
/// fitted to `w` x `h`: what lies near the opening's edges (frame, trim, the leaf's stiles and
/// rails) moves with them and keeps its width, what lies between stretches. The result's
/// opening starts at height 0. (Own rule: the family's own rules are not read.)
/// Also where the faces of the wall the family was made in stand (`opening_wall`).
pub fn reshape_opening(s: &crate::rvt_shapes::RvtShape, kind: Kind, w0: f64, h0: f64, z0: f64, w: f64, h: f64) -> (Vec<ShapeFace>, Option<[f32; 2]>, Vec<crate::model::PlanMark>) {
    let bx = 0.4f64.min(0.3 * w0 * 0.5);
    let inner = (w0 * 0.5 - bx).max(1e-6);
    let kx = (w * 0.5 - bx).max(0.01) / inner;
    let mx = |x: f64| {
        let a = x.abs();
        (if a <= inner { a * kx } else { a + (w - w0) * 0.5 }).copysign(x)
    };
    let bz = 0.4f64.min(0.3 * h0);
    // (a door's foot stands on the floor; a window keeps its sill band too)
    let low = if kind == Kind::Window { bz } else { 0.0 };
    let kz = (h - bz - low).max(0.01) / (h0 - bz - low).max(1e-6);
    let mz = |z: f64| {
        let r = z - z0;
        if r <= low {
            r
        } else if r >= h0 - bz {
            r + (h - h0)
        } else {
            low + (r - low) * kz
        }
    };
    let at = |p: &[f32; 3]| [mx(p[0] as f64) as f32, p[1], mz(p[2] as f64) as f32];
    let faces = s.faces.iter().map(|f| ShapeFace { uv: vec![], mat: 0, pts: f.pts.iter().map(at).collect(), lines: f.lines.as_ref().map(|l| l.iter().map(|[a, b]| [at(a), at(b)]).collect()), glass: f.glass, paint: None, soft: vec![] }).collect();
    let wall = opening_wall(s);
    // its plan symbol, fitted the same way; what a door shows beyond the faces of its wall (the
    // leaf standing open and the arc it sweeps) grows with its width as one piece, about the
    // middle of the opening on that face, so that the arc stays round and meets the far side
    let faces_at = wall.map(|f| [f[0] as f64, f[1] as f64]).unwrap_or([s.lo[1], s.hi[1]]);
    let grow = w / w0.max(1e-6);
    // (a line reaching well past the trim on that face, half a foot and more, is part of the
    // leaf or its swing; the trim and frame keep their own shape)
    let swing = |l: &Vec<[f32; 3]>| -> Option<f64> {
        let out = l.iter().map(|p| p[1] as f64).fold(f64::MIN, f64::max);
        let back = l.iter().map(|p| p[1] as f64).fold(f64::MAX, f64::min);
        (kind == Kind::Door).then_some(()).and(if out > faces_at[1] + 0.5 { Some(faces_at[1]) } else if back < faces_at[0] - 0.5 { Some(faces_at[0]) } else { None })
    };
    let plan = s
        .plan
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let pts = match swing(l) {
                Some(f) => l.iter().map(|p| [p[0] as f64 * grow, f + (p[1] as f64 - f) * grow]).collect(),
                None => l.iter().map(|p| [mx(p[0] as f64), p[1] as f64]).collect(),
            };
            crate::model::PlanMark { pts, closed: false, pen: 1, dash: false, fill: None, levels: s.plan_levels.get(i).copied().unwrap_or(0) }
        })
        .collect();
    (faces, wall, plan)
}

/// Where the faces of the wall a door or window family was made in stand, across the wall:
/// its trim lies on them. They are those of the block of wall it was made in, where the family
/// file keeps one; otherwise, on each side of the middle, the face of the trim's back is the flat
/// face nearest the middle of those about as wide as the widest there. None where a side has
/// no such face. (Own rule, from the sample families.)
pub fn opening_wall(s: &crate::rvt_shapes::RvtShape) -> Option<[f32; 2]> {
    // (the block of wall it was made in, where the file keeps it)
    if let Some([lo, hi]) = s.host.filter(|h| h[0] < -0.01 && h[1] > 0.01) {
        return Some([lo as f32, hi as f32]);
    }
    // flat faces across the wall: their depth and their width along it
    let flat: Vec<(f64, f64)> = s
        .faces
        .iter()
        .filter_map(|f| {
            let (lo, hi) = f.pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1] as f64), a.1.max(p[1] as f64)));
            let (xl, xh) = f.pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[0] as f64), a.1.max(p[0] as f64)));
            (f.pts.len() >= 3 && hi - lo < 1e-4 && lo.abs() > 0.05).then_some((lo, xh - xl))
        })
        .collect();
    let side = |below: bool| -> Option<f32> {
        let here: Vec<(f64, f64)> = flat.iter().copied().filter(|(y, _)| (*y < 0.0) == below).collect();
        let widest = here.iter().map(|f| f.1).fold(0.0, f64::max);
        let near = here.iter().filter(|f| f.1 >= 0.9 * widest && widest > 0.1).map(|f| f.0.abs()).fold(f64::MAX, f64::min);
        (near < 5.0).then_some((if below { -near } else { near }) as f32)
    };
    Some([side(true)?, side(false)?])
}

pub fn add_family_with(d: &mut Doc, fam: &RvtFamily, shape: Option<&crate::rvt_shapes::RvtShape>) -> (usize, Kind) {
    let cat = fam.category.to_lowercase();
    let kind = if cat.contains("door") {
        Kind::Door
    } else if cat.contains("window") {
        Kind::Window
    } else if cat.contains("structural column") {
        Kind::StructColumn
    } else if cat.contains("column") {
        Kind::Column
    } else if cat.contains("plumbing") {
        Kind::Plumbing
    } else if cat.contains("lighting") {
        Kind::Light
    } else if cat.contains("mechanical") {
        Kind::MechEquip
    } else if cat.contains("electrical equipment") {
        Kind::ElecEquip
    } else if cat.contains("site") || cat.contains("planting") {
        Kind::SiteComp
    } else {
        Kind::Furniture
    };
    let base = d.types.iter().find(|t| t.kind == kind).cloned();
    let mut added = 0;
    let opening = matches!(kind, Kind::Door | Kind::Window);
    let shape = shape.filter(|s| !s.faces.is_empty() && (kind.geo() == Geo::Point || opening));
    // a door or window: the size its shape was saved at, and the height its opening starts at
    let fit = if opening { shape.and_then(|s| opening_fit(fam, s, kind, d.units)) } else { None };
    // the shape is kept once, under a number of its own made from the family's name
    let def = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        fam.name.hash(&mut h);
        (1u64 << 62) | (h.finish() >> 3)
    };
    if let Some(s) = shape {
        let faces = s.faces.iter().map(|f| ShapeFace { uv: vec![], mat: 0, pts: f.pts.clone(), lines: f.lines.clone(), glass: f.glass, paint: None, soft: vec![] }).collect();
        std::sync::Arc::make_mut(&mut d.shapes.0).insert(def, ShapeDef { plan: vec![], both: false, faces, cuts: vec![] });
    }
    let stretch = shape.map(|s| family_stretch(fam, s, d.units)).unwrap_or_default();
    for (k, (type_name, params)) in fam.types.iter().enumerate() {
        let get = |names: &[&str]| -> Option<f64> {
            params.iter().find(|(n, _)| names.iter().any(|x| n.eq_ignore_ascii_case(x))).and_then(|(_, v)| family_len(v, d.units)).filter(|v| *v > 1e-6 && *v < 1000.0)
        };
        let name = if type_name.is_empty() { fam.name.clone() } else { format!("{} {}", fam.name, type_name) };
        if name.trim().is_empty() || d.find_type(kind, &name).is_some() {
            continue;
        }
        let (bw, bh, bd) = base.as_ref().map(|b| (b.w, b.h, b.d)).unwrap_or((mm(600.0), mm(750.0), mm(600.0)));
        // (sizes the file does not list are those of its shape)
        let (bw, bh, bd) = shape.map(|s| ((s.hi[0] - s.lo[0]).max(mm(10.0)), (s.hi[2] - s.lo[2]).max(mm(10.0)), (s.hi[1] - s.lo[1]).max(mm(10.0)))).unwrap_or((bw, bh, bd));
        let w = get(&["Width"]).unwrap_or(bw);
        let h = get(&["Height"]).unwrap_or(bh);
        // doors and windows keep the usual third size (sill height and the like); a window
        // from a family file starts where its family puts it
        let depth = if opening { fit.filter(|_| kind == Kind::Window).map(|f| f.2).or(base.as_ref().map(|b| b.d)).unwrap_or(0.0) } else { get(&["Depth", "Length"]).unwrap_or(bd) };
        let material = params.iter().find(|(n, _)| n.to_lowercase().contains("material")).map(|(_, v)| v.clone()).unwrap_or_default();
        if let (true, Some(s)) = (opening, shape) {
            // the shape fitted to this size: frame and trim keep their own width, the leaf or
            // the glass between them grows or shrinks; its opening starts at the frame's zero
            let z0 = fit.map(|f| f.2).unwrap_or(if kind == Kind::Window { s.lo[2] + ((s.hi[2] - s.lo[2]) - h).max(0.0) * 0.5 } else { 0.0 });
            let (faces, wall, plan) = match fit {
                Some((w0, h0, _)) => reshape_opening(s, kind, w0, h0, z0, w, h),
                None => reshape_opening(s, kind, 1.0, 1.0, z0, 1.0, 1.0),
            };
            let top = faces.iter().flat_map(|f| f.pts.iter()).map(|p| p[2] as f64).fold(0.0, f64::max);
            let own = {
                use std::hash::{Hash, Hasher};
                let mut hs = std::collections::hash_map::DefaultHasher::new();
                (&fam.name, type_name).hash(&mut hs);
                (1u64 << 62) | (hs.finish() >> 3)
            };
            std::sync::Arc::make_mut(&mut d.shapes.0).insert(own, ShapeDef { plan, both: false, faces, cuts: s.cuts.clone() });
            d.type_shapes.insert(type_key(kind, &name), ShapeUse { def: own, m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0], top, family: false, wall, hole: Some([(w * 0.5) as f32, h as f32]) });
            // (the hole in the wall is the rough opening the family states, where it does)
            let (rw, rh) = (get(&["Rough Width"]).filter(|r| *r >= w).unwrap_or(w), get(&["Rough Height"]).filter(|r| *r >= h).unwrap_or(h));
            d.types.push(ElemType { kind, name, w: rw, h: rh, d: depth, material });
            added += 1;
            continue;
        }
        if let Some(s) = shape {
            // (each size shows the saved shape stretched to its own sizes, from the family's zero point)
            let f = stretch.get(k).copied().unwrap_or([1.0; 3]);
            d.type_shapes.insert(type_key(kind, &name), ShapeUse { def, m: [f[0], 0.0, 0.0, 0.0, f[1], 0.0, 0.0, 0.0, f[2], 0.0, 0.0, 0.0], top: s.hi[2].max(0.0) * f[2], family: false, wall: None, hole: None });
        }
        d.types.push(ElemType { kind, name, w, h, d: depth, material });
        added += 1;
    }
    (added, kind)
}

/// How many of each kind `add_parts` brought in.
#[derive(Default)]
pub struct PartCounts {
    pub floors: usize,
    pub ceilings: usize,
    pub roofs: usize,
    pub rooms: usize,
    /// rooms that came with their own outline
    pub room_outlines: usize,
    pub doors: usize,
    pub windows: usize,
    pub others: usize,
    pub left_out: usize,
    /// how many came with their true shape
    pub shaped: usize,
    pub panels: usize,
    pub mullions: usize,
    pub stairs: usize,
    pub railings: usize,
    pub trims: usize,
}

/// Files larger than this (bytes) are read one step at a time to keep memory use down.
const LARGE_FILE: u64 = 96 << 20;

/// The original's category number of curtain wall mullions.
const MULLIONS: i64 = -2000171;
/// The category of people, vehicles and other things that only dress a picture.
const ENTOURAGE: i64 = -2001370;

/// The BIMCraft kind that stands for a category of the original (by its category number).
/// Doors and windows are handled apart; fittings come in as short runs; None is left out.
/// The category of the revision lists inside title blocks.
const REVISIONS: i64 = -2006070;
/// From how see-through a material is on (0 to 1) it is drawn as glass. (In the sample clear
/// glass has 0.64 to 1; a tree canopy 0.5 and the white roofing sheet 0.3 are drawn solid.)
const SEE_THROUGH: f64 = 0.55;
/// The number of "Area Type".
const AREA_TYPE: i64 = -1012701;
/// The number of "Origin Level Offset": how far a group's origin stands above its level.
const GROUP_OFFSET: i64 = -1133501;
/// The category of sheets.
const SHEETS: i64 = -2003100;

/// What a schedule lists.
enum Listed {
    Kind(Kind),
    Other(&'static str),
    /// the placed families of the schedule's own category (of every category for -1)
    Category,
}

/// The material a type goes by: that of its thickest layer that names one.
fn main_material(layers: &[(String, f64)]) -> Option<String> {
    layers.iter().filter(|l| !l.0.is_empty()).fold(None, |best: Option<&(String, f64)>, l| if best.map(|b| b.1 >= l.1).unwrap_or(false) { best } else { Some(l) }).map(|l| l.0.clone())
}

/// What a schedule of a category lists in BIMCraft; none when BIMCraft keeps no such things
/// apart (revisions, typed-in lists and the like).
fn schedule_lists(cat: i64) -> Option<Listed> {
    Some(match cat {
        -2000023 => Listed::Kind(Kind::Door),
        -2000014 => Listed::Kind(Kind::Window),
        -2000160 => Listed::Kind(Kind::Room),
        -2000011 => Listed::Kind(Kind::Wall),
        -2000032 => Listed::Kind(Kind::Floor),
        -2000035 => Listed::Kind(Kind::Roof),
        -2000038 => Listed::Kind(Kind::Ceiling),
        -2001120 => Listed::Kind(Kind::Light),
        -2001160 => Listed::Kind(Kind::Plumbing),
        -2001140 => Listed::Kind(Kind::MechEquip),
        -2008013 => Listed::Kind(Kind::AirTerminal),
        -2001040 => Listed::Kind(Kind::ElecEquip),
        -2001060 => Listed::Kind(Kind::ElecFixture),
        -2008099 => Listed::Kind(Kind::Sprinkler),
        -2003100 => Listed::Other("sheets"),
        -2000240 => Listed::Other("levels"),
        -2000220 => Listed::Other("grids"),
        -2000279 => Listed::Other("views"),
        -2003200 => Listed::Other("areas"),
        -2003600 => Listed::Other("spaces"),
        -2000095 => Listed::Other("groups"),
        -1 => Listed::Category,
        c if kind_of_category(c).is_some() => Listed::Category,
        _ => return None,
    })
}

/// Whether BIMCraft keeps a value, the way the file had it, for the things a schedule lists.
fn schedule_keeps(kind: Option<Kind>, of: &str, what: &str) -> bool {
    match (kind, of) {
        (None, "sheets") => matches!(what, "number" | "name" | "count"),
        (None, "levels") => matches!(what, "name" | "elevation" | "count"),
        (None, "grids") => matches!(what, "name" | "length" | "count"),
        (None, "areas" | "spaces") => matches!(what, "number" | "name" | "level" | "area" | "perimeter" | "count"),
        (None, "groups") => matches!(what, "type" | "family" | "family and type" | "level" | "count"),
        (None, "category") => matches!(what, "mark" | "type" | "family" | "family and type" | "level" | "count" | "category"),
        (None, _) => matches!(what, "name" | "level" | "count" | "scale" | "sheet number" | "sheet name" | "phase" | "detail"),
        (Some(Kind::Room), _) => matches!(what, "number" | "name" | "level" | "area" | "perimeter" | "count"),
        (Some(Kind::Door | Kind::Window), _) => matches!(what, "head height" | "mark" |"width" | "height" | "type" | "family" | "family and type" | "level" | "count"),
        (Some(Kind::Wall), _) => matches!(what, "type" | "family" | "family and type" | "width" | "height" | "length" | "area" | "level" | "count"),
        (Some(Kind::Floor | Kind::Roof | Kind::Ceiling), _) => matches!(what, "type" | "family" | "family and type" | "top elevation" | "level" | "area" | "perimeter" | "count"),
        (Some(_), _) => matches!(what, "mark" | "type" | "family" | "family and type" | "level" | "count"),
    }
}

/// Which of the values BIMCraft keeps a schedule column shows, by the number the file gives
/// the value; empty for values BIMCraft does not keep. (The numbers were read off the columns
/// of the Architectural sample's schedules, which still carry the original's own headings:
/// Count, Type, Family, Family and Type, Level, Mark, Comments, Width, Height, Length, Name, Number, Area,
/// Perimeter, Elevation.)
fn schedule_value(param: i64) -> &'static str {
    match param {
        -1152353 => "count",
        -1002050 => "type",
        -1002051 => "family",
        -1002052 | -1139998 => "family and type",
        -1002062 | -1006916 | -1133500 | -1005166 => "level",
        -1001203 => "mark",
        -1010106 => "comments",
        // (the last one of each is a curtain panel's)
        -1001301 | -1001000 | -1010301 => "width",
        -1001300 | -1010300 => "height",
        -1004005 => "length",
        -1006900 | -1008000 | -1007400 | -1005112 => "name",
        -1006901 | -1007401 => "number",
        -1006902 | -1012805 => "area",
        -1006917 => "perimeter",
        -1007102 => "elevation",
        // (of a door or window: its top above its level)
        -1001362 => "head height",
        // (of views: the scale's number, the sheet a view is on, its phase and detail level)
        -1005150 => "scale",
        -1005206 => "sheet number",
        -1005207 => "sheet name",
        -1012102 => "phase",
        -1011002 => "detail",
        // (of things listed by material, and of lists of every category)
        -1140355 => "material",
        -1140362 => "category",
        // (of a floor: the height of its top above the project's zero)
        -1001598 => "top elevation",
        _ => "",
    }
}

fn kind_of_category(cat: i64) -> Option<Kind> {
    Some(match cat {
        // furniture, furniture systems, casework, specialty equipment, generic models,
        // food service equipment, entourage, columns (their real height is kept this way)
        -2000080 | -2001100 | -2001000 | -2001350 | -2001043 | -2001370 | -2000100 | -2001330 => Kind::Furniture,
        // generic models, curtain panels, curtain wall mullions
        -2000151 | PANELS | MULLIONS => Kind::Generic,
        -2001160 => Kind::Plumbing,
        -2001120 => Kind::Light,
        -2001140 => Kind::MechEquip,
        -2008013 => Kind::AirTerminal,
        -2001040 => Kind::ElecEquip,
        -2001060 => Kind::ElecFixture,
        -2008099 => Kind::Sprinkler,
        // planting, site, parking
        -2001360 | -2001260 | -2001180 => Kind::SiteComp,
        _ => return None,
    })
}

/// Adds what `rvt_parts` found: floors, ceilings, roofs, rooms, doors and windows in the
/// walls they belong to, and other placed families as boxes of their real size. For a
/// linked file (`link` given) only floors and roofs are added, in grey.
/// The outline of the bottom of a room's shape: the sides of its bottom faces that belong
/// to one face only, joined end to end; of several rings the largest (the others are
/// islands inside the room, such as columns). A room whose floor steps has bottom faces at
/// several heights: then all faces that look down count, seen from above; and where the
/// floor is not read whole (a rounded or sloping one), the faces that look up.
fn room_outline(s: &crate::rvt_shapes::RvtShape) -> (Vec<P2>, Vec<Vec<P2>>) {
    let low = s.faces.iter().flat_map(|f| f.pts.iter()).map(|p| p[2]).fold(f32::MAX, f32::min);
    let lowest = room_rings(s.faces.iter().filter(|f| f.pts.len() >= 3 && f.pts.iter().all(|p| (p[2] - low).abs() < 0.02)));
    // which way a face looks: 1 up, -1 down, 0 to the side (or too steep to count)
    let looks = |f: &crate::rvt_shapes::ShapeFace| -> i32 {
        let o = f.pts.first().copied().unwrap_or_default();
        let mut n = [0.0f64; 3];
        for (i, a) in f.pts.iter().enumerate() {
            let b = f.pts[(i + 1) % f.pts.len()];
            let (a, b) = ([0, 1, 2].map(|k| (a[k] - o[k]) as f64), [0, 1, 2].map(|k| (b[k] - o[k]) as f64));
            n[0] += (a[1] - b[1]) * (a[2] + b[2]);
            n[1] += (a[2] - b[2]) * (a[0] + b[0]);
            n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        if f.pts.len() < 3 || n[2].abs() < 1e-6 || n[2].abs() < (n[0] * n[0] + n[1] * n[1]).sqrt() {
            0
        } else if n[2] > 0.0 {
            1
        } else {
            -1
        }
    };
    let down = room_rings(s.faces.iter().filter(|f| looks(f) < 0));
    let up = room_rings(s.faces.iter().filter(|f| looks(f) > 0));
    let size = |r: &(Vec<P2>, Vec<Vec<P2>>)| poly_area(&r.0).abs() - r.1.iter().map(|h| poly_area(h).abs()).sum::<f64>();
    let mut best = lowest;
    for other in [down, up] {
        if size(&other) > size(&best) + 0.5 {
            best = other;
        }
    }
    best
}
/// The rings around faces seen from above: the largest, and those inside it.
fn room_rings<'a>(faces: impl Iterator<Item = &'a crate::rvt_shapes::ShapeFace>) -> (Vec<P2>, Vec<Vec<P2>>) {
    let key = |p: &[f32; 3]| ((p[0] as f64 * 200.0).round() as i64, (p[1] as f64 * 200.0).round() as i64);
    let mut sides: std::collections::HashMap<((i64, i64), (i64, i64)), (usize, [f32; 3], [f32; 3])> = Default::default();
    for f in faces {
        for i in 0..f.pts.len() {
            let (a, b) = (f.pts[i], f.pts[(i + 1) % f.pts.len()]);
            let (ka, kb) = (key(&a), key(&b));
            if ka == kb {
                continue;
            }
            let k = if ka < kb { (ka, kb) } else { (kb, ka) };
            sides.entry(k).or_insert((0, a, b)).0 += 1;
        }
    }
    let mut open: Vec<([f32; 3], [f32; 3])> = sides.into_values().filter(|x| x.0 == 1).map(|x| (x.1, x.2)).collect();
    let mut rings: Vec<Vec<P2>> = vec![];
    while let Some((a, b)) = open.pop() {
        let mut ring = vec![a, b];
        let mut closed = false;
        for _ in 0..10_000 {
            let last = key(ring.last().unwrap());
            if last == key(&ring[0]) {
                ring.pop();
                closed = true;
                break;
            }
            let Some(i) = open.iter().position(|(p, q)| key(p) == last || key(q) == last) else { break };
            let (p, q) = open.swap_remove(i);
            ring.push(if key(&p) == last { q } else { p });
        }
        let pts: Vec<P2> = ring.iter().map(|p| p2(p[0] as f64, p[1] as f64)).collect();
        if closed && pts.len() >= 3 {
            rings.push(pts);
        }
    }
    // the largest ring is the room's outline; rings inside it are islands
    rings.sort_by(|a, b| poly_area(b).abs().partial_cmp(&poly_area(a).abs()).unwrap_or(std::cmp::Ordering::Equal));
    let mut rings = rings.into_iter();
    let Some(outer) = rings.next() else { return (vec![], vec![]) };
    let holes = rings.filter(|h| pt_in_poly(h[0], &outer)).collect();
    (outer, holes)
}

/// Sizes and ratings of families that are always kept, with the names the properties panel
/// gives them where no schedule of the file names them.
pub const FAMILY_VALUES: [(i64, &str); 5] = [(-1001302, "Thickness"), (-1001206, "Fire Rating"), (-1150103, "Wattage"), (-1010109, "Model"), (-1010103, "Description")];

/// What a typed-in number measures, by the number the original gives the value itself
/// (only values whose headings were seen in the sample's schedules): "length", "power",
/// "yes/no"; empty when not known.
fn known_measure(param: i64) -> &'static str {
    match param {
        // head height and sill height of windows and doors, thickness of a door
        -1001362 | -1001360 | -1001302 => "length",
        // a wall's base offset (heading seen), and its top offset and height of its own
        // (the two numbers next to it, estimated)
        -1001108 | -1001109 | -1001105 => "length",
        // how far a floor lies off its level; a panel's height and width
        -1001951 | -1010300 | -1010301 => "length",
        // a panel's area
        -1012805 => "area",
        // wattage of a light
        -1150103 => "power",
        // a level is a building story, is structural
        -1007111 | -1007112 => "yes/no",
        _ => "",
    }
}

/// What a number measures: by the project's own definition of the value, or the table above.
fn measure_of(id: i64, defs: &std::collections::BTreeMap<i64, (String, String)>) -> &'static str {
    let Some((_, long)) = defs.get(&id) else { return known_measure(id) };
    let tail = long.rsplit(':').next().unwrap_or("");
    match tail.split('-').next().unwrap_or("") {
        "length" => "length",
        "area" => "area",
        "volume" => "volume",
        "number" => "number",
        "spec.bool" => "yes/no",
        "spec.int64" | "spec.int" => "whole",
        "wattage" => "power",
        _ => "",
    }
}

/// One value the way a person reads it: words as they are, a marked number by what it
/// measures, a marked material by its name; nothing when what it measures is not known.
fn plain_value(id: i64, raw: &str, defs: &std::collections::BTreeMap<i64, (String, String)>, materials: &std::collections::BTreeMap<i64, String>, units: UnitSys, area_step: f64) -> Option<String> {
    let Some(rest) = raw.strip_prefix('\u{1}') else { return Some(raw.to_string()) };
    let (mark, value) = rest.split_at(1);
    // what it measures: the project's own definition, or the table above
    match (mark, measure_of(id, defs)) {
        ("n", "length") => value.parse::<f64>().ok().map(|x| fmt_len(x, units)),
        ("n", "area") => value.parse::<f64>().ok().map(|x| if area_step > 0.0 { fmt_area_step(x, units, area_step) } else { fmt_area(x, units) }),
        ("n", "volume") => value.parse::<f64>().ok().map(|x| fmt_vol(x, units)),
        ("n", "number") => value.parse::<f64>().ok().map(|x| format!("{}", (x * 1000.0).round() / 1000.0)),
        // (the file keeps power in its own units: one watt is 10.7639 of them)
        ("n", "power") => value.parse::<f64>().ok().map(|x| format!("{} W", (x / 10.763910416709722).round())),
        ("i", "yes/no") => value.parse::<i64>().ok().map(|x| if x != 0 { "Yes".to_string() } else { "No".to_string() }),
        ("i", "whole") => Some(value.to_string()),
        ("e", _) => value.parse::<i64>().ok().and_then(|n| materials.get(&n).cloned()),
        _ => None,
    }
}

/// The regions the boundary lines of an area plan close in: each line is first moved by the
/// shift the file keeps for it (to the face of its wall, say), then neighbours are drawn out
/// or joined where their ends no longer meet.
fn area_faces<'a>(lines: impl Iterator<Item = &'a crate::rvt_sheets::RvtAreaLine>) -> Vec<Vec<P2>> {
    // how far apart two ends that belong together can lie (a wall's thickness and a bit)
    const NEAR: f64 = 1.6;
    // each stretch as it counts, and where it ran before it was moved
    let mut moved: Vec<(P2, P2)> = vec![];
    let mut before: Vec<(P2, P2)> = vec![];
    let mut by_how_much: Vec<f64> = vec![];
    for l in lines {
        let pts: Vec<P2> = l.pts.iter().map(|p| p2(p[0], p[1])).collect();
        let pieces = pts.len().saturating_sub(1);
        for (i, w) in pts.windows(2).enumerate() {
            if w[0].dist(w[1]) < 1e-6 {
                continue;
            }
            let dir = (w[1] - w[0]).norm();
            let right = p2(dir.y, -dir.x);
            let whole = vec![[0.0, 1.0, 0.0]];
            let shifts = if l.shifts.is_empty() { &whole } else { &l.shifts };
            if pieces == 1 {
                let mut parts: Vec<[f64; 3]> = vec![];
                for s in shifts {
                    match parts.last_mut() {
                        Some(p) if (p[2] - s[2]).abs() < 1e-9 && (p[1] - s[0]).abs() < 1e-6 => p[1] = s[1],
                        _ => parts.push(*s),
                    }
                }
                for s in parts {
                    let (a, b) = (w[0].lerp(w[1], s[0].max(0.0)), w[0].lerp(w[1], s[1].min(1.0)));
                    if a.dist(b) > 1e-6 {
                        before.push((a, b));
                        moved.push((a + right * s[2], b + right * s[2]));
                        by_how_much.push(s[2].abs());
                    }
                }
            } else {
                // (a bent line: each of its short pieces by the shift at its middle)
                let mid = (i as f64 + 0.5) / pieces as f64;
                let by = shifts.iter().find(|s| mid >= s[0] && mid <= s[1]).map(|s| s[2]).unwrap_or(0.0);
                before.push((w[0], w[1]));
                moved.push((w[0] + right * by, w[1] + right * by));
                by_how_much.push(by.abs());
            }
        }
    }
    // ends that already meet another line stay; the others may be drawn out
    let n = moved.len();
    let touches = |i: usize, p: P2, moved: &[(P2, P2)]| moved.iter().enumerate().any(|(k, s)| k != i && seg_dist(p, s.0, s.1) < 0.02);
    // (as far as the lines that met there were moved, and a bit)
    let room = |i: usize, p: P2| -> f64 {
        let other = (0..n).filter(|k| *k != i && seg_dist(p, before[*k].0, before[*k].1) < NEAR).map(|k| by_how_much[k]).fold(0.0, f64::max);
        NEAR + by_how_much[i] + other
    };
    let mut reach: Vec<[f64; 2]> = (0..n).map(|i| [(moved[i].0, before[i].0), (moved[i].1, before[i].1)].map(|(p, was)| if touches(i, p, &moved) { 0.02 } else { room(i, was) })).collect();
    // two ends that belonged together before their lines were moved are joined again: at the
    // corner of the two moved lines where both come to it (drawn out, or cut back by less
    // than their length), else straight across. Such an end is drawn out no further. (As the
    // original's own area reports show it on the sample's roof terraces.)
    let mut joins: Vec<(P2, P2)> = vec![];
    // (an end that belongs to several others goes as far as the farthest of them asks)
    let mut asked: Vec<[Option<f64>; 2]> = vec![[None; 2]; n];
    let mut ask = |i: usize, side: usize, way: f64| asked[i][side] = Some(asked[i][side].map_or(way, |w: f64| w.max(way)));
    for i in 0..n {
        for j in i + 1..n {
            let (di, dj) = ((moved[i].1 - moved[i].0).norm(), (moved[j].1 - moved[j].0).norm());
            let (li, lj) = (moved[i].0.dist(moved[i].1), moved[j].0.dist(moved[j].1));
            let most = NEAR + by_how_much[i] + by_how_much[j];
            for (si, pb, pm) in [(0, before[i].0, moved[i].0), (1, before[i].1, moved[i].1)] {
                for (sj, qb, qm) in [(0, before[j].0, moved[j].0), (1, before[j].1, moved[j].1)] {
                    if !(pb.dist(qb) < NEAR && pm.dist(qm) > 1e-3 && pm.dist(qm) < most) {
                        continue;
                    }
                    // how far each end has to go to the corner (outwards counts up)
                    let corner = if di.cross(dj).abs() > 0.2 { line_isect(moved[i].0, moved[i].1, moved[j].0, moved[j].1) } else { None };
                    let ways = corner.map(|(_, t, u)| (if si == 0 { -t * li } else { (t - 1.0) * li }, if sj == 0 { -u * lj } else { (u - 1.0) * lj }));
                    match ways {
                        Some((a, b)) if a > -li && b > -lj && a <= most && b <= most => {
                            ask(i, si, a.max(0.0));
                            ask(j, sj, b.max(0.0));
                        }
                        Some(_) => {
                            joins.push((pm, qm));
                            ask(i, si, 0.0);
                            ask(j, sj, 0.0);
                        }
                        None => {
                            // (square across from the one end, then along the other line)
                            let foot = qm + dj * (pm - qm).dot(dj);
                            joins.push((pm, foot));
                            joins.push((foot, qm));
                            ask(i, si, 0.0);
                            ask(j, sj, 0.0);
                        }
                    }
                }
            }
        }
    }
    for i in 0..n {
        for side in 0..2 {
            if let Some(way) = asked[i][side] {
                reach[i][side] = way + 0.02;
            }
        }
    }
    let mut segs: Vec<(P2, P2, f64)> = moved.iter().map(|s| (s.0, s.1, 0.0)).collect();
    // an end that cannot meet any line by being drawn out goes straight to the nearest one
    for i in 0..n {
        let (a, b) = moved[i];
        let len = a.dist(b);
        for (side, p) in [(0, a), (1, b)] {
            if reach[i][side] < 0.1 {
                continue;
            }
            let meets = (0..n).filter(|j| *j != i).any(|j| {
                let (c, d) = moved[j];
                line_isect(a, b, c, d).map(|(_, t, u)| {
                    let out = if side == 0 { -t * len } else { (t - 1.0) * len };
                    let l = c.dist(d);
                    out.abs() <= reach[i][side] && u >= -reach[j][0] / l && u <= 1.0 + reach[j][1] / l
                }).unwrap_or(false)
            });
            if meets || joins.iter().any(|s| seg_dist(p, s.0, s.1) < 0.02) {
                continue;
            }
            let near = (0..n).filter(|j| *j != i).map(|j| seg_closest(p, moved[j].0, moved[j].1).0).min_by(|x, y| x.dist(p).partial_cmp(&y.dist(p)).unwrap_or(std::cmp::Ordering::Equal));
            if let Some(q) = near.filter(|q| q.dist(p) < reach[i][side]) {
                joins.push((p, q));
            }
        }
    }
    for j in joins.into_iter().filter(|j| j.0.dist(j.1) > 1e-6) {
        segs.push((j.0, j.1, 0.0));
        reach.push([0.02; 2]);
    }
    enclosed_within(&segs, Some(&reach))
}

/// Writes out the numbers and whole numbers that came with elements (kept marked until
/// here): each the way its kind of measure is written; a number whose measure is not known
/// is dropped rather than shown in the wrong unit.
fn write_out_values(d: &mut Doc, defs: &std::collections::BTreeMap<i64, (String, String)>, materials: &std::collections::BTreeMap<i64, String>) {
    let units = d.units;
    let area_step = d.area_step;
    let study = std::env::var("BIMCRAFT_STUDY_VALUES").is_ok();
    let mut seen: std::collections::BTreeMap<(String, i64, char), (usize, String)> = Default::default();
    for e in &mut d.elems {
        if !e.params.iter().any(|p| p.1.starts_with('\u{1}')) {
            continue;
        }
        let kind = e.kind;
        let mut out = Vec::with_capacity(e.params.len());
        for (id, raw) in e.params.drain(..) {
            let Some(rest) = raw.strip_prefix('\u{1}') else {
                out.push((id, raw));
                continue;
            };
            let (mark, value) = rest.split_at(1);
            if study {
                let s = seen.entry((format!("{:?}", kind), id, mark.chars().next().unwrap_or('?'))).or_insert((0, value.to_string()));
                s.0 += 1;
            }
            if let Some(w) = plain_value(id, &raw, defs, materials, units, area_step) {
                if !out.iter().any(|p: &(i64, String)| p.0 == id) {
                    out.push((id, w));
                }
            }
        }
        e.params = out;
    }
    if study {
        for ((kind, id, mark), (n, sample)) in &seen {
            println!("VALUE {kind} {id} {mark} x{n} e.g. {sample} {:?}", defs.get(id));
        }
    }
}

/// Brings in what `rvt_parts` found. `wanted`: the numbers of the family values worth keeping
/// (sizes, ratings ...): a family has dozens that only steer its own shape.
pub fn add_parts(d: &mut Doc, f: &RvtFile, parts: &Parts, link: Option<&RvtLink>, shapes: &std::collections::HashMap<i64, crate::rvt_shapes::RvtShape>, wanted: &std::collections::BTreeSet<i64>) -> PartCounts {
    let mut defs: std::collections::BTreeMap<u64, ShapeDef> = Default::default();
    let mut n = PartCounts::default();
    // the phase of work a thing was made in: its place in the project's list, from 1
    // (a linked file's phases are its own and are not carried over)
    // the words that came with a placed thing, then those of its type
    let words = |i: &crate::rvt_parts::RvtInst| -> Vec<(i64, String)> {
        // (an element a value names counts only when it is a material: others are not shown)
        let of_use = |t: &&(i64, String)| t.1.strip_prefix("\u{1}e").map(|n| n.parse().map(|n: i64| parts.materials.contains_key(&n)).unwrap_or(false)).unwrap_or(true);
        let mut v: Vec<(i64, String)> = i.texts.iter().filter(of_use).cloned().collect();
        // (a value of its family comes as words, or marked as a number or a whole number
        // when its measure is known; one without words or a known measure is left out)
        let of_family = |v: &mut Vec<(i64, String)>, values: &[crate::rvt_parts::RvtValue]| {
            for x in values.iter().filter(|x| wanted.contains(&x.id)) {
                if v.iter().any(|p| p.0 == x.id) {
                    continue;
                }
                if !x.words.is_empty() {
                    v.push((x.id, x.words.clone()));
                    continue;
                }
                if let Some(name) = parts.materials.get(&x.element) {
                    v.push((x.id, name.clone()));
                    continue;
                }
                match measure_of(x.id, &parts.defs) {
                    "" => {}
                    "yes/no" | "whole" => v.push((x.id, format!("\u{1}i{}", x.whole))),
                    _ => v.push((x.id, format!("\u{1}n{}", x.number))),
                }
            }
        };
        of_family(&mut v, &i.values);
        if let Some(s) = parts.master_of(i.symbol_id) {
            for t in s.texts.iter().filter(of_use) {
                if !v.iter().any(|x| x.0 == t.0) {
                    v.push(t.clone());
                }
            }
            of_family(&mut v, &s.values);
        }
        v
    };
    let phase = |id: i64| -> u8 {
        if link.is_some() {
            return 0;
        }
        f.phases.iter().position(|p| p.0 == id).map(|i| (i + 1).min(255) as u8).unwrap_or(0)
    };
    if d.levels.is_empty() {
        return n;
    }
    let linked = link.is_some();
    // where a point and a direction of the file land in the project
    let place = |p: [f64; 3]| -> [f64; 3] {
        match link {
            Some(l) => [l.origin[0] + l.x[0] * p[0] + l.y[0] * p[1], l.origin[1] + l.x[1] * p[0] + l.y[1] * p[1], l.origin[2] + p[2]],
            None => p,
        }
    };
    let level_named = |d: &Doc, id: i64| -> Option<Level> {
        if linked {
            return None;
        }
        let name = f.level_ids.iter().position(|x| *x == id).and_then(|i| f.levels.get(i)).map(|l| l.0.clone())?;
        d.levels.iter().find(|l| l.name == name).cloned()
    };
    let level_at = |d: &Doc, z: f64| -> Level { d.levels.iter().filter(|l| l.elev <= z + 0.5).last().unwrap_or(&d.levels[0]).clone() };

    let mut slab_types: Vec<ElemType> = vec![];
    for s in &parts.slabs {
        let kind = match s.kind.as_str() {
            "floor" => Kind::Floor,
            "ceiling" => Kind::Ceiling,
            _ => Kind::Roof,
        };
        if linked && kind == Kind::Ceiling {
            continue;
        }
        let mut outline: Vec<[f64; 3]> = s.loops[0].iter().map(|p| place(*p)).collect();
        // an outline that stands upright (no size seen from above) cannot be a slab here
        if outline.len() < 3 || crate::rvt_parts::plan_area(&outline) < 0.05 {
            n.left_out += 1;
            continue;
        }
        let turn: f64 = (0..outline.len()).map(|i| outline[i][0] * outline[(i + 1) % outline.len()][1] - outline[(i + 1) % outline.len()][0] * outline[i][1]).sum();
        if turn < 0.0 {
            outline.reverse();
        }
        // (a floor hangs down from its top; the outline found can be the one of its underside)
        let low = outline.iter().map(|p| p[2]).fold(f64::MAX, f64::min);
        let z = if kind == Kind::Floor { s.top.map(|t| place([0.0, 0.0, t])[2]).unwrap_or(low) } else { low };
        let level = level_named(d, s.level_id).unwrap_or_else(|| level_at(d, z));
        let mut e = d.make(kind, level.id, None);
        e.file_id = if linked { 0 } else { s.id };
        e.pts = outline.iter().map(|p| p2(p[0], p[1])).collect();
        let ty = parts.slab_types.get(&s.type_id);
        if s.thickness > 1e-4 {
            e.h = s.thickness;
        } else if let Some(sum) = ty.map(|t| t.layers.iter().map(|l| l.0).sum::<f64>()).filter(|x| *x > 1e-4 && *x < 20.0) {
            e.h = sum;
        }
        // its own type by the name the file gives it, with the materials of its layers
        if let Some(t) = ty.filter(|_| link.is_none()) {
            if !slab_types.iter().any(|x| x.kind == kind && x.name == t.name) {
                let layers: Vec<(String, f64)> = t.layers.iter().map(|l| (parts.materials.get(&l.1).cloned().unwrap_or_default(), l.0)).collect();
                slab_types.push(ElemType { kind, name: t.name.clone(), w: 0.0, h: e.h, d: 0.0, material: main_material(&layers).unwrap_or_default() });
                if !layers.is_empty() {
                    d.layers.push((kind, t.name.clone(), layers));
                }
            }
            e.ty = t.name.clone();
            e.params = s.texts.iter().filter(|t| !t.1.starts_with("\u{1}e")).cloned().collect();
            for x in t.texts.iter().filter(|t| !t.1.starts_with("\u{1}e")) {
                if !e.params.iter().any(|p| p.0 == x.0) {
                    e.params.push(x.clone());
                }
            }
        }
        e.off = z - level.elev;
        // the outline gives a flat slab at the lowest edge; the true shape (slopes, holes) goes on top
        e.slope = 0.0;
        if let Some(l) = link {
            e.linked = true;
            e.pinned = true;
            e.room_bounding = false;
            e.comments = l.name.clone();
        }
        n.shaped += put_shape(d, &mut e, shapes, &mut defs, s.id, None, parts, None) as usize;
        e.phase = phase(s.phase_id);
        e.gone = phase(s.gone_id);
        d.elems.push(e);
        match kind {
            Kind::Floor => n.floors += 1,
            Kind::Ceiling => n.ceilings += 1,
            _ => n.roofs += 1,
        }
    }
    slab_types.retain(|t| d.find_type(t.kind, &t.name).is_none());
    d.types.append(&mut slab_types);
    if linked {
        return n;
    }

    for r in &parts.rooms {
        let Some(level) = level_named(d, r.level_id) else {
            n.left_out += 1;
            continue;
        };
        let mut e = d.make(Kind::Room, level.id, None);
        e.file_id = r.id;
        e.pts = vec![p2(r.at[0], r.at[1])];
        if !r.name.is_empty() {
            e.text = r.name.clone();
        }
        if !r.number.is_empty() {
            e.mark = r.number.clone();
        }
        e.params = r.texts.clone();
        // the room's height and limits, written out under the numbers schedules name them by
        e.params.push((-1006920, fmt_len(r.height, d.units)));
        if let Some(i) = f.level_ids.iter().position(|l| *l == r.upper_level_id) {
            e.params.push((-1006922, f.levels[i].0.clone()));
        }
        e.params.push((-1006924, fmt_len(r.upper_offset, d.units)));
        e.params.push((-1006925, fmt_len(r.lower_offset, d.units)));
        e.phase = phase(r.phase_id);
        // the room's own shape is kept in the file: the outline of its bottom is its boundary
        if link.is_none() {
            if let Some(s) = shapes.get(&r.id) {
                (e.outline, e.holes) = room_outline(s);
                // (for study: BIMCRAFT_STUDY_ROOM = a room's number prints its shape's level faces)
                if cfg!(test) && std::env::var("BIMCRAFT_STUDY_ROOM").ok().as_deref() == Some(r.number.as_str()) {
                    println!("ROOMSHAPE {} {}: {} faces, box {:?} {:?}, outline {} corners {:.1}, {} apart inside", r.number, r.name, s.faces.len(), s.lo, s.hi, e.outline.len(), poly_area(&e.outline).abs(), e.holes.len());
                    for f in &s.faces {
                        let z: Vec<f32> = f.pts.iter().map(|p| p[2]).collect();
                        let (lo, hi) = (z.iter().cloned().fold(f32::MAX, f32::min), z.iter().cloned().fold(f32::MIN, f32::max));
                        let flat: f64 = (0..f.pts.len()).map(|i| { let (a, b) = (f.pts[i], f.pts[(i + 1) % f.pts.len()]); (a[0] as f64 - b[0] as f64) * (a[1] as f64 + b[1] as f64) }).sum::<f64>() * 0.5;
                        if (hi - lo).abs() < 0.05 || flat.abs() > 1.0 {
                            println!("   face of {} corners, heights {lo:.2}..{hi:.2}, seen from above {flat:.1}: {}", f.pts.len(), f.pts.iter().take(6).map(|p| format!("{:.1},{:.1}", p[0], p[1])).collect::<Vec<_>>().join(" "));
                        }
                    }
                }
                if e.outline.len() >= 3 {
                    n.room_outlines += 1;
                }
            }
        }
        d.elems.push(e);
        n.rooms += 1;
    }

    // walls a door or window can sit in: line, half width, height range
    let walls: Vec<(Id, Id, P2, P2, f64, f64, f64, bool)> = d
        .elems
        .iter()
        .filter(|e| matches!(e.kind, Kind::Wall | Kind::CurtainWall) && !e.linked && e.pts.len() >= 2)
        .map(|e| {
            let (z0, z1) = d.z_range(e);
            (e.id, e.level, e.pts[0], e.pts[1], e.w * 0.5, z0, z1, e.kind == Kind::CurtainWall)
        })
        .collect();
    let mut new_types: Vec<ElemType> = vec![];
    // curtain walls whose panels and mullions come in as things of their own
    let mut split: std::collections::HashSet<Id> = Default::default();
    for (i, own_id) in parts.instances.iter().zip(parts.instance_ids.iter()) {
        let known = parts.symbols.get(&i.symbol_id);
        // (its name and the values it gives are kept with the type it is a twin of)
        let master = parts.master_of(i.symbol_id);
        let cat = parts.category_of(i.symbol_id);
        let family = known.and_then(|s| parts.families.get(&s.family_id)).map(|f| f.name.as_str()).unwrap_or("");
        // a shape kept under the placed thing's own number stands where the thing stands, and
        // goes before the shape of its type
        let own_shape = shapes.get(own_id).filter(|s| !s.faces.is_empty());
        let type_shape = shapes.get(&i.symbol_id).filter(|s| !s.faces.is_empty());
        if cat == -2000023 || cat == -2000014 {
            let Some(sym) = known else {
                n.left_out += 1;
                continue;
            };
            let cut = sym.cut.unwrap_or([sym.lo[0], sym.hi[0], sym.lo[2], sym.hi[2]]);
            let (w, h) = (cut[1] - cut[0], cut[3] - cut[2]);
            if !(w > 0.3 && w < 40.0 && h > 0.3 && h < 40.0) {
                n.left_out += 1;
                continue;
            }
            let mid = (cut[0] + cut[1]) * 0.5;
            let c = p2(i.origin[0] + i.x[0] * mid, i.origin[1] + i.x[1] * mid);
            let (zb, zm) = (i.origin[2] + cut[2], i.origin[2] + (cut[2] + cut[3]) * 0.5);
            let mut best: Option<(f64, usize, f64)> = None;
            for (k, (_, _, a, b, half, z0, z1, _)) in walls.iter().enumerate() {
                let len = a.dist(*b);
                if len < 1e-6 || zm < *z0 - 0.5 || zm > *z1 + 0.5 {
                    continue;
                }
                let dir = (*b - *a).norm();
                let t = (c - *a).dot(dir);
                let off = (c - *a).dot(dir.perp()).abs();
                if t < -0.25 || t > len + 0.25 || off > half + 0.75 {
                    continue;
                }
                if best.map(|x| off < x.0).unwrap_or(true) {
                    best = Some((off, k, t));
                }
            }
            let Some((_, k, t)) = best else {
                n.left_out += 1;
                continue;
            };
            let (wall_id, wall_level) = (walls[k].0, walls[k].1);
            let kind = if cat == -2000023 { Kind::Door } else { Kind::Window };
            let mut e = d.make(kind, wall_level, None);
            e.file_id = *own_id;
            e.host = Some(wall_id);
            e.pts = vec![p2(t, 0.0)];
            e.w = w;
            e.h = h;
            // the size its family states (the placed one's own first, then its type's): the
            // hole in the wall is usually larger by the frame around it
            let stated = |id: i64, hole: f64| -> f64 {
                let of = |v: &[crate::rvt_parts::RvtValue]| v.iter().find(|x| x.id == id).map(|x| x.number).filter(|x| *x > 0.3);
                of(&i.values).or_else(|| master.and_then(|s| of(&s.values))).map(|x| hole - x).filter(|x| x.abs() > 1e-6 && x.abs() < 1.5).unwrap_or(0.0)
            };
            e.frame = [stated(-1001301, w), stated(-1001300, h)];
            let above = zb - d.elev(wall_level);
            if kind == Kind::Door {
                e.off = above;
            } else {
                e.off = 0.0;
                e.d = above;
            }
            // (the mark is the one the file gives; a door without one has none, as in the original)
            e.mark = i.mark.clone();
            e.comments = family.to_string();
            e.family = family.to_string();
            // its own type, by the name the file gives it (the family's name where the
            // type's own could not be read)
            if let Some(name) = master.map(|s| s.name.as_str()).filter(|n| !n.is_empty()).or(Some(family).filter(|n| !n.is_empty())) {
                if d.find_type(kind, name).is_none() && !new_types.iter().any(|t| t.kind == kind && t.name == name) {
                    new_types.push(ElemType { kind, name: name.to_string(), w, h, d: e.d, material: String::new() });
                }
                e.ty = name.to_string();
            }
            let shaped = put_shape(d, &mut e, shapes, &mut defs, i.symbol_id, Some((i.x, i.y, i.z, i.origin)), parts, None);
            n.shaped += shaped as usize;
            // another door or window placed with this type shows the same shape (when this one
            // stands the plain way: not mirrored or turned round)
            if let (true, Some(u)) = (shaped, &e.shape) {
                let plain = (u.m[0] - 1.0).abs() < 1e-6 && (u.m[4] - 1.0).abs() < 1e-6 && (u.m[8] - 1.0).abs() < 1e-6;
                if plain && !e.ty.is_empty() && !d.type_shapes.contains_key(&type_key(kind, &e.ty)) {
                    d.type_shapes.insert(type_key(kind, &e.ty), u.clone());
                }
            }
            e.params = words(i);
            e.phase = phase(i.phase_id);
            e.gone = phase(i.gone_id);
            e.cat = cat;
            // the rooms on its two sides: "from" is the one behind it, "to" the one it faces
            // (estimated; a person can have swapped them)
            let face = p2(i.y[0], i.y[1]).norm();
            let side = |dir: f64| -> Option<String> {
                let q = c + face * (dir * (walls[k].4 + 1.0));
                let z = zb + 1.0;
                let here = |r: &&Element| r.kind == Kind::Room && r.outline.len() >= 3 && pt_in_poly(q, &r.outline) && !r.holes.iter().any(|h| pt_in_poly(q, h)) && d.elev(r.level) <= z + 0.5 && d.elev(r.level) > z - 12.0;
                // (of rooms one above the other the nearest below, the door's own phase first)
                let mut found: Vec<&Element> = d.elems.iter().filter(here).collect();
                found.sort_by(|a, b| ((a.phase != e.phase) as u8, -d.elev(a.level)).partial_cmp(&((b.phase != e.phase) as u8, -d.elev(b.level))).unwrap_or(std::cmp::Ordering::Equal));
                found.first().map(|r| r.mark.clone())
            };
            let from = side(if i.rooms_swapped { 1.0 } else { -1.0 });
            let to = side(if i.rooms_swapped { -1.0 } else { 1.0 });
            if std::env::var("BIMCRAFT_STUDY_DOORS").is_ok() {
                println!("DOOR {:?} from {:?} to {:?} swapped {} family {:?}", e.mark, from, to, i.rooms_swapped, family);
            }
            if let Some(number) = from {
                e.params.push((-1006901, number));
            }
            d.elems.push(e);
            if kind == Kind::Door {
                n.doors += 1;
            } else {
                n.windows += 1;
            }
            continue;
        }
        let Some(kind) = kind_of_category(cat) else {
            n.left_out += 1;
            continue;
        };
        // the box around the type's shape, placed: corners in the model
        let up = [i.x[1] * i.y[2] - i.x[2] * i.y[1], i.x[2] * i.y[0] - i.x[0] * i.y[2], i.x[0] * i.y[1] - i.x[1] * i.y[0]];
        let at = |px: f64, py: f64, pz: f64| [i.origin[0] + i.x[0] * px + i.y[0] * py + up[0] * pz, i.origin[1] + i.x[1] * px + i.y[1] * py + up[1] * pz, i.origin[2] + i.x[2] * px + i.y[2] * py + up[2] * pz];
        let upright = up[2] > 0.999;
        // the box of the type: its own, or (types that keep none: curtain panels, mullions)
        // the box around its shape; without either, the box around the thing's own shape
        let (type_box, model_box) = match (known, type_shape, own_shape) {
            (Some(s), _, _) => (Some((s.lo, s.hi)), None),
            (None, Some(sh), _) => (Some((sh.lo, sh.hi)), None),
            (None, None, Some(sh)) => (None, Some((sh.lo, sh.hi))),
            _ => {
                n.left_out += 1;
                continue;
            }
        };
        let (sym_lo, sym_hi) = type_box.unwrap_or(([0.0; 3], [0.0; 3]));
        let (centre, w, dep, h, z0, rot) = if let Some((lo, hi)) = model_box {
            (p2((lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5), hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2], lo[2], 0.0)
        } else if upright {
            let c = at((sym_lo[0] + sym_hi[0]) * 0.5, (sym_lo[1] + sym_hi[1]) * 0.5, sym_lo[2]);
            (p2(c[0], c[1]), sym_hi[0] - sym_lo[0], sym_hi[1] - sym_lo[1], sym_hi[2] - sym_lo[2], c[2], i.x[1].atan2(i.x[0]))
        } else {
            // placed on a wall or a slope: the box that holds it, square to the model
            let mut lo = [f64::MAX; 3];
            let mut hi = [f64::MIN; 3];
            for px in [sym_lo[0], sym_hi[0]] {
                for py in [sym_lo[1], sym_hi[1]] {
                    for pz in [sym_lo[2], sym_hi[2]] {
                        let p = at(px, py, pz);
                        for a in 0..3 {
                            lo[a] = lo[a].min(p[a]);
                            hi[a] = hi[a].max(p[a]);
                        }
                    }
                }
            }
            (p2((lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5), hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2], lo[2], 0.0)
        };
        // people and the like are pictures put in when the original renders: their type only
        // says how tall they are. They come in as a plain box of that height, 18 by 12 inches
        // (estimated; 3 feet where not even the height is given)
        let (w, dep, h, z0) = if cat == ENTOURAGE && w < 0.02 && dep < 0.02 {
            (1.5, 1.0, if sym_hi[2] > 0.5 { sym_hi[2] } else { 3.0 }, i.origin[2])
        } else {
            (w, dep, h, z0)
        };
        let sizes = [w, dep, h, centre.x, centre.y, z0];
        if sizes.iter().any(|v| !v.is_finite()) || w > 300.0 || dep > 300.0 || h > 300.0 || (w < 0.02 && dep < 0.02) {
            n.left_out += 1;
            continue;
        }
        let level = level_named(d, i.level_id).unwrap_or_else(|| level_at(d, z0));
        let sym_name = master.map(|s| s.name.as_str()).unwrap_or("");
        let sys = parts.sys_name(i.symbol_id).filter(|s| !s.1.is_empty());
        let (family, sym_name) = match &sys {
            Some((f, t, _)) => (f.as_str(), t.as_str()),
            None => (family, sym_name),
        };
        let type_name = match (family.is_empty(), sym_name.is_empty()) {
            (false, false) => format!("{} : {}", family, sym_name),
            (false, true) => family.to_string(),
            (true, false) => sym_name.to_string(),
            _ => match cat {
                PANELS => "Curtain Panel".to_string(),
                MULLIONS => "Curtain Wall Mullion".to_string(),
                _ => "Family".to_string(),
            },
        };
        if d.find_type(kind, &type_name).is_none() && !new_types.iter().any(|t| t.kind == kind && t.name == type_name) {
            new_types.push(ElemType { kind, name: type_name.clone(), w: w.max(0.05), h: h.max(0.02), d: dep.max(0.05), material: String::new() });
        }
        let id = d.new_id();
        let mut e = Element { id, kind, file_id: *own_id, ty: type_name, level: level.id, pts: vec![centre], w: w.max(0.05), d: dep.max(0.05), h: h.max(0.02), off: z0 - level.elev, rot, mark: i.mark.clone(), ..Default::default() };
        if cat == PANELS {
            // a panel's own width and height, whichever way it stands: along the ground and up
            let (wide, high) = if let Some(sh) = own_shape.filter(|_| model_box.is_some()) {
                let pts: Vec<P2> = sh.faces.iter().flat_map(|f| f.pts.iter()).map(|p| p2(p[0] as f64, p[1] as f64)).collect();
                let far = |from: P2| pts.iter().cloned().fold(from, |best, p| if p.dist(from) > best.dist(from) { p } else { best });
                let a = far(centre);
                let t = sys.as_ref().map(|s| s.2).unwrap_or(0.0);
                ((a.dist(far(a)).powi(2) - t * t).max(0.0).sqrt(), h)
            } else {
                (sym_hi[0] - sym_lo[0], sym_hi[2] - sym_lo[2])
            };
            e.frame = [e.w - wide, e.h - high];
        }
        // a panel or mullion of a plain type is made of the material its type names; a panel
        // whose material is not known is taken to be glazed
        let own = (cat == PANELS || cat == MULLIONS).then(|| parts.sys_material(i.symbol_id)).filter(|m| parts.paints.contains_key(m));
        let own = own.or(if cat == PANELS { Some(CLEAR) } else { None });
        let shaped = match own_shape {
            Some(_) => put_shape(d, &mut e, shapes, &mut defs, *own_id, None, parts, own),
            None => put_shape(d, &mut e, shapes, &mut defs, i.symbol_id, Some((i.x, i.y, i.z, i.origin)), parts, own),
        };
        n.shaped += shaped as usize;
        // another one placed with this type shows the same shape (when this one stands the
        // plain way: not mirrored, not tipped)
        if let (true, None, Some(u), Geo::Point) = (shaped, own_shape, &e.shape, e.kind.geo()) {
            let plain = (u.m[0] - 1.0).abs() < 1e-6 && (u.m[4] - 1.0).abs() < 1e-6 && (u.m[8] - 1.0).abs() < 1e-6;
            if plain && !d.type_shapes.contains_key(&type_key(e.kind, &e.ty)) {
                d.type_shapes.insert(type_key(e.kind, &e.ty), ShapeUse { top: sym_hi[2].max(0.0), ..u.clone() });
            }
        }
        if shaped && (cat == PANELS || cat == MULLIONS) {
            // the curtain wall it stands in no longer draws panels and mullions of its own
            let zm = z0 + h * 0.5;
            for (wall, _, a, b, half, wz0, wz1, _) in walls.iter().filter(|w| w.7) {
                let len = a.dist(*b);
                let dir = (*b - *a).norm();
                let (t, off) = ((centre - *a).dot(dir), (centre - *a).dot(dir.perp()).abs());
                if len > 1e-6 && t > -0.5 && t < len + 0.5 && off < half + 1.0 && zm > *wz0 - 0.5 && zm < *wz1 + 0.5 {
                    split.insert(*wall);
                }
            }
            if cat == PANELS {
                n.panels += 1;
            } else {
                n.mullions += 1;
            }
        }
        e.params = words(i);
        e.phase = phase(i.phase_id);
        e.gone = phase(i.gone_id);
        e.cat = cat;
        d.elems.push(e);
        n.others += 1;
    }
    for e in d.elems.iter_mut().filter(|e| split.contains(&e.id)) {
        e.bare = true;
    }

    // the types of railings, with the rules they place their balusters by
    for (id, (name, top, rails)) in &parts.rail_types {
        use crate::rails::{Baluster, Left, Rule};
        let Some(r) = parts.rail_rules.get(id).filter(|_| !name.is_empty() && *top > 0.1 && link.is_none()) else { continue };
        // (a baluster is made looking across the railing: its depth runs along it)
        let size = |b: &crate::rvt_parts::RvtBaluster| parts.symbols.get(&b.type_id).map(|s| ((s.hi[1] - s.lo[1]) / MM, (s.hi[0] - s.lo[0]) / MM)).filter(|s| s.0 > 0.5 && s.1 > 0.5 && s.0 < 5000.0 && s.1 < 1000.0);
        let height = |rail: i64| r.rails.iter().find(|x| x.0 == rail).map(|x| x.1);
        let mut carry = 0.0;
        let mut balusters = vec![];
        for b in &r.balusters {
            let Some((along, across)) = size(b) else {
                // (a place in the pattern without a baluster only adds its distance)
                carry += b.space;
                continue;
            };
            let from = height(b.base_rail).unwrap_or(0.0) + b.low;
            let to = height(b.top_rail).unwrap_or(*top) + b.high;
            balusters.push(Baluster { along, across, space: (b.space + carry) / MM, from: (from > 0.01).then_some(from / MM), to: (to < *top - 0.01).then_some(to / MM) });
            carry = 0.0;
        }
        let left = [Left::Start, Left::End, Left::Centre, Left::Spread][r.left.clamp(0, 3) as usize];
        let post = r.posts.iter().filter_map(size).map(|s| s.0).fold(0.0, f64::max);
        let rule = Rule { top: top / MM, rails: rails.iter().map(|h| h / MM).collect(), balusters, end: (r.end + carry) / MM, post, left };
        d.add_rail_rule(name, &rule);
        if d.find_type(Kind::Railing, name).is_none() {
            new_types.push(ElemType { kind: Kind::Railing, name: name.clone(), w: mm(50.0), h: *top, d: rule.balusters.first().map(|b| mm(b.space)).unwrap_or(0.0), material: String::new() });
        }
    }
    // stairs, railings and wall trims: known by their shapes only
    for o in &parts.others {
        let Some(shape) = shapes.get(&o.id).filter(|s| !s.faces.is_empty()) else {
            n.left_out += 1;
            continue;
        };
        let (lo, hi) = (shape.lo, shape.hi);
        if (0..3).any(|a| !lo[a].is_finite() || !hi[a].is_finite() || hi[a] - lo[a] > 500.0) {
            n.left_out += 1;
            continue;
        }
        let level = level_named(d, o.level_id).unwrap_or_else(|| level_at(d, lo[2]));
        let (kind, name) = match o.kind {
            "stair" => (Kind::Stair, o.name),
            "railing" => (Kind::Railing, o.name),
            _ => (Kind::Generic, o.name),
        };
        let id = d.new_id();
        let mut e = Element { id, kind, file_id: o.id, ty: name.to_string(), level: level.id, off: lo[2] - level.elev, h: (hi[2] - lo[2]).max(0.02), ..Default::default() };
        if kind == Kind::Generic {
            e.pts = vec![p2((lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5)];
            e.w = (hi[0] - lo[0]).max(0.05);
            e.d = (hi[1] - lo[1]).max(0.05);
        } else {
            // a line along the shape as seen from above: between the two corners farthest apart
            let pts: Vec<P2> = shape.faces.iter().flat_map(|f| f.pts.iter()).map(|p| p2(p[0] as f64, p[1] as f64)).collect();
            let mid = p2((lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5);
            let far = |from: P2| pts.iter().cloned().fold(from, |best, p| if p.dist(from) > best.dist(from) { p } else { best });
            let a = far(mid);
            let b = far(a);
            if a.dist(b) < 0.05 {
                n.left_out += 1;
                continue;
            }
            let along = (b - a).norm();
            let side = along.perp();
            let (near, away) = pts.iter().fold((0.0f64, 0.0f64), |(lo, hi), p| {
                let s = (*p - a).dot(side);
                (lo.min(s), hi.max(s))
            });
            // (a shape that bends, like a rail round a turning stair, can reach past those two corners)
            let (back, ahead) = pts.iter().fold((0.0f64, a.dist(b)), |(lo, hi), p| {
                let s = (*p - a).dot(along);
                (lo.min(s), hi.max(s))
            });
            // the line runs down the middle of the shape, from its one end to its other
            let shift = side * ((near + away) * 0.5);
            e.pts = vec![a + along * back + shift, a + along * ahead + shift];
            e.w = (away - near).max(0.05);
            if kind == Kind::Stair {
                // (for a stair h and d stand for riser and tread: left at none)
                e.h = 0.0;
            }
        }
        if !put_shape(d, &mut e, shapes, &mut defs, o.id, None, parts, None) {
            n.left_out += 1;
            continue;
        }
        if d.find_type(kind, name).is_none() && !new_types.iter().any(|t| t.kind == kind && t.name == name) {
            new_types.push(ElemType { kind, name: name.to_string(), w: e.w, h: e.h, d: e.d, material: String::new() });
        }
        n.shaped += 1;
        match o.kind {
            "stair" => n.stairs += 1,
            "railing" => n.railings += 1,
            _ => n.trims += 1,
        }
        e.phase = phase(o.phase_id);
        e.gone = phase(o.gone_id);
        // (a support belongs to the stair of the run or landing it carries)
        let part = parts.stair_parts.get(&o.id).copied().or_else(|| parts.stair_supports.get(&o.id).and_then(|p| parts.stair_parts.get(p)).map(|p| (p.0, 0.0, 0)));
        if let Some((id, width, risers)) = part {
            if let Some(s) = parts.stairs.get(&id) {
                let t = parts.stair_types.get(&s.type_id).cloned().unwrap_or_default();
                let named = |id: i64| level_named(d, id).map(|l| l.name.clone()).unwrap_or_default();
                e.steps = Some(Box::new(StairFacts { stair: id, ty: t.name, base: named(s.base_id), top: named(s.top_id), height: s.height, risers: s.risers.clamp(0, 100_000) as u32, riser: s.riser, tread: s.tread, max_riser: t.max_riser, min_tread: t.min_tread, min_width: t.min_width, rule: t.rule, run_risers: risers.clamp(0, 100_000) as u32, run_width: width }));
            }
        }
        if let Some((name, height, rails)) = parts.rails.get(&o.id).and_then(|t| parts.rail_types.get(t)) {
            e.rail = Some(Box::new(RailFacts { ty: name.clone(), height: *height, rails: rails.clone() }));
        }
        d.elems.push(e);
    }
    d.types.append(&mut new_types);
    if !defs.is_empty() {
        std::sync::Arc::make_mut(&mut d.shapes.0).append(&mut defs);
    }
    n
}

/// Stands for the glass of a panel that names no material.
const CLEAR: i64 = i64::MIN;

/// Gives an element the true shape kept under `key`, if one was read. `placed` holds the
/// directions and zero point of a placed family's type in the model; without it the shape is
/// already where it stands in the model. A face is shown in its own material; one that names
/// none in `own` (colour and how see-through), when given. True when a shape was put on.
fn put_shape(d: &Doc, e: &mut Element, shapes: &std::collections::HashMap<i64, crate::rvt_shapes::RvtShape>, defs: &mut std::collections::BTreeMap<u64, ShapeDef>, key: i64, placed: Option<([f64; 3], [f64; 3], [f64; 3], [f64; 3])>, parts: &Parts, own: Option<i64>) -> bool {
    let (Some(shape), Some((o, angle))) = (shapes.get(&key), d.shape_frame(e)) else { return false };
    if shape.faces.is_empty() || key < 0 {
        return false;
    }
    // how far a shape that already stands in the model reaches above the element's lowest height
    let top = if placed.is_none() { (shape.hi[2] - o[2]).max(0.0) } else { 0.0 };
    let (x, y, z, at) = placed.unwrap_or(([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]));
    // measured from the element's own place: moved back to its point, turned back by its angle
    let (s, c) = angle.sin_cos();
    let turn = |v: [f64; 3]| [c * v[0] + s * v[1], -s * v[0] + c * v[1], v[2]];
    let (x, y, z, t) = (turn(x), turn(y), turn(z), turn([at[0] - o[0], at[1] - o[1], at[2] - o[2]]));
    let m = [x[0], x[1], x[2], y[0], y[1], y[2], z[0], z[1], z[2], t[0], t[1], t[2]];
    if m.iter().any(|v| !v.is_finite()) {
        return false;
    }
    // (a door type that keeps plan lines: its frame too, cut from its shape at each plan's height)
    let cuts = if e.kind == crate::model::Kind::Door && !shape.plan.is_empty() { vec![crate::model::ShapeCut { frame: true, ..Default::default() }] } else { vec![] };
    defs.entry(key as u64).or_insert_with(|| ShapeDef {
        // (a door or window type's plan lines, where its record keeps them)
        plan: shape.plan.iter().zip(shape.plan_levels.iter().chain(std::iter::repeat(&0))).filter(|(l, _)| l.len() >= 2).map(|(l, lv)| crate::model::PlanMark { pts: l.iter().map(|p| [p[0] as f64, p[1] as f64]).collect(), closed: false, pen: 1, dash: false, fill: None, levels: *lv }).collect(),
        both: false,
        cuts,
        faces: shape
            .faces
            .iter()
            .map(|f| {
                let made_of = if parts.paints.contains_key(&f.mat) { Some(f.mat) } else { own };
                let paint = made_of.and_then(|m| if m == CLEAR { Some(([185, 215, 235], 1.0)) } else { parts.paints.get(&m).copied() });
                ShapeFace { uv: vec![], mat: made_of.and_then(|m| parts.materials.get(&m)).map(|n| crate::pattern::key(n)).unwrap_or(0), pts: f.pts.clone(), lines: f.lines.clone(), glass: f.glass || paint.map(|p| p.1 >= SEE_THROUGH).unwrap_or(false), paint: paint.map(|p| p.0), soft: vec![] }
            })
            .collect(),
    });
    e.shape = Some(ShapeUse { def: key as u64, m, top, family: false, wall: None, hole: None });
    true
}
