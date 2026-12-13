//! Turns what the reader (`rvt.rs`) found in one of the original program's files into an Atrium
//! project, or into types added to the open project (for family files).

use crate::geom::*;
use crate::model::*;
use crate::rvt::{RvtFamily, RvtFile};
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

/// A new project holding everything the reader understood: levels, grids, straight walls,
/// wall types, stair types and empty sheets. Also returns plain-words lines on what came across.
pub fn to_doc(f: &RvtFile, name: &str) -> (Doc, Vec<String>) {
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

    // the drawing scale of the file's first floor plan becomes the scale of the new views
    if let Some(s) = f.views.iter().find(|v| !v.template && v.kind == "floor plan" && v.scale >= 1.0).map(|v| v.scale) {
        let detail = crate::app::detail_for_scale(units, s);
        for v in &mut d.views {
            v.scale = s;
            v.detail = detail;
        }
    }
    let mut sheets = 0;
    for s in f.sheets.iter().take(300) {
        let id = d.new_id();
        d.views.push(View { id, kind: ViewKind::Sheet, name: s.name.clone(), sheet_no: s.number.clone(), scale: 1.0, ..Default::default() });
        sheets += 1;
    }

    lines.push(format!("Brought in: {} levels, {} grids, {} walls, {} wall types, {} stair types, {} sheets (empty).", d.levels.len(), d.grids.len(), walls, n_wall_types, n_stair_types, sheets));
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
