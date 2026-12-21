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

/// How a project's file is named in the list (its full path, as the system spells it).
pub fn key(p: &Path) -> String {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf()).display().to_string()
}
/// Where the home screen's picture of a project is kept: in the program's own folder, named
/// by a number made from the project's path.
pub fn pic_path(p: &Path) -> Option<std::path::PathBuf> {
    let mut n: u64 = 0xcbf29ce484222325;
    for b in key(p).bytes() {
        n = (n ^ b as u64).wrapping_mul(0x100000001b3);
    }
    Some(crate::panels::own_folder()?.join("pictures").join(format!("{n:016x}.png")))
}
/// Writes a picture of a project (PNG bytes), only for the person.
pub fn keep_pic(to: &Path, png: &[u8]) {
    if let Some(dir) = to.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = crate::files_out::write_private(to, png);
}

/// One project of the list: its name, its folder, when it last changed, and what kind of file.
struct Recent {
    path: String,
    name: String,
    folder: String,
    when: String,
    kind: &'static str,
    there: bool,
    pic: Option<std::path::PathBuf>,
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
        pic: pic_path(p).filter(|f| f.is_file()),
    }
}

impl App {
    /// The picture of a project in the list, read once and again when it is written anew.
    fn pic_of(&mut self, ctx: &egui::Context, r: &Recent) -> Option<egui::TextureHandle> {
        let f = r.pic.as_ref()?;
        let when = std::fs::metadata(f).and_then(|m| m.modified()).ok()?;
        if let Some((t, tex)) = self.home_pics.get(&r.path) {
            if *t == when {
                return Some(tex.clone());
            }
        }
        let img = image::load_from_memory(&std::fs::read(f).ok()?).ok()?;
        let img = if img.width() > 640 || img.height() > 640 { img.thumbnail(640, 640) } else { img };
        let rgba = img.to_rgba8();
        let tex = ctx.load_texture(format!("home picture {}", r.path), egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()), egui::TextureOptions::LINEAR);
        self.home_pics.insert(r.path.clone(), (when, tex.clone()));
        Some(tex)
    }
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
                                    let pic = self.pic_of(&ctx, r);
                                    match card(ui, r, pic) {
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

const CARD: egui::Vec2 = egui::vec2(250.0, 232.0);
/// the picture's part of a card, above its words
const PIC_HIGH: f32 = 150.0;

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
fn card(ui: &mut egui::Ui, r: &Recent, pic: Option<egui::TextureHandle>) -> Option<bool> {
    let (rect, resp) = ui.allocate_exact_size(CARD, Sense::click());
    let resp = resp.on_hover_text(&r.path);
    let p = ui.painter().clone();
    let (fill, line) = if resp.hovered() && r.there { (hover(), Stroke::new(1.0, focus())) } else { (c3(), Stroke::new(1.0, pick(0xD0D4DA, 0x3A4350))) };
    p.rect(rect, 6.0, fill, line, egui::StrokeKind::Inside);
    // the picture on top, filling its part (cut at the sides or ends to keep its shape)
    let top = egui::Rect::from_min_size(rect.min + egui::vec2(1.0, 1.0), egui::vec2(rect.width() - 2.0, PIC_HIGH));
    let round = egui::CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 };
    p.rect_filled(top, round, pick(0xE4E7EB, 0x2B323C));
    if let Some(t) = &pic {
        let [w, h] = t.size().map(|v| v as f32);
        let (box_w, box_h) = (top.width(), top.height());
        let s = (box_w / w).max(box_h / h);
        let (u, v) = ((box_w / (w * s)).min(1.0), (box_h / (h * s)).min(1.0));
        let uv = egui::Rect::from_min_max(egui::pos2((1.0 - u) / 2.0, (1.0 - v) / 2.0), egui::pos2((1.0 + u) / 2.0, (1.0 + v) / 2.0));
        let tint = if r.there { Color32::WHITE } else { Color32::from_white_alpha(90) };
        egui::Image::new(t).uv(uv).tint(tint).corner_radius(round).paint_at(ui, top);
    } else {
        let id = if r.kind == "BIMCraft project" { "new" } else { "open" };
        crate::ui::icon(&p, egui::Rect::from_center_size(top.center(), egui::vec2(40.0, 40.0)), id, r.kind);
    }
    p.line_segment([top.left_bottom(), top.right_bottom()], Stroke::new(1.0, pick(0xD0D4DA, 0x3A4350)));
    let ink = if r.there { ui.visuals().text_color() } else { grey_text() };
    let fit = |t: &str, size: f32, font: egui::FontFamily, color: Color32| {
        let mut j = egui::text::LayoutJob::simple_singleline(t.to_string(), egui::FontId::new(size, font), color);
        j.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 28.0);
        ui.ctx().fonts_mut(|f| f.layout_job(j))
    };
    let x = rect.left() + 14.0;
    let y = top.bottom() + 10.0;
    p.galley(egui::pos2(x, y), fit(&r.name, 15.0, crate::ui::heavy(), ink), ink);
    let last = if r.there { format!("{}  \u{b7}  {}", r.when, r.kind) } else { format!("Not found  \u{b7}  {}", r.kind) };
    p.galley(egui::pos2(x, y + 24.0), fit(&last, 12.0, egui::FontFamily::Proportional, grey_text()), ink);
    p.galley(egui::pos2(x, y + 42.0), fit(&r.folder, 12.0, egui::FontFamily::Proportional, grey_text()), ink);
    // a small cross to take it off the list, on hover
    let cross = egui::Rect::from_center_size(egui::pos2(rect.right() - 16.0, rect.top() + 16.0), egui::vec2(22.0, 22.0));
    let mut out = None;
    if resp.hovered() || ui.rect_contains_pointer(cross) {
        let c = ui.interact(cross, ui.id().with(("forget", &r.path)), Sense::click()).on_hover_text("Take it off this list (the file stays)");
        // (on a round patch, to stand out on any picture)
        p.circle_filled(cross.center(), 11.0, if c.hovered() { c3() } else { Color32::from_black_alpha(110) });
        let col = if c.hovered() { ink } else { Color32::WHITE };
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
