//! Add-on to the reader in `rvt.rs`: floors, ceilings, roofs, rooms and placed families
//! (doors, windows, furniture, equipment ...) in the original program's project files.
//! Own code, written from looking at the records of sample files. Lengths are in feet.

use crate::rvt::{Layout, Obj, Record, Val};
use std::collections::{BTreeMap, BTreeSet};

/// A family: its name and the number of the category it belongs to.
#[derive(Clone, Debug, Default)]
pub struct RvtFamily {
    pub name: String,
    pub category: i64,
}

/// One type of a family, with the box around its shape in the type's own directions
/// (x along its width, y front to back, z up) and, for doors and windows, the hole it cuts.
#[derive(Clone, Debug, Default)]
pub struct RvtSymbol {
    /// the sizes and ratings its family gives the type
    pub values: Vec<RvtValue>,
    /// words kept with the type, each under the number of its kind of value
    pub texts: Vec<(i64, String)>,
    pub family_id: i64,
    pub name: String,
    /// low corner, high corner
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    /// the cut in the host wall: left, right, bottom, top
    pub cut: Option<[f64; 4]>,
    /// a mirrored or otherwise varied twin of a type names the type it stands for (its name
    /// and values are only kept there); -1 for a type of its own
    pub master_id: i64,
}

/// One baluster or post of a railing type: its distance from the one before it, its own type,
/// and the rails (-1: the floor, -2: the top rail) its ends stand from, and how far.
#[derive(Clone, Debug, Default)]
pub struct RvtBaluster {
    pub space: f64,
    pub type_id: i64,
    pub low: f64,
    pub high: f64,
    pub base_rail: i64,
    pub top_rail: i64,
}
#[derive(Clone, Debug, Default)]
pub struct RvtRailRule {
    pub balusters: Vec<RvtBaluster>,
    pub end: f64,
    /// what happens with the space that is left: 0 beginning, 1 end, 2 centre, 3 spread
    pub left: i64,
    pub posts: Vec<RvtBaluster>,
    /// the rails below the top one by their number, with their heights
    pub rails: Vec<(i64, f64)>,
}
/// A type of curtain wall panel or mullion: its family and its name, and how thick a panel is.
#[derive(Clone, Debug, Default)]
pub struct RvtSysType {
    /// the material it is made of, -1 for none
    pub material_id: i64,
    pub family_id: i64,
    pub master_id: i64,
    pub name: String,
    pub thickness: f64,
}

/// A family placed in the model.
#[derive(Clone, Debug, Default)]
pub struct RvtInst {
    /// the sizes and ratings of its family that this one has for itself
    pub values: Vec<RvtValue>,
    /// words kept with the placed thing, each under the number of its kind of value
    pub texts: Vec<(i64, String)>,
    pub symbol_id: i64,
    pub level_id: i64,
    /// the wall (or other element) it sits in, -1 for none
    pub host_id: i64,
    pub origin: [f64; 3],
    /// the directions of the type's x and y after placing
    pub x: [f64; 3],
    pub y: [f64; 3],
    pub z: [f64; 3],
    pub mark: String,
    /// a door or window whose "from" and "to" rooms a person swapped
    pub rooms_swapped: bool,
    /// the phase of work it was taken down in (the phase's own number in the file), -1 when it stands
    pub gone_id: i64,
    /// the phase of work it was made in (the phase's own number in the file), -1 for none
    pub phase_id: i64,
}

/// A floor, ceiling or roof: its outlines (the first is the largest) at their real heights.
#[derive(Clone, Debug, Default)]
pub struct RvtSlab {
    /// the phase of work it was taken down in (the phase's own number in the file), -1 when it stands
    pub gone_id: i64,
    /// the phase of work it was made in (the phase's own number in the file), -1 for none
    pub phase_id: i64,
    /// "floor", "ceiling" or "roof"
    pub kind: String,
    /// the element's own number (its true shape is kept under the same number)
    pub id: i64,
    pub level_id: i64,
    pub loops: Vec<Vec<[f64; 3]>>,
    pub thickness: f64,
    /// the height of a floor's top above the model's zero, when the file gives it
    pub top: Option<f64>,
    /// the number of its type, -1 for none
    pub type_id: i64,
    /// words kept with it, each under the number of its kind of value
    pub texts: Vec<(i64, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct RvtRoom {
    /// the room's height, the level its top is tied to (-1 for none), and how far its top
    /// and bottom stand off their levels (feet)
    pub height: f64,
    pub upper_level_id: i64,
    pub upper_offset: f64,
    pub lower_offset: f64,
    /// words kept with the room, each under the number of its kind of value
    pub texts: Vec<(i64, String)>,
    /// the room's own number (its true shape is kept under the same number)
    pub id: i64,
    pub level_id: i64,
    pub at: [f64; 2],
    pub name: String,
    pub number: String,
    /// the phase of work the room belongs to (the phase's own number in the file)
    pub phase_id: i64,
    /// for an area of an area plan: the area scheme it belongs to; -1 for rooms and spaces
    pub scheme_id: i64,
    /// for an area: what it is used for (its area type's own number in the file), -1 for none
    pub use_id: i64,
}

/// A whole stair as the file counts it.
#[derive(Clone, Debug, Default)]
pub struct RvtStair {
    pub type_id: i64,
    pub risers: i64,
    pub riser: f64,
    pub tread: f64,
    pub height: f64,
    pub base_id: i64,
    pub top_id: i64,
}

/// What a stair type asks of its stairs.
#[derive(Clone, Debug, Default)]
pub struct RvtStairRules {
    pub name: String,
    pub max_riser: f64,
    pub min_tread: f64,
    pub min_width: f64,
    /// the comfort rule: so many risers and so many treads together, least and most
    pub rule: [f64; 4],
}

/// An element known only by its true shape: what it is ("stair", "railing", "trim").
#[derive(Clone, Debug)]
pub struct RvtOther {
    /// the phase of work it was taken down in (the phase's own number in the file), -1 when it stands
    pub gone_id: i64,
    /// the phase of work it was made in (the phase's own number in the file), -1 for none
    pub phase_id: i64,
    pub id: i64,
    pub kind: &'static str,
    /// the name shown for it ("Stair Run", "Top Rail" ...)
    pub name: &'static str,
    pub level_id: i64,
}

/// A placed group: many elements kept together under one name.
#[derive(Clone, Debug)]
pub struct RvtGroup {
    /// the number of its type (which holds its name)
    pub type_id: i64,
    pub level_id: i64,
    /// how far its origin stands above its level
    pub offset: f64,
    /// the row of copies it belongs to, -1 for none
    pub row_id: i64,
    pub option_id: i64,
    pub texts: Vec<(i64, String)>,
}

#[derive(Default)]
pub struct Parts {
    /// groups that stand in the building, and the name and words of each group type
    pub groups: Vec<RvtGroup>,
    pub group_types: BTreeMap<i64, (String, Vec<(i64, String)>)>,
    found_groups: BTreeMap<i64, RvtGroup>,
    /// rows of copies that belong to a design option: row, option
    row_options: BTreeMap<i64, i64>,
    /// the classes of groups, their types and rows of copies
    group_classes: [u16; 5],
    pub families: BTreeMap<i64, RvtFamily>,
    pub symbols: BTreeMap<i64, RvtSymbol>,
    pub instances: Vec<RvtInst>,
    /// the element numbers of `instances`, in the same order
    pub instance_ids: Vec<i64>,
    pub slabs: Vec<RvtSlab>,
    pub rooms: Vec<RvtRoom>,
    /// line styles by number: the category (or part of one, such as the glass of doors) each stands for
    pub styles: BTreeMap<i64, i64>,
    /// stair runs, landings and supports, railings and their rails, wall trims: elements
    /// known only by their true shape (kept under their own number)
    pub others: Vec<RvtOther>,
    /// whole stairs with their step counts, and the types with their rules
    pub stairs: BTreeMap<i64, RvtStair>,
    pub stair_types: BTreeMap<i64, RvtStairRules>,
    /// parts of stairs: the stair each belongs to, and for a run its width and risers
    pub stair_parts: BTreeMap<i64, (i64, f64, i64)>,
    /// the run or landing each support carries
    pub stair_supports: BTreeMap<i64, i64>,
    /// types of railings: name, height of the top rail, heights of the rails below it
    pub rail_types: BTreeMap<i64, (String, f64, Vec<f64>)>,
    /// the rules those types place balusters by
    pub rail_rules: BTreeMap<i64, RvtRailRule>,
    /// the type each railing is of
    pub rails: BTreeMap<i64, i64>,
    stair_classes: [u16; 3],
    /// the types of curtain wall panels and mullions: the category each stands for
    pub sys_symbols: BTreeMap<i64, i64>,
    pub sys_types: BTreeMap<i64, RvtSysType>,
    /// records whose shapes other shapes show inside themselves (treads, rails, balusters, panels)
    pub shape_symbols: Vec<i64>,
    found_others: BTreeMap<i64, Option<RvtOther>>,
    found_instances: BTreeMap<i64, Option<RvtInst>>,
    found_slabs: BTreeMap<i64, Option<RvtSlab>>,
    found_rooms: BTreeMap<i64, Option<RvtRoom>>,
    /// things that belong to a design option: element, option
    options: BTreeMap<i64, i64>,
    /// areas of area plans and spaces (the heating and cooling twins of rooms): they share the
    /// rooms' kind of record but are not rooms
    pub areas: Vec<RvtRoom>,
    /// the area schemes ("Gross Building", "Rentable"), by number
    pub area_schemes: BTreeMap<i64, String>,
    /// the area types: what each stands for (0 gross building area ... 7), by number
    pub area_uses: BTreeMap<i64, i64>,
    use_class: u16,
    scheme_class: u16,
    /// the values the project defines itself: name, and what it measures (the file's long
    /// name for it, like "autodesk.spec.aec:length-1.0.0")
    pub defs: BTreeMap<i64, (String, String)>,
    /// the types of floors, ceilings and roofs, and the names of the materials, by number
    pub slab_types: BTreeMap<i64, RvtSlabType>,
    pub materials: BTreeMap<i64, String>,
    /// the colour of each material, and how see-through it is (0 to 1)
    pub paints: BTreeMap<i64, ([u8; 3], f64)>,
    /// fill patterns, and for each material its surface pattern, cut pattern and their colours
    pub patterns: BTreeMap<i64, (String, crate::pattern::Pattern)>,
    pub looks: BTreeMap<i64, (i64, i64, [u8; 3], [u8; 3])>,
    /// the picture a material's appearance shows as its colour: the file as it is named
    /// inside the folders of material pictures, and the real width and height it covers (feet)
    pub pics: BTreeMap<i64, (String, f64, f64)>,
    pattern_class: u16,
    /// the material a category (or part of one) is shown in, by the number of its style
    pub style_mats: BTreeMap<i64, i64>,
    slab_classes: Vec<u16>,
    material_class: u16,
    def_classes: Vec<u16>,
    found_areas: BTreeMap<i64, RvtRoom>,
    classes: Option<Classes>,
}

struct Classes {
    family: u16,
    symbol: u16,
    instance: u16,
    floor: u16,
    ceiling: u16,
    roof: u16,
    room: u16,
    gstyle: u16,
    others: Vec<(u16, &'static str, &'static str)>,
    shape_symbols: Vec<u16>,
    sys: [(u16, i64); 2],
    line: u16,
    arc: u16,
    loop_: u16,
}

/// One value a family gives its type or a placed thing: the number of its kind of value, and
/// the value as words, a number and a whole number (only one of them is in use; which one
/// follows from the kind of value).
#[derive(Clone, Debug, Default)]
pub struct RvtValue {
    pub id: i64,
    pub words: String,
    pub number: f64,
    pub whole: i64,
    /// another element it names (a material, say), by that element's number; 0 for none
    pub element: i64,
}

/// A type of floor, ceiling or roof: its name, its layers from the top down (width, and the
/// number of the material), and the words kept with it.
#[derive(Clone, Debug, Default)]
pub struct RvtSlabType {
    pub name: String,
    pub layers: Vec<(f64, i64)>,
    pub texts: Vec<(i64, String)>,
}

/// The layers of a wall, floor, ceiling or roof type: width and material number of each.
pub(crate) fn layers_of(e: &Obj, objs: &[Obj]) -> Vec<(f64, i64)> {
    let Some(Val::Rows(rows)) = e.link("m_pCompoundStructure").and_then(|i| objs.get(i)).and_then(|o| o.get("m_layers")) else { return vec![] };
    rows.iter()
        .take(100)
        .filter_map(|row| {
            let width = row.iter().find_map(|(k, v)| if let ("m_layerWidth", Val::Num(x)) = (k.as_str(), v) { Some(*x) } else { None })?;
            let material = row.iter().find_map(|(k, v)| if let ("m_materialId", Val::Int(i)) = (k.as_str(), v) { Some(*i) } else { None }).unwrap_or(-1);
            width.is_finite().then_some((width, material))
        })
        .collect()
}

/// The table of values a family gives a type ("m_pParams") or one placed thing
/// ("m_pInstParams").
fn family_values(e: &Obj, objs: &[Obj], link: &str) -> Vec<RvtValue> {
    let Some(Val::Rows(rows)) = e.link(link).and_then(|i| objs.get(i)).and_then(|o| o.get("m_params")) else { return vec![] };
    rows.iter()
        .take(1000)
        .filter_map(|row| {
            let mut v = RvtValue::default();
            for (k, x) in row {
                match (k.as_str(), x) {
                    ("m_paramId", Val::Int(i)) => v.id = *i,
                    ("m_str", Val::Text(t)) if t.len() <= 400 => v.words = t.clone(),
                    ("m_value", Val::Num(n)) if n.is_finite() => v.number = *n,
                    ("m_int", Val::Int(i)) => v.whole = *i,
                    ("m_elemId", Val::Int(i)) if *i > 0 => v.element = *i,
                    _ => {}
                }
            }
            (v.id != 0).then_some(v)
        })
        .collect()
}

/// The words kept with an element (finishes, materials, marks ...): each under the number
/// of its kind of value.
pub(crate) fn texts(e: &Obj, objs: &[Obj]) -> Vec<(i64, String)> {
    let mut out = vec![];
    let Some(set) = e.link("m_pParamValueSetAString").and_then(|i| objs.get(i)) else { return out };
    if let Some(Val::Rows(rows)) = set.get("m_paramSet") {
        for row in rows.iter().take(200) {
            let id = row.iter().find(|(k, _)| k == "m_paramId").and_then(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None });
            let text = row.iter().find(|(k, _)| k == "m_value").and_then(|(_, v)| if let Val::Text(t) = v { Some(t.clone()) } else { None });
            if let (Some(id), Some(t)) = (id, text) {
                if !t.is_empty() && t.len() <= 400 && !t.starts_with('\u{1}') {
                    out.push((id, t));
                }
            }
        }
    }
    // numbers and whole numbers (yes/no values among them) are kept the same way in sets
    // of their own; they go into the same list marked "\u{1}n" and "\u{1}i" (a number is in
    // the file's own units: `orig` writes it out once it knows what it measures)
    // (a value that names another element is marked "\u{1}e" with that element's number)
    for (link, mark) in [("m_pParamValueSetDouble", 'n'), ("m_pParamValueSetInt", 'i'), ("m_pParamValueSetElementId", 'e')] {
        let Some(set) = e.link(link).and_then(|i| objs.get(i)) else { continue };
        if let Some(Val::Rows(rows)) = set.get("m_paramSet") {
            for row in rows.iter().take(200) {
                let id = row.iter().find(|(k, _)| k == "m_paramId").and_then(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None });
                let value = row.iter().find(|(k, _)| k == "m_value").map(|(_, v)| v);
                match (id, value) {
                    (Some(id), Some(Val::Num(x))) if mark == 'n' && x.is_finite() => out.push((id, format!("\u{1}n{}", x))),
                    (Some(id), Some(Val::Int(x))) if mark == 'i' => out.push((id, format!("\u{1}i{}", x))),
                    (Some(id), Some(Val::Int(x))) if mark == 'e' && *x > 0 => out.push((id, format!("\u{1}e{}", x))),
                    _ => {}
                }
            }
        }
    }
    out
}

fn sane(v: &[f64], limit: f64) -> bool {
    v.iter().all(|x| x.is_finite() && x.abs() < limit)
}
fn xyz(v: &[f64]) -> [f64; 3] {
    [v[0], v[1], v[2]]
}

/// The corner points of every outline the record holds, each in drawing order.
fn outlines(objs: &[Obj], c: &Classes) -> Vec<Vec<[f64; 3]>> {
    let mut out = vec![];
    for l in objs.iter().filter(|o| o.class == c.loop_) {
        let mut pts: Vec<[f64; 3]> = vec![];
        for (_, t) in l.links.iter().filter(|(k, _)| k == "m_curves") {
            let Some(curve) = objs.get(*t) else { continue };
            let mut piece: Vec<[f64; 3]> = vec![];
            if curve.class == c.line {
                let (Some(t), Some(o), Some(d)) = (curve.nums("m_endParams", 2), curve.nums("m_origin", 3), curve.nums("m_dirVec", 3)) else { continue };
                for t in [t[0], t[1]] {
                    piece.push([o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t]);
                }
            } else if curve.class == c.arc {
                let (Some(t), Some(o), Some(x), Some(y), Some(r)) = (curve.nums("m_endParams", 2), curve.nums("m_center", 3), curve.nums("m_xVec", 3), curve.nums("m_yVec", 3), curve.num("m_radius")) else { continue };
                let steps = (((t[1] - t[0]).abs() / (std::f64::consts::PI / 12.0)).ceil() as usize).clamp(2, 48);
                for i in 0..=steps {
                    let a = t[0] + (t[1] - t[0]) * i as f64 / steps as f64;
                    piece.push([o[0] + r * (a.cos() * x[0] + a.sin() * y[0]), o[1] + r * (a.cos() * x[1] + a.sin() * y[1]), o[2] + r * (a.cos() * x[2] + a.sin() * y[2])]);
                }
            } else {
                continue;
            }
            if piece.iter().any(|p| !sane(p, 1.0e6)) {
                continue;
            }
            // pieces follow each other head to tail; one stored the other way round is turned
            if let Some(last) = pts.last() {
                let far = |p: &[f64; 3]| (p[0] - last[0]).powi(2) + (p[1] - last[1]).powi(2) + (p[2] - last[2]).powi(2);
                if far(&piece[piece.len() - 1]) < far(&piece[0]) {
                    piece.reverse();
                }
            }
            for p in piece {
                let same = pts.last().map(|q| (q[0] - p[0]).abs() < 1e-6 && (q[1] - p[1]).abs() < 1e-6 && (q[2] - p[2]).abs() < 1e-6).unwrap_or(false);
                if !same {
                    pts.push(p);
                }
            }
        }
        if pts.len() > 2 {
            let (a, b) = (pts[0], pts[pts.len() - 1]);
            if (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6 && (a[2] - b[2]).abs() < 1e-6 {
                pts.pop();
            }
        }
        if pts.len() >= 3 {
            out.push(pts);
        }
    }
    out
}

/// Area of an outline seen from above.
pub fn plan_area(pts: &[[f64; 3]]) -> f64 {
    let mut a = 0.0;
    for i in 0..pts.len() {
        let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
        a += p[0] * q[1] - q[0] * p[1];
    }
    a.abs() * 0.5
}

/// The picture a material's appearance shows as its colour. The appearance is a list of
/// named values; a picture hangs on one of them as a list of its own, which names what it
/// hangs on ("..._opaque_albedo", "..._generic_diffuse", "..._color"), the real size the
/// picture covers, and the file in up to three sizes ("1/Mats/x.jpg|2/Mats/x.jpg|3/...").
/// Pictures that only roughen or dent a surface are passed over.
fn colour_picture(objs: &[Obj]) -> Option<(String, f64, f64)> {
    let (mut on, mut size) = (String::new(), [0.0f64; 2]);
    let mut second: Option<(String, f64, f64)> = None;
    for o in objs {
        let Some(name) = o.text("m_sName") else { continue };
        match name {
            "UIName" => on = o.text("m_value").unwrap_or("").to_lowercase(),
            "texture_RealWorldScaleX" | "texture_RealWorldScaleY" => {
                let unit = o.text("m_unitTypeId").unwrap_or("");
                let feet = if unit.contains("inches") {
                    1.0 / 12.0
                } else if unit.contains("millimeters") {
                    1.0 / 304.8
                } else if unit.contains("centimeters") {
                    1.0 / 30.48
                } else if unit.contains("meters") {
                    1.0 / 0.3048
                } else {
                    1.0
                };
                size[(name.ends_with('Y')) as usize] = o.num("m_value").filter(|v| v.is_finite() && *v > 0.0).unwrap_or(0.0) * feet;
            }
            "unifiedbitmap_Bitmap" => {
                let Some(file) = o.text("m_value").and_then(|v| v.split('|').next()).map(|v| v.replace('\\', "/")).filter(|v| !v.is_empty()) else { continue };
                // (the same file in three sizes: the size is the folder it starts with)
                let file = match file.split_once('/') {
                    Some((size, rest)) if size.len() == 1 && size.chars().all(|c| c.is_ascii_digit()) => rest.to_string(),
                    _ => file,
                };
                let low = file.to_lowercase();
                let (w, h) = (if size[0] > 0.0 { size[0] } else { 1.0 }, if size[1] > 0.0 { size[1] } else if size[0] > 0.0 { size[0] } else { 1.0 });
                let colour = ["albedo", "diffuse", "_color", "_colour"].iter().any(|k| on.contains(k));
                let relief = ["bump", "rough", "refl", "norm", "cutout", "_spec", "pattern", "relief"].iter().any(|k| on.contains(k) || low.contains(k));
                // (a file named as a relief is never the colour picture, whatever its list is called)
                let named_relief = ["bump", "_norm", "normal", "rough", "cutout", "_spec"].iter().any(|k| low.contains(k));
                if colour && !on.contains("bump") && !named_relief {
                    return Some((file, w, h));
                }
                if named_relief {
                    size = [0.0; 2];
                    continue;
                }
                if !relief && second.is_none() {
                    second = Some((file, w, h));
                }
                size = [0.0; 2];
            }
            _ => {}
        }
    }
    second
}

impl Parts {
    pub fn new() -> Parts {
        Parts::default()
    }

    pub fn take(&mut self, layout: &Layout, rec: &Record) {
        if self.def_classes.is_empty() {
            self.def_classes = ["ParamElemProject", "ParamElemExternal", "ParamElemGlobal"].iter().map(|n| layout.number(n)).collect();
            self.slab_classes = ["FloorAttributes", "CeilingAttributes", "CompoundCeilingType", "CeilingType", "RoofAttributes"].iter().map(|n| layout.number(n)).filter(|n| *n != 0).collect();
            self.material_class = layout.number("MaterialElem");
            self.pattern_class = layout.number("FillPatternElem");
            self.scheme_class = layout.number("AreaMeasureElem");
            self.use_class = layout.number("AreaTypeElem");
            self.group_classes = ["ElementGroup", "ElementGroupType", "Pattern", "GroupAssocMembership", "BaseArrayMembership"].map(|n| layout.number(n));
        }
        if rec.class != 0 && !rec.header && self.group_classes[..3].contains(&rec.class) {
            let (objs, _) = layout.graph(rec);
            let Some(e) = objs.first().filter(|e| e.int("m_id") == Some(rec.id)) else { return };
            if rec.class == self.group_classes[0] {
                // (one that belongs to a view groups only what is drawn on that view)
                if !e.own(false) || e.int("m_ownerDBViewId").unwrap_or(-1) > 0 {
                    self.found_groups.remove(&rec.id);
                    return;
                }
                // what it belongs to is kept in its list of cells: its type and, for a copy in
                // a row of copies, that row
                let of = |class: u16| objs.iter().find(|o| o.class == class).and_then(|o| o.int("m_groupId")).unwrap_or(-1);
                self.found_groups.insert(rec.id, RvtGroup {
                    type_id: of(self.group_classes[3]),
                    level_id: e.int("m_assocLevelId").unwrap_or(-1),
                    offset: e.num("m_offsetFromLevel").filter(|x| x.is_finite()).unwrap_or(0.0),
                    row_id: of(self.group_classes[4]),
                    option_id: e.int("m_designOptionId").unwrap_or(-1),
                    texts: texts(e, &objs),
                });
            } else if rec.class == self.group_classes[1] {
                let name = e.link("m_symbolInfo").and_then(|i| objs.get(i)).and_then(|o| o.text("m_name")).unwrap_or("").to_string();
                self.group_types.insert(rec.id, (name, texts(e, &objs)));
            } else {
                match e.int("m_designOptionId").filter(|o| *o > 0) {
                    Some(o) => self.row_options.insert(rec.id, o),
                    None => self.row_options.remove(&rec.id),
                };
            }
            return;
        }
        if rec.class != 0 && !rec.header && rec.class == self.use_class {
            if let Some(e) = layout.own_fields(rec).filter(|e| e.int("m_id") == Some(rec.id)) {
                self.area_uses.insert(rec.id, e.int("m_eSpaceType").unwrap_or(0));
            }
            return;
        }
        if rec.class != 0 && !rec.header && rec.class == self.scheme_class {
            if let Some(e) = layout.own_fields(rec).filter(|e| e.int("m_id") == Some(rec.id) && e.int("m_famId").unwrap_or(-1) == -1) {
                self.area_schemes.insert(rec.id, e.text("m_areaElemName").unwrap_or("").to_string());
            }
            return;
        }
        if rec.class != 0 && !rec.header && rec.class == self.pattern_class {
            let (objs, _) = layout.graph(rec);
            let Some(e) = objs.first().filter(|e| e.int("m_id") == Some(rec.id) && e.int("m_famId").unwrap_or(-1) == -1) else { return };
            let Some(p) = e.link("m_pFillPattern").and_then(|i| objs.get(i)) else { return };
            let scale = p.num("m_scale").filter(|s| s.is_finite() && *s > 1e-6).unwrap_or(1.0);
            let rows = p.links.iter().filter(|(k, _)| k == "m_gridsArr").filter_map(|(_, i)| objs.get(*i)).filter_map(|g| {
                let (at, step) = (g.nums("m_origin", 2)?, g.nums("m_deltas", 2)?);
                // (what is drawn and what is left out take turns)
                let dashes: Vec<f64> = match g.get("m_segs") {
                    Some(Val::Nums(v)) => v.iter().enumerate().map(|(i, x)| x.abs() * scale * if i % 2 == 0 { 1.0 } else { -1.0 }).collect(),
                    _ => vec![],
                };
                let row = crate::pattern::Row { way: g.num("m_angle").unwrap_or(0.0), at: [at[0] * scale, at[1] * scale], step: [step[0] * scale, step[1] * scale], dashes };
                (row.way.is_finite() && row.at.iter().chain(&row.step).chain(&row.dashes).all(|x| x.is_finite() && x.abs() < 1e4)).then_some(row)
            });
            let found = crate::pattern::Pattern { real: p.int("m_fpTarget") == Some(1), rows: rows.collect() };
            if let Some(name) = p.text("m_name").filter(|n| !n.is_empty()) {
                self.patterns.insert(rec.id, (name.to_string(), found));
            }
            return;
        }
        if rec.class != 0 && !rec.header && (rec.class == self.material_class || self.slab_classes.contains(&rec.class)) {
            let (objs, _) = layout.graph(rec);
            let Some(e) = objs.first().filter(|e| e.int("m_id") == Some(rec.id) && e.int("m_famId").unwrap_or(-1) == -1) else { return };
            if rec.class == self.material_class {
                if let Some(m) = e.link("m_pMaterial").and_then(|i| objs.get(i)) {
                    if let Some(name) = m.text("m_name").filter(|n| !n.is_empty()) {
                        self.materials.insert(rec.id, name.to_string());
                    }
                    let rgb = |n: &str| m.int(n).map(|c| [(c & 255) as u8, (c >> 8 & 255) as u8, (c >> 16 & 255) as u8]).unwrap_or([0; 3]);
                    let which = |n: &str| m.int(n).unwrap_or(-1);
                    self.looks.insert(rec.id, (which("m_surfacePatternId"), which("m_cutPatternId"), rgb("m_surfacePatternColor"), rgb("m_cutPatternColor")));
                    // (the lowest byte is red, the next green, the next blue)
                    if let Some(c) = m.int("m_color") {
                        let clear = m.num("m_transparency").filter(|t| t.is_finite()).unwrap_or(0.0).clamp(0.0, 1.0);
                        self.paints.insert(rec.id, ([(c & 255) as u8, (c >> 8 & 255) as u8, (c >> 16 & 255) as u8], clear));
                    }
                    if let Some(pic) = colour_picture(&objs) {
                        self.pics.insert(rec.id, pic);
                    }
                }
            } else if let Some(name) = e.link("m_symbolInfo").and_then(|i| objs.get(i)).and_then(|o| o.text("m_name")).filter(|n| !n.is_empty()) {
                self.slab_types.insert(rec.id, RvtSlabType { name: name.to_string(), layers: layers_of(e, &objs), texts: texts(e, &objs) });
            }
            return;
        }
        if rec.class != 0 && !rec.header && self.def_classes.contains(&rec.class) {
            // a value the project defines itself: its name and what it measures
            let (objs, _) = layout.graph(rec);
            if let Some(e) = objs.first().filter(|e| e.int("m_id") == Some(rec.id) && e.int("m_famId").unwrap_or(-1) == -1) {
                if let Some(def) = e.link("m_pParamDef").and_then(|i| objs.get(i)) {
                    let name = def.text("m_caption").unwrap_or("").to_string();
                    // (a whole number is told by the kind of its definition only)
                    let whole = def.class == layout.number("ParamDefInt");
                    let measure = def.text("m_specTypeId").filter(|t| !t.is_empty()).unwrap_or(if whole { "autodesk.spec:spec.int64-1.0.0" } else { "" }).to_string();
                    if !name.is_empty() {
                        self.defs.insert(rec.id, (name, measure));
                    }
                }
            }
            return;
        }
        if self.classes.is_none() {
            let n = |s: &str| layout.number(s);
            self.classes = Some(Classes { family: n("Family"), symbol: n("FamilySymbol"), instance: n("FamilyInstance"), floor: n("Floor"), ceiling: n("Ceiling"), roof: n("ProfileRoof"), room: n("RoomElem"), gstyle: n("GStyleElem"), others: [("StairsRun", "stair", "Stair Run"), ("StairsLanding", "stair", "Stair Landing"), ("StairsSupport", "stair", "Stair Support"), ("BaseRailing", "railing", "Railing"), ("HandRail", "railing", "Handrail"), ("TopRail", "railing", "Top Rail"), ("WallSweep", "trim", "Wall Sweep")].iter().map(|(c, k, name)| (n(c), *k, *name)).filter(|(c, _, _)| *c != 0).collect(), shape_symbols: ["StairsTriserSymbol", "ContinuousRailSymbol", "BaseRailingSym"].iter().map(|c| n(c)).filter(|c| *c != 0).collect(), sys: [(n("SysPanelFamSym"), -2000170), (n("SysMullionFamSym"), -2000171)], line: n("GLine"), arc: n("GArc"), loop_: n("CurveLoop") });
        }
        if self.stair_classes == [0; 3] {
            self.stair_classes = ["StairsElement", "StairsType", "StairsRailingAttr"].map(|n| layout.number(n));
        }
        let Some(c) = self.classes.as_ref() else { return };
        let k = rec.class;
        if k != 0 && !rec.header {
            if self.stair_classes.contains(&k) {
                let objs = if k == self.stair_classes[0] { layout.own_fields(rec).into_iter().collect() } else { layout.graph(rec).0 };
                let Some(e) = objs.first().filter(|e| e.int("m_id") == Some(rec.id)) else { return };
                let num = |n: &str| e.num(n).filter(|v| v.is_finite() && v.abs() < 1.0e5).unwrap_or(0.0);
                let name = || e.link("m_symbolInfo").and_then(|i| objs.get(i)).and_then(|s| s.text("m_name")).unwrap_or("").to_string();
                if k == self.stair_classes[0] {
                    self.stairs.insert(rec.id, RvtStair { type_id: e.int("m_typeId").unwrap_or(-1), risers: e.int("m_actualNumberOfRisers").unwrap_or(0), riser: num("m_actualRiserHeight"), tread: num("m_actualTreadDepth"), height: num("m_stairsHeight"), base_id: e.int("m_baseLevelId").unwrap_or(-1), top_id: e.int("m_topLevelId").unwrap_or(-1) });
                } else if k == self.stair_classes[1] {
                    let times = |n: &str| e.int(n).unwrap_or(0) as f64;
                    self.stair_types.insert(rec.id, RvtStairRules { name: name(), max_riser: num("m_maxRiserHeight"), min_tread: num("m_minTreadDepth"), min_width: num("m_minRunWidth"), rule: [times("m_calcRuleRiserMultiplier"), times("m_calcRuleTreadMultiplier"), num("m_calcRuleMinResult"), num("m_calcRuleMaxResult")] });
                } else {
                    let rail = layout.number("NonContinuousRailInfo");
                    let mut below: Vec<f64> = objs.iter().filter(|o| o.class == rail && rail != 0).filter_map(|o| o.num("m_height")).filter(|h| h.is_finite() && h.abs() < 100.0).collect();
                    below.sort_by(|a, b| b.total_cmp(a));
                    let mut top = num("m_topRailHeight");
                    if e.int("m_topRailTypeId").unwrap_or(-1) <= 0 {
                        // (no rail of the special kind at its top: the highest of the others is the top)
                        if let Some(h) = below.first().copied().filter(|h| *h > 0.1) {
                            top = h;
                            below.retain(|x| *x < h - 1e-6);
                        }
                    }
                    self.rail_types.insert(rec.id, (name(), top, below));
                    let one = |o: &Obj| RvtBaluster {
                        space: match o.get("m_spaces") {
                            Some(Val::Nums(v)) => v.first().copied().unwrap_or(0.0),
                            _ => 0.0,
                        },
                        type_id: o.int("m_balusterTypeId").unwrap_or(-1),
                        low: o.num("m_botOffset").unwrap_or(0.0),
                        high: o.num("m_topOffset").unwrap_or(0.0),
                        base_rail: o.int("m_baseReferenceId").unwrap_or(-1),
                        top_rail: o.int("m_topReferenceId").unwrap_or(-2),
                    };
                    let place = e.link("m_oBalusterPlacement").and_then(|i| objs.get(i));
                    let pattern = place.and_then(|p| p.link("m_oBalusterPattern")).and_then(|i| objs.get(i));
                    let posts = place.and_then(|p| p.link("m_oPostPattern")).and_then(|i| objs.get(i));
                    if let Some(p) = pattern {
                        self.rail_rules.insert(
                            rec.id,
                            RvtRailRule {
                                balusters: p.links.iter().filter(|l| l.0 == "m_balusters").filter_map(|l| objs.get(l.1)).map(one).collect(),
                                end: p.num("m_endSpace").unwrap_or(0.0),
                                left: p.int("m_leftOverJustify").unwrap_or(0),
                                posts: ["m_oStartPost", "m_oEndPost", "m_oCornerPost"].iter().filter_map(|n| posts.and_then(|p| p.link(n))).filter_map(|i| objs.get(i)).map(one).collect(),
                                rails: objs.iter().filter(|o| o.class == rail && rail != 0).map(|o| (o.int("m_railId").unwrap_or(0), o.num("m_height").unwrap_or(0.0))).collect(),
                            },
                        );
                    }
                }
                return;
            }
            if let Some((_, kind, name)) = c.others.iter().find(|(n, _, _)| *n == k) {
                if let Some(e) = layout.own_fields(rec).filter(|e| e.int("m_id") == Some(rec.id)) {
                    if let Some(stair) = e.int("m_stairsId").filter(|s| *s > 0 && *kind == "stair") {
                        let risers = e.int("m_topRiserIndex").zip(e.int("m_baseRiserIndex")).map(|(a, b)| a - b).unwrap_or(0);
                        self.stair_parts.insert(rec.id, (stair, e.num("m_actualRunWidth").unwrap_or(0.0), risers));
                    }
                    if let Some(part) = e.int("m_hostCompId").filter(|s| *s > 0 && *kind == "stair") {
                        self.stair_supports.insert(rec.id, part);
                    }
                    if let Some(t) = e.int("m_stairsRailingAttrId").filter(|t| *t > 0) {
                        self.rails.insert(rec.id, t);
                    }
                    let gone = !e.own(false);
                    match e.int("m_designOptionId").filter(|o| *o > 0) {
                        Some(o) => self.options.insert(rec.id, o),
                        None => self.options.remove(&rec.id),
                    };
                    self.found_others.insert(rec.id, if gone { None } else { Some(RvtOther { phase_id: e.int("m_createdPhaseId").unwrap_or(-1), gone_id: e.int("m_demolishedPhaseId").unwrap_or(-1), id: rec.id, kind, name, level_id: e.int("m_assocLevelId").or_else(|| e.int("m_levelId")).unwrap_or(-1) }) });
                }
                return;
            }
            if c.shape_symbols.contains(&k) {
                self.shape_symbols.push(rec.id);
                return;
            }
            if let Some((_, category)) = c.sys.iter().find(|(n, _)| *n == k && *n != 0) {
                self.sys_symbols.insert(rec.id, *category);
                let (objs, _) = layout.graph(rec);
                if let Some(e) = objs.first().filter(|e| e.int("m_id") == Some(rec.id)) {
                    let name = e.link("m_symbolInfo").and_then(|i| objs.get(i)).and_then(|s| s.text("m_name")).unwrap_or("").to_string();
                    self.sys_types.insert(rec.id, RvtSysType { material_id: e.int("m_renderStyleId").unwrap_or(-1), family_id: e.int("m_familyId").unwrap_or(-1), master_id: e.int("m_masterId").unwrap_or(-1), name, thickness: e.num("m_thickness").unwrap_or(0.0) });
                }
                return;
            }
        }
        if k == 0 || rec.header || ![c.family, c.symbol, c.instance, c.floor, c.ceiling, c.roof, c.room, c.gstyle].contains(&k) {
            return;
        }
        if k == c.gstyle {
            if let Some(e) = layout.own_fields(rec).filter(|e| e.int("m_id") == Some(rec.id) && e.int("m_famId").unwrap_or(-1) == -1) {
                self.styles.insert(rec.id, e.int("m_categoryId").unwrap_or(-1));
                let (objs, _) = layout.graph(rec);
                let material = objs.first().and_then(|e| e.link("m_pGStyle")).and_then(|i| objs.get(i)).and_then(|s| s.int("m_materialElemId")).unwrap_or(-1);
                if material > 0 {
                    self.style_mats.insert(rec.id, material);
                }
            }
            return;
        }
        if k == c.family {
            // name and category are among the family's own fields
            let Some(e) = layout.own_fields(rec).or_else(|| layout.graph(rec).0.into_iter().next()) else { return };
            if e.int("m_id") == Some(rec.id) {
                self.families.insert(rec.id, RvtFamily { name: e.text("m_name").unwrap_or("").to_string(), category: e.int("m_categoryId").unwrap_or(-1) });
            }
            return;
        }
        let (objs, _whole) = layout.graph(rec);
        let Some(e) = objs.first() else { return };
        if e.int("m_id") != Some(rec.id) {
            return;
        }
        if k == c.symbol {
            let (Some(b), Some(family_id)) = (e.nums("m_outline", 6), e.int("m_familyId")) else { return };
            if !sane(b, 1.0e5) || b[3] < b[0] || b[4] < b[1] || b[5] < b[2] {
                return;
            }
            let name = e.link("m_symbolInfo").and_then(|i| objs.get(i)).and_then(|s| s.text("m_name")).unwrap_or("").to_string();
            // the hole a door or window cuts in its wall: an upright rectangle
            let mut cut: Option<[f64; 4]> = None;
            for (_, t) in e.links.iter().filter(|(k, _)| k == "m_pCutLoops") {
                let Some(l) = objs.get(*t) else { continue };
                let mut ends: Vec<[f64; 3]> = vec![];
                for (_, ci) in l.links.iter().filter(|(k, _)| k == "m_curves") {
                    let Some(curve) = objs.get(*ci).filter(|x| x.class == c.line) else { continue };
                    let (Some(t), Some(o), Some(d)) = (curve.nums("m_endParams", 2), curve.nums("m_origin", 3), curve.nums("m_dirVec", 3)) else { continue };
                    for t in [t[0], t[1]] {
                        ends.push([o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t]);
                    }
                }
                if ends.len() >= 6 && ends.iter().all(|p| sane(p, 1.0e4)) {
                    let low = |i: usize| ends.iter().map(|p| p[i]).fold(f64::MAX, f64::min);
                    let high = |i: usize| ends.iter().map(|p| p[i]).fold(f64::MIN, f64::max);
                    let found = [low(0), high(0), low(2), high(2)];
                    if found[1] - found[0] > 0.2 && found[3] - found[2] > 0.2 && cut.map(|c| (c[1] - c[0]) * (c[3] - c[2]) < (found[1] - found[0]) * (found[3] - found[2])).unwrap_or(true) {
                        cut = Some(found);
                    }
                }
            }
            self.symbols.insert(rec.id, RvtSymbol { values: family_values(e, &objs, "m_pParams"), texts: texts(e, &objs), family_id, name, lo: [b[0], b[1], b[2]], hi: [b[3], b[4], b[5]], cut, master_id: e.int("m_masterId").unwrap_or(-1) });
            return;
        }
        // from here on: things that stand in the model itself, built and not taken down
        let gone = !e.own(false);
        match e.int("m_designOptionId").filter(|o| *o > 0) {
            Some(o) => self.options.insert(rec.id, o),
            None => self.options.remove(&rec.id),
        };
        if k == c.instance {
            if gone || e.int("m_ownerDBViewId").unwrap_or(-1) > 0 {
                self.found_instances.insert(rec.id, None);
                return;
            }
            let info = e.link("m_pInstanceInfo").and_then(|i| objs.get(i));
            let placed = info.and_then(|i| Some((i.part_nums("m_Trf", "m_or", 3)?, i.part_nums("m_Trf", "m_3x3", 9)?)));
            let (origin, x, y, z) = match placed {
                // the nine numbers hold the directions of x, y and z side by side (first of each, then second, then third)
                Some((o, b)) if sane(o, 1.0e6) && sane(b, 10.0) => (xyz(o), [b[0], b[3], b[6]], [b[1], b[4], b[7]], [b[2], b[5], b[8]]),
                _ => {
                    let (Some(o), Some(x)) = (e.nums("m_instOrigin", 3).filter(|v| sane(v, 1.0e6)), e.nums("m_RefDir", 3).filter(|v| sane(v, 10.0))) else { return };
                    (xyz(o), xyz(x), [-x[1], x[0], 0.0], [0.0, 0.0, 1.0])
                }
            };
            let symbol_id = info.and_then(|i| i.int("m_symbolId")).filter(|s| *s > 0).or_else(|| e.int("m_masterSymbolId")).unwrap_or(-1);
            if symbol_id <= 0 {
                return;
            }
            // the mark a person gave it ("HRU202"), when it has one
            let mark = objs
                .iter()
                .filter_map(|o| match o.get("m_paramSet") {
                    Some(Val::Rows(rows)) => rows.iter().find_map(|row| {
                        let id = row.iter().find(|(k, _)| k == "m_paramId").and_then(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None });
                        let text = row.iter().find(|(k, _)| k == "m_value").and_then(|(_, v)| if let Val::Text(t) = v { Some(t.clone()) } else { None });
                        if id == Some(-1001203) { text } else { None }
                    }),
                    _ => None,
                })
                .next()
                .unwrap_or_default();
            // a door keeps the mark a person sees ("S15", "506OPN") with its own door details
            let mark = e.link("m_oFamInstSpec").and_then(|i| objs.get(i)).and_then(|o| o.text("m_doorNumber")).filter(|t| !t.is_empty()).map(|t| t.to_string()).unwrap_or(mark);
            self.found_instances.insert(rec.id, Some(RvtInst { values: family_values(e, &objs, "m_pInstParams"), texts: texts(e, &objs), symbol_id, level_id: e.int("m_assocLevelId").unwrap_or(-1), host_id: e.int("m_hostId").unwrap_or(-1), origin, x, y, z, mark, rooms_swapped: e.flag("m_flippedFromToRoom"), phase_id: e.int("m_createdPhaseId").unwrap_or(-1), gone_id: e.int("m_demolishedPhaseId").unwrap_or(-1) }));
        } else if k == c.room {
            let Some(at) = e.nums("m_point", 2).filter(|v| sane(v, 1.0e6)) else { return };
            // an area of an area plan and a space (the heating and cooling twin of a room) are
            // written as the same kind of record: an area names the area scheme it belongs
            // to, a space its scheme of zones, where a room names neither
            let scheme_id = e.int("m_areaSchemeId").filter(|s| *s > 0).unwrap_or(-1);
            let not_a_room = scheme_id > 0 || e.int("m_zoneSchemeId").unwrap_or(-1) > 0;
            if not_a_room && gone {
                self.found_rooms.insert(rec.id, None);
                self.found_areas.remove(&rec.id);
                return;
            }
            if gone {
                self.found_rooms.insert(rec.id, None);
                return;
            }
            // an unplaced room keeps its name but has no place: the place is then far out
            let mut room = RvtRoom { use_id: if scheme_id > 0 { e.int("m_areaSpaceElemId").unwrap_or(-1) } else { -1 }, height: e.num("m_height").unwrap_or(0.0), upper_level_id: e.int("m_upperLevelId").unwrap_or(-1), upper_offset: e.num("m_upperOffset").unwrap_or(0.0), lower_offset: e.num("m_lowerOffset").unwrap_or(0.0), texts: texts(e, &objs), id: rec.id, level_id: e.int("m_levelId").or_else(|| e.int("m_assocLevelId")).unwrap_or(-1), at: [at[0], at[1]], phase_id: e.int("m_phaseId").unwrap_or(-1), scheme_id, ..Default::default() };
            for o in &objs {
                if let Some(Val::Rows(rows)) = o.get("m_paramSet") {
                    for row in rows {
                        let id = row.iter().find(|(k, _)| k == "m_paramId").and_then(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None });
                        let text = row.iter().find(|(k, _)| k == "m_value").and_then(|(_, v)| if let Val::Text(t) = v { Some(t.clone()) } else { None });
                        match (id, text) {
                            (Some(-1006900), Some(t)) => room.name = t,
                            (Some(-1006901), Some(t)) => room.number = t,
                            _ => {}
                        }
                    }
                }
            }
            if not_a_room {
                self.found_rooms.insert(rec.id, None);
                self.found_areas.insert(rec.id, room);
                return;
            }
            let has_place = e.link("m_pPlacement").is_some();
            self.found_rooms.insert(rec.id, if has_place { Some(room) } else { None });
        } else {
            if gone {
                self.found_slabs.insert(rec.id, None);
                return;
            }
            let mut loops = outlines(&objs, c);
            if loops.is_empty() {
                return;
            }
            loops.sort_by(|a, b| plan_area(b).partial_cmp(&plan_area(a)).unwrap_or(std::cmp::Ordering::Equal));
            let kind = if k == c.floor { "floor" } else if k == c.ceiling { "ceiling" } else { "roof" };
            let thickness = match (e.num("m_top"), e.num("m_bottom")) {
                (Some(t), Some(b)) if t > b && t - b < 20.0 => t - b,
                _ => 0.0,
            };
            self.found_slabs.insert(rec.id, Some(RvtSlab { phase_id: e.int("m_createdPhaseId").unwrap_or(-1), gone_id: e.int("m_demolishedPhaseId").unwrap_or(-1), kind: kind.to_string(), id: rec.id, level_id: e.int("m_assocLevelId").unwrap_or(-1), loops, thickness, top: e.num("m_top").filter(|t| thickness > 0.0 && t.abs() < 1.0e5), type_id: ["m_floorAttributesId", "m_ceilingAttributesId", "m_roofAttributesId"].iter().find_map(|n| e.int(n)).unwrap_or(-1), texts: texts(e, &objs) }));
        }
    }

    /// Ends the reading and leaves out what belongs to design options other than the main
    /// ones (alternatives that are not part of the building). Gives how many were left out.
    pub fn finish_with(&mut self, main_options: &[i64], side_walls: &BTreeSet<i64>) -> usize {
        let side: Vec<i64> = self.options.iter().filter(|(_, o)| !main_options.contains(o)).map(|(id, _)| *id).collect();
        let mut out = 0;
        // (what sits in a wall or other thing of such an alternative goes with it: the panels
        // and mullions of a curtain wall carry no alternative of their own)
        let hosts: BTreeSet<i64> = side.iter().chain(side_walls).copied().collect();
        for found in self.found_instances.values_mut() {
            if found.as_ref().is_some_and(|i| hosts.contains(&i.host_id)) {
                *found = None;
                out += 1;
            }
        }
        for id in side {
            let mut hit = false;
            for found in [self.found_instances.get_mut(&id).map(|x| x.take().is_some()), self.found_slabs.get_mut(&id).map(|x| x.take().is_some()), self.found_others.get_mut(&id).map(|x| x.take().is_some()), self.found_rooms.get_mut(&id).map(|x| x.take().is_some())] {
                hit |= found == Some(true);
            }
            hit |= self.found_areas.remove(&id).is_some();
            if hit {
                out += 1;
            }
        }
        // (a copy in a row of copies belongs to the alternative its row belongs to)
        let before = self.found_groups.len();
        let rows = &self.row_options;
        self.found_groups.retain(|_, g| [Some(g.option_id).filter(|o| *o > 0), rows.get(&g.row_id).cloned()].into_iter().flatten().all(|o| main_options.contains(&o)));
        out += before - self.found_groups.len();
        self.finish();
        out
    }

    pub fn finish(&mut self) {
        self.areas = std::mem::take(&mut self.found_areas).into_values().collect();
        self.groups = std::mem::take(&mut self.found_groups).into_values().collect();
        for (id, i) in std::mem::take(&mut self.found_instances) {
            if let Some(i) = i {
                self.instances.push(i);
                self.instance_ids.push(id);
            }
        }
        self.slabs = std::mem::take(&mut self.found_slabs).into_values().flatten().collect();
        self.others = std::mem::take(&mut self.found_others).into_values().flatten().collect();
        self.shape_symbols.sort();
        self.shape_symbols.dedup();
        self.rooms = std::mem::take(&mut self.found_rooms).into_values().flatten().collect();
    }

    /// The type that holds the name and values of a placed family's type: itself, or the one
    /// it is a varied twin of.
    pub fn master_of(&self, symbol_id: i64) -> Option<&RvtSymbol> {
        let s = self.symbols.get(&symbol_id)?;
        if s.name.is_empty() && s.master_id > 0 {
            if let Some(m) = self.symbols.get(&s.master_id) {
                return Some(m);
            }
        }
        Some(s)
    }

    /// The family and name of a type of curtain wall panel or mullion.
    pub fn sys_name(&self, symbol_id: i64) -> Option<(String, String, f64)> {
        let t = self.sys_types.get(&symbol_id)?;
        let m = if t.name.is_empty() { self.sys_types.get(&t.master_id).unwrap_or(t) } else { t };
        Some((self.families.get(&m.family_id).map(|f| f.name.clone()).unwrap_or_default(), m.name.clone(), m.thickness))
    }

    /// The material of a curtain panel's or mullion's type (-1 when it names none).
    pub fn sys_material(&self, symbol_id: i64) -> i64 {
        let Some(t) = self.sys_types.get(&symbol_id) else { return -1 };
        if t.material_id > 0 { t.material_id } else { self.sys_types.get(&t.master_id).map(|m| m.material_id).unwrap_or(-1) }
    }

    /// The category number of a placed family's type (-1 unknown).
    pub fn category_of(&self, symbol_id: i64) -> i64 {
        if let Some(category) = self.sys_symbols.get(&symbol_id) {
            return *category;
        }
        self.symbols.get(&symbol_id).and_then(|s| self.families.get(&s.family_id)).map(|f| f.category).unwrap_or(-1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn sample_floors_rooms_doors_and_windows_are_read() {
        let arch = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\Snowdon Towers Sample Architectural.rvt");
        if !arch.exists() {
            return;
        }
        let mut p = Parts::new();
        crate::rvt::read_with(arch, &mut |l, r| p.take(l, r)).unwrap();
        p.finish();
        let count = |k: &str| p.slabs.iter().filter(|s| s.kind == k).count();
        let of = |cat: i64| p.instances.iter().filter(|i| p.category_of(i.symbol_id) == cat).count();
        if std::env::var("BIMCRAFT_SHOW").is_ok() {
            println!("families {} symbols {} instances {} floors {} ceilings {} roofs {} rooms {}", p.families.len(), p.symbols.len(), p.instances.len(), count("floor"), count("ceiling"), count("roof"), p.rooms.len());
            println!("doors {} windows {} furniture {} unknown category {}", of(-2000023), of(-2000014), of(-2000080), of(-1));
            let mut cats: BTreeMap<i64, usize> = BTreeMap::new();
            for i in &p.instances {
                *cats.entry(p.category_of(i.symbol_id)).or_default() += 1;
            }
            println!("by category {:?}", cats);
            for r in p.rooms.iter().take(4) {
                println!("{:?}", r);
            }
            for i in p.instances.iter().filter(|i| p.category_of(i.symbol_id) == -2000023).take(3) {
                println!("{:?} {:?}", i, p.symbols.get(&i.symbol_id));
            }
            let mut leaning: BTreeMap<String, (usize, [f64; 3])> = BTreeMap::new();
            for i in p.instances.iter().filter(|i| i.z[2].abs() < 0.99) {
                let name = p.symbols.get(&i.symbol_id).and_then(|s| p.families.get(&s.family_id)).map(|f| format!("{} ({})", f.name, f.category)).unwrap_or_default();
                let e = leaning.entry(name).or_insert((0, i.z));
                e.0 += 1;
            }
            println!("leaning: {:.2?}", leaning);
            let mut seen = std::collections::BTreeSet::new();
            for i in p.instances.iter().filter(|i| p.category_of(i.symbol_id) == -2000014) {
                let s = p.symbols.get(&i.symbol_id).unwrap();
                if seen.insert(i.symbol_id) && seen.len() <= 14 {
                    println!("window sym {} fam {:?} x {:.2?} y {:.2?} z {:.2?} at {:.1?} box {:.2?}..{:.2?} cut {:.2?}", i.symbol_id, p.families.get(&s.family_id).map(|f| f.name.clone()), i.x, i.y, i.z, i.origin, s.lo, s.hi, s.cut);
                }
            }
            for s in p.slabs.iter().take(3) {
                println!("{} level {} loops {} first {} pts area {:.1} z {:.2} thick {:.3}", s.kind, s.level_id, s.loops.len(), s.loops[0].len(), plan_area(&s.loops[0]), s.loops[0][0][2], s.thickness);
            }
        }
        assert!(count("floor") > 20 && count("ceiling") > 5 && p.rooms.len() > 20, "{} floors, {} ceilings, {} rooms", count("floor"), count("ceiling"), p.rooms.len());
        assert!(of(-2000023) > 20 && of(-2000014) > 20, "{} doors, {} windows", of(-2000023), of(-2000014));
        assert!(p.rooms.iter().any(|r| r.name == "Live/Work Unit"));
        // a 36 x 84 inch door cuts a hole a little larger than itself
        let door = p.symbols.values().find(|s| s.name == "36\" x 84\"" && s.cut.is_some()).unwrap();
        let cut = door.cut.unwrap();
        assert!((cut[1] - cut[0] - 3.3333).abs() < 0.01 && (cut[3] - cut[2] - 7.3333).abs() < 0.01, "{:?}", cut);
    }
}
