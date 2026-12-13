//! Turns what the reader (`rvt.rs`) found in one of the original program's files into an Atrium
//! project, or into types added to the open project (for family files).

use crate::geom::*;
use crate::model::*;
use crate::rvt::{RvtFamily, RvtFile};
use crate::rvt_mep::RvtRun;
use crate::rvt_sheets::{RvtInstance, RvtLink, Sheets};
use crate::units::*;

/// Millimetres or feet and inches? Judged from the scales of the file's own views
/// (1:100, 1:50 ... against 1:96, 1:48 ...), then from its wall type widths.
pub fn guess_units(f: &RvtFile) -> UnitSys {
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
}

/// Reads one of the original program's files with everything the add-on readers know about:
/// the file itself, its ducts and pipes, what sits on its sheets, and the walls of the files
/// linked into it (when those files lie in the same folder).
pub fn read_all(path: &std::path::Path) -> Result<(RvtFile, Extras), String> {
    let mut mep = crate::rvt_mep::Mep::new();
    let mut sheets = Sheets::new();
    let f = crate::rvt::read_with(path, &mut |l, r| {
        mep.take(l, r);
        sheets.take(l, r);
    })?;
    mep.finish();
    sheets.finish();
    let mut linked = vec![];
    if let Some(folder) = path.parent() {
        let mut wanted: Vec<(RvtLink, std::path::PathBuf)> = vec![];
        for l in sheets.links.iter().filter(|l| !l.file.is_empty()).take(8) {
            let p = folder.join(&l.file);
            if p.is_file() && p != path && !wanted.iter().any(|w| w.1 == p && w.0.origin == l.origin) {
                wanted.push((l.clone(), p));
            }
        }
        // the linked files are read side by side
        let results: Vec<Option<RvtFile>> = std::thread::scope(|s| {
            let jobs: Vec<_> = wanted.iter().map(|(_, p)| s.spawn(move || crate::rvt::read(p).ok())).collect();
            jobs.into_iter().map(|j| j.join().ok().flatten()).collect()
        });
        for ((link, _), file) in wanted.into_iter().zip(results) {
            match file {
                Some(file) if !file.walls.is_empty() => linked.push((link, file)),
                _ => {}
            }
        }
    }
    Ok((f, Extras { runs: mep.runs, sheets, notes: mep.notes, linked }))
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
        d.elems.push(Element { id, kind: Kind::Text, level, view: Some(owner), pts: vec![at], h: size, rot: along.y.atan2(along.x), text, align: n.align, pinned: family != -1, ..Default::default() });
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
    let mut lines = vec![];

    // types from the file go in front of Atrium's own, so they are the ones offered first
    let mut front: Vec<ElemType> = vec![];
    for t in &f.wall_types {
        let curtain = t.width <= 1e-6;
        let kind = if curtain { Kind::CurtainWall } else { Kind::Wall };
        if t.name.is_empty() || front.iter().any(|x| x.kind == kind && x.name == t.name) {
            continue;
        }
        let material = match t.layers.len() {
            0 => "Glass".to_string(),
            1 => "1 layer".to_string(),
            n => format!("{} layers", n),
        };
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

    for (name, g) in &f.grids {
        if g.iter().all(|v| v.is_finite()) {
            let id = d.new_id();
            d.grids.push(Grid { id, name: name.clone(), a: p2(g[0], g[1]), b: p2(g[2], g[3]) });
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
        e.pts = vec![p2(w.from[0], w.from[1]), p2(w.to[0], w.to[1])];
        e.off = w.base - level.elev;
        e.h = w.height;
        e.flip = w.flipped;
        e.top = None;
        if !curtain {
            if let Some(top) = d.levels.iter().find(|l| !w.top_level.is_empty() && l.name == w.top_level) {
                e.top = Some(top.id);
                e.d = w.base + w.height - top.elev;
            } else {
                e.d = 0.0;
            }
        }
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
    if !d.levels.is_empty() {
        let mut named: Vec<(Kind, &str, f64, f64)> = vec![];
        for r in runs {
            let (kind, ty) = match (r.kind.as_str(), r.diameter > 0.0) {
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
    // file view number -> (Atrium view, the point of that drawing where the file's view has its zero)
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
                fresh.push(View { id, kind, name: v.name.clone(), level: level.id, scale, detail, ..Default::default() });
                any_plan = true;
                (kind, Proj::Plan, straight)
            }
            "3D view" => {
                let Some(t) = v.toward.filter(flat) else { continue };
                let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
                if len < 1e-6 {
                    continue;
                }
                // Atrium looks along the opposite of the file's "toward the eye" direction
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
        made.push((v.id, id, origin.filter(|_| straight).map(|o| project(proj, o))));
        // the box the drawing is cropped to
        if let Some(c) = s.crops.iter().find(|c| c.view_id == v.id).filter(|_| straight && kind != ViewKind::Drafting) {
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
        let lower = v.name.to_lowercase();
        if lower.contains("sheet") && (lower.contains("index") || lower.contains("list")) {
            let id = d.new_id();
            d.views.push(View { id, kind: ViewKind::Schedule, name: v.name.clone(), scale: 1.0, sheet_list: true, ..Default::default() });
            lists.push((sch.schedule_id, id));
        }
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
        d.views.push(View { id, kind: ViewKind::Sheet, name: sh.name.clone(), sheet_no: sh.number.clone(), scale: 1.0, placed: list, paper, bare, ..Default::default() });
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
    if ducts + pipes + trays > 0 {
        lines.push(format!("Building services: {} ducts, {} pipes, {} cable trays and conduits (straight runs, coloured by what they carry), and {} pieces of fittings and equipment (elbows, tees and the ways through units, drawn as short runs).", ducts, pipes, trays, fittings));
    }
    lines.push(format!("Drawings: {} of the file's own views, {} sheets ({} with their own title block) with {} views and schedules placed on them, {} text notes and labels, {} drawn lines, {} pictures.", n_views, sheets, n_blocks, on_sheets, n_notes, n_lines, n_pictures));
    if n_linked > 0 {
        let names: Vec<String> = x.linked.iter().map(|l| l.0.file.clone()).collect();
        lines.push(format!("Linked files shown in grey (walls only): {} walls from {}.", n_linked, names.join(", ")));
    }
    let missing: Vec<String> = s.links.iter().filter(|l| !x.linked.iter().any(|k| k.0.file == l.file)).map(|l| l.file.clone()).collect();
    if !missing.is_empty() {
        lines.push(format!("Linked files not shown (not found next to this file, or nothing readable in them): {}.", missing.join(", ")));
    }
    lines.push("Not brought in yet: schedules other than sheet lists, the true shapes of fittings and equipment (they come as short runs), flexible ducts, doors, windows, floors, roofs and rooms; title block parts that are switched on and off by the sheet's type are all shown.".to_string());
    lines.push(format!("Lengths are shown in {}.", if units == UnitSys::Metric { "millimetres" } else { "feet and inches" }));
    lines.extend(f.notes.iter().cloned());
    (d, lines)
}

/// "762.00 mm", "2' 6\"", "30 in" and plain numbers, as feet. Plain numbers count in `fallback`.
fn family_len(text: &str, fallback: UnitSys) -> Option<f64> {
    let t = text.trim();
    let split = t.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(t.len());
    let (num, unit) = (t[..split].parse::<f64>().ok()?, t[split..].trim().to_lowercase());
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
        _ => return parse_len(t, fallback),
    };
    Some(feet)
}

/// Adds a family file's types to the project as types of the matching kind. Returns how many
/// were added and what kind they became.
pub fn add_family(d: &mut Doc, fam: &RvtFamily) -> (usize, Kind) {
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
    for (type_name, params) in &fam.types {
        let get = |names: &[&str]| -> Option<f64> {
            params.iter().find(|(n, _)| names.iter().any(|x| n.eq_ignore_ascii_case(x))).and_then(|(_, v)| family_len(v, d.units)).filter(|v| *v > 1e-6 && *v < 1000.0)
        };
        let name = if type_name.is_empty() { fam.name.clone() } else { format!("{} {}", fam.name, type_name) };
        if name.trim().is_empty() || d.find_type(kind, &name).is_some() {
            continue;
        }
        let (bw, bh, bd) = base.as_ref().map(|b| (b.w, b.h, b.d)).unwrap_or((mm(600.0), mm(750.0), mm(600.0)));
        let w = get(&["Width"]).unwrap_or(bw);
        let h = get(&["Height"]).unwrap_or(bh);
        // doors and windows keep the usual third size (sill height and the like)
        let depth = if matches!(kind, Kind::Door | Kind::Window) { bd } else { get(&["Depth", "Length"]).unwrap_or(bd) };
        let material = params.iter().find(|(n, _)| n.to_lowercase().contains("material")).map(|(_, v)| v.clone()).unwrap_or_default();
        d.types.push(ElemType { kind, name, w, h, d: depth, material });
        added += 1;
    }
    (added, kind)
}
