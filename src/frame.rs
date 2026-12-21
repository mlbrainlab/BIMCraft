//! The window's own top bar: the quick buttons, the title and the window buttons on one line.
//! The system draws no title bar; dragging the bar, its double click and the window's edges
//! do what they do on any other window.
//!
//! On macOS the system's three buttons stay (drawn by the system at the left of this bar), and
//! the bar takes the place of the system's title bar, as other Mac programs with a toolbar do.

use crate::app::App;
use crate::ui::{focus, hover, icon, pick, selected, halo};
use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, ResizeDirection, Sense, Stroke, ViewportCommand};

pub const HIGH: f32 = if MAC { 32.0 } else { 36.0 };
/// macOS: room at the left of the bar for the system's three window buttons.
const MAC_BUTTONS: f32 = 74.0;
/// Width of one window button.
const WIDE: f32 = 46.0;
/// How near the edge the window is taken to resize it, and how far from a corner both sides go.
const EDGE: f32 = 5.0;
const CORNER: f32 = 14.0;
/// macOS keeps its own window buttons, in the bar.
const MAC: bool = cfg!(target_os = "macos");

/// Linux: the window draws its own frame, and is see-through where its corners are rounded
/// off. (macOS rounds a window's corners itself, and Windows 11 does when asked: see `soften`.)
pub const ROUNDED: bool = cfg!(target_os = "linux");
/// How round the window's corners are, as other windows on Ubuntu's desktop draw them.
pub const ROUND: f32 = 18.0;

/// The window without the system's title bar (macOS: its window buttons stay, over the bar).
pub fn plain(v: egui::ViewportBuilder) -> egui::ViewportBuilder {
    if MAC {
        v.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false)
    } else {
        v.with_decorations(false).with_transparent(ROUNDED)
    }
}
/// The rounding of the window's outer corners now: none when it fills the screen.
pub fn corner(ctx: &egui::Context) -> f32 {
    let filled = ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false));
    if ROUNDED && !filled {
        ROUND
    } else {
        0.0
    }
}
/// Asks Windows for the shadow and the round corners other windows have.
#[cfg(target_os = "windows")]
pub fn soften(cc: &eframe::CreationContext<'_>) {
    use eframe::wgpu::rwh::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    use windows_sys::Win32::UI::Controls::MARGINS;
    let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) else { return };
    let h = h.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    let round = DWMWCP_ROUND;
    let m = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 };
    // SAFETY: the handle is this program's own open window, and both values live through the
    // calls. Older versions of Windows answer the first with an error, which changes nothing.
    let (said, extended) = unsafe {
        (DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const round).cast(), std::mem::size_of_val(&round) as u32), DwmExtendFrameIntoClientArea(h, &m))
    };
    // (for checks only: BIMCRAFT_CORNER_CHECK names a file for Windows' two answers; 0 is yes)
    if let Some(f) = std::env::var_os("BIMCRAFT_CORNER_CHECK") {
        let _ = std::fs::write(f, format!("round corners: {said:#x}\nframe: {extended:#x}\n"));
    }
}

/// The edge or corner of the window a place belongs to.
pub fn edge(r: Rect, p: Pos2) -> Option<ResizeDirection> {
    use ResizeDirection::*;
    if !r.contains(p) {
        return None;
    }
    let (l, t, e, b) = (p.x - r.left(), p.y - r.top(), r.right() - p.x, r.bottom() - p.y);
    if l.min(t).min(e).min(b) >= EDGE {
        return None;
    }
    let (west, east, north, south) = (l < CORNER, e < CORNER, t < CORNER, b < CORNER);
    Some(match (north, south, west, east) {
        (true, _, true, _) => NorthWest,
        (true, _, _, true) => NorthEast,
        (_, true, true, _) => SouthWest,
        (_, true, _, true) => SouthEast,
        _ if t < EDGE => North,
        _ if b < EDGE => South,
        _ if l < EDGE => West,
        _ => East,
    })
}
fn can_resize(ctx: &egui::Context) -> bool {
    !MAC && ctx.input(|i| !i.viewport().maximized.unwrap_or(false) && !i.viewport().fullscreen.unwrap_or(false))
}

impl App {
    /// A press on the window's edge resizes it, and reaches nothing inside the window.
    pub fn take_edges(&self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if self.shot.is_some() || !can_resize(ctx) {
            return;
        }
        let r = ctx.content_rect();
        raw.events.retain(|e| {
            let egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } = e else { return true };
            let Some(d) = edge(r, *pos) else { return true };
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
            false
        });
    }
    /// The pointer's shape at the edges; last in a picture, so that nothing else changes it.
    pub fn show_edges(&self, ctx: &egui::Context) {
        use ResizeDirection::*;
        if !can_resize(ctx) {
            return;
        }
        let at = ctx.input(|i| i.pointer.latest_pos().filter(|_| !i.pointer.any_down()));
        if let Some(d) = at.and_then(|p| edge(ctx.content_rect(), p)) {
            ctx.set_cursor_icon(match d {
                North | South => CursorIcon::ResizeVertical,
                East | West => CursorIcon::ResizeHorizontal,
                NorthWest | SouthEast => CursorIcon::ResizeNwSe,
                NorthEast | SouthWest => CursorIcon::ResizeNeSw,
            });
        }
        // Linux: one even thin line round the whole window, so it stands apart from what lies
        // behind it (Windows and macOS draw their own)
        if cfg!(target_os = "linux") {
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("rim"))).rect_stroke(ctx.content_rect().shrink(0.5), corner(ctx), Stroke::new(1.0, pick(0x9A9A9A, 0x5A6270)), egui::StrokeKind::Middle);
        }
    }
    /// The bar's contents; gives the command of the button that was pressed.
    pub fn title_bar(&mut self, ui: &mut egui::Ui) -> Option<String> {
        let mut run = None;
        let ctx = ui.ctx().clone();
        let bar = Rect::from_min_size(ctx.content_rect().min, egui::vec2(ctx.content_rect().width(), ui.max_rect().bottom() + 1.0));
        let full = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        // first the bar itself, so that the buttons on it come before it
        let back = ui.interact(bar, egui::Id::new("title bar"), Sense::click_and_drag());
        if back.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!full));
        } else if back.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        ui.spacing_mut().item_spacing.x = 2.0;
        if MAC {
            // the system draws its three buttons here (in full screen it hides them)
            let shown = !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ui.add_space(if shown { MAC_BUTTONS } else { 6.0 });
        } else {
            let key = egui::Id::new("bar icon");
            let kept: Option<egui::TextureHandle> = ctx.data(|m| m.get_temp(key));
            let t = kept.unwrap_or_else(|| {
                let t = ctx.load_texture("bar icon", egui::ColorImage::from_rgba_unmultiplied([64, 64], &crate::icon::draw(64)), egui::TextureOptions::LINEAR);
                ctx.data_mut(|m| m.insert_temp(key, t.clone()));
                t
            });
            ui.add_space(3.0);
            ui.add(egui::Image::new(&t).fit_to_exact_size(egui::vec2(20.0, 20.0)));
            ui.add_space(5.0);
        }
        // (on the home screen only what starts or opens a project)
        for (id, label, tip) in crate::ui::QAT.iter().filter(|q| !self.home || crate::home::allowed(q.0)) {
            if id.is_empty() {
                ui.separator();
                continue;
            }
            // small pictures only, like the original's quick bar; the name shows on hover
            let on = *id == "thin_lines" && self.thin;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 28.0), Sense::click());
            let resp = resp.on_hover_text(format!("{}\n{}", label, tip));
            if on {
                ui.painter().rect(rect, 2.0, selected(), Stroke::new(1.0, focus()), egui::StrokeKind::Middle);
            } else if resp.hovered() {
                ui.painter().rect(rect, 2.0, hover(), Stroke::new(1.0, halo()), egui::StrokeKind::Middle);
            }
            icon(ui.painter(), Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0)), id, label);
            if resp.clicked() {
                run = Some(id.to_string());
            }
        }
        // the title: in the middle of the window, or of the room that is left
        let left = ui.min_rect().right() + 14.0;
        let right = bar.right() - if MAC { 0.0 } else { 3.0 * WIDE } - 14.0;
        let v = self.av();
        let title = if self.home { "BIMCraft - Home".to_string() } else { format!("{}{} - {}: {}", self.doc.info.name, if self.dirty { "*" } else { "" }, v.kind.one(), v.name) };
        let ink = pick(0x282828, 0xD9D9D9);
        let mut job = egui::text::LayoutJob::simple_singleline(title, egui::FontId::proportional(13.0), ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - left).max(0.0));
        let g = ui.ctx().fonts_mut(|f| f.layout_job(job));
        let x = (bar.center().x - g.size().x * 0.5).min(right - g.size().x).max(left);
        ui.painter().galley(egui::pos2(x, bar.center().y - g.size().y * 0.5), g, ink);
        if !MAC {
            self.window_buttons(ui, bar, full);
        }
        run
    }
    fn window_buttons(&self, ui: &egui::Ui, bar: Rect, full: bool) {
        for (n, what) in ["Close", if full { "Restore" } else { "Maximise" }, "Minimise"].into_iter().enumerate() {
            let r = Rect::from_min_size(egui::pos2(bar.right() - (n + 1) as f32 * WIDE, bar.top()), egui::vec2(WIDE, bar.height() - 1.0));
            let resp = ui.interact(r, egui::Id::new(("window button", n)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, what));
            let hot = resp.hovered();
            let p = ui.painter();
            if hot {
                // (the red of Close keeps to the window's round corner)
                let round = if n == 0 { egui::CornerRadius { ne: corner(ui.ctx()) as u8, ..Default::default() } } else { egui::CornerRadius::ZERO };
                p.rect_filled(r, round, if n == 0 { Color32::from_rgb(196, 43, 28) } else { hover() });
            }
            let s = Stroke::new(1.1, if hot && n == 0 { Color32::WHITE } else { pick(0x282828, 0xE6E6E6) });
            let c = r.center();
            let k = 5.0;
            match n {
                0 => {
                    p.line_segment([c - egui::vec2(k, k), c + egui::vec2(k, k)], s);
                    p.line_segment([c + egui::vec2(-k, k), c + egui::vec2(k, -k)], s);
                }
                1 if full => {
                    // two sheets, one behind the other
                    p.rect_stroke(Rect::from_min_max(c + egui::vec2(-k, -k + 2.5), c + egui::vec2(k - 2.5, k)), 1.0, s, egui::StrokeKind::Middle);
                    p.add(egui::Shape::line(vec![c + egui::vec2(-k + 2.5, -k + 2.0), c + egui::vec2(-k + 2.5, -k), c + egui::vec2(k, -k), c + egui::vec2(k, k - 2.5), c + egui::vec2(k - 2.0, k - 2.5)], s));
                }
                1 => {
                    p.rect_stroke(Rect::from_center_size(c, egui::vec2(2.0 * k, 2.0 * k)), 1.0, s, egui::StrokeKind::Middle);
                }
                _ => {
                    p.line_segment([c - egui::vec2(k, 0.0), c + egui::vec2(k, 0.0)], s);
                }
            }
            if resp.clicked() {
                ui.ctx().send_viewport_cmd(match n {
                    0 => ViewportCommand::Close,
                    1 => ViewportCommand::Maximized(!full),
                    _ => ViewportCommand::Minimized(true),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Doc;

    #[test]
    fn edges_and_corners_resize_and_the_middle_does_not() {
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 600.0));
        let at = |x: f32, y: f32| edge(r, egui::pos2(x, y));
        assert_eq!((at(500.0, 2.0), at(500.0, 598.0), at(1.0, 300.0), at(999.0, 300.0)), (Some(ResizeDirection::North), Some(ResizeDirection::South), Some(ResizeDirection::West), Some(ResizeDirection::East)));
        assert_eq!((at(2.0, 8.0), at(992.0, 2.0)), (Some(ResizeDirection::NorthWest), Some(ResizeDirection::NorthEast)));
        assert_eq!((at(3.0, 592.0), at(998.0, 597.0)), (Some(ResizeDirection::SouthWest), Some(ResizeDirection::SouthEast)));
        assert_eq!((at(500.0, 20.0), at(10.0, 10.0), at(-3.0, 5.0)), (None, None, None));
    }

    /// Presses and lets go at some places, and gives what the window is asked to do.
    fn press(app: &mut App, steps: &[(f32, f32, Option<bool>)]) -> Vec<ViewportCommand> {
        let ctx = egui::Context::default();
        crate::ui::apply_theme(&ctx);
        let mut out = vec![];
        let mut time = 0.0;
        for step in [None, None].into_iter().chain(steps.iter().map(Some)) {
            let mut events = vec![];
            if let Some((x, y, b)) = step {
                let pos = egui::pos2(*x, *y);
                events.push(egui::Event::PointerMoved(pos));
                if let Some(pressed) = b {
                    events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: *pressed, modifiers: Default::default() });
                }
            }
            time += 0.05;
            let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))), time: Some(time), events, ..Default::default() };
            app.take_edges(&ctx, &mut raw);
            let o = ctx.run_ui(raw, |ui| app.top_bars(ui));
            // (the theme the window library passes on each time is not the bar's doing)
            out.extend(o.viewport_output.into_values().flat_map(|v| v.commands).filter(|c| !matches!(c, ViewportCommand::SetTheme(_))));
        }
        out
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_bar_moves_the_window_and_its_buttons_work() {
        let mut app = App::with(Doc::sample(), None);
        let click = |x: f32, y: f32| [(x, y, None), (x, y, Some(true)), (x, y, Some(false)), (x, y, None)];
        // at the smallest width the window may have
        assert_eq!(press(&mut app, &click(877.0, 18.0)), [ViewportCommand::Close]);
        assert_eq!(press(&mut app, &click(831.0, 18.0)), [ViewportCommand::Maximized(true)]);
        assert_eq!(press(&mut app, &click(785.0, 18.0)), [ViewportCommand::Minimized(true)]);
        // the empty part between the buttons and the title
        let x = 740.0;
        assert_eq!(press(&mut app, &[(x, 18.0, None), (x, 18.0, Some(true)), (x - 30.0, 22.0, None), (x - 60.0, 25.0, None)]), [ViewportCommand::StartDrag]);
        let twice: Vec<_> = click(x, 18.0).into_iter().chain(click(x, 18.0)).collect();
        assert_eq!(press(&mut app, &twice), [ViewportCommand::Maximized(true)]);
        assert_eq!(press(&mut app, &click(400.0, 2.0)), [ViewportCommand::BeginResize(ResizeDirection::North)]);
        // a quick button does its own work and leaves the window alone
        assert!(press(&mut app, &click(50.0, 18.0)).is_empty());
        assert_ne!(app.doc.info.name, "Sample House", "New was pressed");
    }
}
