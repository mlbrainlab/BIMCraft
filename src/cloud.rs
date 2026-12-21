//! Shared and cloud-drive folders in place of the original's online service. A cloud drive
//! (OneDrive, Google Drive, Dropbox, iCloud Drive, Box, Nextcloud) keeps a folder on this
//! computer and carries its files to the other computers by itself; a network drive is a
//! folder everyone reaches. BIMCraft only reads and writes files in such a folder: it signs
//! in nowhere and sends nothing itself.

use crate::app::*;
use crate::model::*;
use crate::render::Hide;
use crate::ui::grey_text;
use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

/// The folder inside a place that BIMCraft keeps its projects in.
pub const HOME: &str = "BIMCraft";
const PUBLISHED: &str = "Published";
const AWAY: &str = "Put Away";
/// The table of a project that holds what Publish writes.
pub const SETTINGS: &str = "Publish Settings";

/// A folder projects can be kept in.
#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    pub name: String,
    pub path: PathBuf,
    /// the person added it (the others were found)
    pub added: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Os {
    Windows,
    Mac,
    Linux,
}
/// Where to look for the folders of cloud drives.
pub struct Where<'a> {
    pub os: Os,
    pub home: Option<PathBuf>,
    /// a folder the system names (an environment variable)
    pub var: &'a dyn Fn(&str) -> Option<PathBuf>,
    /// the drives with letters (Windows)
    pub drives: Vec<PathBuf>,
}
fn named(n: &str) -> Option<PathBuf> {
    std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from)
}
impl Where<'static> {
    pub fn here() -> Where<'static> {
        let os = if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Mac
        } else {
            Os::Linux
        };
        let drives = if os == Os::Windows { ('D'..='Z').map(|c| PathBuf::from(format!("{c}:\\"))).collect() } else { vec![] };
        Where { os, home: named(if os == Os::Windows { "USERPROFILE" } else { "HOME" }), var: &named, drives }
    }
}
fn same(a: &Path, b: &Path) -> bool {
    let plain = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).replace('\\', "/").to_lowercase();
    plain(a) == plain(b)
}
/// The folders of the cloud drives set up on this computer.
pub fn found(w: &Where) -> Vec<Place> {
    let mut out: Vec<Place> = vec![];
    let mut add = |name: &str, p: PathBuf| {
        if p.is_dir() && !out.iter().any(|o| same(&o.path, &p)) {
            out.push(Place { name: name.to_string(), path: p, added: false });
        }
    };
    let home = |rest: &str| w.home.as_ref().map(|h| h.join(rest));
    // Dropbox writes down where its folders are
    let mut boxes = vec![];
    match w.os {
        Os::Windows => boxes.extend(["APPDATA", "LOCALAPPDATA"].iter().filter_map(|v| (w.var)(v)).map(|p| p.join("Dropbox").join("info.json"))),
        _ => boxes.extend(home(".dropbox").map(|p| p.join("info.json"))),
    }
    match w.os {
        Os::Windows => {
            for (v, n) in [("OneDriveConsumer", "OneDrive"), ("OneDriveCommercial", "OneDrive (work or school)"), ("OneDrive", "OneDrive")] {
                if let Some(p) = (w.var)(v) {
                    add(n, p);
                }
            }
            for d in &w.drives {
                // Google Drive shows itself as a drive of its own
                let letter = d.to_string_lossy().chars().next().unwrap_or('?');
                add(&format!("Google Drive ({letter}:)"), d.join("My Drive"));
            }
        }
        Os::Mac => {
            let mut l: Vec<PathBuf> = home("Library/CloudStorage").and_then(|p| std::fs::read_dir(p).ok()).map(|d| d.flatten().map(|f| f.path()).collect()).unwrap_or_default();
            l.sort();
            for p in l {
                let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let (kind, rest) = n.split_once('-').unwrap_or((&n, ""));
                match kind {
                    "GoogleDrive" => add("Google Drive", if p.join("My Drive").is_dir() { p.join("My Drive") } else { p }),
                    "OneDrive" if rest.is_empty() || rest == "Personal" => add("OneDrive", p),
                    "OneDrive" => add("OneDrive (work or school)", p),
                    _ => add(kind, p),
                }
            }
            if let Some(p) = home("Library/Mobile Documents/com~apple~CloudDocs") {
                add("iCloud Drive", p);
            }
        }
        Os::Linux => {}
    }
    for f in boxes {
        let v: serde_json::Value = std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        for (k, n) in [("personal", "Dropbox"), ("business", "Dropbox (business)")] {
            if let Some(p) = v[k]["path"].as_str() {
                add(n, PathBuf::from(p));
            }
        }
    }
    for (rest, n) in [("OneDrive", "OneDrive"), ("Google Drive", "Google Drive"), ("My Drive", "Google Drive"), ("iCloudDrive", "iCloud Drive"), ("Dropbox", "Dropbox"), ("Box", "Box"), ("Nextcloud", "Nextcloud")] {
        if let Some(p) = home(rest) {
            add(n, p);
        }
    }
    out
}

// ---------- the projects in a place ----------

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Model {
    pub path: PathBuf,
    pub name: String,
    /// when it was last written (world time)
    pub changed: String,
    pub size: u64,
    /// shared with a team: how many people, the revision, and who synchronized last
    pub team: Option<(usize, usize, String)>,
    /// copies of it the drive program made because two computers wrote at once
    pub copies: Vec<PathBuf>,
}
pub fn home_of(place: &Path) -> PathBuf {
    place.join(HOME)
}
fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}
fn is_project(p: &Path) -> bool {
    p.is_file() && p.extension().map(|e| e.eq_ignore_ascii_case("bimcraft")).unwrap_or(false)
}
/// What drive programs add to the name of a file two computers wrote at the same time:
/// "conflicted copy" (Dropbox, Nextcloud), the computer's name (OneDrive), a number in
/// brackets (Google Drive).
fn odd_ending(rest: &str) -> bool {
    let r = rest.trim();
    let numbered = r.len() > 2 && r.starts_with('(') && r.ends_with(')') && r[1..r.len() - 1].chars().all(|c| c.is_ascii_digit());
    let computer = r.len() > 1 && r.starts_with('-') && r[1..].chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-') && r.chars().any(|c| c.is_ascii_uppercase());
    r.to_lowercase().contains("conflict") || numbered || computer
}
/// Copies of a project (and of its team's list) made by the drive program, not by BIMCraft.
pub fn conflict_copies(project: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut look = |dir: Option<&Path>, of: &Path| {
        let (s, ext) = (stem(of), of.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default());
        for f in dir.and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|f| f.path()) {
            let odd = f.is_file() && f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() == ext && stem(&f).strip_prefix(&s).map(|r| !r.is_empty() && odd_ending(r)).unwrap_or(false);
            if odd {
                out.push(f);
            }
        }
    };
    look(project.parent(), project);
    let team = crate::team::folder(project).join("team.json");
    look(team.parent(), &team);
    out.sort();
    out
}
/// The projects kept in a place, by name. One folder down is looked into as well.
pub fn models(place: &Path) -> Vec<Model> {
    let top = home_of(place);
    let inside = |d: &Path| -> Vec<PathBuf> { std::fs::read_dir(d).map(|l| l.flatten().map(|f| f.path()).collect()).unwrap_or_default() };
    let own = |p: &Path| {
        let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        n == PUBLISHED || n == AWAY || n.ends_with(" team") || n.ends_with(" safety copies") || n.starts_with('.')
    };
    let mut files = vec![];
    for p in inside(&top) {
        if p.is_dir() && !own(&p) {
            files.extend(inside(&p).into_iter().filter(|f| is_project(f)));
        } else if is_project(&p) {
            files.push(p);
        }
    }
    // (a copy made by the drive program is told with the project it is a copy of)
    let odd: Vec<PathBuf> = files.iter().flat_map(|f| conflict_copies(f)).collect();
    let mut out: Vec<Model> = files
        .iter()
        .filter(|f| !odd.contains(f))
        .map(|f| {
            let m = std::fs::metadata(f).ok();
            let secs = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
            let team = crate::team::team_of(f).ok().map(|t| (t.people.len(), t.rev, t.history.last().map(|h| h.user.clone()).unwrap_or_default()));
            let name = match f.parent().filter(|d| !same(d, &top)).and_then(|d| d.file_name()) {
                Some(d) => format!("{} / {}", d.to_string_lossy(), stem(f)),
                None => stem(f),
            };
            Model { path: f.clone(), name, changed: crate::files_out::time_text(secs)[..16].replace('T', " "), size: m.map(|m| m.len()).unwrap_or(0), team, copies: conflict_copies(f) }
        })
        .collect();
    out.sort_by(|a, b| natural_cmp(&a.name.to_lowercase(), &b.name.to_lowercase()));
    out
}
pub fn size_text(n: u64) -> String {
    match n {
        0..=999 => format!("{n} B"),
        1000..=999_999 => format!("{:.0} kB", n as f64 / 1e3),
        _ => format!("{:.1} MB", n as f64 / 1e6),
    }
}
fn clean(s: &str) -> String {
    let t: String = s.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '-' } else { c }).collect();
    let t = t.trim_matches([' ', '.']);
    if t.is_empty() { "Project".into() } else { t.to_string() }
}
/// A name in this folder nothing has yet.
fn free(dir: &Path, name: &str, ext: &str) -> PathBuf {
    let at = |n: String| if ext.is_empty() { dir.join(n) } else { dir.join(format!("{n}.{ext}")) };
    let mut p = at(name.to_string());
    let mut k = 2;
    while p.exists() {
        p = at(format!("{name} {k}"));
        k += 1;
    }
    p
}
/// Writes beside the file first, so that the drive program never carries half a file away.
fn put(path: &Path, bytes: &[u8]) -> Result<(), String> {
    crate::files_out::write_beside(path, bytes.as_ref()).and_then(|t| std::fs::rename(&t, path)).map_err(|e| format!("Could not write {}: {}", path.display(), e))
}
fn on_its_own(doc: &Doc) -> Doc {
    let mut d = doc.clone();
    (d.kit.central, d.kit.rev, d.kit.slot) = (String::new(), 0, 0);
    d
}
fn only_the_person() -> Result<(), String> {
    if crate::buttons::quiet() { Err("Only the person can work with shared and cloud folders.".into()) } else { Ok(()) }
}
/// Keeps a copy of a project in a place, as a project of its own.
pub fn save_copy(doc: &Doc, place: &Path, name: &str) -> Result<PathBuf, String> {
    only_the_person()?;
    let dir = home_of(place);
    std::fs::create_dir_all(&dir).map_err(|e| format!("The folder cannot be written to: {e}"))?;
    let p = free(&dir, &clean(name), "bimcraft");
    put(&p, serde_json::to_string_pretty(&on_its_own(doc)).map_err(|e| e.to_string())?.as_bytes())?;
    Ok(p)
}
fn shared(project: &Path) -> bool {
    crate::team::folder(project).join("team.json").exists()
}
pub fn rename(project: &Path, name: &str) -> Result<PathBuf, String> {
    only_the_person()?;
    if shared(project) {
        return Err("A shared project keeps its name: everyone's copy looks for it under this one. Make a copy under the new name instead.".into());
    }
    let to = project.with_file_name(format!("{}.bimcraft", clean(name)));
    if to.exists() {
        return Err(format!("There is a project called {} already.", clean(name)));
    }
    std::fs::rename(project, &to).map_err(|e| format!("Could not rename it: {e}"))?;
    Ok(to)
}
/// A copy under another name, as a project of its own (not shared).
pub fn copy(project: &Path, name: &str) -> Result<PathBuf, String> {
    only_the_person()?;
    let d = crate::links::read_project(project)?;
    let p = free(project.parent().unwrap_or(Path::new(".")), &clean(name), "bimcraft");
    put(&p, serde_json::to_string_pretty(&on_its_own(&d)).map_err(|e| e.to_string())?.as_bytes())?;
    Ok(p)
}
/// Moves a project (with its team's folder) into the folder "Put Away" of its place. Nothing
/// is deleted: moving it back brings it back.
pub fn put_away(place: &Path, project: &Path, when: &str) -> Result<PathBuf, String> {
    only_the_person()?;
    let dir = home_of(place).join(AWAY);
    std::fs::create_dir_all(&dir).map_err(|e| format!("The folder cannot be written to: {e}"))?;
    let name = format!("{} ({})", stem(project), when.replace(':', "."));
    let to = free(&dir, &name, "bimcraft");
    std::fs::rename(project, &to).map_err(|e| format!("Could not move it: {e}"))?;
    let team = crate::team::folder(project);
    if team.is_dir() {
        let _ = std::fs::rename(&team, crate::team::folder(&to));
    }
    Ok(to)
}

// ---------- publishing ----------

/// What Publish writes; kept with the project.
#[derive(Clone, PartialEq, Debug)]
pub struct PublishSet {
    pub pdf: bool,
    pub page: bool,
    pub ifc: bool,
    pub project: bool,
    /// the sheets and views of the PDF; none: every sheet
    pub views: Vec<Id>,
}
const ROWS: [&str; 5] = ["Sheets and views as one PDF", "The 3D model as a web page", "The building as an IFC file", "The project itself", "Chosen sheets and views"];
impl PublishSet {
    pub fn of(doc: &Doc) -> PublishSet {
        let yes = |row: usize, usual: bool| match doc.setting(SETTINGS, ROWS[row], 1).as_str() {
            "" => usual,
            t => t.eq_ignore_ascii_case("yes"),
        };
        PublishSet { pdf: yes(0, true), page: yes(1, true), ifc: yes(2, false), project: yes(3, false), views: doc.setting(SETTINGS, ROWS[4], 1).split(',').filter_map(|t| t.trim().parse().ok()).filter(|i| doc.views.iter().any(|v| v.id == *i)).collect() }
    }
    pub fn keep(&self, doc: &mut Doc) {
        let yes = |b: bool| if b { "Yes" } else { "No" }.to_string();
        let ids = self.views.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        let cells = [yes(self.pdf), yes(self.page), yes(self.ifc), yes(self.project), ids];
        doc.kit.tables.insert(SETTINGS.into(), ROWS.iter().zip(cells).map(|(r, c)| vec![r.to_string(), c]).collect());
    }
    /// The drawings of the PDF, sheets first and by number.
    pub fn drawings(&self, doc: &Doc) -> Vec<View> {
        let mut l: Vec<View> = doc.views.iter().filter(|v| if self.views.is_empty() { v.kind == ViewKind::Sheet } else { self.views.contains(&v.id) }).cloned().collect();
        l.sort_by(|a, b| (a.kind != ViewKind::Sheet).cmp(&(b.kind != ViewKind::Sheet)).then(natural_cmp(&a.sheet_no, &b.sheet_no)).then(natural_cmp(&a.name, &b.name)));
        l
    }
}
fn html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// Writes what the settings say into a new folder of the place, with a page that lists it.
/// Gives the folder and the names of the files.
pub fn publish(doc: &Doc, hides: &HashMap<Id, Hide>, set: &PublishSet, place: &Path, who: &str, when: &str) -> Result<(PathBuf, Vec<String>), String> {
    only_the_person()?;
    let name = clean(&doc.info.name);
    let mut files: Vec<(String, Vec<u8>, String)> = vec![];
    let drawings = set.drawings(doc);
    if set.pdf && !drawings.is_empty() {
        files.push((format!("{name} drawings.pdf"), crate::files_out::pdf(doc, &drawings, hides), format!("{} drawing(s), a page each", drawings.len())));
    }
    if set.page {
        files.push((format!("{name} 3D.html"), crate::team::viewer_page(doc, &doc.info.name).into_bytes(), "The model in 3D: opens in a browser, turns, cuts at a height".into()));
    }
    if set.ifc {
        files.push((format!("{name}.ifc"), crate::files_out::ifc(doc).into_bytes(), "The building for other BIM programs".into()));
    }
    if set.project {
        files.push((format!("{name}.bimcraft"), serde_json::to_string_pretty(&on_its_own(doc)).map_err(|e| e.to_string())?.into_bytes(), "The project, to open in BIMCraft".into()));
    }
    if files.is_empty() {
        return Err(if set.pdf { "There is nothing to publish: the project has no sheets yet. Add a sheet, or choose views in Publish Settings.".into() } else { "Nothing is chosen in Publish Settings.".into() });
    }
    let top = home_of(place).join(PUBLISHED).join(&name);
    std::fs::create_dir_all(&top).map_err(|e| format!("The folder cannot be written to: {e}"))?;
    let dir = free(&top, &when[..when.len().min(16)].replace('T', " ").replace(':', "."), "");
    std::fs::create_dir_all(&dir).map_err(|e| format!("The folder cannot be written to: {e}"))?;
    let mut list = String::new();
    for (n, bytes, about) in &files {
        put(&dir.join(n), bytes)?;
        list += &format!("<li><a href=\"{}\">{}</a> <span>{}, {}</span></li>\n", html(n), html(n), html(about), size_text(bytes.len() as u64));
    }
    let page = format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>{0}</title><style>body{{font:16px/1.5 system-ui,sans-serif;margin:48px auto;max-width:720px;padding:0 20px;color:#1c2126}}h1{{font-size:24px;margin:0}}p{{color:#5b6570}}li{{margin:10px 0}}span{{color:#5b6570;display:block;font-size:14px}}</style></head>\n<body><h1>{0}</h1><p>Published {1} (world time){2} with BIMCraft.</p>\n<ul>\n{3}</ul></body></html>\n",
        html(&doc.info.name),
        html(&when[..when.len().min(16)].replace('T', " ")),
        if who.trim().is_empty() { String::new() } else { format!(" by {}", html(who.trim())) },
        list
    );
    put(&dir.join("index.html"), page.as_bytes())?;
    let mut names: Vec<String> = files.into_iter().map(|f| f.0).collect();
    names.push("index.html".into());
    Ok((dir, names))
}

// ---------- the windows ----------

#[derive(Default)]
pub struct CloudState {
    /// the cloud folders found on this computer (looked for beside the window's work)
    pub found: Option<Vec<Place>>,
    looking: Option<Receiver<Vec<Place>>>,
    pub list: Vec<Model>,
    /// the place the list was read from
    pub listed: Option<PathBuf>,
    pub name: String,
    /// a project of the list being renamed (1), copied (2) or put away (3), and the name typed
    pub act: Option<(PathBuf, u8, String)>,
    pub said: String,
    /// what was published last: the folder and its files
    pub done: Option<(PathBuf, Vec<String>)>,
}
impl App {
    pub fn cloud_cmd(&mut self, id: &str) -> bool {
        self.dlg = Dlg::Kit(match id {
            "cloud_models" => "Cloud Models",
            "cloud_share" => "Collaborate in Cloud",
            "publish" => "Publish",
            "publish_settings" => SETTINGS,
            _ => return false,
        });
        let s = &mut self.kit.cloud;
        (s.listed, s.act, s.done) = (None, None, None);
        s.said.clear();
        if s.name.is_empty() {
            s.name = self.doc.info.name.clone();
        }
        true
    }
    /// Every place: those found, then those the person added.
    pub fn places(&mut self, ctx: &egui::Context) -> Vec<Place> {
        let s = &mut self.kit.cloud;
        if s.found.is_none() && s.looking.is_none() {
            if self.shot.is_some() {
                // (pictures show no folders of the computer they are made on: BIMCRAFT_PLACE names one to show)
                let p = named("BIMCRAFT_PLACE");
                self.kit.opts.places.clear();
                self.kit.opts.place = p.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                s.found = Some(p.into_iter().map(|path| Place { name: "OneDrive".into(), path, added: false }).collect());
            } else {
                let (to, get) = channel();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let _ = to.send(found(&Where::here()));
                    ctx.request_repaint();
                });
                s.looking = Some(get);
            }
        }
        if let Some(l) = s.looking.as_ref().and_then(|g| g.try_recv().ok()) {
            (s.found, s.looking) = (Some(l), None);
        }
        let mut out = s.found.clone().unwrap_or_default();
        for p in &self.kit.opts.places {
            let path = PathBuf::from(p);
            if !out.iter().any(|o| same(&o.path, &path)) {
                out.push(Place { name: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.clone()), path, added: true });
            }
        }
        out
    }
    /// The list of places to choose one from; gives the chosen one.
    fn place_rows(&mut self, ui: &mut egui::Ui) -> Option<Place> {
        let places = self.places(ui.ctx());
        if self.kit.cloud.looking.is_some() {
            ui.label(egui::RichText::new("Looking for the folders of cloud drives ...").color(grey_text()));
        } else if places.is_empty() {
            ui.label("No folder of a cloud drive was found on this computer. Add the folder you share with the others: a folder of OneDrive, Google Drive, Dropbox or iCloud Drive, or a network drive.");
        }
        let mut forget = None;
        for p in &places {
            ui.horizontal(|ui| {
                let on = same(Path::new(&self.kit.opts.place), &p.path);
                if ui.radio(on, &p.name).clicked() && !on {
                    self.kit.opts.place = p.path.display().to_string();
                    self.kit.cloud.listed = None;
                    if self.shot.is_none() {
                        self.kit.opts.save();
                    }
                }
                ui.label(egui::RichText::new(p.path.display().to_string()).color(grey_text()).size(12.0));
                if p.added && ui.small_button("Forget").on_hover_text("Takes the folder off this list. The folder and its files stay.").clicked() {
                    forget = Some(p.path.clone());
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.button("Add a Folder...").clicked() && self.shot.is_none() {
                if let Some(d) = crate::buttons::FileDialog::new().set_title("A folder you share with the others").pick_folder() {
                    let t = d.display().to_string();
                    if !self.kit.opts.places.contains(&t) {
                        self.kit.opts.places.push(t.clone());
                    }
                    self.kit.opts.place = t;
                    self.kit.cloud.listed = None;
                    self.kit.opts.save();
                }
            }
            if ui.button("Look Again").on_hover_text("Looks for the folders of cloud drives once more").clicked() {
                (self.kit.cloud.found, self.kit.cloud.listed) = (None, None);
            }
        });
        if let Some(f) = forget {
            self.kit.opts.places.retain(|p| !same(Path::new(p), &f));
            if self.shot.is_none() {
                self.kit.opts.save();
            }
        }
        places.into_iter().find(|p| same(Path::new(&self.kit.opts.place), &p.path))
    }
    pub fn cloud_dialog(&mut self, ui: &mut egui::Ui, which: &'static str, close: &mut bool) -> bool {
        match which {
            "Cloud Models" => self.models_window(ui, close),
            "Collaborate in Cloud" => self.cloud_share_window(ui, close),
            "Publish" => self.publish_window(ui),
            SETTINGS => self.publish_settings_window(ui),
            _ => return false,
        }
        true
    }
    fn models_window(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        ui.set_min_width(620.0);
        ui.set_max_width(760.0);
        ui.label("Projects kept in the folder of a cloud drive or in a shared folder. BIMCraft reads and writes the folder; the drive's own program carries the files to the other computers. BIMCraft signs in nowhere.");
        ui.add_space(4.0);
        ui.strong("Where");
        let place = self.place_rows(ui);
        ui.separator();
        let Some(place) = place else {
            ui.label(egui::RichText::new("Choose a folder above.").color(grey_text()));
            return;
        };
        if self.kit.cloud.listed.as_deref() != Some(place.path.as_path()) {
            (self.kit.cloud.list, self.kit.cloud.listed, self.kit.cloud.act) = (models(&place.path), Some(place.path.clone()), None);
        }
        ui.horizontal(|ui| {
            ui.strong(format!("Projects in {}", home_of(&place.path).display()));
            if ui.small_button("Read Again").clicked() {
                self.kit.cloud.listed = None;
            }
        });
        let list = self.kit.cloud.list.clone();
        if list.is_empty() {
            ui.label(egui::RichText::new("None yet. Save a copy of the open project here, or share it here, with the buttons below.").color(grey_text()));
        }
        let (mut open, mut act) = (None, None);
        egui::ScrollArea::vertical().id_salt("cloud models").max_height(260.0).show(ui, |ui| {
            egui::Grid::new("cloud model rows").striped(true).num_columns(5).spacing([14.0, 6.0]).show(ui, |ui| {
                for h in ["Name", "Changed (world time)", "Size", "Shared", ""] {
                    ui.label(egui::RichText::new(h).color(grey_text()));
                }
                ui.end_row();
                for m in &list {
                    ui.label(&m.name);
                    ui.label(&m.changed);
                    ui.label(size_text(m.size));
                    match &m.team {
                        Some((people, rev, who)) => ui.label(format!("{people} person(s), revision {rev}{}", if who.is_empty() { String::new() } else { format!(", last: {who}") })),
                        None => ui.label(egui::RichText::new("no").color(grey_text())),
                    };
                    ui.horizontal(|ui| {
                        let join = m.team.is_some();
                        if ui.button(if join { "Join" } else { "Open" }).on_hover_text(if join { "Makes a copy of your own to work in; Synchronize brings the changes together" } else { "Opens the file itself: one person at a time" }).clicked() {
                            open = Some((m.path.clone(), join));
                        }
                        ui.menu_button("More", |ui| {
                            for (n, k) in [("Rename...", 1u8), ("Copy...", 2), ("Put Away...", 3)] {
                                if ui.button(n).clicked() {
                                    act = Some((m.path.clone(), k, if k == 2 { format!("{} copy", stem(&m.path)) } else { stem(&m.path) }));
                                    ui.close();
                                }
                            }
                        });
                    });
                    ui.end_row();
                    if !m.copies.is_empty() {
                        ui.colored_label(crate::ui::pick(0xB43C28, 0xF58A78), format!("    {} made by the drive program", if m.copies.len() == 1 { "1 more copy".to_string() } else { format!("{} more copies", m.copies.len()) })).on_hover_text(format!("Two computers wrote at the same moment, and the drive program kept both:\n{}\nOpen them to see which holds what you need; Restore Backup on the Collaborate tab has the earlier states.", m.copies.iter().map(|c| c.display().to_string()).collect::<Vec<_>>().join("\n")));
                        ui.end_row();
                    }
                }
            });
        });
        if act.is_some() {
            self.kit.cloud.act = act;
        }
        if let Some((p, k, mut text)) = self.kit.cloud.act.clone() {
            let (mut go, mut stop) = (false, false);
            ui.horizontal(|ui| {
                match k {
                    3 => {
                        ui.label(format!("Move \"{}\" into the folder \"{AWAY}\"? Nothing is deleted{}.", stem(&p), if shared(&p) { ", but the others of its team can no longer synchronize" } else { "" }));
                    }
                    _ => {
                        ui.label(if k == 1 { "New name:" } else { "Name of the copy:" });
                        ui.add(egui::TextEdit::singleline(&mut text).desired_width(220.0));
                    }
                }
                go = ui.button(["", "Rename", "Copy", "Put Away"][k as usize]).clicked();
                stop = ui.button("Cancel").clicked();
            });
            self.kit.cloud.act = Some((p.clone(), k, text.clone()));
            if go {
                let r = match k {
                    1 => rename(&p, &text).map(|_| "Renamed.".to_string()),
                    2 => copy(&p, &text).map(|_| "Copied.".to_string()),
                    _ => put_away(&place.path, &p, &crate::files_out::now_text()).map(|to| format!("Moved to {}", to.display())),
                };
                self.kit.cloud.said = r.unwrap_or_else(|e| e);
            }
            if go || stop {
                (self.kit.cloud.act, self.kit.cloud.listed) = (None, None);
            }
        }
        if let Some((p, join)) = open {
            if self.dirty {
                self.kit.cloud.said = "Save the open project first: this opens another one in its place.".into();
            } else if join && self.kit.opts.user.trim().is_empty() {
                self.kit.cloud.said = "Give your name first (Collaborate in Cloud): the team sees who changed what.".into();
            } else {
                if join {
                    self.join_team(&p);
                } else {
                    self.open_path(p);
                }
                *close = true;
            }
        }
        ui.separator();
        ui.strong("The open project");
        ui.horizontal(|ui| {
            ui.label("Name:");
            ui.add(egui::TextEdit::singleline(&mut self.kit.cloud.name).desired_width(220.0));
            if ui.button("Save a Copy Here").on_hover_text("Keeps a copy in this folder as a project of its own").clicked() && self.shot.is_none() {
                let name = self.kit.cloud.name.clone();
                self.kit.cloud.said = match save_copy(&self.doc, &place.path, &name) {
                    Ok(p) => format!("Saved {}", p.display()),
                    Err(e) => e,
                };
                self.kit.cloud.listed = None;
            }
            if ui.button("Share It Here...").on_hover_text("Several people work on it, each in a copy of their own").clicked() {
                self.dlg = Dlg::Kit("Collaborate in Cloud");
            }
        });
        if !self.kit.cloud.said.is_empty() {
            ui.label(&self.kit.cloud.said);
        }
    }
    fn cloud_share_window(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        ui.set_min_width(560.0);
        ui.set_max_width(680.0);
        ui.label("Several people work on one project through the folder of a cloud drive or a shared folder. Each works in a copy of their own; Synchronize brings the changes together.");
        ui.horizontal(|ui| {
            ui.label("Your name:");
            if ui.text_edit_singleline(&mut self.kit.opts.user).lost_focus() && self.shot.is_none() {
                self.kit.opts.save();
            }
        });
        if !self.doc.kit.central.is_empty() {
            ui.separator();
            ui.label(format!("This project is shared already. Central project: {}", self.doc.kit.central));
            let odd = if self.known_place(&self.doc.kit.central) { conflict_copies(Path::new(&self.doc.kit.central)) } else { vec![] };
            if !odd.is_empty() {
                ui.colored_label(crate::ui::pick(0xB43C28, 0xF58A78), format!("The drive program made {} more copy or copies because two computers wrote at the same moment. Restore Backup has the earlier states.", odd.len()));
            }
            if ui.button("Synchronize...").clicked() {
                self.dlg = Dlg::Kit("Synchronize with Central");
            }
            return;
        }
        ui.add_space(4.0);
        ui.strong("Where");
        let place = self.place_rows(ui);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Name of the shared project:");
            ui.add(egui::TextEdit::singleline(&mut self.kit.cloud.name).desired_width(220.0));
        });
        let ready = place.is_some() && !self.kit.opts.user.trim().is_empty() && !self.kit.cloud.name.trim().is_empty();
        if ui.add_enabled(ready, egui::Button::new("Share This Project There")).clicked() && self.shot.is_none() {
            let (place, user) = (place.unwrap(), self.kit.opts.user.clone());
            let dir = home_of(&place.path);
            let p = free(&dir, &clean(&self.kit.cloud.name), "bimcraft");
            self.push_undo();
            let r = std::fs::create_dir_all(&dir).map_err(|e| format!("The folder cannot be written to: {e}")).and_then(|_| self.doc.share(&p, &user));
            match r {
                Ok(_) => {
                    self.learn_place(&self.doc.kit.central.clone());
                    self.status = format!("Shared as {}. This is now your copy: save it on this computer, and use Synchronize to share changes.", p.display());
                    if self.path.as_deref() == Some(p.as_path()) {
                        self.path = None;
                    }
                    *close = true;
                }
                Err(e) => {
                    self.undo.pop();
                    (self.doc.kit.central, self.doc.kit.rev) = (String::new(), 0);
                    self.kit.cloud.said = e;
                }
            }
        }
        if !self.kit.cloud.said.is_empty() {
            ui.label(&self.kit.cloud.said);
        }
        ui.add_space(4.0);
        ui.label(egui::RichText::new("The others open Cloud Models, choose the same folder and press Join. Before and after you synchronize, wait until the drive's program shows the folder as up to date. If two people synchronize in the same minute the drive program may keep two copies; BIMCraft tells you when it finds such copies.").color(grey_text()));
    }
    fn publish_window(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(520.0);
        ui.set_max_width(640.0);
        ui.label("Writes drawings and the model into a new folder of a cloud drive or shared folder, with a page that lists them. Whoever can reach the folder can open them; share the folder with your drive's own program.");
        let set = PublishSet::of(&self.doc);
        let n = set.drawings(&self.doc).len();
        ui.add_space(4.0);
        ui.strong("What");
        for (on, text) in [(set.pdf, format!("{n} drawing(s) as one PDF")), (set.page, "The 3D model as a web page".to_string()), (set.ifc, "The building as an IFC file".to_string()), (set.project, "The project itself".to_string())] {
            if on {
                ui.label(format!("  •  {text}"));
            }
        }
        if ui.button("Publish Settings...").clicked() {
            self.dlg = Dlg::Kit(SETTINGS);
        }
        ui.add_space(4.0);
        ui.strong("Where");
        let place = self.place_rows(ui);
        ui.separator();
        if ui.add_enabled(place.is_some(), egui::Button::new("Publish Now")).clicked() && self.shot.is_none() {
            let r = publish(&self.doc, &self.hides, &set, &place.unwrap().path, &self.kit.opts.user, &crate::files_out::now_text());
            match r {
                Ok(d) => (self.kit.cloud.said, self.kit.cloud.done) = (format!("Published {} file(s) to {}", d.1.len(), d.0.display()), Some(d)),
                Err(e) => (self.kit.cloud.said, self.kit.cloud.done) = (e, None),
            }
        }
        if !self.kit.cloud.said.is_empty() {
            ui.label(&self.kit.cloud.said);
        }
        if let Some((dir, names)) = self.kit.cloud.done.clone() {
            for n in &names {
                ui.label(egui::RichText::new(format!("  {n}")).color(grey_text()));
            }
            if ui.button("Open the Page").clicked() && self.shot.is_none() {
                if let Err(e) = crate::extras::open_with_system(&dir.join("index.html")) {
                    self.kit.cloud.said = format!("Could not open it: {e}");
                }
            }
        }
    }
    fn publish_settings_window(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(460.0);
        ui.set_max_width(560.0);
        let was = PublishSet::of(&self.doc);
        let mut set = was.clone();
        ui.label("What Publish writes. These choices are kept with the project.");
        ui.checkbox(&mut set.pdf, "Sheets and views as one PDF");
        ui.checkbox(&mut set.page, "The 3D model as a web page (opens in any browser)");
        ui.checkbox(&mut set.ifc, "The building as an IFC file (for other BIM programs)");
        ui.checkbox(&mut set.project, "The project itself (to open in BIMCraft)");
        ui.add_enabled_ui(set.pdf, |ui| {
            ui.add_space(4.0);
            ui.strong("In the PDF");
            let mut every = set.views.is_empty();
            if ui.checkbox(&mut every, "Every sheet").changed() {
                // (without a sheet: the view in front, so that the list has a first choice)
                let sheets: Vec<Id> = self.doc.views.iter().filter(|v| v.kind == ViewKind::Sheet).map(|v| v.id).collect();
                set.views = if every { vec![] } else if sheets.is_empty() { vec![self.av().id] } else { sheets };
            }
            if !set.views.is_empty() {
                egui::ScrollArea::vertical().id_salt("publish views").max_height(260.0).show(ui, |ui| {
                    let mut l: Vec<&View> = self.doc.views.iter().filter(|v| v.kind != ViewKind::Schedule).collect();
                    l.sort_by(|a, b| (a.kind != ViewKind::Sheet).cmp(&(b.kind != ViewKind::Sheet)).then(natural_cmp(&a.sheet_no, &b.sheet_no)).then(natural_cmp(&a.name, &b.name)));
                    for v in l {
                        let mut on = set.views.contains(&v.id);
                        let name = if v.kind == ViewKind::Sheet { format!("{} - {}", v.sheet_no, v.name) } else { v.name.clone() };
                        if ui.checkbox(&mut on, name).changed() {
                            if on {
                                set.views.push(v.id);
                            } else {
                                set.views.retain(|i| *i != v.id);
                            }
                        }
                    }
                });
            }
        });
        if set != was {
            self.push_undo();
            set.keep(&mut self.doc);
        }
        ui.separator();
        if ui.button("Publish...").clicked() {
            self.dlg = Dlg::Kit("Publish");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("bimcraft cloud {} {}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn cloud_folders_are_found_on_each_system() {
        let top = spot("found");
        let dir = |rest: &str| {
            let p = top.join(rest);
            std::fs::create_dir_all(&p).unwrap();
            p
        };
        // Windows: OneDrive names its folders, Google Drive is a drive, Dropbox writes its own down
        let (one, work, g, drop, home) = (dir("win/OneDrive"), dir("win/OneDrive - Office"), dir("g"), dir("elsewhere/Dropbox"), dir("win"));
        dir("g/My Drive");
        dir("win/iCloudDrive");
        std::fs::write(dir("win/AppData/Dropbox").join("info.json"), serde_json::json!({"personal": {"path": drop}}).to_string()).unwrap();
        let var = |n: &str| match n {
            "OneDrive" | "OneDriveConsumer" => Some(one.clone()),
            "OneDriveCommercial" => Some(work.clone()),
            "APPDATA" => Some(home.join("AppData")),
            _ => None,
        };
        let l = found(&Where { os: Os::Windows, home: Some(home.clone()), var: &var, drives: vec![g.clone(), top.join("none")] });
        let names: Vec<&str> = l.iter().map(|p| p.name.as_str()).collect();
        assert_eq!((names.len(), &names[..2], &names[3..]), (5, &["OneDrive", "OneDrive (work or school)"][..], &["Dropbox", "iCloud Drive"][..]));
        assert!(l[2].name.starts_with("Google Drive (") && l[2].path == g.join("My Drive") && l[3].path == drop && l.iter().all(|p| !p.added));
        // macOS: everything under Library/CloudStorage, and iCloud Drive
        let mac = dir("mac");
        for n in ["Library/CloudStorage/OneDrive-Personal", "Library/CloudStorage/GoogleDrive-someone/My Drive", "Library/CloudStorage/Dropbox", "Library/CloudStorage/Box-Box", "Library/Mobile Documents/com~apple~CloudDocs"] {
            dir(&format!("mac/{n}"));
        }
        let none = |_: &str| None;
        let l = found(&Where { os: Os::Mac, home: Some(mac.clone()), var: &none, drives: vec![] });
        assert_eq!(l.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Box", "Dropbox", "Google Drive", "OneDrive", "iCloud Drive"]);
        assert!(l[2].path.ends_with("My Drive"));
        // Linux: the usual folders at home; a computer without any has none
        let lin = dir("lin");
        dir("lin/Nextcloud");
        dir("lin/Dropbox");
        let l = found(&Where { os: Os::Linux, home: Some(lin), var: &none, drives: vec![] });
        assert_eq!(l.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Dropbox", "Nextcloud"]);
        assert!(found(&Where { os: Os::Linux, home: Some(dir("empty")), var: &none, drives: vec![] }).is_empty());
        let _ = std::fs::remove_dir_all(top);
    }

    #[test]
    fn projects_in_a_place_are_listed_kept_and_put_away() {
        let place = spot("models");
        assert!(models(&place).is_empty());
        let d = Doc::sample();
        let a = save_copy(&d, &place, "House: North?").unwrap();
        assert_eq!(a.file_name().unwrap().to_string_lossy(), "House- North-.bimcraft");
        // the same name again gets a number, nothing is written over
        let b = save_copy(&d, &place, "House: North?").unwrap();
        assert!(b != a && stem(&b).ends_with(" 2"));
        // one folder down counts, the folders BIMCraft keeps for itself do not
        std::fs::create_dir_all(home_of(&place).join("Site")).unwrap();
        std::fs::copy(&a, home_of(&place).join("Site").join("Shed.bimcraft")).unwrap();
        std::fs::create_dir_all(home_of(&place).join(PUBLISHED)).unwrap();
        std::fs::copy(&a, home_of(&place).join(PUBLISHED).join("x.bimcraft")).unwrap();
        let l = models(&place);
        assert_eq!(l.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["House- North-", "House- North- 2", "Site / Shed"]);
        assert!(l.iter().all(|m| m.team.is_none() && m.size > 1000 && m.changed.len() == 16 && m.copies.is_empty()));
        // renamed, copied, put away: nothing is ever deleted
        let c = rename(&b, "Barn").unwrap();
        assert!(!b.exists() && rename(&c, "House- North-").is_err());
        let e = copy(&c, "Barn").unwrap();
        assert_eq!(stem(&e), "Barn 2");
        let gone = put_away(&place, &e, "2026-12-18T10:00:00").unwrap();
        assert!(gone.exists() && !e.exists() && gone.parent().unwrap().ends_with(AWAY));
        assert_eq!(models(&place).iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Barn", "House- North-", "Site / Shed"]);
        assert_eq!(crate::links::read_project(&gone).unwrap().elems.len(), d.elems.len());
        let _ = std::fs::remove_dir_all(place);
    }

    #[test]
    fn two_computers_share_through_a_cloud_folder() {
        let place = spot("team");
        let central = home_of(&place).join("Tower.bimcraft");
        std::fs::create_dir_all(home_of(&place)).unwrap();
        let mut ann = Doc::sample();
        ann.share(&central, "Ann").unwrap();
        let l = models(&place);
        assert_eq!((l.len(), l[0].team.clone()), (1, Some((1, 1, "Ann".to_string()))));
        // a shared project keeps its name
        assert!(rename(&central, "Other").unwrap_err().contains("shared"));
        let mut ben = Doc::join(&central, "Ben").unwrap();
        let level = ben.levels[0].id;
        let mut w = ben.make(Kind::Wall, level, None);
        w.pts = vec![crate::geom::p2(200.0, 0.0), crate::geom::p2(200.0, 12.0)];
        let id = w.id;
        ben.elems.push(w);
        ben.sync_with("Ben", "A wall", true).unwrap();
        ann.sync_with("Ann", "", true).unwrap();
        assert!(ann.get(id).is_some());
        assert_eq!(models(&place)[0].team.clone().unwrap(), (2, 2, "Ben".to_string()));
        // the drive program carried the project but not yet the team's list: nothing is brought
        // together until both are there
        let folder = crate::team::folder(&central);
        let list = std::fs::read_to_string(folder.join("team.json")).unwrap();
        let mut old: crate::team::Team = serde_json::from_str(&list).unwrap();
        old.rev = 1;
        std::fs::write(folder.join("team.json"), serde_json::to_string(&old).unwrap()).unwrap();
        assert!(ann.sync_with("Ann", "", true).unwrap_err().contains("up to date"));
        std::fs::write(folder.join("team.json"), &list).unwrap();
        ann.sync_with("Ann", "", true).unwrap();
        // copies the drive program made when two wrote at once are found, other projects are not
        for n in ["Tower (conflicted copy 2026-12-18).bimcraft", "Tower-DESKTOP-7K2.bimcraft", "Tower (1).bimcraft", "Tower two.bimcraft", "Tower-old.bimcraft"] {
            std::fs::copy(&central, home_of(&place).join(n)).unwrap();
        }
        std::fs::copy(folder.join("team.json"), folder.join("team (conflicted copy).json")).unwrap();
        let odd = conflict_copies(&central);
        assert_eq!(odd.len(), 4, "{odd:?}");
        let l = models(&place);
        assert_eq!(l.iter().map(|m| (m.name.as_str(), m.copies.len())).collect::<Vec<_>>(), [("Tower", 4), ("Tower two", 0), ("Tower-old", 0)]);
        let _ = std::fs::remove_dir_all(place);
    }

    /// Only for looking at: with BIMCRAFT_LOOK naming a folder, makes a place there with a
    /// project of one's own, a shared one, and a copy the drive program made.
    #[test]
    fn look_at_a_place() {
        let Ok(folder) = std::env::var("BIMCRAFT_LOOK") else { return };
        let place = Path::new(&folder).join("look-place");
        if place.exists() {
            return;
        }
        let d = Doc::sample();
        save_copy(&d, &place, "Sample House").unwrap();
        save_copy(&d, &place, "Garden Shed").unwrap();
        let central = home_of(&place).join("Office Tower.bimcraft");
        d.clone().share(&central, "Ann").unwrap();
        let mut ben = Doc::join(&central, "Ben").unwrap();
        ben.info.name = "Office Tower".into();
        ben.sync_with("Ben", "The name", true).unwrap();
        std::fs::copy(&central, home_of(&place).join("Office Tower (conflicted copy).bimcraft")).unwrap();
    }

    #[test]
    fn publishing_writes_what_the_settings_say() {
        let place = spot("publish");
        let mut d = Doc::sample();
        d.info.name = "House <1>".into();
        let mut set = PublishSet::of(&d);
        assert!(set.pdf && set.page && !set.ifc && !set.project && set.views.is_empty());
        let sheets = d.views.iter().filter(|v| v.kind == ViewKind::Sheet).count();
        assert_eq!(set.drawings(&d).len(), sheets);
        let (dir, names) = publish(&d, &HashMap::new(), &set, &place, "Ann", "2026-12-18T10:22:33").unwrap();
        assert!(dir.ends_with("BIMCraft/Published/House -1-/2026-12-18 10.22"), "{}", dir.display());
        assert_eq!(names, ["House -1- drawings.pdf", "House -1- 3D.html", "index.html"]);
        let page = std::fs::read_to_string(dir.join("index.html")).unwrap();
        assert!(page.contains("House &lt;1&gt;") && page.contains("href=\"House -1- 3D.html\"") && page.contains("by Ann") && std::fs::read(dir.join(&names[0])).unwrap().starts_with(b"%PDF"));
        // the choices travel with the project; a second time the same minute gets a folder of its own
        let plan = d.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().id;
        (set.page, set.ifc, set.project, set.views) = (false, true, true, vec![plan, 999_999]);
        set.keep(&mut d);
        let again: Doc = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        let set = PublishSet::of(&again);
        assert!(!set.page && set.ifc && set.project && set.views == vec![plan]);
        let (dir2, names) = publish(&again, &HashMap::new(), &set, &place, "", "2026-12-18T10:22:59").unwrap();
        assert!(dir2 != dir && names == ["House -1- drawings.pdf", "House -1-.ifc", "House -1-.bimcraft", "index.html"]);
        assert!(crate::links::read_project(&dir2.join(&names[2])).unwrap().kit.central.is_empty());
        // nothing chosen: nothing is written
        let none = PublishSet { pdf: false, page: false, ifc: false, project: false, views: vec![] };
        assert!(publish(&d, &HashMap::new(), &none, &place, "", "2026-12-18T10:23:00").is_err());
        let _ = std::fs::remove_dir_all(place);
    }
}
