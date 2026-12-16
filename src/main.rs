#![windows_subsystem = "windows"]
#![allow(unknown_lints, float_literal_f32_fallback)]
//! BIMCraft: a building design program (plans, elevations, sections, 3D, schedules, sheets).

mod icon;
mod kit;
mod links;
mod look;
mod panels;
mod read;
mod reports;
mod extras;
mod run;
mod script;
mod steps;
mod team;
mod views;
mod app;
mod canvas;
mod catalog;
mod export;
mod files_out;
mod geom;
mod model;
mod more;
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

fn main() -> eframe::Result<()> {
    // `--screenshot <file.png>`: start as usual, draw about 120 frames, save a picture of the window, and exit.
    let args: Vec<String> = std::env::args().collect();
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    // `--write-icons <folder>`: write the icon files a build uses, and exit
    if let Some(folder) = after("--write-icons") {
        if let Err(e) = icon::write_files(std::path::Path::new(&folder)) {
            eprintln!("Could not write the icons: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let shot: Option<PathBuf> = after("--screenshot").map(PathBuf::from);
    // optional: `--view <name>` opens that drawing first, `--tab <name>` shows that ribbon tab
    let (start_view, start_tab) = (after("--view"), after("--tab"));
    // optional: `--open <file>` opens a project (or one of the original program's files) at the start
    let open: Option<PathBuf> = after("--open").map(PathBuf::from);
    // optional: `--zoom <times>` starts that much closer in than the whole drawing
    let zoom: Option<f64> = after("--zoom").and_then(|z| z.parse().ok()).filter(|z: &f64| *z > 0.0);

    // optional: `--run <command>` gives a command once the window is there
    let first = after("--run");

    let mut viewport = egui::ViewportBuilder::default().with_title("BIMCraft - Sample House").with_inner_size([1600.0, 900.0]).with_min_inner_size([900.0, 600.0]).with_icon(egui::IconData { rgba: icon::draw(128), width: 128, height: 128 });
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
        "BIMCraft",
        options,
        Box::new(move |cc| {
            let mut a = app::App::new(cc, shot, None, start_tab);
            a.first = first;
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
