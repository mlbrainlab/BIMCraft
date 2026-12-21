//! Helpers of the Add-Ins, Precast/Steel and Systems tabs: scripts and studies in their
//! windows, numbering, finishes, clean-up of notes, printing, the command finder and handing
//! a project over.

use crate::app::*;
use crate::geom::*;
use crate::kit::*;
use crate::model::*;
use crate::panels::Report;
use crate::run::{self, BOXES};
use crate::units::*;
use eframe::egui;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct ExtraState {
    /// the script in front, and values typed for its inputs
    pub script: usize,
    pub given: BTreeMap<String, f64>,
    pub said: Vec<String>,
    /// boxes: the one whose wire is being drawn, what came out of each
    pub wire: usize,
    pub out: Vec<Result<run::Val, String>>,
    /// studies
    pub tries: usize,
    pub goal: String,
    pub most: bool,
    pub found: Vec<run::Try>,
    pub found_for: usize,
    pub sort: usize,
    /// numbering
    pub kind: Option<Kind>,
    pub prefix: String,
    pub start: i64,
    pub step: i64,
    pub digits: usize,
    pub order: usize,
    pub field: usize,
    /// finishes: thickness and height in mm, what gets them
    pub thick: [f64; 3],
    pub does: [bool; 3],
    pub high: f64,
    pub stuff: [String; 3],
    /// printing
    pub picks: BTreeSet<Id>,
    pub apart: bool,
    pub find: String,
    pub tool: (String, String),
}

const ORDERS: [&str; 4] = ["Left to right, then down", "Top to bottom, then right", "In the order they were chosen", "In the order they were made"];
const FIELDS: [&str; 3] = ["Mark", "Comments", "Name"];

impl Doc {
    /// Puts the same kind of things in reading order. Rows are as deep as two metres.
    pub fn reading_order(&self, ids: &mut [Id], down: bool) {
        let at: HashMap<Id, P2> = ids.iter().filter_map(|i| self.get(*i)).map(|e| (e.id, self.spot_of(e))).collect();
        let level: HashMap<Id, f64> = ids.iter().filter_map(|i| self.get(*i)).map(|e| (e.id, self.elev(e.host.and_then(|h| self.get(h)).map(|h| h.level).unwrap_or(e.level)))).collect();
        let row = |x: f64| (x / 6.56).round() as i64;
        ids.sort_by(|a, b| {
            let (p, q) = (at[a], at[b]);
            let l = level[a].total_cmp(&level[b]);
            l.then(if down { row(p.x).cmp(&row(q.x)).then(q.y.total_cmp(&p.y)) } else { row(q.y).cmp(&row(p.y)).then(p.x.total_cmp(&q.x)) })
        });
    }
    pub fn spot_of(&self, e: &Element) -> P2 {
        if e.kind.geo() == Geo::Hosted {
            return self.hosted_frame(e).map(|f| f.0).unwrap_or(p2(0.0, 0.0));
        }
        if e.pts.is_empty() {
            return p2(0.0, 0.0);
        }
        let (a, b) = bounds(&e.pts);
        a.lerp(b, 0.5)
    }
    /// Thin layers on the walls of a room, leaving doors and windows open, and on its floor
    /// and ceiling. Sizes in feet; gives what was made.
    pub fn finish_room(&mut self, room: &Element, does: [bool; 3], thick: [f64; 3], high: f64, types: &[String; 3]) -> Vec<Id> {
        let Some(p) = self.room_poly(room).map(ccw) else { return vec![] };
        // corners that lie on a straight side only make needless pieces
        let n = p.len();
        let p: Vec<P2> = (0..n).filter(|i| (p[*i] - p[(i + n - 1) % n]).norm().cross((p[(i + 1) % n] - p[*i]).norm()).abs() > 1e-6).map(|i| p[i]).collect();
        let n = p.len();
        if n < 3 {
            return vec![];
        }
        let mut out = vec![];
        let mut add = |d: &mut Doc, i: usize, pts: Vec<P2>, off: f64, h: f64| {
            if poly_area(&pts).abs() < 1e-5 || h < 1e-3 {
                return;
            }
            let mut e = d.make(Kind::InPlace, room.level, Some(&types[i]));
            (e.pts, e.off, e.h, e.room_bounding) = (ccw(pts), off, h, false);
            e.set_prop("Finish of", room.id);
            out.push(e.id);
            d.elems.push(e);
        };
        let base = if does[1] { thick[1] } else { 0.0 };
        if does[1] {
            add(self, 1, p.clone(), 0.0, thick[1]);
        }
        if does[2] {
            add(self, 2, p.clone(), high, thick[2]);
        }
        if does[0] {
            let t = thick[0];
            // the inner outline, its corners where the moved sides meet
            let side = |i: usize| ((p[(i + 1) % n] - p[i % n]).norm(), (p[(i + 1) % n] - p[i % n]).norm().perp() * t);
            let inner: Vec<P2> = (0..n).map(|i| {
                let ((d0, o0), (d1, o1)) = (side(i + n - 1), side(i));
                line_isect(p[i] + o0, p[i] + o0 + d0, p[i] + o1, p[i] + o1 + d1).map(|x| x.0).unwrap_or(p[i] + o1)
            }).collect();
            let z = self.elev(room.level);
            for i in 0..n {
                let (a, b) = (p[i], p[(i + 1) % n]);
                let len = a.dist(b);
                let (d, o) = side(i);
                // openings in this side: from, to, sill, head
                let mut gaps: Vec<[f64; 4]> = vec![];
                for h in self.elems.iter().filter(|h| matches!(h.kind, Kind::Door | Kind::Window)) {
                    let Some((c, dir, _, half)) = self.hosted_frame(h) else { continue };
                    if dir.cross(d).abs() > 0.02 || self.get(h.host.unwrap_or(0)).map(|w| w.level != room.level).unwrap_or(true) {
                        continue;
                    }
                    let (along, away) = ((c - a).dot(d), (c - a).cross(d).abs());
                    if away > half + 0.1 {
                        continue;
                    }
                    let (z0, z1) = self.z_range(h);
                    let (x0, x1) = ((along - h.w * 0.5).max(0.0), (along + h.w * 0.5).min(len));
                    if x1 > x0 + 1e-3 {
                        gaps.push([x0, x1, z0 - z, z1 - z]);
                    }
                }
                gaps.sort_by(|x, y| x[0].total_cmp(&y[0]));
                let spot = |x: f64| if x <= 1e-6 { (a, inner[i]) } else if x >= len - 1e-6 { (b, inner[(i + 1) % n]) } else { (a + d * x, a + d * x + o) };
                let strip = |x0: f64, x1: f64| {
                    let ((a0, b0), (a1, b1)) = (spot(x0), spot(x1));
                    vec![a0, a1, b1, b0]
                };
                let mut x = 0.0;
                for g in gaps {
                    if g[0] > x {
                        add(self, 0, strip(x, g[0]), base, high - base);
                    }
                    let from = g[0].max(x);
                    if g[1] > from {
                        add(self, 0, strip(from, g[1]), base, g[2].min(high) - base);
                        add(self, 0, strip(from, g[1]), g[3].max(base), high - g[3].max(base));
                    }
                    x = x.max(g[1]);
                }
                if x < len - 1e-6 {
                    add(self, 0, strip(x, len), base, high - base);
                }
            }
        }
        out
    }
    /// Notes that only get in the way: said twice in one place, about nothing, or empty.
    pub fn needless_notes(&self) -> Vec<(Id, &'static str)> {
        let lost: HashSet<Id> = self.orphans().into_iter().collect();
        let views: HashSet<Id> = self.views.iter().map(|v| v.id).collect();
        let mut seen: HashSet<String> = HashSet::new();
        let mut out = vec![];
        for e in self.elems.iter().filter(|e| e.kind.is_anno()) {
            let same = format!("{:?} {:?} {:?} {} {} {:?}", e.kind, e.view, e.host, e.text, e.ty, e.pts.iter().map(|p| ((p.x * 50.0).round() as i64, (p.y * 50.0).round() as i64)).collect::<Vec<_>>());
            let why = if e.view.map(|v| !views.contains(&v)).unwrap_or(false) {
                "its drawing is gone"
            } else if e.kind == Kind::Tag && lost.contains(&e.id) {
                "what it was about is gone"
            } else if e.kind == Kind::Text && e.text.trim().is_empty() {
                "it is empty"
            } else if e.kind == Kind::Dim && self.dim_value(e).abs() < 1e-4 {
                "it measures nothing"
            } else if e.kind == Kind::DetailLine && e.pts.len() >= 2 && e.pts[0].dist(e.pts[1]) < 1e-6 {
                "it has no length"
            } else if !seen.insert(same) {
                "it lies on another just like it"
            } else {
                continue;
            };
            out.push((e.id, why));
        }
        out
    }
    /// A drawing of all ducts and pipes seen from the corner, with sizes and flows.
    pub fn schematic(&mut self) -> Option<Id> {
        let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        let flat = |p: P2, z: f64| p2((p.x - p.y) * c, (p.x + p.y) * s + z);
        let mut lines: Vec<(P2, P2, &'static str)> = vec![];
        let mut words: Vec<(P2, String)> = vec![];
        let mut seen: HashSet<Id> = HashSet::new();
        let u = self.units;
        for kind in [Kind::Duct, Kind::Pipe] {
            let style = if kind == Kind::Duct { "Wide Lines" } else { "Medium Lines" };
            for (k, net) in crate::reports::networks(self, kind).iter().enumerate() {
                let q = crate::reports::flows(self, net, kind).0;
                for (i, r) in net.runs.iter().enumerate() {
                    let Some(e) = self.get(*r) else { continue };
                    let (z0, z1) = self.z_range(e);
                    let z = (z0 + z1) * 0.5;
                    let (a, b) = (flat(e.pts[0], z), flat(e.pts[1], z));
                    if i == 0 {
                        words.push((a + p2(0.0, 1.6), format!("{} system {}", if kind == Kind::Duct { "Duct" } else { "Pipe" }, k + 1)));
                    }
                    lines.push((a, b, style));
                    let size = if (e.w - e.h).abs() < 1e-6 { format!("Ø{}", fmt_len(e.w, u)) } else { format!("{} x {}", fmt_len(e.w, u), fmt_len(e.h, u)) };
                    let flow = q.get(r).filter(|x| **x > 0.0).map(|x| format!("\n{:.1} L/s", x)).unwrap_or_default();
                    words.push((a.lerp(b, 0.5) + p2(0.2, 0.5), size + &flow));
                }
                for t in &net.ends {
                    let Some(e) = self.get(*t).filter(|e| seen.insert(e.id)) else { continue };
                    let (z0, z1) = self.z_range(e);
                    let p = flat(e.pts[0], (z0 + z1) * 0.5);
                    let r = if e.kind == Kind::MechEquip { 1.2 } else { 0.5 };
                    let q = [p + p2(-r, -r), p + p2(r, -r), p + p2(r, r), p + p2(-r, r)];
                    (0..4).for_each(|i| lines.push((q[i], q[(i + 1) % 4], "Thin Lines")));
                    words.push((p + p2(r + 0.2, -r), if e.mark.is_empty() { e.ty.clone() } else { e.mark.clone() }));
                }
            }
        }
        if lines.is_empty() {
            return None;
        }
        let name = "Systems Schematic";
        if let Some(v) = self.views.iter().find(|v| v.kind == ViewKind::Drafting && v.name == name).map(|v| v.id) {
            // drawn new each time; sheets keep their place for it
            self.elems.retain(|e| e.view != Some(v));
        }
        let scale = self.default_scale();
        let id = self.views.iter().find(|v| v.kind == ViewKind::Drafting && v.name == name).map(|v| v.id).unwrap_or_else(|| {
            let id = self.new_id();
            self.views.push(View { id, kind: ViewKind::Drafting, name: name.into(), scale, ..Default::default() });
            id
        });
        for (a, b, style) in lines {
            let mut e = self.make(Kind::DetailLine, 0, None);
            (e.view, e.pts) = (Some(id), vec![a, b]);
            if !self.setting("Line Styles", style, 1).is_empty() {
                e.set_prop("Line Style", style);
            }
            self.elems.push(e);
        }
        for (p, w) in words {
            let mut e = self.make(Kind::Text, 0, None);
            (e.view, e.pts, e.text) = (Some(id), vec![p], w);
            self.elems.push(e);
        }
        Some(id)
    }
    /// Spaces take the number and name of the room they lie in; gives how many changed.
    pub fn name_spaces(&mut self) -> (usize, usize) {
        let rooms: Vec<(Id, Vec<P2>, String, String)> = self.elems.iter().filter(|e| e.kind == Kind::Room).filter_map(|e| Some((e.level, self.room_poly(e)?, e.mark.clone(), e.text.clone()))).collect();
        let (mut n, mut lost) = (0, 0);
        for e in self.elems.iter_mut().filter(|e| e.kind == Kind::Space && !e.pts.is_empty()) {
            match rooms.iter().find(|r| r.0 == e.level && pt_in_poly(e.pts[0], &r.1)) {
                Some(r) => {
                    n += (e.mark != r.2 || e.text != r.3) as usize;
                    (e.mark, e.text) = (r.2.clone(), r.3.clone());
                }
                None => lost += 1,
            }
        }
        (n, lost)
    }
}
/// Lines notes up (0 left, 1 middle, 2 right, 3 top, 4 half way up, 5 bottom) or spreads
/// them evenly (6 across, 7 up).
pub fn line_up(p: &mut [P2], how: usize) {
    if p.len() < 2 {
        return;
    }
    let (lo, hi) = bounds(p);
    let mid = lo.lerp(hi, 0.5);
    match how {
        0 => p.iter_mut().for_each(|q| q.x = lo.x),
        1 => p.iter_mut().for_each(|q| q.x = mid.x),
        2 => p.iter_mut().for_each(|q| q.x = hi.x),
        3 => p.iter_mut().for_each(|q| q.y = hi.y),
        4 => p.iter_mut().for_each(|q| q.y = mid.y),
        5 => p.iter_mut().for_each(|q| q.y = lo.y),
        _ => {
            let mut i: Vec<usize> = (0..p.len()).collect();
            let of = |q: &P2| if how == 6 { q.x } else { q.y };
            i.sort_by(|a, b| of(&p[*a]).total_cmp(&of(&p[*b])));
            let (a, b) = (of(&p[i[0]]), of(&p[*i.last().unwrap()]));
            let n = (i.len() - 1) as f64;
            for (k, j) in i.into_iter().enumerate() {
                let x = a + (b - a) * k as f64 / n;
                if how == 6 { p[j].x = x } else { p[j].y = x }
            }
        }
    }
}
fn file_name(s: &str) -> String {
    let t: String = s.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '-' } else { c }).collect();
    let t = t.trim_matches([' ', '.']);
    if t.is_empty() { "drawing".into() } else { t.to_string() }
}

impl App {
    pub fn extra_cmd(&mut self, id: &str) -> bool {
        let v = self.av();
        match id {
            "apply_sizes" => {
                let l = crate::reports::right_sizes(&self.doc);
                if l.is_empty() {
                    self.status = "No duct or pipe carries a flow yet. Connect them to terminals or fixtures first.".into();
                    return true;
                }
                self.push_undo();
                let mut n = 0;
                for (id, _, w, h) in l {
                    let (w, h) = (w / 0.3048, h / 0.3048);
                    if let Some(e) = self.doc.get_mut(id).filter(|e| !e.pinned) {
                        if (e.w - w).abs() > 1e-4 || (e.h - h).abs() > 1e-4 {
                            (e.w, e.h) = (w, h);
                            n += 1;
                        }
                    }
                }
                if n == 0 {
                    self.undo.pop();
                }
                self.status = format!("Changed the size of {} run(s); the others fit already.", n);
            }
            "schematic" => {
                self.push_undo();
                match self.doc.schematic() {
                    Some(v) => {
                        self.open_view(v);
                        self.status = "Drew all duct and pipe systems. Run it again after changes.".into();
                    }
                    None => {
                        self.undo.pop();
                        self.status = "There are no ducts or pipes to draw yet.".into();
                    }
                }
            }
            "space_naming" => {
                if !self.doc.elems.iter().any(|e| e.kind == Kind::Space) {
                    self.status = "Place spaces first (Analyze tab).".into();
                    return true;
                }
                self.push_undo();
                let (n, lost) = self.doc.name_spaces();
                if n == 0 {
                    self.undo.pop();
                }
                self.status = format!("{} space(s) took over the number and name of their room{}.", n, if lost > 0 { format!("; {} lie in no room", lost) } else { String::new() });
            }
            "anno_cleanup" => {
                let l = self.doc.needless_notes();
                if l.is_empty() {
                    self.status = "No needless notes were found.".into();
                    return true;
                }
                let mut r = Report::new("Annotation Cleanup", &["Removed", "View", "Why"]);
                for (id, why) in &l {
                    let e = self.doc.get(*id).unwrap();
                    r.row(&[format!("{} {}", e.kind.label(), e.text), e.view.and_then(|v| self.doc.view(v)).map(|v| v.name.clone()).unwrap_or_default(), why.to_string()]);
                }
                r.note(format!("Removed {} needless note(s). Undo brings them back.", l.len()));
                self.push_undo();
                self.doc.remove(&l.iter().map(|x| x.0).collect::<Vec<_>>());
                self.sel.clear();
                self.show_report(r);
            }
            "save_library" | "save_component" | "save_tables" => {
                let chosen: Vec<Id> = self.doc.with_groups(&self.sel);
                if id == "save_component" && !self.doc.elems.iter().any(|e| chosen.contains(&e.id) && !e.kind.is_anno()) {
                    self.status = "Choose what becomes the component first.".into();
                    return true;
                }
                if self.shot.is_some() {
                    return true;
                }
                let base = file_name(&self.doc.info.name);
                let done = match id {
                    "save_library" => crate::buttons::FileDialog::new().add_filter("BIMCraft library", &["bimcraft"]).set_file_name(format!("{} types.bimcraft", base)).save_file().map(|p| serde_json::to_string(&library(&self.doc)).map_err(|e| e.to_string()).and_then(|s| std::fs::write(&p, s).map_err(|e| e.to_string())).map(|_| p)),
                    "save_component" => crate::buttons::FileDialog::new().add_filter("3D shape", &["obj"]).set_file_name("component.obj").save_file().map(|p| std::fs::write(&p, component(&self.doc, &chosen)).map_err(|e| e.to_string()).map(|_| p)),
                    _ => crate::buttons::FileDialog::new().pick_folder().map(|d| save_tables(&self.doc, &d).map(|_| d)),
                };
                if let Some(d) = done {
                    self.status = match d {
                        Ok(p) => format!("Saved {}. Load Component File and databases can read it.", p.display()),
                        Err(e) => format!("Could not save: {}", e),
                    };
                }
            }
            "open_viewer" => {
                if self.shot.is_some() {
                    return true;
                }
                let p = std::env::temp_dir().join("BIMCraft view.html");
                self.status = match std::fs::write(&p, crate::team::viewer_page(&self.doc, &self.doc.info.name)).and_then(|_| open_with_system(&p)) {
                    Ok(_) => "Opened the model in your browser.".into(),
                    Err(e) => format!("Could not open it: {}", e),
                };
            }
            "batch_print" | "print" => {
                let s = &mut self.kit.extra;
                s.picks = if id == "print" { BTreeSet::from([v.id]) } else { self.doc.views.iter().filter(|v| v.kind == ViewKind::Sheet).map(|v| v.id).collect() };
                self.dlg = Dlg::Kit("Print");
            }
            "numbering" => {
                let k = self.sel.iter().filter_map(|i| self.doc.get(*i)).map(|e| e.kind).next();
                let s = &mut self.kit.extra;
                if s.step == 0 {
                    (s.start, s.step, s.digits, s.kind) = (1, 1, 1, Some(Kind::Door));
                }
                s.kind = k.or(s.kind);
                self.dlg = Dlg::Kit("Numbering");
            }
            "host_finish" => {
                let s = &mut self.kit.extra;
                if s.high == 0.0 {
                    (s.thick, s.does, s.high) = ([15.0, 20.0, 12.0], [true, true, false], 2600.0);
                    s.stuff = ["Plaster".into(), "Timber".into(), "Plaster".into()];
                }
                self.dlg = Dlg::Kit("Finishes for Rooms");
            }
            "gen_study" | "gen_outcomes" => {
                let s = &mut self.kit.extra;
                s.tries = s.tries.max(60);
                self.dlg = Dlg::Kit(if id == "gen_study" { "Create Study" } else { "Explore Outcomes" });
            }
            "ai_assistant" => self.dlg = Dlg::Kit("AI Assistant"),
            "macro_manager" => self.dlg = Dlg::Kit("Macro Manager"),
            "macro_security" => self.dlg = Dlg::Kit("Macro Security"),
            "visual_prog" => self.dlg = Dlg::Kit("Visual Programming"),
            "script_player" => self.dlg = Dlg::Kit("Script Player"),
            "external_tools" => self.dlg = Dlg::Kit("External Tools"),
            "helper" => {
                self.kit.extra.find.clear();
                self.dlg = Dlg::Kit("Command Finder");
            }
            "model_browser" => {
                self.kit.extra.find.clear();
                self.dlg = Dlg::Kit("Model Browser");
            }
            "transmit" => self.dlg = Dlg::Kit("Transmit a Model"),
            "align_notes" => self.dlg = Dlg::Kit("Align Notes"),
            _ => return false,
        }
        true
    }
    pub fn extra_dialog(&mut self, ui: &mut egui::Ui, which: &'static str, close: &mut bool) -> bool {
        match which {
            "AI Assistant" => self.assist_window(ui),
            "Macro Manager" => self.scripts_window(ui),
            "Script Player" => self.player_window(ui),
            "Macro Security" => {
                ui.set_max_width(430.0);
                ui.label("Scripts travel with projects. They can only change the project itself: they cannot read or write files, start programs or use the network. Switch them off if you want nothing in a project to run.");
                if ui.checkbox(&mut self.kit.opts.scripts_ok, "Scripts, node programs and studies may run").changed() && self.shot.is_none() {
                    self.kit.opts.save();
                }
                if self.kit.assist.held {
                    ui.separator();
                    ui.label("This project has scripts that run by themselves after each change. They wait: they have not run on this computer before, and the project may have come from someone else. Look at them in the Macro Manager first.");
                    if ui.button("Let This Project's Scripts Run").clicked() {
                        self.free_scripts();
                    }
                }
            }
            "Visual Programming" => self.boxes_window(ui),
            "Create Study" => self.study_window(ui, close),
            "Explore Outcomes" => self.outcomes_window(ui, close),
            "Numbering" => self.numbering_window(ui, close),
            "Finishes for Rooms" => self.finish_window(ui, close),
            "Print" => self.print_window(ui, close),
            "Command Finder" => self.finder_window(ui, close),
            "Model Browser" => self.model_window(ui),
            "Transmit a Model" => {
                ui.set_max_width(430.0);
                ui.label("Puts this project together with every file linked to it into one folder, ready to send. In that copy the links point to the files beside it.");
                // (each with its whole place, so that what goes out is seen)
                for l in &self.doc.kit.links {
                    let line = match may_hand_over(l, false) {
                        Ok(()) => format!("✔  {}  ({})", l.name, l.path),
                        Err(why) if crate::links::far(&l.path) => format!("{}  ({}: {why})", l.name, l.path),
                        Err(why) => format!("left out:  {}  ({}: {why})", l.name, l.path),
                    };
                    ui.label(line);
                }
                if ui.button("Choose a Folder...").clicked() && self.shot.is_none() {
                    if let Some(d) = crate::buttons::FileDialog::new().pick_folder() {
                        self.status = match hand_over(&self.doc, &d) {
                            Ok(w) => w,
                            Err(e) => format!("Could not write it: {}", e),
                        };
                        *close = true;
                    }
                }
            }
            "Align Notes" => {
                let v = self.av();
                let ids: Vec<Id> = self.sel.iter().copied().filter(|i| self.doc.get(*i).map(|e| e.kind.is_anno() && e.view == Some(v.id) && matches!(e.kind, Kind::Text | Kind::Tag | Kind::Symbol | Kind::SpotElev | Kind::LegendBox | Kind::Image) && !e.pts.is_empty()).unwrap_or(false)).collect();
                ui.label(format!("{} note(s) chosen in this view.", ids.len()));
                if ids.len() < 2 {
                    ui.label("Choose two or more notes or tags; this window can stay open.");
                }
                ui.add_enabled_ui(ids.len() > 1, |ui| {
                    for row in [&[("Left", 0), ("Centre", 1), ("Right", 2)][..], &[("Top", 3), ("Middle", 4), ("Bottom", 5)], &[("Spread Across", 6), ("Spread Up and Down", 7)]] {
                        ui.horizontal(|ui| {
                            for (n, k) in row {
                                if ui.button(*n).clicked() {
                                    let mut p: Vec<P2> = ids.iter().map(|i| self.doc.get(*i).unwrap().pts[0]).collect();
                                    line_up(&mut p, *k);
                                    for (i, q) in ids.iter().zip(p) {
                                        self.doc.get_mut(*i).unwrap().pts[0] = q;
                                    }
                                }
                            }
                        });
                    }
                });
            }
            "External Tools" => self.tools_window(ui),
            _ => return false,
        }
        true
    }

    // ---------- scripts ----------
    pub fn run_script(&mut self, text: &str) -> bool {
        if !self.kit.opts.scripts_ok {
            self.kit.extra.said = vec!["Scripts are switched off (Macro Security).".into()];
            return false;
        }
        let v = self.av();
        let level = if self.doc.level(v.level).is_some() { v.level } else { self.doc.levels[0].id };
        let before = self.doc.clone();
        match run::run(&mut self.doc, level, &self.sel.clone(), text, &self.kit.extra.given.clone()) {
            Ok(r) => {
                let mut l = r.said;
                l.extend(r.results.iter().map(|r| format!("{} = {}", r.0, (r.1 * 1000.0).round() / 1000.0)));
                l.push(format!("Done{}.", if r.made.is_empty() { String::new() } else { format!(": made {} thing(s)", r.made.len()) }));
                self.status = l.last().cloned().unwrap_or_default();
                self.kit.extra.said = l;
                let sel: Vec<Id> = r.sel.into_iter().filter(|i| self.exists(*i)).take(5000).collect();
                self.sel = sel;
                self.fix_views();
                true
            }
            Err(e) => {
                // a script that stops half way changes nothing
                self.doc = before;
                self.status = e.clone();
                self.kit.extra.said = vec![e, "Nothing was changed.".into()];
                false
            }
        }
    }
    fn script_list(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.kit.extra;
        let l = &mut self.doc.kit.scripts;
        s.script = s.script.min(l.len().saturating_sub(1));
        ui.horizontal_wrapped(|ui| {
            for (i, (n, _)) in l.iter().enumerate() {
                if ui.selectable_label(s.script == i, n).clicked() && s.script != i {
                    (s.script, s.given, s.said) = (i, BTreeMap::new(), vec![]);
                }
            }
        });
        ui.horizontal(|ui| {
            if ui.button("New").clicked() {
                l.push((format!("Script {}", l.len() + 1), "# One command on each line\n".into()));
                (s.script, s.given, s.said) = (l.len() - 1, BTreeMap::new(), vec![]);
            }
            ui.menu_button("Add an Example", |ui| {
                crate::ui::roomy(ui);
                for (n, t) in run::EXAMPLES {
                    if ui.button(*n).clicked() {
                        l.push((n.to_string(), t.to_string()));
                        (s.script, s.given, s.said) = (l.len() - 1, BTreeMap::new(), vec![]);
                        ui.close();
                    }
                }
            });
            if !l.is_empty() && ui.button("Delete").clicked() {
                l.remove(s.script);
                (s.script, s.said) = (0, vec![]);
            }
        });
    }
    fn input_rows(&mut self, ui: &mut egui::Ui, text: &str) {
        let given = &mut self.kit.extra.given;
        for i in run::inputs(text) {
            ui.horizontal(|ui| {
                ui.label(&i.name);
                let mut x = given.get(&i.name).copied().unwrap_or(i.value);
                let r = if i.to > i.from {
                    let mut s = egui::Slider::new(&mut x, i.from..=i.to);
                    if i.step > 0.0 {
                        s = s.step_by(i.step);
                    }
                    ui.add(s)
                } else {
                    ui.add(egui::DragValue::new(&mut x))
                };
                if r.changed() {
                    given.insert(i.name.clone(), x);
                }
            });
        }
    }
    fn said(&self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("said").max_height(130.0).show(ui, |ui| {
            for l in &self.kit.extra.said {
                ui.label(l);
            }
        });
    }
    fn scripts_window(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(620.0);
        self.script_list(ui);
        let i = self.kit.extra.script;
        if let Some((name, text)) = self.doc.kit.scripts.get_mut(i) {
            ui.horizontal(|ui| {
                ui.label("Name:");
                ui.text_edit_singleline(name);
            });
            egui::ScrollArea::vertical().id_salt("code").max_height(300.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(text).code_editor().desired_rows(14).desired_width(f32::INFINITY));
            });
            let text = text.clone();
            if ui.add_enabled(self.kit.opts.scripts_ok, egui::Button::new("Run")).clicked() {
                self.run_script(&text);
            }
            self.said(ui);
        } else {
            ui.label("No scripts yet. Add an example to see how they work.");
        }
        ui.collapsing("What a script can say", |ui| ui.label(egui::RichText::new(run::HELP).monospace().size(11.0)));
    }
    fn player_window(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(380.0);
        if self.doc.kit.scripts.is_empty() {
            ui.label("This project holds no scripts yet. Add an example, or write one in the Macro Manager.");
        }
        self.script_list(ui);
        let i = self.kit.extra.script;
        if let Some((_, text)) = self.doc.kit.scripts.get(i).cloned() {
            if let Some(about) = text.lines().next().and_then(|l| l.strip_prefix('#')) {
                ui.label(about.trim());
            }
            self.input_rows(ui, &text);
            if ui.add_enabled(self.kit.opts.scripts_ok, egui::Button::new("Run")).clicked() {
                self.run_script(&text);
            }
            self.said(ui);
        }
    }

    // ---------- boxes and wires ----------
    fn boxes_window(&mut self, ui: &mut egui::Ui) {
        let v = self.av();
        ui.horizontal(|ui| {
            ui.menu_button("Add a Box", |ui| {
                crate::ui::roomy(ui);
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for b in BOXES {
                        if ui.button(b.0).on_hover_text(b.3).clicked() {
                            let n = self.doc.kit.nodes.len() as f32;
                            self.doc.kit.nodes.push(Node { what: b.0.into(), text: if b.0.starts_with("Make") { String::new() } else { b.2.into() }, at: [40.0 + (n * 37.0) % 500.0, 40.0 + (n * 53.0) % 320.0], from: vec![0; b.1.len()] });
                            ui.close();
                        }
                    }
                });
            });
            if self.doc.kit.nodes.is_empty() && ui.button("Add an Example").clicked() {
                self.doc.kit.nodes = run::example_boxes();
            }
            let ready = !self.doc.kit.nodes.is_empty() && self.kit.opts.scripts_ok;
            for (n, keep) in [("Try", false), ("Run", true)] {
                if ui.add_enabled(ready, egui::Button::new(n)).on_hover_text(if keep { "Changes the project" } else { "Only shows what would come out" }).clicked() {
                    let level = if self.doc.level(v.level).is_some() { v.level } else { self.doc.levels[0].id };
                    let mut d = self.doc.clone();
                    let out = run::run_boxes(&mut d, level, &self.sel.clone());
                    let bad = out.iter().filter(|o| o.is_err()).count();
                    if keep && bad == 0 {
                        self.doc = d;
                    }
                    self.status = if bad > 0 { format!("{} box(es) could not do their work; nothing was changed.", bad) } else if keep { "The program ran.".into() } else { "Tried it; nothing was changed.".into() };
                    self.kit.extra.out = out;
                }
            }
            if ui.button("Clear").clicked() {
                self.doc.kit.nodes.clear();
                self.kit.extra.out.clear();
            }
            ui.label("Click an output, then an input to join them. Click a joined input to take its wire off.");
        });
        egui::ScrollArea::both().max_height(460.0).max_width(900.0).auto_shrink([false, false]).show(ui, |ui| {
            let far = self.doc.kit.nodes.iter().fold([880.0f32, 440.0f32], |m, n| [m[0].max(n.at[0] + 230.0), m[1].max(n.at[1] + 160.0)]);
            let (rect, back) = ui.allocate_exact_size(egui::vec2(far[0], far[1]), egui::Sense::click());
            let p = ui.painter_at(rect);
            let dark = ui.visuals().dark_mode;
            p.rect_filled(rect, 4.0, if dark { egui::Color32::from_gray(34) } else { egui::Color32::from_gray(238) });
            if back.clicked() {
                self.kit.extra.wire = 0;
            }
            let (wide, row) = (180.0f32, 20.0f32);
            let nodes = self.doc.kit.nodes.clone();
            let about = |n: &Node| BOXES.iter().find(|b| b.0 == n.what).copied().unwrap_or(BOXES[0]);
            let corner = |n: &Node| rect.min + egui::vec2(n.at[0].max(8.0), n.at[1].max(4.0));
            let socket = |n: &Node, k: usize| corner(n) + egui::vec2(0.0, 52.0 + row * k as f32);
            let plug = |n: &Node| corner(n) + egui::vec2(wide, 12.0);
            let wire = egui::Stroke::new(2.0, egui::Color32::from_rgb(70, 130, 190));
            let curve = |a: egui::Pos2, b: egui::Pos2| {
                let d = egui::vec2(((b.x - a.x).abs() * 0.5).max(30.0), 0.0);
                egui::epaint::CubicBezierShape::from_points_stroke([a, a + d, b - d, b], false, egui::Color32::TRANSPARENT, wire)
            };
            for n in &nodes {
                for (k, f) in n.from.iter().enumerate() {
                    if let Some(m) = f.checked_sub(1).and_then(|i| nodes.get(i)) {
                        p.add(curve(plug(m), socket(n, k)));
                    }
                }
            }
            if let (Some(m), Some(at)) = (self.kit.extra.wire.checked_sub(1).and_then(|i| nodes.get(i)), ui.input(|i| i.pointer.hover_pos())) {
                p.add(curve(plug(m), at));
            }
            let mut gone = None;
            for (i, n) in nodes.iter().enumerate() {
                let b = about(n);
                let c = corner(n);
                let has_text = !b.2.is_empty() || n.what.starts_with("Make") || n.what == "Text";
                let high = 46.0 + row * b.1.len().max(1) as f32 + 20.0;
                let body = egui::Rect::from_min_size(c, egui::vec2(wide, high));
                let out = self.kit.extra.out.get(i).cloned();
                let bad = matches!(out, Some(Err(_)));
                p.rect(body, 5.0, if dark { egui::Color32::from_gray(52) } else { egui::Color32::WHITE }, egui::Stroke::new(1.0, if bad { egui::Color32::from_rgb(200, 70, 50) } else { egui::Color32::from_gray(140) }), egui::StrokeKind::Middle);
                let head = egui::Rect::from_min_size(c, egui::vec2(wide, 22.0));
                p.rect_filled(head, 5.0, egui::Color32::from_rgb(60, 95, 130));
                p.text(c + egui::vec2(8.0, 11.0), egui::Align2::LEFT_CENTER, &n.what, egui::FontId::proportional(12.5), egui::Color32::WHITE);
                let grab = ui.interact(egui::Rect::from_min_size(c, egui::vec2(wide - 42.0, 22.0)), ui.id().with(("box", i)), egui::Sense::drag()).on_hover_text(b.3);
                if grab.dragged() {
                    let d = grab.drag_delta();
                    let m = &mut self.doc.kit.nodes[i];
                    m.at = [(m.at[0] + d.x).max(8.0), (m.at[1] + d.y).max(4.0)];
                }
                let x = egui::Rect::from_center_size(c + egui::vec2(wide - 28.0, 11.0), egui::vec2(16.0, 16.0));
                p.text(x.center(), egui::Align2::CENTER_CENTER, "x", egui::FontId::proportional(12.0), egui::Color32::WHITE);
                if ui.interact(x, ui.id().with(("gone", i)), egui::Sense::click()).on_hover_text("Delete this box").clicked() {
                    gone = Some(i);
                }
                if has_text {
                    ui.put(egui::Rect::from_min_size(c + egui::vec2(8.0, 25.0), egui::vec2(wide - 16.0, 18.0)), egui::TextEdit::singleline(&mut self.doc.kit.nodes[i].text).id_salt(("node text", i)));
                }
                let dot = |at: egui::Pos2, on: bool| p.circle(at, 5.0, if on { wire.color } else { egui::Color32::from_gray(200) }, egui::Stroke::new(1.0, egui::Color32::from_gray(90)));
                dot(plug(n), self.kit.extra.wire == i + 1);
                if ui.interact(egui::Rect::from_center_size(plug(n), egui::vec2(16.0, 16.0)), ui.id().with(("plug", i)), egui::Sense::click()).clicked() {
                    self.kit.extra.wire = if self.kit.extra.wire == i + 1 { 0 } else { i + 1 };
                }
                for (k, name) in b.1.iter().enumerate() {
                    let at = socket(n, k);
                    let from = n.from.get(k).copied().unwrap_or(0);
                    dot(at, from > 0);
                    p.text(at + egui::vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, *name, egui::FontId::proportional(12.0), ui.visuals().text_color());
                    if ui.interact(egui::Rect::from_center_size(at + egui::vec2(20.0, 0.0), egui::vec2(60.0, 18.0)), ui.id().with(("socket", i, k)), egui::Sense::click()).clicked() {
                        let w = std::mem::take(&mut self.kit.extra.wire);
                        let m = &mut self.doc.kit.nodes[i];
                        m.from.resize(b.1.len(), 0);
                        m.from[k] = if w == i + 1 { 0 } else { w };
                    }
                }
                if let Some(o) = out {
                    let (w, col) = match &o {
                        Ok(v) => (v.show(), ui.visuals().weak_text_color()),
                        Err(e) => (e.clone(), egui::Color32::from_rgb(200, 70, 50)),
                    };
                    let w: String = if w.chars().count() > 34 { w.chars().take(32).chain("...".chars()).collect() } else { w };
                    p.text(body.left_bottom() + egui::vec2(8.0, -10.0), egui::Align2::LEFT_CENTER, w, egui::FontId::proportional(10.5), col);
                }
            }
            if let Some(i) = gone {
                self.doc.kit.nodes.remove(i);
                for n in &mut self.doc.kit.nodes {
                    for f in &mut n.from {
                        *f = if *f == i + 1 { 0 } else if *f > i + 1 { *f - 1 } else { *f };
                    }
                }
                self.kit.extra.out.clear();
                self.kit.extra.wire = 0;
            }
        });
    }

    // ---------- studies ----------
    fn study_window(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        ui.set_min_width(440.0);
        ui.label("Tries a script with many different inputs on copies of the project and compares its results. The project itself stays as it is until you choose one.");
        self.script_list(ui);
        let i = self.kit.extra.script;
        let Some((_, text)) = self.doc.kit.scripts.get(i).cloned() else {
            ui.label("Add the example \"Column grid\" or \"Simple tower\" to see how a study works.");
            return;
        };
        for i in run::inputs(&text) {
            ui.label(if i.to > i.from { format!("{}: {} to {}{}", i.name, i.from, i.to, if i.step > 0.0 { format!(" in steps of {}", i.step) } else { String::new() }) } else { format!("{}: always {}", i.name, i.value) });
        }
        let goals: Vec<String> = text.lines().filter_map(|l| l.trim().strip_prefix("result ")).filter_map(|l| l.split_once('=')).map(|l| l.0.trim().to_string()).collect();
        let s = &mut self.kit.extra;
        if !goals.contains(&s.goal) {
            s.goal.clear();
        }
        ui.horizontal(|ui| {
            ui.label("Look for:");
            egui::ComboBox::from_id_salt("goal").selected_text(if s.goal.is_empty() { "An even spread" } else { &s.goal }).show_ui(ui, |ui| {
                ui.selectable_value(&mut s.goal, String::new(), "An even spread");
                for g in &goals {
                    ui.selectable_value(&mut s.goal, g.clone(), g);
                }
            });
            if !s.goal.is_empty() {
                ui.radio_value(&mut s.most, false, "as small as can be");
                ui.radio_value(&mut s.most, true, "as large as can be");
            }
        });
        ui.horizontal(|ui| {
            ui.label("Tries:");
            ui.add(egui::DragValue::new(&mut s.tries).range(5..=500));
        });
        if ui.add_enabled(self.kit.opts.scripts_ok, egui::Button::new("Start")).clicked() {
            let v = self.av();
            let level = if self.doc.level(v.level).is_some() { v.level } else { self.doc.levels[0].id };
            let s = &self.kit.extra;
            let goal = (!s.goal.is_empty()).then_some((s.goal.as_str(), s.most));
            match run::study(&self.doc, level, &text, s.tries, goal, 20.0) {
                Ok(f) => {
                    self.status = format!("Tried {} different inputs.", f.len());
                    self.kit.extra.found = f;
                    self.kit.extra.found_for = i;
                    self.kit.extra.sort = 0;
                    self.dlg = Dlg::Kit("Explore Outcomes");
                }
                Err(e) => self.kit.extra.said = vec![e],
            }
            let _ = close;
        }
        self.said(ui);
    }
    fn outcomes_window(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        let mut found = std::mem::take(&mut self.kit.extra.found);
        if found.is_empty() {
            ui.label("No study has run yet. Use Create Study first.");
            return;
        }
        let names: Vec<String> = found[0].given.keys().cloned().chain(found[0].results.iter().map(|r| r.0.clone())).collect();
        let of = |t: &run::Try, k: usize| -> f64 { t.given.values().copied().chain(t.results.iter().map(|r| r.1)).nth(k).unwrap_or(0.0) };
        // how the first two results lie to one another
        let g = found[0].given.len();
        let (a, b) = if found[0].results.len() > 1 { (g, g + 1) } else { (0, g) };
        let (rect, _) = ui.allocate_exact_size(egui::vec2(420.0, 150.0), egui::Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_stroke(rect, 2.0, egui::Stroke::new(1.0, egui::Color32::from_gray(150)), egui::StrokeKind::Middle);
        let range = |k: usize| found.iter().map(|t| of(t, k)).fold((f64::MAX, f64::MIN), |m, x| (m.0.min(x), m.1.max(x)));
        let (ra, rb) = (range(a), range(b));
        let spot = |t: &run::Try| {
            let f = |x: f64, r: (f64, f64)| if r.1 > r.0 { ((x - r.0) / (r.1 - r.0)) as f32 } else { 0.5 };
            rect.min + egui::vec2(14.0 + f(of(t, a), ra) * (rect.width() - 28.0), rect.height() - 22.0 - f(of(t, b), rb) * (rect.height() - 40.0))
        };
        for t in &found {
            p.circle_filled(spot(t), 3.0, egui::Color32::from_rgb(70, 130, 190));
        }
        let small = egui::FontId::proportional(10.5);
        p.text(rect.right_bottom() + egui::vec2(-6.0, -2.0), egui::Align2::RIGHT_BOTTOM, &names[a], small.clone(), ui.visuals().text_color());
        p.text(rect.min + egui::vec2(6.0, 2.0), egui::Align2::LEFT_TOP, &names[b], small, ui.visuals().text_color());
        let mut pick = None;
        ui.label("Click a heading to sort by it; click it again to turn the order round.");
        egui::ScrollArea::both().max_height(320.0).show(ui, |ui| {
            egui::Grid::new("outcomes").striped(true).show(ui, |ui| {
                ui.label("");
                for (k, n) in names.iter().enumerate() {
                    if ui.button(n).clicked() {
                        let s = &mut self.kit.extra.sort;
                        *s = if *s == k * 2 + 1 { k * 2 + 2 } else { k * 2 + 1 };
                        let down = *s % 2 == 0;
                        found.sort_by(|x, y| if down { of(y, k).total_cmp(&of(x, k)) } else { of(x, k).total_cmp(&of(y, k)) });
                    }
                }
                ui.end_row();
                for t in &found {
                    if ui.button("Use This").clicked() {
                        pick = Some(t.given.clone());
                    }
                    for k in 0..names.len() {
                        ui.label(format!("{}", (of(t, k) * 100.0).round() / 100.0));
                    }
                    ui.end_row();
                }
            });
        });
        self.kit.extra.found = found;
        if let Some(g) = pick {
            if let Some((_, text)) = self.doc.kit.scripts.get(self.kit.extra.found_for).cloned() {
                self.kit.extra.given = g;
                *close = self.run_script(&text);
            }
        }
    }

    // ---------- numbering, finishes ----------
    fn numbering_window(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        let s = &mut self.kit.extra;
        let kind = s.kind.unwrap_or(Kind::Door);
        egui::ComboBox::from_label("Category").selected_text(kind.label()).show_ui(ui, |ui| {
            for k in ALL_KINDS.iter().filter(|k| !k.is_anno() && self.doc.elems.iter().any(|e| e.kind == **k)) {
                ui.selectable_value(&mut s.kind, Some(*k), k.label());
            }
        });
        egui::ComboBox::from_label("Written to").selected_text(FIELDS[s.field]).show_ui(ui, |ui| FIELDS.iter().enumerate().for_each(|(i, f)| drop(ui.selectable_value(&mut s.field, i, *f))));
        egui::ComboBox::from_label("Order").selected_text(ORDERS[s.order]).show_ui(ui, |ui| ORDERS.iter().enumerate().for_each(|(i, f)| drop(ui.selectable_value(&mut s.order, i, *f))));
        ui.horizontal(|ui| {
            ui.label("Before the number:");
            ui.add(egui::TextEdit::singleline(&mut s.prefix).desired_width(70.0));
            ui.label("Start:");
            ui.add(egui::DragValue::new(&mut s.start));
            ui.label("Step:");
            ui.add(egui::DragValue::new(&mut s.step).range(1..=1000));
            ui.label("Digits:");
            ui.add(egui::DragValue::new(&mut s.digits).range(1..=8));
        });
        let chosen: Vec<Id> = self.sel.iter().copied().filter(|i| self.doc.get(*i).map(|e| e.kind == kind).unwrap_or(false)).collect();
        let mut ids: Vec<Id> = if chosen.len() > 1 { chosen.clone() } else { self.doc.elems.iter().filter(|e| e.kind == kind && !e.linked).map(|e| e.id).collect() };
        match s.order {
            0 | 1 => self.doc.reading_order(&mut ids, s.order == 1),
            3 => ids.sort(),
            _ => {}
        }
        ui.label(format!("{} of them {}.", ids.len(), if chosen.len() > 1 { "(the chosen ones)" } else { "in the project" }));
        let name = |i: usize| format!("{}{:0w$}", s.prefix, s.start + s.step * i as i64, w = s.digits);
        ui.label(format!("{}, {}, {} ...", name(0), name(1), name(2)));
        if ui.add_enabled(!ids.is_empty(), egui::Button::new("Number Them")).clicked() {
            for (i, id) in ids.iter().enumerate() {
                let w = name(i);
                let e = self.doc.get_mut(*id).unwrap();
                match s.field {
                    0 => e.mark = w,
                    1 => e.comments = w,
                    _ => e.text = w,
                }
            }
            self.status = format!("Numbered {}.", ids.len());
            *close = true;
        }
    }
    fn finish_window(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        ui.label("Puts thin layers on the walls, floor and ceiling of rooms, leaving doors and windows open. Running it again replaces the earlier ones.");
        let u = self.doc.units;
        let s = &mut self.kit.extra;
        let mats: Vec<String> = { let mut m: Vec<String> = self.doc.types.iter().map(|t| t.material.clone()).filter(|m| !m.is_empty()).collect(); m.sort(); m.dedup(); m };
        for (i, n) in ["Walls", "Floor", "Ceiling"].iter().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut s.does[i], *n);
                ui.add(egui::DragValue::new(&mut s.thick[i]).range(1.0..=300.0).suffix(" mm"));
                egui::ComboBox::from_id_salt(("finish", i)).selected_text(&s.stuff[i]).show_ui(ui, |ui| {
                    for m in &mats {
                        ui.selectable_value(&mut s.stuff[i], m.clone(), m);
                    }
                });
            });
        }
        ui.horizontal(|ui| {
            ui.label("Height of the wall finish:");
            ui.add(egui::DragValue::new(&mut s.high).range(100.0..=20_000.0).suffix(" mm"));
            ui.label(format!("({})", fmt_len(mm(s.high), u)));
        });
        let some: Vec<Id> = self.sel.iter().copied().filter(|i| self.doc.get(*i).map(|e| e.kind == Kind::Room).unwrap_or(false)).collect();
        let rooms: Vec<Element> = self.doc.elems.iter().filter(|e| e.kind == Kind::Room && (some.is_empty() || some.contains(&e.id))).cloned().collect();
        ui.label(format!("{} room(s){}", rooms.len(), if some.is_empty() { "; choose some to finish only those" } else { " chosen" }));
        let (does, thick, high, stuff) = (s.does, s.thick, s.high, s.stuff.clone());
        if ui.add_enabled(!rooms.is_empty() && does.contains(&true), egui::Button::new("Make the Finishes")).clicked() {
            let n = self.make_finishes(&rooms, does, thick, high, &stuff);
            self.status = format!("Made {} piece(s) of finish in {} room(s).", n, rooms.len());
            *close = true;
        }
    }
    pub fn make_finishes(&mut self, rooms: &[Element], does: [bool; 3], thick: [f64; 3], high: f64, stuff: &[String; 3]) -> usize {
        let mut names: [String; 3] = Default::default();
        for (i, n) in ["Wall", "Floor", "Ceiling"].iter().enumerate() {
            names[i] = format!("{} Finish {} {} mm", n, stuff[i], thick[i]);
            self.need_type(Kind::InPlace, &names[i], 0.0, high, 0.0, &stuff[i]);
        }
        let mut n = 0;
        for r in rooms {
            let id = r.id.to_string();
            self.doc.elems.retain(|e| e.prop("Finish of") != id);
            n += self.doc.finish_room(r, does, thick.map(mm), mm(high), &names).len();
        }
        n
    }

    // ---------- printing, finding, handing over ----------
    fn print_window(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        ui.set_min_width(380.0);
        let list: Vec<(Id, String)> = {
            let mut l: Vec<&View> = self.doc.views.iter().collect();
            l.sort_by_key(|v| (v.kind != ViewKind::Sheet, v.kind.group(), v.sheet_no.clone(), v.name.clone()));
            l.iter().map(|v| (v.id, format!("{}: {} {}", v.kind.one(), v.sheet_no, v.name))).collect()
        };
        egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
            for (id, n) in &list {
                let mut on = self.kit.extra.picks.contains(id);
                if ui.checkbox(&mut on, n).changed() {
                    if on { self.kit.extra.picks.insert(*id); } else { self.kit.extra.picks.remove(id); }
                }
            }
        });
        ui.checkbox(&mut self.kit.extra.apart, "A file of its own for each");
        let picks: Vec<View> = list.iter().filter(|l| self.kit.extra.picks.contains(&l.0)).filter_map(|l| self.doc.view(l.0).cloned()).collect();
        ui.horizontal(|ui| {
            if ui.add_enabled(!picks.is_empty(), egui::Button::new(format!("Save {} as PDF...", picks.len()))).clicked() && self.shot.is_none() {
                let done = if self.kit.extra.apart {
                    crate::buttons::FileDialog::new().pick_folder().map(|d| self.print_apart(&picks, &d))
                } else {
                    crate::buttons::FileDialog::new().add_filter("PDF document", &["pdf"]).set_file_name(format!("{}.pdf", file_name(&self.doc.info.name))).save_file().map(|p| std::fs::write(&p, crate::files_out::pdf(&self.doc, &picks, &self.hides)).map(|_| 1).map_err(|e| e.to_string()))
                };
                if let Some(d) = done {
                    self.status = match d {
                        Ok(n) => format!("Saved {} file(s).", n),
                        Err(e) => format!("Could not save: {}", e),
                    };
                    *close = true;
                }
            }
            if ui.add_enabled(!picks.is_empty(), egui::Button::new("Send to Printer")).on_hover_text("Hands a PDF to the program that opens PDF files on this computer, which prints it on the usual printer").clicked() && self.shot.is_none() {
                let p = std::env::temp_dir().join("BIMCraft print.pdf");
                let sent = std::fs::write(&p, crate::files_out::pdf(&self.doc, &picks, &self.hides)).map_err(|e| e.to_string()).and_then(|_| {
                    if print_with_system(&p).map_err(|e| e.to_string())? { Ok(()) } else { Err("no program on this computer prints PDF files by itself. Save the PDF and print it from a PDF reader".into()) }
                });
                self.status = match sent {
                    Ok(_) => "Sent to the printer.".into(),
                    Err(e) => format!("Could not print: {}.", e),
                };
                *close = true;
            }
        });
    }
    pub fn print_apart(&self, picks: &[View], dir: &Path) -> Result<usize, String> {
        let mut used: HashSet<String> = HashSet::new();
        for v in picks {
            let base = file_name(format!("{} {}", v.sheet_no, v.name).trim());
            let mut name = base.clone();
            let mut k = 2;
            while !used.insert(name.to_lowercase()) {
                name = format!("{} {}", base, k);
                k += 1;
            }
            std::fs::write(dir.join(format!("{}.pdf", name)), crate::files_out::pdf(&self.doc, &[v.clone()], &self.hides)).map_err(|e| e.to_string())?;
        }
        Ok(picks.len())
    }
    fn finder_window(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        ui.set_min_width(420.0);
        ui.label("Type what you want to do:");
        let r = ui.add(egui::TextEdit::singleline(&mut self.kit.extra.find).desired_width(f32::INFINITY));
        r.request_focus();
        let l = find_commands(&self.kit.extra.find);
        let go = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut run = None;
        egui::ScrollArea::vertical().max_height(340.0).auto_shrink([false, true]).show(ui, |ui| {
            for (i, (id, label, place)) in l.iter().take(60).enumerate() {
                ui.horizontal(|ui| {
                    if ui.button(*label).clicked() || (go && i == 0) {
                        run = Some(*id);
                    }
                    ui.weak(place);
                });
            }
            if l.is_empty() {
                ui.label("No command has those words.");
            }
        });
        if let Some(id) = run {
            *close = true;
            self.dlg = Dlg::None;
            self.cmd(id, &ui.ctx().clone());
        }
    }
    fn model_window(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(380.0);
        ui.horizontal(|ui| {
            ui.label("Find:");
            ui.text_edit_singleline(&mut self.kit.extra.find);
        });
        let f = self.kit.extra.find.to_lowercase();
        let mut tree: BTreeMap<(i64, String), BTreeMap<&str, Vec<Id>>> = BTreeMap::new();
        for e in self.doc.elems.iter().filter(|e| !e.kind.is_anno() && !e.faint()) {
            let words = format!("{} {} {} {} {}", e.kind.label(), e.ty, e.mark, e.text, e.id);
            if !f.is_empty() && !words.to_lowercase().contains(&f) {
                continue;
            }
            let level = e.host.and_then(|h| self.doc.get(h)).map(|h| h.level).unwrap_or(e.level);
            tree.entry(((self.doc.elev(level) * 1000.0) as i64, self.doc.level_name(level))).or_default().entry(e.kind.label()).or_default().push(e.id);
        }
        let mut pick: Option<Vec<Id>> = None;
        egui::ScrollArea::vertical().max_height(420.0).auto_shrink([false, true]).show(ui, |ui| {
            for ((_, level), kinds) in &tree {
                let n: usize = kinds.values().map(|v| v.len()).sum();
                egui::CollapsingHeader::new(format!("{} ({})", level, n)).id_salt(("level", level)).default_open(tree.len() < 4).show(ui, |ui| {
                    for (k, ids) in kinds {
                        egui::CollapsingHeader::new(format!("{} ({})", k, ids.len())).id_salt((level, k)).show(ui, |ui| {
                            if ui.small_button("Select All of These").clicked() {
                                pick = Some(ids.clone());
                            }
                            for id in ids.iter().take(300) {
                                let e = self.doc.get(*id).unwrap();
                                if ui.selectable_label(self.sel.contains(id), format!("{} {} {}", e.ty, e.mark, e.text)).clicked() {
                                    pick = Some(vec![*id]);
                                }
                            }
                            if ids.len() > 300 {
                                ui.weak(format!("and {} more; type above to narrow it down", ids.len() - 300));
                            }
                        });
                    }
                });
            }
        });
        if let Some(p) = pick {
            self.sel = p;
            // look at it, where the view shows places as a plan does
            let v = self.av();
            if v.kind.is_plan() {
                let c = self.sel_center();
                if let Some(cam) = self.cams.get_mut(&v.id) {
                    cam.c = c;
                }
            }
        }
    }
    fn tools_window(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(460.0);
        ui.label("Programs of your own to start from here. {file} in a command stands for this project's file.");
        let mut gone = None;
        let mut run = None;
        for (i, (n, c)) in self.kit.opts.tools.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.button(n).clicked() {
                    run = Some(c.clone());
                }
                ui.weak(c);
                if ui.small_button("Remove").clicked() {
                    gone = Some(i);
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Name:");
            ui.add(egui::TextEdit::singleline(&mut self.kit.extra.tool.0).desired_width(110.0));
            ui.label("Command:");
            ui.add(egui::TextEdit::singleline(&mut self.kit.extra.tool.1).desired_width(180.0));
            if ui.button("Browse...").clicked() {
                if let Some(p) = self.ask_file("Programs", &["exe", "bat", "cmd"]) {
                    self.kit.extra.tool.1 = format!("\"{}\"", p.display());
                }
            }
        });
        let t = self.kit.extra.tool.clone();
        let mut save = gone.is_some();
        if let Some(i) = gone {
            self.kit.opts.tools.remove(i);
        }
        if ui.add_enabled(!t.0.trim().is_empty() && !t.1.trim().is_empty(), egui::Button::new("Add")).clicked() {
            self.kit.opts.tools.push(t);
            self.kit.extra.tool = Default::default();
            save = true;
        }
        if save && self.shot.is_none() {
            self.kit.opts.save();
        }
        if let Some(c) = run.filter(|_| self.shot.is_none()) {
            let file = self.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
            let parts = command_parts(&c, &file);
            self.status = match parts.split_first().map(|(p, a)| std::process::Command::new(p).args(a).spawn()) {
                Some(Ok(_)) => "Started.".into(),
                Some(Err(e)) => format!("Could not start it: {}", e),
                None => "That command is empty.".into(),
            };
        }
    }
}
/// Opens a file with the program this computer uses for its kind.
pub(crate) fn open_with_system(p: &Path) -> std::io::Result<()> {
    if crate::buttons::quiet() {
        return Ok(());
    }
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(program).arg(p).spawn().map(|_| ())
}
/// Sends a PDF to the usual printer; false when the computer could not.
fn print_with_system(p: &Path) -> std::io::Result<bool> {
    if crate::buttons::quiet() {
        return Ok(false);
    }
    let done = if cfg!(windows) {
        std::process::Command::new("powershell").args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", "try { Start-Process -FilePath $env:BIMCRAFT_PRINT -Verb Print -ErrorAction Stop } catch { exit 1 }"]).env("BIMCRAFT_PRINT", p).status()
    } else {
        // macOS and Linux both print through CUPS
        std::process::Command::new("lp").arg(p).status()
    };
    done.map(|s| s.success())
}
/// A command line as its program and words; quotes keep words with spaces together.
pub fn command_parts(line: &str, file: &str) -> Vec<String> {
    let (mut out, mut word, mut quoted, mut some) = (vec![], String::new(), false, false);
    for c in line.chars().chain([' ']) {
        match c {
            '"' => {
                quoted = !quoted;
                some = true;
            }
            ' ' if !quoted => {
                if some || !word.is_empty() {
                    out.push(word.replace("{file}", file));
                }
                word.clear();
                some = false;
            }
            c => word.push(c),
        }
    }
    out
}
/// Commands whose name, hint or place holds all of some words; best fits first.
pub fn find_commands(words: &str) -> Vec<(&'static str, &'static str, String)> {
    let w: Vec<String> = words.to_lowercase().split_whitespace().map(|s| s.to_string()).collect();
    let mut out: Vec<(usize, &'static str, &'static str, String)> = vec![];
    let mut seen = HashSet::new();
    let mut add = |id: &'static str, label: &'static str, tip: &str, place: String| {
        let l = label.to_lowercase();
        let all = format!("{} {} {}", l, tip.to_lowercase(), place.to_lowercase());
        if w.iter().all(|x| all.contains(x)) && seen.insert(id) {
            let inside = w.iter().filter(|x| l.contains(x.as_str())).count();
            let first = w.first().map(|x| l.starts_with(x.as_str())).unwrap_or(false);
            out.push(((w.len() - inside) * 2 + !first as usize, id, label, place));
        }
    };
    for t in crate::catalog::TABS {
        for p in t.panels {
            for b in p.btns {
                add(b.id, b.label, b.tip, format!("{}, {}", t.name, p.name));
            }
        }
    }
    for (tab, place, label, id) in crate::catalog::every() {
        add(id, label, "", format!("{tab}, {place}"));
    }
    out.sort_by_key(|o| o.0);
    out.into_iter().map(|o| (o.1, o.2, o.3)).collect()
}
/// A project with nothing in it but this one's types, layers and materials.
pub fn library(doc: &Doc) -> Doc {
    let mut d = Doc::new(doc.units);
    (d.types, d.layers, d.paints) = (doc.types.clone(), doc.layers.clone(), doc.paints.clone());
    d.bring_families(doc, None);
    d.info.name = format!("{} types", doc.info.name);
    d
}
/// The chosen elements as a 3D shape standing on the zero point.
pub fn component(doc: &Doc, ids: &[Id]) -> String {
    let mut d = doc.clone();
    d.elems.retain(|e| ids.contains(&e.id) || e.host.map(|h| ids.contains(&h)).unwrap_or(false) || e.kind.geo() == Geo::Hosted);
    let faces = crate::render::all_faces(&d);
    let pts: Vec<[f64; 3]> = faces.iter().flat_map(|f| f.pts.iter().copied()).collect();
    if let Some(low) = pts.iter().map(|p| p[2]).min_by(|a, b| a.total_cmp(b)) {
        let (a, b) = bounds(&pts.iter().map(|p| p2(p[0], p[1])).collect::<Vec<_>>());
        let all: Vec<Id> = d.elems.iter().map(|e| e.id).collect();
        d.shift(&all, a.lerp(b, 0.5) * -1.0);
        d.levels.iter_mut().for_each(|l| l.elev -= low);
    }
    crate::export::obj(&d)
}
/// Every element, type, level and room as tables a database can take in.
pub fn save_tables(doc: &Doc, dir: &Path) -> Result<(), String> {
    let head = |h: &[&str]| h.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let fields = ["Category", "Type", "Mark", "Name", "Level", "Length", "Width", "Height", "Offset", "Area", "Volume", "Material", "Phase", "Comments"];
    let extra: BTreeSet<String> = doc.elems.iter().flat_map(|e| e.props.keys().cloned()).collect();
    let elems: Vec<Vec<String>> = doc.elems.iter().filter(|e| !e.kind.is_anno() && !e.linked).map(|e| std::iter::once(e.id.to_string()).chain(std::iter::once(e.host.map(|h| h.to_string()).unwrap_or_default())).chain(fields.iter().map(|f| doc.value_of(e, f))).chain(extra.iter().map(|p| e.prop(p).to_string())).collect()).collect();
    let types: Vec<Vec<String>> = doc.types.iter().map(|t| vec![t.kind.label().into(), t.name.clone(), format!("{:.1}", t.w / MM), format!("{:.1}", t.h / MM), format!("{:.1}", t.d / MM), t.material.clone()]).collect();
    let levels: Vec<Vec<String>> = doc.levels.iter().map(|l| vec![l.id.to_string(), l.name.clone(), format!("{:.1}", l.elev / MM)]).collect();
    let views: Vec<Vec<String>> = doc.views.iter().map(|v| vec![v.id.to_string(), v.kind.one().into(), v.name.clone(), v.sheet_no.clone(), v.scale.to_string()]).collect();
    let mut h = head(&["Id", "Host Id"]);
    h.extend(head(&fields));
    h.extend(extra);
    for (name, h, r) in [("Elements", h, elems), ("Types", head(&["Category", "Type", "Width", "Height", "Depth", "Material"]), types), ("Levels", head(&["Id", "Name", "Elevation"]), levels), ("Views", head(&["Id", "Kind", "Name", "Number", "Scale"]), views)] {
        std::fs::write(dir.join(format!("{}.csv", name)), format!("\u{feff}{}", crate::export::csv(&h, &r))).map_err(|e| e.to_string())?;
    }
    Ok(())
}
/// Whether a link's file may go into a folder made to be sent: a file of the kind the link
/// reads, not one of the program's own (a project from someone else may name any file, such
/// as the person's keys, and ask to have the folder sent back).
/// A file on another computer is looked at only when the folder is made (`look`), not each
/// time the window is drawn: Windows would reach out to that computer with the person's sign-in.
pub fn may_hand_over(l: &crate::kit::Link, look: bool) -> Result<(), &'static str> {
    let from = Path::new(&l.path);
    if crate::links::far(&l.path) && !look {
        return Err("on another computer: looked at when the folder is made");
    }
    let ext = from.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let fits = crate::links::ASKS.iter().any(|a| a.what == l.what && a.exts.contains(&ext.as_str()));
    let own = crate::panels::own_folder().zip(from.canonicalize().ok()).is_some_and(|(o, f)| o.canonicalize().is_ok_and(|o| f.starts_with(o)));
    if !fits {
        Err("not a file of the kind this link reads")
    } else if own || !from.is_file() {
        Err("not a file that can be sent")
    } else {
        Ok(())
    }
}
/// A folder with the project and all its linked files.
pub fn hand_over(doc: &Doc, dir: &Path) -> Result<String, String> {
    let base = file_name(&doc.info.name);
    let to = {
        let mut p: PathBuf = dir.join(&base);
        let mut k = 2;
        while p.exists() {
            p = dir.join(format!("{} {}", base, k));
            k += 1;
        }
        p
    };
    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    let mut d = doc.clone();
    let (mut n, mut lost) = (0, vec![]);
    for l in &mut d.kit.links {
        let from = PathBuf::from(&l.path);
        if let Err(why) = may_hand_over(l, true) {
            lost.push(format!("{} ({why})", l.name));
            continue;
        }
        let name = from.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let mut file = to.join(&name);
        let mut k = 2;
        while file.exists() && std::fs::read(&file).ok() != std::fs::read(&from).ok() {
            file = to.join(format!("{} {}", k, name));
            k += 1;
        }
        match std::fs::copy(&from, &file) {
            Ok(_) => {
                // found beside the project wherever the folder goes
                l.path = file.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                n += 1;
            }
            Err(_) => lost.push(l.name.clone()),
        }
    }
    // a project handed over is on its own
    (d.kit.central, d.kit.rev) = (String::new(), 0);
    let text = serde_json::to_string_pretty(&d).map_err(|e| e.to_string())?;
    std::fs::write(to.join(format!("{}.bimcraft", base)), text).map_err(|e| e.to_string())?;
    Ok(format!("Wrote the project and {} linked file(s) to {}{}", n, to.display(), if lost.is_empty() { ".".to_string() } else { format!("; not found: {}.", lost.join(", ")) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_folder_to_send_takes_only_files_of_the_links_kind() {
        let dir = std::env::temp_dir().join(format!("bimcraft-send-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plan.dwg"), b"x").unwrap();
        std::fs::write(dir.join("id_ed25519"), b"secret").unwrap();
        let link = |p: &str, what: &str| crate::kit::Link { name: p.into(), path: dir.join(p).display().to_string(), what: what.into(), ..Default::default() };
        assert!(may_hand_over(&link("plan.dwg", "CAD"), false).is_ok());
        assert!(may_hand_over(&link("id_ed25519", "CAD"), false).is_err());
        assert!(may_hand_over(&link("plan.dwg", "Image"), false).is_err());
        let far = crate::kit::Link { name: "far".into(), path: r"\\host\share\plan.dwg".into(), what: "CAD".into(), ..Default::default() };
        assert!(may_hand_over(&far, false).unwrap_err().contains("another computer"));
        let mut d = Doc::sample();
        d.kit.links = vec![link("plan.dwg", "CAD"), link("id_ed25519", "CAD")];
        let out = dir.join("out");
        let said = hand_over(&d, &out).unwrap();
        let made: Vec<String> = std::fs::read_dir(out.read_dir().unwrap().next().unwrap().unwrap().path()).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().to_string()).collect();
        assert!(made.iter().any(|f| f == "plan.dwg") && !made.iter().any(|f| f.contains("id_ed25519")), "{made:?} {said}");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn finishes_cover_the_walls_and_leave_the_openings() {
        let d = Doc::sample();
        let mut app = App::with(d, None);
        let rooms: Vec<Element> = app.doc.elems.iter().filter(|e| e.kind == Kind::Room).cloned().collect();
        let stuff = ["Plaster".to_string(), "Timber".into(), "Plaster".into()];
        assert!(app.make_finishes(&rooms, [true; 3], [10.0, 20.0, 12.0], 2400.0, &stuff) > 10);
        for r in &rooms {
            let of: Vec<&Element> = app.doc.elems.iter().filter(|e| e.prop("Finish of") == r.id.to_string()).collect();
            let vol: f64 = of.iter().filter(|e| e.ty.starts_with("Wall")).map(|e| app.doc.volume(e)).sum();
            let (_, around) = app.doc.room_size(r).unwrap();
            let full = around * mm(10.0) * mm(2380.0);
            assert!(vol < full && vol > full * 0.6, "{} of {}", vol, full);
            let floor: f64 = of.iter().filter(|e| e.ty.starts_with("Floor")).map(|e| app.doc.area(e)).sum();
            assert!((floor - app.doc.area(r)).abs() < 1e-6);
        }
        // again: the same, not twice
        let n = app.doc.elems.len();
        app.make_finishes(&rooms, [true; 3], [10.0, 20.0, 12.0], 2400.0, &stuff);
        assert_eq!(app.doc.elems.len(), n);
    }
    #[test]
    fn needless_notes_are_found() {
        let mut d = Doc::sample();
        let n = d.needless_notes().len();
        let v = d.views[0].id;
        for t in ["Same", "Same", " ", "Other"] {
            let mut e = d.make(Kind::Text, 0, None);
            (e.view, e.pts, e.text) = (Some(v), vec![p2(500.0, 500.0)], t.into());
            d.elems.push(e);
        }
        assert_eq!((n, d.needless_notes().len()), (0, 2));
    }
    #[test]
    fn parts_of_a_project_are_saved_on_their_own() {
        let d = Doc::sample();
        assert!(library(&d).elems.is_empty() && library(&d).types == d.types);
        let f = d.elems.iter().find(|e| e.kind == Kind::Furniture).map(|e| e.id).unwrap_or(d.elems[0].id);
        let b = crate::read::obj(&component(&d, &[f]), 1.0 / 0.3048);
        assert!(!b.is_empty() && b.iter().flat_map(|b| &b.faces).flat_map(|f| &f.pts).all(|p| p[2] > -1e-3));
        let dir = std::env::temp_dir().join(format!("bimcraft-tables-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        save_tables(&d, &dir).unwrap();
        let n = std::fs::read_to_string(dir.join("Elements.csv")).unwrap().lines().count();
        assert!(n > 20, "{}", n);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn notes_line_up() {
        let mut p = [p2(0.0, 5.0), p2(9.0, 1.0), p2(3.0, 2.0)];
        line_up(&mut p, 6);
        assert_eq!(p[2].x, 4.5);
        line_up(&mut p, 3);
        assert!(p.iter().all(|q| q.y == 5.0));
    }
    #[test]
    fn commands_are_found_by_their_words() {
        assert_eq!(find_commands("wall")[0].0, "wall");
        assert_eq!(find_commands("gutter")[0].0, "gutter");
        assert!(find_commands("zzz").is_empty());
        assert_eq!(command_parts("\"C:\\A B\\x.exe\" -o {file} \"\"", "p q"), ["C:\\A B\\x.exe", "-o", "p q", ""]);
    }
    #[test]
    fn a_project_is_handed_over_with_its_files() {
        let dir = std::env::temp_dir().join(format!("bimcraft-hand-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("g.csv");
        std::fs::write(&f, "0,0,0").unwrap();
        let mut d = Doc::sample();
        d.info.name = "A/B".into();
        d.kit.links.push(Link { name: "g.csv".into(), path: f.display().to_string(), what: "Topography".into(), ..Default::default() });
        hand_over(&d, &dir).unwrap();
        let p = dir.join("A-B");
        assert!(p.join("g.csv").exists());
        let back = crate::links::read_project(&p.join("A-B.bimcraft")).unwrap();
        assert!(back.elems.len() == d.elems.len() && Path::new(&back.kit.links[0].path).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn doors_are_numbered_in_reading_order_and_ducts_drawn() {
        let mut d = Doc::sample();
        let mut ids: Vec<Id> = d.elems.iter().filter(|e| e.kind == Kind::Window).map(|e| e.id).collect();
        d.reading_order(&mut ids, false);
        let y: Vec<f64> = ids.iter().map(|i| d.spot_of(d.get(*i).unwrap()).y).collect();
        assert!(y.windows(2).all(|w| w[1] < w[0] + 13.2));
        assert!(d.schematic().is_none());
        let l = d.levels[0].id;
        let mut e = d.make(Kind::Duct, l, None);
        e.pts = vec![p2(0.0, 0.0), p2(20.0, 0.0)];
        d.elems.push(e);
        let v = d.schematic().unwrap();
        let n = d.elems.len();
        assert_eq!(d.schematic(), Some(v));
        assert!(d.elems.len() == n && d.elems.iter().any(|e| e.view == Some(v)));
    }
}
