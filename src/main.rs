#![windows_subsystem = "windows"]
#![allow(unknown_lints, float_literal_f32_fallback)]
//! BIMCraft: a building design program (plans, elevations, sections, 3D, schedules, sheets).

mod frame;
mod home;
mod icons;
mod buttons;
mod cad;
mod dgn;
mod dgn8;
mod dwf;
mod dwf_old;
mod skp;
mod pattern;
mod rails;
mod chat;
mod cloud;
mod lean;
#[cfg(test)]
mod study;
mod tie;
mod ts;
mod roof;
mod stairs;
mod agent;
mod assist;
mod js;
mod mcp;
mod paint;
mod space;
mod icon;
mod kit;
mod links;
mod look;
mod panels;
mod read;
mod py;
mod reports;
mod extras;
mod family;
mod family_ui;
mod follow;
mod run;
mod sched;
mod sched_ui;
mod script;
mod steps;
mod sysmenu;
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
mod rvt_place;
mod rvt_save;
mod rvt_mep;
mod rvt_parts;
mod rvt_shapes;
mod rvt_family;
mod rvt_sheets;
#[cfg(test)]
mod tests;
mod ui;
mod units;

use eframe::egui;
use std::path::PathBuf;

/// (hands memory out as usual; only the helper for JavaScript has a limit)
#[global_allocator]
static MEMORY: js::Capped = js::Capped;

/// Direct3D/Vulkan/Metal when the computer has a graphics adapter for it (this includes
/// Windows' built-in software adapter), OpenGL otherwise.
fn pick_renderer() -> eframe::Renderer {
    let instance = eframe::wgpu::Instance::new(eframe::wgpu::InstanceDescriptor::new_without_display_handle());
    if pollster::block_on(instance.enumerate_adapters(eframe::wgpu::Backends::PRIMARY)).is_empty() {
        eframe::Renderer::Glow
    } else {
        eframe::Renderer::Wgpu
    }
}

fn main() -> eframe::Result<()> {
    // `--screenshot <file.png>`: start as usual, draw about 120 frames, save a picture of the window, and exit.
    let args: Vec<String> = std::env::args().collect();
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    // `--version`: say which version this is, and leave (for setup.sh and for people asking which version they have)
    if args.iter().skip(1).any(|a| a == "--version") {
        println!("BIMCraft {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    // `--js-worker`: the helper that runs an assistant's JavaScript (started by BIMCraft itself)
    if args.get(1).map(|a| a == "--js-worker").unwrap_or(false) {
        js::helper();
        return Ok(());
    }
    // `--mcp [file] [--allow look|values|all]`: speak with an assistant, without a window
    if args.iter().any(|a| a == "--mcp") {
        if let Err(e) = mcp::run(after("--mcp").filter(|f| !f.starts_with("--")).map(PathBuf::from), after("--allow")) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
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

    // optional: `--assist` lets assistants in for this one time, whatever the kept choice is
    let assist = args.iter().any(|a| a == "--assist");
    // optional: `--run <command>` gives a command once the window is there
    let first = after("--run");
    // optional, for pictures only: `--click 30,50;200,120r` clicks there first
    let clicks: Vec<(f32, f32, bool)> = after("--click")
        .unwrap_or_default()
        .split(';')
        .filter_map(|c| {
            let (x, y) = c.trim_end_matches('r').split_once(',')?;
            Some((x.parse().ok()?, y.parse().ok()?, c.ends_with('r')))
        })
        .collect();
    // optional, for pictures only: `--wheel -300` turns the mouse wheel that far where the last click was
    let wheel: f32 = after("--wheel").and_then(|w| w.parse().ok()).unwrap_or(0.0);
    // `--menu-check`: start, say whether the system's menu bar could be set up (macOS), and leave
    let menu_check = args.iter().any(|a| a == "--menu-check");
    // optional: `--theme system|light|dark` for this one time; the kept choice stays
    let theme = after("--theme").and_then(|t| ui::Look::ALL.iter().find(|l| l.2.strip_prefix("theme_") == Some(t.as_str())).map(|l| l.0));

    // On a Mac the framework copies the first title into the menu bar as the program's name,
    // so there it is the program's name alone; the project's name follows in the window title.
    let first_title = if cfg!(target_os = "macos") { "BIMCraft" } else { "BIMCraft - Sample House" };
    let mut viewport = egui::ViewportBuilder::default().with_title(first_title).with_inner_size([1600.0, 900.0]).with_min_inner_size([900.0, 600.0]).with_icon(egui::IconData { rgba: icon::draw(128), width: 128, height: 128 });
    // (Linux desktops match a window to its menu entry, bimcraft.desktop, by this name: the
    // entry gives the window its icon and its place in the app drawer)
    viewport = viewport.with_app_id("bimcraft");
    viewport = frame::plain(viewport);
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
            #[cfg(target_os = "windows")]
            frame::soften(cc);
            let mut a = app::App::new(cc, shot, None, start_tab);
            a.first = first;
            a.clicks = clicks;
            a.wheel = wheel;
            if let Some(t) = theme {
                a.kit.opts.theme = t;
            }
            if let Some(p) = open {
                a.open_path(p);
                if a.shot.is_some() {
                    a.dlg = app::Dlg::None;
                }
            }
            a.start_zoom = zoom;
            a.kit.assist.now = assist;
            // the menu bar at the top of the screen, where the system has one (not for pictures)
            if a.shot.is_none() {
                a.kit.sys.start(&cc.egui_ctx);
            }
            a.kit.sys.check = menu_check;
            if let Some(v) = start_view {
                a.show_view_named(&v);
            }
            Ok(Box::new(a))
        }),
    )
}
