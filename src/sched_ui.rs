//! The table of a schedule on the screen, where values can be typed in, and the window that
//! chooses its columns, filters and sorting.
use crate::app::{App, Dlg};
use crate::model::*;
use crate::sched::*;
use crate::ui::*;
use eframe::egui::{self, pos2, vec2, Align2, FontId, Rect, RichText, Sense, Stroke};

/// A cell being changed.
#[derive(Clone, Debug, PartialEq)]
pub struct CellEdit {
    pub view: Id,
    /// the things its row stands for, and the place of its column among the schedule's
    pub ids: Vec<Id>,
    pub col: usize,
    pub text: String,
    /// what the cell said before
    pub was: String,
    /// just opened: the words are still to be fetched and marked
    pub fresh: bool,
}
/// What the settings window keeps while it is open.
#[derive(Clone, Debug, Default)]
pub struct Setup {
    pub tab: usize,
    /// a column worked out from others: which one (none for a new one), name, sum, what it measures
    pub calc: Option<(Option<usize>, String, String, String)>,
    pub wrong: String,
}
#[derive(Default)]
pub struct SchedState {
    pub edit: Option<CellEdit>,
    pub setup: Setup,
    /// why a value was refused, or what it did (and whether it was refused)
    pub note: (String, bool),
    /// what a new schedule lists when it is not a category of elements
    pub other: String,
}

const ROW: f32 = 27.0;
const VARIES: &str = "<varies>";
const MEASURES: [(&str, &str); 5] = [("number", "Number"), ("whole", "Whole number"), ("length", "Length"), ("area", "Area"), ("volume", "Volume")];
/// Ways a group's total row can read (its bits in `View::sched_group`), and their names.
const FOOTERS: [(u8, &str); 5] = [(0, "None"), (4 | 32 | 64, "Title, count and totals"), (4 | 32, "Title and totals"), (4 | 64, "Count and totals"), (4, "Totals only")];

impl App {
    pub fn schedule_table(&mut self, ui: &mut egui::Ui, v: &View) {
        let t = self.doc.sched_table(v);
        let mut full = v.clone();
        self.doc.give_columns(&mut full);
        if self.sched.edit.as_ref().is_some_and(|e| e.view != v.id) {
            self.sched.edit = None;
            self.sched.note = Default::default();
        }
        let of_elements = matches!(v.sched_of.as_str(), "" | "category") && !v.sheet_list;
        egui::Frame::NONE.inner_margin(12.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&v.name).strong().size(16.0));
                ui.add_space(12.0);
                if !v.takeoff && ui.button("Fields, Filters and Sorting").on_hover_text("Choose the columns, which rows are listed, and how they are sorted and grouped").clicked() {
                    self.sched.setup = Default::default();
                    self.dlg = Dlg::Sched;
                }
                if of_elements && !v.takeoff {
                    let one = self.sel.iter().any(|i| self.doc.get(*i).is_some());
                    if ui.add_enabled(one, egui::Button::new("Show in Plan")).on_hover_text("Opens the floor plan with this row's elements selected").clicked() {
                        self.show_row_in_plan();
                    }
                }
                if ui.button("Export as CSV Table").clicked() {
                    self.cmd("export_csv", ui.ctx());
                }
            });
            ui.add_space(2.0);
            let (note, bad) = self.sched.note.clone();
            if !note.is_empty() {
                ui.label(RichText::new(note).color(if bad { pick(0xB3261E, 0xFFB4AB) } else { grey_text() }));
            } else if !v.takeoff && !t.rows.is_empty() {
                ui.label(RichText::new("Click a cell to change the model. Grey values follow from the model and can't be typed over.").color(grey_text()));
            }
            ui.add_space(4.0);
            if t.head.is_empty() {
                ui.label(RichText::new("This schedule has no columns. Add some with Fields, Filters and Sorting.").color(grey_text()));
                return;
            }
            self.paint_table(ui, &full, &t);
        });
    }

    fn paint_table(&mut self, ui: &mut egui::Ui, v: &View, t: &SchedTable) {
        let font = FontId::proportional(13.5);
        // wide enough for the longest words of each column, within reason
        let widths: Vec<f32> = (0..t.head.len())
            .map(|c| {
                let longest = t.rows.iter().filter(|r| r.part == RowPart::Row).map(|r| r.cells[c].as_str()).max_by_key(|s| s.chars().count()).unwrap_or("");
                let wide = |s: &str| ui.ctx().fonts_mut(|f| s.chars().map(|ch| f.glyph_width(&font, ch)).sum::<f32>());
                (wide(longest).max(wide(&t.head[c])) + 26.0).clamp(84.0, 380.0)
            })
            .collect();
        let total: f32 = widths.iter().sum();
        let titles: Vec<&Vec<String>> = v.sched_heads.iter().filter(|l| l.len() == t.head.len()).collect();
        let top = ROW * (titles.len() + 1) as f32;
        let elements = matches!(v.sched_of.as_str(), "" | "category") && !v.sheet_list;
        // (row, column) clicked, and where to go after a value is entered
        let mut clicked: Option<(usize, usize)> = None;
        egui::ScrollArea::both().auto_shrink([false, false]).id_salt(("sched", v.id)).show_viewport(ui, |ui, seen| {
            let (all, _) = ui.allocate_exact_size(vec2(total, top + ROW * t.rows.len() as f32 + 8.0), Sense::hover());
            let from = ((seen.min.y / ROW).floor().max(0.0)) as usize;
            let to = (from + (seen.height() / ROW).ceil() as usize + 1).min(t.rows.len());
            let paint = ui.painter().clone();
            let line = Stroke::new(1.0, pick(0xD5D5D5, 0x4A5465));
            let mut edit_at: Option<(Rect, usize, usize)> = None;
            for (i, r) in t.rows.iter().enumerate().take(to).skip(from) {
                let y = all.top() + top + ROW * i as f32;
                let row = Rect::from_min_size(pos2(all.left(), y), vec2(total, ROW));
                let chosen = elements && !r.ids.is_empty() && r.ids.iter().all(|id| self.sel.contains(id));
                let fill = match r.part {
                    _ if chosen => selected(),
                    RowPart::Heading => c2(),
                    RowPart::Total => c1(),
                    _ if i % 2 == 1 => pick(0xF7F8FA, 0x38414F),
                    _ => field(),
                };
                paint.rect_filled(row, 0.0, fill);
                paint.hline(row.x_range(), row.bottom(), line);
                let mut x = row.left();
                for (c, w) in widths.iter().enumerate() {
                    let cell = Rect::from_min_size(pos2(x, y), vec2(*w, ROW));
                    x += w;
                    let words = &r.cells[c];
                    if r.part != RowPart::Row {
                        if !words.is_empty() {
                            // (a group's name may run over the empty cells beside it)
                            let room = if c == 0 && r.cells[1..].iter().all(|s| s.is_empty()) { row } else { cell };
                            paint.with_clip_rect(room.intersect(ui.clip_rect())).text(pos2(cell.left() + 8.0, cell.center().y), Align2::LEFT_CENTER, words, font.clone(), ink());
                            ui.interact(cell, ui.id().with((i, c)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, words));
                        }
                        continue;
                    }
                    let at = t.cols.get(c).copied().unwrap_or(0);
                    let kind = match (v.sched_cols.get(at), r.ids.first()) {
                        (Some(col), Some(id)) if !v.takeoff => self.doc.cell_kind(v, &col.what, *id),
                        _ => CellKind::Fixed(""),
                    };
                    let open = !matches!(kind, CellKind::Fixed(_));
                    let resp = ui.interact(cell, ui.id().with((i, c)), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(if open { egui::WidgetType::Button } else { egui::WidgetType::Label }, true, format!("{}: {}", t.head[c], words)));
                    if self.sched.edit.as_ref().is_some_and(|e| e.ids == r.ids && e.col == at) && edit_at.is_none() {
                        edit_at = Some((cell, i, c));
                        continue;
                    }
                    if resp.hovered() && open {
                        paint.rect_stroke(cell.shrink(1.0), 2.0, Stroke::new(1.0, halo()), egui::StrokeKind::Middle);
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
                    }
                    paint.with_clip_rect(cell.shrink2(vec2(4.0, 0.0)).intersect(ui.clip_rect())).text(pos2(cell.left() + 8.0, cell.center().y), Align2::LEFT_CENTER, words, font.clone(), if open { ink() } else { grey_text() });
                    if resp.clicked() {
                        clicked = Some((i, c));
                    }
                }
            }
            let mut x = all.left();
            for w in &widths {
                x += w;
                paint.vline(x, egui::Rangef::new(all.top(), all.top() + top + ROW * t.rows.len() as f32), line);
            }
            if let Some((cell, i, c)) = edit_at {
                self.edit_cell(ui, v, t, cell, (i, c));
            } else if self.sched.edit.as_ref().is_some_and(|e| !t.rows.iter().any(|r| r.ids == e.ids)) {
                // (the row went out of the list, through a filter for instance)
                self.sched.edit = None;
            }
            // the headings stay at the top
            let head = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(ui.clip_rect());
            let y = ui.clip_rect().top().max(all.top());
            head.rect_filled(Rect::from_min_size(pos2(all.left(), y), vec2(total, top)), 0.0, c2());
            for (n, words) in titles.into_iter().chain([&t.head]).enumerate() {
                let mut x = all.left();
                for (c, w) in widths.iter().enumerate() {
                    let cell = Rect::from_min_size(pos2(x, y + ROW * n as f32), vec2(*w, ROW));
                    head.with_clip_rect(cell.intersect(ui.clip_rect())).text(pos2(cell.left() + 8.0, cell.center().y), Align2::LEFT_CENTER, &words[c], font.clone(), ink());
                    head.vline(cell.right(), cell.y_range(), Stroke::new(1.0, c3()));
                    x += w;
                }
            }
            head.hline(all.left()..=all.left() + total, y + top, Stroke::new(1.0, c4()));
        });
        if t.rows.is_empty() {
            ui.label(RichText::new(if v.sched_filters.is_empty() { "Nothing to list yet. Rows appear here as soon as something is placed." } else { "Nothing passes the filters of this schedule." }).color(grey_text()));
        }
        if let Some((i, c)) = clicked {
            // what was being typed elsewhere is entered first
            if let Some(e) = self.sched.edit.clone() {
                if !self.enter_cell(v, &e) {
                    return;
                }
            }
            let r = &t.rows[i];
            if elements {
                self.sel = r.ids.iter().copied().filter(|id| self.doc.get(*id).is_some()).collect();
            }
            self.open_cell(v, t, i, c);
        }
    }

    /// Starts changing a cell, or says why it can't be changed.
    fn open_cell(&mut self, v: &View, t: &SchedTable, i: usize, c: usize) {
        self.sched.edit = None;
        let (Some(at), Some(r)) = (t.cols.get(c).copied(), t.rows.get(i)) else { return };
        let (Some(col), Some(id)) = (v.sched_cols.get(at), r.ids.first()) else { return };
        match self.doc.cell_kind(v, &col.what, *id) {
            CellKind::Fixed(why) => self.sched.note = (why.into(), false),
            _ => {
                self.sched.note = Default::default();
                self.sched.edit = Some(CellEdit { view: v.id, ids: r.ids.clone(), col: at, text: String::new(), was: String::new(), fresh: true });
            }
        }
    }

    /// The field, or the list of choices, in place of the cell being changed.
    fn edit_cell(&mut self, ui: &mut egui::Ui, v: &View, t: &SchedTable, cell: Rect, (i, c): (usize, usize)) {
        let Some(mut e) = self.sched.edit.clone() else { return };
        let what = v.sched_cols.get(e.col).map(|c| c.what.clone()).unwrap_or_default();
        let id = e.ids.first().copied().unwrap_or(0);
        let first = e.fresh;
        if first {
            e.was = t.rows[i].cells[c].clone();
            e.text = if e.was == VARIES { String::new() } else { e.was.clone() };
            e.fresh = false;
        }
        if let CellKind::Pick(list) = self.doc.cell_kind(v, &what, id) {
            // (a type is chosen by its whole name, of which the cell may show a part)
            let now = if what == "type" { self.doc.get(id).map(|x| x.ty.clone()).unwrap_or_default() } else { e.was.clone() };
            ui.painter().rect_filled(cell, 0.0, field());
            ui.painter().rect_stroke(cell.shrink(1.0), 2.0, Stroke::new(2.0, focus()), egui::StrokeKind::Middle);
            ui.painter().with_clip_rect(cell.shrink2(vec2(4.0, 0.0))).text(pos2(cell.left() + 8.0, cell.center().y), Align2::LEFT_CENTER, &e.was, FontId::proportional(13.5), ink());
            let mut chosen: Option<String> = None;
            let below = ui.ctx().content_rect().bottom() - cell.bottom();
            let high = (list.len() as f32 * 26.0 + 16.0).min(320.0);
            let at = if below < high + 40.0 { pos2(cell.left(), cell.top() - high - 8.0) } else { cell.left_bottom() };
            let area = egui::Area::new(egui::Id::new("sched_pick")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(cell.width().max(160.0));
                    egui::ScrollArea::vertical().max_height(high).show(ui, |ui| {
                        ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                            for n in &list {
                                let resp = ui.selectable_label(*n == now, n);
                                if *n == now && first {
                                    resp.scroll_to_me(Some(egui::Align::Center));
                                }
                                if resp.clicked() {
                                    chosen = Some(n.clone());
                                }
                            }
                        });
                    });
                });
            });
            let outside = !first && ui.input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p)));
            if let Some(n) = chosen {
                e.text = n;
                // (the same choice again changes nothing)
                e.was = now;
                self.enter_cell(v, &e);
                self.sched.edit = None;
            } else if outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.sched.edit = None;
            } else {
                self.sched.edit = Some(e);
            }
            return;
        }
        let name = egui::Id::new(("sched_cell", v.id));
        let out = ui.scope_builder(egui::UiBuilder::new().max_rect(cell.shrink(1.0)), |ui| egui::TextEdit::singleline(&mut e.text).id(name).desired_width(cell.width() - 10.0).margin(vec2(5.0, 4.0)).font(FontId::proportional(13.5)).show(ui)).inner;
        if first {
            out.response.request_focus();
            let mut s = out.state;
            s.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(e.text.chars().count()))));
            s.store(ui.ctx(), name);
        }
        self.sched.edit = Some(e.clone());
        if first || !out.response.lost_focus() {
            return;
        }
        let (enter, tab, esc, back) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Tab), i.key_pressed(egui::Key::Escape), i.modifiers.shift));
        if esc {
            self.sched.edit = None;
            return;
        }
        if !self.enter_cell(v, &e) {
            // refused: stay, with the words as they were typed
            out.response.request_focus();
            return;
        }
        self.sched.edit = None;
        // Enter goes to the same column of the next row, Tab to the next cell of this one
        if enter {
            if let Some(n) = (i + 1..t.rows.len()).find(|n| !t.rows[*n].ids.is_empty()) {
                self.go_on(v, t, n, c);
            }
        } else if tab {
            let free = |n: &usize| t.cols.get(*n).and_then(|a| v.sched_cols.get(*a)).is_some_and(|k| !matches!(self.doc.cell_kind(v, &k.what, id), CellKind::Fixed(_) | CellKind::Pick(_)));
            let next = if back { (0..c).rev().find(free) } else { (c + 1..t.head.len()).find(free) };
            if let Some(n) = next {
                self.go_on(v, t, i, n);
            }
        }
    }
    /// On to another cell, with the word about the last change still there.
    fn go_on(&mut self, v: &View, t: &SchedTable, i: usize, c: usize) {
        let note = std::mem::take(&mut self.sched.note);
        self.open_cell(v, t, i, c);
        if self.sched.edit.is_some() {
            self.sched.note = note;
        }
    }

    /// Writes what was typed to the model, as one step back. False when it was refused.
    pub fn enter_cell(&mut self, v: &View, e: &CellEdit) -> bool {
        if e.text.trim() == e.was.trim() || (e.was == VARIES && e.text.trim().is_empty()) {
            self.sched.note = Default::default();
            return true;
        }
        let Some(what) = v.sched_cols.get(e.col).map(|c| c.what.clone()) else { return true };
        let mut d = self.doc.clone();
        match d.set_cell(v, &what, &e.ids, &e.text) {
            Ok(word) => {
                if d != self.doc {
                    self.push_undo();
                    self.doc = d;
                }
                self.status = word.clone();
                self.sched.note = (word, false);
                true
            }
            Err(why) => {
                self.status = why.clone();
                self.sched.note = (why, true);
                false
            }
        }
    }

    fn show_row_in_plan(&mut self) {
        let ids = self.sel.clone();
        let level = ids.iter().filter_map(|i| self.doc.get(*i)).map(|e| e.host.and_then(|h| self.doc.get(h)).map(|h| h.level).unwrap_or(e.level)).next();
        let plan = self.doc.views.iter().find(|v| v.kind == ViewKind::Plan && Some(v.level) == level).map(|v| v.id);
        match plan {
            Some(p) => {
                self.open_view(p);
                self.sel = ids;
                self.status = format!("Selected {} element(s) from the schedule.", self.sel.len());
            }
            None => self.sched.note = ("There is no floor plan of that level yet.".into(), false),
        }
    }

    // ---------- settings ----------
    /// The window for the columns, filters and sorting of the schedule in front.
    pub fn sched_setup(&mut self, ui: &mut egui::Ui) {
        let mut v = self.av();
        if v.kind != ViewKind::Schedule || v.takeoff {
            ui.label("Open a schedule first.");
            return;
        }
        self.doc.give_columns(&mut v);
        let was = v.clone();
        ui.set_width(790.0);
        ui.horizontal(|ui| {
            for (i, n) in ["Fields", "Filters", "Sorting and Grouping"].into_iter().enumerate() {
                ui.selectable_value(&mut self.sched.setup.tab, i, n);
            }
        });
        ui.separator();
        // (as high on every page, so that the window stays where it is)
        ui.vertical(|ui| {
            ui.set_min_height(425.0);
            match self.sched.setup.tab {
                0 => self.setup_fields(ui, &mut v),
                1 => setup_filters(ui, &mut v),
                _ => setup_sorting(ui, &mut v),
            }
        });
        if v != was {
            self.sched.edit = None;
            if let Some(x) = self.doc.view_mut(v.id) {
                *x = v;
            }
        }
    }

    fn setup_fields(&mut self, ui: &mut egui::Ui, v: &mut View) {
        let fields = self.doc.sched_fields(v);
        let mut put: Option<Vec<(Option<usize>, SchedCol)>> = None;
        let same = |v: &View| -> Vec<(Option<usize>, SchedCol)> { v.sched_cols.iter().cloned().enumerate().map(|(i, c)| (Some(i), c)).collect() };
        ui.allocate_ui_with_layout(vec2(790.0, 360.0), egui::Layout::left_to_right(egui::Align::TOP), |ui| {
            ui.vertical(|ui| {
                ui.set_width(190.0);
                ui.label(RichText::new("Click to add").strong());
                egui::ScrollArea::vertical().id_salt("sched_add").max_height(330.0).auto_shrink([false, false]).show(ui, |ui| {
                    for (what, name) in fields.iter().filter(|f| !v.sched_cols.iter().any(|c| c.what == f.0)) {
                        if ui.add_sized([170.0, 24.0], egui::Button::new(format!("+ {}", name))).clicked() {
                            let mut l = same(v);
                            l.push((None, SchedCol { head: name.clone(), what: what.clone(), ..Default::default() }));
                            put = Some(l);
                        }
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.label(RichText::new("Columns, from left to right").strong());
                egui::ScrollArea::vertical().id_salt("sched_cols").max_height(330.0).auto_shrink([false, false]).show(ui, |ui| {
                    egui::Grid::new("sched_cols_grid").num_columns(5).spacing([10.0, 6.0]).show(ui, |ui| {
                        for h in ["Heading", "Shows", "Add up", "Hide", ""] {
                            ui.label(RichText::new(h).color(grey_text()));
                        }
                        ui.end_row();
                        let n = v.sched_cols.len();
                        for i in 0..n {
                            let mut c = v.sched_cols[i].clone();
                            ui.add_sized([150.0, 22.0], egui::TextEdit::singleline(&mut c.head).vertical_align(egui::Align::Center));
                            let shows = match fields.iter().find(|f| f.0 == c.what) {
                                Some(f) => f.1.clone(),
                                None if c.what == "formula" => "Calculated".into(),
                                None => "From the file".into(),
                            };
                            ui.label(shows);
                            ui.add_enabled_ui(!c.measures().is_empty() && c.what != "count", |ui| ui.checkbox(&mut c.total, "").on_hover_text("Adds this column up in total rows and shared rows"));
                            ui.checkbox(&mut c.hidden, "").on_hover_text("Not shown, but still there to sort and filter by");
                            ui.horizontal(|ui| {
                                let mut l = same(v);
                                if ui.add_enabled(i > 0, egui::Button::new("Up").small()).clicked() {
                                    l.swap(i, i - 1);
                                    put = Some(l);
                                } else if ui.add_enabled(i + 1 < n, egui::Button::new("Down").small()).clicked() {
                                    l.swap(i, i + 1);
                                    put = Some(l);
                                } else if c.formula.is_some() && ui.small_button("Edit").clicked() {
                                    self.sched.setup.calc = Some((Some(i), c.head.clone(), c.formula.as_ref().map(|f| f.words(&v.sched_cols)).unwrap_or_default(), c.measure.clone()));
                                    self.sched.setup.wrong.clear();
                                } else if ui.small_button("Remove").clicked() {
                                    l.remove(i);
                                    put = Some(l);
                                }
                            });
                            ui.end_row();
                            if c != v.sched_cols[i] && put.is_none() {
                                let mut l = same(v);
                                l[i].1 = c;
                                put = Some(l);
                            }
                        }
                    });
                });
            });
        });
        if let Some(l) = put {
            if l.len() != v.sched_cols.len() || l.iter().enumerate().any(|(i, x)| x.0 != Some(i)) {
                // (its place may have changed)
                self.sched.setup.calc = None;
            }
            v.arrange_columns(l);
        }
        ui.separator();
        let Some((at, mut name, mut text, mut measure)) = self.sched.setup.calc.clone() else {
            if ui.button("Add a Calculated Column").clicked() {
                self.sched.setup.calc = Some((None, "Calculated".into(), String::new(), "number".into()));
                self.sched.setup.wrong.clear();
            }
            return;
        };
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label("Heading");
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(120.0));
            ui.label("=");
            ui.add(egui::TextEdit::singleline(&mut text).desired_width(220.0).hint_text("[Width] * [Height]"));
            ui.label("as");
            egui::ComboBox::from_id_salt("calc_as").width(110.0).selected_text(MEASURES.iter().find(|m| m.0 == measure).map(|m| m.1).unwrap_or("Number")).show_ui(ui, |ui| {
                for (m, n) in MEASURES {
                    ui.selectable_value(&mut measure, m.into(), n);
                }
            });
            if ui.button("OK").clicked() {
                match Formula::read(&text, &v.sched_cols) {
                    Ok(f) => {
                        let c = SchedCol { head: name.clone(), what: "formula".into(), formula: Some(f), measure: measure.clone(), ..Default::default() };
                        match at.and_then(|i| v.sched_cols.get_mut(i)) {
                            Some(x) => *x = SchedCol { hidden: x.hidden, total: x.total, ..c },
                            None => {
                                let mut l = same(v);
                                l.push((None, c));
                                v.arrange_columns(l);
                            }
                        }
                        close = true;
                    }
                    Err(why) => self.sched.setup.wrong = why,
                }
            }
            if ui.button("Cancel").clicked() {
                close = true;
            }
        });
        if !self.sched.setup.wrong.is_empty() {
            ui.label(RichText::new(&self.sched.setup.wrong).color(pick(0xB3261E, 0xFFB4AB)));
        } else {
            ui.label(RichText::new("Use the headings of other columns with + - * / and brackets. round( ), roundup( ) and rounddown( ) work too.").color(grey_text()));
        }
        self.sched.setup.calc = if close { None } else { Some((at, name, text, measure)) };
    }
}

fn column_box(ui: &mut egui::Ui, salt: (&str, usize), cols: &[SchedCol], none: Option<&str>, at: &mut Option<usize>) {
    let name = |c: &SchedCol| if c.head.trim().is_empty() { "(no heading)".to_string() } else { c.head.clone() };
    egui::ComboBox::from_id_salt(salt).width(170.0).selected_text(at.and_then(|i| cols.get(i)).map(name).unwrap_or_else(|| none.unwrap_or("").into())).show_ui(ui, |ui| {
        if let Some(n) = none {
            ui.selectable_value(at, None, n);
        }
        for (i, c) in cols.iter().enumerate() {
            ui.selectable_value(at, Some(i), name(c));
        }
    });
}

fn setup_filters(ui: &mut egui::Ui, v: &mut View) {
    if v.sched_filters.is_empty() {
        ui.label("Everything is listed. Add a filter to list only some rows.");
    } else {
        ui.label("Only rows that pass all of these are listed:");
    }
    ui.add_space(6.0);
    let mut drop = None;
    let cols = v.sched_cols.clone();
    egui::Grid::new("sched_filters").num_columns(4).spacing([10.0, 8.0]).show(ui, |ui| {
        for (i, f) in v.sched_filters.iter_mut().enumerate() {
            let mut at = Some(f.col);
            column_box(ui, ("filter_col", i), &cols, None, &mut at);
            f.col = at.unwrap_or(0);
            egui::ComboBox::from_id_salt(("filter_how", i)).width(160.0).selected_text(HOWS.iter().find(|h| h.0 == f.how).map(|h| h.1).unwrap_or("")).show_ui(ui, |ui| {
                for (h, n) in HOWS {
                    ui.selectable_value(&mut f.how, h.to_string(), n);
                }
            });
            ui.add_enabled_ui(!matches!(f.how.as_str(), "filled" | "empty"), |ui| ui.add_sized([180.0, 22.0], egui::TextEdit::singleline(&mut f.text).vertical_align(egui::Align::Center).hint_text("value")));
            if ui.button("Remove").clicked() {
                drop = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = drop {
        v.sched_filters.remove(i);
    }
    ui.add_space(6.0);
    if ui.add_enabled(v.sched_filters.len() < FILTERS_MOST && !cols.is_empty(), egui::Button::new("Add a Filter")).clicked() {
        v.sched_filters.push(SchedFilter { col: 0, how: "contains".into(), text: String::new() });
    }
}

fn setup_sorting(ui: &mut egui::Ui, v: &mut View) {
    let cols = v.sched_cols.clone();
    v.sched_group.resize(v.sched_sort.len(), 0);
    egui::Grid::new("sched_sorting").num_columns(6).spacing([10.0, 8.0]).show(ui, |ui| {
        for h in ["", "Column", "Order", "Group name above", "Row below each group", "Empty row between"] {
            ui.label(RichText::new(h).color(grey_text()));
        }
        ui.end_row();
        for i in 0..(v.sched_sort.len() + 1).min(SORTS_MOST) {
            ui.label(if i == 0 { "Sort by" } else { "Then by" });
            let now = v.sched_sort.get(i).copied();
            let mut at = now;
            column_box(ui, ("sort_col", i), &cols, Some("(none)"), &mut at);
            match (now, at) {
                (Some(_), None) => {
                    v.sched_sort.remove(i);
                    v.sched_group.remove(i);
                }
                (None, Some(c)) => {
                    v.sched_sort.push(c);
                    v.sched_group.push(0);
                }
                (Some(_), Some(c)) => v.sched_sort[i] = c,
                _ => {}
            }
            if let Some(g) = v.sched_group.get_mut(i) {
                let has = |g: u8, b: u8| g & b != 0;
                egui::ComboBox::from_id_salt(("sort_way", i)).width(110.0).selected_text(if has(*g, 1) { "Descending" } else { "Ascending" }).show_ui(ui, |ui| {
                    for (d, n) in [(0, "Ascending"), (1, "Descending")] {
                        if ui.selectable_label(*g & 1 == d, n).clicked() {
                            *g = (*g & !1) | d;
                        }
                    }
                });
                let mut on = has(*g, 2);
                ui.checkbox(&mut on, "");
                *g = (*g & !2) | if on { 2 } else { 0 };
                let foot = if has(*g, 4) { *g & (4 | 32 | 64) } else { 0 };
                egui::ComboBox::from_id_salt(("sort_foot", i)).width(170.0).selected_text(FOOTERS.iter().find(|f| f.0 == foot).map(|f| f.1).unwrap_or("None")).show_ui(ui, |ui| {
                    for (b, n) in FOOTERS {
                        if ui.selectable_label(foot == b, n).clicked() {
                            *g = (*g & !(4 | 32 | 64)) | b;
                        }
                    }
                });
                let mut on = has(*g, 16);
                ui.checkbox(&mut on, "");
                *g = (*g & !16) | if on { 16 } else { 0 };
            }
            ui.end_row();
        }
    });
    ui.add_space(8.0);
    let mut each = !v.sched_fold;
    ui.checkbox(&mut each, "Give every element its own row").on_hover_text("Off: elements that agree in all the sorting columns share one row");
    v.sched_fold = !each;
    let mut on = v.sched_total.is_some();
    ui.checkbox(&mut on, "Grand total at the end");
    if on != v.sched_total.is_some() {
        v.sched_total = on.then(|| ("Grand total".into(), true));
    }
    if let Some((title, count)) = &mut v.sched_total {
        ui.horizontal(|ui| {
            ui.add_space(22.0);
            ui.label("Title");
            ui.add(egui::TextEdit::singleline(title).desired_width(160.0));
            ui.checkbox(count, "With the count");
        });
    }
    if v.sched_total.is_some() || v.sched_group.iter().any(|g| g & 4 != 0) {
        ui.label(RichText::new("Totals appear under the columns marked \"Add up\" in Fields.").color(grey_text()));
    }
}

/// Lists a new schedule can be made of besides the categories of elements.
pub const OTHER_LISTS: [(&str, &str); 4] = [("levels", "Levels"), ("grids", "Grids"), ("sheets", "Sheets"), ("views", "Views")];
impl App {
    /// A new schedule of one of those lists, with all it can show.
    pub fn new_list(&mut self, of: &str, name: String) -> View {
        let mut v = View { id: self.doc.new_id(), kind: ViewKind::Schedule, name, scale: 1.0, sched_of: of.into(), ..Default::default() };
        v.sched_cols = self.doc.sched_fields(&v).into_iter().filter(|f| f.0 != "count").map(|(what, head)| SchedCol { head, what, ..Default::default() }).collect();
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_entered_in_a_cell_is_one_step_back() {
        let mut app = App::with(Doc::sample(), None);
        let mut v = app.doc.views.iter().find(|v| v.name == "Door Schedule").unwrap().clone();
        app.doc.give_columns(&mut v);
        let t = app.doc.sched_table(&v);
        let (ids, was) = (t.rows[0].ids.clone(), t.rows[0].cells[0].clone());
        let edit = |text: &str| CellEdit { view: v.id, ids: ids.clone(), col: 0, text: text.into(), was: was.clone(), fresh: false };
        let steps = app.undo.len();
        assert!(app.enter_cell(&v, &edit("Z9")) && app.undo.len() == steps + 1 && app.doc.get(ids[0]).unwrap().mark == "Z9");
        app.do_undo();
        assert_eq!(app.doc.get(ids[0]).unwrap().mark, was);
        // the same words again are no step, a refused value neither
        let steps = app.undo.len();
        assert!(app.enter_cell(&v, &edit(&was)) && app.undo.len() == steps);
        let wide = CellEdit { col: 3, text: "wide".into(), ..edit("") };
        assert!(!app.enter_cell(&v, &wide) && app.undo.len() == steps && app.sched.note.1);
        // a list of levels, and the way from a row to the plan
        let l = app.new_list("levels", "Level Schedule".into());
        assert!(app.doc.sched_table(&l).rows.len() == app.doc.levels.len() && l.sched_cols.len() == 2);
        app.sel = ids.clone();
        app.show_row_in_plan();
        assert!(app.av().kind == ViewKind::Plan && app.sel == ids);
    }
}
