//! The home screen: what shows when no project is open (after Close Project), with large
//! buttons to start a new project or open one, and the projects used last.

use crate::app::App;
use crate::ui::{c1, c2, c3, focus, grey_text, halo, hover, pick};
use eframe::egui::{self, Color32, RichText, Sense, Stroke};
use std::path::Path;

/// What can be done from the home screen: starting or opening a project, and what is about
/// the program itself rather than a project.
pub fn allowed(id: &str) -> bool {
    matches!(id, "new" | "new_imperial" | "open" | "open_sample" | "exit" | "about" | "shortcuts" | "options" | "close_project") || id.starts_with("theme") || id.starts_with("look")
}

/// One project of the list: its name, its folder, when it last changed, and what kind of file.
struct Recent {
    path: String,
    name: String,
    folder: String,
    when: String,
    kind: &'static str,
    there: bool,
}
fn recent(path: &str) -> Recent {
    let p = Path::new(path);
    let meta = std::fs::metadata(p).ok().filter(|m| m.is_file());
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let when = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| crate::files_out::time_text(d.as_secs() as i64).replace('T', " ")).map(|t| t[..16.min(t.len())].to_string()).unwrap_or_default();
    Recent {
        path: path.to_string(),
        name: p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string()),
        folder: p.parent().map(|f| f.display().to_string()).unwrap_or_default(),
        when,
        kind: match ext.as_str() {
            "rvt" => "Revit project",
            "rte" => "Revit template",
            _ => "BIMCraft project",
        },
        there: meta.is_some(),
    }
}

impl App {
    /// The whole window, while no project is open.
    pub fn home_screen(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        let mut run: Option<String> = None;
        let round = crate::frame::corner(&ctx);
        egui::Panel::top("qat").exact_size(crate::frame::HIGH).frame(egui::Frame::new().fill(c2()).corner_radius(egui::CornerRadius { nw: round as u8, ne: round as u8, sw: 0, se: 0 })).show(root, |ui| {
            ui.horizontal_centered(|ui| run = self.title_bar(ui));
        });
        let mut open: Option<String> = None;
        let mut forget: Option<String> = None;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(c1()).inner_margin(egui::Margin::same(32)).corner_radius(egui::CornerRadius { nw: 0, ne: 0, sw: round as u8, se: round as u8 })).show(root, |ui| {
            ui.horizontal_top(|ui| {
                // the left: the program, and the large buttons
                ui.vertical(|ui| {
                    ui.set_width(270.0);
                    ui.horizontal(|ui| {
                        let key = egui::Id::new("home icon");
                        let kept: Option<egui::TextureHandle> = ui.ctx().data(|m| m.get_temp(key));
                        let icon = kept.unwrap_or_else(|| {
                            let t = ui.ctx().load_texture("home icon", egui::ColorImage::from_rgba_unmultiplied([128, 128], &crate::icon::draw(128)), egui::TextureOptions::LINEAR);
                            ui.ctx().data_mut(|m| m.insert_temp(key, t.clone()));
                            t
                        });
                        ui.add(egui::Image::new(&icon).fit_to_exact_size(egui::vec2(48.0, 48.0)));
                        ui.vertical(|ui| {
                            ui.label(RichText::new("BIMCraft").size(24.0).strong());
                            ui.label(RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).color(grey_text()));
                        });
                    });
                    ui.add_space(28.0);
                    for (id, icon_id, title, words) in [
                        ("new", "new", "New Project", "In millimetres"),
                        ("new_imperial", "new", "New Project", "In feet and inches"),
                        ("open", "open", "Open...", "A BIMCraft or Revit file"),
                        ("open_sample", "roof", "Sample House", "A small house to look around in"),
                    ] {
                        if big_button(ui, icon_id, title, words) {
                            run = Some(id.to_string());
                        }
                        ui.add_space(10.0);
                    }
                    // (no status bar here: why a file did not open shows under the buttons)
                    if self.status != "Ready" && !self.status.is_empty() {
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(RichText::new(&self.status).color(grey_text())).wrap());
                    }
                });
                ui.add_space(36.0);
                // the right: the projects used last
                ui.vertical(|ui| {
                    ui.label(RichText::new("Recent Projects").size(18.0).strong());
                    ui.add_space(12.0);
                    let list: Vec<Recent> = self.kit.opts.recent.iter().map(|p| recent(p)).collect();
                    if list.is_empty() {
                        ui.label(RichText::new("Projects you open or save show here.").color(grey_text()));
                        return;
                    }
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let per_row = ((ui.available_width() + 14.0) / (CARD.x + 14.0)).floor().max(1.0) as usize;
                        for row in list.chunks(per_row) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 14.0;
                                for r in row {
                                    match card(ui, r) {
                                        Some(true) => open = Some(r.path.clone()),
                                        Some(false) => forget = Some(r.path.clone()),
                                        None => {}
                                    }
                                }
                            });
                            ui.add_space(14.0);
                        }
                    });
                });
            });
        });
        if let Some(p) = forget {
            self.kit.opts.recent.retain(|x| *x != p);
            if self.shot.is_none() {
                self.kit.opts.save();
            }
        }
        if let Some(p) = open {
            self.open_path(p.into());
        }
        if let Some(id) = run {
            self.cmd(&id, &ctx);
        }
    }
}

const CARD: egui::Vec2 = egui::vec2(250.0, 112.0);

/// A large button with a picture, a name and a line under it. True when clicked.
fn big_button(ui: &mut egui::Ui, icon_id: &str, title: &str, words: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(270.0, 62.0), Sense::click());
    let p = ui.painter();
    let (fill, line) = if resp.hovered() { (hover(), Stroke::new(1.0, halo())) } else { (c3(), Stroke::new(1.0, pick(0xD0D4DA, 0x3A4350))) };
    p.rect(rect, 6.0, fill, line, egui::StrokeKind::Inside);
    crate::ui::icon(p, egui::Rect::from_center_size(egui::pos2(rect.left() + 30.0, rect.center().y), egui::vec2(28.0, 28.0)), icon_id, title);
    let ink = ui.visuals().text_color();
    p.text(egui::pos2(rect.left() + 58.0, rect.top() + 13.0), egui::Align2::LEFT_TOP, title, egui::FontId::new(15.0, crate::ui::heavy()), ink);
    let job = {
        let mut j = egui::text::LayoutJob::simple_singleline(words.to_string(), egui::FontId::proportional(12.0), grey_text());
        j.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 70.0);
        j
    };
    let g = ui.ctx().fonts_mut(|f| f.layout_job(job));
    p.galley(egui::pos2(rect.left() + 58.0, rect.top() + 35.0), g, ink);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A project in the list: Some(true) to open it, Some(false) to take it off the list.
fn card(ui: &mut egui::Ui, r: &Recent) -> Option<bool> {
    let (rect, resp) = ui.allocate_exact_size(CARD, Sense::click());
    let resp = resp.on_hover_text(&r.path);
    let p = ui.painter().clone();
    let (fill, line) = if resp.hovered() && r.there { (hover(), Stroke::new(1.0, focus())) } else { (c3(), Stroke::new(1.0, pick(0xD0D4DA, 0x3A4350))) };
    p.rect(rect, 6.0, fill, line, egui::StrokeKind::Inside);
    // a band of colour by the kind of file
    let band = egui::Rect::from_min_size(rect.min, egui::vec2(6.0, rect.height()));
    let tint = if !r.there { pick(0xB8BDC4, 0x4A515C) } else if r.kind == "BIMCraft project" { pick(0x0160BF, 0x4A8BAD) } else { pick(0x2E8B57, 0x5DB585) };
    p.rect_filled(band, egui::CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 }, tint);
    let ink = if r.there { ui.visuals().text_color() } else { grey_text() };
    let fit = |t: &str, size: f32, font: egui::FontFamily, color: Color32| {
        let mut j = egui::text::LayoutJob::simple_singleline(t.to_string(), egui::FontId::new(size, font), color);
        j.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 34.0);
        ui.ctx().fonts_mut(|f| f.layout_job(j))
    };
    let x = rect.left() + 20.0;
    p.galley(egui::pos2(x, rect.top() + 14.0), fit(&r.name, 15.0, crate::ui::heavy(), ink), ink);
    p.galley(egui::pos2(x, rect.top() + 38.0), fit(r.kind, 12.0, egui::FontFamily::Proportional, grey_text()), ink);
    p.galley(egui::pos2(x, rect.top() + 56.0), fit(&r.folder, 12.0, egui::FontFamily::Proportional, grey_text()), ink);
    let last = if r.there { format!("Changed {}", r.when) } else { "Not found".to_string() };
    p.galley(egui::pos2(x, rect.top() + 82.0), fit(&last, 12.0, egui::FontFamily::Proportional, grey_text()), ink);
    // a small cross to take it off the list, on hover
    let cross = egui::Rect::from_center_size(egui::pos2(rect.right() - 16.0, rect.top() + 16.0), egui::vec2(20.0, 20.0));
    let mut out = None;
    if resp.hovered() || ui.rect_contains_pointer(cross) {
        let c = ui.interact(cross, ui.id().with(("forget", &r.path)), Sense::click()).on_hover_text("Take it off this list (the file stays)");
        let col = if c.hovered() { ink } else { grey_text() };
        let s = Stroke::new(1.4, col);
        let k = 4.5;
        p.line_segment([cross.center() + egui::vec2(-k, -k), cross.center() + egui::vec2(k, k)], s);
        p.line_segment([cross.center() + egui::vec2(-k, k), cross.center() + egui::vec2(k, -k)], s);
        if c.clicked() {
            out = Some(false);
        }
    }
    if out.is_none() && resp.clicked() && r.there && !ui.rect_contains_pointer(cross) {
        out = Some(true);
    }
    if r.there {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    out
}
