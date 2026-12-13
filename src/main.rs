#![windows_subsystem = "windows"]
#![allow(unknown_lints, float_literal_f32_fallback)]
//! Atrium: a building design program (plans, elevations, sections, 3D, schedules, sheets).

mod app;
mod canvas;
mod catalog;
mod export;
mod geom;
mod model;
mod orig;
mod render;
mod rvt;
mod rvt_mep;
mod rvt_parts;
mod rvt_shapes;
mod rvt_sheets;
#[cfg(test)]
mod tests;
mod ui;
mod units;

use eframe::egui;
use std::path::PathBuf;

/// Direct3D/Vulkan/Metal when the computer has a graphics adapter for it (this includes
/// Windows' built-in software adapter), OpenGL otherwise.
fn pick_renderer() -> eframe::Renderer {
    let instance = eframe::wgpu::Instance::new(eframe::wgpu::InstanceDescriptor::default());
    if instance.enumerate_adapters(eframe::wgpu::Backends::PRIMARY).is_empty() {
        eframe::Renderer::Glow
    } else {
        eframe::Renderer::Wgpu
    }
}

/// Atrium's own window icon, drawn here: a white gable (an "A" with a floor line) on a blue tile.
fn app_icon() -> egui::IconData {
    const N: usize = 64;
    let dist = |p: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        let (vx, vy) = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * vx + (p.1 - a.1) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
        ((p.0 - a.0 - vx * t).powi(2) + (p.1 - a.1 - vy * t).powi(2)).sqrt()
    };
    let strokes = [((32.0, 13.0), (14.0, 50.0)), ((32.0, 13.0), (50.0, 50.0)), ((21.5, 37.0), (42.5, 37.0))];
    let mut rgba = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            // the tile: a square with rounded corners
            let (dx, dy) = ((p.0 - 32.0).abs() - 20.0, (p.1 - 32.0).abs() - 20.0);
            let out = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() - 10.0;
            let tile = (0.5 - out).clamp(0.0, 1.0);
            let near = strokes.iter().map(|s| dist(p, s.0, s.1)).fold(f32::MAX, f32::min);
            let ink = (3.6 - near).clamp(0.0, 1.0);
            let mix = |blue: f32| (blue + (255.0 - blue) * ink) as u8;
            let i = (y * N + x) * 4;
            rgba[i] = mix(20.0);
            rgba[i + 1] = mix(104.0);
            rgba[i + 2] = mix(176.0);
            rgba[i + 3] = (tile * 255.0) as u8;
        }
    }
    egui::IconData { rgba, width: N as u32, height: N as u32 }
}

fn main() -> eframe::Result<()> {
    // `--screenshot <file.png>`: start as usual, draw about 120 frames, save a picture of the window, and exit.
    let args: Vec<String> = std::env::args().collect();
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let shot: Option<PathBuf> = after("--screenshot").map(PathBuf::from);
    // optional: `--view <name>` opens that drawing first, `--tab <name>` shows that ribbon tab
    let (start_view, start_tab) = (after("--view"), after("--tab"));
    // optional: `--open <file>` opens a project (or one of the original program's files) at the start
    let open: Option<PathBuf> = after("--open").map(PathBuf::from);
    // optional: `--zoom <times>` starts that much closer in than the whole drawing
    let zoom: Option<f64> = after("--zoom").and_then(|z| z.parse().ok()).filter(|z: &f64| *z > 0.0);

    let mut viewport = egui::ViewportBuilder::default().with_title("Atrium - Sample House").with_inner_size([1600.0, 900.0]).with_min_inner_size([900.0, 600.0]).with_icon(app_icon());
    if shot.is_some() {
        // stay out of the way: no focus, and behind other windows
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, renderer: pick_renderer(), ..Default::default() };
    #[cfg(target_os = "macos")]
    if shot.is_some() {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }
    eframe::run_native(
        "Atrium",
        options,
        Box::new(move |cc| {
            let mut a = app::App::new(cc, shot, None, start_tab);
            if let Some(p) = open {
                a.open_path(p);
                if a.shot.is_some() {
                    a.dlg = app::Dlg::None;
                }
            }
            a.start_zoom = zoom;
            if let Some(v) = start_view {
                a.show_view_named(&v);
            }
            Ok(Box::new(a))
        }),
    )
}
