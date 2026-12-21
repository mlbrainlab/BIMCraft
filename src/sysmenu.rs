//! The menus for the system's own menu bar. On macOS that is the bar at the top of the screen:
//! BIMCraft, File, Edit, View, Tools, Window and Help, with the keys a Mac uses for them.
//! The original has no version for the Mac, so there is nothing of it to follow here; the
//! menus hold the commands of the File button and of the ribbon.
//!
//! The list of menus is plain data and the same on every system, so that it can be tried
//! anywhere; only [`install`] speaks with macOS.

use crate::app::App;
use eframe::egui;
use std::sync::mpsc::Receiver;
use std::time::Instant;

const MAC: bool = cfg!(target_os = "macos");

/// Something the system does itself, with its own name and keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    Services,
    Hide,
    HideOthers,
    ShowAll,
    CloseWindow,
    Minimize,
    Zoom,
    FullScreen,
    AllToFront,
}
#[cfg(test)]
impl Own {
    /// The keys the system gives it.
    pub fn keys(self) -> &'static str {
        match self {
            Own::Hide => "Cmd+H",
            Own::HideOthers => "Cmd+Alt+H",
            Own::CloseWindow => "Cmd+W",
            Own::Minimize => "Cmd+M",
            Own::FullScreen => "Cmd+Ctrl+F",
            _ => "",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// A command of the program: its name, the command, and its keys ("Cmd+Shift+S") or "".
    Cmd { title: String, id: String, keys: &'static str },
    Own(Own),
    Line,
    Sub(String, Vec<Entry>),
}

/// What the system should know a menu for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The first menu, which carries the program's name.
    App,
    Plain,
    /// The system lists the open windows in it.
    Window,
    /// The system puts its search box in it.
    Help,
}
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct Top {
    pub title: &'static str,
    pub role: Role,
    pub items: Vec<Entry>,
}

fn c(title: &str, id: &str) -> Entry {
    k(title, id, "")
}
fn k(title: &str, id: &str, keys: &'static str) -> Entry {
    Entry::Cmd { title: title.to_string(), id: id.to_string(), keys }
}
fn sub(title: &str, items: &[(&str, &str)]) -> Entry {
    Entry::Sub(title.to_string(), items.iter().map(|(t, i)| c(t, i)).collect())
}

/// The whole menu bar.
pub fn bar() -> Vec<Top> {
    use Entry::{Line, Own as O};
    let export = sub("Export", &[
        ("This View or Sheet as a PDF...", "export_pdf"),
        ("All Sheets as One PDF...", "export_sheets"),
        ("This View as a DWG Drawing...", "export_dwg"),
        ("This View as a DXF Drawing...", "export_dxf"),
        ("This View as a DGN Drawing...", "export_dgn"),
        ("This View or Sheet as a DWFx Document...", "export_dwfx"),
        ("All Sheets as One DWFx Document...", "export_dwfx_sheets"),
        ("This View as an SVG Drawing...", "export_svg"),
        ("This View as a PNG Image...", "export_png"),
        ("The Building as an IFC File...", "export_ifc"),
        ("The 3D Model as a DWG Drawing...", "export_dwg3d"),
        ("The 3D Model as a DGN Drawing...", "export_dgn3d"),
        ("The 3D Model as an FBX File...", "export_fbx"),
        ("The 3D Model as SAT Solids...", "export_sat"),
        ("The 3D Model as a COLLADA File...", "export_dae"),
        ("The 3D Model as a glTF File...", "export_glb"),
        ("The 3D Model as an OBJ File...", "export_obj"),
        ("The 3D Model as an STL File...", "export_stl"),
        ("This Schedule as a CSV Table...", "export_csv"),
        ("Rooms and Spaces as a gbXML File...", "export_gbxml"),
        ("A Picture or Film of the Model...", "render"),
        ("A Report on the Project", "project_report"),
        ("A Report on the Rooms", "rooms_report"),
        ("The Types of the Project as a Table...", "export_types"),
    ]);
    let import = sub("Import", &[
        ("Lines from a DWG, DXF or DGN Drawing...", "import_dxf"),
        ("A Drawing or 3D Shape (DWG, DGN, SAT, FBX ...)...", "import_cad"),
        ("The Lines of a PDF...", "import_pdf"),
        ("A Picture...", "import_image"),
        ("Rooms from a gbXML File...", "import_gbxml"),
        ("An IFC Building Model...", "link_ifc"),
    ]);
    let parts = sub("Save Parts of the Project", &[("All Types as a Library...", "save_library"), ("The Selection as a Component...", "save_component"), ("All Tables for a Database...", "save_tables")]);
    let cloud = sub("Cloud and Shared Folders", &[("Open Cloud Model...", "cloud_models"), ("Collaborate in Cloud...", "cloud_share"), ("Publish...", "publish"), ("Publish Settings...", "publish_settings")]);
    let theme = Entry::Sub("Theme".into(), crate::ui::Look::ALL.iter().map(|l| c(l.1, l.2)).collect());

    // every tab of the ribbon, with its buttons and its lists
    let mut tools = vec![c("Modify", "modify"), Line];
    for tab in crate::catalog::TABS {
        let mut inner: Vec<Entry> = vec![];
        for panel in tab.panels {
            // a button with related tools becomes a submenu holding them
            let mut btns: Vec<Entry> = vec![];
            for b in panel.btns.iter().filter(|b| !b.id.is_empty() && b.id != "modify") {
                match crate::catalog::drops(b.id) {
                    Some(list) => btns.push(sub(&one_line(b.label), list)),
                    None => btns.push(c(&one_line(b.label), b.id)),
                }
            }
            if !panel.down.is_empty() {
                btns.push(sub(&format!("More of {}", if panel.name.is_empty() { tab.name } else { panel.name }), panel.down));
            }
            if !btns.is_empty() {
                if !inner.is_empty() {
                    inner.push(Line);
                }
                inner.extend(btns);
            }
        }
        if !inner.is_empty() {
            tools.push(Entry::Sub(tab.name.to_string(), inner));
        }
    }

    vec![
        Top { title: "BIMCraft", role: Role::App, items: vec![
            c("About BIMCraft", "about"),
            Line,
            k("Settings...", "options", "Cmd+,"),
            Line,
            O(Own::Services),
            Line,
            O(Own::Hide),
            O(Own::HideOthers),
            O(Own::ShowAll),
            Line,
            // (through the program, so that it still asks about changes that are not saved)
            k("Quit BIMCraft", "exit", "Cmd+Q"),
        ] },
        Top { title: "File", role: Role::Plain, items: vec![
            k("New", "new", "Cmd+N"),
            c("New in Feet and Inches", "new_imperial"),
            k("Open...", "open", "Cmd+O"),
            c("Open the Sample House", "open_sample"),
            c("Close Project", "close_project"),
            Line,
            O(Own::CloseWindow),
            k("Save", "save", "Cmd+S"),
            k("Save As...", "save_as", "Cmd+Shift+S"),
            c("Save a Revit Copy...", "save_original"),
            Line,
            export,
            import,
            parts,
            cloud,
            Line,
            k("Print This View or Sheet...", "print", "Cmd+P"),
            c("Print Several Sheets...", "batch_print"),
        ] },
        Top { title: "Edit", role: Role::Plain, items: vec![
            k("Undo", "edit:undo", "Cmd+Z"),
            k("Redo", "edit:redo", "Cmd+Shift+Z"),
            Line,
            k("Cut", "edit:cut", "Cmd+X"),
            k("Copy", "edit:copy", "Cmd+C"),
            k("Paste", "edit:paste", "Cmd+V"),
            c("Paste in the Same Place", "paste_same"),
            c("Delete", "delete"),
            k("Select All", "edit:all", "Cmd+A"),
            Line,
            c("Find and Replace...", "find_replace"),
        ] },
        Top { title: "View", role: Role::Plain, items: vec![
            c("Zoom to Fit", "zoom_fit"),
            c("3D View", "view3d"),
            c("Thin Lines", "thin_lines"),
            Line,
            c("Properties", "toggle_props"),
            c("Project Browser", "toggle_browser"),
            c("Close Inactive Views", "close_inactive"),
            Line,
            theme,
            Line,
            O(Own::FullScreen),
        ] },
        Top { title: "Tools", role: Role::Plain, items: tools },
        Top { title: "Window", role: Role::Window, items: vec![O(Own::Minimize), O(Own::Zoom), Line, c("Assistant", "assistant"), Line, O(Own::AllToFront)] },
        Top { title: "Help", role: Role::Help, items: vec![c("Keyboard Shortcuts", "shortcuts"), c("Command Finder", "helper")] },
    ]
}

/// A button's name on one line (some are broken in two on the ribbon).
fn one_line(label: &str) -> String {
    label.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Every command in a list of entries, with its name and keys.
pub fn commands(items: &[Entry]) -> Vec<(String, String, &'static str)> {
    let mut out = vec![];
    for e in items {
        match e {
            Entry::Cmd { title, id, keys } => out.push((title.clone(), id.clone(), *keys)),
            Entry::Sub(_, inner) => out.extend(commands(inner)),
            Entry::Own(_) | Entry::Line => {}
        }
    }
    out
}

/// Undo, Redo, Cut, Copy, Paste and Select All belong to whatever has the keyboard: a text
/// box, or the drawing. They are passed on as the keys they stand for, so that each does with
/// them what it does when the keys are pressed. `clip` gives the words on the clipboard.
pub fn edit_event(id: &str, clip: impl FnOnce() -> String) -> Option<egui::Event> {
    let key = |key: egui::Key, shift: bool| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers { alt: false, ctrl: !MAC, shift, mac_cmd: MAC, command: true } };
    Some(match id {
        "edit:undo" => key(egui::Key::Z, false),
        "edit:redo" => key(egui::Key::Z, true),
        "edit:all" => key(egui::Key::A, false),
        "edit:cut" => egui::Event::Cut,
        "edit:copy" => egui::Event::Copy,
        "edit:paste" => egui::Event::Paste(clip().replace("\r\n", "\n")),
        _ => return None,
    })
}

#[cfg(target_os = "macos")]
fn clipboard_words() -> String {
    arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok()).unwrap_or_default()
}
#[cfg(not(target_os = "macos"))]
fn clipboard_words() -> String {
    String::new()
}

/// What the system's menu bar told, and what still waits to be done about it.
#[derive(Default)]
pub struct SysMenu {
    /// The system shows the menus; the File button inside the window is left out then.
    pub on: bool,
    got: Option<Receiver<(String, Instant)>>,
    /// When the last picture of the main window was finished.
    ended: Option<Instant>,
    /// Undo, Copy and the like, for the window that has the keyboard.
    pub wait: Vec<egui::Event>,
    /// They waited for a whole picture and no window took them.
    late: bool,
    run: Vec<String>,
    /// `--menu-check`: say whether the menu bar could be set up, and leave.
    pub check: bool,
}
impl SysMenu {
    /// Hands the menus to the system, where it has a menu bar of its own.
    pub fn start(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "macos")]
        match install(ctx) {
            Ok(got) => {
                self.got = Some(got);
                self.on = true;
            }
            Err(why) => eprintln!("The menu bar could not be set up: {why}"),
        }
        #[cfg(not(target_os = "macos"))]
        let _ = ctx;
    }
}

impl App {
    /// An item of the system's menu bar was chosen at that moment. What was chosen while the
    /// program was held up inside a picture is dropped: one of the system's own dialogs
    /// (Open, Save) was in front then, and the choice was not meant for the drawing behind it.
    pub fn sys_got(&mut self, id: &str, when: Instant) {
        if self.kit.sys.ended.is_some_and(|e| when < e) {
            return;
        }
        self.sys_pick(id);
    }
    /// An item of the system's menu bar was chosen.
    pub fn sys_pick(&mut self, id: &str) {
        match edit_event(id, clipboard_words) {
            Some(e) => self.kit.sys.wait.push(e),
            None => self.kit.sys.run.push(id.to_string()),
        }
    }
    /// Before each picture of the main window: takes what was chosen in the menu bar. Undo,
    /// Copy and the like go to this window when it has the keyboard; while the Assistant's own
    /// window has it, they are left for that one (see `chat_window`).
    pub fn sys_take(&mut self, raw: &mut egui::RawInput) {
        let picks: Vec<(String, Instant)> = self.kit.sys.got.as_ref().map(|g| g.try_iter().collect()).unwrap_or_default();
        for (id, when) in picks {
            self.sys_got(&id, when);
        }
        let other = self.kit.chat.open && self.kit.chat.own;
        let s = &mut self.kit.sys;
        if !s.wait.is_empty() && (raw.focused || !other || s.late) {
            raw.events.append(&mut s.wait);
        }
    }
    /// The commands chosen in the menu bar.
    pub fn sys_run(&mut self, ctx: &egui::Context) {
        for id in std::mem::take(&mut self.kit.sys.run) {
            self.cmd(&id, ctx);
        }
        if self.kit.sys.check {
            ctx.request_repaint();
            if self.frame > 20 {
                let n: usize = bar().iter().map(|t| commands(&t.items).len()).sum();
                println!("The system's menu bar: {}, {} menus with {n} commands", if self.kit.sys.on { "set up" } else { "not set up" }, bar().len());
                std::process::exit(if self.kit.sys.on { 0 } else { 1 });
            }
        }
    }
    /// After each picture: what no window took goes to the main window next time.
    pub fn sys_end(&mut self) {
        self.kit.sys.late = !self.kit.sys.wait.is_empty();
        self.kit.sys.ended = Some(Instant::now());
    }
}

/// Whether one of the system's own text boxes has the keyboard (the name in a Save dialog,
/// say). If so, Undo, Copy, Paste and the like are given to it the way the system does it,
/// and the program's windows hear nothing of them.
#[cfg(target_os = "macos")]
fn system_text_takes(id: &str) -> bool {
    use objc2::runtime::NSObjectProtocol;
    use objc2::{sel, ClassType, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSText};
    let action = match id {
        "edit:undo" => sel!(undo:),
        "edit:redo" => sel!(redo:),
        "edit:cut" => sel!(cut:),
        "edit:copy" => sel!(copy:),
        "edit:paste" => sel!(paste:),
        "edit:all" => sel!(selectAll:),
        _ => return false,
    };
    let Some(mtm) = MainThreadMarker::new() else { return false };
    let app = NSApplication::sharedApplication(mtm);
    let Some(first) = app.keyWindow().and_then(|w| w.firstResponder()) else { return false };
    // (the program's own windows have a plain view there, which is no text box)
    if !first.isKindOfClass(NSText::class()) {
        return false;
    }
    // SAFETY: these are the system's standard editing actions, which take any sender; with
    // no target named, the system offers them to whatever has the keyboard.
    unsafe { app.sendAction_to_from(action, None, None) }
}

/// An "&" in a name, written the way the menus want it (a single one marks a letter there).
#[cfg(any(target_os = "macos", test))]
fn amp(title: &str) -> String {
    title.replace('&', "&&")
}

/// Builds the menus and makes them the program's menu bar. The system then calls back for
/// every chosen item; the main window is asked for a new picture, which takes it up.
#[cfg(target_os = "macos")]
fn install(ctx: &egui::Context) -> Result<Receiver<(String, Instant)>, String> {
    use muda::accelerator::Accelerator;
    use muda::{IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

    fn fill(into: &Submenu, items: &[Entry], n: &mut usize) -> Result<(), String> {
        for e in items {
            let made: Box<dyn IsMenuItem> = match e {
                Entry::Cmd { title, id, keys } => {
                    let keys = if keys.is_empty() { None } else { Some(keys.parse::<Accelerator>().map_err(|e| e.to_string())?) };
                    // (a number in front: the same command may stand in two menus)
                    *n += 1;
                    Box::new(MenuItem::with_id(format!("{n}|{id}"), amp(title), true, keys))
                }
                Entry::Own(o) => Box::new(match o {
                    Own::Services => PredefinedMenuItem::services(None),
                    Own::Hide => PredefinedMenuItem::hide(None),
                    Own::HideOthers => PredefinedMenuItem::hide_others(None),
                    Own::ShowAll => PredefinedMenuItem::show_all(None),
                    Own::CloseWindow => PredefinedMenuItem::close_window(None),
                    Own::Minimize => PredefinedMenuItem::minimize(None),
                    Own::Zoom => PredefinedMenuItem::maximize(None),
                    Own::FullScreen => PredefinedMenuItem::fullscreen(None),
                    Own::AllToFront => PredefinedMenuItem::bring_all_to_front(None),
                }),
                Entry::Line => Box::new(PredefinedMenuItem::separator()),
                Entry::Sub(title, inner) => {
                    let s = Submenu::new(amp(title), true);
                    fill(&s, inner, n)?;
                    Box::new(s)
                }
            };
            into.append(made.as_ref()).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    let menu = Menu::new();
    let (mut n, mut window, mut help) = (0, None, None);
    for top in bar() {
        let s = Submenu::new(amp(top.title), true);
        fill(&s, &top.items, &mut n)?;
        menu.append(&s).map_err(|e| e.to_string())?;
        match top.role {
            Role::Window => window = Some(s),
            Role::Help => help = Some(s),
            Role::App | Role::Plain => {}
        }
    }
    menu.init_for_nsapp();
    if let Some(w) = &window {
        w.set_as_windows_menu_for_nsapp();
    }
    if let Some(h) = &help {
        h.set_as_help_menu_for_nsapp();
    }
    let (tell, got) = std::sync::mpsc::channel();
    let ctx = ctx.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        // (the system's own items do their work themselves and have no command)
        if let Some((_, id)) = e.id.0.split_once('|') {
            if !system_text_takes(id) {
                let _ = tell.send((id.to_string(), Instant::now()));
                ctx.request_repaint();
            }
        }
    })));
    // the menu bar stays for as long as the program runs
    std::mem::forget(menu);
    Ok(got)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Doc;

    fn all() -> Vec<(String, String, &'static str)> {
        bar().iter().flat_map(|t| commands(&t.items)).collect()
    }

    #[test]
    fn the_menu_bar_is_laid_out_like_a_macs() {
        let b = bar();
        assert_eq!(b.iter().map(|t| t.title).collect::<Vec<_>>(), ["BIMCraft", "File", "Edit", "View", "Tools", "Window", "Help"]);
        assert_eq!(b.iter().map(|t| t.role).collect::<Vec<_>>(), [Role::App, Role::Plain, Role::Plain, Role::Plain, Role::Plain, Role::Window, Role::Help]);
        // the keys a Mac uses
        let keys = |id: &str| all().into_iter().find(|c| c.1 == id).map(|c| c.2).unwrap_or("none");
        for (id, k) in [("new", "Cmd+N"), ("open", "Cmd+O"), ("save", "Cmd+S"), ("save_as", "Cmd+Shift+S"), ("print", "Cmd+P"), ("options", "Cmd+,"), ("exit", "Cmd+Q"), ("edit:undo", "Cmd+Z"), ("edit:redo", "Cmd+Shift+Z"), ("edit:cut", "Cmd+X"), ("edit:copy", "Cmd+C"), ("edit:paste", "Cmd+V"), ("edit:all", "Cmd+A")] {
            assert_eq!(keys(id), k, "{id}");
        }
        // no two items answer to the same keys, the system's own included
        fn owns(items: &[Entry]) -> Vec<&'static str> {
            items.iter().flat_map(|e| match e {
                Entry::Own(o) => vec![o.keys()],
                Entry::Sub(_, i) => owns(i),
                _ => vec![],
            }).collect()
        }
        let mut used: Vec<String> = all().iter().map(|c| c.2).chain(b.iter().flat_map(|t| owns(&t.items))).filter(|k| !k.is_empty()).map(|k| {
            let mut parts: Vec<String> = k.split('+').map(|p| p.to_uppercase()).collect();
            parts.sort();
            parts.join("+")
        }).collect();
        let n = used.len();
        used.sort();
        used.dedup();
        assert_eq!(used.len(), n, "{used:?}");
        // every key starts with Command, so that plain typing never reaches a menu
        assert!(all().iter().all(|c| c.2.is_empty() || c.2.starts_with("Cmd+")));
        // the first menu is the program's own, the way a Mac has it
        assert!(matches!(b[0].items.first(), Some(Entry::Cmd { id, .. }) if id == "about"));
        assert!(matches!(b[0].items.last(), Some(Entry::Cmd { id, .. }) if id == "exit"));
        assert!(b[0].items.contains(&Entry::Own(Own::Services)) && b[0].items.contains(&Entry::Own(Own::Hide)));
        assert!(b[5].items.contains(&Entry::Own(Own::Minimize)) && b[5].items.contains(&Entry::Own(Own::AllToFront)));
        // names are whole, and "&" is written so that it shows
        assert!(all().iter().all(|c| !c.0.trim().is_empty() && !c.0.contains('\n')));
        assert_eq!(amp("Room & Area"), "Room && Area");
    }

    #[test]
    fn every_command_of_the_menu_bar_is_known() {
        let src = [include_str!("app.rs"), include_str!("more.rs"), include_str!("steps.rs"), include_str!("panels.rs"), include_str!("look.rs"), include_str!("reports.rs"), include_str!("links.rs"), include_str!("team.rs"), include_str!("extras.rs"), include_str!("family_ui.rs"), include_str!("cloud.rs"), include_str!("chat.rs")].concat();
        for (title, id, _) in all() {
            if edit_event(&id, String::new).is_none() {
                assert!(src.contains(&format!("\"{id}\"")), "{title} ({id}) does nothing");
            }
        }
        // everything under the File button inside the window is in the menu bar too
        let ids: Vec<String> = all().into_iter().map(|c| c.1).collect();
        let mut seen = 0;
        for line in include_str!("ui.rs").lines().filter(|l| l.trim_start().starts_with("mi(ui, &mut run, \"")) {
            let id = line.trim_end().trim_end_matches(");").trim_end_matches('"').rsplit('"').next().unwrap_or("");
            assert!(ids.iter().any(|i| i == id), "{id} is under File but not in the menu bar");
            seen += 1;
        }
        assert!(seen > 40, "{seen}");
        // and every button and list entry of the ribbon
        for id in crate::catalog::every().into_iter().map(|e| e.3).filter(|i| !i.is_empty() && *i != "modify") {
            assert!(ids.iter().any(|i| i == id), "{id} is on the ribbon but not in the menu bar");
        }
    }

    /// One picture of the main window with what the menu bar told.
    fn picture(app: &mut App, ctx: &egui::Context, focused: bool) {
        let mut raw = egui::RawInput { focused, ..Default::default() };
        app.sys_take(&mut raw);
        let _ = ctx.run_pass(raw, |ctx| {
            app.keys(ctx);
            app.sys_run(ctx);
        });
        app.sys_end();
    }

    #[test]
    fn the_menu_bar_works_on_the_drawing() {
        let mut app = App::with(Doc::sample(), None);
        let ctx = egui::Context::default();
        let n = app.doc.elems.len();
        app.push_undo();
        app.doc.elems.pop();
        app.sys_pick("edit:undo");
        picture(&mut app, &ctx, true);
        assert_eq!(app.doc.elems.len(), n, "Undo");
        app.sys_pick("edit:redo");
        picture(&mut app, &ctx, true);
        assert_eq!(app.doc.elems.len(), n - 1, "Redo");
        app.sys_pick("edit:all");
        picture(&mut app, &ctx, true);
        assert!(!app.sel.is_empty(), "Select All");
        let chosen = app.sel.len();
        app.sys_pick("edit:copy");
        picture(&mut app, &ctx, true);
        assert!(app.clip.len() >= chosen, "Copy");
        let before = app.doc.elems.len();
        app.sys_pick("edit:paste");
        picture(&mut app, &ctx, true);
        assert!(app.doc.elems.len() > before, "Paste");
        // a command of the program
        let thin = app.thin;
        app.sys_pick("thin_lines");
        picture(&mut app, &ctx, true);
        assert_ne!(app.thin, thin);
    }

    #[test]
    fn the_assistants_own_window_gets_its_typing() {
        let mut app = App::with(Doc::sample(), None);
        let ctx = egui::Context::default();
        app.kit.chat.open = true;
        app.kit.chat.own = true;
        let n = app.doc.elems.len();
        app.push_undo();
        app.doc.elems.pop();
        // the main window does not have the keyboard: Undo is left for the other window
        app.sys_pick("edit:undo");
        let mut raw = egui::RawInput { focused: false, ..Default::default() };
        app.sys_take(&mut raw);
        assert!(raw.events.is_empty() && app.kit.sys.wait.len() == 1);
        assert_eq!(app.doc.elems.len(), n - 1);
        // ... and when that one does not take it either, it is not lost
        app.sys_end();
        picture(&mut app, &ctx, false);
        assert_eq!(app.doc.elems.len(), n);
        assert!(app.kit.sys.wait.is_empty());
    }

    #[test]
    fn what_was_chosen_behind_a_system_dialog_is_dropped() {
        let mut app = App::with(Doc::sample(), None);
        let ctx = egui::Context::default();
        let thin = app.thin;
        // chosen before the last picture was finished: the program was held up by a dialog
        let early = Instant::now();
        picture(&mut app, &ctx, true);
        app.sys_got("thin_lines", early);
        app.sys_got("edit:paste", early);
        picture(&mut app, &ctx, true);
        assert_eq!(app.thin, thin);
        assert!(app.kit.sys.wait.is_empty());
        // chosen afterwards: done
        app.sys_got("thin_lines", Instant::now());
        picture(&mut app, &ctx, true);
        assert_ne!(app.thin, thin);
    }

    /// The text a frame put on the clipboard.
    fn copied(out: &egui::FullOutput) -> String {
        out.platform_output.commands.iter().find_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None }).unwrap_or_default()
    }

    #[test]
    fn the_edit_menu_works_in_a_text_box() {
        let ctx = egui::Context::default();
        let mut words = "hello".to_string();
        let mut frame = |events: Vec<egui::Event>, words: &mut String| {
            ctx.run_ui(egui::RawInput { focused: true, events, ..Default::default() }, |root| {
                egui::CentralPanel::default().show(root, |ui| ui.add(egui::TextEdit::singleline(words).id(egui::Id::new("box"))).request_focus());
            })
        };
        frame(vec![], &mut words);
        frame(vec![], &mut words);
        let e = |id: &str, clip: &str| edit_event(id, || clip.to_string()).unwrap();
        let out = frame(vec![e("edit:all", ""), e("edit:copy", "")], &mut words);
        assert_eq!(copied(&out), "hello");
        frame(vec![e("edit:paste", "world")], &mut words);
        assert_eq!(words, "world", "Paste takes the place of what was selected");
        assert_eq!(e("edit:paste", "two\r\nlines"), egui::Event::Paste("two\nlines".into()));
        let out = frame(vec![e("edit:all", ""), e("edit:cut", "")], &mut words);
        assert_eq!((words.as_str(), copied(&out).as_str()), ("", "world"));
        // what is not typing is no key
        assert!(edit_event("save", String::new).is_none());
    }
}
