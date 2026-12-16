//! Everything around the drawing area: quick bar, ribbon, options bar, properties, project browser, dialogs.
use crate::app::*;
use crate::canvas::chainable;
use crate::catalog::{Btn, KEYS, TABS};
use crate::geom::*;
use crate::model::*;
use crate::units::*;
use eframe::egui::{self, Color32, RichText, Stroke};

// Colours of the original's light theme (see MECHANICS.md).
pub const C1: Color32 = Color32::from_rgb(0xEF, 0xEF, 0xEF);
pub const C2: Color32 = Color32::from_rgb(0xE1, 0xE1, 0xE1);
pub const C3: Color32 = Color32::from_rgb(0xBB, 0xBB, 0xBB);
pub const C4: Color32 = Color32::from_rgb(0xA6, 0xA6, 0xA6);
pub const WIDGET: Color32 = Color32::from_rgb(0xFE, 0xFE, 0xFE);
pub const SELECTED: Color32 = Color32::from_rgb(0xCA, 0xE2, 0xF7);
pub const HOVER: Color32 = Color32::from_rgb(0xD1, 0xEB, 0xFA);
pub const HOVER2: Color32 = Color32::from_rgb(0xC6, 0xE8, 0xF7);
pub const FOCUS: Color32 = Color32::from_rgb(0x01, 0x60, 0xBF);
pub const HALO: Color32 = Color32::from_rgb(0x41, 0x95, 0xDB);
pub const SEARCH_BG: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF2);
const GREY_TEXT: Color32 = Color32::from_rgb(105, 105, 105);
/// Greens of the original's "Modify | ..." tab and its ribbon, judged from a picture of its window.
const CTX_TAB: Color32 = Color32::from_rgb(156, 204, 101);
const CTX_RIBBON: Color32 = Color32::from_rgb(232, 242, 220);

pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut v = egui::Visuals::light();
    v.panel_fill = C1;
    v.window_fill = C1;
    v.extreme_bg_color = WIDGET;
    v.faint_bg_color = SEARCH_BG;
    v.window_stroke = Stroke::new(1.0, C4);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, C3);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Color32::BLACK);
    v.widgets.inactive.bg_fill = WIDGET;
    v.widgets.inactive.weak_bg_fill = WIDGET;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, C3);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, Color32::BLACK);
    v.widgets.hovered.bg_fill = HOVER;
    v.widgets.hovered.weak_bg_fill = HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, HALO);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::BLACK);
    v.widgets.active.bg_fill = HOVER2;
    v.widgets.active.weak_bg_fill = HOVER2;
    v.widgets.active.bg_stroke = Stroke::new(1.0, FOCUS);
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::BLACK);
    v.widgets.open.bg_fill = SELECTED;
    v.widgets.open.weak_bg_fill = SELECTED;
    v.widgets.open.fg_stroke = Stroke::new(1.0, Color32::BLACK);
    v.selection.bg_fill = SELECTED;
    v.selection.stroke = Stroke::new(1.0, Color32::BLACK);
    let round = egui::Rounding::same(2.0);
    v.widgets.noninteractive.rounding = round;
    v.widgets.inactive.rounding = round;
    v.widgets.hovered.rounding = round;
    v.widgets.active.rounding = round;
    v.widgets.open.rounding = round;
    v.window_rounding = egui::Rounding::same(3.0);
    v.menu_rounding = egui::Rounding::same(2.0);
    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.button_padding = egui::vec2(6.0, 2.0);
    for (ts, size) in [(egui::TextStyle::Body, 12.5), (egui::TextStyle::Button, 12.5), (egui::TextStyle::Small, 10.5), (egui::TextStyle::Heading, 16.0), (egui::TextStyle::Monospace, 12.0)] {
        let family = if ts == egui::TextStyle::Monospace { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional };
        style.text_styles.insert(ts, egui::FontId::new(size, family));
    }
    ctx.set_style(style);
}

fn bar(fill: Color32) -> egui::Frame {
    egui::Frame::none().fill(fill).inner_margin(egui::Margin::symmetric(6.0, 1.0)).stroke(Stroke::new(1.0, C3))
}

pub fn len_edit(ui: &mut egui::Ui, v: &mut f64, u: UnitSys) -> egui::Response {
    let speed = if u == UnitSys::Metric { mm(10.0) } else { 1.0 / 12.0 };
    ui.add(egui::DragValue::new(v).speed(speed).custom_formatter(move |x, _| fmt_len(x, u)).custom_parser(move |s| parse_len(s, u)))
}
fn sect(ui: &mut egui::Ui, name: &str) {
    // a grey band across the panel, like a group heading
    let top = ui.cursor().top();
    let clip = ui.clip_rect();
    ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(clip.left(), top - 1.0), egui::pos2(clip.right(), top + 18.0)), 0.0, C2);
    ui.label(RichText::new(name).strong().color(Color32::from_rgb(30, 30, 30)));
    ui.label("");
    ui.end_row();
}
fn ro(ui: &mut egui::Ui, label: &str, val: String) {
    ui.label(label);
    ui.label(RichText::new(val).color(GREY_TEXT));
    ui.end_row();
}
fn len_row(ui: &mut egui::Ui, label: &str, v: &mut f64, u: UnitSys) {
    ui.label(label);
    len_edit(ui, v, u);
    ui.end_row();
}
fn text_row(ui: &mut egui::Ui, label: &str, s: &mut String) {
    ui.label(label);
    ui.add(egui::TextEdit::singleline(s).desired_width(130.0));
    ui.end_row();
}
fn check_row(ui: &mut egui::Ui, label: &str, b: &mut bool) {
    ui.label(label);
    ui.checkbox(b, "");
    ui.end_row();
}
fn deg_row(ui: &mut egui::Ui, label: &str, rad: &mut f64) {
    ui.label(label);
    let mut d = rad.to_degrees();
    if ui.add(egui::DragValue::new(&mut d).speed(1.0).suffix("°")).changed() {
        *rad = d.to_radians();
    }
    ui.end_row();
}
fn level_row(ui: &mut egui::Ui, label: &str, doc: &Doc, id: &mut Id) {
    ui.label(label);
    egui::ComboBox::from_id_salt(("lvl", label)).width(120.0).selected_text(doc.level_name(*id)).show_ui(ui, |ui| {
        for l in &doc.levels {
            ui.selectable_value(id, l.id, &l.name);
        }
    });
    ui.end_row();
}
/// A choice among the project's phases of work (nothing is shown in a project without phases).
fn phase_row(ui: &mut egui::Ui, label: &str, phases: &[String], n: &mut u8, none: &str) {
    if phases.is_empty() {
        return;
    }
    ui.label(label);
    let name = if *n == 0 { none.to_string() } else { phases.get(*n as usize - 1).cloned().unwrap_or_default() };
    egui::ComboBox::from_id_salt(("phase", label)).width(120.0).selected_text(name).show_ui(ui, |ui| {
        ui.selectable_value(n, 0, none);
        for (i, p) in phases.iter().enumerate().take(255) {
            ui.selectable_value(n, (i + 1) as u8, p);
        }
    });
    ui.end_row();
}
fn top_row(ui: &mut egui::Ui, label: &str, doc: &Doc, top: &mut Option<Id>, base: Id) {
    ui.label(label);
    let text = top.map(|t| format!("Up to level: {}", doc.level_name(t))).unwrap_or_else(|| "Unconnected".into());
    egui::ComboBox::from_id_salt(("top", label)).width(120.0).selected_text(text).show_ui(ui, |ui| {
        ui.selectable_value(top, None, "Unconnected");
        let be = doc.elev(base);
        for l in doc.levels.iter().filter(|l| l.elev > be + 1e-6) {
            ui.selectable_value(top, Some(l.id), format!("Up to level: {}", l.name));
        }
    });
    ui.end_row();
}

fn apply_diff(doc: &mut Doc, ids: &[Id], a: &Element, b: &Element) {
    let new_top = doc.level_above(b.level).map(|l| l.id);
    for id in ids {
        if a.ty != b.ty {
            doc.set_type(*id, &b.ty);
        }
        let Some(x) = doc.get_mut(*id) else { continue };
        macro_rules! f {
            ($($n:ident),*) => { $( if a.$n != b.$n { x.$n = b.$n.clone(); } )* };
        }
        f!(level, w, h, d, off, slope, rot, top, flip, flip2, text, mark, comments, pinned, structural, room_bounding, demolished, phase, gone);
        for (n, t) in &b.props {
            if a.props.get(n) != Some(t) {
                x.set_prop(n, t);
            }
        }
        if a.level != b.level && x.top.is_some() && a.top == b.top {
            x.top = new_top;
        }
    }
}

/// The rows the Properties panel shows for one kind of element.
fn elem_rows(ui: &mut egui::Ui, doc: &Doc, e: &mut Element, u: UnitSys) {
    use Kind::*;
    let k = e.kind;
    let (z0, z1) = doc.z_range(e);
    match k {
        Wall | CurtainWall => {
            sect(ui, "Constraints");
            ro(ui, "Location Line", "Wall Centerline".into());
            level_row(ui, "Base Constraint", doc, &mut e.level);
            len_row(ui, "Base Offset", &mut e.off, u);
            top_row(ui, "Top Constraint", doc, &mut e.top, e.level);
            if e.top.is_some() {
                len_row(ui, "Top Offset", &mut e.d, u);
            } else {
                len_row(ui, "Unconnected Height", &mut e.h, u);
            }
            check_row(ui, "Room Bounding", &mut e.room_bounding);
            sect(ui, "Structural");
            check_row(ui, "Structural", &mut e.structural);
            sect(ui, "Dimensions");
            ro(ui, "Length", fmt_len(doc.length(e), u));
            ro(ui, "Height", fmt_len(z1 - z0, u));
            ro(ui, "Width", fmt_len(e.w, u));
            ro(ui, "Area", doc.area_text(doc.area(e)));
            ro(ui, "Volume", fmt_vol(doc.volume(e), u));
        }
        Door | Window => {
            sect(ui, "Constraints");
            let host = e.host.and_then(|h| doc.get(h));
            ro(ui, "Level", host.map(|h| doc.level_name(h.level)).unwrap_or_default());
            if k == Window {
                len_row(ui, "Sill Height", &mut e.d, u);
            } else {
                len_row(ui, "Sill Height", &mut e.off, u);
            }
            sect(ui, "Dimensions");
            // (the size its family states; the hole in the wall keeps its allowance for the frame)
            let (mut w, mut h) = (e.w - e.frame[0], e.h - e.frame[1]);
            let was = (w, h);
            len_row(ui, "Width", &mut w, u);
            len_row(ui, "Height", &mut h, u);
            if w != was.0 {
                e.w = w + e.frame[0];
            }
            if h != was.1 {
                e.h = h + e.frame[1];
            }
            ro(ui, "Head Height", fmt_len(z1 - host.map(|h| doc.elev(h.level)).unwrap_or(0.0), u));
            sect(ui, "Other");
            check_row(ui, "Flip Facing", &mut e.flip2);
            if k == Door {
                check_row(ui, "Flip Hand", &mut e.flip);
            }
            ro(ui, "Host", host.map(|h| h.ty.clone()).unwrap_or_default());
        }
        Floor | Roof | Ceiling | Topo | Shaft => {
            sect(ui, "Constraints");
            level_row(ui, if k == Roof { "Base Level" } else { "Level" }, doc, &mut e.level);
            len_row(ui, "Height Offset From Level", &mut e.off, u);
            check_row(ui, "Room Bounding", &mut e.room_bounding);
            if k == Floor {
                sect(ui, "Structural");
                check_row(ui, "Structural", &mut e.structural);
            }
            sect(ui, "Dimensions");
            if k == Roof {
                deg_row(ui, "Slope", &mut e.slope);
            }
            len_row(ui, if k == Shaft { "Height" } else { "Thickness" }, &mut e.h, u);
            ro(ui, "Perimeter", fmt_len(poly_perimeter(&e.pts), u));
            ro(ui, "Area", doc.area_text(doc.area(e)));
            if k != Shaft {
                ro(ui, "Volume", fmt_vol(doc.volume(e), u));
            }
        }
        Column | StructColumn => {
            sect(ui, "Constraints");
            level_row(ui, "Base Level", doc, &mut e.level);
            len_row(ui, "Base Offset", &mut e.off, u);
            top_row(ui, "Top Level", doc, &mut e.top, e.level);
            sect(ui, "Dimensions");
            len_row(ui, "Width", &mut e.w, u);
            len_row(ui, "Depth", &mut e.d, u);
            deg_row(ui, "Rotation", &mut e.rot);
            ro(ui, "Height", fmt_len(z1 - z0, u));
            ro(ui, "Volume", fmt_vol(doc.volume(e), u));
        }
        Foundation => {
            sect(ui, "Constraints");
            level_row(ui, "Level", doc, &mut e.level);
            len_row(ui, "Height Offset From Level", &mut e.off, u);
            sect(ui, "Dimensions");
            len_row(ui, "Width", &mut e.w, u);
            len_row(ui, "Length", &mut e.d, u);
            len_row(ui, "Thickness", &mut e.h, u);
            deg_row(ui, "Rotation", &mut e.rot);
            ro(ui, "Volume", fmt_vol(doc.volume(e), u));
        }
        Beam | Brace | WallFooting | Duct | Pipe | CableTray | Conduit => {
            sect(ui, "Constraints");
            level_row(ui, "Reference Level", doc, &mut e.level);
            len_row(ui, if matches!(k, Duct | Pipe | CableTray | Conduit) { "Middle Elevation" } else { "Offset From Level" }, &mut e.off, u);
            if k == Brace {
                top_row(ui, "Top Level", doc, &mut e.top, e.level);
            }
            sect(ui, "Dimensions");
            if matches!(k, Pipe | Conduit) {
                let mut dia = e.w;
                len_row(ui, "Diameter", &mut dia, u);
                e.w = dia;
                e.h = dia;
            } else {
                len_row(ui, "Width", &mut e.w, u);
                len_row(ui, "Height", &mut e.h, u);
            }
            ro(ui, "Length", fmt_len(doc.length(e), u));
            ro(ui, "Volume", fmt_vol(doc.volume(e), u));
        }
        Stair => {
            let c = doc.stair_calc(e);
            sect(ui, "Constraints");
            level_row(ui, "Base Level", doc, &mut e.level);
            len_row(ui, "Base Offset", &mut e.off, u);
            top_row(ui, "Top Level", doc, &mut e.top, e.level);
            sect(ui, "Dimensions");
            len_row(ui, "Actual Run Width", &mut e.w, u);
            len_row(ui, "Maximum Riser Height", &mut e.h, u);
            len_row(ui, "Actual Tread Depth", &mut e.d, u);
            ro(ui, "Desired Number of Risers", format!("{}", c.n));
            ro(ui, "Actual Riser Height", fmt_len(c.riser, u));
            ro(ui, "Run Length", fmt_len(c.run, u));
            ro(ui, "Stair Height", fmt_len(c.height, u));
        }
        Ramp => {
            sect(ui, "Constraints");
            level_row(ui, "Base Level", doc, &mut e.level);
            len_row(ui, "Base Offset", &mut e.off, u);
            top_row(ui, "Top Level", doc, &mut e.top, e.level);
            sect(ui, "Dimensions");
            len_row(ui, "Width", &mut e.w, u);
            len_row(ui, "Thickness", &mut e.h, u);
            let len = doc.length(e);
            ro(ui, "Length", fmt_len(len, u));
            ro(ui, "Slope", if z1 - z0 > 1e-6 { format!("1 : {:.2}", len / (z1 - z0)) } else { "-".into() });
            ro(ui, "Maximum Slope (1/x)", "12".into());
            ro(ui, "Maximum Incline Length", fmt_len(ramp_max_len(u), u));
        }
        Railing => {
            sect(ui, "Constraints");
            level_row(ui, "Base Level", doc, &mut e.level);
            len_row(ui, "Base Offset", &mut e.off, u);
            sect(ui, "Dimensions");
            len_row(ui, "Height", &mut e.h, u);
            ro(ui, "Length", fmt_len(doc.length(e), u));
        }
        Room => {
            sect(ui, "Constraints");
            level_row(ui, "Level", doc, &mut e.level);
            sect(ui, "Dimensions");
            let size = doc.room_size(e);
            ro(ui, "Area", size.map(|s| doc.area_text(s.0)).unwrap_or_else(|| "Not Enclosed".into()));
            ro(ui, "Perimeter", size.map(|s| fmt_len(s.1, u)).unwrap_or_else(|| "-".into()));
            ro(ui, "Volume", fmt_vol(doc.volume(e), u));
            sect(ui, "Identity Data");
            text_row(ui, "Number", &mut e.mark);
            text_row(ui, "Name", &mut e.text);
        }
        RoomSep | ModelLine | RefPlane | PropertyLine | DetailLine => {
            sect(ui, "Dimensions");
            ro(ui, "Length", fmt_len(doc.length(e), u));
            if k == DetailLine {
                check_row(ui, "Dashed", &mut e.flip);
            }
        }
        SectionMark => {
            sect(ui, "Extents");
            len_row(ui, "Far Clip Offset", &mut e.d, u);
            check_row(ui, "Flip Direction", &mut e.flip);
        }
        Text | ModelText => {
            sect(ui, "Text");
            ui.label("Text");
            ui.add(egui::TextEdit::multiline(&mut e.text).desired_rows(2).desired_width(130.0));
            ui.end_row();
            len_row(ui, if k == Text { "Text Size (on paper)" } else { "Text Height" }, &mut e.h, u);
            deg_row(ui, "Rotation", &mut e.rot);
        }
        Dim | AngDim => {
            sect(ui, "Dimension");
            if k == Dim {
                ro(ui, "Value", fmt_len(doc.dim_value(e), u));
                check_row(ui, "Horizontal / Vertical", &mut e.flip);
            }
            len_row(ui, "Text Size (on paper)", &mut e.h, u);
        }
        SpotElev => {
            sect(ui, "Spot Elevation");
            len_row(ui, "Offset From Level", &mut e.off, u);
            len_row(ui, "Text Size (on paper)", &mut e.h, u);
        }
        Tag => {
            sect(ui, "Tag");
            ro(ui, "Shows", doc.tag_text(e).replace('\n', " / "));
            len_row(ui, "Text Size (on paper)", &mut e.h, u);
        }
        Region | Mask | Cloud => {
            sect(ui, "Dimensions");
            ro(ui, "Area", doc.area_text(poly_area(&e.pts).abs()));
        }
        _ => {
            sect(ui, "Constraints");
            level_row(ui, "Level", doc, &mut e.level);
            len_row(ui, "Offset From Level", &mut e.off, u);
            sect(ui, "Dimensions");
            len_row(ui, "Width", &mut e.w, u);
            len_row(ui, "Depth", &mut e.d, u);
            len_row(ui, "Height", &mut e.h, u);
            deg_row(ui, "Rotation", &mut e.rot);
        }
    }
    if k != Room {
        sect(ui, "Identity Data");
        if !k.is_anno() {
            text_row(ui, "Mark", &mut e.mark);
        }
        text_row(ui, "Comments", &mut e.comments);
    }
    if !k.is_anno() {
        sect(ui, "Phasing");
        phase_row(ui, "Phase Created", &doc.phases, &mut e.phase, "None");
        phase_row(ui, "Phase Demolished", &doc.phases, &mut e.gone, "None");
        check_row(ui, "Demolished", &mut e.demolished);
    }
    // values of its own that the tools gave it, and the project's extra values for its category
    const QUIET: &[&str] = &["Cut by", "Joined", "Not Joined", "In Parts", "Link", "Picture", "Profile Points", "Copied From"];
    let mut own: Vec<(String, bool, Vec<String>)> = doc.table("Project Parameters").into_iter().filter(|r| r.len() > 2 && !r[0].trim().is_empty() && !k.is_anno() && (r[2].trim().is_empty() || r[2].eq_ignore_ascii_case(k.label()))).map(|r| (r[0].clone(), r[1].starts_with("Yes"), vec![])).collect();
    for n in e.props.keys().filter(|n| !QUIET.contains(&n.as_str())) {
        if !own.iter().any(|o| o.0 == *n) {
            let list = match n.as_str() {
                "Load Case" => doc.table("Load Cases").into_iter().map(|r| r[0].clone()).collect(),
                "Workset" => doc.table("Worksets").into_iter().map(|r| r[0].clone()).collect(),
                "Mullions" => ["All", "Border only", "None"].map(String::from).to_vec(),
                _ => vec![],
            };
            own.push((n.clone(), false, list));
        }
    }
    if !own.is_empty() {
        sect(ui, "Other Values");
        for (name, tick, list) in own {
            let mut t = e.prop(&name).to_string();
            if tick {
                let mut on = t == "Yes";
                check_row(ui, &name, &mut on);
                t = if on { "Yes".into() } else if t.is_empty() { t } else { "No".into() };
            } else if !list.is_empty() {
                ui.label(&name);
                egui::ComboBox::from_id_salt(("own", &name)).width(120.0).selected_text(t.clone()).show_ui(ui, |ui| {
                    for n in list {
                        ui.selectable_value(&mut t, n.clone(), n);
                    }
                });
                ui.end_row();
            } else {
                text_row(ui, &name, &mut t);
            }
            if t != e.prop(&name) {
                // (an emptied value stays as an empty one until something else is done)
                e.props.insert(name, t);
            }
        }
    }
    // words that came with a file for this element (finishes, materials and the like):
    // shown under the names the file's schedules give those values
    if !e.params.is_empty() {
        let mut names: std::collections::BTreeMap<i64, &str> = crate::orig::FAMILY_VALUES.into_iter().collect();
        let named: Vec<(i64, &str)> = doc
            .views
            .iter()
            .filter(|v| v.sched_kind == Some(k))
            .flat_map(|v| v.sched_cols.iter())
            .filter(|c| !c.head.is_empty())
            .filter_map(|c| c.what.strip_prefix('#').and_then(|n| n.parse::<i64>().ok()).map(|n| (n, c.head.as_str())))
            .collect();
        for (id, name) in named {
            // (sizes and ratings keep their own plain names: a heading like "Type" under a
            // title says too little on its own)
            names.entry(id).or_insert(name);
        }
        let rows: Vec<(&str, &str)> = e.params.iter().filter_map(|(id, text)| names.get(id).map(|n| (*n, text.as_str()))).collect();
        if !rows.is_empty() {
            sect(ui, "From the File");
            for (name, text) in rows {
                ro(ui, name, text.to_string());
            }
        }
    }
    sect(ui, "Other");
    check_row(ui, "Pinned", &mut e.pinned);
    ro(ui, "ID", format!("{}", e.id));
}

/// Labels for the three sizes a type carries, by kind.
fn type_labels(k: Kind) -> (Option<&'static str>, Option<&'static str>, Option<&'static str>) {
    use Kind::*;
    match k {
        Wall => (Some("Width"), None, None),
        CurtainWall => (Some("Mullion Width"), None, Some("Grid Spacing (0 = 4 equal panels)")),
        Door => (Some("Width"), Some("Height"), None),
        Window => (Some("Width"), Some("Height"), Some("Default Sill Height")),
        Floor | Roof | Topo => (None, Some("Thickness"), None),
        Ceiling => (None, Some("Thickness"), Some("Height Offset From Level")),
        Column | StructColumn => (Some("Width"), None, Some("Depth")),
        Foundation => (Some("Width"), Some("Thickness"), Some("Length")),
        Beam | Brace | WallFooting | Duct | CableTray => (Some("Width"), Some("Height"), None),
        Pipe | Conduit => (Some("Diameter"), None, None),
        Stair => (Some("Minimum Run Width"), Some("Maximum Riser Height"), Some("Minimum Tread Depth")),
        Ramp => (Some("Width"), Some("Thickness"), None),
        Railing => (Some("Rail Width"), Some("Height"), Some("Baluster Spacing")),
        Text | Dim | AngDim | Tag | SpotElev => (None, Some("Text Size (on paper)"), None),
        ModelText => (None, Some("Text Height"), Some("Depth")),
        Region => (None, None, None),
        _ => (Some("Width"), Some("Height"), Some("Depth")),
    }
}

/// "1 : 100" in millimetre projects; inches to the foot (1/8" = 1'-0") in feet-and-inch projects,
/// which is how the original's view bar wrote the scale of an imperial project.
pub fn scale_text(s: f64, u: UnitSys) -> String {
    if u == UnitSys::Imperial && s > 0.0 {
        let n64 = 12.0 * 64.0 / s;
        if (n64 - n64.round()).abs() < 1e-6 && n64 >= 1.0 {
            let (mut n, mut d) = (n64.round() as i64, 64i64);
            while n % 2 == 0 && d > 1 {
                n /= 2;
                d /= 2;
            }
            let (whole, rest) = (n / d, n % d);
            let inches = match (whole, rest) {
                (w, 0) => format!("{}", w),
                (0, r) => format!("{}/{}", r, d),
                (w, r) => format!("{} {}/{}", w, r, d),
            };
            return format!("{}\" = 1'-0\"", inches);
        }
    }
    format!("1 : {}", s.round() as i64)
}
const DETAIL: [&str; 3] = ["Coarse", "Medium", "Fine"];
const STYLE: [&str; 4] = ["Wireframe", "Hidden Line", "Shaded", "Consistent Colors"];

const QAT: &[(&str, &str, &str)] = &[
    ("new", "New", "Start a new project in millimetres (Ctrl+N)"),
    ("open", "Open", "Open a project (Ctrl+O)"),
    ("save", "Save", "Save the project (Ctrl+S)"),
    ("", "", ""),
    ("undo", "Undo", "Undo (Ctrl+Z)"),
    ("redo", "Redo", "Redo (Ctrl+Y)"),
    ("", "", ""),
    ("measure", "Measure", "Measure between two points"),
    ("dim_aligned", "Dimension", "Aligned dimension (DI)"),
    ("tag", "Tag", "Tag by category (TG)"),
    ("text", "Text", "Text note (TX)"),
    ("", "", ""),
    ("view3d", "3D", "Open the 3D view"),
    ("section", "Section", "Draw a section line"),
    ("thin_lines", "Thin Lines", "Draw every line one pixel wide (TL)"),
    ("close_inactive", "Close Inactive", "Close every view tab but this one"),
];

fn mi(ui: &mut egui::Ui, run: &mut Option<String>, label: &str, id: &str) {
    if ui.button(label).clicked() {
        *run = Some(id.to_string());
        ui.close_menu();
    }
}

fn arc_pts(c: egui::Pos2, r: f32, a0: f32, a1: f32) -> Vec<egui::Pos2> {
    (0..=16).map(|i| a0 + (a1 - a0) * i as f32 / 16.0).map(|a| egui::pos2(c.x + r * a.cos(), c.y + r * a.sin())).collect()
}

/// Small drawn pictures for the ribbon buttons (original artwork, made of simple shapes).
fn icon(p: &egui::Painter, r: egui::Rect, id: &str, label: &str) {
    let ink = Color32::from_rgb(70, 70, 70);
    let blue = Color32::from_rgb(40, 120, 190);
    let pale = Color32::from_rgb(205, 225, 240);
    let sand = Color32::from_rgb(228, 208, 165);
    let grey = Color32::from_rgb(170, 170, 172);
    let s = Stroke::new(1.3, ink);
    let sb = Stroke::new(1.6, blue);
    let q = |x: f32, y: f32| egui::pos2(r.left() + x * r.width(), r.top() + y * r.height());
    let bx = |a: (f32, f32), b: (f32, f32)| egui::Rect::from_min_max(q(a.0, a.1), q(b.0, b.1));
    let line = |a: (f32, f32), b: (f32, f32), st: Stroke| {
        p.line_segment([q(a.0, a.1), q(b.0, b.1)], st);
    };
    let poly = |pts: &[(f32, f32)], fill: Color32, st: Stroke| {
        p.add(egui::Shape::convex_polygon(pts.iter().map(|t| q(t.0, t.1)).collect(), fill, st));
    };
    let path = |pts: &[(f32, f32)], st: Stroke| {
        p.add(egui::Shape::line(pts.iter().map(|t| q(t.0, t.1)).collect(), st));
    };
    let rad = r.width();
    match id {
        "wall" | "struct_wall" | "found_wall" => {
            p.rect(bx((0.06, 0.2), (0.94, 0.8)), 0.0, if id == "wall" { sand } else { grey }, s);
            line((0.06, 0.5), (0.94, 0.5), s);
            for x in [0.35, 0.65] {
                line((x, 0.2), (x, 0.5), s);
            }
            for x in [0.2, 0.5, 0.8] {
                line((x, 0.5), (x, 0.8), s);
            }
        }
        "door" => {
            p.rect(bx((0.26, 0.06), (0.74, 0.94)), 0.0, sand, s);
            p.circle_filled(q(0.64, 0.52), 1.7, ink);
        }
        "window" => {
            p.rect(bx((0.1, 0.14), (0.9, 0.86)), 0.0, pale, s);
            line((0.5, 0.14), (0.5, 0.86), s);
            line((0.1, 0.5), (0.9, 0.5), s);
        }
        "curtain_wall" => {
            p.rect(bx((0.08, 0.1), (0.92, 0.9)), 0.0, pale, s);
            for t in [0.36, 0.64] {
                line((t, 0.1), (t, 0.9), sb);
                line((0.08, t), (0.92, t), sb);
            }
        }
        "floor" | "struct_floor" | "found_slab" | "toposolid" | "ceiling" | "shaft" => {
            let fill = match id {
                "ceiling" => pale,
                "toposolid" => Color32::from_rgb(160, 195, 130),
                "floor" => sand,
                "shaft" => Color32::WHITE,
                _ => grey,
            };
            poly(&[(0.03, 0.72), (0.3, 0.28), (0.97, 0.28), (0.7, 0.72)], fill, s);
            if id == "ceiling" || id == "shaft" {
                line((0.25, 0.5), (0.83, 0.5), s);
                line((0.37, 0.72), (0.63, 0.28), s);
            }
        }
        "roof" => {
            p.rect(bx((0.2, 0.52), (0.8, 0.92)), 0.0, Color32::WHITE, s);
            poly(&[(0.03, 0.55), (0.5, 0.1), (0.97, 0.55)], Color32::from_rgb(190, 110, 90), s);
        }
        "column" | "struct_column" | "found_isolated" => {
            p.rect(bx((0.37, 0.14), (0.63, 0.86)), 0.0, grey, s);
            p.rect(bx((0.24, 0.06), (0.76, 0.16)), 0.0, grey, s);
            p.rect(bx((0.24, 0.84), (0.76, 0.94)), 0.0, grey, s);
        }
        "stair" => path(&[(0.06, 0.92), (0.06, 0.72), (0.28, 0.72), (0.28, 0.52), (0.5, 0.52), (0.5, 0.32), (0.72, 0.32), (0.72, 0.12), (0.94, 0.12)], Stroke::new(1.8, ink)),
        "ramp" => poly(&[(0.05, 0.85), (0.95, 0.85), (0.95, 0.3)], sand, s),
        "railing" => {
            line((0.06, 0.28), (0.94, 0.28), Stroke::new(2.2, ink));
            for x in [0.1, 0.37, 0.63, 0.9] {
                line((x, 0.28), (x, 0.9), s);
            }
        }
        "room" | "tag_room" | "room_sep" => {
            p.rect(bx((0.1, 0.14), (0.9, 0.86)), 0.0, Color32::WHITE, s);
            if id == "room_sep" {
                line((0.5, 0.14), (0.5, 0.86), sb);
            } else {
                line((0.1, 0.14), (0.9, 0.86), sb);
                line((0.1, 0.86), (0.9, 0.14), sb);
            }
        }
        "level" => {
            line((0.04, 0.6), (0.7, 0.6), sb);
            p.circle_stroke(q(0.82, 0.6), rad * 0.12, s);
            line((0.3, 0.6), (0.3, 0.25), s);
        }
        "grid" => {
            line((0.5, 0.4), (0.5, 0.96), sb);
            p.circle_stroke(q(0.5, 0.22), rad * 0.17, s);
        }
        "dim_aligned" | "dim_linear" | "measure" => {
            line((0.08, 0.5), (0.92, 0.5), s);
            for x in [0.12, 0.88] {
                line((x, 0.25), (x, 0.75), s);
                line((x - 0.07, 0.6), (x + 0.07, 0.4), sb);
            }
        }
        "dim_angular" => {
            line((0.1, 0.85), (0.9, 0.85), s);
            line((0.1, 0.85), (0.7, 0.15), s);
            p.add(egui::Shape::line(arc_pts(q(0.1, 0.85), rad * 0.55, -0.86, 0.0), sb));
        }
        "text" | "model_text" => {
            p.text(r.center(), egui::Align2::CENTER_CENTER, "A", egui::FontId::proportional(r.height() * 0.95), if id == "text" { ink } else { blue });
        }
        "tag" | "tag_all" => {
            poly(&[(0.06, 0.5), (0.32, 0.22), (0.94, 0.22), (0.94, 0.78), (0.32, 0.78)], Color32::WHITE, s);
            p.circle_stroke(q(0.34, 0.5), rad * 0.07, sb);
        }
        "beam" => {
            p.rect(bx((0.04, 0.38), (0.96, 0.62)), 0.0, grey, s);
            line((0.04, 0.44), (0.96, 0.44), s);
            line((0.04, 0.56), (0.96, 0.56), s);
        }
        "brace" => {
            line((0.12, 0.08), (0.12, 0.92), s);
            line((0.88, 0.08), (0.88, 0.92), s);
            line((0.12, 0.9), (0.88, 0.1), Stroke::new(2.4, blue));
        }
        "duct" | "cable_tray" => {
            p.rect(bx((0.04, 0.34), (0.96, 0.66)), 0.0, if id == "duct" { pale } else { Color32::from_rgb(240, 215, 150) }, s);
            if id == "cable_tray" {
                for x in [0.25, 0.5, 0.75] {
                    line((x, 0.34), (x, 0.66), s);
                }
            }
        }
        "pipe" => line((0.05, 0.5), (0.95, 0.5), Stroke::new(4.0, Color32::from_rgb(70, 170, 120))),
        "conduit" => line((0.05, 0.5), (0.95, 0.5), Stroke::new(2.2, Color32::from_rgb(215, 160, 60))),
        "move" => {
            line((0.5, 0.08), (0.5, 0.92), sb);
            line((0.08, 0.5), (0.92, 0.5), sb);
            for (a, b, c) in [((0.5, 0.04), (0.4, 0.2), (0.6, 0.2)), ((0.5, 0.96), (0.4, 0.8), (0.6, 0.8)), ((0.04, 0.5), (0.2, 0.4), (0.2, 0.6)), ((0.96, 0.5), (0.8, 0.4), (0.8, 0.6))] {
                poly(&[a, b, c], blue, Stroke::NONE);
            }
        }
        "copy" | "copy_clip" | "paste" | "paste_same" | "dup_view" | "cut" => {
            p.rect(bx((0.1, 0.1), (0.62, 0.62)), 0.0, Color32::WHITE, s);
            p.rect(bx((0.38, 0.38), (0.9, 0.9)), 0.0, if id.starts_with("paste") { sand } else { pale }, sb);
        }
        "rotate" => {
            p.add(egui::Shape::line(arc_pts(r.center(), rad * 0.36, -2.6, 2.2), sb));
            poly(&[(0.2, 0.86), (0.36, 0.62), (0.12, 0.6)], blue, Stroke::NONE);
        }
        "mirror" => {
            line((0.5, 0.05), (0.5, 0.95), Stroke::new(1.0, ink));
            poly(&[(0.42, 0.25), (0.42, 0.75), (0.08, 0.75)], grey, s);
            poly(&[(0.58, 0.25), (0.58, 0.75), (0.92, 0.75)], pale, sb);
        }
        "array" => {
            for x in [0.06, 0.38, 0.7] {
                p.rect(bx((x, 0.38), (x + 0.24, 0.62)), 0.0, pale, s);
            }
        }
        "offset" => {
            line((0.15, 0.75), (0.75, 0.15), s);
            line((0.3, 0.9), (0.9, 0.3), sb);
        }
        "trim" => {
            path(&[(0.2, 0.15), (0.2, 0.8), (0.85, 0.8)], sb);
            line((0.2, 0.8), (0.2, 0.95), Stroke::new(1.0, grey));
            line((0.85, 0.8), (0.97, 0.8), Stroke::new(1.0, grey));
        }
        "split" => {
            line((0.05, 0.6), (0.42, 0.6), s);
            line((0.58, 0.6), (0.95, 0.6), s);
            line((0.5, 0.15), (0.5, 0.85), sb);
        }
        "align" => {
            line((0.2, 0.08), (0.2, 0.92), sb);
            p.rect(bx((0.45, 0.3), (0.85, 0.7)), 0.0, pale, s);
            line((0.45, 0.5), (0.24, 0.5), s);
        }
        "delete" => {
            let red = Stroke::new(2.4, Color32::from_rgb(200, 50, 50));
            line((0.2, 0.2), (0.8, 0.8), red);
            line((0.2, 0.8), (0.8, 0.2), red);
        }
        "pin" | "unpin" => {
            p.circle_filled(q(0.5, 0.32), rad * 0.2, if id == "pin" { blue } else { grey });
            line((0.5, 0.5), (0.5, 0.92), Stroke::new(1.8, ink));
        }
        "section" => {
            line((0.3, 0.5), (0.95, 0.5), Stroke::new(1.2, blue));
            p.circle_stroke(q(0.2, 0.5), rad * 0.15, sb);
            poly(&[(0.2, 0.18), (0.08, 0.38), (0.32, 0.38)], blue, Stroke::NONE);
        }
        "view3d" => {
            poly(&[(0.1, 0.4), (0.5, 0.2), (0.9, 0.4), (0.5, 0.6)], pale, s);
            poly(&[(0.1, 0.4), (0.5, 0.6), (0.5, 0.92), (0.1, 0.7)], Color32::WHITE, s);
            poly(&[(0.5, 0.6), (0.9, 0.4), (0.9, 0.7), (0.5, 0.92)], grey, s);
        }
        "new_sheet" | "place_view" | "drafting_view" | "legend" | "plan_view" => {
            p.rect(bx((0.14, 0.08), (0.86, 0.92)), 0.0, Color32::WHITE, s);
            match id {
                "place_view" => {
                    p.rect_stroke(bx((0.26, 0.24), (0.74, 0.6)), 0.0, sb);
                }
                "plan_view" => {
                    path(&[(0.28, 0.3), (0.72, 0.3), (0.72, 0.7), (0.28, 0.7), (0.28, 0.3)], sb);
                    line((0.5, 0.3), (0.5, 0.55), sb);
                }
                "legend" => {
                    for y in [0.3, 0.5, 0.7] {
                        p.rect(bx((0.26, y - 0.06), (0.4, y + 0.06)), 0.0, pale, s);
                        line((0.48, y), (0.74, y), s);
                    }
                }
                _ => {
                    line((0.26, 0.72), (0.74, 0.72), s);
                    line((0.26, 0.82), (0.6, 0.82), s);
                }
            }
        }
        "schedule" | "takeoff" => {
            p.rect(bx((0.08, 0.14), (0.92, 0.86)), 0.0, Color32::WHITE, s);
            p.rect(bx((0.08, 0.14), (0.92, 0.32)), 0.0, pale, s);
            for y in [0.5, 0.68] {
                line((0.08, y), (0.92, y), s);
            }
            for x in [0.36, 0.64] {
                line((x, 0.14), (x, 0.86), s);
            }
        }
        "visibility" => {
            p.add(egui::Shape::line(arc_pts(q(0.5, 0.75), rad * 0.5, -2.6, -0.54), s));
            p.add(egui::Shape::line(arc_pts(q(0.5, 0.25), rad * 0.5, 0.54, 2.6), s));
            p.circle_filled(r.center(), rad * 0.13, blue);
        }
        "thin_lines" => {
            line((0.1, 0.75), (0.6, 0.2), Stroke::new(3.5, ink));
            line((0.45, 0.85), (0.92, 0.3), Stroke::new(1.0, blue));
        }
        "modify" => poly(&[(0.25, 0.08), (0.25, 0.82), (0.44, 0.64), (0.75, 0.62)], Color32::WHITE, Stroke::new(1.5, ink)),
        "new" => {
            poly(&[(0.24, 0.08), (0.6, 0.08), (0.78, 0.26), (0.78, 0.92), (0.24, 0.92)], Color32::WHITE, s);
            path(&[(0.6, 0.08), (0.6, 0.26), (0.78, 0.26)], s);
        }
        "open" => {
            p.rect(bx((0.08, 0.22), (0.46, 0.5)), 1.0, sand, s);
            p.rect(bx((0.08, 0.36), (0.92, 0.84)), 1.0, sand, s);
        }
        "save" => {
            p.rect(bx((0.12, 0.12), (0.88, 0.88)), 1.5, blue, s);
            p.rect_filled(bx((0.3, 0.14), (0.7, 0.4)), 0.0, Color32::WHITE);
            p.rect_filled(bx((0.27, 0.56), (0.73, 0.86)), 0.0, pale);
        }
        "undo" | "redo" => {
            let c = q(0.5, 0.62);
            let rr = rad * 0.32;
            p.add(egui::Shape::line(arc_pts(c, rr, std::f32::consts::PI, std::f32::consts::TAU), sb));
            let x = if id == "undo" { c.x - rr } else { c.x + rr };
            p.add(egui::Shape::convex_polygon(vec![egui::pos2(x - rad * 0.2, c.y - rad * 0.06), egui::pos2(x + rad * 0.2, c.y - rad * 0.06), egui::pos2(x, c.y + rad * 0.24)], blue, Stroke::NONE));
        }
        "close_inactive" => {
            p.rect(bx((0.08, 0.1), (0.66, 0.6)), 1.0, Color32::WHITE, Stroke::new(1.0, grey));
            p.rect(bx((0.3, 0.36), (0.92, 0.9)), 1.0, Color32::WHITE, s);
            line((0.5, 0.52), (0.72, 0.76), Stroke::new(1.4, Color32::from_rgb(200, 60, 50)));
            line((0.72, 0.52), (0.5, 0.76), Stroke::new(1.4, Color32::from_rgb(200, 60, 50)));
        }
        "warnings" => {
            poly(&[(0.5, 0.1), (0.94, 0.88), (0.06, 0.88)], Color32::from_rgb(250, 215, 90), s);
            line((0.5, 0.38), (0.5, 0.64), Stroke::new(2.0, ink));
            p.circle_filled(q(0.5, 0.76), 1.4, ink);
        }
        _ => {
            p.rect(r.shrink(2.0), 4.0, Color32::WHITE, Stroke::new(1.0, C4));
            let initials: String = label.split_whitespace().filter_map(|w| w.chars().next()).filter(|c| c.is_alphanumeric()).take(2).collect();
            p.text(r.center(), egui::Align2::CENTER_CENTER, initials, egui::FontId::proportional(r.height() * 0.45), blue);
        }
    }
}

/// One big button of the ribbon. A button with related tools shows a small arrow: a click on
/// its picture starts the main tool, a click on its name opens the list of related tools.
/// Returns the command to run, or the name of a listed tool that is not built yet.
fn ribbon_button(ui: &mut egui::Ui, b: &Btn, active: bool) -> (Option<&'static str>, Option<&'static str>) {
    let drops = crate::catalog::drops(b.id);
    let galley = ui.painter().layout(b.label.to_string(), egui::FontId::proportional(11.0), Color32::BLACK, 66.0);
    let two_rows = galley.rows.len() > 1;
    let w = (galley.size().x + if drops.is_some() && two_rows { 20.0 } else { 10.0 }).max(44.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 62.0), egui::Sense::click());
    let popup_id = ui.make_persistent_id(("ribbon_drop", b.id));
    let open = ui.memory(|m| m.is_popup_open(popup_id));
    let resp = if open { resp } else { resp.on_hover_text(if drops.is_some() { format!("{}\nClick the name or the arrow for related tools.", b.tip) } else { b.tip.to_string() }) };
    let p = ui.painter();
    let split = rect.top() + 32.0;
    if active || open {
        p.rect(rect, 2.0, SELECTED, Stroke::new(1.0, FOCUS));
    } else if resp.hovered() {
        p.rect(rect, 2.0, HOVER, Stroke::new(1.0, HALO));
        if drops.is_some() {
            // like the original's split buttons: a line between the tool and its list
            p.line_segment([egui::pos2(rect.left() + 1.0, split), egui::pos2(rect.right() - 1.0, split)], Stroke::new(1.0, HALO));
        }
    }
    let ir = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 17.0), egui::vec2(26.0, 26.0));
    icon(p, ir, b.id, b.label);
    let text_h = galley.size().y;
    p.galley(egui::pos2(rect.center().x - galley.size().x * 0.5, rect.top() + 33.0), galley, Color32::BLACK);
    let mut out = (None, None);
    let Some(drops) = drops else {
        if resp.clicked() {
            out.0 = Some(b.id);
        }
        return out;
    };
    // the small arrow: under a one-line name, beside a two-line one
    let c = if two_rows { egui::pos2(rect.right() - 7.0, rect.top() + 33.0 + text_h - 7.0) } else { egui::pos2(rect.center().x, rect.top() + 33.0 + text_h + 5.0) };
    p.add(egui::Shape::convex_polygon(vec![c + egui::vec2(-3.5, -2.0), c + egui::vec2(3.5, -2.0), c + egui::vec2(0.0, 2.5)], Color32::from_rgb(60, 60, 60), Stroke::NONE));
    if resp.clicked() {
        let low = resp.interact_pointer_pos().map(|q| q.y >= split).unwrap_or(false);
        if low || open {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
        } else {
            out.0 = Some(b.id);
        }
    }
    egui::popup_below_widget(ui, popup_id, &resp, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        ui.set_min_width(190.0);
        for (name, cmd) in drops {
            if cmd.is_empty() {
                if ui.add(egui::Button::new(RichText::new(format!("{}  (not built yet)", name)).color(GREY_TEXT)).frame(false)).clicked() {
                    out.1 = Some(*name);
                    ui.memory_mut(|m| m.close_popup());
                }
            } else {
                let r = ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                    icon(ui.painter(), ir, cmd, name);
                    ui.add(egui::Button::new(*name).frame(false)).clicked()
                });
                if r.inner {
                    out.0 = Some(*cmd);
                    ui.memory_mut(|m| m.close_popup());
                }
            }
        }
    });
    out
}

fn pane_title(ui: &mut egui::Ui, title: &str) -> bool {
    let mut close = false;
    egui::Frame::none().fill(C2).inner_margin(egui::Margin::symmetric(6.0, 3.0)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).strong().size(12.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new("×").frame(false)).on_hover_text("Close this panel (View tab brings it back)").clicked() {
                    close = true;
                }
            });
        });
    });
    close
}

impl App {
    /// What the Modify tab is about right now: the tool in use, or what is selected.
    fn context_name(&self) -> String {
        match self.tool {
            Tool::Place(k) => format!("Place {}", k.label()),
            Tool::Step(i) => crate::steps::STEPS[i].title.to_string(),
            Tool::Select => {
                let mut kinds: Vec<&str> = self.sel.iter().filter_map(|id| self.doc.get(*id)).map(|e| e.kind.label()).collect();
                kinds.dedup();
                match kinds.len() {
                    0 => String::new(),
                    1 => kinds[0].to_string(),
                    _ => "Multi-Select".to_string(),
                }
            }
            t => format!("{:?}", t).split('(').next().unwrap_or("").to_string(),
        }
    }

    pub fn top_bars(&mut self, ctx: &egui::Context) {
        let mut run: Option<String> = None;
        // The original jumps to its Modify tab when a tool starts or something is selected, and
        // back to the tab it came from afterwards (seen in its open window).
        let modify_tab = TABS.len() - 1;
        let ctx_name = self.context_name();
        if ctx_name != self.ctx_name {
            if self.ctx_name.is_empty() {
                self.ctx_prev = self.tab;
            }
            if ctx_name.is_empty() {
                if self.tab == modify_tab {
                    self.tab = self.ctx_prev;
                }
            } else {
                self.tab = modify_tab;
            }
            self.ctx_name = ctx_name.clone();
        }
        egui::TopBottomPanel::top("qat").exact_height(26.0).frame(bar(C2)).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (id, label, tip) in QAT {
                    if id.is_empty() {
                        ui.separator();
                        continue;
                    }
                    // small pictures only, like the original's quick bar; the name shows on hover
                    let on = *id == "thin_lines" && self.thin;
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(24.0, 22.0), egui::Sense::click());
                    let resp = resp.on_hover_text(format!("{}\n{}", label, tip));
                    if on {
                        ui.painter().rect(rect, 2.0, SELECTED, Stroke::new(1.0, FOCUS));
                    } else if resp.hovered() {
                        ui.painter().rect(rect, 2.0, HOVER, Stroke::new(1.0, HALO));
                    }
                    icon(ui.painter(), egui::Rect::from_center_size(rect.center(), egui::vec2(17.0, 17.0)), id, label);
                    if resp.clicked() {
                        run = Some(id.to_string());
                    }
                }
                let v = self.av();
                let title = format!("{}{} - {}: {}", self.doc.info.name, if self.dirty { "*" } else { "" }, v.kind.one(), v.name);
                let left = ui.min_rect().right() + 20.0;
                let c = ui.max_rect().center();
                let x = c.x.max(left + 120.0);
                ui.painter().text(egui::pos2(x, c.y), egui::Align2::CENTER_CENTER, title, egui::FontId::proportional(12.0), Color32::from_rgb(40, 40, 40));
            });
        });
        egui::TopBottomPanel::top("tabs").exact_height(25.0).frame(bar(C1)).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.scope(|ui| {
                    let w = &mut ui.visuals_mut().widgets;
                    w.inactive.weak_bg_fill = FOCUS;
                    w.hovered.weak_bg_fill = HALO;
                    w.active.weak_bg_fill = HALO;
                    w.open.weak_bg_fill = HALO;
                    ui.menu_button(RichText::new("File").color(Color32::WHITE).strong(), |ui| {
                        mi(ui, &mut run, "New (millimetres)", "new");
                        mi(ui, &mut run, "New (feet and inches)", "new_imperial");
                        mi(ui, &mut run, "Open... (BIMCraft projects; the original's projects, templates, families)", "open");
                        mi(ui, &mut run, "Open the sample house", "open_sample");
                        ui.separator();
                        mi(ui, &mut run, "Save", "save");
                        mi(ui, &mut run, "Save As...", "save_as");
                        ui.separator();
                        ui.menu_button("Export", |ui| {
                            mi(ui, &mut run, "This view or sheet as a PDF", "export_pdf");
                            mi(ui, &mut run, "All sheets as one PDF", "export_sheets");
                            mi(ui, &mut run, "This view as a DXF drawing", "export_dxf");
                            mi(ui, &mut run, "This view as an SVG drawing", "export_svg");
                            mi(ui, &mut run, "This view as a PNG image", "export_png");
                            mi(ui, &mut run, "The building as an IFC file", "export_ifc");
                            mi(ui, &mut run, "The 3D model as an OBJ file", "export_obj");
                            mi(ui, &mut run, "The 3D model as an STL file", "export_stl");
                            mi(ui, &mut run, "This schedule as a CSV table", "export_csv");
                            mi(ui, &mut run, "Rooms and spaces as a gbXML file", "export_gbxml");
                            mi(ui, &mut run, "A picture or film of the model", "render");
                            mi(ui, &mut run, "A report on the project", "project_report");
                            mi(ui, &mut run, "A report on the rooms", "rooms_report");
                            mi(ui, &mut run, "The types of the project as a table", "export_types");
                            ui.separator();
                            ui.label(RichText::new("In the original, not built (file formats that are not published):").color(GREY_TEXT));
                            for n in ["DWG", "DGN", "DWF", "FBX", "NWC"] {
                                ui.add_enabled(false, egui::Button::new(n));
                            }
                        });
                        ui.menu_button("Import", |ui| {
                            mi(ui, &mut run, "Lines from a DXF drawing", "import_dxf");
                            mi(ui, &mut run, "A drawing or 3D shape (DXF, OBJ, STL)", "import_cad");
                            mi(ui, &mut run, "The lines of a PDF", "import_pdf");
                            mi(ui, &mut run, "A picture", "import_image");
                            mi(ui, &mut run, "Rooms from a gbXML file", "import_gbxml");
                            mi(ui, &mut run, "An IFC building model", "link_ifc");
                        });
                        ui.separator();
                        mi(ui, &mut run, "Print This View or Sheet...", "print");
                        mi(ui, &mut run, "Print Several Sheets...", "batch_print");
                        mi(ui, &mut run, "Options...", "options");
                        ui.menu_button("Save Parts of the Project", |ui| {
                            mi(ui, &mut run, "All types as a library...", "save_library");
                            mi(ui, &mut run, "The selection as a component...", "save_component");
                            mi(ui, &mut run, "All tables for a database...", "save_tables");
                        });
                        ui.menu_button("Not built (need an online service)", |ui| {
                            for n in ["Publish", "Open Cloud Model"] {
                                ui.add_enabled(false, egui::Button::new(n));
                            }
                        });
                        ui.separator();
                        mi(ui, &mut run, "Keyboard Shortcuts", "shortcuts");
                        mi(ui, &mut run, "About", "about");
                        mi(ui, &mut run, "Exit", "exit");
                    });
                });
                for (i, t) in TABS.iter().enumerate() {
                    if i == modify_tab && !ctx_name.is_empty() {
                        // like the original: the Modify tab names what it is working on and turns green
                        let text = RichText::new(format!("Modify | {}", ctx_name)).color(Color32::from_rgb(30, 50, 10));
                        let fill = if self.tab == i { CTX_TAB } else { CTX_RIBBON };
                        if ui.add(egui::Button::new(text).fill(fill).stroke(Stroke::new(1.0, CTX_TAB))).clicked() {
                            self.tab = i;
                        }
                    } else if ui.selectable_label(self.tab == i, t.name).clicked() {
                        self.tab = i;
                    }
                }
            });
        });
        let ribbon_fill = if self.tab == modify_tab && !ctx_name.is_empty() { CTX_RIBBON } else { C1 };
        egui::TopBottomPanel::top("ribbon").exact_height(84.0).frame(bar(ribbon_fill)).show(ctx, |ui| {
            let tab = &TABS[self.tab.min(TABS.len() - 1)];
            let mut not_built: Option<&'static str> = None;
            // a window too narrow for all the buttons: a thin bar over the lower edge slides
            // them, and the ribbon keeps its height
            ui.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
            egui::ScrollArea::horizontal().id_salt("ribbon_scroll").max_height(80.0).show(ui, |ui| {
                ui.set_max_height(80.0);
                ui.horizontal(|ui| {
                    ui.set_max_height(80.0);
                    ui.spacing_mut().item_spacing.x = 3.0;
                    for panel in tab.panels {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.horizontal(|ui| {
                                for b in panel.btns {
                                    let active = self.tool_cmd == b.id || (b.id == "modify" && self.tool == Tool::Select) || (b.id == "thin_lines" && self.thin);
                                    let (cmd, missing) = ribbon_button(ui, b, active);
                                    if let Some(c) = cmd {
                                        run = Some(c.to_string());
                                    }
                                    if missing.is_some() {
                                        not_built = missing;
                                    }
                                }
                            });
                            ui.label(RichText::new(panel.name).size(10.5).color(GREY_TEXT));
                        });
                        ui.separator();
                    }
                    // the rest of the tab's tools, as lists by subject
                    let groups = crate::catalog::TOOLS.iter().find(|t| t.0 == tab.name).map(|t| t.1).unwrap_or(&[]);
                    for part in groups.chunks(2) {
                        ui.vertical(|ui| {
                            ui.add_space(5.0);
                            for (title, tools) in part {
                                ui.menu_button(format!("{}  ⏷", title), |ui| {
                                    ui.set_min_width(200.0);
                                    egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
                                        for (name, id) in *tools {
                                            let on = self.tool_cmd == *id;
                                            if ui.selectable_label(on, *name).clicked() {
                                                run = Some(id.to_string());
                                                ui.close_menu();
                                            }
                                        }
                                    });
                                });
                            }
                        });
                    }
                    if !tab.more.is_empty() {
                        ui.separator();
                        ui.vertical(|ui| {
                            ui.add_space(18.0);
                            let n = tab.more.split('|').count();
                            ui.menu_button(format!("Not built ({})", n), |ui| {
                                ui.label(RichText::new("These need an online service of the original's maker, or read a file\nformat that is not published. They are not built:").color(GREY_TEXT));
                                for name in tab.more.split('|') {
                                    if ui.button(name).clicked() {
                                        not_built = Some(name);
                                        ui.close_menu();
                                    }
                                }
                            });
                        });
                    }
                });
            });
            if let Some(n) = not_built {
                self.status = format!("\"{}\" is in the original but is not built yet in this version.", n);
            }
        });
        egui::TopBottomPanel::top("options").exact_height(27.0).frame(bar(C1)).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                let u = self.doc.units;
                match self.tool {
                    Tool::Select => {
                        ui.label(RichText::new("Modify").strong());
                        if !self.sel.is_empty() {
                            ui.separator();
                            ui.label(self.describe(self.sel[0]));
                            if self.sel.len() > 1 {
                                ui.label(format!("and {} more", self.sel.len() - 1));
                            }
                        }
                    }
                    Tool::Place(k) => {
                        ui.label(RichText::new(format!("Place {}", k.label())).strong());
                        ui.separator();
                        let names: Vec<String> = self.doc.types_of(k).iter().map(|t| t.name.clone()).collect();
                        if !names.is_empty() {
                            let mut cur = self.ty_of(k).unwrap_or_default();
                            egui::ComboBox::from_id_salt("opt_type").width(190.0).selected_text(cur.clone()).show_ui(ui, |ui| {
                                for n in &names {
                                    ui.selectable_value(&mut cur, n.clone(), n);
                                }
                            });
                            self.cur_type.insert(k, cur);
                        }
                        match k.geo() {
                            Geo::Line => {
                                if chainable(k) {
                                    ui.checkbox(&mut self.chain, "Chain");
                                }
                                if k == Kind::Wall {
                                    ui.separator();
                                    ui.label("Height: up to the level above");
                                    ui.separator();
                                    ui.label("Location Line: Wall Centerline");
                                }
                            }
                            Geo::Poly => {
                                ui.checkbox(&mut self.rect_mode, "Rectangle");
                            }
                            Geo::Point => {
                                ui.label("Rotation:");
                                ui.add(egui::DragValue::new(&mut self.place_rot).speed(1.0).suffix("°"));
                                if k == Kind::Room {
                                    ui.checkbox(&mut self.tag_on_place, "Tag on placement");
                                }
                            }
                            Geo::Hosted => {
                                ui.checkbox(&mut self.tag_on_place, "Tag on placement");
                            }
                            Geo::Dim => {
                                if k == Kind::Dim {
                                    ui.checkbox(&mut self.linear_dim, "Horizontal / vertical only");
                                }
                            }
                            Geo::Tag => {}
                        }
                    }
                    Tool::Copy => {
                        ui.label(RichText::new("Copy").strong());
                        ui.checkbox(&mut self.multiple, "Multiple");
                    }
                    Tool::Mirror => {
                        ui.label(RichText::new("Mirror").strong());
                        ui.checkbox(&mut self.keep_original, "Copy");
                    }
                    Tool::Array => {
                        ui.label(RichText::new("Array").strong());
                        ui.label("Number:");
                        ui.add(egui::DragValue::new(&mut self.array_n).range(2..=50));
                    }
                    Tool::Offset => {
                        ui.label(RichText::new("Offset").strong());
                        ui.label("Distance:");
                        len_edit(ui, &mut self.offset_dist, u);
                        ui.checkbox(&mut self.keep_original, "Copy");
                    }
                    Tool::More(t) => self.more_options(ui, t),
                    Tool::Step(i) => self.step_options(ui, i),
                    t => {
                        ui.label(RichText::new(format!("{:?}", t).split('(').next().unwrap_or("").to_string()).strong());
                    }
                }
                if !self.typed.is_empty() {
                    ui.separator();
                    ui.label(RichText::new(format!("Typed: {}   (Enter to use it)", self.typed)).color(FOCUS));
                }
            });
        });
        if let Some(id) = run {
            self.cmd(&id, ctx);
        }
    }

    pub fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").exact_height(23.0).frame(bar(C2)).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("Selected: {}", self.sel.len()));
                    ui.separator();
                    ui.label(if self.doc.units == UnitSys::Metric { "Millimetres" } else { "Feet and inches" });
                    ui.separator();
                    ui.label(if self.doc.snaps.on { "Snaps on" } else { "Snaps off" });
                    ui.separator();
                    if !self.keybuf.is_empty() {
                        ui.label(RichText::new(format!("Keys: {}", self.keybuf)).color(FOCUS));
                        ui.separator();
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let text = if self.tool == Tool::Select && !self.hover_text.is_empty() { self.hover_text.clone() } else { self.status.clone() };
                        ui.add(egui::Label::new(RichText::new(text).size(11.5)).truncate());
                    });
                });
            });
        });
    }

    pub fn left_dock(&mut self, ctx: &egui::Context) {
        if !self.show_props && !self.show_browser {
            return;
        }
        // Width read from the original's default layout: 275.
        egui::SidePanel::left("dock").default_width(275.0).width_range(220.0..=520.0).frame(egui::Frame::none().fill(C1).stroke(Stroke::new(1.0, C3))).show(ctx, |ui| {
            if self.show_props {
                if self.show_browser {
                    let h = ui.available_height() * 0.52;
                    egui::TopBottomPanel::top("props_pane").resizable(true).default_height(h).min_height(120.0).frame(egui::Frame::none()).show_inside(ui, |ui| {
                        if pane_title(ui, "Properties") {
                            self.show_props = false;
                        }
                        self.properties(ui);
                    });
                } else {
                    if pane_title(ui, "Properties") {
                        self.show_props = false;
                    }
                    self.properties(ui);
                }
            }
            if self.show_browser {
                egui::CentralPanel::default().frame(egui::Frame::none()).show_inside(ui, |ui| {
                    let title = format!("Project Browser - {}", self.doc.info.name);
                    if pane_title(ui, &title) {
                        self.show_browser = false;
                    }
                    self.browser(ui);
                });
            }
        });
    }

    fn properties(&mut self, ui: &mut egui::Ui) {
        let now = ui.input(|i| i.time);
        let before = self.doc.clone();
        let u = self.doc.units;
        egui::ScrollArea::vertical().id_salt("props_scroll").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::none().inner_margin(egui::Margin { left: 6.0, right: 4.0, top: 3.0, bottom: 6.0 }).show(ui, |ui| {
            let ids = self.sel.clone();
            let elems: Vec<Element> = ids.iter().filter_map(|i| self.doc.get(*i)).cloned().collect();
            if let Some(e0) = elems.first().cloned() {
                let same = elems.iter().all(|e| e.kind == e0.kind);
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    ui.label(RichText::new(if same { format!("{} ({})", e0.kind.label(), elems.len()) } else { format!("Common ({})", elems.len()) }).strong());
                });
                let mut e = e0.clone();
                if same {
                    let names: Vec<String> = self.doc.types_of(e0.kind).iter().map(|t| t.name.clone()).collect();
                    if !names.is_empty() {
                        ui.horizontal(|ui| {
                            ui.add_space(4.0);
                            egui::ComboBox::from_id_salt("type_sel").width(165.0).selected_text(e.ty.clone()).show_ui(ui, |ui| {
                                for n in &names {
                                    ui.selectable_value(&mut e.ty, n.clone(), n);
                                }
                            });
                            if ui.button("Edit Type").clicked() {
                                self.type_kind = e0.kind;
                                self.type_name = e0.ty.clone();
                                self.dlg = Dlg::TypeProps;
                            }
                        });
                    }
                }
                ui.separator();
                egui::Grid::new("prop_grid").num_columns(2).striped(true).min_col_width(112.0).show(ui, |ui| {
                    if same {
                        elem_rows(ui, &self.doc, &mut e, u);
                    } else {
                        sect(ui, "Identity Data");
                        text_row(ui, "Comments", &mut e.comments);
                        sect(ui, "Other");
                        check_row(ui, "Pinned", &mut e.pinned);
                    }
                });
                if e != e0 {
                    apply_diff(&mut self.doc, &ids, &e0, &e);
                }
            } else if let Some(gi) = ids.first().and_then(|i| self.doc.grids.iter().position(|g| g.id == *i)) {
                ui.label(RichText::new("  Grids (1)").strong());
                ui.separator();
                egui::Grid::new("prop_grid").num_columns(2).striped(true).min_col_width(112.0).show(ui, |ui| {
                    sect(ui, "Identity Data");
                    text_row(ui, "Name", &mut self.doc.grids[gi].name);
                    sect(ui, "Dimensions");
                    let g = &self.doc.grids[gi];
                    ro(ui, "Length", fmt_len(g.a.dist(g.b), u));
                });
            } else if let Some(li) = ids.first().and_then(|i| self.doc.levels.iter().position(|l| l.id == *i)) {
                ui.label(RichText::new("  Levels (1)").strong());
                ui.separator();
                egui::Grid::new("prop_grid").num_columns(2).striped(true).min_col_width(112.0).show(ui, |ui| {
                    sect(ui, "Identity Data");
                    let old = self.doc.levels[li].name.clone();
                    text_row(ui, "Name", &mut self.doc.levels[li].name);
                    let (lid, new) = (self.doc.levels[li].id, self.doc.levels[li].name.clone());
                    if new != old {
                        // plan views named after the level follow it
                        for v in self.doc.views.iter_mut().filter(|v| v.kind.is_plan() && v.level == lid && v.name == old) {
                            v.name = new.clone();
                        }
                    }
                    sect(ui, "Constraints");
                    len_row(ui, "Elevation", &mut self.doc.levels[li].elev, u);
                });
                self.doc.levels.sort_by(|a, b| a.elev.partial_cmp(&b.elev).unwrap());
            } else if let Some(vw) = ids.first().and_then(|i| self.doc.view(*i)).cloned() {
                ui.label(RichText::new("  Views (1)").strong());
                ui.separator();
                ui.label(format!("  {} : {}", vw.kind.group(), vw.name));
                if ui.button("Go to View").clicked() {
                    self.open_view(vw.id);
                }
            } else if let Some(pl) = ids.first().and_then(|i| self.doc.views.iter().flat_map(|v| v.placed.iter()).find(|p| p.id == *i)).cloned() {
                ui.label(RichText::new("  Viewports (1)").strong());
                ui.separator();
                let name = self.doc.view(pl.view).map(|v| v.name.clone()).unwrap_or_default();
                ui.label(format!("  Shows: {}", name));
                ui.horizontal(|ui| {
                    if ui.button("Open View").clicked() {
                        self.open_view(pl.view);
                    }
                    if ui.button("Remove From Sheet").clicked() {
                        self.doc.remove(&[pl.id]);
                        self.sel.clear();
                    }
                });
            } else {
                let v0 = self.av();
                let mut v = v0.clone();
                ui.label(RichText::new(format!("  {}", v.kind.one())).strong());
                ui.separator();
                egui::Grid::new("prop_grid").num_columns(2).striped(true).min_col_width(112.0).show(ui, |ui| {
                    if !matches!(v.kind, ViewKind::Schedule | ViewKind::Sheet) {
                        sect(ui, "Graphics");
                        ui.label("View Scale");
                        ui.horizontal(|ui| {
                            ui.label("1 :");
                            ui.add(egui::DragValue::new(&mut v.scale).speed(1.0).range(1.0..=5000.0));
                        });
                        ui.end_row();
                        ui.label("Detail Level");
                        egui::ComboBox::from_id_salt("p_detail").width(120.0).selected_text(DETAIL[v.detail.min(2) as usize]).show_ui(ui, |ui| {
                            for (i, n) in DETAIL.iter().enumerate() {
                                ui.selectable_value(&mut v.detail, i as u8, *n);
                            }
                        });
                        ui.end_row();
                        ui.label("Visual Style");
                        egui::ComboBox::from_id_salt("p_style").width(120.0).selected_text(STYLE[v.style.min(3) as usize]).show_ui(ui, |ui| {
                            for (i, n) in STYLE.iter().enumerate() {
                                ui.selectable_value(&mut v.style, i as u8, *n);
                            }
                        });
                        ui.end_row();
                        ro(ui, "Hidden Categories", format!("{}", v.hidden_kinds.len()));
                        ro(ui, "Hidden Elements", format!("{}", v.hidden_elems.len()));
                    }
                    sect(ui, "Identity Data");
                    if v.kind == ViewKind::Sheet {
                        text_row(ui, "Sheet Number", &mut v.sheet_no);
                        text_row(ui, "Sheet Name", &mut v.name);
                        ro(ui, "Views on Sheet", format!("{}", v.placed.len()));
                    } else {
                        text_row(ui, "View Name", &mut v.name);
                    }
                    if !matches!(v.kind, ViewKind::Sheet | ViewKind::Drafting | ViewKind::Legend) && !self.doc.phases.is_empty() {
                        sect(ui, "Phasing");
                        phase_row(ui, "Phase", &self.doc.phases, &mut v.phase, "Show All");
                        // the phase filter: which of new, existing, demolished and temporary
                        // things the view shows, and which it draws differently
                        if !self.doc.phase_filters.is_empty() {
                            ui.label("Phase Filter");
                            let name = v.phase_filter.as_ref().map(|f| f.0.clone()).unwrap_or_else(|| "None".to_string());
                            egui::ComboBox::from_id_salt("phase filter").width(120.0).selected_text(name).show_ui(ui, |ui| {
                                ui.selectable_value(&mut v.phase_filter, None, "None");
                                for f in &self.doc.phase_filters {
                                    ui.selectable_value(&mut v.phase_filter, Some(f.clone()), f.0.as_str());
                                }
                            });
                            ui.end_row();
                        }
                    }
                    match v.kind {
                        ViewKind::Plan | ViewKind::Ceiling => {
                            sect(ui, "Extents");
                            ro(ui, "Associated Level", self.doc.level_name(v.level));
                        }
                        ViewKind::ThreeD => {
                            sect(ui, "Camera");
                            deg_row(ui, "Turn", &mut v.yaw);
                            deg_row(ui, "Tilt", &mut v.pitch);
                            v.pitch = v.pitch.clamp(0.05, 1.5);
                        }
                        ViewKind::Schedule => {
                            sect(ui, "Other");
                            ro(ui, "Category", if v.takeoff { "Material Takeoff".into() } else { v.sched_kind.map(|k| k.label().to_string()).unwrap_or_else(|| match v.sched_of.as_str() {
                                "groups" => "Model Groups".into(),
                                "category" if v.sched_cat == -1 => "Multi-Category".into(),
                                "category" => category_name(v.sched_cat).into(),
                                of => of.chars().next().map(|c| c.to_uppercase().collect::<String>() + &of[c.len_utf8()..]).unwrap_or_default(),
                            }) });
                        }
                        _ => {}
                    }
                });
                if v != v0 {
                    if v.scale != v0.scale && v.detail == v0.detail {
                        v.detail = self.detail_at(v.scale);
                    }
                    if let Some(x) = self.doc.view_mut(v.id) {
                        *x = v;
                    }
                }
            }
            });
        });
        self.track_end(before, now);
    }

    fn browser(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("browser_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(3.0);
            ui.spacing_mut().indent = 14.0;
            egui::CollapsingHeader::new("Views (all)").default_open(true).show(ui, |ui| {
                for (kind, title) in [(ViewKind::Plan, "Floor Plans"), (ViewKind::Ceiling, "Ceiling Plans"), (ViewKind::ThreeD, "3D Views"), (ViewKind::Elevation, "Elevations (Building Elevation)"), (ViewKind::Section, "Sections (Building Section)"), (ViewKind::Drafting, "Drafting Views (Detail)")] {
                    self.view_group(ui, kind, title, false);
                }
            });
            self.view_group(ui, ViewKind::Legend, "Legends", true);
            self.view_group(ui, ViewKind::Schedule, "Schedules/Quantities (all)", true);
            self.view_group(ui, ViewKind::Sheet, "Sheets (all)", true);
            egui::CollapsingHeader::new("Families").default_open(false).show(ui, |ui| {
                for k in ALL_KINDS {
                    let names: Vec<String> = self.doc.types_of(*k).iter().map(|t| t.name.clone()).collect();
                    if names.is_empty() {
                        continue;
                    }
                    egui::CollapsingHeader::new(k.label()).id_salt(("fam", k.label())).show(ui, |ui| {
                        for n in names {
                            let r = ui.selectable_label(false, &n).on_hover_text("Click to place this type");
                            if r.clicked() {
                                self.cur_type.insert(*k, n.clone());
                                if k.geo() == Geo::Tag {
                                    self.set_tool(Tool::Tag(None));
                                } else {
                                    self.set_tool(Tool::Place(*k));
                                }
                            }
                            r.context_menu(|ui| {
                                if ui.button("Type Properties...").clicked() {
                                    self.type_kind = *k;
                                    self.type_name = n.clone();
                                    self.dlg = Dlg::TypeProps;
                                    ui.close_menu();
                                }
                            });
                        }
                    });
                }
            });
        });
    }

    /// The detail level a scale gives: from the project's own table when it has one.
    fn detail_at(&self, scale: f64) -> u8 {
        if !self.doc.kit.tables.contains_key("Detail Level Table") {
            return detail_for_scale(self.doc.units, scale);
        }
        let mut rows: Vec<(f64, u8)> = self.doc.table("Detail Level Table").iter().filter_map(|r| Some((r.get(1)?.trim().parse().ok()?, match r[0].as_str() { "Fine" => 2, "Medium" => 1, _ => 0 }))).collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.iter().find(|r| scale <= r.0).map(|r| r.1).unwrap_or(0)
    }

    fn view_group(&mut self, ui: &mut egui::Ui, kind: ViewKind, title: &str, always: bool) {
        let sort = self.doc.setting("Browser Organization", "Sort views by (Name/Level/Scale)", 1);
        let only = self.doc.setting("Browser Organization", "Show only views on sheets (Yes/No)", 1) == "Yes" && !matches!(kind, ViewKind::Sheet);
        let key = |v: &View| match sort.as_str() {
            "Level" => self.doc.elev(v.level),
            "Scale" => v.scale,
            _ => 0.0,
        };
        let mut views: Vec<&View> = self.doc.views.iter().filter(|v| v.kind == kind && (!only || self.doc.views.iter().any(|s| s.placed.iter().any(|p| p.view == v.id)))).collect();
        views.sort_by(|a, b| key(a).total_cmp(&key(b)));
        let mut items: Vec<(Id, String)> = views.into_iter().map(|v| (v.id, if kind == ViewKind::Sheet { format!("{} - {}", v.sheet_no, v.name) } else { v.name.clone() })).collect();
        if kind != ViewKind::Plan && kind != ViewKind::Ceiling && !matches!(sort.as_str(), "Level" | "Scale") {
            items.sort_by(|a, b| a.1.cmp(&b.1));
        }
        if items.is_empty() && !always {
            return;
        }
        egui::CollapsingHeader::new(title).default_open(true).show(ui, |ui| {
            for (id, name) in items {
                let r = ui.selectable_label(self.active == id, name.clone());
                if r.clicked() {
                    self.open_view(id);
                }
                r.context_menu(|ui| {
                    if ui.button("Open").clicked() {
                        self.open_view(id);
                        ui.close_menu();
                    }
                    if ui.button("Rename...").clicked() {
                        self.text_buf = self.doc.view(id).map(|v| v.name.clone()).unwrap_or_default();
                        self.dlg = Dlg::Rename(id);
                        ui.close_menu();
                    }
                    if ui.button("Duplicate").clicked() {
                        self.open_view(id);
                        self.cmd("dup_view", ui.ctx());
                        ui.close_menu();
                    }
                    if ui.button("Delete").clicked() {
                        if self.doc.views.len() > 1 {
                            self.push_undo();
                            self.doc.remove_view(id);
                            self.status = format!("Deleted the view \"{}\".", name);
                        } else {
                            self.status = "A project keeps at least one view.".into();
                        }
                        ui.close_menu();
                    }
                });
            }
            if kind == ViewKind::Sheet && ui.small_button("+ New Sheet").clicked() {
                self.cmd("new_sheet", ui.ctx());
            }
            if kind == ViewKind::Schedule && ui.small_button("+ New Schedule").clicked() {
                self.dlg = Dlg::NewSchedule;
            }
        });
    }

    pub fn view_tabs(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("view_tabs").exact_height(25.0).frame(bar(C2)).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                let mut close: Option<Id> = None;
                let mut go: Option<Id> = None;
                for id in self.open.clone() {
                    let Some(v) = self.doc.view(id) else { continue };
                    let name = if v.kind == ViewKind::Sheet { format!("{} - {}", v.sheet_no, v.name) } else { v.name.clone() };
                    let on = id == self.active;
                    egui::Frame::none().fill(if on { Color32::WHITE } else { C2 }).stroke(Stroke::new(1.0, if on { FOCUS } else { C3 })).inner_margin(egui::Margin::symmetric(5.0, 1.0)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if ui.add(egui::Label::new(RichText::new(name).size(12.0)).sense(egui::Sense::click())).clicked() {
                            go = Some(id);
                        }
                        if ui.add(egui::Button::new(RichText::new("×").size(12.0)).frame(false)).clicked() {
                            close = Some(id);
                        }
                    });
                }
                if let Some(id) = go {
                    self.open_view(id);
                }
                if let Some(id) = close {
                    if self.open.len() > 1 {
                        self.open.retain(|i| *i != id);
                    } else {
                        self.status = "The last open view stays open.".into();
                    }
                }
            });
        });
    }

    pub fn view_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("view_bar").exact_height(25.0).frame(bar(C1)).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                let v0 = self.av();
                let mut v = v0.clone();
                let u = self.doc.units;
                if !matches!(v.kind, ViewKind::Schedule | ViewKind::Sheet) {
                    let scales: &[f64] = if u == UnitSys::Metric { &[1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 500.0, 1000.0] } else { &[1.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0, 96.0, 128.0, 192.0, 384.0] };
                    egui::ComboBox::from_id_salt("vb_scale").width(if u == UnitSys::Metric { 80.0 } else { 110.0 }).selected_text(scale_text(v.scale, u)).show_ui(ui, |ui| {
                        for s in scales {
                            ui.selectable_value(&mut v.scale, *s, scale_text(*s, u));
                        }
                    });
                    egui::ComboBox::from_id_salt("vb_detail").width(80.0).selected_text(DETAIL[v.detail.min(2) as usize]).show_ui(ui, |ui| {
                        for (i, n) in DETAIL.iter().enumerate() {
                            ui.selectable_value(&mut v.detail, i as u8, *n);
                        }
                    });
                    egui::ComboBox::from_id_salt("vb_style").width(120.0).selected_text(STYLE[v.style.min(3) as usize]).show_ui(ui, |ui| {
                        for (i, n) in STYLE.iter().enumerate() {
                            ui.selectable_value(&mut v.style, i as u8, *n);
                        }
                    });
                    ui.separator();
                }
                let hide = self.hides.get(&v.id).cloned().unwrap_or_default();
                if ui.selectable_label(hide.reveal, "Reveal Hidden").on_hover_text("Show what is hidden in this view, in magenta").clicked() {
                    self.cmd("reveal", ctx);
                }
                let temp = !hide.isolate.is_empty() || !hide.temp_hide.is_empty();
                if temp {
                    if ui.add(egui::Button::new(RichText::new("Temporary Hide/Isolate: Reset").color(Color32::from_rgb(0, 120, 140)))).clicked() {
                        self.cmd("reset_hide", ctx);
                    }
                }
                if ui.button("Zoom To Fit").on_hover_text("ZF").clicked() {
                    self.cmd("zoom_fit", ctx);
                }
                if v.kind == ViewKind::ThreeD {
                    ui.separator();
                    ui.label(RichText::new("Right-drag to orbit, middle-drag to pan, wheel to zoom").color(GREY_TEXT));
                }
                if v != v0 {
                    self.push_undo();
                    if v.scale != v0.scale {
                        v.detail = self.detail_at(v.scale);
                        self.cams.remove(&v.id);
                    }
                    if let Some(x) = self.doc.view_mut(v.id) {
                        *x = v;
                    }
                }
            });
        });
    }

    pub fn dialogs(&mut self, ctx: &egui::Context) {
        let dlg = self.dlg.clone();
        if dlg == Dlg::None {
            return;
        }
        let now = ctx.input(|i| i.time);
        let before = self.doc.clone();
        let u = self.doc.units;
        let mut open = true;
        let mut close = false;
        let title = match &dlg {
            Dlg::Units => "Project Units",
            Dlg::Snaps => "Snaps",
            Dlg::Info => "Project Information",
            Dlg::Visibility => "Visibility/Graphic Overrides",
            Dlg::TypeProps => "Type Properties",
            Dlg::NewSchedule => "New Schedule",
            Dlg::PlaceView => "Place View on Sheet",
            Dlg::Warnings => "Warnings",
            Dlg::Interference => "Interference Report",
            Dlg::Shortcuts => "Keyboard Shortcuts",
            Dlg::About => "About",
            Dlg::Materials => "Materials",
            Dlg::SelectId => "Select Elements by ID",
            Dlg::Ids => "Element IDs of Selection",
            Dlg::Rename(_) => "Rename View",
            Dlg::EditText(_) => "Edit Text",
            Dlg::Discard(_) => "Save Changes?",
            Dlg::Original => "Opened from the original program",
            Dlg::More(t) | Dlg::Kit(t) => t,
            Dlg::None => "",
        };
        egui::Window::new(title).open(&mut open).collapsible(false).resizable(true).pivot(egui::Align2::CENTER_CENTER).default_pos(ctx.screen_rect().center()).show(ctx, |ui| match dlg.clone() {
            Dlg::Units => {
                let mut nu = u;
                ui.radio_value(&mut nu, UnitSys::Metric, "Millimetres  (areas in m², volumes in m³)");
                ui.radio_value(&mut nu, UnitSys::Imperial, "Feet and fractional inches  (areas in SF, volumes in CF)");
                if nu != u {
                    self.doc.units = nu;
                    let old = self.doc.snaps.clone();
                    self.doc.snaps = Snaps { on: old.on, length: old.length, angle: old.angle, endpoints: old.endpoints, midpoints: old.midpoints, nearest: old.nearest, intersections: old.intersections, ..Snaps::for_units(nu) };
                }
                ui.add_space(4.0);
                ui.label(RichText::new("The length snap steps switch with the units. Sizes already drawn stay the same.").color(GREY_TEXT));
            }
            Dlg::Snaps => {
                let mut s = self.doc.snaps.clone();
                ui.checkbox(&mut s.on, "Snaps on");
                ui.separator();
                ui.checkbox(&mut s.length, "Length dimension snap increments");
                let r1 = ui.add(egui::TextEdit::singleline(&mut self.snap_len_text).desired_width(280.0));
                ui.checkbox(&mut s.angle, "Angular dimension snap increments (degrees)");
                let r2 = ui.add(egui::TextEdit::singleline(&mut self.snap_ang_text).desired_width(280.0));
                if r1.changed() {
                    let v: Vec<Option<f64>> = self.snap_len_text.split(';').map(|t| parse_len(t, u)).collect();
                    if !v.is_empty() && v.iter().all(|x| x.map(|y| y > 0.0).unwrap_or(false)) {
                        s.len_steps = v.into_iter().flatten().collect();
                        s.len_steps.sort_by(|a, b| b.partial_cmp(a).unwrap());
                    }
                }
                if r2.changed() {
                    let v: Vec<Option<f64>> = self.snap_ang_text.split(';').map(|t| t.trim().parse::<f64>().ok()).collect();
                    if !v.is_empty() && v.iter().all(|x| x.map(|y| y > 0.0).unwrap_or(false)) {
                        s.ang_steps = v.into_iter().flatten().map(|d| d.to_radians()).collect();
                        s.ang_steps.sort_by(|a, b| b.partial_cmp(a).unwrap());
                    }
                }
                ui.label(RichText::new("Separate steps with ; - the step used depends on how far you are zoomed in.").color(GREY_TEXT));
                ui.separator();
                ui.label(RichText::new("Object Snaps").strong());
                ui.checkbox(&mut s.endpoints, "Endpoints");
                ui.checkbox(&mut s.midpoints, "Midpoints");
                ui.checkbox(&mut s.intersections, "Intersections");
                ui.checkbox(&mut s.nearest, "Nearest");
                if ui.button("Restore Defaults").clicked() {
                    s = Snaps::for_units(u);
                    self.snap_len_text = s.len_steps.iter().map(|x| fmt_len(*x, u)).collect::<Vec<_>>().join(" ; ");
                    self.snap_ang_text = s.ang_steps.iter().map(|x| format!("{:.3}", x.to_degrees())).collect::<Vec<_>>().join(" ; ");
                }
                self.doc.snaps = s;
            }
            Dlg::Info => {
                egui::Grid::new("info_grid").num_columns(2).show(ui, |ui| {
                    let i = &mut self.doc.info;
                    for (label, s) in [("Project Name", &mut i.name), ("Project Number", &mut i.number), ("Client Name", &mut i.client), ("Project Address", &mut i.address), ("Author", &mut i.author), ("Project Status", &mut i.status), ("Project Issue Date", &mut i.issue_date)] {
                        ui.label(label);
                        ui.add(egui::TextEdit::singleline(s).desired_width(260.0));
                        ui.end_row();
                    }
                });
            }
            Dlg::Visibility => {
                let id = self.active;
                let Some(v) = self.doc.view_mut(id) else { return };
                ui.label(format!("Categories shown in: {}", v.name));
                ui.horizontal(|ui| {
                    if ui.button("Show All").clicked() {
                        v.hidden_kinds.clear();
                    }
                    if ui.button("Hide All").clicked() {
                        v.hidden_kinds.extend(ALL_KINDS.iter().copied());
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    ui.columns(2, |cols| {
                        for (ci, anno) in [false, true].into_iter().enumerate() {
                            cols[ci].label(RichText::new(if anno { "Annotation Categories" } else { "Model Categories" }).strong());
                            for k in ALL_KINDS.iter().filter(|k| k.is_anno() == anno) {
                                let mut vis = !v.hidden_kinds.contains(k);
                                if cols[ci].checkbox(&mut vis, k.label()).changed() {
                                    if vis {
                                        v.hidden_kinds.remove(k);
                                    } else {
                                        v.hidden_kinds.insert(*k);
                                    }
                                }
                            }
                        }
                    });
                });
            }
            Dlg::TypeProps => {
                let k = self.type_kind;
                let names: Vec<String> = self.doc.types_of(k).iter().map(|t| t.name.clone()).collect();
                if !names.contains(&self.type_name) {
                    self.type_name = names.first().cloned().unwrap_or_default();
                }
                egui::Grid::new("tp_head").num_columns(2).show(ui, |ui| {
                    ui.label("Family:");
                    let kinds: Vec<Kind> = ALL_KINDS.iter().copied().filter(|x| !self.doc.types_of(*x).is_empty()).collect();
                    egui::ComboBox::from_id_salt("tp_kind").width(240.0).selected_text(k.label()).show_ui(ui, |ui| {
                        for x in kinds {
                            ui.selectable_value(&mut self.type_kind, x, x.label());
                        }
                    });
                    ui.end_row();
                    ui.label("Type:");
                    egui::ComboBox::from_id_salt("tp_type").width(240.0).selected_text(self.type_name.clone()).show_ui(ui, |ui| {
                        for n in &names {
                            ui.selectable_value(&mut self.type_name, n.clone(), n);
                        }
                    });
                    ui.end_row();
                });
                let Some(ti) = self.doc.types.iter().position(|t| t.kind == k && t.name == self.type_name) else { return };
                let t0 = self.doc.types[ti].clone();
                let mut t = t0.clone();
                ui.horizontal(|ui| {
                    if ui.button("Duplicate...").clicked() {
                        let mut n = t0.clone();
                        n.name = format!("{} 2", t0.name);
                        while self.doc.find_type(k, &n.name).is_some() {
                            n.name = next_name(&n.name);
                        }
                        self.type_name = n.name.clone();
                        self.doc.types.push(n);
                    }
                    let used = self.doc.elems.iter().filter(|e| e.kind == k && e.ty == t0.name).count();
                    ui.label(RichText::new(format!("Used by {} element(s)", used)).color(GREY_TEXT));
                });
                ui.separator();
                egui::Grid::new("tp_grid").num_columns(2).striped(true).min_col_width(170.0).show(ui, |ui| {
                    sect(ui, "Identity Data");
                    text_row(ui, "Type Name", &mut t.name);
                    let (lw, lh, ld) = type_labels(k);
                    if lw.is_some() || lh.is_some() || ld.is_some() {
                        sect(ui, "Dimensions");
                    }
                    if let Some(l) = lw {
                        len_row(ui, l, &mut t.w, u);
                        if matches!(k, Kind::Pipe | Kind::Conduit) {
                            t.h = t.w;
                        }
                    }
                    if let Some(l) = lh {
                        len_row(ui, l, &mut t.h, u);
                    }
                    if let Some(l) = ld {
                        len_row(ui, l, &mut t.d, u);
                    }
                    if !k.is_anno() {
                        sect(ui, "Materials and Finishes");
                        text_row(ui, "Material", &mut t.material);
                    }
                    if k == Kind::Ramp {
                        sect(ui, "Rules");
                        ro(ui, "Maximum Slope (1/x)", "12".into());
                        ro(ui, "Maximum Incline Length", fmt_len(ramp_max_len(u), u));
                    }
                });
                if t != t0 && !t.name.trim().is_empty() && (t.name == t0.name || self.doc.find_type(k, &t.name).is_none()) {
                    self.doc.types[ti] = t.clone();
                    for e in self.doc.elems.iter_mut().filter(|e| e.kind == k && e.ty == t0.name) {
                        e.ty = t.name.clone();
                        match k {
                            Kind::Wall | Kind::CurtainWall => e.w = t.w,
                            Kind::Door | Kind::Window => {
                                e.w = t.w;
                                e.h = t.h;
                            }
                            Kind::Ceiling => e.h = t.h,
                            _ => {
                                e.w = t.w;
                                e.h = t.h;
                                e.d = t.d;
                            }
                        }
                    }
                    if self.cur_type.get(&k) == Some(&t0.name) {
                        self.cur_type.insert(k, t.name.clone());
                    }
                    self.type_name = t.name;
                }
            }
            Dlg::NewSchedule => {
                ui.label("Category:");
                egui::ComboBox::from_id_salt("ns_kind").width(220.0).selected_text(self.sched_kind.label()).show_ui(ui, |ui| {
                    for k in ALL_KINDS.iter().filter(|k| !k.is_anno()) {
                        ui.selectable_value(&mut self.sched_kind, *k, k.label());
                    }
                });
                ui.add_space(6.0);
                if ui.button("Create Schedule").clicked() {
                    let k = self.sched_kind;
                    let id = self.doc.new_id();
                    let base = format!("{} Schedule", k.label().trim_end_matches('s'));
                    let mut name = base.clone();
                    let mut n = 2;
                    while self.doc.views.iter().any(|v| v.name == name) {
                        name = format!("{} {}", base, n);
                        n += 1;
                    }
                    self.doc.views.push(View { id, kind: ViewKind::Schedule, name, sched_kind: Some(k), ..Default::default() });
                    self.open_view(id);
                    close = true;
                }
            }
            Dlg::PlaceView => {
                let sheet = self.active;
                let placed: Vec<Id> = self.doc.view(sheet).map(|v| v.placed.iter().map(|p| p.view).collect()).unwrap_or_default();
                ui.label("Click a view to put it on this sheet:");
                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                    let list: Vec<(Id, String)> = self.doc.views.iter().filter(|v| v.kind != ViewKind::Sheet).map(|v| (v.id, format!("{}: {}", v.kind.one(), v.name))).collect();
                    for (id, name) in list {
                        let already = placed.contains(&id);
                        if ui.add_enabled(!already, egui::Button::new(if already { format!("{}  (already on this sheet)", name) } else { name })).clicked() {
                            let (w, h) = self.doc.view(sheet).map(|v| crate::render::sheet_paper(&self.doc, v)).unwrap_or_else(|| crate::render::paper_size(u));
                            let pid = self.doc.new_id();
                            let n = placed.len() as f64;
                            if let Some(v) = self.doc.view_mut(sheet) {
                                v.placed.push(Placed { id: pid, view: id, pos: p2(w * 0.4 + n * mm(20.0), h * 0.5 - n * mm(20.0)), anchor: None, label: None });
                            }
                            self.sel = vec![pid];
                            self.status = "Placed. Drag the view to where it belongs on the sheet.".into();
                            close = true;
                        }
                    }
                });
            }
            Dlg::Warnings => {
                let list = self.doc.warnings();
                if list.is_empty() {
                    ui.label("There are no warnings in this project.");
                }
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    for (text, ids) in list {
                        ui.horizontal(|ui| {
                            if ui.button("Show").clicked() {
                                self.sel = ids.clone();
                                self.set_tool(Tool::Select);
                            }
                            ui.label(text);
                        });
                    }
                });
            }
            Dlg::Interference => {
                if self.clashes.is_empty() {
                    ui.label("No interferences were found.");
                } else {
                    ui.label(format!("{} interference(s) found:", self.clashes.len()));
                }
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    for (a, b, text) in self.clashes.clone() {
                        ui.horizontal(|ui| {
                            if ui.button("Show").clicked() {
                                self.sel = vec![a, b];
                                self.set_tool(Tool::Select);
                            }
                            ui.label(text);
                        });
                    }
                });
                if ui.button("Refresh").clicked() {
                    self.clashes = crate::render::interference(&self.doc);
                }
            }
            Dlg::Shortcuts => {
                ui.label("Type the two letters while the pointer is over the drawing.");
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    egui::Grid::new("keys_grid").num_columns(2).striped(true).show(ui, |ui| {
                        for (keys, id) in KEYS {
                            let label = TABS.iter().flat_map(|t| t.panels.iter()).flat_map(|p| p.btns.iter()).find(|b| b.id == *id).map(|b| b.label.to_string()).unwrap_or_else(|| id.replace('_', " "));
                            ui.label(RichText::new(*keys).monospace().strong());
                            ui.label(label);
                            ui.end_row();
                        }
                        for (keys, what) in [("Esc", "Cancel / back to Modify"), ("Enter", "Use a typed length, finish an outline"), ("Space", "Turn a component, flip a door"), ("Delete", "Delete the selection"), ("Ctrl+Z / Ctrl+Y", "Undo / Redo"), ("Ctrl+C / X / V", "Copy / Cut / Paste"), ("Ctrl+S / O / N", "Save / Open / New"), ("Ctrl+A", "Select everything in the view")] {
                            ui.label(RichText::new(keys).monospace().strong());
                            ui.label(what);
                            ui.end_row();
                        }
                    });
                });
            }
            Dlg::About => {
                // (the icon's picture is made once and kept by the window)
                let key = egui::Id::new("about icon");
                let kept: Option<egui::TextureHandle> = ui.ctx().data(|m| m.get_temp(key));
                let icon = kept.unwrap_or_else(|| {
                    let t = ui.ctx().load_texture("about icon", egui::ColorImage::from_rgba_unmultiplied([192, 192], &crate::icon::draw(192)), egui::TextureOptions::LINEAR);
                    ui.ctx().data_mut(|m| m.insert_temp(key, t.clone()));
                    t
                });
                ui.add(egui::Image::new(&icon).fit_to_exact_size(egui::vec2(96.0, 96.0)));
                ui.label(RichText::new("BIMCraft").heading());
                ui.label("A building design program made for you with Craft Anything.");
                ui.label("Walls, doors, windows, floors, roofs, stairs, rooms, levels, grids, dimensions,\ntags, schedules, sheets, ducts and pipes, with plans, elevations, sections and 3D.");
                ui.label(RichText::new("Projects are saved in BIMCraft's own file format. The original program's projects, templates and\nfamilies can be opened (levels, grids, straight walls, wall and stair types); they cannot be saved.").color(GREY_TEXT));
            }
            Dlg::Original => {
                ui.label(RichText::new(self.orig_title.clone()).strong());
                // the small picture the file carries of itself
                if self.orig_tex.is_none() {
                    if let Some(img) = self.orig_png.as_ref().and_then(|b| image::load_from_memory(b).ok()) {
                        let rgba = img.to_rgba8();
                        let size = [rgba.width() as usize, rgba.height() as usize];
                        if size[0] > 0 && size[1] > 0 && size[0] <= 4096 && size[1] <= 4096 {
                            let ci = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                            self.orig_tex = Some(ctx.load_texture("orig_preview", ci, egui::TextureOptions::LINEAR));
                        }
                    }
                    self.orig_png = None;
                }
                if let Some(t) = &self.orig_tex {
                    let s = t.size_vec2();
                    let k = (240.0 / s.x.max(1.0)).min(160.0 / s.y.max(1.0)).min(2.0);
                    ui.add(egui::Image::new((t.id(), s * k)));
                }
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    ui.set_max_width(560.0);
                    for l in &self.orig_lines {
                        ui.label(l);
                    }
                });
                if ui.button("Close").clicked() {
                    close = true;
                }
            }
            Dlg::Materials => {
                let mut names: Vec<String> = self.doc.types.iter().map(|t| t.material.clone()).filter(|m| !m.is_empty()).collect();
                names.sort();
                names.dedup();
                egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                    egui::Grid::new("mat_grid").num_columns(3).striped(true).show(ui, |ui| {
                        ui.label(RichText::new("Material").strong());
                        ui.label(RichText::new("Types").strong());
                        ui.label(RichText::new("Elements").strong());
                        ui.end_row();
                        for m in names {
                            let types: Vec<(Kind, String)> = self.doc.types.iter().filter(|t| t.material == m).map(|t| (t.kind, t.name.clone())).collect();
                            let elems = self.doc.elems.iter().filter(|e| types.iter().any(|(k, n)| e.kind == *k && &e.ty == n)).count();
                            ui.label(m);
                            ui.label(format!("{}", types.len()));
                            ui.label(format!("{}", elems));
                            ui.end_row();
                        }
                    });
                });
                ui.label(RichText::new("Change a type's material in Type Properties.").color(GREY_TEXT));
            }
            Dlg::SelectId => {
                ui.label("IDs (separate several with ; or spaces):");
                ui.add(egui::TextEdit::singleline(&mut self.text_buf).desired_width(240.0));
                if ui.button("Select").clicked() {
                    let ids: Vec<Id> = self.text_buf.split(|c: char| !c.is_ascii_digit()).filter_map(|t| t.parse::<Id>().ok()).filter(|i| self.exists(*i)).collect();
                    self.status = format!("Selected {} element(s).", ids.len());
                    self.sel = ids;
                    close = true;
                }
            }
            Dlg::Ids => {
                let text = self.sel.iter().map(|i| i.to_string()).collect::<Vec<_>>().join("; ");
                ui.label(if text.is_empty() { "Nothing is selected.".to_string() } else { text });
            }
            Dlg::Rename(id) => {
                ui.add(egui::TextEdit::singleline(&mut self.text_buf).desired_width(240.0));
                if ui.button("OK").clicked() && !self.text_buf.trim().is_empty() {
                    let name = self.text_buf.trim().to_string();
                    if let Some(v) = self.doc.view_mut(id) {
                        v.name = name;
                    }
                    close = true;
                }
            }
            Dlg::EditText(id) => {
                ui.add(egui::TextEdit::multiline(&mut self.text_buf).desired_rows(4).desired_width(300.0));
                if ui.button("OK").clicked() {
                    let text = self.text_buf.clone();
                    if let Some(e) = self.doc.get_mut(id) {
                        e.text = text;
                    }
                    close = true;
                }
            }
            Dlg::Discard(action) => {
                ui.label("This project has changes that are not saved.");
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        self.save(false);
                        if !self.dirty {
                            self.run_file_action(action);
                        }
                        close = true;
                    }
                    if ui.button("Don't Save").clicked() {
                        self.run_file_action(action);
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            }
            Dlg::More(t) => self.more_dialog(ui, t, &mut close),
            Dlg::Kit(t) => self.kit_dialog(ui, t, &mut close),
            Dlg::None => {}
        });
        if (!open || close) && self.dlg == dlg {
            self.dlg = Dlg::None;
        }
        if !matches!(dlg, Dlg::Discard(_)) {
            self.track_end(before, now);
        }
    }
}
