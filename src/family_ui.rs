//! The window where components are made: their named sizes and types, their shapes, and a
//! picture of the result that turns with the mouse.
use crate::app::{App, Dlg, Tool};
use crate::family::*;
use crate::geom::*;
use crate::model::*;
use crate::ui::*;
use crate::units::*;
use eframe::egui::{self, pos2, vec2, Color32, Rect, RichText, Sense, Stroke};
use std::collections::BTreeMap;

pub struct FamilyState {
    /// the family shown (its number), the page, the shape and the type chosen in it
    pub id: Id,
    pub tab: usize,
    pub form: usize,
    /// the part chosen in its plan symbol
    pub mark: usize,
    pub ty: usize,
    pub yaw: f64,
    pub pitch: f64,
    pub near: f64,
    /// a name being typed: which field, and the words so far
    pub name: Option<(String, String)>,
    pub drag: Option<(usize, usize)>,
    pub said: String,
    pic: Option<(u64, egui::TextureHandle)>,
}
impl Default for FamilyState {
    fn default() -> Self {
        FamilyState { id: 0, tab: 0, form: 0, mark: 0, ty: 0, yaw: 0.6, pitch: 0.45, near: 1.0, name: None, drag: None, said: String::new(), pic: None }
    }
}

fn wrong() -> Color32 {
    pick(0xB3261E, 0xFFB4AB)
}
/// A name that counts once the field is left; gives the new one then.
fn name_field(ui: &mut egui::Ui, kept: &mut Option<(String, String)>, key: &str, now: &str, wide: f32) -> Option<String> {
    let mine = kept.as_ref().is_some_and(|k| k.0 == key);
    let mut text = if mine { kept.as_ref().map(|k| k.1.clone()).unwrap_or_default() } else { now.to_string() };
    let r = ui.add_sized(vec2(wide, 22.0), egui::TextEdit::singleline(&mut text).id_salt(("fam_name", key)).vertical_align(egui::Align::Center));
    if r.changed() {
        *kept = Some((key.to_string(), text.clone()));
    }
    if r.lost_focus() {
        *kept = None;
        let t = text.trim();
        return (!t.is_empty() && t != now).then(|| t.to_string());
    }
    None
}
/// What a sum comes to, short.
fn short(x: f64) -> String {
    let t = format!("{:.3}", x);
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" { "0".into() } else { t.to_string() }
}
/// A field for a sum of named sizes; what it comes to (or that it can't be read) shows in it.
fn sum_field(ui: &mut egui::Ui, text: &mut String, f: &Family, n: &Names, wide: f32, hint: &str) {
    let r = f.sum(text, n);
    let mut edit = egui::TextEdit::singleline(text).hint_text(hint.to_string()).vertical_align(egui::Align::Center);
    if r.is_err() {
        edit = edit.text_color(wrong());
    }
    let w = ui.add_sized(vec2(wide, 22.0), edit);
    match r {
        Ok(x) => w.on_hover_text(format!("= {}", short(x))),
        Err(e) => w.on_hover_text(e),
    };
}
fn sum_row(ui: &mut egui::Ui, label: &str, text: &mut String, f: &Family, n: &Names, hint: &str) {
    ui.label(label);
    ui.horizontal(|ui| {
        sum_field(ui, text, f, n, 190.0, hint);
        if let Ok(x) = f.sum(text, n) {
            if text.trim().parse::<f64>().is_err() && !text.trim().is_empty() {
                ui.label(RichText::new(format!("= {}", short(x))).color(grey_text()));
            }
        }
    });
    ui.end_row();
}
fn three(ui: &mut egui::Ui, label: &str, t: &mut [String; 3], f: &Family, n: &Names) {
    ui.label(label);
    ui.horizontal(|ui| {
        for (k, hint) in ["right", "back", "up"].into_iter().enumerate() {
            sum_field(ui, &mut t[k], f, n, 92.0, hint);
        }
    });
    ui.end_row();
}

const BODIES: [&str; 5] = ["Extrusion", "Blend", "Revolve", "Sweep", "Swept Blend"];
const ANOTHER: &str = "Another Family";
fn body_of(b: &Body) -> usize {
    match b {
        Body::Extrusion(..) => 0,
        Body::Blend(..) => 1,
        Body::Revolve(..) => 2,
        Body::Sweep(..) => 3,
        Body::SweptBlend(..) => 4,
        Body::Nested(..) => 5,
    }
}
/// A shape of another kind that keeps the outline it had.
fn other_body(b: &Body, k: usize, feet: bool) -> Body {
    let l = |x: f64| if feet { short(x / 304.8 * 1.016) } else { short(x) };
    let (o, p) = match b {
        Body::Extrusion(o, _) | Body::Blend(o, _, _) | Body::Revolve(o, _) => (o.clone(), None),
        Body::Sweep(o, p, _) | Body::SweptBlend(o, _, p) => (o.clone(), Some(p.clone())),
        Body::Nested(..) => (Outline::Rect(l(600.0), l(600.0)), None),
    };
    let path = p.unwrap_or_else(|| vec![[l(0.0), l(0.0)], [l(900.0), l(0.0)], [l(900.0), l(600.0)]]);
    let small = Outline::Rect(l(300.0), l(300.0));
    match k {
        0 => Body::Extrusion(o, l(600.0)),
        1 => Body::Blend(o, small, l(600.0)),
        // (an outline around the middle would cross the axis)
        2 => Body::Revolve(Outline::Points(vec![[l(0.0), l(0.0)], [l(300.0), l(0.0)], [l(300.0), l(600.0)], [l(0.0), l(600.0)]]), "360".into()),
        3 => Body::Sweep(Outline::Rect(l(60.0), l(60.0)), path, false),
        _ => Body::SweptBlend(Outline::Rect(l(150.0), l(150.0)), Outline::Rect(l(60.0), l(60.0)), path),
    }
}

impl App {
    pub fn open_families(&mut self, at: Option<usize>) {
        let fams = &self.doc.kit.families;
        let s = &mut self.kit.family;
        if let Some(f) = at.and_then(|i| fams.get(i)).or_else(|| fams.iter().find(|f| f.id == s.id)).or(fams.first()) {
            if s.id != f.id {
                (s.id, s.form, s.ty) = (f.id, 0, 0);
            }
        }
        (s.name, s.drag) = (None, None);
        s.said.clear();
        self.dlg = Dlg::Kit("Families");
    }
    fn add_start(&mut self, name: &str) {
        let at = self.doc.add_family(start(name, self.doc.units == UnitSys::Imperial));
        let s = &mut self.kit.family;
        (s.id, s.form, s.ty) = (self.doc.kit.families[at].id, 0, 0);
        s.said.clear();
    }
    /// Adds a family to start from and opens it.
    pub fn show_start(&mut self, name: &str, sizes: bool) {
        self.add_start(name);
        self.open_families(Some(self.doc.kit.families.len() - 1));
        self.kit.family.tab = sizes as usize;
    }
    pub fn family_dialog(&mut self, ui: &mut egui::Ui) {
        ui.set_width(1010.0);
        if self.doc.kit.families.is_empty() {
            ui.label(RichText::new("Make your own component").strong().size(16.0));
            ui.label("A family has named sizes, types that give those sizes values, and shapes built from them. Start from one of these and change it:");
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for n in STARTS {
                    if ui.add(egui::Button::new(n).min_size(vec2(112.0, 44.0))).clicked() {
                        self.add_start(n);
                    }
                }
            });
            ui.add_space(8.0);
            if ui.button("Load From a File...").clicked() {
                self.load_family();
            }
            self.family_said(ui);
            return;
        }
        let at = self.doc.kit.families.iter().position(|f| f.id == self.kit.family.id).unwrap_or(0);
        self.kit.family.id = self.doc.kit.families[at].id;
        ui.horizontal(|ui| {
            let mut to = at;
            egui::ComboBox::from_id_salt("fam_pick").width(190.0).selected_text(self.doc.kit.families[at].name.clone()).show_ui(ui, |ui| {
                for (i, f) in self.doc.kit.families.iter().enumerate() {
                    ui.selectable_value(&mut to, i, &f.name);
                }
            });
            if to != at {
                self.open_families(Some(to));
            }
            ui.menu_button("New", |ui| {
                roomy(ui);
                for n in STARTS {
                    if ui.button(n).clicked() {
                        self.add_start(n);
                        ui.close();
                    }
                }
            });
            if ui.button("Duplicate").clicked() {
                let i = self.doc.add_family(self.doc.kit.families[at].clone());
                let id = self.doc.kit.families[i].id;
                (self.kit.family.id, self.kit.family.name) = (id, None);
            }
            let used = self.doc.family_uses(&self.doc.kit.families[at], None);
            let around = self.doc.families_around(&self.doc.kit.families[at].name, None);
            let why = if used > 0 { format!("{} placed in the project. Delete them or give them another type first.", used) } else { format!("It stands inside {}. Take it out there first.", around.join(", ")) };
            let r = ui.add_enabled(used == 0 && around.is_empty(), egui::Button::new("Delete")).on_disabled_hover_text(why);
            if r.clicked() {
                let f = self.doc.kit.families.remove(at);
                let names: Vec<String> = f.types.iter().map(|t| f.full(t)).collect();
                self.doc.types.retain(|t| !(t.kind == f.kind && names.contains(&t.name)));
                (self.kit.family.form, self.kit.family.ty, self.kit.family.name) = (0, 0, None);
            }
            ui.separator();
            if ui.button("Load...").clicked() {
                self.load_family();
            }
            if ui.button("Save As...").clicked() {
                self.save_family(at);
            }
        });
        // (one was removed, or another chosen just now)
        let Some(at) = self.doc.kit.families.iter().position(|f| f.id == self.kit.family.id) else { return };
        ui.separator();
        let old = self.doc.kit.families[at].clone();
        let mut f = old.clone();
        let s = &mut self.kit.family;
        s.ty = s.ty.min(f.types.len().saturating_sub(1));
        s.form = s.form.min(f.forms.len().saturating_sub(1));
        let usual = mm(200.0);
        let mut place = false;
        ui.horizontal(|ui| {
            ui.label("Name");
            if let Some(n) = name_field(ui, &mut s.name, "family", &f.name, 170.0) {
                if n.contains(" : ") || self.doc.kit.families.iter().any(|x| x.name == n) || self.doc.types.iter().any(|t| t.name.split_once(" : ").is_some_and(|(a, _)| a == n)) {
                    s.said = format!("\"{}\" can't be used: another family has that name, or it has a colon in it.", n);
                } else {
                    f.name = n;
                    s.said.clear();
                }
            }
            ui.label("Category");
            let used = self.doc.family_uses(&old, None) > 0;
            egui::ComboBox::from_id_salt("fam_kind").width(170.0).selected_text(f.kind.label()).show_ui(ui, |ui| {
                // (a placed table can't become a door)
                for k in KINDS.into_iter().filter(|k| !used || k.geo() == old.kind.geo()) {
                    ui.selectable_value(&mut f.kind, k, k.label());
                }
            });
            ui.label("Type shown");
            egui::ComboBox::from_id_salt("fam_type").width(150.0).selected_text(f.types.get(s.ty).map(|t| t.name.clone()).unwrap_or_default()).show_ui(ui, |ui| {
                for (i, t) in f.types.iter().enumerate() {
                    ui.selectable_value(&mut s.ty, i, &t.name);
                }
            });
            place = ui.button(RichText::new("Place It").strong()).on_hover_text("Close this window and click in a plan to place this type").clicked();
        });
        ui.horizontal(|ui| {
            for (i, n) in ["Shapes", "Sizes and Types", "Plan Symbol"].into_iter().enumerate() {
                ui.selectable_value(&mut s.tab, i, n);
            }
            ui.label(RichText::new(format!("Plain numbers are {}.", if f.feet { "feet; 3' 6\" and 900 mm work too" } else { "millimetres; 2.4 m and 3' 6\" work too" })).color(grey_text()));
        });
        ui.separator();
        let names = f.values(s.ty, &BTreeMap::new(), usual);
        let mut rename: Option<(usize, String)> = None;
        let mut show: Option<String> = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(600.0);
                ui.set_height(470.0);
                if s.tab == 0 {
                    show = shapes_page(ui, s, &mut f, &old, names.as_ref().unwrap_or(&Names::new()), &self.doc.kit.families);
                } else if s.tab == 2 {
                    plan_page(ui, s, &mut f, &old, names.as_ref().unwrap_or(&Names::new()));
                } else {
                    rename = sizes_page(ui, s, &mut f, &self.doc, names.as_ref().unwrap_or(&Names::new()));
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                let made = f.values(s.ty, &BTreeMap::new(), usual).and_then(|n| f.build(&n, &self.doc.kit.families));
                let marks = f.values(s.ty, &BTreeMap::new(), usual).and_then(|n| f.marks(&n));
                if s.tab == 2 {
                    plan_preview(ui, &f, made.as_deref().unwrap_or(&[]), marks.as_deref().unwrap_or(&[]));
                } else {
                    preview(ui, s, made.as_deref().unwrap_or(&[]), self.doc.color_of(&Element { kind: f.kind, ..Default::default() }));
                }
                match &marks.and(made) {
                    Ok(l) => {
                        let (lo, hi) = span(l);
                        let u = self.doc.units;
                        ui.label(RichText::new(format!("{} wide, {} deep, {} high", fmt_len(hi[0] - lo[0], u), fmt_len(hi[1] - lo[1], u), fmt_len(hi[2] - lo[2], u))).color(grey_text()));
                        let words = match self.doc.family_uses(&old, None) {
                            0 => "None placed yet.".to_string(),
                            1 => "One placed; it changes along.".into(),
                            n => format!("{} placed; they change along.", n),
                        };
                        ui.label(RichText::new(words).color(grey_text()));
                    }
                    Err(e) => {
                        ui.add(egui::Label::new(RichText::new(e).color(wrong())).wrap());
                        ui.add(egui::Label::new(RichText::new("What is placed keeps its last good shape until this is put right.").color(grey_text())).wrap());
                    }
                }
            });
        });
        // types taken away here are nobody's any more
        if f.types.len() < old.types.len() {
            let gone: Vec<String> = old.types.iter().filter(|t| !f.types.iter().any(|x| x.name == t.name)).map(|t| old.full(t)).collect();
            self.doc.types.retain(|t| !(t.kind == old.kind && gone.contains(&t.name)));
        }
        if f != old {
            self.doc.set_family(at, f);
        }
        if let Some(i) = show.and_then(|n| self.doc.kit.families.iter().position(|x| x.name == n)) {
            self.open_families(Some(i));
        }
        if let Some((i, to)) = rename {
            self.kit.family.said = self.doc.rename_family_param(at, i, &to).err().unwrap_or_default();
        }
        self.family_said(ui);
        if place {
            self.doc.families_follow();
            let f = &self.doc.kit.families[at];
            if let Some(t) = f.types.get(self.kit.family.ty) {
                let (kind, name) = (f.kind, f.full(t));
                self.cur_type.insert(kind, name);
                self.set_tool(Tool::Place(kind));
                self.dlg = Dlg::None;
            }
        }
    }
    fn family_said(&self, ui: &mut egui::Ui) {
        if !self.kit.family.said.is_empty() {
            ui.add(egui::Label::new(RichText::new(&self.kit.family.said).color(wrong())).wrap());
        }
    }
    fn load_family(&mut self) {
        let Some(p) = crate::buttons::FileDialog::new().add_filter("BIMCraft family", &["bimfamily"]).pick_file() else { return };
        self.kit.family.said = match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| read_family(&t)) {
            Ok(f) => {
                let at = self.doc.add_whole(f);
                let s = &mut self.kit.family;
                (s.id, s.form, s.ty) = (self.doc.kit.families[at].id, 0, 0);
                String::new()
            }
            Err(e) => format!("Could not load it: {}", e),
        };
    }
    fn save_family(&mut self, at: usize) {
        let f = &self.doc.family_whole(at);
        let name: String = f.name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '-' } else { c }).collect();
        let Some(p) = crate::buttons::FileDialog::new().add_filter("BIMCraft family", &["bimfamily"]).set_file_name(format!("{}.bimfamily", name)).save_file() else { return };
        self.kit.family.said = match serde_json::to_string_pretty(f).map_err(|e| e.to_string()).and_then(|t| std::fs::write(&p, t).map_err(|e| e.to_string())) {
            Ok(_) => String::new(),
            Err(e) => format!("Could not save it: {}", e),
        };
    }
}
/// A family from the words of its file.
pub fn read_family(text: &str) -> Result<Family, String> {
    let mut f: Family = serde_json::from_str(text).map_err(|_| "that file is not a BIMCraft family".to_string())?;
    if f.inside.iter().any(|x| !KINDS.contains(&x.kind) || x.types.is_empty()) {
        return Err("a family inside it can't be read".into());
    }
    if !KINDS.contains(&f.kind) || (f.forms.is_empty() && f.params.is_empty()) {
        return Err("that file is not a BIMCraft family".into());
    }
    if f.types.is_empty() {
        f.types.push(FamType { name: "Standard".into(), ..Default::default() });
    }
    Ok(f)
}

/// The shapes: a list, and everything about the chosen one. Gives the name of a family inside
/// this one that is to be opened.
fn shapes_page(ui: &mut egui::Ui, s: &mut FamilyState, f: &mut Family, old: &Family, n: &Names, all: &[Family]) -> Option<String> {
    let mut show = None;
    // (one that has this family inside can't stand in it)
    let others: Vec<&Family> = all.iter().filter(|x| !x.holds(&old.name, all)).collect();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(150.0);
            egui::ScrollArea::vertical().id_salt("fam_forms").max_height(330.0).show(ui, |ui| {
                ui.set_width(142.0);
                for (i, x) in f.forms.iter().enumerate() {
                    if ui.selectable_label(s.form == i, if x.void { format!("{} (cut)", x.name) } else { x.name.clone() }).clicked() {
                        (s.form, s.name, s.drag) = (i, None, None);
                    }
                }
            });
            ui.separator();
            ui.menu_button("Add a Shape", |ui| {
                roomy(ui);
                for (k, name) in BODIES.iter().enumerate() {
                    if ui.button(*name).clicked() {
                        let wide = || if f.feet { "2".to_string() } else { "600".to_string() };
                        let body = other_body(&Body::Extrusion(Outline::Rect(wide(), wide()), String::new()), k, f.feet);
                        f.forms.push(Form { name: format!("{} {}", name, f.forms.len() + 1), body, ..Default::default() });
                        (s.form, s.name) = (f.forms.len() - 1, None);
                        ui.close();
                    }
                }
                ui.separator();
                ui.add_enabled_ui(!others.is_empty(), |ui| {
                    ui.menu_button(ANOTHER, |ui| {
                        roomy(ui);
                        for x in &others {
                            if ui.button(&x.name).clicked() {
                                let ty = x.types.first().map(|t| t.name.clone()).unwrap_or_default();
                                f.forms.push(Form { name: x.name.clone(), body: Body::Nested(x.name.clone(), ty, Default::default()), ..Default::default() });
                                (s.form, s.name) = (f.forms.len() - 1, None);
                                ui.close();
                            }
                        }
                    }).response.on_disabled_hover_text("Make or load another family first");
                });
            });
            if s.form < f.forms.len() {
                ui.horizontal(|ui| {
                    if ui.button("Copy").clicked() {
                        let mut x = f.forms[s.form].clone();
                        x.name += " copy";
                        f.forms.insert(s.form + 1, x);
                        (s.form, s.name) = (s.form + 1, None);
                    }
                    if ui.button("Delete").clicked() {
                        f.forms.remove(s.form);
                        (s.form, s.name) = (s.form.saturating_sub(1), None);
                    }
                });
                ui.horizontal(|ui| {
                    for (w, by) in [("Up", -1i32), ("Down", 1)] {
                        let to = s.form as i32 + by;
                        let can = to >= 0 && (to as usize) < f.forms.len();
                        if ui.add_enabled(can, egui::Button::new(w)).on_hover_text("A cut takes away from the solids above it only").clicked() {
                            f.forms.swap(s.form, to as usize);
                            (s.form, s.name) = (to as usize, None);
                        }
                    }
                });
            }
        });
        ui.separator();
        let at = s.form;
        let Some(x) = f.forms.get_mut(at) else {
            ui.label("Add a shape to begin with.");
            return;
        };
        egui::ScrollArea::vertical().id_salt("fam_form").max_height(465.0).auto_shrink([false, false]).show(ui, |ui| ui.vertical(|ui| {
            egui::Grid::new("fam_form_grid").num_columns(2).min_col_width(96.0).show(ui, |ui| {
                ui.label("Name");
                ui.horizontal(|ui| {
                    if let Some(t) = name_field(ui, &mut s.name, &format!("form {}", at), &x.name, 120.0) {
                        x.name = t;
                    }
                    ui.selectable_value(&mut x.void, false, "Solid");
                    ui.selectable_value(&mut x.void, true, "Cut Out").on_hover_text("Takes its shape away from the solids above it in the list");
                });
                ui.end_row();
                ui.label("Made by");
                let mut k = body_of(&x.body);
                egui::ComboBox::from_id_salt("fam_body").width(190.0).selected_text(BODIES.get(k).copied().unwrap_or(ANOTHER)).show_ui(ui, |ui| {
                    for (i, b) in BODIES.iter().enumerate() {
                        ui.selectable_value(&mut k, i, *b);
                    }
                });
                ui.end_row();
                if k != body_of(&x.body) {
                    x.body = other_body(&x.body, k, old.feet);
                }
            });
            let drag = &mut s.drag;
            match &mut x.body {
                Body::Extrusion(o, _) => outline_ui(ui, "Outline", 0, o, old, n, drag),
                Body::Revolve(o, _) => outline_ui(ui, "Outline: distance from the axis, and height", 0, o, old, n, drag),
                Body::Blend(a, b, _) => {
                    outline_ui(ui, "Lower outline", 0, a, old, n, drag);
                    outline_ui(ui, "Upper outline", 1, b, old, n, drag);
                }
                Body::Sweep(o, p, round) => {
                    outline_ui(ui, "Outline: to the side, and up", 0, o, old, n, drag);
                    ui.label(RichText::new("Path along the ground").strong());
                    corners_ui(ui, 2, p, 2, *round, old, n, drag);
                    ui.checkbox(round, "The path closes");
                }
                Body::SweptBlend(a, b, p) => {
                    outline_ui(ui, "Outline at the start", 0, a, old, n, drag);
                    outline_ui(ui, "Outline at the end", 1, b, old, n, drag);
                    ui.label(RichText::new("Path along the ground").strong());
                    corners_ui(ui, 2, p, 2, false, old, n, drag);
                }
                Body::Nested(name, ty, own) => {
                    egui::Grid::new("fam_nested").num_columns(2).min_col_width(96.0).show(ui, |ui| {
                        ui.label("Family");
                        ui.horizontal(|ui| {
                            let was = name.clone();
                            egui::ComboBox::from_id_salt("fam_in").width(190.0).selected_text(was.clone()).show_ui(ui, |ui| {
                                for x in &others {
                                    ui.selectable_value(name, x.name.clone(), &x.name);
                                }
                            });
                            if *name != was {
                                *ty = others.iter().find(|x| x.name == *name).and_then(|x| x.types.first()).map(|t| t.name.clone()).unwrap_or_default();
                                own.clear();
                            }
                            if ui.add_enabled(all.iter().any(|x| x.name == *name), egui::Button::new("Edit It")).clicked() {
                                show = Some(name.clone());
                            }
                        });
                        ui.end_row();
                        let Some(x) = all.iter().find(|x| x.name == *name) else { return };
                        ui.label("Type");
                        egui::ComboBox::from_id_salt("fam_in_type").width(190.0).selected_text(ty.clone()).show_ui(ui, |ui| {
                            for t in &x.types {
                                ui.selectable_value(ty, t.name.clone(), &t.name);
                            }
                        });
                        ui.end_row();
                        let t = x.types.iter().find(|t| t.name == *ty);
                        for p in x.params.iter().filter(|p| p.formula.trim().is_empty()) {
                            let mut v = own.get(&p.name).cloned().unwrap_or_default();
                            let usual = t.and_then(|t| t.values.get(&p.name)).map(|s| s.as_str()).unwrap_or("");
                            sum_row(ui, &p.name, &mut v, old, n, &if usual.is_empty() { "as its type".to_string() } else { format!("as its type: {usual}") });
                            if v.is_empty() { own.remove(&p.name); } else { own.insert(p.name.clone(), v); }
                        }
                    });
                }
            }
            ui.add_space(4.0);
            egui::Grid::new("fam_form_more").num_columns(2).min_col_width(96.0).show(ui, |ui| {
                match &mut x.body {
                    Body::Extrusion(_, h) => sum_row(ui, "Length", h, old, n, ""),
                    Body::Blend(_, _, h) => sum_row(ui, "Distance", h, old, n, ""),
                    Body::Revolve(_, h) => sum_row(ui, "Degrees round", h, old, n, "360"),
                    _ => {}
                }
                three(ui, "Position", &mut x.at, old, n);
                if !matches!(x.body, Body::Nested(..)) {
                    ui.label("Direction");
                    ui.horizontal(|ui| {
                        for (i, w) in ["Up", "To the back", "To the right"].into_iter().enumerate() {
                            ui.selectable_value(&mut x.way, i as u8, w);
                        }
                    });
                    ui.end_row();
                }
                sum_row(ui, "Turned (degrees)", &mut x.turn, old, n, "0");
                sum_row(ui, "Copies", &mut x.copies, old, n, "1");
                if !x.copies.trim().is_empty() {
                    three(ui, "Each further by", &mut x.step, old, n);
                }
                sum_row(ui, "Shown when", &mut x.show, old, n, "always");
                ui.label("Colour");
                ui.horizontal(|ui| {
                    let mut own = x.color.is_some();
                    if ui.checkbox(&mut own, "Its own").changed() {
                        x.color = own.then_some([180, 180, 180]);
                    }
                    if let Some(c) = &mut x.color {
                        ui.color_edit_button_srgb(c);
                    }
                    ui.checkbox(&mut x.glass, "Glass");
                });
                ui.end_row();
            });
        }));
    });
    show
}

const DRAWS: [&str; 4] = ["Line", "Rectangle", "Circle", "Arc"];
fn draw_name(d: &Draw) -> &'static str {
    match d {
        Draw::Lines(_, true) => "Corners",
        Draw::Lines(..) => DRAWS[0],
        Draw::Rect(..) => DRAWS[1],
        Draw::Circle(_) => DRAWS[2],
        Draw::Arc(..) => DRAWS[3],
    }
}
/// The leaf of a door standing open, and the way it swings.
fn swing(f: &Family) -> Vec<Mark> {
    let w = if f.params.iter().any(|p| p.name == "Width") { "Width" } else if f.feet { "3" } else { "900" };
    let at = || [format!("0 - {w} / 2"), format!("{WALL} / 2")];
    let z = String::new;
    vec![
        Mark { draw: Draw::Lines(vec![[z(), z()], [z(), w.into()]], false), at: at(), pen: 3, ..Default::default() },
        Mark { draw: Draw::Arc(w.into(), "0".into(), "90".into()), at: at(), ..Default::default() },
    ]
}
/// The lines of the plan symbol: a list, and everything about the chosen one.
fn plan_page(ui: &mut egui::Ui, s: &mut FamilyState, f: &mut Family, old: &Family, n: &Names) {
    s.mark = s.mark.min(f.plan.len().saturating_sub(1));
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(150.0);
            egui::ScrollArea::vertical().id_salt("fam_marks").max_height(330.0).show(ui, |ui| {
                ui.set_width(142.0);
                for (i, k) in f.plan.iter().enumerate() {
                    if ui.selectable_label(s.mark == i, format!("{}  {}", i + 1, draw_name(&k.draw))).clicked() {
                        (s.mark, s.drag) = (i, None);
                    }
                }
            });
            ui.separator();
            ui.menu_button("Add a Line or Area", |ui| {
                roomy(ui);
                let l = |x: f64| if f.feet { short(x / 304.8 * 1.016) } else { short(x) };
                let c = |x: f64, y: f64| [l(x), l(y)];
                let mut new = vec![];
                for (name, draw) in [
                    ("Line", Draw::Lines(vec![c(-300.0, 0.0), c(300.0, 0.0)], false)),
                    ("Corners", Draw::Lines(vec![c(-300.0, -300.0), c(300.0, -300.0), c(0.0, 300.0)], true)),
                    ("Rectangle", Draw::Rect(l(600.0), l(600.0))),
                    ("Circle", Draw::Circle(l(300.0))),
                    ("Arc", Draw::Arc(l(300.0), "0".into(), "90".into())),
                ] {
                    if ui.button(name).clicked() {
                        new = vec![Mark { draw, ..Default::default() }];
                    }
                }
                if f.kind == Kind::Door && ui.button("Door Swing").clicked() {
                    new = swing(f);
                }
                if !new.is_empty() {
                    f.plan.extend(new);
                    s.mark = f.plan.len() - 1;
                    ui.close();
                }
            });
            if s.mark < f.plan.len() {
                ui.horizontal(|ui| {
                    if ui.button("Copy").clicked() {
                        let k = f.plan[s.mark].clone();
                        f.plan.insert(s.mark + 1, k);
                        s.mark += 1;
                    }
                    if ui.button("Delete").clicked() {
                        f.plan.remove(s.mark);
                        s.mark = s.mark.saturating_sub(1);
                    }
                });
                ui.horizontal(|ui| {
                    for (w, by) in [("Up", -1i32), ("Down", 1)] {
                        let to = s.mark as i32 + by;
                        let can = to >= 0 && (to as usize) < f.plan.len();
                        if ui.add_enabled(can, egui::Button::new(w)).on_hover_text("The later ones are drawn over the earlier ones").clicked() {
                            f.plan.swap(s.mark, to as usize);
                            s.mark = to as usize;
                        }
                    }
                });
                ui.checkbox(&mut f.both, "Shape under it").on_hover_text("Draw the shape seen from above too, under the symbol");
            }
        });
        ui.separator();
        let Some(k) = f.plan.get_mut(s.mark) else {
            ui.add(egui::Label::new("Without a symbol of its own, a plan shows the shape as it is seen from above. Add lines and areas to show something simpler instead; their measures can be sums of the named sizes.").wrap());
            return;
        };
        egui::ScrollArea::vertical().id_salt("fam_mark").max_height(465.0).auto_shrink([false, false]).show(ui, |ui| ui.vertical(|ui| {
            if let Draw::Lines(l, round) = &mut k.draw {
                ui.label(RichText::new("Corners: to the right, and to the back").strong());
                let least = if *round { 3 } else { 2 };
                corners_ui(ui, 0, l, least, *round, old, n, &mut s.drag);
                let many = l.len();
                ui.add_enabled(many > 2, egui::Checkbox::new(round, "The last joins the first"));
            }
            egui::Grid::new("fam_mark_grid").num_columns(2).min_col_width(96.0).show(ui, |ui| {
                match &mut k.draw {
                    Draw::Lines(..) => {}
                    Draw::Rect(w, d) => {
                        sum_row(ui, "Width", w, old, n, "");
                        sum_row(ui, "Depth", d, old, n, "");
                    }
                    Draw::Circle(r) => sum_row(ui, "Radius", r, old, n, ""),
                    Draw::Arc(r, a, b) => {
                        sum_row(ui, "Radius", r, old, n, "");
                        sum_row(ui, "From (degrees)", a, old, n, "0 is to the right");
                        sum_row(ui, "To (degrees)", b, old, n, "90 is to the back");
                    }
                }
                ui.label("Position");
                ui.horizontal(|ui| {
                    for (i, hint) in ["right", "back"].into_iter().enumerate() {
                        sum_field(ui, &mut k.at[i], old, n, 92.0, hint);
                    }
                });
                ui.end_row();
                sum_row(ui, "Turned (degrees)", &mut k.turn, old, n, "0");
                sum_row(ui, "Shown when", &mut k.show, old, n, "always");
                ui.label("Line");
                ui.horizontal(|ui| {
                    for (w, pen) in [("Thin", 1), ("Medium", 3), ("Heavy", 5)] {
                        ui.selectable_value(&mut k.pen, pen, w);
                    }
                    ui.checkbox(&mut k.dash, "Dashed");
                });
                ui.end_row();
                if !matches!(k.draw, Draw::Arc(..) | Draw::Lines(_, false)) {
                    ui.label("Filled");
                    ui.horizontal(|ui| {
                        let mut on = k.fill.is_some();
                        if ui.checkbox(&mut on, "").on_hover_text("Covers what is drawn under it").changed() {
                            k.fill = on.then_some([255, 255, 255]);
                        }
                        if let Some(c) = &mut k.fill {
                            ui.color_edit_button_srgb(c);
                        }
                    });
                    ui.end_row();
                }
            });
        }));
    });
}
/// The symbol over the shape seen from above.
fn plan_preview(ui: &mut egui::Ui, f: &Family, faces: &[ShapeFace], marks: &[PlanMark]) {
    let (r, _) = ui.allocate_exact_size(vec2(375.0, 400.0), Sense::hover());
    let p = ui.painter_at(r);
    p.rect(r, 2.0, Color32::WHITE, Stroke::new(1.0, c3()), egui::StrokeKind::Middle);
    let seen: Vec<P2> = faces.iter().flat_map(|f| &f.pts).map(|q| p2(q[0] as f64, q[1] as f64)).chain(marks.iter().flat_map(|k| &k.pts).map(|q| p2(q[0], q[1]))).chain([p2(0.0, 0.0)]).collect();
    let (lo, hi) = crate::kit::bounds(&seen);
    let (mid, k) = (lo.lerp(hi, 0.5), 330.0 / (hi.x - lo.x).max(hi.y - lo.y).max(0.1));
    let out = |x: f64, y: f64| pos2(r.center().x + ((x - mid.x) * k) as f32, r.center().y - ((y - mid.y) * k) as f32);
    let faint = if marks.is_empty() || f.both { Color32::from_gray(90) } else { Color32::from_gray(205) };
    for [a, b] in faces.iter().flat_map(|f| f.lines.iter().flatten()) {
        p.line_segment([out(a[0] as f64, a[1] as f64), out(b[0] as f64, b[1] as f64)], Stroke::new(1.0, faint));
    }
    for m in marks {
        let mut l: Vec<egui::Pos2> = m.pts.iter().map(|q| out(q[0], q[1])).collect();
        if let Some(c) = m.fill.filter(|_| m.closed) {
            let flat: Vec<P2> = m.pts.iter().map(|q| p2(q[0], q[1])).collect();
            for part in crate::kit::convex_parts(&flat) {
                p.add(egui::Shape::convex_polygon(part.iter().map(|q| out(q.x, q.y)).collect(), Color32::from_rgb(c[0], c[1], c[2]), Stroke::NONE));
            }
        }
        if m.closed {
            l.push(l[0]);
        }
        let line = Stroke::new(0.8 + m.pen as f32 * 0.35, Color32::BLACK);
        if m.dash { p.extend(egui::Shape::dashed_line(&l, line, 8.0, 5.0)); } else { p.add(egui::Shape::line(l, line)); }
    }
    let o = out(0.0, 0.0);
    for d in [vec2(5.0, 0.0), vec2(0.0, 5.0)] {
        p.line_segment([o - d, o + d], Stroke::new(1.0, focus()));
    }
}

fn outline_ui(ui: &mut egui::Ui, title: &str, which: usize, o: &mut Outline, f: &Family, n: &Names, drag: &mut Option<(usize, usize)>) {
    ui.label(RichText::new(title).strong());
    ui.horizontal(|ui| {
        let now = match o {
            Outline::Rect(..) => 0,
            Outline::Circle(_) => 1,
            Outline::Points(_) => 2,
        };
        let mut k = now;
        for (i, w) in ["Rectangle", "Circle", "Corners"].into_iter().enumerate() {
            ui.selectable_value(&mut k, i, w);
        }
        if k != now {
            // (its corners stay, with their sums)
            let half = |t: &str, m: bool| if t.trim().is_empty() { "0".to_string() } else { format!("{}({}) / 2", if m { "0 - " } else { "" }, t) };
            let (w, d) = match &*o {
                Outline::Rect(w, d) => (w.clone(), d.clone()),
                Outline::Circle(r) => (format!("2 * ({})", r), format!("2 * ({})", r)),
                Outline::Points(_) => {
                    let s = if f.feet { "1.5" } else { "450" };
                    (s.into(), s.into())
                }
            };
            *o = match k {
                0 => Outline::Rect(w, d),
                1 => Outline::Circle(half(&w, false)),
                _ => Outline::Points(vec![[half(&w, true), half(&d, true)], [half(&w, false), half(&d, true)], [half(&w, false), half(&d, false)], [half(&w, true), half(&d, false)]]),
            };
        }
    });
    match o {
        Outline::Rect(w, d) => {
            ui.horizontal(|ui| {
                ui.label("Width");
                sum_field(ui, w, f, n, 130.0, "");
                // (an outline led along a path stands upright)
                ui.label(if title.contains("up") || title.contains(" at the ") { "Height" } else { "Depth" });
                sum_field(ui, d, f, n, 130.0, "");
            });
        }
        Outline::Circle(r) => {
            ui.horizontal(|ui| {
                ui.label("Radius");
                sum_field(ui, r, f, n, 130.0, "");
            });
        }
        Outline::Points(l) => corners_ui(ui, which, l, 3, true, f, n, drag),
    }
}
/// Corners as a drawing to drag them in, beside their numbers.
#[allow(clippy::too_many_arguments)]
fn corners_ui(ui: &mut egui::Ui, which: usize, l: &mut Vec<Corner>, least: usize, round: bool, f: &Family, n: &Names, drag: &mut Option<(usize, usize)>) {
    let at: Vec<Option<P2>> = l.iter().map(|c| Some(p2(f.sum(&c[0], n).ok()?, f.sum(&c[1], n).ok()?))).collect();
    ui.horizontal_top(|ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(170.0, 150.0), Sense::click_and_drag());
        let p = ui.painter_at(r);
        p.rect(r, 2.0, field(), Stroke::new(1.0, c3()), egui::StrokeKind::Middle);
        let seen: Vec<P2> = at.iter().flatten().copied().chain([p2(0.0, 0.0)]).collect();
        let (lo, hi) = crate::kit::bounds(&seen);
        // (while a corner is dragged the scale stays as it was, so the corner keeps under the pointer)
        let key = egui::Id::new(("fam_scale", which));
        let size = (hi.x - lo.x).max(hi.y - lo.y).max(if f.feet { 0.2 } else { 60.0 });
        let fresh = (lo.lerp(hi, 0.5), 120.0 / size);
        let (mid, k) = if drag.is_some() { ui.data(|d| d.get_temp::<(P2, f64)>(key)).unwrap_or(fresh) } else { fresh };
        ui.data_mut(|d| d.insert_temp(key, (mid, k)));
        let out = |q: P2| pos2(r.center().x + ((q.x - mid.x) * k) as f32, r.center().y - ((q.y - mid.y) * k) as f32);
        let o = out(p2(0.0, 0.0));
        p.hline(r.x_range(), o.y, Stroke::new(1.0, c2()));
        p.vline(o.x, r.y_range(), Stroke::new(1.0, c2()));
        for i in 0..if round { at.len() } else { at.len().saturating_sub(1) } {
            if let (Some(a), Some(b)) = (at[i], at[(i + 1) % at.len()]) {
                p.line_segment([out(a), out(b)], Stroke::new(1.6, focus()));
            }
        }
        // corners made of plain numbers can be dragged; the others follow their sums
        let free = |c: &Corner| c.iter().all(|t| t.trim().is_empty() || t.trim().parse::<f64>().is_ok());
        for (c, q) in l.iter().zip(&at) {
            if let Some(q) = q {
                p.circle(out(*q), 4.0, if free(c) { focus() } else { field() }, Stroke::new(1.4, focus()));
            }
        }
        if resp.drag_started() {
            let from = ui.input(|i| i.pointer.press_origin()).unwrap_or_default();
            let near = at.iter().enumerate().filter_map(|(i, q)| Some((i, out((*q)?).distance(from)))).filter(|(i, d)| *d < 10.0 && free(&l[*i]));
            *drag = near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| (which, i));
        }
        if let (Some((w, i)), Some(q)) = (*drag, resp.interact_pointer_pos()) {
            if w == which && i < l.len() && resp.dragged() {
                let step = if f.feet { 1.0 / 24.0 } else { 10.0 };
                let to = |x: f64| short((x / step).round() * step);
                l[i] = [to(mid.x + (q.x - r.center().x) as f64 / k), to(mid.y - (q.y - r.center().y) as f64 / k)];
            }
        }
        if resp.drag_stopped() {
            *drag = None;
        }
        resp.on_hover_text("Drag a filled corner. Corners with named sizes in them follow those.");
        ui.vertical(|ui| {
            let (mut gone, mut more) = (None, None);
            egui::ScrollArea::vertical().id_salt(("fam_corners", which)).max_height(190.0).show(ui, |ui| {
                let many = l.len();
                for (i, c) in l.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        sum_field(ui, &mut c[0], f, n, 66.0, "0");
                        sum_field(ui, &mut c[1], f, n, 66.0, "0");
                        if ui.small_button("+").on_hover_text("Another one after this").clicked() {
                            more = Some(i);
                        }
                        if many > least && ui.small_button("-").on_hover_text("Take this one out").clicked() {
                            gone = Some(i);
                        }
                    });
                }
            });
            if let Some(i) = more {
                let j = if i + 1 < l.len() { Some(i + 1) } else if round { Some(0) } else { None };
                let new = match (at[i], j.and_then(|j| at[j])) {
                    (Some(a), Some(b)) => a.lerp(b, 0.5),
                    (Some(a), None) => a + p2(if f.feet { 1.0 } else { 300.0 }, 0.0),
                    _ => p2(0.0, 0.0),
                };
                l.insert(i + 1, [short(new.x), short(new.y)]);
            }
            if let Some(i) = gone {
                l.remove(i);
            }
        });
    });
}

/// The named sizes with their formulas, and a column of values for each type. Gives a name
/// that was changed.
fn sizes_page(ui: &mut egui::Ui, s: &mut FamilyState, f: &mut Family, doc: &Doc, n: &Names) -> Option<(usize, String)> {
    let old = f.clone();
    let (mut rename, mut gone, mut less) = (None, None, None);
    egui::ScrollArea::both().id_salt("fam_sizes").max_height(415.0).auto_shrink([false, false]).show(ui, |ui| {
        egui::Grid::new("fam_sizes_grid").striped(true).num_columns(5 + f.types.len()).min_col_width(20.0).spacing(vec2(7.0, 6.0)).show(ui, |ui| {
            for (h, hint) in [("", ""), ("Name", ""), ("Is a", ""), ("Own", "Every placed one can have its own value, in Properties"), ("Formula", "A size with a formula is worked out from the others")] {
                let r = ui.label(RichText::new(h).strong());
                if !hint.is_empty() {
                    r.on_hover_text(hint);
                }
            }
            for (i, t) in old.types.iter().enumerate() {
                ui.horizontal(|ui| {
                    if let Some(to) = name_field(ui, &mut s.name, &format!("type {}", i), &t.name, 84.0) {
                        if old.types.iter().any(|x| x.name == to) {
                            s.said = format!("There is already a type called \"{}\".", to);
                        } else {
                            f.types[i].name = to;
                            s.said.clear();
                        }
                    }
                    let used = doc.family_uses(&old, Some(i));
                    let around = doc.families_around(&old.name, Some(&t.name));
                    let why = if used > 0 { format!("{} of this type placed in the project.", used) } else { format!("{} has this type inside.", around.join(", ")) };
                    if old.types.len() > 1 && ui.add_enabled(used == 0 && around.is_empty(), egui::Button::new("x").small()).on_hover_text("Delete this type").on_disabled_hover_text(why).clicked() {
                        less = Some(i);
                    }
                });
            }
            ui.end_row();
            for i in 0..f.params.len() {
                let name = f.params[i].name.clone();
                let used = old.uses(&name);
                if ui.add_enabled(!used, egui::Button::new("x").small()).on_hover_text("Delete this size").on_disabled_hover_text("A formula or a shape uses this size.").clicked() {
                    gone = Some(i);
                }
                if let Some(to) = name_field(ui, &mut s.name, &format!("size {}", i), &name, 92.0) {
                    rename = Some((i, to));
                }
                let p = &mut f.params[i];
                let word = |w: What| match w {
                    What::Length => "Length",
                    What::Number => "Number",
                    What::YesNo => "Yes or No",
                };
                egui::ComboBox::from_id_salt(("fam_what", i)).width(84.0).selected_text(word(p.what)).show_ui(ui, |ui| {
                    for w in [What::Length, What::Number, What::YesNo] {
                        ui.selectable_value(&mut p.what, w, word(w));
                    }
                });
                ui.checkbox(&mut p.each, "").on_hover_text("Every placed one can have its own value, in Properties");
                sum_field(ui, &mut p.formula, &old, n, 112.0, "none");
                let (what, fixed) = (p.what, !p.formula.trim().is_empty());
                for (k, t) in f.types.iter_mut().enumerate() {
                    if fixed {
                        let x = old.values(k, &BTreeMap::new(), mm(200.0)).ok().and_then(|n| n.get(&name).copied());
                        ui.label(RichText::new(x.map(short).unwrap_or("-".into())).color(grey_text()));
                        continue;
                    }
                    let v = t.values.entry(name.clone()).or_default();
                    if what == What::YesNo {
                        let mut on = v.eq_ignore_ascii_case("yes") || v == "1";
                        if ui.checkbox(&mut on, "").changed() {
                            *v = if on { "Yes" } else { "No" }.into();
                        }
                    } else {
                        sum_field(ui, v, &old, &Names::new(), 84.0, "0");
                    }
                }
                ui.end_row();
            }
        });
    });
    // (a size without words for a value yet is not a change by itself)
    for (t, o) in f.types.iter_mut().zip(&old.types) {
        t.values.retain(|k, v| !v.is_empty() || o.values.contains_key(k));
    }
    if let Some(i) = gone {
        let p = f.params.remove(i);
        f.types.iter_mut().for_each(|t| drop(t.values.remove(&p.name)));
        s.name = None;
    }
    if let Some(i) = less {
        f.types.remove(i);
        s.name = None;
    }
    ui.horizontal(|ui| {
        let free = |base: &str, used: &dyn Fn(&str) -> bool| (1..).map(|i| if i == 1 { base.to_string() } else { format!("{} {}", base, i) }).find(|n| !used(n)).unwrap_or_default();
        if ui.button("Add a Size").clicked() {
            let name = free("Size", &|n| f.params.iter().any(|p| p.name.eq_ignore_ascii_case(n)));
            let v = if f.feet { "1" } else { "300" };
            f.types.iter_mut().for_each(|t| drop(t.values.insert(name.clone(), v.into())));
            f.params.push(Param { name, ..Default::default() });
        }
        if ui.button("Add a Type").clicked() {
            let mut t = f.types.get(s.ty).cloned().unwrap_or_default();
            t.name = free("Type", &|n| f.types.iter().any(|t| t.name == n));
            f.types.push(t);
            s.ty = f.types.len() - 1;
        }
    });
    rename
}

/// The shape as a picture: every point of it is compared by depth, so nothing shows through.
pub fn picture(faces: &[ShapeFace], own: [u8; 3], yaw: f64, pitch: f64, near: f64, w: usize, h: usize) -> egui::ColorImage {
    let mut img = egui::ColorImage::filled([w, h], field());
    if faces.is_empty() {
        return img;
    }
    let (lo, hi) = span(faces);
    let mid: [f64; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5);
    let size = (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f64>().sqrt().max(1e-3);
    let k = w.min(h) as f64 * 0.92 / size * near;
    let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
    // right, up, and towards the eye (which stands in front, turned and raised)
    let (r, u, e) = ([cy, sy, 0.0], [-sy * sp, cy * sp, cp], [sy * cp, -cy * cp, sp]);
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let light: [f64; 3] = std::array::from_fn(|i| r[i] * -0.4 + u[i] * 0.75 + e[i] * 0.5);
    let eye = |p: &[f32; 3]| {
        let d = std::array::from_fn(|i| p[i] as f64 - mid[i]);
        [w as f64 * 0.5 + dot(d, r) * k, h as f64 * 0.5 - dot(d, u) * k, dot(d, e) * k]
    };
    // how a face looks, from its corners
    let way = |f: &ShapeFace| {
        let q = |i: usize, j: usize| (f.pts[i][j] - f.pts[0][j]) as f64;
        let mut n = [0.0; 3];
        for i in 1..f.pts.len() - 1 {
            for j in 0..3 {
                let (a, b) = ((j + 1) % 3, (j + 2) % 3);
                n[j] += q(i, a) * q(i + 1, b) - q(i, b) * q(i + 1, a);
            }
        }
        let l = dot(n, n).sqrt().max(1e-12);
        n.map(|x| x / l)
    };
    let mut deep = vec![f64::MIN; w * h];
    for glass in [false, true] {
        for f in faces.iter().filter(|f| f.glass == glass && f.pts.len() >= 3) {
            let n = way(f);
            if dot(n, e) <= 1e-6 {
                continue;
            }
            let p: Vec<[f64; 3]> = f.pts.iter().map(eye).collect();
            let lit = 0.6 + 0.4 * dot(n, light).clamp(0.0, 1.0);
            let c = f.paint.unwrap_or(if f.glass { [170, 205, 225] } else { own }).map(|x| x as f64 * lit);
            for i in 1..p.len() - 1 {
                let (a, b, d) = (p[0], p[i], p[i + 1]);
                let area = (b[0] - a[0]) * (d[1] - a[1]) - (b[1] - a[1]) * (d[0] - a[0]);
                if area.abs() < 1e-9 {
                    continue;
                }
                let lim = |v: f64, m: usize| v.clamp(0.0, m as f64) as usize;
                let (x0, x1) = (lim(a[0].min(b[0]).min(d[0]).floor(), w), lim(a[0].max(b[0]).max(d[0]).ceil(), w));
                let (y0, y1) = (lim(a[1].min(b[1]).min(d[1]).floor(), h), lim(a[1].max(b[1]).max(d[1]).ceil(), h));
                for y in y0..y1 {
                    for x in x0..x1 {
                        let q = (x as f64 + 0.5, y as f64 + 0.5);
                        let s = ((q.0 - a[0]) * (d[1] - a[1]) - (q.1 - a[1]) * (d[0] - a[0])) / area;
                        let t = ((b[0] - a[0]) * (q.1 - a[1]) - (b[1] - a[1]) * (q.0 - a[0])) / area;
                        if s < 0.0 || t < 0.0 || s + t > 1.0 {
                            continue;
                        }
                        let z = a[2] + s * (b[2] - a[2]) + t * (d[2] - a[2]);
                        let at = y * w + x;
                        if z <= deep[at] {
                            continue;
                        }
                        let was = img.pixels()[at];
                        img.pixels_mut()[at] = if glass {
                            let m = |a: u8, b: f64| (a as f64 * 0.6 + b * 0.4) as u8;
                            Color32::from_rgb(m(was.r(), c[0]), m(was.g(), c[1]), m(was.b(), c[2]))
                        } else {
                            deep[at] = z;
                            Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8)
                        };
                    }
                }
            }
        }
    }
    let line = pick(0x3C3C40, 0x14181E);
    for [a, b] in faces.iter().flat_map(|f| f.lines.iter().flatten()) {
        let (a, b) = (eye(a), eye(b));
        let n = (a[0] - b[0]).abs().max((a[1] - b[1]).abs()).ceil().clamp(1.0, 4000.0) as usize;
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let q: [f64; 3] = std::array::from_fn(|j| a[j] + (b[j] - a[j]) * t);
            if q[0] < 0.0 || q[1] < 0.0 || q[0] >= w as f64 || q[1] >= h as f64 {
                continue;
            }
            let at = q[1] as usize * w + q[0] as usize;
            if q[2] + 1.5 >= deep[at] {
                img.pixels_mut()[at] = line;
            }
        }
    }
    img
}
fn preview(ui: &mut egui::Ui, s: &mut FamilyState, faces: &[ShapeFace], own: [u8; 3]) {
    use std::hash::{Hash, Hasher};
    let size = vec2(375.0, 400.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    if resp.dragged() {
        let d = resp.drag_delta();
        s.yaw -= d.x as f64 * 0.01;
        s.pitch = (s.pitch + d.y as f64 * 0.01).clamp(-1.5, 1.5);
    }
    if resp.hovered() {
        let w = ui.input(|i| i.smooth_scroll_delta.y) as f64;
        s.near = (s.near * (w * 0.002).exp()).clamp(0.2, 12.0);
    }
    let dots = ui.ctx().pixels_per_point().clamp(1.0, 2.0);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (s.yaw.to_bits(), s.pitch.to_bits(), s.near.to_bits(), field().to_array(), own, dots.to_bits()).hash(&mut h);
    for f in faces {
        (f.glass, f.paint, f.pts.len()).hash(&mut h);
        f.pts.iter().flatten().for_each(|x| x.to_bits().hash(&mut h));
    }
    let key = h.finish();
    if s.pic.as_ref().is_none_or(|p| p.0 != key) {
        let img = picture(faces, own, s.yaw, s.pitch, s.near, (size.x * dots) as usize, (size.y * dots) as usize);
        s.pic = Some((key, ui.ctx().load_texture("family", img, Default::default())));
    }
    if let Some((_, t)) = &s.pic {
        ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, c3()), egui::StrokeKind::Middle);
    resp.on_hover_text("Drag to turn, scroll to come nearer");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_is_made_saved_and_shown() {
        let mut app = App::with(Doc::sample(), None);
        let ctx = egui::Context::default();
        assert!(app.kit_cmd("families", &ctx) && app.dlg == Dlg::Kit("Families"));
        for n in STARTS {
            app.add_start(n);
        }
        app.add_start("Table");
        assert!(app.doc.kit.families.len() == STARTS.len() + 1 && app.doc.kit.families.last().unwrap().name == "Table 2");
        // (one with another inside, and a door with a symbol)
        let f = app.doc.kit.families.last_mut().unwrap();
        f.forms.push(Form { body: Body::Nested("Shelves".into(), "900 wide".into(), [("Width".into(), "Width / 2".into())].into()), ..Default::default() });
        let door = app.doc.kit.families.iter_mut().find(|f| f.kind == Kind::Door).unwrap();
        door.plan = swing(door);
        for draw in [Draw::Rect("Width".into(), "90".into()), Draw::Circle("90".into())] {
            door.plan.push(Mark { draw, fill: Some([200, 0, 0]), dash: true, ..Default::default() });
        }
        // every family, page and shape draws, and looking at them changes nothing
        app.doc.families_follow();
        let was = app.doc.clone();
        for i in 0..app.doc.kit.families.len() {
            app.open_families(Some(i));
            for tab in 0..3 {
                for form in 0..app.doc.kit.families[i].forms.len() {
                    (app.kit.family.tab, app.kit.family.form, app.kit.family.mark) = (tab, form, form);
                    for _ in 0..2 {
                        let _ = ctx.run_pass(Default::default(), |ctx| app.dialogs(ctx));
                    }
                }
            }
        }
        assert!(app.doc == was && app.dlg == Dlg::Kit("Families"));
        // through a file
        let f = &app.doc.kit.families[1];
        assert!(&read_family(&serde_json::to_string(f).unwrap()).unwrap() == f);
        assert!(read_family("{}").is_err() && read_family("[1]").is_err());
        // into another project: with a placed one, and all of them with the types
        let mut e = app.doc.make(Kind::Furniture, app.doc.levels[0].id, Some("Table : 1600 x 800"));
        e.pts = vec![p2(0.0, 0.0)];
        let id = e.id;
        app.doc.elems.push(e);
        app.doc.families_follow();
        // (for pictures: the sample house with one of each in it)
        if let Ok(to) = std::env::var("BIMCRAFT_FAMILY_SAMPLE") {
            let mut d = app.doc.clone();
            for (i, (k, t)) in [(Kind::Furniture, "Shelves : 900 wide"), (Kind::SiteComp, "Bollard : 900 high"), (Kind::SiteComp, "Bench : Corner bench"), (Kind::Light, "Lamp : 600 wide")].into_iter().enumerate() {
                let mut e = d.make(k, d.levels[0].id, Some(t));
                e.pts = vec![p2(mm(-2500.0 + 2600.0 * i as f64), mm(-3000.0))];
                d.elems.push(e);
            }
            d.get_mut(id).unwrap().pts = vec![p2(mm(-2500.0), mm(-5200.0))];
            let all: Vec<(Id, Kind)> = d.elems.iter().map(|e| (e.id, e.kind)).collect();
            for (id, k) in all {
                match k {
                    Kind::Door => d.set_type(id, "Panel Door : 900 x 2100"),
                    Kind::Window => d.set_type(id, "Framed Window : 1200 x 1200"),
                    _ => {}
                }
            }
            d.families_follow();
            std::fs::write(to, serde_json::to_string(&d).unwrap()).unwrap();
        }
        let mut d = Doc::sample();
        let new = d.merge_elements(&app.doc, &|e| e.id == id);
        d.bring_families(&app.doc, Some(&new));
        d.families_follow();
        assert!(d.kit.families.len() == 1 && d.shape_faces(d.get(new[0]).unwrap()).is_some());
        d.take_types(&crate::extras::library(&app.doc));
        assert_eq!(d.kit.families.len(), app.doc.kit.families.len());
    }

    #[test]
    fn shapes_change_their_kind_and_still_build() {
        for feet in [false, true] {
            for k in 0..BODIES.len() {
                let mut f = start("Blank", feet);
                f.forms[0].body = other_body(&f.forms[0].body, k, feet);
                let n = f.values(0, &BTreeMap::new(), mm(200.0)).unwrap();
                let l = f.build(&n, &[]).unwrap_or_else(|e| panic!("{k}: {e}"));
                let img = picture(&l, [200, 100, 50], 0.6, 0.4, 1.0, 80, 80);
                assert!(img.pixels().iter().filter(|p| **p != field()).count() > 300, "{k}");
            }
        }
    }
}
