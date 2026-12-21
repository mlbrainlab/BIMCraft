//! Assistants in the window: the switch and the rules, asking the person, the record of what
//! was done, and scripts that run by themselves after a change.

use crate::agent::{Allow, Ask, Desk, Diff, Host, Snap};
use crate::app::{App, Drag};
use crate::mcp::Door;
use crate::model::*;
use crate::ui::grey_text;
use eframe::egui;
use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

type Told<T> = Sender<Result<T, String>>;
/// What a request wants from the window.
pub enum Want {
    Snap(Sender<Snap>),
    Keep(Box<Change>),
    Undo(Told<String>),
    Save(Told<String>),
}
pub struct Change {
    pub tool: String,
    pub base: Doc,
    pub next: Doc,
    pub diff: Diff,
    pub ask: bool,
    pub reply: Told<Option<String>>,
}
/// What the window remembers about assistants.
#[derive(Default)]
pub struct AssistState {
    pub desk: Arc<Mutex<Desk>>,
    pub door: Option<Door>,
    pub wants: Option<Receiver<Want>>,
    /// the line of the assistant inside the window (see chat.rs)
    pub inner: Option<(Sender<Want>, Receiver<Want>)>,
    /// changes waiting for the person's yes
    pub asks: VecDeque<Change>,
    /// the project as the assistant's last change left it
    pub last: Option<Doc>,
    /// the things of the project when scripts last looked
    pub seen: Option<Vec<Element>>,
    /// the project's own scripts that run after each change wait: it came from elsewhere and
    /// the person has not let them run yet (and whether the person was told)
    pub held: bool,
    pub held_told: bool,
    pub trouble: String,
    /// let in for this one time, whatever the kept choice is
    pub now: bool,
}

/// A request's line to the window. Each question waits for the window's next picture.
struct Line {
    to: Sender<Want>,
    ctx: egui::Context,
    desk: Arc<Mutex<Desk>>,
}
const GONE: &str = "The person switched assistants off, or closed the window";
impl Line {
    fn put<T>(&self, w: Want, get: Receiver<T>) -> Result<T, String> {
        self.to.send(w).map_err(|_| GONE.to_string())?;
        self.ctx.request_repaint();
        get.recv().map_err(|_| GONE.to_string())
    }
}
impl Host for Line {
    fn snap(&mut self) -> Result<Snap, String> {
        let (s, g) = channel();
        self.put(Want::Snap(s), g)
    }
    fn desk(&self) -> Arc<Mutex<Desk>> {
        self.desk.clone()
    }
    fn keep(&mut self, tool: &str, base: &Doc, next: Doc, diff: &Diff, ask: bool) -> Result<Option<String>, String> {
        let (reply, g) = channel();
        self.put(Want::Keep(Box::new(Change { tool: tool.into(), base: base.clone(), next, diff: diff.clone(), ask, reply })), g)?
    }
    fn undo(&mut self) -> Result<String, String> {
        let (s, g) = channel();
        self.put(Want::Undo(s), g)?
    }
    fn save(&mut self) -> Result<String, String> {
        let (s, g) = channel();
        self.put(Want::Save(s), g)?
    }
}

impl App {
    /// Once for every picture: opens or closes the door, and answers what came in.
    pub fn assist_tick(&mut self, ctx: &egui::Context) {
        self.scripts_listen(ctx);
        let on = (self.kit.opts.assist && self.shot.is_none()) || self.kit.assist.now;
        let (allow, ask) = (self.kit.opts.assist_may, self.kit.opts.assist_ask);
        if let Ok(mut d) = self.kit.assist.desk.lock() {
            (d.allow, d.ask) = (allow, ask);
        }
        if on && self.kit.assist.door.is_none() && self.kit.assist.trouble.is_empty() {
            if let Ok(mut d) = self.kit.assist.desk.lock() {
                d.file = crate::mcp::record();
            }
            self.let_in(ctx, true);
        }
        if !on && self.kit.assist.door.is_some() {
            // (whoever still waits hears that it is over)
            (self.kit.assist.door, self.kit.assist.wants) = (None, None);
            self.kit.assist.asks.clear();
        }
        let wants: Vec<Want> = self.kit.assist.wants.iter().chain(self.kit.assist.inner.iter().map(|i| &i.1)).flat_map(|w| w.try_iter()).collect();
        for w in wants {
            self.answer(w);
        }
        self.ask_window(ctx);
    }
    /// The line the assistant inside the window works through: the same rules, questions and
    /// record as for those from outside, whether or not those are let in. `record`: what it
    /// does is also written to the record's file.
    pub fn inner_line(&mut self, ctx: &egui::Context, record: bool) -> Box<dyn Host + Send> {
        let a = &mut self.kit.assist;
        if let Ok(mut d) = a.desk.lock() {
            (d.allow, d.ask) = (self.kit.opts.assist_may, self.kit.opts.assist_ask);
            if record && d.file.is_none() {
                d.file = crate::mcp::record();
            }
        }
        let to = a.inner.get_or_insert_with(channel).0.clone();
        Box::new(Line { to, ctx: ctx.clone(), desk: a.desk.clone() })
    }
    /// (for pictures only: a question as an assistant's request brings it up)
    pub fn show_question(&mut self) {
        let mut s = Snap::of(self.doc.clone());
        let doors: Vec<Id> = self.doc.elems.iter().filter(|e| e.kind == Kind::Door).map(|e| e.id).collect();
        let _ = crate::agent::act(&mut s, "set_values", &serde_json::json!({"changes": [{"ids": doors, "values": {"Comments": "Check the width"}}]}));
        let _ = crate::agent::act(&mut s, "create_elements", &serde_json::json!({"elements": [{"category": "Furniture", "points": [[5000, 5000]]}]}));
        let (reply, _) = channel();
        let diff = Diff::of(&self.doc, &s.doc);
        self.kit.assist.asks.push_back(Change { tool: "run_javascript".into(), base: self.doc.clone(), next: s.doc, diff, ask: true, reply });
    }
    pub fn let_in(&mut self, ctx: &egui::Context, tell: bool) {
        let (to, get) = channel();
        let (ctx, desk) = (ctx.clone(), self.kit.assist.desk.clone());
        // (a sender may not be shared between threads, so each request gets its own)
        let to = Mutex::new(to);
        match Door::open(tell, move || Box::new(Line { to: to.lock().unwrap_or_else(|e| e.into_inner()).clone(), ctx: ctx.clone(), desk: desk.clone() })) {
            Ok(d) => (self.kit.assist.door, self.kit.assist.wants) = (Some(d), Some(get)),
            Err(e) => self.kit.assist.trouble = e,
        }
    }
    fn answer(&mut self, w: Want) {
        match w {
            Want::Snap(to) => {
                let v = self.av();
                let mut s = Snap::of(self.doc.clone());
                if self.doc.level(v.level).is_some() && v.kind.is_plan() {
                    s.level = v.level;
                }
                (s.view, s.sel, s.scripts, s.listen) = (v.id, self.sel.clone(), self.kit.opts.scripts_ok, !self.kit.assist.held);
                let _ = to.send(s);
            }
            Want::Keep(c) if c.ask => self.kit.assist.asks.push_back(*c),
            Want::Keep(c) => self.take_change(*c),
            Want::Undo(to) => {
                let ours = self.kit.assist.last.as_ref() == Some(&self.doc);
                let _ = to.send(if ours && !self.undo.is_empty() {
                    self.do_undo();
                    self.fix_views();
                    self.kit.assist.last = None;
                    self.status = "The assistant took back its last change.".into();
                    Ok("the last change".into())
                } else {
                    Err("The project was changed since, or there is nothing of yours to take back".into())
                });
            }
            Want::Save(to) => {
                let _ = to.send(match self.path.clone() {
                    None => Err("This project has no file yet: the person has to save it once".into()),
                    Some(p) => {
                        self.save(false);
                        if self.dirty { Err(self.status.clone()) } else { Ok(p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()) }
                    }
                });
            }
        }
    }
    fn take_change(&mut self, c: Change) {
        if c.base != self.doc {
            let _ = c.reply.send(Ok(None));
            return;
        }
        self.push_undo();
        self.doc = c.next;
        self.pts.clear();
        let keep: Vec<Id> = self.sel.iter().copied().filter(|i| self.exists(*i)).collect();
        self.sel = keep;
        self.fix_views();
        // (scripts that listen have had their turn already)
        self.kit.assist.seen = None;
        self.kit.assist.last = Some(self.doc.clone());
        self.status = format!("The assistant changed the project: {}. Undo takes it back.", c.diff.say());
        let _ = c.reply.send(Ok(Some(String::new())));
    }
    /// The question whether a change may be kept.
    fn ask_window(&mut self, ctx: &egui::Context) {
        let Some(c) = self.kit.assist.asks.front() else { return };
        let (mut yes, mut no, mut show) = (false, false, false);
        let waiting = self.kit.assist.asks.len() - 1;
        egui::Window::new("The Assistant Asks").collapsible(false).resizable(true).default_width(460.0).anchor(egui::Align2::RIGHT_TOP, egui::vec2(-16.0, 210.0)).show(ctx, |ui| {
            ui.label(format!("It wants to change the project ({}): {}.", c.tool.replace('_', " "), c.diff.say()));
            egui::ScrollArea::vertical().id_salt("wanted").max_height(220.0).show(ui, |ui| {
                for l in c.diff.lines(60) {
                    ui.label(l);
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                yes = ui.button("Allow").clicked();
                no = ui.button("Refuse").clicked();
                show = ui.button("Show Me Where").clicked();
            });
            ui.label(egui::RichText::new(if waiting > 0 { format!("{waiting} more waiting. Undo takes back what you allow.") } else { "Undo takes back what you allow.".into() }).color(grey_text()));
        });
        if show {
            let ids: Vec<Id> = c.diff.changed.iter().map(|x| x.0).chain(c.diff.removed.iter().map(|x| x.0)).collect();
            self.sel = ids.into_iter().filter(|i| self.exists(*i)).collect();
            self.status = if self.sel.is_empty() { "It only adds new things, so there is nothing to show yet.".into() } else { format!("{} thing(s) it wants to change are selected.", self.sel.len()) };
        } else if yes || no {
            self.ask_answer(yes);
        }
    }
    /// The person's answer to the change that waits first.
    pub fn ask_answer(&mut self, yes: bool) {
        let Some(c) = self.kit.assist.asks.pop_front() else { return };
        if yes {
            self.take_change(c);
        } else {
            let _ = c.reply.send(Err("The person refused this change".into()));
            self.status = "Refused. Nothing was changed.".into();
        }
    }
    /// The window with the switch, the rules and the record.
    pub fn assist_window(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(560.0);
        ui.set_max_width(640.0);
        let before = self.kit.opts.clone();
        let o = &mut self.kit.opts;
        ui.horizontal_wrapped(|ui| {
            ui.label("An assistant can work on the project with you: one inside BIMCraft that uses a key of your own,");
            if ui.link("the Assistant window").clicked() {
                self.kit.chat.open = true;
            }
            ui.label(", or assistant programs on this computer that speak MCP. These rules hold for both.");
        });
        ui.checkbox(&mut o.assist, "Let assistants on this computer use this window");
        ui.add_space(4.0);
        ui.strong("What it may do");
        for (a, name, about) in Allow::EACH {
            ui.horizontal(|ui| {
                ui.radio_value(&mut o.assist_may, a, name);
                ui.label(egui::RichText::new(about).color(grey_text()));
            });
        }
        ui.add_space(4.0);
        ui.strong("When you are asked");
        ui.horizontal(|ui| {
            for (a, name) in Ask::EACH {
                ui.add_enabled_ui(o.assist_may != Allow::Look, |ui| ui.radio_value(&mut o.assist_ask, a, name));
            }
        });
        if *o != before {
            self.kit.assist.trouble.clear();
            self.kit.assist.now &= self.kit.opts.assist == before.assist;
            if self.shot.is_none() {
                self.kit.opts.save();
            }
        }
        let on = self.kit.assist.door.is_some();
        ui.label(egui::RichText::new(if !self.kit.assist.trouble.is_empty() { self.kit.assist.trouble.as_str() } else if on { "Ready: an assistant can connect now." } else { "Switched off: nothing can connect." }).color(grey_text()));
        ui.separator();
        ui.collapsing("Setting up your assistant", |ui| {
            ui.label("Put this into the list of MCP servers in your assistant's settings, then start the assistant again:");
            let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let text = serde_json::to_string_pretty(&serde_json::json!({"mcpServers": {"bimcraft": {"command": exe, "args": ["--mcp"]}}})).unwrap_or_default();
            ui.add(egui::Label::new(egui::RichText::new(&text).monospace().size(11.5)).wrap());
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(text);
            }
        });
        ui.collapsing("What it can be asked for", |ui| {
            egui::ScrollArea::vertical().id_salt("tools").max_height(220.0).show(ui, |ui| {
                for t in crate::agent::tools() {
                    ui.label(egui::RichText::new(t.name).monospace());
                    ui.label(egui::RichText::new(t.about).color(grey_text()));
                }
            });
        });
        ui.separator();
        ui.strong("What it did");
        let (log, trial) = self.kit.assist.desk.lock().map(|d| (d.log.iter().rev().take(200).cloned().collect::<Vec<_>>(), d.trial.is_some())).unwrap_or_default();
        if trial {
            ui.horizontal(|ui| {
                ui.label("It is trying something on a copy. Your project is not touched.");
                if ui.button("Throw the Copy Away").clicked() {
                    if let Ok(mut d) = self.kit.assist.desk.lock() {
                        d.trial = None;
                    }
                }
            });
        }
        if log.is_empty() {
            ui.label(egui::RichText::new("Nothing yet.").color(grey_text()));
        }
        egui::ScrollArea::vertical().id_salt("record").max_height(180.0).show(ui, |ui| {
            egui::Grid::new("record rows").striped(true).num_columns(4).show(ui, |ui| {
                for e in &log {
                    ui.label(e.ago());
                    ui.label(&e.tool);
                    ui.label(if e.kept { "Changed" } else { "" });
                    ui.add(egui::Label::new(e.came.chars().take(90).collect::<String>()).truncate()).on_hover_text(format!("{}\n{}", e.with, e.came));
                    ui.end_row();
                }
            });
        });
    }
    /// What tells the project's scripts that run after each change apart from others: the
    /// person lets them run once, and they run whenever a project holds the same ones.
    pub fn scripts_mark(doc: &Doc) -> Option<String> {
        let mut waiting: Vec<&(String, String)> = doc.kit.scripts.iter().filter(|s| !crate::run::waits_for(&s.1).is_empty()).collect();
        if waiting.is_empty() {
            return None;
        }
        waiting.sort();
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        waiting.hash(&mut h);
        Some(format!("scripts {:016x}", h.finish()))
    }
    /// After a project is opened: its scripts that run after each change wait until the person
    /// lets them, unless the same ones ran on this computer before.
    pub fn hold_scripts(&mut self) {
        self.kit.assist.seen = None;
        self.kit.assist.held_told = false;
        self.kit.assist.held = Self::scripts_mark(&self.doc).is_some_and(|m| !self.known_place(&m));
    }
    /// The person lets the project's scripts run, now and whenever these come again.
    pub fn free_scripts(&mut self) {
        self.kit.assist.held = false;
        if let Some(m) = Self::scripts_mark(&self.doc) {
            self.learn_place(&m);
        }
    }
    /// Runs the project's scripts that wait for a change, once it is finished.
    fn scripts_listen(&mut self, ctx: &egui::Context) {
        if !self.kit.opts.scripts_ok || !self.doc.kit.scripts.iter().any(|s| !crate::run::waits_for(&s.1).is_empty()) {
            self.kit.assist.seen = None;
            return;
        }
        if self.kit.assist.held {
            self.kit.assist.seen = None;
            if !self.kit.assist.held_told && self.last_edit.is_finite() {
                self.kit.assist.held_told = true;
                self.status = "This project has scripts of its own that run after each change. They wait, because they have not run on this computer before: Manage > Macro Security lets them run.".into();
            }
            return;
        }
        let Some(before) = &self.kit.assist.seen else {
            self.kit.assist.seen = Some(self.doc.elems.clone());
            return;
        };
        // not in the middle of a drag, an outline or a word
        if *before == self.doc.elems || ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input() || !matches!(self.drag, Drag::None) || !self.pts.is_empty() {
            return;
        }
        let before = std::mem::take(&mut self.kit.assist.seen).unwrap_or_default();
        let heard = self.doc.on_change(&before);
        crate::agent::settle(&mut self.doc);
        if let Some(l) = heard.last() {
            self.status = l.clone();
        }
        self.kit.assist.seen = Some(self.doc.elems.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::ask_at;
    use serde_json::{json, Value};
    use std::time::Duration;

    /// Draws the window until the request is answered; `click`: press this button when asked.
    fn during(app: &mut App, ctx: &egui::Context, name: &'static str, args: Value, say: Option<bool>) -> Result<Value, String> {
        let (port, key) = app.kit.assist.door.as_ref().map(|d| (d.port, d.key.clone())).unwrap();
        let t = std::thread::spawn(move || ask_at(port, &key, name, &args).map(|a| a.value));
        for _ in 0..2000 {
            let wants: Vec<Want> = app.kit.assist.wants.iter().flat_map(|w| w.try_iter()).collect();
            wants.into_iter().for_each(|w| app.answer(w));
            let _ = ctx.run_pass(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), ..Default::default() }, |ctx| app.ask_window(ctx));
            if let (Some(yes), Some(c)) = (say, app.kit.assist.asks.pop_front()) {
                if yes { app.take_change(c) } else { let _ = c.reply.send(Err("The person refused this change".into())); }
            }
            if t.is_finished() {
                break;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        t.join().unwrap()
    }

    #[test]
    fn an_assistant_works_through_the_window() {
        let mut app = App::with(Doc::sample(), None);
        let ctx = egui::Context::default();
        app.let_in(&ctx, false);
        (app.kit.assist.desk.lock().unwrap().allow, app.kit.assist.desk.lock().unwrap().ask) = (Allow::All, Ask::Always);
        let before = app.doc.clone();
        let s = during(&mut app, &ctx, "project_summary", json!({}), None).unwrap();
        assert!(s["allowed"].as_str().unwrap().contains("delete"), "{s}");
        let chair = json!({"elements": [{"category": "Furniture", "points": [[2000, 2000]]}]});
        // refused, then allowed
        assert!(during(&mut app, &ctx, "create_elements", chair.clone(), Some(false)).unwrap_err().contains("refused"));
        assert!(app.doc == before && app.undo.is_empty());
        let r = during(&mut app, &ctx, "create_elements", chair, Some(true)).unwrap();
        assert!(r["kept"] == json!(true) && app.doc.elems.len() == before.elems.len() + 1 && app.undo.len() == 1, "{r}");
        // it can take back its own change, but not what the person did after it
        during(&mut app, &ctx, "undo_last", json!({}), None).unwrap();
        assert_eq!(app.doc.elems.len(), before.elems.len());
        assert!(during(&mut app, &ctx, "undo_last", json!({}), None).is_err());
        assert!(during(&mut app, &ctx, "save_project", json!({}), None).unwrap_err().contains("no file"));
        assert_eq!(app.kit.assist.desk.lock().unwrap().log.iter().filter(|e| e.kept).count(), 1);
    }

    #[test]
    fn a_script_runs_by_itself_after_a_change() {
        let mut app = App::with(Doc::sample(), Some("none.png".into()));
        let ctx = egui::Context::default();
        app.doc.kit.scripts.push(("Mark new walls".into(), "when added Walls\neach\n  set Comments = \"new, {Length:0} mm\"\nend\nsay Looked at the new walls".into()));
        app.assist_tick(&ctx);
        let l = app.doc.levels[0].id;
        app.push_undo();
        let mut w = app.doc.make(Kind::Wall, l, None);
        w.pts = vec![crate::geom::p2(100.0, 0.0), crate::geom::p2(100.0, 10.0)];
        let id = w.id;
        app.doc.elems.push(w);
        app.assist_tick(&ctx);
        assert_eq!(app.doc.get(id).unwrap().comments, "new, 3048 mm");
        assert!(app.status.contains("Looked at the new walls"), "{}", app.status);
        // one step back takes both away, and going back starts nothing
        app.do_undo();
        app.assist_tick(&ctx);
        app.assist_tick(&ctx);
        assert!(app.doc.get(id).is_none());
    }

    #[test]
    fn scripts_of_a_project_from_elsewhere_wait() {
        let mut d = Doc::sample();
        d.kit.scripts.push(("Mark new walls".into(), "when added Walls\neach\n  set Comments = \"new\"\nend".into()));
        // (as for pictures: nothing of the person's own settings is written)
        let mut app = App::with(Doc::sample(), Some("none.png".into()));
        assert!(!app.kit.assist.held);
        // (opened as a project is)
        app.load_doc(d, None);
        let ctx = egui::Context::default();
        assert!(app.kit.assist.held);
        let wall = |at: f64| json!({"elements": [{"category": "Walls", "points": [[at, 0], [at, 3000]]}]});
        let comments = |app: &App| app.doc.elems.iter().filter(|e| e.kind == Kind::Wall && e.comments == "new").count();
        // made in the window
        let l = app.doc.levels[0].id;
        app.assist_tick(&ctx);
        app.push_undo();
        let mut w = app.doc.make(Kind::Wall, l, None);
        w.pts = vec![crate::geom::p2(100.0, 0.0), crate::geom::p2(100.0, 10.0)];
        app.doc.elems.push(w);
        app.last_edit = 0.0;
        app.assist_tick(&ctx);
        app.assist_tick(&ctx);
        assert_eq!(comments(&app), 0);
        assert!(app.status.contains("wait"), "{}", app.status);
        // made by an assistant
        app.let_in(&ctx, false);
        (app.kit.assist.desk.lock().unwrap().allow, app.kit.assist.desk.lock().unwrap().ask) = (Allow::All, Ask::Never);
        during(&mut app, &ctx, "create_elements", wall(20000.0), None).unwrap();
        assert_eq!(comments(&app), 0);
        // once the person lets them, they run (and would on this computer from now on)
        app.free_scripts();
        assert!(!app.kit.assist.held && app.known_place(&App::scripts_mark(&app.doc).unwrap()));
        during(&mut app, &ctx, "create_elements", wall(30000.0), None).unwrap();
        assert_eq!(comments(&app), 1);
    }
}
