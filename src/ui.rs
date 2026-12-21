//! Everything around the drawing area: quick bar, ribbon, options bar, properties, project browser, dialogs.
use crate::app::*;
use crate::canvas::chainable;
use crate::catalog::{Btn, Size, KEYS, TABS};
use crate::geom::*;
use crate::model::*;
use crate::units::*;
use eframe::egui::{self, Color32, RichText, Stroke};

// The colours of the program's window in its two themes. The light ones and most of the dark
// ones are those of the original's own light and dark theme files (see MECHANICS.md).
static NIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Is the window dark right now?
pub fn night() -> bool {
    NIGHT.load(std::sync::atomic::Ordering::Relaxed)
}
/// One colour for the light window, one for the dark window.
pub fn pick(light: u32, dark: u32) -> Color32 {
    let c = if night() { dark } else { light };
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
/// Panels, then bands and bars, then thin lines, then stronger lines.
pub fn c1() -> Color32 {
    pick(0xEFEFEF, 0x3B4453)
}
pub fn c2() -> Color32 {
    pick(0xE1E1E1, 0x2E3440)
}
pub fn c3() -> Color32 {
    pick(0xBBBBBB, 0x596373)
}
pub fn c4() -> Color32 {
    pick(0xA6A6A6, 0x8691A1)
}
/// Menus and windows that open over the rest.
fn float() -> Color32 {
    pick(0xF7F7F7, 0x454F61)
}
pub fn widget() -> Color32 {
    pick(0xFEFEFE, 0x4E5A6E)
}
pub fn field() -> Color32 {
    pick(0xFEFEFE, 0x2E3440)
}
pub fn selected() -> Color32 {
    pick(0xCAE2F7, 0x416A86)
}
pub fn hover() -> Color32 {
    pick(0xD1EBFA, 0x566275)
}
pub fn hover2() -> Color32 {
    pick(0xC6E8F7, 0x616C7D)
}
pub fn focus() -> Color32 {
    pick(0x0160BF, 0x38ABDF)
}
pub fn halo() -> Color32 {
    pick(0x4195DB, 0x8691A1)
}
pub fn search_bg() -> Color32 {
    pick(0xF2F2F2, 0x424C5D)
}
/// Text, and text that steps back.
pub fn ink() -> Color32 {
    pick(0x000000, 0xF5F5F5)
}
pub fn grey_text() -> Color32 {
    pick(0x696969, 0xB7BFCA)
}
/// Greens of the original's "Modify | ..." tab and its ribbon, judged from a picture of its
/// light window; the dark pair is this program's own.
fn ctx_tab() -> Color32 {
    pick(0x9CCC65, 0x5C8A3A)
}
fn ctx_ribbon() -> Color32 {
    pick(0xE8F2DC, 0x414F45)
}

/// What the person wants the window to look like.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Look {
    /// as the computer is set, and changing along with it
    #[default]
    System,
    Light,
    Dark,
}
impl Look {
    pub const ALL: [(Look, &'static str, &'static str); 3] = [(Look::System, "Same as the System", "theme_system"), (Look::Light, "Light", "theme_light"), (Look::Dark, "Dark", "theme_dark")];
    pub fn name(self) -> &'static str {
        Look::ALL.iter().find(|l| l.0 == self).map(|l| l.1).unwrap_or("")
    }
}

fn style_of(base: &egui::Style, dark: bool) -> egui::Style {
    let was = NIGHT.swap(dark, std::sync::atomic::Ordering::Relaxed);
    let mut style = base.clone();
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = c1();
    v.window_fill = float();
    v.extreme_bg_color = field();
    v.faint_bg_color = search_bg();
    v.window_stroke = Stroke::new(1.0, c4());
    v.hyperlink_color = focus();
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c3());
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, ink());
    v.widgets.inactive.bg_fill = widget();
    v.widgets.inactive.weak_bg_fill = widget();
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, c3());
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, ink());
    v.widgets.hovered.bg_fill = hover();
    v.widgets.hovered.weak_bg_fill = hover();
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, halo());
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, ink());
    v.widgets.active.bg_fill = hover2();
    v.widgets.active.weak_bg_fill = hover2();
    v.widgets.active.bg_stroke = Stroke::new(1.0, focus());
    v.widgets.active.fg_stroke = Stroke::new(1.0, ink());
    v.widgets.open.bg_fill = selected();
    v.widgets.open.weak_bg_fill = selected();
    v.widgets.open.fg_stroke = Stroke::new(1.0, ink());
    v.selection.bg_fill = selected();
    v.selection.stroke = Stroke::new(1.0, ink());
    let round = egui::CornerRadius::same(3);
    v.widgets.noninteractive.corner_radius = round;
    v.widgets.inactive.corner_radius = round;
    v.widgets.hovered.corner_radius = round;
    v.widgets.active.corner_radius = round;
    v.widgets.open.corner_radius = round;
    // (BIMCraft's own windows are as round as the main window is on Linux)
    v.window_corner_radius = egui::CornerRadius::same(crate::frame::ROUND as u8);
    v.menu_corner_radius = egui::CornerRadius::same(5);
    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(7.0, 5.0);
    style.spacing.button_padding = egui::vec2(8.0, 3.0);
    style.spacing.interact_size.y = 21.0;
    style.spacing.menu_margin = egui::Margin::same(6);
    for (ts, size) in [(egui::TextStyle::Body, 13.0), (egui::TextStyle::Button, 13.0), (egui::TextStyle::Small, 11.0), (egui::TextStyle::Heading, 17.0), (egui::TextStyle::Monospace, 12.5)] {
        let family = match ts {
            egui::TextStyle::Monospace => egui::FontFamily::Monospace,
            egui::TextStyle::Heading => heavy(),
            _ => egui::FontFamily::Proportional,
        };
        style.text_styles.insert(ts, egui::FontId::new(size, family));
    }
    NIGHT.store(was, std::sync::atomic::Ordering::Relaxed);
    style
}

/// The heavier weight of the window's letters, for headings.
pub fn heavy() -> egui::FontFamily {
    egui::FontFamily::Name("Inter SemiBold".into())
}
/// The computer's own letters for everything in the window, as other programs there have them
/// (Windows: Segoe UI; macOS: San Francisco; Linux: the desktop's interface font), with Inter
/// for what they lack, and the fonts that were there before for the signs neither has.
/// (Inter's licence: assets/fonts/Inter-LICENSE.txt.)
fn fonts() -> egui::FontDefinitions {
    let mut f = egui::FontDefinitions::default();
    // Instrument Sans: one file of all weights, normal for text and semibold for headings;
    // then Inter, for the few signs it lacks (², ±, µ, ½)
    const INSTRUMENT: &[u8] = include_bytes!("../assets/fonts/InstrumentSans.ttf");
    // (8% above the size asked for: the window library draws letters that much smaller than
    // the one BIMCraft 0.8.0 was built with, and this keeps that size)
    let at = |weight: f32| egui::FontTweak { scale: 1.08, coords: egui::epaint::text::VariationCoords::new([(b"wght", weight)]), ..Default::default() };
    let font = |b: &'static [u8], tweak| std::sync::Arc::new(egui::FontData { tweak, ..egui::FontData::from_static(b) });
    f.font_data.insert("Instrument Sans".into(), font(INSTRUMENT, at(400.0)));
    f.font_data.insert("Instrument Sans SemiBold".into(), font(INSTRUMENT, at(600.0)));
    f.font_data.insert("Inter".into(), font(include_bytes!("../assets/fonts/Inter-Regular.ttf"), egui::FontTweak { scale: 1.08, ..Default::default() }));
    f.font_data.insert("Inter SemiBold".into(), font(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"), egui::FontTweak { scale: 1.08, ..Default::default() }));
    let mut usual = f.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    // then the computer's own letters for writing the built-in ones lack (Japanese, Chinese,
    // Korean, Arabic, Hebrew, Thai...), so names in projects from anywhere read as written
    for (name, data) in system_fonts() {
        f.font_data.insert(name.clone(), std::sync::Arc::new(egui::FontData { tweak: egui::FontTweak { scale: 1.08, ..Default::default() }, ..egui::FontData::from_owned(data) }));
        usual.push(name);
    }
    for (family, first, then) in [(egui::FontFamily::Proportional, "Instrument Sans", "Inter"), (heavy(), "Instrument Sans SemiBold", "Inter SemiBold")] {
        f.families.insert(family, [first.to_string(), then.to_string()].into_iter().chain(usual.clone()).collect());
    }
    if let Some(mono) = f.families.get_mut(&egui::FontFamily::Monospace) {
        mono.extend(usual.iter().filter(|n| n.starts_with("system ")).cloned());
    }
    f
}

/// The computer's own fonts for other writing: for each need, the first of these files that is
/// there (a font that is not found is left out, and its letters stay boxes).
fn system_fonts() -> Vec<(String, Vec<u8>)> {
    #[cfg(target_os = "windows")]
    let wanted: &[&[&str]] = &[
        &[r"C:\Windows\Fonts\YuGothM.ttc", r"C:\Windows\Fonts\meiryo.ttc", r"C:\Windows\Fonts\msgothic.ttc"],
        &[r"C:\Windows\Fonts\msyh.ttc", r"C:\Windows\Fonts\simsun.ttc"],
        &[r"C:\Windows\Fonts\malgun.ttf", r"C:\Windows\Fonts\gulim.ttc"],
        &[r"C:\Windows\Fonts\segoeui.ttf"],
        &[r"C:\Windows\Fonts\LeelawUI.ttf", r"C:\Windows\Fonts\tahoma.ttf"],
        &[r"C:\Windows\Fonts\Nirmala.ttc", r"C:\Windows\Fonts\Nirmala.ttf"],
    ];
    #[cfg(target_os = "macos")]
    let wanted: &[&[&str]] = &[
        &["/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc", "/System/Library/Fonts/Hiragino Sans GB.ttc"],
        &["/System/Library/Fonts/AppleSDGothicNeo.ttc"],
        &["/System/Library/Fonts/Supplemental/Arial Unicode.ttf", "/Library/Fonts/Arial Unicode.ttf"],
    ];
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let wanted: &[&[&str]] = &[
        &[
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/google-noto-sans-cjk-vf-fonts/NotoSansCJK-VF.ttc",
            "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
            "/usr/share/fonts/droid/DroidSansFallbackFull.ttf",
            "fc:ja",
        ],
        &["fc:ko"],
        &["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/dejavu/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"],
        &["fc:ar"],
        &["fc:he"],
        &["fc:th"],
        &["fc:hi"],
    ];
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for paths in wanted {
        for p in *paths {
            let path = match p.strip_prefix("fc:") {
                // (Linux: the font the desktop itself would use for that language)
                Some(lang) => match std::process::Command::new("fc-match").args(["-f", "%{file}", &format!(":lang={lang}")]).output() {
                    Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
                    _ => continue,
                },
                None => p.to_string(),
            };
            let lower = path.to_lowercase();
            if !(lower.ends_with(".ttf") || lower.ends_with(".otf") || lower.ends_with(".ttc")) {
                continue;
            }
            if !seen.insert(path.clone()) {
                break;
            }
            if let Ok(data) = std::fs::read(&path) {
                out.push((format!("system {path}"), data));
                break;
            }
        }
    }
    out
}

pub fn apply_theme(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    let base = (*ctx.global_style()).clone();
    ctx.set_style_of(egui::Theme::Light, style_of(&base, false));
    ctx.set_style_of(egui::Theme::Dark, style_of(&base, true));
    // (some systems do not say which they use: the window is light there)
    ctx.options_mut(|o| o.fallback_theme = egui::Theme::Light);
    #[cfg(target_os = "linux")]
    ask_desktop(ctx);
}

/// Linux desktops keep their light or dark setting in a place of their own, which the window
/// library does not read: ask for it in the background.
#[cfg(target_os = "linux")]
fn ask_desktop(ctx: &egui::Context) {
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let out = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "color-scheme"]).output();
        let Ok(out) = out else { return };
        let dark = String::from_utf8_lossy(&out.stdout).contains("dark");
        ctx.options_mut(|o| o.fallback_theme = if dark { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.request_repaint();
    });
}

/// Puts the chosen look on the window; called at the start of every picture, so that a change
/// of the computer's setting shows at once.
pub fn follow_theme(ctx: &egui::Context, look: Look) {
    let want = match look {
        Look::System => egui::ThemePreference::System,
        Look::Light => egui::ThemePreference::Light,
        Look::Dark => egui::ThemePreference::Dark,
    };
    if ctx.options(|o| o.theme_preference) != want {
        ctx.set_theme(want);
    }
    // the window's own title bar goes along
    let title = egui::Id::new("title bar look");
    if ctx.data(|d| d.get_temp::<Look>(title)) != Some(look) {
        ctx.data_mut(|d| d.insert_temp(title, look));
        ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(match look {
            Look::System => egui::SystemTheme::SystemDefault,
            Look::Light => egui::SystemTheme::Light,
            Look::Dark => egui::SystemTheme::Dark,
        }));
    }
    #[cfg(target_os = "linux")]
    if look == Look::System && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true)))) {
        ask_desktop(ctx);
    }
    NIGHT.store(ctx.theme() == egui::Theme::Dark, std::sync::atomic::Ordering::Relaxed);
}

// Is the paper of the drawings dark? (It can differ from the window.)
static PAPER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn dark_paper() -> bool {
    PAPER.load(std::sync::atomic::Ordering::Relaxed)
}
/// Sets the paper as chosen; true when that changed it.
pub fn follow_paper(paper: Look) -> bool {
    let dark = match paper {
        Look::System => night(),
        l => l == Look::Dark,
    };
    PAPER.swap(dark, std::sync::atomic::Ordering::Relaxed) != dark
}

/// Letter size and room around every item of a menu. Called first inside each menu.
pub fn roomy(ui: &mut egui::Ui) {
    let s = ui.style_mut();
    s.spacing.button_padding = egui::vec2(14.0, 7.0);
    s.spacing.item_spacing = egui::vec2(10.0, 2.0);
    s.spacing.interact_size.y = 30.0;
    for ts in [egui::TextStyle::Button, egui::TextStyle::Body] {
        s.text_styles.insert(ts, egui::FontId::proportional(14.5));
    }
    ui.set_min_width(210.0);
}

/// A list that opens below a button (as the window library's older versions had it).
pub fn popup_below<R>(ui: &egui::Ui, id: egui::Id, under: &egui::Response, close: egui::PopupCloseBehavior, add: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    popup_at(ui, id, under, egui::RectAlign::BOTTOM_START, close, add)
}
/// A list that opens above a button.
pub fn popup_above<R>(ui: &egui::Ui, id: egui::Id, over: &egui::Response, close: egui::PopupCloseBehavior, add: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    popup_at(ui, id, over, egui::RectAlign::TOP_START, close, add)
}
fn popup_at<R>(ui: &egui::Ui, id: egui::Id, by: &egui::Response, align: egui::RectAlign, close: egui::PopupCloseBehavior, add: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    let _ = ui;
    egui::Popup::from_response(by).id(id).open_memory(None).align(align).close_behavior(close).width(by.rect.width()).show(add).map(|r| r.inner)
}

fn bar(fill: Color32) -> egui::Frame {
    egui::Frame::NONE.fill(fill).inner_margin(egui::Margin::symmetric(6, 1)).stroke(Stroke::new(1.0, c3()))
}

/// The picture of a kind of element, as its ribbon button has it (None: several kinds).
fn kind_picture(k: Option<Kind>) -> &'static str {
    let Some(k) = k else { return "sel_sets" };
    match k {
        Kind::Wall => "wall",
        Kind::CurtainWall => "curtain_grid",
        Kind::Door => "door",
        Kind::Window => "window",
        Kind::Floor => "floor",
        Kind::Roof => "roof",
        Kind::Ceiling => "ceiling",
        Kind::Column => "column",
        Kind::StructColumn => "struct_column",
        Kind::Beam => "beam",
        Kind::Brace => "brace",
        Kind::Foundation => "found_isolated",
        Kind::WallFooting => "found_wall",
        Kind::Stair => "stair",
        Kind::Ramp => "ramp",
        Kind::Railing => "railing",
        Kind::Room => "room",
        Kind::RoomSep => "room_sep",
        Kind::Plumbing => "plumbing_fixture",
        Kind::MechEquip => "mech_equipment",
        Kind::AirTerminal => "air_terminal",
        Kind::Sprinkler => "sprinkler",
        Kind::Light => "light_fixture",
        Kind::ElecFixture => "dev_control",
        Kind::ElecEquip => "elec_equipment",
        Kind::Duct => "duct",
        Kind::Pipe => "pipe",
        Kind::CableTray => "cable_tray",
        Kind::Conduit => "conduit",
        Kind::Shaft => "shaft",
        Kind::Topo => "toposolid",
        Kind::PropertyLine => "property_line",
        Kind::SiteComp => "site_component",
        Kind::ModelLine => "model_line",
        Kind::ModelText => "model_text",
        Kind::RefPlane => "ref_plane",
        Kind::SectionMark => "section",
        Kind::Text => "text",
        Kind::DetailLine => "detail_line",
        Kind::Dim => "dim_aligned",
        Kind::AngDim => "dim_angular",
        Kind::SpotElev => "spot_elev",
        Kind::Tag => "tag",
        Kind::Region => "filled_region",
        Kind::Cloud => "rev_cloud",
        Kind::Mass => "place_mass",
        Kind::Rebar => "rebar",
        Kind::RebarArea => "area_rebar",
        Kind::Steel => "steel_plate",
        Kind::Fitting => "duct_fit",
        Kind::Space => "space",
        Kind::SpaceSep => "space_sep",
        Kind::Area => "area",
        Kind::AreaLine => "area_line",
        Kind::PointLoad | Kind::LineLoad | Kind::AreaLoad => "load_point",
        Kind::Support => "support",
        Kind::AnaMember => "ana_member",
        Kind::AnaPanel => "ana_panel",
        Kind::Decal => "decal",
        _ => "component",
    }
}
/// The picture of a kind of view, for the box at the top of the Properties pane.
fn view_picture(k: ViewKind) -> &'static str {
    match k {
        ViewKind::ThreeD => "view3d",
        ViewKind::Elevation => "new_elevation",
        ViewKind::Section => "section",
        ViewKind::Schedule => "schedule",
        ViewKind::Sheet => "new_sheet",
        ViewKind::Legend => "legend",
        ViewKind::Drafting => "drafting_view",
        _ => "plan_view",
    }
}
/// The box at the top of the Properties pane, as in the original: a large picture, the family
/// and type names, and (where there are types to pick) the list of types.
fn type_box(ui: &mut egui::Ui, picture: &str, family: &str, ty: &str, names: &[String], pick_ty: &mut String) {
    let w = ui.available_width() - 6.0;
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 66.0), if names.is_empty() { egui::Sense::hover() } else { egui::Sense::click() });
    let p = ui.painter();
    p.rect(r, 2.0, if resp.hovered() { hover() } else { c2() }, Stroke::new(1.0, c3()), egui::StrokeKind::Middle);
    let pic = egui::Rect::from_min_size(r.min + egui::vec2(4.0, 4.0), egui::vec2(58.0, 58.0));
    p.rect(pic, 1.0, c1(), Stroke::new(1.0, c3()), egui::StrokeKind::Middle);
    icon(p, pic.shrink(12.0), picture, family);
    let left = pic.right() + 8.0;
    let room = (r.right() - 20.0 - left).max(20.0);
    let font = egui::FontId::proportional(12.5);
    let rows: Vec<&str> = [family, ty].into_iter().filter(|t| !t.is_empty()).collect();
    let mut y = r.center().y - rows.len() as f32 * 8.0;
    for (i, t) in rows.iter().enumerate() {
        let g = p.layout(t.to_string(), if i == 1 { egui::FontId::proportional(12.5) } else { font.clone() }, ink(), room);
        let g = if g.rows.len() > 1 { p.layout_no_wrap(t.to_string(), font.clone(), ink()) } else { g };
        p.with_clip_rect(egui::Rect::from_min_max(egui::pos2(left, r.top()), egui::pos2(left + room, r.bottom()))).galley(egui::pos2(left, y), g, ink());
        y += 16.0;
    }
    if !names.is_empty() {
        let c = egui::pos2(r.right() - 11.0, r.center().y);
        p.add(egui::Shape::convex_polygon(vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(4.0, -2.0), c + egui::vec2(0.0, 3.0)], ink(), Stroke::NONE));
        let pid = ui.make_persistent_id("type box list");
        if resp.clicked() {
            egui::Popup::toggle_id(ui.ctx(), pid);
        }
        crate::ui::popup_below(ui, pid, &resp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_min_width(w - 8.0);
            ui.label(RichText::new(family).strong());
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for n in names {
                    ui.selectable_value(pick_ty, n.clone(), format!("   {n}"));
                }
            });
        });
    }
    ui.add_space(3.0);
}
/// The row under the type box when there is nothing to pick: what is shown, and Edit Type (unused).
fn shown_row(ui: &mut egui::Ui, shown: &str) {
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 24.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.add_space(4.0);
        let _ = picture_button(ui, false, "type_props", "Edit Type");
        egui::ComboBox::from_id_salt("prop_kind").width((ui.available_width() - 14.0).max(60.0)).truncate().selected_text(shown).show_ui(ui, |_| {});
    });
    ui.add_space(2.0);
}
/// A button with a small picture before its name.
fn picture_button(ui: &mut egui::Ui, enabled: bool, picture: &str, label: &str) -> egui::Response {
    let r = ui.add_enabled(enabled, egui::Button::new(format!("      {label}")));
    let pic = egui::Rect::from_center_size(egui::pos2(r.rect.left() + 13.0, r.rect.center().y), egui::vec2(14.0, 14.0));
    if enabled {
        icon(ui.painter(), pic, picture, label);
    } else {
        let mut faded = ui.painter().clone();
        faded.set_opacity(0.4);
        icon(&faded, pic, picture, label);
    }
    r
}
/// A small picture button of the row under the drawing; drawn pressed while `on`.
fn bar_picture(ui: &mut egui::Ui, id: &str, tip: &str, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(26.0, 24.0), egui::Sense::click());
    if on {
        ui.painter().rect(r, 2.0, selected(), Stroke::new(1.0, focus()), egui::StrokeKind::Middle);
    } else if resp.hovered() {
        ui.painter().rect(r, 2.0, hover(), Stroke::new(1.0, halo()), egui::StrokeKind::Middle);
    }
    crate::icons::draw(ui.painter(), egui::Rect::from_center_size(r.center(), egui::vec2(17.0, 17.0)), id);
    resp.on_hover_text(tip)
}
/// The list a button of the row under the drawing opens, above it.
fn bar_list(ui: &mut egui::Ui, r: &egui::Response, id: &str, list: impl FnOnce(&mut egui::Ui)) {
    let pid = ui.make_persistent_id(("bar list", id));
    if r.clicked() {
        egui::Popup::toggle_id(ui.ctx(), pid);
    }
    crate::ui::popup_above(ui, pid, r, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(150.0);
        roomy(ui);
        list(ui);
    });
}

pub fn len_edit(ui: &mut egui::Ui, v: &mut f64, u: UnitSys) -> egui::Response {
    let speed = if u == UnitSys::Metric { mm(10.0) } else { 1.0 / 12.0 };
    ui.add(egui::DragValue::new(v).speed(speed).custom_formatter(move |x, _| fmt_len(x, u)).custom_parser(move |s| parse_len(s, u)))
}
// ---------- the order of the Properties pane's rows ----------
// As in the original, the rows show in their groups, or by name from A to Z or from Z to A. The
// rows are drawn by many small functions; in an order by name each of them asks `want` whether
// its row is the one to draw now, and the list is drawn once for each name (see `rows_in_order`).
thread_local! {
    /// 0: every row as it comes; 1: only note the names; 2: only the row named `.1`
    static ROWS: std::cell::RefCell<(u8, String, Vec<String>)> = const { std::cell::RefCell::new((0, String::new(), Vec::new())) };
}
/// Whether the row with this name is drawn now.
fn want(label: &str) -> bool {
    ROWS.with(|r| {
        let mut r = r.borrow_mut();
        match r.0 {
            0 => true,
            1 => {
                r.2.push(label.to_string());
                false
            }
            _ => r.1 == label,
        }
    })
}
/// Whether one of these rows can be drawn now: false only while another row is being drawn
/// in an order by name, so that costly values are worked out once.
fn may_want(labels: &[&str]) -> bool {
    ROWS.with(|r| {
        let r = r.borrow();
        r.0 != 2 || labels.contains(&r.1.as_str())
    })
}
/// Draws the rows `body` gives in the order chosen: 0 in their groups, 1 from A to Z, 2 from Z to A.
fn rows_in_order(ui: &mut egui::Ui, order: u8, mut body: impl FnMut(&mut egui::Ui)) {
    if order == 0 {
        body(ui);
        return;
    }
    ROWS.with(|r| *r.borrow_mut() = (1, String::new(), Vec::new()));
    body(ui);
    let mut names = ROWS.with(|r| std::mem::take(&mut r.borrow_mut().2));
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    if order == 2 {
        names.reverse();
    }
    for n in names {
        ROWS.with(|r| *r.borrow_mut() = (2, n, Vec::new()));
        body(ui);
    }
    ROWS.with(|r| *r.borrow_mut() = (0, String::new(), Vec::new()));
}
fn sect(ui: &mut egui::Ui, name: &str) {
    // (no groups in an order by name)
    if ROWS.with(|r| r.borrow().0 != 0) {
        return;
    }
    // a grey band across the panel, like a group heading
    let top = ui.cursor().top();
    let clip = ui.clip_rect();
    ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(clip.left(), top - 1.0), egui::pos2(clip.right(), top + 20.0)), 0.0, c2());
    ui.label(RichText::new(name).strong().color(pick(0x1E1E1E, 0xF5F5F5)));
    ui.label("");
    ui.end_row();
}
fn ro(ui: &mut egui::Ui, label: &str, val: String) {
    if !want(label) {
        return;
    }
    ui.label(label);
    ui.label(RichText::new(val).color(grey_text()));
    ui.end_row();
}
fn len_row(ui: &mut egui::Ui, label: &str, v: &mut f64, u: UnitSys) {
    if !want(label) {
        return;
    }
    ui.label(label);
    len_edit(ui, v, u);
    ui.end_row();
}
fn text_row(ui: &mut egui::Ui, label: &str, s: &mut String) {
    if !want(label) {
        return;
    }
    ui.label(label);
    ui.add(egui::TextEdit::singleline(s).desired_width(130.0));
    ui.end_row();
}
fn check_row(ui: &mut egui::Ui, label: &str, b: &mut bool) {
    if !want(label) {
        return;
    }
    ui.label(label);
    ui.checkbox(b, "");
    ui.end_row();
}
fn deg_row(ui: &mut egui::Ui, label: &str, rad: &mut f64) {
    if !want(label) {
        return;
    }
    ui.label(label);
    let mut d = rad.to_degrees();
    if ui.add(egui::DragValue::new(&mut d).speed(1.0).suffix("°")).changed() {
        *rad = d.to_radians();
    }
    ui.end_row();
}
fn level_row(ui: &mut egui::Ui, label: &str, doc: &Doc, id: &mut Id) {
    if !want(label) {
        return;
    }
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
    if phases.is_empty() || !want(label) {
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
    if !want(label) {
        return;
    }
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
        // (words from the file are changed only where the element has that kind of value)
        for (p, q) in a.params.iter().zip(&b.params).filter(|(p, q)| p.0 == q.0 && p.1 != q.1) {
            if let Some(w) = x.params.iter_mut().find(|w| w.0 == p.0) {
                w.1 = q.1.clone();
            }
        }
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
            // (a wall that leans: 0 stands upright, more leans to its outer side)
            let mut lean = e.num(crate::lean::ANGLE, 0.0);
            if want(crate::lean::ANGLE) {
                ui.label(crate::lean::ANGLE);
                if ui.add(egui::DragValue::new(&mut lean).speed(0.5).range(-crate::lean::MOST..=crate::lean::MOST).suffix("°")).on_hover_text("0 stands upright; more leans the wall over to its outer side, less than 0 to its inner side.").changed() {
                    e.set_prop(crate::lean::ANGLE, format!("{}", (lean * 100.0).round() / 100.0));
                }
                ui.end_row();
            }
            sect(ui, "Structural");
            check_row(ui, "Structural", &mut e.structural);
            sect(ui, "Dimensions");
            ro(ui, "Length", fmt_len(doc.length(e), u));
            ro(ui, "Height", fmt_len(z1 - z0, u));
            ro(ui, "Width", fmt_len(e.w, u));
            ro(ui, "Area", if may_want(&["Area"]) { doc.area_text(doc.area(e)) } else { String::new() });
            ro(ui, "Volume", if may_want(&["Volume"]) { fmt_vol(doc.volume(e), u) } else { String::new() });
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
            if doc.family_of(e).is_some() {
                ro(ui, "Width", fmt_len(w, u));
                ro(ui, "Height", fmt_len(h, u));
            } else {
                len_row(ui, "Width", &mut w, u);
                len_row(ui, "Height", &mut h, u);
            }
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
                let mut own = crate::roof::own_slopes(e);
                let was = own.clone();
                for (i, s) in own.iter_mut() {
                    deg_row(ui, &format!("Slope of Side {}", *i + 1), s);
                }
                if own != was {
                    crate::roof::set_own_slopes(e, &own);
                }
            }
            len_row(ui, if k == Shaft { "Height" } else { "Thickness" }, &mut e.h, u);
            ro(ui, "Perimeter", fmt_len(poly_perimeter(&e.pts), u));
            ro(ui, "Area", if may_want(&["Area"]) { doc.area_text(doc.area(e)) } else { String::new() });
            if k != Shaft {
                ro(ui, "Volume", if may_want(&["Volume"]) { fmt_vol(doc.volume(e), u) } else { String::new() });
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
            ro(ui, "Volume", if may_want(&["Volume"]) { fmt_vol(doc.volume(e), u) } else { String::new() });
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
            ro(ui, "Volume", if may_want(&["Volume"]) { fmt_vol(doc.volume(e), u) } else { String::new() });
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
            ro(ui, "Volume", if may_want(&["Volume"]) { fmt_vol(doc.volume(e), u) } else { String::new() });
        }
        Stair if e.steps.is_some() => {
            let s = e.steps.clone().unwrap_or_default();
            let len = |v: f64| if v > 1e-6 { fmt_len(v, u) } else { "-".to_string() };
            sect(ui, "Constraints");
            ro(ui, "Stair Type", s.ty.clone());
            ro(ui, "Base Level", s.base.clone());
            ro(ui, "Top Level", s.top.clone());
            ro(ui, "Stair Height", len(s.height));
            sect(ui, "Dimensions");
            ro(ui, "Number of Risers", format!("{}", s.risers));
            ro(ui, "Actual Riser Height", len(s.riser));
            ro(ui, "Actual Tread Depth", len(s.tread));
            if s.run_width > 1e-6 {
                ro(ui, "Risers in This Run", format!("{}", s.run_risers));
                ro(ui, "Actual Run Width", len(s.run_width));
            }
            sect(ui, "Rules of the Type");
            ro(ui, "Maximum Riser Height", len(s.max_riser));
            ro(ui, "Minimum Tread Depth", len(s.min_tread));
            ro(ui, "Minimum Run Width", len(s.min_width));
            if s.rule[3] > 1e-6 {
                let sum = s.rule[0] * s.riser + s.rule[1] * s.tread;
                let fits = if sum < s.rule[2] - 1e-4 || sum > s.rule[3] + 1e-4 { "outside" } else { "within" };
                ro(ui, "Comfort Rule", format!("{} risers + {} tread: {}", s.rule[0], s.rule[1], fmt_len(sum, u)));
                ro(ui, "Allowed by the Rule", format!("{} to {} ({fits})", fmt_len(s.rule[2], u), fmt_len(s.rule[3], u)));
            }
        }
        Stair if e.shape.is_some() => {
            let (z0, z1) = doc.z_range(e);
            sect(ui, "Constraints");
            level_row(ui, "Base Level", doc, &mut e.level);
            sect(ui, "Dimensions");
            ro(ui, "Height", fmt_len(z1 - z0, u));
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
            ro(ui, if e.pts.len() > 2 { "Length Along the Middle" } else { "Run Length" }, fmt_len(doc.length(e), u));
            ro(ui, "Stair Height", fmt_len(c.height, u));
            if crate::stairs::is_round(e) {
                let mut r = e.pts[0].dist(e.pts[1]);
                let was = r;
                len_row(ui, "Radius to the Middle", &mut r, u);
                if (r - was).abs() > 1e-9 && was > 1e-6 {
                    // the centre stays; the first step moves out or in
                    let by = (e.pts[0] - e.pts[1]).norm() * (r.max(e.w * 0.5 + mm(50.0)) - was);
                    e.pts[0] = e.pts[0] + by;
                    e.pts[2] = e.pts[2] + by;
                }
                ro(ui, "Turns By", format!("{:.0}°", (c.run / e.pts[0].dist(e.pts[1]).max(1e-6)).to_degrees()));
                let mut left = (e.pts[0] - e.pts[1]).cross(e.pts[2] - e.pts[0]) > 0.0;
                let was = left;
                check_row(ui, "Turns to the Left", &mut left);
                if left != was {
                    e.pts[2] = e.pts[0] * 2.0 - e.pts[2];
                }
            } else if e.pts.len() > 2 && want("At the Turns") {
                ui.label("At the Turns");
                let mut now = if e.prop("Turns") == "Winders" { "Winders" } else { "Landing" }.to_string();
                let was = now.clone();
                egui::ComboBox::from_id_salt("stair_turns").width(120.0).selected_text(now.clone()).show_ui(ui, |ui| {
                    for n in ["Landing", "Winders"] {
                        ui.selectable_value(&mut now, n.to_string(), n);
                    }
                });
                if now != was {
                    e.set_prop("Turns", &now);
                }
                ui.end_row();
            }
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
            if let Some(r) = e.rail.clone() {
                sect(ui, "Railing Type");
                ro(ui, "Type in the File", r.ty.clone());
                ro(ui, "Top Rail Height", fmt_len(r.height, u));
                if !r.rails.is_empty() {
                    ro(ui, "Other Rails", format!("{} at {}", r.rails.len(), r.rails.iter().map(|h| fmt_len(*h, u)).collect::<Vec<_>>().join(", ")));
                }
            }
        }
        Room => {
            sect(ui, "Constraints");
            level_row(ui, "Level", doc, &mut e.level);
            sect(ui, "Dimensions");
            let size = if may_want(&["Area", "Perimeter"]) { doc.room_size(e) } else { None };
            ro(ui, "Area", size.map(|s| doc.area_text(s.0)).unwrap_or_else(|| "Not Enclosed".into()));
            ro(ui, "Perimeter", size.map(|s| fmt_len(s.1, u)).unwrap_or_else(|| "-".into()));
            ro(ui, "Volume", if may_want(&["Volume"]) { fmt_vol(doc.volume(e), u) } else { String::new() });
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
            if want("Text") {
                ui.label("Text");
                ui.add(egui::TextEdit::multiline(&mut e.text).desired_rows(2).desired_width(130.0));
                ui.end_row();
            }
            len_row(ui, if k == Text { "Text Size (on paper)" } else { "Text Height" }, &mut e.h, u);
            deg_row(ui, "Rotation", &mut e.rot);
        }
        Dim | AngDim | RadDim => {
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
            if doc.family_of(e).is_some() {
                ro(ui, "Width", fmt_len(e.w, u));
                ro(ui, "Depth", fmt_len(e.d, u));
                ro(ui, "Height", fmt_len(e.h, u));
            } else {
                len_row(ui, "Width", &mut e.w, u);
                len_row(ui, "Depth", &mut e.d, u);
                len_row(ui, "Height", &mut e.h, u);
            }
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
    const QUIET: &[&str] = &["Cut by", "Joined", "Not Joined", "In Parts", "Link", "Picture", "Profile Points", "Copied From", "Locked", "Equal", "Turns"];
    let ticks: Vec<String> = doc.family_of(e).map(|(f, _)| f.params.iter().filter(|p| p.each && p.what == crate::family::What::YesNo).map(|p| p.name.clone()).collect()).unwrap_or_default();
    let mut own: Vec<(String, bool, Vec<String>)> = doc.table("Project Parameters").into_iter().filter(|r| r.len() > 2 && !r[0].trim().is_empty() && !k.is_anno() && (r[2].trim().is_empty() || r[2].eq_ignore_ascii_case(k.label()))).map(|r| (r[0].clone(), r[1].starts_with("Yes"), vec![])).collect();
    for n in e.props.keys().filter(|n| !QUIET.contains(&n.as_str())) {
        if !own.iter().any(|o| o.0 == *n) {
            let list = match n.as_str() {
                "Load Case" => doc.table("Load Cases").into_iter().map(|r| r[0].clone()).collect(),
                "Workset" => doc.table("Worksets").into_iter().map(|r| r[0].clone()).collect(),
                "Mullions" => ["All", "Border only", "None"].map(String::from).to_vec(),
                _ => vec![],
            };
            own.push((n.clone(), ticks.contains(n), list));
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
                if !want(&name) {
                    continue;
                }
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
        if e.params.iter().any(|(id, _)| names.contains_key(id)) {
            sect(ui, "From the File");
            for (id, text) in e.params.iter_mut() {
                let Some(name) = names.get(id) else { continue };
                // (a room's words are its own and can be changed; its heights and limits are
                // worked out, and other things share words with their type)
                if k == Room && !(-1006925..=-1006920).contains(id) {
                    text_row(ui, name, text);
                } else {
                    ro(ui, name, text.clone());
                }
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
const STYLE: [&str; 5] = ["Wireframe", "Hidden Line", "Shaded", "Consistent Colors", "Realistic"];

pub const QAT: &[(&str, &str, &str)] = &[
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
        ui.close();
    }
}

fn arc_pts(c: egui::Pos2, r: f32, a0: f32, a1: f32) -> Vec<egui::Pos2> {
    (0..=16).map(|i| a0 + (a1 - a0) * i as f32 / 16.0).map(|a| egui::pos2(c.x + r * a.cos(), c.y + r * a.sin())).collect()
}

/// Draws the picture a button shares with another one; true when there is one.
pub fn icon_drawn(p: &egui::Painter, r: egui::Rect, id: &str) -> bool {
    icon(p, r, id, "");
    true
}

/// Small drawn pictures for the ribbon buttons (original artwork, made of simple shapes).
pub fn icon(p: &egui::Painter, r: egui::Rect, id: &str, label: &str) {
    let ink = pick(0x464646, 0xDDE3EA);
    let blue = pick(0x2878BE, 0x6BBDF2);
    let pale = pick(0xCDE1F0, 0x4C7492);
    let sand = pick(0xE4D0A5, 0x94794A);
    let grey = pick(0xAAAAAC, 0x7C8899);
    let paper = pick(0xFFFFFF, 0x55617A);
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
            p.rect(bx((0.06, 0.2), (0.94, 0.8)), 0.0, if id == "wall" { sand } else { grey }, s, egui::StrokeKind::Middle);
            line((0.06, 0.5), (0.94, 0.5), s);
            for x in [0.35, 0.65] {
                line((x, 0.2), (x, 0.5), s);
            }
            for x in [0.2, 0.5, 0.8] {
                line((x, 0.5), (x, 0.8), s);
            }
        }
        "door" => {
            p.rect(bx((0.26, 0.06), (0.74, 0.94)), 0.0, sand, s, egui::StrokeKind::Middle);
            p.circle_filled(q(0.64, 0.52), 1.7, ink);
        }
        "window" => {
            p.rect(bx((0.1, 0.14), (0.9, 0.86)), 0.0, pale, s, egui::StrokeKind::Middle);
            line((0.5, 0.14), (0.5, 0.86), s);
            line((0.1, 0.5), (0.9, 0.5), s);
        }
        "curtain_wall" => {
            p.rect(bx((0.08, 0.1), (0.92, 0.9)), 0.0, pale, s, egui::StrokeKind::Middle);
            for t in [0.36, 0.64] {
                line((t, 0.1), (t, 0.9), sb);
                line((0.08, t), (0.92, t), sb);
            }
        }
        "floor" | "struct_floor" | "found_slab" | "toposolid" | "ceiling" | "shaft" => {
            let fill = match id {
                "ceiling" => pale,
                "toposolid" => pick(0xA0C382, 0x5F8A45),
                "floor" => sand,
                "shaft" => paper,
                _ => grey,
            };
            poly(&[(0.03, 0.72), (0.3, 0.28), (0.97, 0.28), (0.7, 0.72)], fill, s);
            if id == "ceiling" || id == "shaft" {
                line((0.25, 0.5), (0.83, 0.5), s);
                line((0.37, 0.72), (0.63, 0.28), s);
            }
        }
        "roof" => {
            p.rect(bx((0.2, 0.52), (0.8, 0.92)), 0.0, paper, s, egui::StrokeKind::Middle);
            poly(&[(0.03, 0.55), (0.5, 0.1), (0.97, 0.55)], pick(0xBE6E5A, 0xA65B48), s);
        }
        "column" | "struct_column" | "found_isolated" => {
            p.rect(bx((0.37, 0.14), (0.63, 0.86)), 0.0, grey, s, egui::StrokeKind::Middle);
            p.rect(bx((0.24, 0.06), (0.76, 0.16)), 0.0, grey, s, egui::StrokeKind::Middle);
            p.rect(bx((0.24, 0.84), (0.76, 0.94)), 0.0, grey, s, egui::StrokeKind::Middle);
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
            p.rect(bx((0.1, 0.14), (0.9, 0.86)), 0.0, paper, s, egui::StrokeKind::Middle);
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
            poly(&[(0.06, 0.5), (0.32, 0.22), (0.94, 0.22), (0.94, 0.78), (0.32, 0.78)], paper, s);
            p.circle_stroke(q(0.34, 0.5), rad * 0.07, sb);
        }
        "beam" => {
            p.rect(bx((0.04, 0.38), (0.96, 0.62)), 0.0, grey, s, egui::StrokeKind::Middle);
            line((0.04, 0.44), (0.96, 0.44), s);
            line((0.04, 0.56), (0.96, 0.56), s);
        }
        "brace" => {
            line((0.12, 0.08), (0.12, 0.92), s);
            line((0.88, 0.08), (0.88, 0.92), s);
            line((0.12, 0.9), (0.88, 0.1), Stroke::new(2.4, blue));
        }
        "duct" | "cable_tray" => {
            p.rect(bx((0.04, 0.34), (0.96, 0.66)), 0.0, if id == "duct" { pale } else { pick(0xF0D796, 0x8F7636) }, s, egui::StrokeKind::Middle);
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
            p.rect(bx((0.1, 0.1), (0.62, 0.62)), 0.0, paper, s, egui::StrokeKind::Middle);
            p.rect(bx((0.38, 0.38), (0.9, 0.9)), 0.0, if id.starts_with("paste") { sand } else { pale }, sb, egui::StrokeKind::Middle);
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
                p.rect(bx((x, 0.38), (x + 0.24, 0.62)), 0.0, pale, s, egui::StrokeKind::Middle);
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
            p.rect(bx((0.45, 0.3), (0.85, 0.7)), 0.0, pale, s, egui::StrokeKind::Middle);
            line((0.45, 0.5), (0.24, 0.5), s);
        }
        "delete" => {
            let red = Stroke::new(2.4, pick(0xC83232, 0xF07070));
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
            poly(&[(0.1, 0.4), (0.5, 0.6), (0.5, 0.92), (0.1, 0.7)], paper, s);
            poly(&[(0.5, 0.6), (0.9, 0.4), (0.9, 0.7), (0.5, 0.92)], grey, s);
        }
        "new_sheet" | "place_view" | "drafting_view" | "legend" | "plan_view" => {
            p.rect(bx((0.14, 0.08), (0.86, 0.92)), 0.0, paper, s, egui::StrokeKind::Middle);
            match id {
                "place_view" => {
                    p.rect_stroke(bx((0.26, 0.24), (0.74, 0.6)), 0.0, sb, egui::StrokeKind::Middle);
                }
                "plan_view" => {
                    path(&[(0.28, 0.3), (0.72, 0.3), (0.72, 0.7), (0.28, 0.7), (0.28, 0.3)], sb);
                    line((0.5, 0.3), (0.5, 0.55), sb);
                }
                "legend" => {
                    for y in [0.3, 0.5, 0.7] {
                        p.rect(bx((0.26, y - 0.06), (0.4, y + 0.06)), 0.0, pale, s, egui::StrokeKind::Middle);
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
            p.rect(bx((0.08, 0.14), (0.92, 0.86)), 0.0, paper, s, egui::StrokeKind::Middle);
            p.rect(bx((0.08, 0.14), (0.92, 0.32)), 0.0, pale, s, egui::StrokeKind::Middle);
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
        "modify" => poly(&[(0.25, 0.08), (0.25, 0.82), (0.44, 0.64), (0.75, 0.62)], paper, Stroke::new(1.5, ink)),
        "new" => {
            poly(&[(0.24, 0.08), (0.6, 0.08), (0.78, 0.26), (0.78, 0.92), (0.24, 0.92)], paper, s);
            path(&[(0.6, 0.08), (0.6, 0.26), (0.78, 0.26)], s);
        }
        "open" => {
            p.rect(bx((0.08, 0.22), (0.46, 0.5)), 1.0, sand, s, egui::StrokeKind::Middle);
            p.rect(bx((0.08, 0.36), (0.92, 0.84)), 1.0, sand, s, egui::StrokeKind::Middle);
        }
        "save" => {
            p.rect(bx((0.12, 0.12), (0.88, 0.88)), 1.5, blue, s, egui::StrokeKind::Middle);
            p.rect_filled(bx((0.3, 0.14), (0.7, 0.4)), 0.0, paper);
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
            p.rect(bx((0.08, 0.1), (0.66, 0.6)), 1.0, paper, Stroke::new(1.0, grey), egui::StrokeKind::Middle);
            p.rect(bx((0.3, 0.36), (0.92, 0.9)), 1.0, paper, s, egui::StrokeKind::Middle);
            line((0.5, 0.52), (0.72, 0.76), Stroke::new(1.4, pick(0xC83C32, 0xF07070)));
            line((0.72, 0.52), (0.5, 0.76), Stroke::new(1.4, pick(0xC83C32, 0xF07070)));
        }
        "warnings" => {
            poly(&[(0.5, 0.1), (0.94, 0.88), (0.06, 0.88)], pick(0xFAD75A, 0xA98215), s);
            line((0.5, 0.38), (0.5, 0.64), Stroke::new(2.0, ink));
            p.circle_filled(q(0.5, 0.76), 1.4, ink);
        }
        _ if crate::icons::draw(p, r, id) => {}
        // (the browser's own properties: an empty picture, as in the original)
        "blank" => {}
        _ => {
            p.rect(r.shrink(2.0), 4.0, paper, Stroke::new(1.0, c4()), egui::StrokeKind::Middle);
            let initials: String = label.split_whitespace().filter_map(|w| w.chars().next()).filter(|c| c.is_alphanumeric()).take(2).collect();
            p.text(r.center(), egui::Align2::CENTER_CENTER, initials, egui::FontId::proportional(r.height() * 0.45), blue);
        }
    }
}

/// The buttons along the top of the Project Browser, as in the original: what each shows.
pub const BROWSE: [(&str, &str); 8] = [
    ("All", "Views, legends, schedules, sheets, families, groups and links"),
    ("Views", "Plans, 3D views, elevations, sections and drafting views"),
    ("Legends", "Legend views"),
    ("Schedules", "Schedules and quantities"),
    ("Sheets", "Sheets"),
    ("Families", "The types of each category, to place or change"),
    ("Groups", "Groups of elements"),
    ("Links", "Linked files"),
];

/// BIMCraft's own small pictures for the Project Browser's buttons.
/// The discipline a view belongs to: as its file says, or Architectural for views made here.
fn view_discipline(v: &View) -> String {
    v.words.iter().find(|w| w.0 == -1005163).map(|w| w.1.clone()).unwrap_or_else(|| "Architectural".into())
}
/// The type of a view, as its file names it ("Floor Plan: Architectural Plan" gives
/// "Architectural Plan"); views made here have none.
fn view_type(v: &View) -> Option<String> {
    v.words.iter().find(|w| w.0 == -1139998).map(|w| w.1.split_once(": ").map(|t| t.1).unwrap_or(&w.1).to_string())
}
/// The heading of a kind of view with its type, as in "Floor Plans (Architectural Plan)".
fn view_heading(kind: ViewKind, ty: Option<&str>) -> String {
    let (many, usual) = match kind {
        ViewKind::Plan => ("Floor Plans", None),
        ViewKind::Ceiling => ("Ceiling Plans", None),
        ViewKind::ThreeD => ("3D Views", None),
        ViewKind::Elevation => ("Elevations", Some("Building Elevation")),
        ViewKind::Section => ("Sections", Some("Building Section")),
        _ => ("Drafting Views", Some("Detail")),
    };
    match ty.or(usual) {
        Some(t) => format!("{many} ({t})"),
        None => many.to_string(),
    }
}
/// What is picked in the Project Browser.
#[derive(Clone, Debug, PartialEq)]
pub enum BrowsePick {
    /// A view, legend, schedule or sheet: its properties show.
    View(Id),
    /// A branch that only holds others: the open view's properties show.
    Folder(egui::Id),
    /// The top of the views, schedules or sheets (what, and how they are grouped): the
    /// browser's own properties show, how it sorts and which it shows.
    Top(&'static str, String),
}

/// A branch of the tree, as in the original: its box, or a double click, opens and closes it;
/// a click picks it. `force` opens or closes it once. Gives the branch's row, whether it was
/// picked by this click, and what its rows gave.
fn branch<R>(ui: &mut egui::Ui, salt: egui::Id, title: impl Into<egui::WidgetText>, default_open: bool, force: Option<bool>, picked: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> (egui::Response, bool, Option<R>) {
    let id = ui.make_persistent_id(salt);
    let open = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, default_open).is_open();
    let want = force.unwrap_or(open);
    // (the band of a picked branch goes under its words: kept a place before them)
    let band = ui.painter().add(egui::Shape::Noop);
    let h = egui::CollapsingHeader::new(title).id_salt(salt).icon(plus_box).default_open(default_open).open(Some(want)).show(ui, add);
    let r = h.header_response;
    let on_box = r.interact_pointer_pos().is_some_and(|p| p.x < r.rect.left() + ui.spacing().indent);
    let toggle = r.double_clicked() || (r.clicked() && on_box);
    if toggle {
        let mut st = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, default_open);
        st.set_open(!want);
        st.store(ui.ctx());
        ui.ctx().request_repaint();
    }
    let now = r.clicked() && !on_box;
    if picked || now {
        let band_rect = egui::Rect::from_min_max(egui::pos2(r.rect.left() + ui.spacing().indent - 2.0, r.rect.top()), r.rect.right_bottom());
        ui.painter().set(band, egui::Shape::rect_filled(band_rect, 0.0, selected()));
    }
    (r, now, h.body_returned)
}

/// The small box with a plus or a minus that opens and closes a branch of the tree.
fn plus_box(ui: &mut egui::Ui, openness: f32, resp: &egui::Response) {
    let c = resp.rect.center();
    let r = egui::Rect::from_center_size(c, egui::vec2(9.0, 9.0));
    let col = ui.style().interact(resp).fg_stroke.color;
    let p = ui.painter();
    p.rect_stroke(r, 0.0, Stroke::new(1.0, col.gamma_multiply(0.6)), egui::StrokeKind::Middle);
    p.line_segment([c - egui::vec2(2.5, 0.0), c + egui::vec2(2.5, 0.0)], Stroke::new(1.0, col));
    if openness < 0.5 {
        p.line_segment([c - egui::vec2(0.0, 2.5), c + egui::vec2(0.0, 2.5)], Stroke::new(1.0, col));
    }
}
/// The dotted lines of the Project Browser's tree, as in the original: from the box of the
/// branch above down to this row at height `y`, and across to `to_x`. Call it for each row of a
/// branch, in order, after the row is shown.
fn twig(ui: &egui::Ui, y: f32, to_x: f32) {
    let indent = ui.spacing().indent;
    let x = ui.max_rect().left() - indent / 2.0;
    let key = ui.id().with("twig");
    let frame = ui.ctx().cumulative_pass_nr();
    let from = ui.data(|d| d.get_temp::<(u64, f32)>(key)).filter(|(f, _)| *f == frame).map(|(_, y)| y).unwrap_or(ui.max_rect().top() - 5.0);
    ui.data_mut(|d| d.insert_temp(key, (frame, y)));
    let col = pick(0x9AA2AC, 0x6E7884);
    let p = ui.painter();
    p.extend(egui::Shape::dotted_line(&[egui::pos2(x, from), egui::pos2(x, y), egui::pos2(to_x, y)], col, 2.0, 0.5));
}
/// A row of the tree that is a branch: its dotted line goes to the box.
fn twig_branch(ui: &egui::Ui, header: &egui::Response) {
    twig(ui, header.rect.center().y, header.rect.left() + ui.spacing().indent / 2.0 - 5.0);
}
/// A row of the tree with a small picture before its name; returns the row.
fn leaf(ui: &mut egui::Ui, picture: usize, on: bool, name: RichText) -> egui::Response {
    let r = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let (pic, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
        browse_icon(ui.painter(), pic, picture);
        ui.selectable_label(on, name)
    });
    twig(ui, r.response.rect.center().y, r.response.rect.left() - 1.0);
    r.inner
}
fn browse_icon(p: &egui::Painter, r: egui::Rect, k: usize) {
    let ink = pick(0x3C4650, 0xD8DEE6);
    let blue = pick(0x2D6FB4, 0x7DB4EA);
    let s = Stroke::new(1.2, ink);
    let q = |x: f32, y: f32| egui::pos2(r.left() + x * r.width(), r.top() + y * r.height());
    let line = |a: (f32, f32), b: (f32, f32), st: Stroke| {
        p.line_segment([q(a.0, a.1), q(b.0, b.1)], st);
    };
    match k {
        // everything: a house
        0 => {
            p.add(egui::Shape::closed_line(vec![q(0.1, 0.5), q(0.5, 0.1), q(0.9, 0.5), q(0.8, 0.5), q(0.8, 0.92), q(0.2, 0.92), q(0.2, 0.5)], s));
            p.rect_filled(egui::Rect::from_min_max(q(0.42, 0.62), q(0.58, 0.92)), 0.0, blue);
        }
        // views: a frame with corner marks
        1 => {
            p.rect_stroke(egui::Rect::from_min_max(q(0.2, 0.2), q(0.8, 0.8)), 0.0, s, egui::StrokeKind::Middle);
            for (a, b) in [((0.05, 0.05), (0.3, 0.05)), ((0.05, 0.05), (0.05, 0.3)), ((0.95, 0.95), (0.7, 0.95)), ((0.95, 0.95), (0.95, 0.7))] {
                line(a, b, Stroke::new(1.2, blue));
            }
        }
        // legends: swatches with lines beside them
        2 => {
            for y in [0.12, 0.42, 0.72] {
                p.rect_filled(egui::Rect::from_min_max(q(0.08, y), q(0.32, y + 0.18)), 0.0, blue);
                line((0.42, y + 0.09), (0.92, y + 0.09), s);
            }
        }
        // schedules: a table
        3 => {
            p.rect_stroke(egui::Rect::from_min_max(q(0.08, 0.12), q(0.92, 0.88)), 0.0, s, egui::StrokeKind::Middle);
            p.rect_filled(egui::Rect::from_min_max(q(0.08, 0.12), q(0.92, 0.3)), 0.0, blue);
            for y in [0.5, 0.7] {
                line((0.08, y), (0.92, y), s);
            }
            line((0.4, 0.3), (0.4, 0.88), s);
        }
        // sheets: a page with a title block
        4 => {
            p.rect_stroke(egui::Rect::from_min_max(q(0.15, 0.05), q(0.85, 0.95)), 0.0, s, egui::StrokeKind::Middle);
            p.rect_filled(egui::Rect::from_min_max(q(0.55, 0.65), q(0.85, 0.95)), 0.0, blue);
        }
        // families: three shapes
        5 => {
            p.circle_stroke(q(0.3, 0.3), r.width() * 0.2, s);
            p.rect_stroke(egui::Rect::from_min_max(q(0.55, 0.1), q(0.92, 0.47)), 0.0, s, egui::StrokeKind::Middle);
            p.add(egui::Shape::convex_polygon(vec![q(0.5, 0.55), q(0.82, 0.92), q(0.18, 0.92)], blue, Stroke::NONE));
        }
        // groups: two boxes inside a dashed one
        6 => {
            p.add(egui::Shape::dashed_line(&[q(0.05, 0.05), q(0.95, 0.05), q(0.95, 0.95), q(0.05, 0.95), q(0.05, 0.05)], Stroke::new(1.0, ink), 2.0, 2.0));
            p.rect_filled(egui::Rect::from_min_max(q(0.2, 0.2), q(0.48, 0.48)), 0.0, blue);
            p.rect_stroke(egui::Rect::from_min_max(q(0.52, 0.52), q(0.8, 0.8)), 0.0, s, egui::StrokeKind::Middle);
        }
        // links: two rings of a chain
        _ => {
            let st = Stroke::new(1.6, blue);
            p.add(egui::Shape::closed_line(vec![q(0.08, 0.55), q(0.3, 0.33), q(0.45, 0.48), q(0.23, 0.7)], st));
            p.add(egui::Shape::closed_line(vec![q(0.55, 0.52), q(0.77, 0.3), q(0.92, 0.45), q(0.7, 0.67)], st));
            line((0.35, 0.58), (0.65, 0.42), Stroke::new(1.6, ink));
        }
    }
}

/// One big button of the ribbon. A button with related tools shows a small arrow: a click on
/// its picture starts the main tool, a click on its name opens the list of related tools.
/// Returns the command to run, or the name of a listed tool that is not built yet.
fn ribbon_button(ui: &mut egui::Ui, b: &Btn, active: bool) -> (Option<&'static str>, Option<&'static str>) {
    let drops = crate::catalog::drops(b.id);
    // (two-word names break onto two lines, as in the original)
    // (but never inside a word)
    let font = egui::FontId::proportional(12.0);
    let longest = b.label.split_whitespace().map(|w| ui.painter().layout_no_wrap(w.to_string(), font.clone(), ink()).size().x).fold(0.0f32, f32::max);
    // as narrow as the longest word allows, but on two lines at most, as in the original
    let mut wide = longest.max(56.0) + 1.0;
    let mut galley = ui.painter().layout(b.label.to_string(), font.clone(), ink(), wide);
    while galley.rows.len() > 2 {
        wide += 8.0;
        galley = ui.painter().layout(b.label.to_string(), font.clone(), ink(), wide);
    }
    let two_rows = galley.rows.len() > 1;
    let w = (galley.size().x + if drops.is_some() && two_rows { 22.0 } else { 10.0 }).max(48.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 74.0), egui::Sense::click());
    let popup_id = ui.make_persistent_id(("ribbon_drop", b.id));
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let resp = if open { resp } else { resp.on_hover_text(if drops.is_some() { format!("{}\nClick the name or the arrow for related tools.", b.tip) } else { b.tip.to_string() }) };
    let p = ui.painter();
    let split = rect.top() + 38.0;
    if active || open {
        p.rect(rect, 2.0, selected(), Stroke::new(1.0, focus()), egui::StrokeKind::Middle);
    } else if resp.hovered() {
        p.rect(rect, 2.0, hover(), Stroke::new(1.0, halo()), egui::StrokeKind::Middle);
        if drops.is_some() {
            // like the original's split buttons: a line between the tool and its list
            p.line_segment([egui::pos2(rect.left() + 1.0, split), egui::pos2(rect.right() - 1.0, split)], Stroke::new(1.0, halo()));
        }
    }
    let ir = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 20.0), egui::vec2(30.0, 30.0));
    icon(p, ir, b.id, b.label);
    let text_h = galley.size().y;
    p.galley(egui::pos2(rect.center().x - galley.size().x * 0.5, rect.top() + 39.0), galley, ink());
    let mut out = (None, None);
    let Some(drops) = drops else {
        if resp.clicked() {
            out.0 = Some(b.id);
        }
        return out;
    };
    // the small arrow: under a one-line name, beside a two-line one
    let c = if two_rows { egui::pos2(rect.right() - 7.0, rect.top() + 39.0 + text_h - 7.0) } else { egui::pos2(rect.center().x, rect.top() + 39.0 + text_h + 5.0) };
    p.add(egui::Shape::convex_polygon(vec![c + egui::vec2(-3.5, -2.0), c + egui::vec2(3.5, -2.0), c + egui::vec2(0.0, 2.5)], grey_text(), Stroke::NONE));
    if resp.clicked() {
        let low = resp.interact_pointer_pos().map(|q| q.y >= split).unwrap_or(false);
        if low || open {
            egui::Popup::toggle_id(ui.ctx(), popup_id);
        } else {
            out.0 = Some(b.id);
        }
    }
    crate::ui::popup_below(ui, popup_id, &resp, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        if let Some(c) = tool_list(ui, drops) {
            out.0 = Some(c);
            egui::Popup::close_all(ui.ctx());
        }
    });
    out
}

/// A list of tools with their pictures, as under a button or a panel's name. Returns the one clicked.
fn tool_list(ui: &mut egui::Ui, tools: &'static [(&'static str, &'static str)]) -> Option<&'static str> {
    roomy(ui);
    ui.spacing_mut().item_spacing.y = 2.0;
    let font = egui::FontId::proportional(14.5);
    let wide = tools.iter().map(|d| ui.painter().layout_no_wrap(d.0.to_string(), font.clone(), ink()).size().x).fold(150.0f32, f32::max) + 62.0;
    let mut out = None;
    for (name, cmd) in tools {
        // the whole row can be clicked, not only the words
        let (row, r) = ui.allocate_exact_size(egui::vec2(wide, 36.0), egui::Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, *name));
        if r.hovered() || r.has_focus() {
            ui.painter().rect(row, 3.0, hover(), Stroke::new(1.0, halo()), egui::StrokeKind::Middle);
        }
        icon(ui.painter(), egui::Rect::from_center_size(egui::pos2(row.left() + 24.0, row.center().y), egui::vec2(24.0, 24.0)), cmd, name);
        ui.painter().text(egui::pos2(row.left() + 46.0, row.center().y), egui::Align2::LEFT_CENTER, *name, font.clone(), ink());
        if r.clicked() {
            out = Some(*cmd);
        }
    }
    out
}

/// One small button of the ribbon, three of which stand in a column: a picture, and its name
/// beside it unless it is a picture-only button. One with related tools shows a small arrow
/// after it that opens them. Returns the command to run.
fn small_button(ui: &mut egui::Ui, b: &Btn, active: bool) -> Option<&'static str> {
    let drops = crate::catalog::drops(b.id);
    let named = b.size == Size::Small;
    let galley = named.then(|| ui.painter().layout_no_wrap(b.label.replace("/ ", "/").replace("- ", "-"), egui::FontId::proportional(12.0), ink()));
    let w = 24.0 + galley.as_ref().map(|g| g.size().x + 6.0).unwrap_or(0.0) + if drops.is_some() { 12.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 23.0), egui::Sense::click());
    let popup_id = ui.make_persistent_id(("ribbon_small_drop", b.id, b.label));
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let resp = if open { resp } else { resp.on_hover_text(if named { b.tip.to_string() } else { format!("{}\n{}", b.label, b.tip) }) };
    let p = ui.painter();
    if active || open {
        p.rect(rect, 2.0, selected(), Stroke::new(1.0, focus()), egui::StrokeKind::Middle);
    } else if resp.hovered() {
        p.rect(rect, 2.0, hover(), Stroke::new(1.0, halo()), egui::StrokeKind::Middle);
    }
    icon(p, egui::Rect::from_center_size(egui::pos2(rect.left() + 12.0, rect.center().y), egui::vec2(18.0, 18.0)), b.id, b.label);
    if let Some(g) = galley {
        p.galley(egui::pos2(rect.left() + 27.0, rect.center().y - g.size().y * 0.5), g, ink());
    }
    let Some(drops) = drops else {
        return resp.clicked().then_some(b.id);
    };
    let c = egui::pos2(rect.right() - 6.0, rect.center().y);
    p.add(egui::Shape::convex_polygon(vec![c + egui::vec2(-3.5, -2.0), c + egui::vec2(3.5, -2.0), c + egui::vec2(0.0, 2.5)], grey_text(), Stroke::NONE));
    let mut out = None;
    if resp.clicked() {
        let on_arrow = resp.interact_pointer_pos().map(|q| q.x >= rect.right() - 12.0).unwrap_or(false);
        if on_arrow || open {
            egui::Popup::toggle_id(ui.ctx(), popup_id);
        } else {
            out = Some(b.id);
        }
    }
    crate::ui::popup_below(ui, popup_id, &resp, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        if let Some(c) = tool_list(ui, drops) {
            out = Some(c);
            egui::Popup::close_all(ui.ctx());
        }
    });
    out
}

pub fn pane_title(ui: &mut egui::Ui, title: &str) -> bool {
    let mut close = false;
    egui::Frame::NONE.fill(c2()).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).strong().size(13.0));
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

    pub fn top_bars(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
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
        let round = crate::frame::corner(ctx);
        let mut tab_clicked = false;
        egui::Panel::top("qat").exact_size(crate::frame::HIGH).frame(bar(c2()).corner_radius(egui::CornerRadius { nw: round as u8, ne: round as u8, sw: 0, se: 0 })).show(root, |ui| {
            ui.horizontal_centered(|ui| run = self.title_bar(ui));
        });
        egui::Panel::top("tabs").exact_size(36.0).frame(bar(c1())).show(root, |ui| {
            ui.horizontal_centered(|ui| {
                // bigger tabs where the window is wide enough for all of them
                let wide = ctx.content_rect().width() >= 1320.0;
                ui.spacing_mut().button_padding = if wide { egui::vec2(11.0, 6.0) } else { egui::vec2(5.0, 5.0) };
                ui.spacing_mut().item_spacing.x = if wide { 3.0 } else { 1.0 };
                ui.style_mut().text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(if wide { 14.0 } else { 12.0 }));
                ui.scope(|ui| {
                    let w = &mut ui.visuals_mut().widgets;
                    w.inactive.weak_bg_fill = pick(0x0160BF, 0x397899);
                    w.hovered.weak_bg_fill = pick(0x1F75CC, 0x4A8BAD);
                    w.active.weak_bg_fill = pick(0x1F75CC, 0x4A8BAD);
                    w.open.weak_bg_fill = pick(0x1F75CC, 0x4A8BAD);
                    // (where the system shows the menus in its own bar, File is there)
                    if !self.kit.sys.on { ui.menu_button(RichText::new("File").color(Color32::WHITE).strong(), |ui| {
                        roomy(ui);
                        mi(ui, &mut run, "New (millimetres)", "new");
                        mi(ui, &mut run, "New (feet and inches)", "new_imperial");
                        mi(ui, &mut run, "Open...", "open");
                        mi(ui, &mut run, "Open the sample house", "open_sample");
                        mi(ui, &mut run, "Close Project", "close_project");
                        ui.separator();
                        mi(ui, &mut run, "Save", "save");
                        mi(ui, &mut run, "Save As...", "save_as");
                        if self.doc.from_file.none() {
                            ui.add_enabled(false, egui::Button::new("Save a Revit Copy...")).on_disabled_hover_text("For projects opened from a Revit file");
                        } else {
                            mi(ui, &mut run, "Save a Revit Copy...", "save_original");
                        }
                        ui.separator();
                        ui.menu_button("Export", |ui| {
                            roomy(ui);
                            mi(ui, &mut run, "This view or sheet as a PDF", "export_pdf");
                            mi(ui, &mut run, "All sheets as one PDF", "export_sheets");
                            mi(ui, &mut run, "This view as a DWG drawing", "export_dwg");
                            mi(ui, &mut run, "This view as a DXF drawing", "export_dxf");
                            mi(ui, &mut run, "This view as a DGN drawing", "export_dgn");
                            mi(ui, &mut run, "This view or sheet as a DWFx document", "export_dwfx");
                            mi(ui, &mut run, "All sheets as one DWFx document", "export_dwfx_sheets");
                            mi(ui, &mut run, "This view as an SVG drawing", "export_svg");
                            mi(ui, &mut run, "This view as a PNG image", "export_png");
                            mi(ui, &mut run, "The building as an IFC file", "export_ifc");
                            mi(ui, &mut run, "The 3D model as a DWG drawing", "export_dwg3d");
                            mi(ui, &mut run, "The 3D model as a DGN drawing", "export_dgn3d");
                            mi(ui, &mut run, "The 3D model as an FBX file", "export_fbx");
                            mi(ui, &mut run, "The 3D model as SAT solids", "export_sat");
                            mi(ui, &mut run, "The 3D model as a COLLADA file", "export_dae");
                            mi(ui, &mut run, "The 3D model as a glTF file", "export_glb");
                            mi(ui, &mut run, "The 3D model as an OBJ file", "export_obj");
                            mi(ui, &mut run, "The 3D model as an STL file", "export_stl");
                            mi(ui, &mut run, "This schedule as a CSV table", "export_csv");
                            mi(ui, &mut run, "Rooms and spaces as a gbXML file", "export_gbxml");
                            mi(ui, &mut run, "A picture or film of the model", "render");
                            mi(ui, &mut run, "A report on the project", "project_report");
                            mi(ui, &mut run, "A report on the rooms", "rooms_report");
                            mi(ui, &mut run, "The types of the project as a table", "export_types");
                            ui.separator();
                            ui.label(RichText::new("In the original, not built (file formats that are not published):").color(grey_text()));
                            ui.add_enabled(false, egui::Button::new("NWC"));
                        });
                        ui.menu_button("Import", |ui| {
                            roomy(ui);
                            mi(ui, &mut run, "Lines from a DWG, DXF or DGN drawing", "import_dxf");
                            mi(ui, &mut run, "A drawing or 3D shape (DWG, DGN, SAT, FBX ...)", "import_cad");
                            mi(ui, &mut run, "The lines of a PDF", "import_pdf");
                            mi(ui, &mut run, "A picture", "import_image");
                            mi(ui, &mut run, "Rooms from a gbXML file", "import_gbxml");
                            mi(ui, &mut run, "An IFC building model", "link_ifc");
                        });
                        ui.separator();
                        mi(ui, &mut run, "Print This View or Sheet...", "print");
                        mi(ui, &mut run, "Print Several Sheets...", "batch_print");
                        mi(ui, &mut run, "Options...", "options");
                        ui.menu_button("Theme", |ui| {
                            roomy(ui);
                            for (look, name, id) in Look::ALL {
                                if ui.selectable_label(self.kit.opts.theme == look, name).clicked() {
                                    run = Some(id.to_string());
                                    ui.close();
                                }
                            }
                        });
                        ui.menu_button("Save Parts of the Project", |ui| {
                            roomy(ui);
                            mi(ui, &mut run, "All types as a library...", "save_library");
                            mi(ui, &mut run, "The selection as a component...", "save_component");
                            mi(ui, &mut run, "All tables for a database...", "save_tables");
                        });
                        ui.menu_button("Cloud and Shared Folders", |ui| {
                            roomy(ui);
                            mi(ui, &mut run, "Open Cloud Model...", "cloud_models");
                            mi(ui, &mut run, "Collaborate in Cloud...", "cloud_share");
                            mi(ui, &mut run, "Publish...", "publish");
                            mi(ui, &mut run, "Publish Settings...", "publish_settings");
                        });
                        ui.separator();
                        mi(ui, &mut run, "Keyboard Shortcuts", "shortcuts");
                        mi(ui, &mut run, "About", "about");
                        mi(ui, &mut run, "Exit", "exit");
                    }); }
                });
                let mut picked: Option<usize> = None;
                for (i, t) in TABS.iter().enumerate() {
                    if i == modify_tab && !ctx_name.is_empty() {
                        // like the original: the Modify tab names what it is working on and turns green
                        let text = RichText::new(format!("Modify | {}", ctx_name)).color(pick(0x1E320A, 0xF2F8EA));
                        let fill = if self.tab == i { ctx_tab() } else { ctx_ribbon() };
                        if ui.add(egui::Button::new(text).fill(fill).stroke(Stroke::new(1.0, ctx_tab()))).clicked() {
                            picked = Some(i);
                        }
                    } else if ui.selectable_label(self.tab == i && (!self.ribbon_folded || self.ribbon_peek), t.name).clicked() {
                        picked = Some(i);
                    }
                }
                if let Some(i) = picked {
                    // folded: a tab shows its buttons over the drawing until one is used; the same tab again hides them
                    if self.ribbon_folded {
                        self.ribbon_peek = !(self.ribbon_peek && self.tab == i);
                        tab_clicked = true;
                    }
                    self.tab = i;
                }
                // as in the original: the small button after the tabs that folds the ribbon away
                let r = bar_picture(ui, if self.ribbon_folded { "rb_unfold" } else { "rb_fold" }, if self.ribbon_folded { "Show the whole ribbon" } else { "Fold the ribbon to its tabs" }, false);
                if r.clicked() {
                    self.ribbon_folded = !self.ribbon_folded;
                    self.ribbon_peek = false;
                }
            });
        });
        let ribbon_fill = if self.tab == modify_tab && !ctx_name.is_empty() { ctx_ribbon() } else { c1() };
        let (folded, peek) = (self.ribbon_folded, self.ribbon_peek);
        let below_tabs = ctx.content_rect().top();
        let mut body = |ui: &mut egui::Ui| {
            let tab = &TABS[self.tab.min(TABS.len() - 1)];
            let mut not_built: Option<&'static str> = None;
            // a window too narrow for all the buttons: a thin bar over the lower edge slides
            // them, and the ribbon keeps its height
            ui.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
            // the plain mouse wheel slides them too, without holding Shift
            ui.style_mut().always_scroll_the_only_direction = true;
            egui::ScrollArea::horizontal().id_salt("ribbon_scroll").max_height(97.0).show(ui, |ui| {
                ui.set_max_height(97.0);
                ui.horizontal(|ui| {
                    ui.set_max_height(97.0);
                    ui.spacing_mut().item_spacing.x = 3.0;
                    // (near the right edge names would break letter by letter; the ribbon slides)
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    for panel in tab.panels {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.horizontal(|ui| {
                                ui.set_min_height(74.0);
                                // large buttons one by one; small ones three to a column, as in the original
                                let mut k = 0;
                                while k < panel.btns.len() {
                                    let b = &panel.btns[k];
                                    if b.size == Size::Big {
                                        let active = self.tool_cmd == b.id || (b.id == "modify" && self.tool == Tool::Select) || (b.id == "thin_lines" && self.thin);
                                        let (cmd, missing) = ribbon_button(ui, b, active);
                                        if let Some(c) = cmd {
                                            run = Some(c.to_string());
                                        }
                                        if missing.is_some() {
                                            not_built = missing;
                                        }
                                        k += 1;
                                        continue;
                                    }
                                    let end = (k..panel.btns.len()).find(|&j| panel.btns[j].size == Size::Big || j - k == 3).unwrap_or(panel.btns.len());
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        ui.add_space(1.0);
                                        for b in &panel.btns[k..end] {
                                            // the active workset and design option are lists here, as in the original
                                            if b.id == "active_ws" || b.id == "active_opt" {
                                                ui.scope(|ui| {
                                                    ui.spacing_mut().interact_size.y = 21.0;
                                                    if b.id == "active_ws" {
                                                        ui.label(RichText::new("Active Workset:").size(12.0));
                                                        self.active_lists(ui, "workset");
                                                    } else {
                                                        self.active_lists(ui, "option");
                                                    }
                                                });
                                                continue;
                                            }
                                            let active = self.tool_cmd == b.id || (b.id == "thin_lines" && self.thin);
                                            if let Some(c) = small_button(ui, b, active) {
                                                run = Some(c.to_string());
                                            }
                                        }
                                    });
                                    k = end;
                                }
                            });
                            // the panel's name; with a small arrow when more tools open below it
                            if panel.down.is_empty() {
                                ui.label(RichText::new(panel.name).size(11.5).color(grey_text()));
                            } else {
                                let resp = ui.add(egui::Label::new(RichText::new(format!("{}  ⏷", panel.name)).size(11.5).color(grey_text())).sense(egui::Sense::click())).on_hover_text("More tools of this panel");
                                let popup_id = ui.make_persistent_id(("panel_down", tab.name, panel.name));
                                if resp.clicked() {
                                    egui::Popup::toggle_id(ui.ctx(), popup_id);
                                }
                                crate::ui::popup_below(ui, popup_id, &resp, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                                    if let Some(c) = tool_list(ui, panel.down) {
                                        run = Some(c.to_string());
                                        egui::Popup::close_all(ui.ctx());
                                    }
                                });
                            }
                        });
                        ui.separator();
                    }
                    if !tab.more.is_empty() {
                        ui.vertical(|ui| {
                            ui.add_space(24.0);
                            ui.spacing_mut().button_padding = egui::vec2(10.0, 6.0);
                            let n = tab.more.split('|').count();
                            ui.menu_button(format!("Not built ({})", n), |ui| {
                                roomy(ui);
                                ui.label(RichText::new("These buttons of the original are not built here. Some need an online\nservice of the original's maker; the others are not built yet:").color(grey_text()));
                                for name in tab.more.split('|') {
                                    if ui.button(name).clicked() {
                                        not_built = Some(name);
                                        ui.close();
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
        };
        if !folded {
            egui::Panel::top("ribbon").exact_size(101.0).frame(bar(ribbon_fill)).show(root, body);
        } else if peek {
            // over the drawing, as the original shows a folded ribbon's tab
            let w = ctx.content_rect().width();
            let shown = egui::Area::new(egui::Id::new("ribbon peek")).fixed_pos(egui::pos2(0.0, below_tabs)).order(egui::Order::Foreground).show(ctx, |ui| {
                bar(ribbon_fill).stroke(Stroke::new(1.0, c3())).show(ui, |ui| {
                    ui.set_width(w - 16.0);
                    ui.set_height(97.0);
                    body(ui);
                });
            });
            // a click elsewhere (not in one of its lists) folds it away again
            let away = ctx.input(|i| i.pointer.any_click()) && !tab_clicked && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| !shown.response.rect.contains(p) && ctx.layer_id_at(p).map(|l| l.order) != Some(egui::Order::Foreground));
            if away || run.is_some() {
                self.ribbon_peek = false;
            }
        }
        self.options_bar(root);
        if let Some(id) = run {
            self.cmd(&id, ctx);
        }
    }
    /// The active workset and (in a project with design options) the active design option, as
    /// lists: what is made from then on belongs to them. Shown in the status bar and on the
    /// ribbon, as in the original. `which`: "status", "workset" or "option". True when one shows.
    fn active_lists(&mut self, ui: &mut egui::Ui, which: &str) -> bool {
        let mut shown = false;
        let sets: Vec<String> = self.doc.table("Worksets").into_iter().map(|r| r[0].clone()).collect();
        if !self.active_ws.is_empty() && !sets.contains(&self.active_ws) {
            self.active_ws.clear();
        }
        if !sets.is_empty() && which != "option" {
            if which == "status" {
                ui.separator();
            }
            let now = if self.active_ws.is_empty() { "No active workset".to_string() } else { self.active_ws.clone() };
            egui::ComboBox::from_id_salt(("active workset", which)).width(150.0).selected_text(now).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.active_ws, String::new(), "No active workset");
                for w in &sets {
                    ui.selectable_value(&mut self.active_ws, w.clone(), w);
                }
            }).response.on_hover_text("Active Workset: what you make from now on belongs to it");
            shown = true;
        }
        let opts: Vec<String> = self.doc.table("Design Options").into_iter().map(|r| format!("{}: {}", r[0], r[1])).collect();
        if !self.active_opt.is_empty() && !opts.contains(&self.active_opt) {
            self.active_opt.clear();
        }
        // (on the ribbon the list stands also in a project without options, greyed, as in the original)
        if (!opts.is_empty() || which == "option") && which != "workset" {
            if which == "status" {
                ui.separator();
            }
            let now = if self.active_opt.is_empty() { "Main Model".to_string() } else { self.active_opt.clone() };
            ui.add_enabled_ui(!opts.is_empty(), |ui| {
                egui::ComboBox::from_id_salt(("active option", which)).width(150.0).selected_text(now).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.active_opt, String::new(), "Main Model");
                    for o in &opts {
                        ui.selectable_value(&mut self.active_opt, o.clone(), o);
                    }
                }).response.on_hover_text("Active Design Option: what you make from now on belongs to it (Main Model: to no option)");
            });
            shown = true;
        }
        shown
    }
    /// The choices of the tool in hand.
    pub fn options_bar(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        egui::Panel::top("options").exact_size(32.0).frame(bar(c1())).show(root, |ui| {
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
                    ui.label(RichText::new(format!("Typed: {}   (Enter to use it)", self.typed)).color(focus()));
                }
            });
        });
    }

    pub fn status_bar(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        let round = crate::frame::corner(ctx);
        egui::Panel::bottom("status").exact_size(27.0).frame(bar(c2()).corner_radius(egui::CornerRadius { nw: 0, ne: 0, sw: round as u8, se: round as u8 })).show(root, |ui| {
            ui.horizontal_centered(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    // as in the original: the filter with the number selected, and the switch for pinned things
                    // (greyed out while nothing is selected, as in the original)
                    let some = !self.sel.is_empty();
                    let r = ui
                        .add_enabled(some, egui::Button::new(format!("      :{}", self.sel.len())).frame(false))
                        .on_hover_text(format!("Filter: {} selected. Click to keep only some kinds of them.", self.sel.len()))
                        .on_disabled_hover_text("Filter: nothing is selected. Select something first, then click here to keep only some kinds of it.");
                    let mut pen = ui.painter().clone();
                    if !some {
                        pen.multiply_opacity(0.4);
                    }
                    crate::icons::draw(&pen, egui::Rect::from_center_size(egui::pos2(r.rect.left() + 11.0, r.rect.center().y), egui::vec2(15.0, 15.0)), "sb_filter");
                    let pid = ui.make_persistent_id("selection filter");
                    if r.clicked() && !self.sel.is_empty() {
                        egui::Popup::toggle_id(ui.ctx(), pid);
                    }
                    let mut kinds: Vec<(String, Vec<Id>)> = vec![];
                    let open = egui::Popup::is_id_open(ui.ctx(), pid);
                    for id in self.sel.iter().filter(|_| open) {
                        let name = match self.doc.get(*id) {
                            Some(e) => e.kind.label().to_string(),
                            None if self.doc.grids.iter().any(|g| g.id == *id) => "Grids".into(),
                            None if self.doc.levels.iter().any(|l| l.id == *id) => "Levels".into(),
                            None => "Other".into(),
                        };
                        match kinds.iter_mut().find(|k| k.0 == name) {
                            Some(k) => k.1.push(*id),
                            None => kinds.push((name, vec![*id])),
                        }
                    }
                    kinds.sort();
                    crate::ui::popup_above(ui, pid, &r, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                        ui.set_min_width(220.0);
                        roomy(ui);
                        ui.label(RichText::new("Keep selected").strong());
                        for (name, ids) in &kinds {
                            let mut on = true;
                            if ui.checkbox(&mut on, format!("{name} ({})", ids.len())).changed() && !on {
                                self.sel.retain(|i| !ids.contains(i));
                            }
                        }
                        if self.sel.is_empty() {
                            egui::Popup::close_all(ui.ctx());
                        }
                    });
                    let r = bar_picture(ui, if self.sel_pinned { "sb_pinned" } else { "sb_pinned_off" }, if self.sel_pinned { "Select pinned elements: on. Click so that pinned things cannot be picked." } else { "Select pinned elements: off. Pinned things cannot be picked; click to allow it." }, !self.sel_pinned);
                    if r.clicked() {
                        self.sel_pinned = !self.sel_pinned;
                        if !self.sel_pinned {
                            let doc = &self.doc;
                            self.sel.retain(|i| !doc.get(*i).is_some_and(|e| e.pinned));
                        }
                    }
                    // and, as in the original, the active workset and design option
                    if self.active_lists(ui, "status") {
                        ui.separator();
                    }
                    ui.separator();
                    ui.label(if self.doc.units == UnitSys::Metric { "Millimetres" } else { "Feet and inches" });
                    ui.separator();
                    ui.label(if self.doc.snaps.on { "Snaps on" } else { "Snaps off" });
                    ui.separator();
                    if !self.keybuf.is_empty() {
                        ui.label(RichText::new(format!("Keys: {}", self.keybuf)).color(focus()));
                        ui.separator();
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let text = if self.tool == Tool::Select && !self.hover_text.is_empty() { self.hover_text.clone() } else { self.status.clone() };
                        ui.add(egui::Label::new(RichText::new(text).size(12.5)).truncate());
                    });
                });
            });
        });
    }

    pub fn left_dock(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        if !self.show_props && !self.show_browser {
            return;
        }
        // Width read from the original's default layout: 275.
        egui::Panel::left("dock").default_size(275.0).size_range(220.0..=520.0).frame(egui::Frame::NONE.fill(c1()).stroke(Stroke::new(1.0, c3()))).show(root, |ui| {
            if self.show_props {
                if self.show_browser {
                    let h = ui.available_height() * 0.52;
                    egui::Panel::top("props_pane").resizable(true).default_size(h).min_size(120.0).frame(egui::Frame::NONE).show(ui, |ui| {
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
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
                    let title = format!("Project Browser - {}", self.doc.info.name);
                    if pane_title(ui, &title) {
                        self.show_browser = false;
                    }
                    self.browser(ui);
                });
            }
        });
    }

    /// As in the original: with several kinds selected, a list picks whose properties show.
    /// Gives the kinds selected with how many of each, and the things whose properties show.
    pub(crate) fn prop_pick(&mut self) -> (Vec<(Kind, usize)>, Vec<Id>) {
        let mut kinds: Vec<(Kind, usize)> = vec![];
        // (one pass over the project, not one search per selected thing)
        let picked: std::collections::HashSet<Id> = self.sel.iter().copied().collect();
        let kind_of: std::collections::HashMap<Id, Kind> = if picked.is_empty() { Default::default() } else { self.doc.elems.iter().filter(|e| picked.contains(&e.id)).map(|e| (e.id, e.kind)).collect() };
        for k in self.sel.iter().filter_map(|i| kind_of.get(i)) {
            match kinds.iter_mut().find(|(x, _)| x == k) {
                Some(x) => x.1 += 1,
                None => kinds.push((*k, 1)),
            }
        }
        if self.prop_kind.is_some_and(|k| !kinds.iter().any(|(x, _)| *x == k)) {
            self.prop_kind = None;
        }
        let ids = match self.prop_kind {
            Some(k) if kinds.len() > 1 => self.sel.iter().copied().filter(|i| kind_of.get(i) == Some(&k)).collect(),
            _ => self.sel.clone(),
        };
        (kinds, ids)
    }
    fn properties(&mut self, ui: &mut egui::Ui) {
        // at the bottom, as in the original: the rows in their groups, or by name from A to Z or Z to A
        egui::Panel::bottom("props_order").frame(egui::Frame::NONE.fill(c2()).inner_margin(egui::Margin::symmetric(4, 2))).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for (k, (id, tip)) in [("pp_grouped", "In their groups"), ("pp_az", "By name, from A to Z"), ("pp_za", "By name, from Z to A")].into_iter().enumerate() {
                    if bar_picture(ui, id, tip, self.prop_order == k as u8).clicked() {
                        self.prop_order = k as u8;
                    }
                }
            });
        });
        let order = self.prop_order;
        let now = ui.input(|i| i.time);
        let before = self.doc.clone();
        let u = self.doc.units;
        egui::ScrollArea::vertical().id_salt("props_scroll").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin { left: 6, right: 4, top: 3, bottom: 6 }).show(ui, |ui| {
            let all = self.sel.clone();
            // (something selected in the drawing takes the place of what the browser picked)
            if !all.is_empty() {
                self.browse_pick = None;
            }
            let (kinds, ids) = self.prop_pick();
            let elems: Vec<Element> = ids.iter().filter_map(|i| self.doc.get(*i)).cloned().collect();
            if let Some(e0) = elems.first().cloned() {
                let same = elems.iter().all(|e| e.kind == e0.kind);
                let mut e = e0.clone();
                let names: Vec<String> = if same { self.doc.types_of(e0.kind).iter().map(|t| t.name.clone()).collect() } else { vec![] };
                let family = if same { e0.kind.label().to_string() } else { "Multiple Categories Selected".to_string() };
                let ty = if same { e.ty.clone() } else { String::new() };
                type_box(ui, kind_picture(if same { Some(e0.kind) } else { None }), &family, &ty, &names, &mut e.ty);
                // (the button is laid out first, from the right, so the list takes what is left)
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 24.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(4.0);
                    if picture_button(ui, same && !names.is_empty(), "type_props", "Edit Type").clicked() {
                        self.type_kind = e0.kind;
                        self.type_name = e0.ty.clone();
                        self.dlg = Dlg::TypeProps;
                    }
                    let shown = if same { format!("{} ({})", e0.kind.label(), elems.len()) } else { format!("Common ({})", all.len()) };
                    let w = (ui.available_width() - 14.0).max(60.0);
                    if kinds.len() > 1 {
                        let mut pk = self.prop_kind;
                        egui::ComboBox::from_id_salt("prop_kind").width(w).truncate().selected_text(shown).show_ui(ui, |ui| {
                            ui.selectable_value(&mut pk, None, format!("Common ({})", all.len()));
                            for (k, n) in &kinds {
                                ui.selectable_value(&mut pk, Some(*k), format!("{} ({n})", k.label()));
                            }
                        });
                        self.prop_kind = pk;
                    } else {
                        egui::ComboBox::from_id_salt("prop_kind").width(w).truncate().selected_text(shown).show_ui(ui, |_| {});
                    }
                });
                if matches!(e0.kind, Kind::Dim | Kind::RadDim) && ids.len() == 1 && e0.pts.len() == 3 {
                    self.dim_edit(ui, e0.id, false);
                    // (its points may have gone along)
                    if self.doc.get(e0.id) != Some(&e0) {
                        return;
                    }
                }
                ui.separator();
                egui::Grid::new("prop_grid").num_columns(2).striped(true).min_col_width(112.0).show(ui, |ui| rows_in_order(ui, order, |ui| {
                    if same {
                        elem_rows(ui, &self.doc, &mut e, u);
                    } else {
                        sect(ui, "Identity Data");
                        text_row(ui, "Comments", &mut e.comments);
                        sect(ui, "Other");
                        check_row(ui, "Pinned", &mut e.pinned);
                    }
                }));
                if e != e0 {
                    apply_diff(&mut self.doc, &ids, &e0, &e);
                }
                if let Some(at) = self.doc.family_of(&e0).and_then(|(f, _)| self.doc.kit.families.iter().position(|x| x.id == f.id)).filter(|_| same) {
                    ui.add_space(4.0);
                    if ui.button("Edit Family...").on_hover_text("Change the named sizes, types and shapes of this component").clicked() {
                        self.open_families(Some(at));
                    }
                }
            } else if let Some(gi) = ids.first().and_then(|i| self.doc.grids.iter().position(|g| g.id == *i)) {
                type_box(ui, "grid", "Grid", "", &[], &mut String::new());
                shown_row(ui, "Grids (1)");
                egui::Grid::new("prop_grid").num_columns(2).striped(true).min_col_width(112.0).show(ui, |ui| rows_in_order(ui, order, |ui| {
                    sect(ui, "Identity Data");
                    text_row(ui, "Name", &mut self.doc.grids[gi].name);
                    sect(ui, "Dimensions");
                    let g = &self.doc.grids[gi];
                    ro(ui, "Length", fmt_len(g.length(), u));
                    if let Some(r) = g.radius() {
                        ro(ui, "Radius", fmt_len(r, u));
                    }
                }));
            } else if let Some(li) = ids.first().and_then(|i| self.doc.levels.iter().position(|l| l.id == *i)) {
                type_box(ui, "level", "Level", "", &[], &mut String::new());
                shown_row(ui, "Levels (1)");
                egui::Grid::new("prop_grid").num_columns(2).striped(true).min_col_width(112.0).show(ui, |ui| rows_in_order(ui, order, |ui| {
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
                }));
                self.doc.levels.sort_by(|a, b| a.elev.partial_cmp(&b.elev).unwrap());
            } else if let Some(vw) = ids.first().and_then(|i| self.doc.view(*i)).cloned() {
                type_box(ui, view_picture(vw.kind), vw.kind.one(), "", &[], &mut String::new());
                shown_row(ui, "Views (1)");
                ui.label(format!("  {} : {}", vw.kind.group(), vw.name));
                if ui.button("Go to View").clicked() {
                    self.open_view(vw.id);
                }
            } else if let Some(pl) = ids.first().and_then(|i| self.doc.views.iter().flat_map(|v| v.placed.iter()).find(|p| p.id == *i)).cloned() {
                type_box(ui, "place_view", "Viewport", "", &[], &mut String::new());
                shown_row(ui, "Viewports (1)");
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
            } else if let Some(BrowsePick::Top(what, how)) = self.browse_pick.clone() {
                // the browser's own properties, as in the original: which folders and which
                // views it shows (both kept in the project's Browser Organization)
                type_box(ui, "blank", &format!("Browser - {what}"), &how, &[], &mut String::new());
                shown_row(ui, "Other (1)");
                egui::Grid::new("prop_grid").num_columns(2).striped(true).min_col_width(112.0).show(ui, |ui| rows_in_order(ui, order, |ui| {
                    sect(ui, "Other");
                    for (row, tip) in [("Folders", "How the views are grouped and sorted"), ("Filter", "Which views the browser shows")] {
                        if want(row) {
                            ui.label(row);
                            if ui.add_sized([ui.available_width().min(140.0), 18.0], egui::Button::new("Edit...")).on_hover_text(tip).clicked() {
                                self.cmd("browser_org", ui.ctx());
                            }
                            ui.end_row();
                        }
                    }
                }));
            } else {
                // the view picked in the browser, else the open one
                let vid = match &self.browse_pick {
                    Some(BrowsePick::View(i)) if self.doc.view(*i).is_some() => *i,
                    _ => self.active,
                };
                let v0 = self.doc.view(vid).cloned().unwrap_or_else(|| self.av());
                let mut v = v0.clone();
                type_box(ui, view_picture(v.kind), v.kind.one(), "", &[], &mut String::new());
                shown_row(ui, &format!("{}: {}", v.kind.one(), v.name));
                egui::Grid::new("prop_grid").num_columns(2).striped(true).min_col_width(112.0).show(ui, |ui| rows_in_order(ui, order, |ui| {
                    if !matches!(v.kind, ViewKind::Schedule | ViewKind::Sheet) {
                        sect(ui, "Graphics");
                        if want("View Scale") {
                            ui.label("View Scale");
                            ui.horizontal(|ui| {
                                ui.label("1 :");
                                ui.add(egui::DragValue::new(&mut v.scale).speed(1.0).range(1.0..=5000.0));
                            });
                            ui.end_row();
                        }
                        if want("Detail Level") {
                            ui.label("Detail Level");
                            egui::ComboBox::from_id_salt("p_detail").width(120.0).selected_text(DETAIL[v.detail.min(2) as usize]).show_ui(ui, |ui| {
                                for (i, n) in DETAIL.iter().enumerate() {
                                    ui.selectable_value(&mut v.detail, i as u8, *n);
                                }
                            });
                            ui.end_row();
                        }
                        if want("Visual Style") {
                            ui.label("Visual Style");
                            egui::ComboBox::from_id_salt("p_style").width(120.0).selected_text(STYLE[v.style.min(4) as usize]).show_ui(ui, |ui| {
                                for (i, n) in STYLE.iter().enumerate() {
                                    ui.selectable_value(&mut v.style, i as u8, *n);
                                }
                            });
                            ui.end_row();
                        }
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
                        if !self.doc.phase_filters.is_empty() && want("Phase Filter") {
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
                            // how high above its level the plan is cut (doors' frames and
                            // windows' trim are drawn where the cut goes through them)
                            if want("Cut Plane") {
                                let usual = if v.kind == ViewKind::Ceiling { crate::model::CEILING_CUT } else { crate::model::PLAN_CUT };
                                let mut cut = v.cut.unwrap_or(usual);
                                len_row(ui, "Cut Plane", &mut cut, self.doc.units);
                                if (cut - v.cut.unwrap_or(usual)).abs() > 1e-9 {
                                    v.cut = Some(cut);
                                }
                            }
                            // the rest of its view range: the top and bottom of what it shows,
                            // and how far below it still looks
                            if v.kind == ViewKind::Plan {
                                let now = v.range.unwrap_or([crate::model::PLAN_TOP, 0.0, 0.0]);
                                let mut r = now;
                                for (k, name) in ["Top", "Bottom", "View Depth"].iter().enumerate() {
                                    if !want(name) {
                                        continue;
                                    }
                                    if r[k].abs() >= crate::model::UNLIMITED * 0.5 {
                                        ro(ui, name, "Unlimited".to_string());
                                    } else {
                                        len_row(ui, name, &mut r[k], self.doc.units);
                                    }
                                }
                                if r != now {
                                    v.range = Some(r);
                                }
                            }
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
                            if !v.takeoff && want("Columns and rows") {
                                ui.label("Columns and rows");
                                if ui.button("Edit...").clicked() {
                                    // (its columns are set up in the schedule's own window)
                                    if v.id != self.active {
                                        self.open_view(v.id);
                                    }
                                    self.sched.setup = Default::default();
                                    self.dlg = Dlg::Sched;
                                }
                                ui.end_row();
                            }
                        }
                        _ => {}
                    }
                }));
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
        // as in the original: a row of buttons that choose what the tree shows, then a search box
        egui::Frame::NONE.fill(c2()).inner_margin(egui::Margin::symmetric(4, 2)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (k, (name, tip)) in BROWSE.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                    let on = self.browse == k;
                    if on {
                        ui.painter().rect(r, 2.0, selected(), Stroke::new(1.0, focus()), egui::StrokeKind::Middle);
                    } else if resp.hovered() {
                        ui.painter().rect(r, 2.0, hover(), Stroke::new(1.0, halo()), egui::StrokeKind::Middle);
                    }
                    browse_icon(ui.painter(), r.shrink(4.0), k);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, *name));
                    if resp.on_hover_text(format!("{name}\n{tip}")).clicked() {
                        self.browse = k;
                    }
                }
            });
        });
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.browse_find).hint_text("🔍  Search").desired_width(f32::INFINITY));
        });
        let find = self.browse_find.trim().to_lowercase();
        // a new choice of button or new search words open what they show (once: it can be closed again)
        let changed = ui.data_mut(|d| {
            let key = egui::Id::new("browse_last");
            let now = (self.browse, find.clone());
            let was = d.get_temp::<(usize, String)>(key);
            d.insert_temp(key, now.clone());
            was.is_some_and(|w| w != now)
        });
        let force = |on: bool| (changed && on).then_some(true);
        let shows = |k: usize| self.browse == 0 || self.browse == k;
        let (views, legends, schedules, sheets, families, groups, links) = (shows(1), shows(2), shows(3), shows(4), shows(5), shows(6), shows(7));
        egui::ScrollArea::vertical().id_salt("browser_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(3.0);
            ui.spacing_mut().indent = 14.0;
            ui.visuals_mut().indent_has_left_vline = false;
            if views {
                const KINDS: [ViewKind; 6] = [ViewKind::Plan, ViewKind::Ceiling, ViewKind::ThreeD, ViewKind::Elevation, ViewKind::Section, ViewKind::Drafting];
                // as the original does by default: by discipline, then by kind and type of view
                let by_discipline = self.doc.setting("Browser Organization", "Group views by (Discipline/All)", 1) != "All";
                // each discipline, and in it each kind of view with its type, as the views have them
                let mut tree: Vec<(String, Vec<(ViewKind, Option<String>)>)> = vec![];
                let only = self.doc.setting("Browser Organization", "Show only views on sheets (Yes/No)", 1) == "Yes";
                let on_sheet = |v: &View| self.doc.views.iter().any(|s| s.placed.iter().any(|p| p.view == v.id));
                for v in self.doc.views.iter().filter(|v| KINDS.contains(&v.kind) && (find.is_empty() || v.name.to_lowercase().contains(&find)) && (!only || on_sheet(v))) {
                    let d = if by_discipline { view_discipline(v) } else { String::new() };
                    let at = match tree.iter().position(|t| t.0 == d) {
                        Some(at) => at,
                        None => {
                            tree.push((d, vec![]));
                            tree.len() - 1
                        }
                    };
                    let g = (v.kind, view_type(v));
                    if !tree[at].1.contains(&g) {
                        tree[at].1.push(g);
                    }
                }
                tree.sort_by(|a, b| a.0.cmp(&b.0));
                let folder = match &self.browse_pick {
                    Some(BrowsePick::Folder(f)) => Some(*f),
                    _ => None,
                };
                let mut folder_now = None;
                for t in &mut tree {
                    t.1.sort_by(|a, b| (KINDS.iter().position(|k| *k == a.0), &a.1).cmp(&(KINDS.iter().position(|k| *k == b.0), &b.1)));
                }
                let title = if by_discipline { "Views (Discipline)" } else { "Views (all)" };
                let top = BrowsePick::Top("Views", if by_discipline { "Discipline".into() } else { "all".into() });
                let picked = self.browse_pick.as_ref() == Some(&top);
                let (_, now, _) = branch(ui, egui::Id::new("views_root"), title, true, force(true), picked, |ui| {
                    for (d, groups) in &tree {
                        let mut list = |ui: &mut egui::Ui| {
                            for (kind, ty) in groups {
                                let head = view_heading(*kind, ty.as_deref());
                                let pick = |v: &View| v.kind == *kind && view_type(v) == *ty && (!by_discipline || view_discipline(v) == *d);
                                self.view_group(ui, *kind, &head, false, &find, changed, (d.as_str(), &pick));
                            }
                        };
                        if by_discipline {
                            let salt = egui::Id::new(("discipline", d.as_str()));
                            let (r, now, _) = branch(ui, salt, d.as_str(), true, force(true), folder == Some(salt), |ui| list(ui));
                            twig_branch(ui, &r);
                            if now {
                                folder_now = Some(salt);
                            }
                        } else {
                            list(ui);
                        }
                    }
                });
                if now {
                    self.pick_in_browser(top);
                }
                if let Some(f) = folder_now {
                    self.pick_in_browser(BrowsePick::Folder(f));
                }
            }
            if legends {
                self.view_group(ui, ViewKind::Legend, "Legends", true, &find, changed, ("", &|v: &View| v.kind == ViewKind::Legend));
            }
            if schedules {
                self.view_group(ui, ViewKind::Schedule, "Schedules/Quantities (all)", true, &find, changed, ("", &|v: &View| v.kind == ViewKind::Schedule));
            }
            if sheets {
                self.view_group(ui, ViewKind::Sheet, "Sheets (all)", true, &find, changed, ("", &|v: &View| v.kind == ViewKind::Sheet));
            }
            if groups {
                self.browse_groups(ui, &find, changed);
            }
            if links {
                self.browse_links(ui, &find, changed);
            }
            if !families {
                return;
            }
            let folder = match &self.browse_pick {
                Some(BrowsePick::Folder(f)) => Some(*f),
                _ => None,
            };
            let mut folder_now = None;
            let fam_salt = egui::Id::new("families_root");
            let (_, now, _) = branch(ui, fam_salt, "Families", self.browse == 5, force(self.browse == 5 || !find.is_empty()), folder == Some(fam_salt), |ui| {
                for k in ALL_KINDS {
                    let names: Vec<String> = self.doc.types_of(*k).iter().map(|t| t.name.clone()).filter(|n| find.is_empty() || n.to_lowercase().contains(&find) || k.label().to_lowercase().contains(&find)).collect();
                    if names.is_empty() {
                        continue;
                    }
                    let salt = egui::Id::new(("fam", k.label()));
                    let (r, now, _) = branch(ui, salt, k.label(), false, force(!find.is_empty()), folder == Some(salt), |ui| {
                        for n in names {
                            let r = leaf(ui, 5, false, RichText::new(&n)).on_hover_text("Click to place this type");
                            if r.clicked() {
                                self.cur_type.insert(*k, n.clone());
                                if k.geo() == Geo::Tag {
                                    self.set_tool(Tool::Tag(None));
                                } else {
                                    self.set_tool(Tool::Place(*k));
                                }
                            }
                            r.context_menu(|ui| {
                                roomy(ui);
                                if ui.button("Type Properties...").clicked() {
                                    self.type_kind = *k;
                                    self.type_name = n.clone();
                                    self.dlg = Dlg::TypeProps;
                                    ui.close();
                                }
                                if let Some(at) = n.split_once(" : ").and_then(|(f, _)| self.doc.kit.families.iter().position(|x| x.kind == *k && x.name == f)) {
                                    if ui.button("Edit Family...").clicked() {
                                        self.open_families(Some(at));
                                        ui.close();
                                    }
                                }
                            });
                        }
                    });
                    twig_branch(ui, &r);
                    if now {
                        folder_now = Some(salt);
                    }
                }
            });
            if now {
                folder_now = Some(fam_salt);
            }
            if let Some(f) = folder_now {
                self.pick_in_browser(BrowsePick::Folder(f));
            }
        });
    }

    /// As in the original: picking in the Project Browser puts down what the drawing had
    /// selected, and shows the picked thing's properties.
    pub(crate) fn pick_in_browser(&mut self, what: BrowsePick) {
        self.sel.clear();
        self.browse_pick = Some(what);
    }

    /// The detail level a scale gives: from the project's own table when it has one.
    fn detail_at(&self, scale: f64) -> u8 {
        if !self.doc.kit.tables.contains_key("Detail Level Table") {
            return detail_for_scale(self.doc.units, scale);
        }
        let mut rows: Vec<(f64, u8)> = self.doc.table("Detail Level Table").iter().filter_map(|r| Some((r.get(1)?.trim().parse().ok()?, match r[0].as_str() { "Fine" => 2, "Medium" => 1, _ => 0 }))).collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.iter().find(|r| scale < r.0).map(|r| r.1).unwrap_or(0)
    }

    /// Groups: those made here (elements that share a group), and those that came with a file.
    fn browse_groups(&mut self, ui: &mut egui::Ui, find: &str, changed: bool) {
        let mut made: Vec<(Id, usize)> = vec![];
        for e in &self.doc.elems {
            if e.group != 0 {
                match made.iter_mut().find(|m| m.0 == e.group) {
                    Some(m) => m.1 += 1,
                    None => made.push((e.group, 1)),
                }
            }
        }
        let mut from_file: Vec<(String, usize)> = vec![];
        for g in &self.doc.groups {
            match from_file.iter_mut().find(|m| m.0 == g.ty) {
                Some(m) => m.1 += 1,
                None => from_file.push((g.ty.clone(), 1)),
            }
        }
        let salt = egui::Id::new("groups_root");
        let picked = self.browse_pick == Some(BrowsePick::Folder(salt));
        let (_, now, _) = branch(ui, salt, "Groups", self.browse == 6, (changed && (self.browse == 6 || !find.is_empty())).then_some(true), picked, |ui| {
            if made.is_empty() && from_file.is_empty() {
                ui.label(RichText::new("No groups. Select elements and use Create Group (GP).").color(grey_text()));
            }
            for (k, (g, n)) in made.iter().enumerate() {
                let name = format!("Group {} ({} elements)", k + 1, n);
                if !find.is_empty() && !name.to_lowercase().contains(find) {
                    continue;
                }
                if ui.selectable_label(false, name).on_hover_text("Click to select the group").clicked() {
                    self.sel = self.doc.elems.iter().filter(|e| e.group == *g).map(|e| e.id).collect();
                }
            }
            for (ty, n) in &from_file {
                let name = format!("{ty} ({n} placed)");
                if find.is_empty() || name.to_lowercase().contains(find) {
                    ui.label(name).on_hover_text("Came with the file: what it holds stands in the project on its own");
                }
            }
        });
        if now {
            self.pick_in_browser(BrowsePick::Folder(salt));
        }
    }
    /// Linked files, by kind.
    fn browse_links(&mut self, ui: &mut egui::Ui, find: &str, changed: bool) {
        let mut open = false;
        let salt = egui::Id::new("links_root");
        let picked = self.browse_pick == Some(BrowsePick::Folder(salt));
        let (_, now, _) = branch(ui, salt, "Links", self.browse == 7, (changed && (self.browse == 7 || !find.is_empty())).then_some(true), picked, |ui| {
            if self.doc.kit.links.is_empty() {
                ui.label(RichText::new("Nothing is linked. Use the Link panel on the Insert tab.").color(grey_text()));
            }
            for l in &self.doc.kit.links {
                let name = format!("{} ({}{})", l.name, l.what, if l.loaded { "" } else { ", unloaded" });
                if (find.is_empty() || name.to_lowercase().contains(find)) && ui.selectable_label(false, name).on_hover_text(format!("{}\nClick to manage links", l.path)).clicked() {
                    open = true;
                }
            }
        });
        if now {
            self.pick_in_browser(BrowsePick::Folder(salt));
        }
        if open {
            self.cmd("manage_links", ui.ctx());
        }
    }

    fn view_group(&mut self, ui: &mut egui::Ui, kind: ViewKind, title: &str, always: bool, find: &str, changed: bool, (salt, pick): (&str, &dyn Fn(&View) -> bool)) {
        let sort = self.doc.setting("Browser Organization", "Sort views by (Name/Level/Scale)", 1);
        let only = self.doc.setting("Browser Organization", "Show only views on sheets (Yes/No)", 1) == "Yes" && !matches!(kind, ViewKind::Sheet);
        let key = |v: &View| match sort.as_str() {
            "Level" => self.doc.elev(v.level),
            "Scale" => v.scale,
            _ => 0.0,
        };
        let mut views: Vec<&View> = self.doc.views.iter().filter(|v| pick(v) && (!only || self.doc.views.iter().any(|s| s.placed.iter().any(|p| p.view == v.id)))).collect();
        views.sort_by(|a, b| key(a).total_cmp(&key(b)));
        let mut items: Vec<(Id, String)> = views.into_iter().map(|v| (v.id, if kind == ViewKind::Sheet { format!("{} - {}", v.sheet_no, v.name) } else { v.name.clone() })).filter(|(_, n)| find.is_empty() || n.to_lowercase().contains(find)).collect();
        if kind != ViewKind::Plan && kind != ViewKind::Ceiling && !matches!(sort.as_str(), "Level" | "Scale") {
            items.sort_by(|a, b| a.1.cmp(&b.1));
        }
        if items.is_empty() && (!always || !find.is_empty()) {
            return;
        }
        let picture = match kind {
            ViewKind::Legend => 2,
            ViewKind::Schedule => 3,
            ViewKind::Sheet => 4,
            _ => 1,
        };
        let salt = egui::Id::new(("views", salt, title));
        // the top of the schedules and of the sheets shows how the browser sorts them
        let me = match kind {
            ViewKind::Schedule if always => BrowsePick::Top("Schedules", "all".into()),
            ViewKind::Sheet if always => BrowsePick::Top("Sheets", "all".into()),
            _ => BrowsePick::Folder(salt),
        };
        let picked = self.browse_pick.as_ref() == Some(&me);
        let (r, now, _) = branch(ui, salt, title, true, changed.then_some(true), picked, |ui| {
            for (id, name) in items {
                // the open view in bold, as in the original; a click picks it, a double click opens it
                let shown = if self.active == id { RichText::new(name.clone()).strong() } else { RichText::new(name.clone()) };
                let r = leaf(ui, picture, self.browse_pick == Some(BrowsePick::View(id)), shown);
                if r.double_clicked() {
                    self.open_view(id);
                } else if r.clicked() {
                    self.pick_in_browser(BrowsePick::View(id));
                }
                r.context_menu(|ui| {
                    roomy(ui);
                    if ui.button("Open").clicked() {
                        self.open_view(id);
                        ui.close();
                    }
                    if ui.button("Rename...").clicked() {
                        self.text_buf = self.doc.view(id).map(|v| v.name.clone()).unwrap_or_default();
                        self.dlg = Dlg::Rename(id);
                        ui.close();
                    }
                    if ui.button("Duplicate").clicked() {
                        self.open_view(id);
                        self.cmd("dup_view", ui.ctx());
                        ui.close();
                    }
                    if ui.button("Delete").clicked() {
                        if self.doc.views.len() > 1 {
                            self.push_undo();
                            self.doc.remove_view(id);
                            self.status = format!("Deleted the view \"{}\".", name);
                        } else {
                            self.status = "A project keeps at least one view.".into();
                        }
                        ui.close();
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
        if now {
            self.pick_in_browser(me);
        }
        // (the groups at the top of the tree hang from nothing)
        if !matches!(kind, ViewKind::Legend | ViewKind::Schedule | ViewKind::Sheet) {
            twig_branch(ui, &r);
        }
    }

    pub fn view_tabs(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        egui::Panel::top("view_tabs").exact_size(32.0).frame(bar(c2())).show(root, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                let mut close: Option<Id> = None;
                let mut go: Option<Id> = None;
                for id in self.open.clone() {
                    let Some(v) = self.doc.view(id) else { continue };
                    let name = if v.kind == ViewKind::Sheet { format!("{} - {}", v.sheet_no, v.name) } else { v.name.clone() };
                    let on = id == self.active;
                    let picture = match v.kind {
                        ViewKind::Legend => 2,
                        ViewKind::Schedule => 3,
                        ViewKind::Sheet => 4,
                        _ => 1,
                    };
                    egui::Frame::NONE.fill(if on { pick(0xFFFFFF, 0x4E5A6E) } else { c2() }).stroke(Stroke::new(1.0, if on { focus() } else { c3() })).inner_margin(egui::Margin::symmetric(7, 3)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        // a small picture of the kind of view before its name, as in the original
                        let (pic, pr) = ui.allocate_exact_size(egui::vec2(13.0, 13.0), egui::Sense::click());
                        browse_icon(ui.painter(), pic, picture);
                        if pr.clicked() {
                            go = Some(id);
                        }
                        if ui.add(egui::Label::new(RichText::new(name).size(13.0)).sense(egui::Sense::click())).clicked() {
                            go = Some(id);
                        }
                        if ui.add(egui::Button::new(RichText::new("×").size(14.0)).frame(false)).clicked() {
                            close = Some(id);
                        }
                    });
                }
                // at the right end, as in the original: the list of the open views
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(4.0);
                    let r = ui.add(egui::Button::new(RichText::new("⏷").size(12.0)).frame(false)).on_hover_text("The open views");
                    let pid = ui.make_persistent_id("open views list");
                    if r.clicked() {
                        egui::Popup::toggle_id(ui.ctx(), pid);
                    }
                    crate::ui::popup_below(ui, pid, &r, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                        ui.set_min_width(220.0);
                        roomy(ui);
                        for id in self.open.clone() {
                            let Some(v) = self.doc.view(id) else { continue };
                            let name = if v.kind == ViewKind::Sheet { format!("{} - {}", v.sheet_no, v.name) } else { format!("{}: {}", v.kind.one(), v.name) };
                            if ui.selectable_label(id == self.active, name).clicked() {
                                go = Some(id);
                            }
                        }
                        ui.separator();
                        if ui.add_enabled(self.open.len() > 1, egui::Button::new("Close Inactive Views")).clicked() {
                            self.cmd("close_inactive", ui.ctx());
                        }
                    });
                });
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

    pub fn view_bar(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        egui::Panel::bottom("view_bar").exact_size(31.0).frame(bar(c1())).show(root, |ui| {
            ui.horizontal_centered(|ui| {
                let v0 = self.av();
                let mut v = v0.clone();
                let u = self.doc.units;
                // as in the original: the scale as words, then small pictures that open lists
                ui.spacing_mut().item_spacing.x = 1.0;
                let hide = self.hides.get(&v.id).cloned().unwrap_or_default();
                let mut run: Option<&str> = None;
                if !matches!(v.kind, ViewKind::Schedule | ViewKind::Sheet) {
                    let scales: &[f64] = if u == UnitSys::Metric { &[1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 500.0, 1000.0] } else { &[1.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0, 96.0, 128.0, 192.0, 384.0] };
                    let r = ui.add(egui::Button::new(scale_text(v.scale, u)).frame(false).min_size(egui::vec2(if u == UnitSys::Metric { 58.0 } else { 96.0 }, 22.0))).on_hover_text("View Scale");
                    bar_list(ui, &r, "vb_scale", |ui| {
                        for s in scales {
                            ui.selectable_value(&mut v.scale, *s, scale_text(*s, u));
                        }
                    });
                    let r = bar_picture(ui, "vb_detail", &format!("Detail Level: {}", DETAIL[v.detail.min(2) as usize]), false);
                    bar_list(ui, &r, "vb_detail", |ui| {
                        for (i, n) in DETAIL.iter().enumerate() {
                            ui.selectable_value(&mut v.detail, i as u8, *n);
                        }
                    });
                    let r = bar_picture(ui, "vb_style", &format!("Visual Style: {}", STYLE[v.style.min(4) as usize]), false);
                    bar_list(ui, &r, "vb_style", |ui| {
                        for (i, n) in STYLE.iter().enumerate() {
                            ui.selectable_value(&mut v.style, i as u8, *n);
                        }
                    });
                    let r = bar_picture(ui, "vb_sun", "Sun and shadows", false);
                    bar_list(ui, &r, "vb_sun", |ui| {
                        if ui.button("Solar Study...").clicked() {
                            run = Some("solar_study");
                            ui.close();
                        }
                        if ui.button("Sun Settings...").clicked() {
                            run = Some("sun_settings");
                            ui.close();
                        }
                    });
                }
                let temp = !hide.isolate.is_empty() || !hide.temp_hide.is_empty();
                let r = bar_picture(ui, "vb_hide", "Temporary Hide/Isolate", temp);
                bar_list(ui, &r, "vb_hide", |ui| {
                    let any = !self.sel.is_empty();
                    for (label, id, needs) in [("Isolate Element", "isolate", true), ("Hide Element", "temp_hide", true), ("Reset Temporary Hide/Isolate", "reset_hide", false), ("Hide in View", "hide_elem", true), ("Hide Category in View", "hide_cat", true), ("Unhide All in View", "unhide_all", false)] {
                        if ui.add_enabled(any || !needs, egui::Button::new(label)).clicked() {
                            run = Some(id);
                            ui.close();
                        }
                    }
                });
                if bar_picture(ui, "vb_reveal", "Reveal Hidden Elements: show what is hidden in this view, in magenta", hide.reveal).clicked() {
                    run = Some("reveal");
                }
                if bar_picture(ui, "vb_zoom", "Zoom to Fit (ZF)", false).clicked() {
                    run = Some("zoom_fit");
                }
                if temp {
                    ui.add_space(6.0);
                    if ui.add(egui::Button::new(RichText::new("Temporary Hide/Isolate: Reset").color(pick(0x00788C, 0x7FD3E4))).frame(false)).clicked() {
                        run = Some("reset_hide");
                    }
                }
                if let Some(id) = run {
                    self.cmd(id, ctx);
                }
                if v.kind == ViewKind::ThreeD {
                    ui.separator();
                    ui.label(RichText::new("Right-drag to orbit, middle-drag to pan, wheel to zoom").color(grey_text()));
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
            Dlg::Sched => "Schedule Fields, Filters and Sorting",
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
            Dlg::DimValue(_) => "Change What It Measures",
            Dlg::Discard(_) => "Save Changes?",
            Dlg::Original => "Revit File",
            Dlg::More(t) | Dlg::Kit(t) => t,
            Dlg::None => "",
        };
        egui::Window::new(title).open(&mut open).collapsible(false).resizable(true).pivot(egui::Align2::CENTER_CENTER).default_pos(ctx.content_rect().center()).show(ctx, |ui| match dlg.clone() {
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
                ui.label(RichText::new("The length snap steps switch with the units. Sizes already drawn stay the same.").color(grey_text()));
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
                ui.label(RichText::new("Separate steps with ; - the step used depends on how far you are zoomed in.").color(grey_text()));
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
                if let Some(at) = self.type_name.split_once(" : ").and_then(|(f, t)| self.doc.kit.families.iter().position(|x| x.kind == k && x.name == f && x.types.iter().any(|y| y.name == t))) {
                    ui.add_space(4.0);
                    ui.label("This type belongs to a family made in this project, which gives it its sizes.");
                    if ui.button("Edit Family...").clicked() {
                        self.open_families(Some(at));
                    }
                    return;
                }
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
                    ui.label(RichText::new(format!("Used by {} element(s)", used)).color(grey_text()));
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
                use crate::sched_ui::OTHER_LISTS;
                let other = OTHER_LISTS.iter().find(|o| o.0 == self.sched.other);
                egui::ComboBox::from_id_salt("ns_kind").width(220.0).selected_text(other.map(|o| o.1).unwrap_or(self.sched_kind.label())).show_ui(ui, |ui| {
                    for k in ALL_KINDS.iter().filter(|k| !k.is_anno()) {
                        if ui.selectable_label(other.is_none() && self.sched_kind == *k, k.label()).clicked() {
                            self.sched_kind = *k;
                            self.sched.other.clear();
                        }
                    }
                    ui.separator();
                    for (o, name) in OTHER_LISTS {
                        if ui.selectable_label(self.sched.other == o, name).clicked() {
                            self.sched.other = o.into();
                        }
                    }
                });
                ui.add_space(6.0);
                if ui.button("Create Schedule").clicked() {
                    let k = self.sched_kind;
                    let id = self.doc.new_id();
                    let base = format!("{} Schedule", other.map(|o| o.1).unwrap_or(k.label()).trim_end_matches('s'));
                    let mut name = base.clone();
                    let mut n = 2;
                    while self.doc.views.iter().any(|v| v.name == name) {
                        name = format!("{} {}", base, n);
                        n += 1;
                    }
                    let mut v = View { id, kind: ViewKind::Schedule, name: name.clone(), sched_kind: Some(k), ..Default::default() };
                    self.doc.give_columns(&mut v);
                    if let Some(o) = other {
                        v = View { id, ..self.new_list(o.0, name) };
                    }
                    self.doc.views.push(v);
                    self.open_view(id);
                    close = true;
                }
            }
            Dlg::Sched => self.sched_setup(ui),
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
                ui.label(RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).strong());
                ui.label("A building design program made for you with Craft Anything.");
                ui.label("Walls, doors, windows, floors, roofs, stairs, rooms, levels, grids, dimensions, tags, schedules, sheets, ducts and pipes, with plans, elevations, sections and 3D.");
                ui.label(RichText::new("Projects are saved in BIMCraft's own file format. The original program's projects, templates and families can be opened; changed names, numbers, notes, view scales and moved furniture can be saved into a copy of projects and templates.").color(grey_text()));
                ui.label(RichText::new("BIMCraft is free software: you can share and change it under the GNU General Public License, version 3 or any later version. It comes with no warranty. The license's text is the first in the list below.").strong());
                ui.label(RichText::new("Letters: Instrument Sans, (c) 2022 The Instrument Sans Project Authors; where it lacks a sign: Inter, (c) 2016 The Inter Project Authors; both under the SIL Open Font License 1.1.").color(grey_text()));
                ui.separator();
                let lines = license_lines();
                ui.label(format!("BIMCraft is built from {} libraries made by others, each used under its own license (MIT, Apache 2.0, BSD, Zlib, MPL 2.0, OFL and others).", license_count()));
                let key = egui::Id::new("about licenses");
                let mut shown = ui.ctx().data(|m| m.get_temp::<bool>(key)).unwrap_or(false);
                ui.horizontal(|ui| {
                    if ui.button(if shown { "Hide Licenses" } else { "Show Licenses" }).clicked() {
                        shown = !shown;
                    }
                    if ui.button("Save Licenses as Text…").clicked() {
                        if let Some(p) = rfd::FileDialog::new().set_file_name("BIMCraft licenses.txt").add_filter("Text", &["txt"]).save_file() {
                            if let Err(e) = std::fs::write(&p, LICENSES) {
                                self.status = format!("The licenses could not be saved: {e}");
                            }
                        }
                    }
                });
                ui.ctx().data_mut(|m| m.insert_temp(key, shown));
                if shown {
                    // (the list is long: only the lines in sight are laid out)
                    let h = ui.text_style_height(&egui::TextStyle::Monospace);
                    ui.set_min_width(560.0);
                    egui::ScrollArea::both().min_scrolled_height(300.0).max_height(300.0).auto_shrink([false, false]).show_rows(ui, h, lines.len(), |ui, rows| {
                        for l in &lines[rows] {
                            ui.add(egui::Label::new(RichText::new(*l).monospace().size(11.0)).extend());
                        }
                    });
                }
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
                ui.label(RichText::new("Change a type's material in Type Properties.").color(grey_text()));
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
            Dlg::DimValue(id) => {
                if self.doc.get(id).is_none() || self.dim_edit(ui, id, true) {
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

/// What BIMCraft's libraries are used under (written by make-licenses.py from Cargo.lock).
pub const LICENSES: &str = include_str!("../assets/licenses.txt");

fn license_lines() -> &'static [&'static str] {
    static L: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    L.get_or_init(|| LICENSES.lines().collect())
}

/// How many libraries the list names.
fn license_count() -> usize {
    LICENSES.lines().find_map(|l| l.strip_suffix(" libraries:")?.parse().ok()).unwrap_or(0)
}

#[cfg(test)]
mod browser_tests {
    use super::*;

    #[test]
    fn the_license_list_names_every_library() {
        // every library BIMCraft asks for itself, at the version Cargo.lock holds, is in the
        // list, and the list names no library that Cargo.lock no longer holds
        let lock = include_str!("../Cargo.lock");
        let mut held = std::collections::HashSet::new();
        let mut name = "";
        for l in lock.lines() {
            if let Some(n) = l.strip_prefix("name = ") {
                name = n.trim_matches('"');
            } else if let Some(v) = l.strip_prefix("version = ") {
                held.insert(format!("{name} {}", v.trim_matches('"')));
            }
        }
        // (from the line that counts them: BIMCraft's own license stands before it)
        let listed: Vec<&str> = license_lines().iter().skip_while(|l| !l.ends_with(" libraries:")).skip(1).take_while(|l| !l.starts_with("License texts")).filter_map(|l| l.split_once(": ").map(|x| x.0)).filter(|n| !n.contains("(letters")).collect();
        // (and the two fonts BIMCraft brings itself)
        assert_eq!(listed.len() + 2, license_count());
        let stale = "run python3 make-licenses.py after a change of libraries";
        for n in &listed {
            assert!(held.contains(*n), "{n} is listed but not in Cargo.lock: {stale}");
        }
        let toml = include_str!("../Cargo.toml");
        let mut deps = false;
        for l in toml.lines() {
            if l.starts_with('[') {
                deps = l.ends_with("dependencies]");
                continue;
            }
            let Some(dep) = l.split_once(" = ").map(|x| x.0.trim()).filter(|d| deps && !d.is_empty() && !d.starts_with('#')) else { continue };
            assert!(listed.iter().any(|n| n.split(' ').next() == Some(dep)), "{dep} is not in the license list: {stale}");
        }
        assert!(LICENSES.contains("Permission is hereby granted") && LICENSES.contains("Apache License") && LICENSES.contains("SIL OPEN FONT LICENSE"));
    }

    #[test]
    fn properties_show_one_kind_of_a_mixed_selection() {
        let mut app = crate::app::App::with(Doc::sample(), None);
        let walls: Vec<Id> = app.doc.elems.iter().filter(|e| e.kind == Kind::Wall).map(|e| e.id).take(2).collect();
        let door = app.doc.elems.iter().find(|e| e.kind == Kind::Door).map(|e| e.id).unwrap();
        app.sel = vec![walls[0], door, walls[1]];
        let (kinds, ids) = app.prop_pick();
        assert_eq!(kinds, vec![(Kind::Wall, 2), (Kind::Door, 1)]);
        assert_eq!(ids.len(), 3, "what they share, at first");
        app.prop_kind = Some(Kind::Door);
        assert_eq!(app.prop_pick().1, vec![door]);
        // the kind chosen is forgotten once nothing of it is selected
        app.sel = walls.clone();
        assert_eq!(app.prop_pick().1, walls);
        assert_eq!(app.prop_kind, None);
    }
    #[test]
    fn a_pick_in_the_browser_shows_until_something_is_selected() {
        let mut app = crate::app::App::with(Doc::sample(), None);
        let wall = app.doc.elems.iter().find(|e| e.kind == Kind::Wall).map(|e| e.id).unwrap();
        let other = app.doc.views.iter().find(|v| v.id != app.active && v.kind == ViewKind::Plan).map(|v| v.id).unwrap();
        let open = app.active;
        app.sel = vec![wall];
        // picking in the browser puts down the drawing's selection and opens nothing
        app.pick_in_browser(BrowsePick::View(other));
        assert!(app.sel.is_empty() && app.active == open);
        let ctx = egui::Context::default();
        let mut frame = |app: &mut crate::app::App| {
            let _ = ctx.run_ui(egui::RawInput::default(), |ui| app.left_dock(ui));
        };
        frame(&mut app);
        assert_eq!(app.browse_pick, Some(BrowsePick::View(other)), "it stays while nothing is selected");
        // selecting in the drawing takes its place
        app.sel = vec![wall];
        frame(&mut app);
        assert_eq!(app.browse_pick, None);
        // the top of the views shows the browser's own properties, drawn without trouble
        app.sel.clear();
        app.pick_in_browser(BrowsePick::Top("Views", "Discipline".into()));
        frame(&mut app);
        assert!(app.browse_pick.is_some());
    }
    #[test]
    fn what_is_made_goes_into_the_active_workset() {
        let mut app = crate::app::App::with(Doc::sample(), None);
        let before: Vec<Id> = app.doc.elems.iter().map(|e| e.id).collect();
        let add = |app: &mut crate::app::App| {
            app.push_undo();
            let id = app.doc.new_id();
            let mut e = app.doc.elems[0].clone();
            e.id = id;
            e.props.remove("Workset");
            app.doc.elems.push(e);
            app.to_active_workset();
            id
        };
        let first = add(&mut app);
        assert_eq!(app.doc.get(first).unwrap().prop("Workset"), "", "none is active at first");
        app.active_ws = "Workset1".into();
        let second = add(&mut app);
        assert_eq!(app.doc.get(second).unwrap().prop("Workset"), "Workset1");
        assert!(before.iter().all(|i| app.doc.get(*i).unwrap().prop("Workset").is_empty()), "what was there stays as it was");
        // a workset the project does not have is not given
        app.active_ws = "Nobody's".into();
        let third = add(&mut app);
        assert_eq!(app.doc.get(third).unwrap().prop("Workset"), "");
        // the same for the active design option
        app.doc.kit.tables.insert("Design Options".into(), vec![vec!["Entry".into(), "Canopy".into(), "No".into()]]);
        app.active_opt = "Entry: Canopy".into();
        let fourth = add(&mut app);
        assert_eq!(app.doc.get(fourth).unwrap().prop("Option"), "Entry: Canopy");
        assert_eq!(app.doc.get(third).unwrap().prop("Option"), "");
        // a teammate's things, which come in numbered above mine, are never given mine
        app.push_undo();
        let mut theirs = app.doc.elems[0].clone();
        theirs.id = app.doc.next_id + 1_000_000;
        theirs.props.remove("Workset");
        theirs.props.remove("Option");
        app.doc.elems.push(theirs.clone());
        app.to_active_workset();
        assert_eq!(app.doc.get(theirs.id).unwrap().prop("Option"), "");
        // and opening a project ends the active workset and option
        app.load_doc(Doc::sample(), None);
        assert!(app.active_ws.is_empty() && app.active_opt.is_empty());
    }
    #[test]
    fn the_new_symbols_say_what_they_are_placed_on() {
        let mut doc = Doc::sample();
        let lv = doc.levels[0].id;
        let group = doc.new_id();
        let mut beams = vec![];
        for k in 0..3 {
            let mut b = doc.make(Kind::Beam, lv, None);
            b.pts = vec![p2(k as f64 * 2.0, 0.0), p2(k as f64 * 2.0, 8.0)];
            b.group = group;
            beams.push(b.id);
            doc.elems.push(b);
        }
        let mut reo = doc.make(Kind::RebarArea, lv, None);
        reo.ty = "Area Reinforcement 12 mm".into();
        reo.d = 0.2;
        let reo_id = reo.id;
        doc.elems.push(reo);
        let note = |doc: &mut Doc, host: Id, text: &str| {
            let mut t = doc.make(Kind::Tag, lv, None);
            t.host = Some(host);
            t.text = text.into();
            t.pts = vec![p2(1.0, 1.0)];
            doc.tag_text(&t)
        };
        let words = note(&mut doc, beams[1], "<beam system>");
        assert!(words.starts_with("3 x ") && words.contains("at "), "{words}");
        let words = note(&mut doc, reo_id, "<reinforcement>");
        assert!(words.starts_with("Area Reinforcement 12 mm") && words.contains("at "), "{words}");
    }
    #[test]
    fn the_panel_template_leaves_columns_out() {
        let mut doc = Doc::sample();
        let all = crate::reports::run("panel_schedules", &doc, &[], 0).unwrap();
        assert!(all.head.iter().any(|h| h == "Amps"));
        let mut t = crate::panels::usual("Panel Schedule Templates");
        for r in t.iter_mut().filter(|r| r[0] == "Amps" || r[0] == "Panel") {
            r[1] = "No".into();
        }
        doc.kit.tables.insert("Panel Schedule Templates".into(), t);
        let some = crate::reports::run("panel_schedules", &doc, &[], 0).unwrap();
        assert!(!some.head.iter().any(|h| h == "Amps"));
        assert!(some.head.iter().any(|h| h == "Panel"), "the panel always shows");
        assert!(some.rows.iter().all(|r| r.len() == some.head.len()));
    }
    #[test]
    fn a_view_of_a_sheet_is_activated_and_deactivated() {
        let mut app = crate::app::App::with(Doc::sample(), None);
        let ctx = egui::Context::default();
        let sheet = app.doc.views.iter().find(|v| v.kind == ViewKind::Sheet && !v.placed.is_empty()).expect("a sheet with a view").clone();
        app.open_view(sheet.id);
        app.cmd("activate_view", &ctx);
        assert_eq!(app.active, sheet.id, "nothing selected: it stays");
        app.sel = vec![sheet.placed[0].id];
        app.cmd("activate_view", &ctx);
        assert_eq!(app.active, sheet.placed[0].view);
        app.cmd("deactivate_view", &ctx);
        assert_eq!(app.active, sheet.id);
    }
    #[test]
    fn design_options_take_the_selection_and_give_it_back() {
        let mut app = crate::app::App::with(Doc::sample(), None);
        let ctx = egui::Context::default();
        app.doc.kit.tables.insert("Design Options".into(), vec![vec!["Entry".into(), "Canopy".into(), "No".into()]]);
        let id = app.doc.elems[0].id;
        app.sel = vec![id];
        app.cmd("opt_add", &ctx);
        assert_eq!(app.doc.get(id).unwrap().prop("Option"), "", "nothing while the main model is active");
        app.active_opt = "Entry: Canopy".into();
        app.cmd("opt_add", &ctx);
        assert_eq!(app.doc.get(id).unwrap().prop("Option"), "Entry: Canopy");
        app.active_opt.clear();
        app.cmd("opt_pick", &ctx);
        assert_eq!(app.active_opt, "Entry: Canopy");
        // an option the project no longer has is not given
        app.doc.kit.tables.insert("Design Options".into(), vec![]);
        let other = app.doc.elems[1].id;
        app.sel = vec![other];
        app.cmd("opt_add", &ctx);
        assert_eq!(app.doc.get(other).unwrap().prop("Option"), "");
    }
    #[test]
    fn pinned_things_are_picked_only_while_allowed() {
        let mut app = crate::app::App::with(Doc::sample(), None);
        let id = app.doc.elems[0].id;
        assert!(app.may_pick(id));
        app.doc.elems[0].pinned = true;
        assert!(app.may_pick(id), "allowed at first, as in the original");
        app.sel_pinned = false;
        assert!(!app.may_pick(id));
        app.doc.elems[0].pinned = false;
        assert!(app.may_pick(id));
    }
    #[test]
    fn views_are_grouped_as_the_original_groups_them() {
        let mut v = View { kind: ViewKind::Plan, ..Default::default() };
        // made here: Architectural, and the kind's own heading
        assert_eq!(view_discipline(&v), "Architectural");
        assert_eq!(view_heading(v.kind, view_type(&v).as_deref()), "Floor Plans");
        assert_eq!(view_heading(ViewKind::Section, None), "Sections (Building Section)");
        // from a file: its discipline, and its type after the family's name
        v.words = vec![(-1005163, "Electrical".into()), (-1139998, "Floor Plan: Lighting Plan".into())];
        assert_eq!(view_discipline(&v), "Electrical");
        assert_eq!(view_heading(v.kind, view_type(&v).as_deref()), "Floor Plans (Lighting Plan)");
    }
}
