//! Turns what the reader (`rvt.rs`) found in one of the original program's files into an Atrium
//! project, or into types added to the open project (for family files).

use crate::geom::*;
use crate::model::*;
use crate::rvt::{RvtFamily, RvtFile};
use crate::rvt_mep::RvtRun;
use crate::rvt_sheets::{RvtNote, RvtPlaced};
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

/// Reads one of the original program's files with everything the add-on readers know about:
/// the file itself, its ducts and pipes, and what sits on its sheets.
pub fn read_all(path: &std::path::Path) -> Result<(RvtFile, Vec<RvtRun>, Vec<RvtPlaced>, Vec<RvtNote>, Vec<String>), String> {
    let mut mep = crate::rvt_mep::Mep::new();
    let mut sheets = crate::rvt_sheets::Sheets::new();
    let f = crate::rvt::read_with(path, &mut |l, r| {
        mep.take(l, r);
        sheets.take(l, r);
    })?;
    mep.finish();
    sheets.finish();
    Ok((f, mep.runs, sheets.placed, sheets.notes, mep.notes))
}

/// A new project holding what the reader understood of the file itself: levels, grids, straight
/// walls, wall types, stair types, views and sheets.
pub fn to_doc(f: &RvtFile, name: &str) -> (Doc, Vec<String>) {
    to_doc_with(f, name, &[], &[], &[])
}

/// The same, with the file's ducts and pipes, the views placed on its sheets and its text
/// notes. Also returns plain-words lines on what came across.
pub fn to_doc_with(f: &RvtFile, name: &str, runs: &[RvtRun], placed: &[RvtPlaced], notes: &[RvtNote]) -> (Doc, Vec<String>) {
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
    let (mut ducts, mut pipes, mut trays) = (0, 0, 0);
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
                Kind::Duct => ducts += 1,
                Kind::Pipe => pipes += 1,
                _ => trays += 1,
            }
        }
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
        match v.kind.as_str() {
            "floor plan" | "ceiling plan" => {
                let Some(level) = level_of(&d, v.level_id) else { continue };
                let straight = matches!((v.right, v.up), (Some(r), Some(u)) if (r[0] - 1.0).abs() < 1e-6 && (u[1] - 1.0).abs() < 1e-6);
                let id = d.new_id();
                let kind = if v.kind == "floor plan" { ViewKind::Plan } else { ViewKind::Ceiling };
                fresh.push(View { id, kind, name: v.name.clone(), level: level.id, scale, detail, ..Default::default() });
                made.push((v.id, id, origin.filter(|_| straight).map(|o| p2(o[0], o[1]))));
                any_plan = true;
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
                let (sy, cy) = yaw.sin_cos();
                let (sp, cp) = pitch.sin_cos();
                let (right, up) = ([sy, -cy, 0.0], [cy * sp, sy * sp, cp]);
                let dot = |a: &[f64; 3], b: &[f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                let id = d.new_id();
                fresh.push(View { id, kind: ViewKind::ThreeD, name: v.name.clone(), scale, detail, yaw, pitch, ..Default::default() });
                made.push((v.id, id, origin.map(|o| p2(dot(&o, &right), dot(&o, &up)))));
                any_3d = true;
            }
            "section or elevation" => {
                let Some(t) = v.toward.filter(flat) else { continue };
                let len = (t[0] * t[0] + t[1] * t[1]).sqrt();
                if len < 0.99 || t[2].abs() > 0.01 {
                    continue;
                }
                let fwd = p2(-t[0] / len, -t[1] / len);
                let right = p2(fwd.y, -fwd.x);
                let id = d.new_id();
                fresh.push(View { id, kind: ViewKind::Elevation, name: v.name.clone(), dir: fwd.y.atan2(fwd.x), scale, detail, ..Default::default() });
                made.push((v.id, id, origin.map(|o| p2(p2(o[0], o[1]).dot(right), o[2]))));
                any_elev = true;
            }
            _ => {}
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

    // paper: the smallest usual size that holds everything the file puts on its sheets
    let on_sheet = |id: i64| f.sheets.iter().any(|s| s.id == id);
    let (mut far_x, mut far_y) = (0.0f64, 0.0f64);
    for p in placed.iter().filter(|p| on_sheet(p.sheet_id)) {
        far_x = far_x.max(p.at[0]);
        far_y = far_y.max(p.at[1]);
    }
    for n in notes.iter().filter(|n| on_sheet(n.view_id)) {
        far_x = far_x.max(n.at[0] + n.box_width * n.along[0].abs());
        far_y = far_y.max(n.at[1]);
    }
    let papers: &[(f64, f64)] = match units {
        UnitSys::Metric => &[(841.0 / 304.8, 594.0 / 304.8), (1189.0 / 304.8, 841.0 / 304.8)],
        UnitSys::Imperial => &[(3.0, 2.0), (3.5, 2.5), (4.0, 3.0)],
    };
    let paper = papers.iter().find(|p| far_x <= p.0 && far_y <= p.1).or(papers.last()).copied();

    let (mut sheets, mut on_sheets, mut n_notes) = (0, 0, 0);
    let mut sheet_ids: Vec<(i64, Id)> = vec![];
    for s in f.sheets.iter().take(300) {
        let id = d.new_id();
        let mut list = vec![];
        for p in placed.iter().filter(|p| p.sheet_id == s.id) {
            let Some((_, view, anchor)) = made.iter().find(|m| m.0 == p.view_id) else { continue };
            let pid = d.new_id();
            list.push(Placed { id: pid, view: *view, pos: p2(p.at[0], p.at[1]), anchor: *anchor, label: p.label.map(|l| p2(l[0], l[1])) });
            on_sheets += 1;
        }
        d.views.push(View { id, kind: ViewKind::Sheet, name: s.name.clone(), sheet_no: s.number.clone(), scale: 1.0, placed: list, paper, ..Default::default() });
        sheet_ids.push((s.id, id));
        sheets += 1;
    }

    // text notes on sheets and plans
    if let Some(level) = d.levels.first().map(|l| l.id) {
        for n in notes {
            let owner = sheet_ids.iter().find(|s| s.0 == n.view_id).map(|s| s.1).or_else(|| {
                made.iter().find(|m| m.0 == n.view_id).map(|m| m.1).filter(|id| d.views.iter().any(|v| v.id == *id && matches!(v.kind, ViewKind::Plan | ViewKind::Ceiling)))
            });
            let Some(owner) = owner else { continue };
            let rows = n.text.split('\n').count().max(1) as f64;
            // letter size: what the note asks for in points, else worked out from the height of its box
            let size = if n.points > 0.0 { n.points / 72.0 / 12.0 } else if n.box_height > 0.0 { n.box_height / (rows * 1.2) } else { mm(2.5) };
            let mut e = d.make(Kind::Text, level, None);
            e.view = Some(owner);
            e.pts = vec![p2(n.at[0], n.at[1])];
            e.h = size;
            e.rot = n.along[1].atan2(n.along[0]);
            e.text = n.text.clone();
            d.elems.push(e);
            n_notes += 1;
        }
    }

    lines.push(format!("Brought in: {} levels, {} grids, {} walls, {} wall types, {} stair types.", d.levels.len(), d.grids.len(), walls, n_wall_types, n_stair_types));
    if ducts + pipes + trays > 0 {
        lines.push(format!("Building services: {} ducts, {} pipes, {} cable trays and conduits (straight runs, coloured by what they carry).", ducts, pipes, trays));
    }
    lines.push(format!("Drawings: {} of the file's own views, {} sheets with {} views placed on them, {} text notes.", n_views, sheets, on_sheets, n_notes));
    lines.push("Not brought in yet: title blocks, pictures and schedules on sheets, linked models, crop boxes, fittings and equipment.".to_string());
    lines.push(format!("Lengths are shown in {}.", if units == UnitSys::Metric { "millimetres" } else { "feet and inches" }));
    if let Some(n) = f.element_count {
        lines.push(format!("The file holds {} elements in all; the kinds listed below were not brought in.", n));
    }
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
