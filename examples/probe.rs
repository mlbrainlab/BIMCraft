//! Build check only: opens an empty window for a moment and writes what happened to target/probe.txt.
use eframe::egui;
use std::io::Write;

fn note(s: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("target/probe.txt") {
        let _ = writeln!(f, "{}", s);
    }
}

struct Probe(u32);
impl eframe::App for Probe {
    fn ui(&mut self, root: &mut egui::Ui, _f: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        self.0 += 1;
        if self.0 == 1 {
            note("first frame");
        }
        egui::CentralPanel::default().show(root, |ui| {
            ui.label("probe");
        });
        ctx.request_repaint();
        if self.0 > 30 {
            note("thirty frames, closing");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

fn main() {
    std::panic::set_hook(Box::new(|info| note(&format!("panic: {}", info))));
    note("start");
    let options = eframe::NativeOptions::default();
    let r = eframe::run_native("probe", options, Box::new(|_cc| {
        note("creation context ready");
        Ok(Box::new(Probe(0)))
    }));
    note(&format!("run_native returned: {:?}", r.map_err(|e| e.to_string())));
}
