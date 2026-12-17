//! Schedules that can be changed: which columns a schedule can show, what may be typed into a
//! cell and what that does to the model, filters by number, and columns worked out from others.
use crate::model::*;
use crate::units::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum RowPart {
    #[default]
    Row,
    /// the name of a group above its rows
    Heading,
    Total,
    Blank,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct SchedRow {
    pub cells: Vec<String>,
    /// The things the row stands for: elements, or whatever else the schedule lists (areas and
    /// groups by their place in the project's list). None for headings and totals.
    pub ids: Vec<Id>,
    pub part: RowPart,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct SchedTable {
    pub head: Vec<String>,
    /// For each column shown, its place among the schedule's columns.
    pub cols: Vec<usize>,
    pub rows: Vec<SchedRow>,
}

/// What can be typed into a cell.
#[derive(Clone, PartialEq, Debug)]
pub enum CellKind {
    /// Nothing, and why.
    Fixed(&'static str),
    Words,
    Length,
    Number,
    Pick(Vec<String>),
}

const WORKED_OUT: &str = "This value is worked out from the model. Change the model to change it.";
const LINKED: &str = "This comes from a linked file, so it can only be changed there.";
/// Values the tools keep for themselves.
const QUIET: &[&str] = &["Cut by", "Joined", "Not Joined", "In Parts", "Link", "Picture", "Profile Points", "Copied From"];
/// Ways to compare in a filter: what is kept, and how it reads.
pub const HOWS: [(&str, &str); 14] = [
    ("equal", "equals"),
    ("not equal", "does not equal"),
    ("greater", "is greater than"),
    ("at least", "is at least"),
    ("less", "is less than"),
    ("at most", "is at most"),
    ("contains", "contains"),
    ("not contains", "does not contain"),
    ("begins", "begins with"),
    ("not begins", "does not begin with"),
    ("ends", "ends with"),
    ("not ends", "does not end with"),
    ("filled", "has a value"),
    ("empty", "has no value"),
];
/// The most filters and sorting levels a schedule can have here (numbers chosen, not read from
/// the original).
pub const FILTERS_MOST: usize = 8;
pub const SORTS_MOST: usize = 4;

fn col(head: &str, what: &str) -> SchedCol {
    SchedCol { head: head.into(), what: what.into(), ..Default::default() }
}

impl SchedCol {
    /// What the column's numbers measure; empty when it holds words.
    pub fn measures(&self) -> &str {
        match self.what.as_str() {
            "formula" => &self.measure,
            "count" | "risers" => "whole",
            "area" => "area",
            "volume" => "volume",
            "width" | "height" | "length" | "perimeter" | "thickness" | "sill height" | "head height" | "top elevation" | "elevation" | "riser height" | "tread depth" | "offset" => "length",
            w if w.starts_with('@') => "number",
            _ => "",
        }
    }
}

impl Doc {
    /// Gives a schedule without columns of its own the ones it shows by default, so that they
    /// can be changed. (A material takeoff keeps its fixed table.)
    pub fn give_columns(&self, v: &mut View) {
        if !v.sched_cols.is_empty() || v.takeoff {
            return;
        }
        if v.sheet_list {
            v.sched_of = "sheets".into();
            v.sched_cols = vec![col("Sheet Number", "number"), col("Sheet Name", "name")];
            return;
        }
        let Some(k) = v.sched_kind else { return };
        let list: &[(&str, &str)] = match k {
            Kind::Wall | Kind::CurtainWall => &[("Type", "type"), ("Level", "level"), ("Length", "length"), ("Height", "height"), ("Width", "width"), ("Area", "area"), ("Volume", "volume")],
            Kind::Door | Kind::Window => &[("Mark", "mark"), ("Type", "type"), ("Level", "level"), ("Width", "width"), ("Height", "height"), ("Sill Height", "sill height"), ("Comments", "comments")],
            Kind::Room => &[("Number", "number"), ("Name", "name"), ("Level", "level"), ("Area", "area"), ("Perimeter", "perimeter"), ("Volume", "volume")],
            Kind::Floor | Kind::Roof | Kind::Ceiling | Kind::Topo => &[("Type", "type"), ("Level", "level"), ("Area", "area"), ("Thickness", "thickness"), ("Perimeter", "perimeter"), ("Volume", "volume")],
            Kind::Stair => &[("Type", "type"), ("Level", "level"), ("Risers", "risers"), ("Riser Height", "riser height"), ("Tread Depth", "tread depth"), ("Width", "width")],
            _ if k.geo() == Geo::Line => &[("Type", "type"), ("Level", "level"), ("Mark", "mark"), ("Length", "length"), ("Size", "size"), ("Comments", "comments")],
            _ => &[("Type", "type"), ("Level", "level"), ("Mark", "mark"), ("Comments", "comments")],
        };
        v.sched_cols = list.iter().map(|(h, w)| col(h, w)).collect();
    }

    /// Values schedules show beside the ones in `table_by_columns`: the words, and the number
    /// where it is one. Nothing for a value this element does not have.
    pub fn own_value(&self, e: &Element, what: &str) -> Option<(String, Option<f64>)> {
        let u = self.units;
        let len = |x: f64| Some((fmt_len(x, u), Some(x)));
        match what {
            "volume" => {
                let x = self.volume(e);
                Some((fmt_vol(x, u), Some(x)))
            }
            "thickness" => len(e.h),
            // (a window carries its sill apart, a door stands that much above its level)
            "sill height" => len(if e.kind == Kind::Door { e.off } else { e.d }),
            "offset" => len(e.off),
            "size" => Some((format!("{} x {}", fmt_len(e.w, u), fmt_len(e.h, u)), None)),
            "risers" | "riser height" | "tread depth" if e.kind == Kind::Stair => {
                let c = self.stair_calc(e);
                match what {
                    "risers" => Some((format!("{}", c.n), Some(c.n as f64))),
                    "riser height" => len(c.riser),
                    _ => len(c.tread),
                }
            }
            "phase" => Some(((e.phase as usize).checked_sub(1).and_then(|i| self.phases.get(i)).cloned().unwrap_or_default(), None)),
            "element id" => Some((format!("{}", e.id), None)),
            w => w.strip_prefix('@').map(|n| match self.family_value(e, n) {
                Some((t, x)) => (t, Some(x)),
                None => (e.prop(n).to_string(), e.prop(n).trim().parse().ok()),
            }),
        }
    }

    /// The columns a schedule can show: which value, and what it is called.
    pub fn sched_fields(&self, v: &View) -> Vec<(String, String)> {
        let plain = |l: &[(&str, &str)]| -> Vec<(String, String)> { l.iter().map(|(w, n)| (w.to_string(), n.to_string())).collect() };
        match if v.sheet_list { "sheets" } else { v.sched_of.as_str() } {
            "sheets" => return plain(&[("number", "Sheet Number"), ("name", "Sheet Name"), ("count", "Count")]),
            "levels" => return plain(&[("name", "Name"), ("elevation", "Elevation"), ("count", "Count")]),
            "grids" => return plain(&[("name", "Name"), ("length", "Length"), ("count", "Count")]),
            "views" => return plain(&[("name", "View Name"), ("level", "Associated Level"), ("scale", "Scale  1 :"), ("detail", "Detail Level"), ("sheet number", "Sheet Number"), ("sheet name", "Sheet Name"), ("phase", "Phase"), ("count", "Count")]),
            "areas" | "spaces" => return plain(&[("number", "Number"), ("name", "Name"), ("level", "Level"), ("area", "Area"), ("perimeter", "Perimeter"), ("count", "Count")]),
            "groups" => return plain(&[("type", "Type"), ("family and type", "Family and Type"), ("level", "Level"), ("count", "Count")]),
            _ => {}
        }
        let mut out = match v.sched_kind {
            Some(Kind::Room) => plain(&[("number", "Number"), ("name", "Name"), ("level", "Level"), ("area", "Area"), ("perimeter", "Perimeter"), ("volume", "Volume"), ("comments", "Comments"), ("count", "Count")]),
            k => {
                let mut l = plain(&[("type", "Type"), ("family", "Family"), ("family and type", "Family and Type"), ("level", "Level"), ("mark", "Mark"), ("comments", "Comments"), ("count", "Count")]);
                l.extend(match k {
                    Some(Kind::Door | Kind::Window) => plain(&[("width", "Width"), ("height", "Height"), ("sill height", "Sill Height"), ("head height", "Head Height")]),
                    Some(Kind::Wall | Kind::CurtainWall) => plain(&[("length", "Length"), ("height", "Height"), ("width", "Width"), ("area", "Area"), ("volume", "Volume"), ("offset", "Base Offset")]),
                    Some(Kind::Stair) => plain(&[("risers", "Risers"), ("riser height", "Riser Height"), ("tread depth", "Tread Depth"), ("width", "Width")]),
                    Some(k) if k.geo() == Geo::Poly => plain(&[("area", "Area"), ("thickness", "Thickness"), ("perimeter", "Perimeter"), ("volume", "Volume"), ("offset", "Height Offset"), ("top elevation", "Elevation at Top")]),
                    Some(k) if k.geo() == Geo::Line => plain(&[("length", "Length"), ("size", "Size"), ("width", "Width"), ("height", "Height"), ("volume", "Volume"), ("offset", "Offset")]),
                    _ => plain(&[("width", "Width"), ("height", "Height"), ("volume", "Volume"), ("offset", "Offset")]),
                });
                if v.sched_by_material {
                    l.extend(plain(&[("material", "Material")]));
                }
                if k.is_none() {
                    l.extend(plain(&[("category", "Category")]));
                }
                l
            }
        };
        if !self.phases.is_empty() {
            out.extend(plain(&[("phase", "Phase Created")]));
        }
        out.extend(plain(&[("element id", "Element ID")]));
        // the project's own parameters, and values the listed elements carry
        let mut own: Vec<String> = self.own_parameters(v.sched_kind).into_iter().map(|p| p.0).collect();
        for e in self.elems.iter().filter(|e| Some(e.kind) == v.sched_kind) {
            for n in e.props.keys().filter(|n| !QUIET.contains(&n.as_str())) {
                if !own.contains(n) {
                    own.push(n.clone());
                }
            }
        }
        for n in self.kit.families.iter().filter(|f| Some(f.kind) == v.sched_kind).flat_map(|f| &f.params).map(|p| &p.name) {
            if !own.contains(n) {
                own.push(n.clone());
            }
        }
        out.extend(own.into_iter().map(|n| (format!("@{}", n), n)));
        out
    }
    /// The project parameters that belong to a category (or to all), and whether each is a yes or no.
    fn own_parameters(&self, k: Option<Kind>) -> Vec<(String, bool)> {
        let fits = |c: &str| c.trim().is_empty() || k.map(|k| c.eq_ignore_ascii_case(k.label())).unwrap_or(false);
        self.table("Project Parameters").into_iter().filter(|r| r.len() > 2 && !r[0].trim().is_empty() && fits(&r[2])).map(|r| (r[0].clone(), r[1].starts_with("Yes"))).collect()
    }

    /// What may be typed into the cell of a row: `what` is its column's value, `id` one of the
    /// things the row stands for.
    pub fn cell_kind(&self, v: &View, what: &str, id: Id) -> CellKind {
        use CellKind::*;
        match if v.sheet_list { "sheets" } else { v.sched_of.as_str() } {
            "sheets" | "areas" | "spaces" if matches!(what, "number" | "name") => return Words,
            "sheets" | "views" if what.starts_with('#') => return Fixed("This came with the file and is kept as it was."),
            "levels" | "grids" if what == "name" => return Words,
            "levels" if what == "elevation" => return Length,
            "views" => {
                return match (what, self.view(id)) {
                    ("name", _) => Words,
                    ("scale", Some(x)) if !x.no_scale => Number,
                    ("detail", _) => Pick(["Coarse", "Medium", "Fine"].map(String::from).to_vec()),
                    _ => Fixed("This follows from the view itself and the sheet it is on."),
                }
            }
            "" | "category" => {}
            _ => return Fixed(WORKED_OUT),
        }
        let Some(e) = self.get(id) else { return Fixed(WORKED_OUT) };
        if e.linked {
            return Fixed(LINKED);
        }
        // (one whose shape came with a file keeps that shape)
        // (a component made here takes its shape from its family, whichever type it is)
        let made = self.family_of(e);
        let shaped = (e.shape.is_some() && made.is_none()) || e.steps.is_some();
        match what {
            "mark" | "comments" => Words,
            "number" | "name" if e.kind == Kind::Room => Words,
            "type" if !shaped => {
                let mut l: Vec<String> = self.types.iter().filter(|t| t.kind == e.kind).map(|t| t.name.clone()).collect();
                l.sort_by(|a, b| natural_cmp(a, b));
                l.dedup();
                if l.is_empty() { Fixed("This has no other type to choose.") } else { Pick(l) }
            }
            "level" if e.kind.geo() == Geo::Hosted => Fixed("A door or window is on the level of its wall."),
            "level" if !shaped && e.host.is_none() => Pick(self.levels.iter().map(|l| l.name.clone()).collect()),
            "width" | "height" | "depth" if made.is_some() => Fixed("This follows from its family and type. Choose another type, or edit the family."),
            "width" | "height" if matches!(e.kind, Kind::Door | Kind::Window) && !shaped => Length,
            "sill height" if matches!(e.kind, Kind::Door | Kind::Window) => Length,
            "width" if matches!(e.kind, Kind::Wall | Kind::CurtainWall) => Fixed("A wall is as wide as its type. Choose another type, or change that type."),
            "height" if matches!(e.kind, Kind::Wall | Kind::CurtainWall) && !shaped => {
                if e.top.is_some() { Fixed("This wall reaches up to a level. Its height changes with that level.") } else { Length }
            }
            "thickness" if matches!(e.kind, Kind::Floor | Kind::Roof | Kind::Ceiling | Kind::Topo) && !shaped => Length,
            "offset" if !shaped && e.kind.geo() != Geo::Hosted => Length,
            "phase" if !self.phases.is_empty() => Pick(std::iter::once("None".to_string()).chain(self.phases.iter().cloned()).collect()),
            w if w.starts_with('@') && made.is_some_and(|(f, _)| f.params.iter().any(|p| p.name == w[1..] && (!p.each || !p.formula.trim().is_empty()))) => Fixed("This is the same for every one of its type. Edit the family to change it."),
            w if w.starts_with('@') => {
                let tick = self.own_parameters(Some(e.kind)).iter().any(|p| p.0 == w[1..] && p.1) || made.is_some_and(|(f, _)| f.params.iter().any(|p| p.name == w[1..] && p.what == crate::family::What::YesNo));
                if tick { Pick(["Yes", "No"].map(String::from).to_vec()) } else { Words }
            }
            // (a room's words from a file are its own; its heights and limits are worked out,
            // and other things share such words with their type)
            w if w.starts_with('#') && e.kind == Kind::Room => match w[1..].parse::<i64>() {
                Ok(n) if !(-1006925..=-1006920).contains(&n) => Words,
                _ => Fixed(WORKED_OUT),
            },
            w if w.starts_with('#') => Fixed("This came with the file and is kept as it was."),
            "type" | "level" if shaped => Fixed("This came from a file with its own shape, so this stays as it is."),
            _ => Fixed(WORKED_OUT),
        }
    }

    /// Writes what was typed into a cell to everything its row stands for. Gives a word about
    /// what happened, or why nothing did (nothing is changed then).
    pub fn set_cell(&mut self, v: &View, what: &str, ids: &[Id], text: &str) -> Result<String, String> {
        let t = text.trim();
        let u = self.units;
        let Some(first) = ids.first().copied() else { return Err("This row only adds up others.".into()) };
        // every one of them has to allow it
        let mut len = 0.0;
        for id in ids {
            match self.cell_kind(v, what, *id) {
                CellKind::Fixed(why) => return Err(why.into()),
                CellKind::Length => len = parse_len(t, u).ok_or(format!("\"{}\" is not a length. Write it like {}.", t, if u == UnitSys::Metric { "2400 or 2.4 m" } else { "8' 6\"" }))?,
                CellKind::Number => len = t.parse::<f64>().ok().filter(|x| *x > 0.0 && x.is_finite()).ok_or(format!("\"{}\" is not a number above zero.", t))?,
                CellKind::Pick(l) if !l.iter().any(|x| x == t) => return Err(format!("\"{}\" is not one of the choices.", t)),
                _ => {}
            }
        }
        let many = |n: usize| if n > 1 { format!("Changed {} elements.", n) } else { "Changed.".to_string() };
        let taken = |yes: bool, name: &str| if yes { Err(format!("\"{}\" is already used. Choose another.", name)) } else { Ok(()) };
        let wanted = |name: &str| if t.is_empty() { Err(format!("The {} cannot be empty.", name)) } else { Ok(()) };
        let one = |what: &str| if ids.len() > 1 { Err(format!("This row stands for {} things, and each needs its own {}.", ids.len(), what)) } else { Ok(()) };
        match if v.sheet_list { "sheets" } else { v.sched_of.as_str() } {
            "sheets" | "views" => {
                if what == "number" {
                    wanted("sheet number")?;
                    one("number")?;
                    taken(self.views.iter().any(|x| x.kind == ViewKind::Sheet && x.id != first && x.sheet_no == t), t)?;
                } else if what == "name" {
                    wanted("name")?;
                    if v.sched_of == "views" {
                        one("name")?;
                        let kind = self.view(first).map(|x| x.kind);
                        taken(self.views.iter().any(|x| Some(x.kind) == kind && x.id != first && x.name == t), t)?;
                    }
                }
                for x in self.views.iter_mut().filter(|x| ids.contains(&x.id)) {
                    match what {
                        "number" => x.sheet_no = t.into(),
                        "name" => x.name = t.into(),
                        "scale" => x.scale = len,
                        "detail" => x.detail = ["Coarse", "Medium", "Fine"].iter().position(|d| *d == t).unwrap_or(0) as u8,
                        _ => {}
                    }
                }
                return Ok(many(ids.len()));
            }
            "levels" => {
                if what == "name" {
                    wanted("name")?;
                    one("name")?;
                    taken(self.levels.iter().any(|l| l.id != first && l.name == t), t)?;
                } else {
                    one("height")?;
                }
                let Some(l) = self.levels.iter_mut().find(|l| l.id == first) else { return Err(WORKED_OUT.into()) };
                if what == "name" {
                    let old = std::mem::replace(&mut l.name, t.into());
                    // (its plans are named after it)
                    for x in self.views.iter_mut().filter(|x| x.level == first && x.name == old && x.kind.is_plan()) {
                        x.name = t.into();
                    }
                } else {
                    l.elev = len;
                }
                return Ok("Changed the level.".into());
            }
            "grids" => {
                wanted("name")?;
                one("name")?;
                taken(self.grids.iter().any(|g| g.id != first && g.name == t), t)?;
                for g in self.grids.iter_mut().filter(|g| g.id == first) {
                    g.name = t.into();
                }
                return Ok("Changed the grid line.".into());
            }
            "areas" | "spaces" => {
                for i in ids {
                    if let Some(a) = self.areas.get_mut(*i as usize) {
                        if what == "number" { a.number = t.into() } else { a.name = t.into() }
                    }
                }
                return Ok(many(ids.len()));
            }
            _ => {}
        }
        if matches!(what, "width" | "height" | "thickness") && len < mm(1.0) {
            return Err("That size has to be more than zero.".into());
        }
        let level = self.levels.iter().find(|l| l.name == t).map(|l| l.id);
        let above = level.and_then(|l| self.level_above(l)).map(|l| l.id);
        let phase = self.phases.iter().position(|p| p == t).map(|i| i as u8 + 1).unwrap_or(0);
        for id in ids {
            if what == "type" {
                self.set_type(*id, t);
                continue;
            }
            let Some(e) = self.get_mut(*id) else { continue };
            match what {
                "mark" | "number" => e.mark = t.into(),
                "name" => e.text = t.into(),
                "comments" => e.comments = t.into(),
                "width" => e.w = len + e.frame[0],
                "height" if matches!(e.kind, Kind::Door | Kind::Window) => e.h = len + e.frame[1],
                "height" | "thickness" => e.h = len,
                "sill height" if e.kind == Kind::Door => e.off = len,
                "sill height" => e.d = len,
                "offset" => e.off = len,
                "phase" => e.phase = phase,
                "level" => {
                    if let Some(l) = level {
                        e.level = l;
                        if e.top.is_some() {
                            e.top = above;
                        }
                    }
                }
                w => {
                    if let Some(n) = w.strip_prefix('@') {
                        e.set_prop(n, t);
                    } else if let Some(n) = w.strip_prefix('#').and_then(|n| n.parse::<i64>().ok()) {
                        match e.params.iter_mut().find(|p| p.0 == n) {
                            Some(p) => p.1 = t.into(),
                            None => e.params.push((n, t.into())),
                        }
                    }
                }
            }
        }
        // two with the same number are allowed, but said
        if !t.is_empty() && matches!(what, "mark" | "number") {
            let kind = self.get(first).map(|e| e.kind);
            if self.elems.iter().filter(|e| Some(e.kind) == kind && e.mark == t).count() > 1 {
                return Ok(format!("Changed. \"{}\" is now used more than once.", t));
            }
        }
        Ok(many(ids.len()))
    }

    /// Does a cell pass a filter? Numbers are compared as numbers, whatever way they are written.
    pub fn filter_passes(&self, f: &SchedFilter, c: &SchedCol, cell: &(String, Option<f64>)) -> bool {
        let both = cell.1.zip(self.typed_number(c.measures(), &f.text));
        let near = both.map(|(a, b)| (a - b).abs() < 1e-6);
        match f.how.as_str() {
            "equal" if near == Some(true) => true,
            "not equal" if near == Some(true) => false,
            // (a limit that is still to be typed keeps nothing out)
            "greater" | "at least" | "less" | "at most" if f.text.trim().is_empty() => true,
            "greater" => both.map(|(a, b)| a > b + 1e-6).unwrap_or(false),
            "at least" => both.map(|(a, b)| a > b - 1e-6).unwrap_or(false),
            "less" => both.map(|(a, b)| a < b - 1e-6).unwrap_or(false),
            "at most" => both.map(|(a, b)| a < b + 1e-6).unwrap_or(false),
            "filled" => !cell.0.trim().is_empty(),
            "empty" => cell.0.trim().is_empty(),
            _ => f.passes(&cell.0),
        }
    }
    /// A number as a person types it for a column that measures something, in feet, square feet
    /// or cubic feet.
    fn typed_number(&self, measure: &str, text: &str) -> Option<f64> {
        let t = text.trim();
        if t.is_empty() {
            return None;
        }
        let plain = || t.split_whitespace().next().and_then(|n| n.replace(',', "").parse::<f64>().ok());
        let metric = self.units == UnitSys::Metric;
        match measure {
            "length" => parse_len(t, self.units),
            "area" => plain().map(|x| if metric { x / 0.09290304 } else { x }),
            "volume" => plain().map(|x| if metric { x / 0.028316846592 } else { x }),
            _ => plain(),
        }
    }
}

impl View {
    /// Puts other columns in place of a schedule's own: each with the place it had before
    /// (none for a new one). Sorting, filters, sums and the titles above go along.
    pub fn arrange_columns(&mut self, new: Vec<(Option<usize>, SchedCol)>) {
        let at = |old: usize| new.iter().position(|n| n.0 == Some(old));
        let (mut sort, mut group) = (vec![], vec![]);
        for (i, c) in self.sched_sort.iter().enumerate() {
            if let Some(n) = at(*c) {
                sort.push(n);
                group.push(self.sched_group.get(i).copied().unwrap_or(0));
            }
        }
        (self.sched_sort, self.sched_group) = (sort, group);
        self.sched_filters = self.sched_filters.iter().filter_map(|f| at(f.col).map(|n| SchedFilter { col: n, ..f.clone() })).collect();
        let shown = |cols: &[SchedCol], upto: usize| cols[..upto].iter().filter(|c| !c.hidden).count();
        let heads: Vec<Vec<String>> = self
            .sched_heads
            .iter()
            .map(|line| new.iter().filter(|n| !n.1.hidden).map(|n| n.0.filter(|o| !self.sched_cols[*o].hidden).and_then(|o| line.get(shown(&self.sched_cols, o))).cloned().unwrap_or_default()).collect())
            .collect();
        self.sched_heads = heads;
        let mut cols: Vec<SchedCol> = new.iter().map(|n| n.1.clone()).collect();
        // (a new column's sum already speaks of the new places)
        for (c, n) in cols.iter_mut().zip(&new) {
            if n.0.is_some() {
                if let Some(f) = &mut c.formula {
                    f.renumber(&at);
                }
            }
        }
        self.sched_cols = cols;
    }
}

impl Formula {
    fn renumber(&mut self, at: &dyn Fn(usize) -> Option<usize>) {
        match self {
            Formula::Number(_) => {}
            // (one that is gone leaves the cell empty)
            Formula::Column(c) => *c = at(*c).unwrap_or(usize::MAX),
            Formula::Sum(_, a, b) => {
                a.renumber(at);
                b.renumber(at);
            }
            Formula::Round(a) | Formula::RoundUp(a) | Formula::RoundDown(a) => a.renumber(at),
        }
    }
    /// The sum as a person writes it, with the headings of the columns it uses.
    pub fn words(&self, cols: &[SchedCol]) -> String {
        match self {
            Formula::Number(x) => format!("{}", x),
            Formula::Column(c) => cols.get(*c).map(|c| format!("[{}]", c.head)).unwrap_or_else(|| "[?]".into()),
            Formula::Sum(op, a, b) => {
                let rank = |f: &Formula| match f {
                    Formula::Sum('+' | '-', ..) => 1,
                    Formula::Sum(..) => 2,
                    _ => 3,
                };
                let me = rank(self);
                let wrap = |f: &Formula, least: i32| if rank(f) < least { format!("({})", f.words(cols)) } else { f.words(cols) };
                format!("{} {} {}", wrap(a, me), op, wrap(b, if matches!(op, '-' | '/') { me + 1 } else { me }))
            }
            Formula::Round(a) => format!("round({})", a.words(cols)),
            Formula::RoundUp(a) => format!("roundup({})", a.words(cols)),
            Formula::RoundDown(a) => format!("rounddown({})", a.words(cols)),
        }
    }
    /// Reads a sum such as `[Width] * [Height]` or `round(Area / 10)`; columns by their headings.
    pub fn read(text: &str, cols: &[SchedCol]) -> Result<Formula, String> {
        let mut r = Reader { t: text.chars().collect(), i: 0, cols, deep: 0 };
        let f = r.sum()?;
        r.skip();
        if r.i < r.t.len() {
            return Err(format!("I don't understand \"{}\".", r.t[r.i..].iter().collect::<String>()));
        }
        Ok(f)
    }
}
struct Reader<'a> {
    t: Vec<char>,
    i: usize,
    cols: &'a [SchedCol],
    deep: usize,
}
impl Reader<'_> {
    fn skip(&mut self) {
        while self.t.get(self.i).is_some_and(|c| c.is_whitespace()) {
            self.i += 1;
        }
    }
    fn next_is(&mut self, any: &[char]) -> Option<char> {
        self.skip();
        let c = self.t.get(self.i).copied().filter(|c| any.contains(c))?;
        self.i += 1;
        Some(c)
    }
    fn sum(&mut self) -> Result<Formula, String> {
        let mut a = self.product()?;
        while let Some(op) = self.next_is(&['+', '-']) {
            a = Formula::Sum(op, Box::new(a), Box::new(self.product()?));
        }
        Ok(a)
    }
    fn product(&mut self) -> Result<Formula, String> {
        let mut a = self.one()?;
        while let Some(op) = self.next_is(&['*', '/']) {
            a = Formula::Sum(op, Box::new(a), Box::new(self.one()?));
        }
        Ok(a)
    }
    fn column(&self, name: &str) -> Option<Formula> {
        self.cols.iter().position(|c| c.head.trim().to_lowercase() == name.trim().to_lowercase()).map(Formula::Column)
    }
    fn one(&mut self) -> Result<Formula, String> {
        self.deep += 1;
        if self.deep > 500 {
            return Err("That is too long.".into());
        }
        if self.next_is(&['-']).is_some() {
            return Ok(Formula::Sum('-', Box::new(Formula::Number(0.0)), Box::new(self.one()?)));
        }
        if self.next_is(&['(']).is_some() {
            let a = self.sum()?;
            return if self.next_is(&[')']).is_some() { Ok(a) } else { Err("A closing bracket is missing.".into()) };
        }
        if self.next_is(&['[']).is_some() {
            let from = self.i;
            while self.t.get(self.i).is_some_and(|c| *c != ']') {
                self.i += 1;
            }
            let name: String = self.t[from..self.i].iter().collect();
            self.i = (self.i + 1).min(self.t.len());
            return self.column(&name).ok_or(format!("There is no column called \"{}\".", name.trim()));
        }
        self.skip();
        let from = self.i;
        let take = |t: &[char], mut i: usize, ok: &dyn Fn(char) -> bool| {
            while t.get(i).is_some_and(|c| ok(*c)) {
                i += 1;
            }
            i
        };
        match self.t.get(self.i) {
            Some(c) if c.is_ascii_digit() || *c == '.' => {
                self.i = take(&self.t, self.i, &|c| c.is_ascii_digit() || c == '.');
                let n: String = self.t[from..self.i].iter().collect();
                n.parse().map(Formula::Number).map_err(|_| format!("\"{}\" is not a number.", n))
            }
            Some(c) if c.is_alphabetic() => {
                // a heading without its square brackets: the longest one that fits here
                let rest: String = self.t[from..].iter().collect::<String>().to_lowercase();
                let whole = |h: &str| rest.starts_with(h) && !rest[h.len()..].chars().next().is_some_and(|c| c.is_alphanumeric());
                let best = self.cols.iter().enumerate().map(|(i, c)| (i, c.head.trim().to_lowercase())).filter(|(_, h)| !h.is_empty() && whole(h)).max_by_key(|(_, h)| h.chars().count());
                if let Some((i, h)) = best {
                    self.i += h.chars().count();
                    return Ok(Formula::Column(i));
                }
                self.i = take(&self.t, self.i, &|c| c.is_alphanumeric());
                let word: String = self.t[from..self.i].iter().collect();
                let make: fn(Box<Formula>) -> Formula = match word.to_lowercase().as_str() {
                    "round" => Formula::Round,
                    "roundup" => Formula::RoundUp,
                    "rounddown" => Formula::RoundDown,
                    _ => return Err(format!("There is no column called \"{}\".", word)),
                };
                if self.next_is(&['(']).is_none() {
                    return Err(format!("Write it like {}(...).", word));
                }
                let a = self.sum()?;
                if self.next_is(&[')']).is_none() {
                    return Err("A closing bracket is missing.".into());
                }
                Ok(make(Box::new(a)))
            }
            Some(c) => Err(format!("I don't understand \"{}\".", c)),
            None => Err("Something is missing at the end.".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(d: &Doc, name: &str) -> View {
        let mut v = d.views.iter().find(|v| v.name == name).unwrap().clone();
        d.give_columns(&mut v);
        v
    }
    fn row_of<'a>(t: &'a SchedTable, cell: &str) -> &'a SchedRow {
        t.rows.iter().find(|r| r.cells.iter().any(|c| c == cell)).unwrap_or_else(|| panic!("no row with {cell}"))
    }

    #[test]
    fn typing_in_a_schedule_changes_the_model() {
        let mut d = Doc::sample();
        let v = list(&d, "Door Schedule");
        let t = d.sched_table(&v);
        assert_eq!(t.head, ["Mark", "Type", "Level", "Width", "Height", "Sill Height", "Comments"]);
        assert!(!t.rows.is_empty() && t.rows.iter().all(|r| r.ids.len() == 1));
        let id = t.rows[0].ids[0];
        d.set_cell(&v, "mark", &[id], "D-77").unwrap();
        d.set_cell(&v, "width", &[id], "1010").unwrap();
        d.set_cell(&v, "comments", &[id], "glazed").unwrap();
        d.set_cell(&v, "sill height", &[id], "20").unwrap();
        let e = d.get(id).unwrap();
        assert!(e.mark == "D-77" && e.comments == "glazed" && (e.w - mm(1010.0)).abs() < 1e-9 && (e.off - mm(20.0)).abs() < 1e-9);
        assert_eq!(row_of(&d.sched_table(&v), "D-77").cells[3..], ["1010", &fmt_len(d.get(id).unwrap().h, d.units), "20", "glazed"]);
        // a wrong value changes nothing and says why
        let was = d.clone();
        assert!(d.set_cell(&v, "width", &[id], "wide").unwrap_err().contains("not a length"));
        assert!(d.set_cell(&v, "width", &[id], "0").is_err() && d.set_cell(&v, "level", &[id], "Level 2").is_err() && d.set_cell(&v, "type", &[id], "no such").is_err());
        assert!(d == was);
        // another type brings its sizes
        let CellKind::Pick(types) = d.cell_kind(&v, "type", id) else { panic!("types") };
        let other = types.iter().find(|t| **t != d.get(id).unwrap().ty).unwrap().clone();
        d.set_cell(&v, "type", &[id], &other).unwrap();
        assert!(d.get(id).unwrap().ty == other && (d.get(id).unwrap().w - d.find_type(Kind::Door, &other).unwrap().w).abs() < 1e-9);
    }

    #[test]
    fn rooms_walls_levels_and_sheets_take_what_they_can() {
        let mut d = Doc::sample();
        let v = list(&d, "Room Schedule");
        let id = row_of(&d.sched_table(&v), "Kitchen").ids[0];
        d.set_cell(&v, "name", &[id], "Scullery").unwrap();
        assert!(d.get(id).unwrap().text == "Scullery" && d.cell_kind(&v, "area", id) == CellKind::Fixed(WORKED_OUT));
        // the same number twice is allowed but said
        let other = d.elems.iter().find(|e| e.kind == Kind::Room && e.id != id).unwrap().mark.clone();
        assert!(d.set_cell(&v, "number", &[id], &other).unwrap().contains("more than once"));
        // a wall up to a level keeps that, a free one takes a height
        let v = list(&d, "Wall Schedule");
        let wall = d.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().id;
        d.get_mut(wall).unwrap().top = d.levels.get(1).map(|l| l.id);
        assert!(matches!(d.cell_kind(&v, "height", wall), CellKind::Fixed(_)) && matches!(d.cell_kind(&v, "width", wall), CellKind::Fixed(_)));
        d.get_mut(wall).unwrap().top = None;
        d.set_cell(&v, "height", &[wall], "2.5 m").unwrap();
        let (z0, z1) = d.z_range(d.get(wall).unwrap());
        assert!((z1 - z0 - mm(2500.0)).abs() < 1e-9);
        // levels by name and height; two cannot share a name
        let levels = View { kind: ViewKind::Schedule, sched_of: "levels".into(), sched_cols: vec![col("Name", "name"), col("Elevation", "elevation")], ..Default::default() };
        let t = d.sched_table(&levels);
        let (a, b) = (d.levels[0].clone(), d.levels[1].clone());
        assert_eq!(t.rows.len(), d.levels.len());
        assert!(d.set_cell(&levels, "name", &[b.id], &a.name).is_err());
        d.set_cell(&levels, "name", &[b.id], "Upper").unwrap();
        d.set_cell(&levels, "elevation", &[b.id], "3300").unwrap();
        assert!(d.level_name(b.id) == "Upper" && (d.elev(b.id) - mm(3300.0)).abs() < 1e-9);
        assert!(!d.views.iter().any(|x| x.kind.is_plan() && x.name == b.name));
        // the list of sheets
        let sheets = View { kind: ViewKind::Schedule, sheet_list: true, ..Default::default() };
        let id = row_of(&d.sched_table(&sheets), "A101").ids[0];
        d.set_cell(&sheets, "number", &[id], "A-200").unwrap();
        assert!(d.view(id).unwrap().sheet_no == "A-200" && d.set_cell(&sheets, "number", &[id], " ").is_err());
    }

    #[test]
    fn a_shared_row_changes_all_it_stands_for() {
        let mut d = Doc::sample();
        let mut v = list(&d, "Wall Schedule");
        let ty = v.sched_cols.iter().position(|c| c.what == "type").unwrap();
        v.arrange_columns(vec![(Some(ty), v.sched_cols[ty].clone()), (None, col("Count", "count")), (None, col("Comments", "comments")), (None, SchedCol { total: true, ..col("Length", "length") })]);
        (v.sched_sort, v.sched_group, v.sched_fold) = (vec![0], vec![0], true);
        v.sched_total = Some(("Total".into(), true));
        let t = d.sched_table(&v);
        let walls = d.elems.iter().filter(|e| e.kind == Kind::Wall).count();
        let r = t.rows.iter().find(|r| r.ids.len() > 1).unwrap().clone();
        assert!(r.cells[1] == r.ids.len().to_string() && t.rows.last().unwrap().cells[0] == format!("Total: {walls}") && t.rows.last().unwrap().ids.is_empty());
        assert_eq!(d.set_cell(&v, "comments", &r.ids, "painted").unwrap(), format!("Changed {} elements.", r.ids.len()));
        assert_eq!(d.elems.iter().filter(|e| e.comments == "painted").count(), r.ids.len());
        assert!(d.set_cell(&v, "comments", &[], "x").is_err());
    }

    #[test]
    fn filters_compare_numbers_and_columns_can_move() {
        let mut d = Doc::sample();
        let mut v = list(&d, "Wall Schedule");
        let all = d.sched_table(&v).rows.len();
        let at = |v: &View, w: &str| v.sched_cols.iter().position(|c| c.what == w).unwrap();
        let limit = |v: &View, how: &str| {
            let mut v = v.clone();
            v.sched_filters = vec![SchedFilter { col: at(&v, "length"), how: how.into(), text: "8 m".into() }];
            v
        };
        let (more, less) = (d.sched_table(&limit(&v, "greater")).rows.len(), d.sched_table(&limit(&v, "at most")).rows.len());
        assert!(more > 0 && less > 0 && more + less == all, "{more} + {less} of {all}");
        // taking columns away and turning them round keeps filters, sorting and sums right
        v = limit(&v, "greater");
        let f = Formula::read("[Length] * Height / 2", &v.sched_cols).unwrap();
        assert_eq!(f.words(&v.sched_cols), "[Length] * [Height] / 2");
        v.sched_cols.push(SchedCol { head: "Half".into(), what: "formula".into(), formula: Some(f), measure: "area".into(), ..Default::default() });
        (v.sched_sort, v.sched_group) = (vec![at(&v, "level"), at(&v, "length")], vec![2, 1]);
        let before = d.sched_table(&v);
        let old = v.sched_cols.clone();
        v.arrange_columns(old.iter().cloned().enumerate().rev().filter(|(_, c)| !matches!(c.what.as_str(), "type" | "volume" | "level")).map(|(i, c)| (Some(i), c)).collect());
        assert!(v.sched_sort == vec![at(&v, "length")] && v.sched_group == vec![1] && v.sched_filters[0].col == at(&v, "length"));
        let after = d.sched_table(&v);
        let half = |t: &SchedTable| -> Vec<String> {
            let c = t.head.iter().position(|h| h == "Half").unwrap();
            t.rows.iter().filter(|r| r.part == RowPart::Row).map(|r| r.cells[c].clone()).collect()
        };
        assert!(!half(&after).is_empty() && half(&after).iter().all(|c| c.ends_with("m²")) && half(&before) == half(&after));
        // a sum that names a column that is gone gives nothing rather than something wrong
        v.arrange_columns(v.sched_cols.iter().cloned().enumerate().filter(|(_, c)| c.what != "height").map(|(i, c)| (Some(i), c)).collect());
        assert!(half(&d.sched_table(&v)).iter().all(|c| c.is_empty()));
        // the project's own parameters are columns too
        d.kit.tables.insert("Project Parameters".into(), vec![vec!["Finish".into(), "Text".into(), "Walls".into()]]);
        let v = list(&d, "Wall Schedule");
        assert!(d.sched_fields(&v).iter().any(|f| f.0 == "@Finish") && d.sched_fields(&list(&d, "Door Schedule")).iter().all(|f| f.0 != "@Finish"));
        let wall = d.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().id;
        d.set_cell(&v, "@Finish", &[wall], "Oak").unwrap();
        assert_eq!(d.get(wall).unwrap().prop("Finish"), "Oak");
    }

    #[test]
    fn sums_are_read_and_written() {
        let cols = [col("Width", "width"), col("Head Height", "head height"), col("Head", "height")];
        for (t, w) in [("width+2*3", "[Width] + 2 * 3"), ("(Width + 2) * 3", "([Width] + 2) * 3"), ("1-(2-head height)", "1 - (2 - [Head Height])"), ("RoundUp( head / 4 )", "roundup([Head] / 4)")] {
            let f = Formula::read(t, &cols).unwrap();
            assert_eq!(f.words(&cols), w);
            assert_eq!(Formula::read(&f.words(&cols), &cols).unwrap(), f);
        }
        for t in ["", "width +", "(width", "depth * 2", "[Nope]", "2 2", "round 3", "1..2"] {
            assert!(Formula::read(t, &cols).is_err(), "{t}");
        }
        assert!(Formula::read(&"(".repeat(5000), &cols).is_err());
    }
}
