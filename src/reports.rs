//! Calculations that end in a table: systems, sizes, pressure, circuits, heat, energy,
//! structure, bars, carbon and ways out. The formulas are textbook ones; the assumed values
//! are settings tables the person can change.

use crate::geom::*;
use crate::model::*;
use crate::panels::Report;
use crate::units::*;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::f64::consts::PI;

const M: f64 = 0.3048;
const M2: f64 = 0.09290304;
const M3: f64 = 0.028316846592;

pub fn run(id: &str, doc: &Doc, sel: &[Id], active: Id) -> Option<Report> {
    Some(match id {
        "check_ducts" => check_systems(doc, Kind::Duct),
        "check_pipes" => check_systems(doc, Kind::Pipe),
        "check_circuits" => check_circuits(doc),
        "system_browser" => system_browser(doc),
        "sizing" => sizing(doc),
        "pressure_loss" => pressure_loss(doc),
        "panel_schedules" => panel_schedules(doc),
        "energy_model" => energy_model(doc),
        "heating_cooling" => heat_loads(doc),
        "systems_analysis" => energy_year(doc),
        "scenarios" => scenarios(doc),
        "load_report" | "results_explorer" => member_check(doc),
        "loads_report" => loads(doc),
        "carbon" => carbon(doc),
        "carbon_view" => carbon_view(doc),
        "bar_list" => bars(doc),
        "route_analysis" => routes(doc, active),
        "project_report" => everything(doc),
        "rooms_report" => rooms(doc, sel),
        _ => return None,
    })
}
fn s(x: f64, n: usize) -> String {
    format!("{:.*}", n, x)
}

// ---------- connected runs ----------

/// Things a run can end at.
fn is_terminal(k: Kind, run: Kind) -> bool {
    match run {
        Kind::Duct => matches!(k, Kind::AirTerminal | Kind::MechEquip),
        Kind::Pipe => matches!(k, Kind::Plumbing | Kind::MechEquip | Kind::Sprinkler),
        _ => matches!(k, Kind::ElecEquip | Kind::ElecFixture | Kind::Light | Kind::MechEquip),
    }
}
pub struct Net {
    pub runs: Vec<Id>,
    pub ends: Vec<Id>,
    /// which runs and things touch
    pub links: Vec<(Id, Id)>,
}
/// The connected systems of ducts or pipes.
pub fn networks(doc: &Doc, kind: Kind) -> Vec<Net> {
    let runs: Vec<&Element> = doc.elems.iter().filter(|e| e.kind == kind && e.pts.len() >= 2 && !e.linked).collect();
    let things: Vec<&Element> = doc.elems.iter().filter(|e| is_terminal(e.kind, kind) && !e.pts.is_empty() && !e.linked).collect();
    let mut near: HashMap<Id, Vec<Id>> = HashMap::new();
    let mut links = vec![];
    let touch = |a: &Element, p: P2| seg_dist(p, a.pts[0], a.pts[1]) < a.w * 0.5 + 0.1;
    for (i, a) in runs.iter().enumerate() {
        for b in &runs[i + 1..] {
            if a.level == b.level && (a.off - b.off).abs() < (a.h + b.h).max(0.3) && (touch(a, b.pts[0]) || touch(a, b.pts[1]) || touch(b, a.pts[0]) || touch(b, a.pts[1])) {
                links.push((a.id, b.id));
            }
        }
        for t in &things {
            let reach = t.w.max(t.d) * 0.75 + 0.2;
            if t.level == a.level && (t.pts[0].dist(a.pts[0]) < reach || t.pts[0].dist(a.pts[1]) < reach || (t.kind != Kind::MechEquip && seg_dist(t.pts[0], a.pts[0], a.pts[1]) < a.w * 0.5 + 0.1)) {
                links.push((a.id, t.id));
            }
        }
    }
    for (a, b) in &links {
        near.entry(*a).or_default().push(*b);
        near.entry(*b).or_default().push(*a);
    }
    let is_run: HashSet<Id> = runs.iter().map(|r| r.id).collect();
    let mut seen = HashSet::new();
    let mut out = vec![];
    for r in &runs {
        if !seen.insert(r.id) {
            continue;
        }
        let mut net = Net { runs: vec![], ends: vec![], links: vec![] };
        let mut todo = vec![r.id];
        while let Some(i) = todo.pop() {
            if is_run.contains(&i) { net.runs.push(i) } else { net.ends.push(i) }
            for n in near.get(&i).into_iter().flatten() {
                if seen.insert(*n) {
                    todo.push(*n);
                }
            }
        }
        net.links = links.iter().copied().filter(|l| net.runs.contains(&l.0)).collect();
        out.push(net);
    }
    out
}
/// What flows at a terminal, in litres a second.
fn flow_at(e: &Element, run: Kind) -> f64 {
    let usual = match (run, e.kind) {
        (Kind::Duct, Kind::AirTerminal) => 100.0,
        (Kind::Pipe, Kind::Plumbing) => 0.2,
        (Kind::Pipe, Kind::Sprinkler) => 1.0,
        _ => 0.0,
    };
    e.num("Flow (L/s)", usual)
}
/// The flow in every run of a system, from its machine outward; `None` for runs nothing feeds.
pub fn flows(doc: &Doc, net: &Net, kind: Kind) -> (HashMap<Id, f64>, Vec<Id>) {
    let mut near: HashMap<Id, Vec<Id>> = HashMap::new();
    for (a, b) in &net.links {
        near.entry(*a).or_default().push(*b);
        near.entry(*b).or_default().push(*a);
    }
    let area = |i: &Id| doc.get(*i).map(|e| e.w * e.h).unwrap_or(0.0);
    let root = net.ends.iter().copied().find(|i| doc.get(*i).map(|e| e.kind == Kind::MechEquip).unwrap_or(false)).or_else(|| net.runs.iter().copied().max_by(|a, b| area(a).total_cmp(&area(b))));
    let Some(root) = root else { return (HashMap::new(), vec![]) };
    let mut parent: HashMap<Id, Id> = HashMap::new();
    let mut order = vec![];
    let mut todo = VecDeque::from([root]);
    let mut seen = HashSet::from([root]);
    while let Some(i) = todo.pop_front() {
        order.push(i);
        for n in near.get(&i).into_iter().flatten() {
            if seen.insert(*n) {
                parent.insert(*n, i);
                todo.push_back(*n);
            }
        }
    }
    let mut q: HashMap<Id, f64> = order.iter().map(|i| (*i, doc.get(*i).filter(|_| *i != root).map(|e| if e.kind == kind { 0.0 } else { flow_at(e, kind) }).unwrap_or(0.0))).collect();
    for i in order.iter().rev() {
        if let Some(p) = parent.get(i) {
            let x = q[i];
            *q.get_mut(p).unwrap() += x;
        }
    }
    // the way with the most resistance follows the parents back; the caller needs the order
    (q, order.into_iter().filter(|i| doc.get(*i).map(|e| e.kind == kind).unwrap_or(false)).collect())
}
/// Pressure lost in a run, pascals: Darcy-Weisbach with Swamee-Jain's friction factor.
/// Flow in m³/s, sizes in metres. Gives (velocity, loss).
pub fn loss(q: f64, w: f64, h: f64, round: bool, len: f64, rough: f64, density: f64, visc: f64) -> (f64, f64) {
    let (area, dia) = if round { (PI * w * w * 0.25, w) } else { (w * h, 2.0 * w * h / (w + h).max(1e-9)) };
    if area < 1e-9 || q < 1e-12 {
        return (0.0, 0.0);
    }
    let v = q / area;
    let re = v * dia / visc;
    let f = if re < 2300.0 { 64.0 / re.max(1.0) } else { 0.25 / (rough / (3.7 * dia) + 5.74 / re.powf(0.9)).log10().powi(2) };
    (v, f * len / dia * density * v * v * 0.5)
}
fn fluid(doc: &Doc, kind: Kind) -> (f64, f64, f64) {
    // roughness (m), density, viscosity (m²/s)
    let g = |n: &str, u: f64| doc.setting_num("Mechanical Settings", n, 1, u);
    if kind == Kind::Duct { (g("Duct roughness (mm)", 0.09) / 1000.0, g("Air density (kg/m³)", 1.2), 1.5e-5) } else { (g("Pipe roughness (mm)", 0.0015) / 1000.0, 998.0, 1.0e-6) }
}
fn name_of(doc: &Doc, net: &Net, i: usize) -> String {
    net.runs.iter().filter_map(|r| doc.get(*r)).map(|e| e.comments.clone()).find(|c| !c.is_empty()).unwrap_or(format!("System {}", i + 1))
}
fn check_systems(doc: &Doc, kind: Kind) -> Report {
    let what = if kind == Kind::Duct { "Duct" } else { "Pipe" };
    let mut r = Report::new(&format!("Check {} Systems", what), &["System", "Runs", "Connected to", "Finding"]);
    let open: HashSet<Id> = doc.open_ends().into_iter().collect();
    let nets = networks(doc, kind);
    let mut bad = 0;
    for (i, n) in nets.iter().enumerate() {
        let loose: Vec<Id> = n.runs.iter().copied().filter(|x| open.contains(x)).collect();
        let machine = n.ends.iter().any(|x| doc.get(*x).map(|e| e.kind == Kind::MechEquip).unwrap_or(false));
        let names: HashSet<&str> = n.runs.iter().filter_map(|x| doc.get(*x)).map(|e| e.comments.as_str()).filter(|c| !c.is_empty()).collect();
        let mut find = vec![];
        if n.ends.is_empty() {
            find.push("not connected to anything".to_string());
        } else if !machine {
            find.push("no equipment feeds it".into());
        }
        if !loose.is_empty() {
            find.push(format!("{} open end(s)", loose.len()));
        }
        if names.len() > 1 {
            find.push(format!("{} different systems are joined", names.len()));
        }
        bad += !find.is_empty() as usize;
        r.row_of(if loose.is_empty() { &n.runs } else { &loose }, &[name_of(doc, n, i), n.runs.len().to_string(), n.ends.len().to_string(), if find.is_empty() { "in order".into() } else { find.join(", ") }]);
    }
    r.note(if nets.is_empty() { format!("The project has no {}s.", what.to_lowercase()) } else { format!("{} system(s), {} with something to look at. Click a name to select it.", nets.len(), bad) });
    r
}
fn system_browser(doc: &Doc) -> Report {
    let mut r = Report::new("System Browser", &["System", "Part", "Type", "Level", "Size", "Flow (L/s)"]);
    for kind in [Kind::Duct, Kind::Pipe] {
        for (i, n) in networks(doc, kind).iter().enumerate() {
            let (q, _) = flows(doc, n, kind);
            let name = name_of(doc, n, i);
            for id in n.ends.iter().chain(&n.runs) {
                let Some(e) = doc.get(*id) else { continue };
                r.row_of(&[*id], &[name.clone(), e.kind.label().into(), e.ty.clone(), doc.level_name(e.level), format!("{} x {}", fmt_len(e.w, doc.units), fmt_len(e.h, doc.units)), s(q.get(id).copied().unwrap_or(0.0), 2)]);
            }
        }
    }
    for e in doc.elems.iter().filter(|e| matches!(e.kind, Kind::AirTerminal | Kind::MechEquip | Kind::Plumbing | Kind::Sprinkler)) {
        if !r.ids.iter().any(|i| i.contains(&e.id)) {
            r.row_of(&[e.id], &["(unassigned)".into(), e.kind.label().into(), e.ty.clone(), doc.level_name(e.level), String::new(), String::new()]);
        }
    }
    r.note(format!("{} parts in all.", r.rows.len()));
    r
}
/// The size each run should have for its flow: ducts by friction and speed, pipes by speed.
pub fn right_sizes(doc: &Doc) -> Vec<(Id, f64, f64, f64)> {
    let g = |n: &str, u: f64| doc.setting_num("Mechanical Settings", n, 1, u);
    let mut out = vec![];
    for kind in [Kind::Duct, Kind::Pipe] {
        let (rough, density, visc) = fluid(doc, kind);
        for n in networks(doc, kind) {
            let (q, order) = flows(doc, &n, kind);
            for id in order {
                let (Some(e), Some(l)) = (doc.get(id), q.get(&id)) else { continue };
                let flow = l / 1000.0;
                if flow < 1e-9 {
                    continue;
                }
                let round = (e.w - e.h).abs() < 1e-6;
                if kind == Kind::Duct {
                    let (most, speed) = (g("Duct friction (Pa/m)", 0.8), g("Duct velocity, at most (m/s)", 6.0));
                    // the height stays, the width grows in steps of 50 mm
                    let h = if round { 0.0 } else { e.h * M };
                    let mut w = 0.1;
                    while w < 3.0 {
                        let (v, p) = loss(flow, w, if round { w } else { h }, round, 1.0, rough, density, visc);
                        if v <= speed && p <= most {
                            break;
                        }
                        w += 0.05;
                    }
                    out.push((id, *l, w, if round { w } else { h }));
                } else {
                    let speed = g("Water velocity, at most (m/s)", 1.5);
                    let d = [0.015, 0.02, 0.025, 0.032, 0.04, 0.05, 0.065, 0.08, 0.1, 0.125, 0.15, 0.2, 0.25, 0.3].into_iter().find(|d| flow / (PI * d * d * 0.25) <= speed).unwrap_or(0.4);
                    out.push((id, *l, d, d));
                }
            }
        }
    }
    out
}
fn sizing(doc: &Doc) -> Report {
    let mut r = Report::new("Sizing Calculator", &["Run", "System", "Flow (L/s)", "Size now (mm)", "Size that fits (mm)", "Finding"]);
    for (id, q, w, h) in right_sizes(doc) {
        let e = doc.get(id).unwrap();
        let (w0, h0) = (e.w * M * 1000.0, e.h * M * 1000.0);
        let (w1, h1) = (w * 1000.0, h * 1000.0);
        let find = if w0 * h0 < w1 * h1 * 0.95 { "too small" } else if w0 * h0 > w1 * h1 * 1.6 { "larger than needed" } else { "fits" };
        r.row_of(&[id], &[format!("{} {}", e.kind.label().trim_end_matches('s'), id), e.comments.clone(), s(q, 2), format!("{:.0} x {:.0}", w0, h0), format!("{:.0} x {:.0}", w1, h1), find.into()]);
    }
    r.note("Flows come from the terminals: an air terminal counts 100 L/s and a plumbing fixture 0.2 L/s unless it has a \"Flow (L/s)\" of its own. Apply Sizes on the Systems tab puts the fitting sizes in.");
    r
}
fn pressure_loss(doc: &Doc) -> Report {
    let mut r = Report::new("Pressure Loss Report", &["System", "Run", "Flow (L/s)", "Length (m)", "Velocity (m/s)", "Friction (Pa/m)", "Fittings (Pa)", "Loss (Pa)"]);
    for kind in [Kind::Duct, Kind::Pipe] {
        let (rough, density, visc) = fluid(doc, kind);
        for (i, n) in networks(doc, kind).iter().enumerate() {
            let (q, order) = flows(doc, n, kind);
            let name = name_of(doc, n, i);
            let mut total = 0.0;
            for id in order {
                let e = doc.get(id).unwrap();
                let len = doc.length(e) * M;
                let round = kind == Kind::Pipe || (e.w - e.h).abs() < 1e-6;
                let (v, p) = loss(q[&id] / 1000.0, e.w * M, e.h * M, round, len, rough, density, visc);
                // each fitting or accessory costs a share of the moving air's or water's pressure
                let k: f64 = doc.elems.iter().filter(|f| f.kind == Kind::Fitting && f.host == Some(id)).map(|f| if f.ty.contains("Valve") || f.ty.contains("Damper") { 0.5 } else { 0.3 }).sum();
                let fit = k * density * v * v * 0.5;
                total += p + fit;
                r.row_of(&[id], &[name.clone(), id.to_string(), s(q[&id], 2), s(len, 2), s(v, 2), s(if len > 1e-6 { p / len } else { 0.0 }, 2), s(fit, 1), s(p + fit, 1)]);
            }
            r.row(&[name, "Whole system".into(), String::new(), String::new(), String::new(), String::new(), String::new(), s(total, 1)]);
        }
    }
    r.note("Darcy-Weisbach friction with the Swamee-Jain factor; fittings as a share of the velocity pressure.");
    r
}

// ---------- electricity ----------

pub struct Circuit {
    pub panel: String,
    pub name: String,
    pub things: Vec<Id>,
    pub load: f64,
    pub demand: f64,
}
/// Which classification a device belongs to, and its load in watts.
fn device_load(doc: &Doc, e: &Element) -> (String, f64) {
    let t = doc.table("Load Classifications");
    let row = t.iter().find(|r| r.get(1).map(|c| c == e.kind.label()).unwrap_or(false));
    let usual = row.and_then(|r| r.get(2)).and_then(|s| s.trim().parse().ok()).unwrap_or(0.0);
    let class = row.map(|r| r[0].clone()).unwrap_or("Other".into());
    (class, if e.ty.contains("Switch") || e.ty.contains("Device") { e.num("Load (W)", 0.0) } else { e.num("Load (W)", usual) })
}
/// Circuits from the wires drawn: everything wires connect is one circuit.
pub fn circuits(doc: &Doc) -> Vec<Circuit> {
    let things: Vec<&Element> = doc.elems.iter().filter(|e| matches!(e.kind, Kind::ElecFixture | Kind::Light | Kind::ElecEquip | Kind::MechEquip | Kind::Plumbing) && !e.pts.is_empty() && !e.linked).collect();
    let wires: Vec<&Element> = doc.elems.iter().filter(|e| e.kind == Kind::Wire && e.pts.len() >= 2).collect();
    let at = |p: P2, level: Id| things.iter().filter(|t| t.level == level).min_by(|a, b| a.pts[0].dist(p).total_cmp(&b.pts[0].dist(p))).filter(|t| t.pts[0].dist(p) < 2.5 + t.w.max(t.d) * 0.5).map(|t| t.id);
    let mut groups: Vec<(HashSet<Id>, String)> = vec![];
    for w in wires {
        let set: HashSet<Id> = w.pts.iter().filter_map(|p| at(*p, w.level)).collect();
        // circuits that share a device are one; they may share a panel
        let panel = |i: &Id| doc.get(*i).map(|e| e.kind == Kind::ElecEquip).unwrap_or(false);
        let shared: Vec<usize> = groups.iter().enumerate().filter(|(_, g)| g.0.iter().any(|i| set.contains(i) && !panel(i)) || (!w.mark.is_empty() && g.1 == w.mark)).map(|g| g.0).collect();
        let mut merged = (set, w.mark.clone());
        for i in shared.into_iter().rev() {
            let g = groups.remove(i);
            merged.0.extend(g.0);
            if merged.1.is_empty() {
                merged.1 = g.1;
            }
        }
        groups.push(merged);
    }
    // devices that name their circuit themselves
    for t in &things {
        let c = t.prop("Circuit");
        if !c.is_empty() {
            match groups.iter_mut().find(|g| g.1 == c) {
                Some(g) => {
                    g.0.insert(t.id);
                }
                None => groups.push((HashSet::from([t.id]), c.to_string())),
            }
        }
    }
    let mut out: Vec<Circuit> = groups
        .into_iter()
        .map(|(set, name)| {
            let mut things: Vec<Id> = set.into_iter().collect();
            things.sort();
            let box_ = things.iter().filter_map(|i| doc.get(*i)).find(|e| e.kind == Kind::ElecEquip);
            let panel = box_.map(|e| if e.mark.is_empty() { format!("{} {}", e.ty, e.id) } else { e.mark.clone() }).unwrap_or_else(|| name.rsplit_once('-').map(|x| x.0.to_string()).unwrap_or_default());
            let (mut load, mut demand) = (0.0, 0.0);
            for e in things.iter().filter_map(|i| doc.get(*i)).filter(|e| e.kind != Kind::ElecEquip) {
                let (class, w) = device_load(doc, e);
                load += w;
                demand += w * doc.setting_num("Demand Factors", &class, 1, 100.0) / 100.0;
            }
            Circuit { panel, name, things, load, demand }
        })
        .collect();
    out.sort_by(|a, b| a.panel.cmp(&b.panel).then(natural_cmp(&a.name, &b.name)));
    out
}
fn volts(doc: &Doc) -> (f64, f64, f64) {
    let g = |n: &str, u: f64| doc.setting_num("Electrical Settings", n, 1, u);
    (g("Voltage (V)", 230.0).max(1.0), g("Breaker (A)", 16.0), g("Circuit load, at most (%)", 80.0))
}
fn panel_schedules(doc: &Doc) -> Report {
    let mut r = Report::new("Panel Schedules", &["Panel", "Circuit", "What it feeds", "Connected (W)", "Demand (W)", "Amps", "Breaker (A)"]);
    let (v, breaker, _) = volts(doc);
    let mut sums: BTreeMap<String, (usize, f64, f64)> = BTreeMap::new();
    for c in circuits(doc) {
        let mut what: BTreeMap<String, usize> = BTreeMap::new();
        for e in c.things.iter().filter_map(|i| doc.get(*i)).filter(|e| e.kind != Kind::ElecEquip) {
            *what.entry(e.ty.clone()).or_default() += 1;
        }
        let x = sums.entry(c.panel.clone()).or_default();
        *x = (x.0 + 1, x.1 + c.load, x.2 + c.demand);
        r.row_of(&c.things, &[c.panel.clone(), if c.name.is_empty() { "-".into() } else { c.name.clone() }, what.iter().map(|(n, k)| format!("{} x {}", k, n)).collect::<Vec<_>>().join(", "), s(c.load, 0), s(c.demand, 0), s(c.load / v, 1), s(breaker, 0)]);
    }
    for (p, (n, l, d)) in sums {
        r.row(&[p, format!("{} circuit(s)", n), "Panel total".into(), s(l, 0), s(d, 0), s(d / v, 1), String::new()]);
    }
    // the columns the template leaves out (Manage > Panel Schedule Templates); panel and circuit stay
    let keep: Vec<bool> = r.head.iter().enumerate().map(|(k, h)| k < 2 || !doc.setting("Panel Schedule Templates", h, 1).trim().eq_ignore_ascii_case("no")).collect();
    let cut = |v: &mut Vec<String>| {
        let mut k = 0;
        v.retain(|_| {
            k += 1;
            keep.get(k - 1).copied().unwrap_or(true)
        });
    };
    cut(&mut r.head);
    for row in r.rows.iter_mut() {
        cut(row);
    }
    r.note("Circuits are read from the wires: whatever wires connect is one circuit. A device may also name its circuit in a value called \"Circuit\".");
    r
}
fn check_circuits(doc: &Doc) -> Report {
    let mut r = Report::new("Check Circuits", &["Circuit", "Finding"]);
    let (v, breaker, most) = volts(doc);
    let list = circuits(doc);
    let wired: HashSet<Id> = list.iter().flat_map(|c| c.things.iter().copied()).collect();
    for c in &list {
        let name = format!("{} {}", c.panel, c.name);
        if !c.things.iter().any(|i| doc.get(*i).map(|e| e.kind == Kind::ElecEquip).unwrap_or(false)) && c.panel.is_empty() {
            r.row_of(&c.things, &[name.clone(), "is not connected to a panel".into()]);
        }
        let amps = c.load / v;
        if amps > breaker * most / 100.0 {
            r.row_of(&c.things, &[name, format!("carries {:.1} A, more than {:.0}% of its {:.0} A breaker", amps, most, breaker)]);
        }
    }
    let loose: Vec<Id> = doc.elems.iter().filter(|e| matches!(e.kind, Kind::ElecFixture | Kind::Light) && !e.linked && !wired.contains(&e.id)).map(|e| e.id).collect();
    if !loose.is_empty() {
        r.row_of(&loose, &["(none)".into(), format!("{} light(s) and device(s) are on no circuit", loose.len())]);
    }
    r.note(if r.rows.is_empty() { "Every circuit is in order.".to_string() } else { format!("{} finding(s). Click one to select what it is about.", r.rows.len()) });
    r
}

// ---------- heat ----------

/// What a room or space loses and gains heat through.
#[derive(Default, Clone, Debug)]
pub struct Shell {
    pub id: Id,
    pub name: String,
    pub zone: String,
    pub area: f64,
    pub volume: f64,
    /// outside walls without their windows: area (m²) and the direction they face
    pub walls: Vec<(f64, f64)>,
    pub windows: Vec<(f64, f64)>,
    pub roof: f64,
    pub ground: f64,
}
/// Every space (or every room where there are no spaces) with its outside surfaces.
pub fn shells(doc: &Doc) -> Vec<Shell> {
    let kind = if doc.elems.iter().any(|e| e.kind == Kind::Space) { Kind::Space } else { Kind::Room };
    let rooms: Vec<(&Element, Vec<P2>)> = doc.elems.iter().filter(|e| e.kind == kind).filter_map(|e| Some((e, doc.room_poly(e)?))).collect();
    let mut inside: HashMap<Id, Vec<Vec<P2>>> = HashMap::new();
    for l in &doc.levels {
        inside.insert(l.id, doc.level_faces(l.id));
    }
    let low = doc.levels.iter().min_by(|a, b| a.elev.total_cmp(&b.elev)).map(|l| l.id);
    rooms
        .iter()
        .map(|(e, poly)| {
            let poly = ccw(poly.clone());
            let n = poly.len();
            let high = doc.level_above(e.level).map(|l| l.elev - doc.elev(e.level)).unwrap_or(mm(3000.0));
            let mut sh = Shell { id: e.id, name: format!("{} {}", e.mark, e.text), zone: e.prop("Zone").to_string(), area: poly_area(&poly).abs() * M2, ..Default::default() };
            sh.volume = sh.area * high * M;
            for i in 0..n {
                let (a, b) = (poly[i], poly[(i + 1) % n]);
                let len = a.dist(b);
                if len < 0.3 {
                    continue;
                }
                let d = (b - a).norm();
                let out = d.perp() * -1.0;
                let mid = a.lerp(b, 0.5);
                let wall = doc.elems.iter().filter(|w| matches!(w.kind, Kind::Wall | Kind::CurtainWall) && w.level == e.level && w.pts.len() >= 2 && (w.pts[1] - w.pts[0]).norm().cross(d).abs() < 0.05).find(|w| seg_dist(mid, w.pts[0], w.pts[1]) < w.w * 0.5 + 0.15);
                let Some(w) = wall else { continue };
                let beyond = mid + out * (w.w + 0.5);
                if inside.get(&e.level).map(|f| f.iter().any(|f| pt_in_poly(beyond, f))).unwrap_or(false) {
                    continue;
                }
                let face = out.angle();
                let gross = len * high * M2;
                let glass = if w.kind == Kind::CurtainWall {
                    gross
                } else {
                    doc.elems
                        .iter()
                        .filter(|h| h.host == Some(w.id) && h.kind == Kind::Window)
                        .filter(|h| doc.hosted_frame(h).map(|f| seg_dist(f.0, a, b) < w.w + 0.2).unwrap_or(false))
                        .map(|h| h.w * h.h * M2)
                        .sum::<f64>()
                        .min(gross)
                };
                sh.walls.push((gross - glass, face));
                if glass > 0.0 {
                    sh.windows.push((glass, face));
                }
            }
            let c = e.pts[0];
            let above = doc.level_above(e.level).map(|l| inside.get(&l.id).map(|f| f.iter().any(|f| pt_in_poly(c, f))).unwrap_or(false)).unwrap_or(false);
            sh.roof = if above { 0.0 } else { sh.area };
            sh.ground = if low == Some(e.level) { sh.area } else { 0.0 };
            sh
        })
        .collect()
}
pub struct Heat {
    /// watts for each degree: through the shell, and by outside air
    pub ua: f64,
    pub air: f64,
    pub heating: f64,
    pub cooling: f64,
    pub solar: f64,
    pub inner: f64,
}
fn use_row(doc: &Doc, name: &str) -> Vec<f64> {
    let t = doc.table("Building and Space Types");
    let n = name.to_lowercase();
    let r = t.iter().find(|r| n.contains(&r[0].to_lowercase())).or(t.first());
    r.map(|r| r.iter().skip(1).map(|s| s.trim().parse().unwrap_or(0.0)).collect()).unwrap_or(vec![0.0; 3])
}
pub fn heat(doc: &Doc, sh: &Shell, change: &dyn Fn(&str) -> Option<f64>) -> Heat {
    let g = |n: &str, u: f64| change(n).unwrap_or_else(|| doc.setting_num("Energy Settings", n, 1, u));
    let (uw, ug, ur, uf) = (g("Wall U-value (W/m²K)", 0.35), g("Window U-value (W/m²K)", 1.6), g("Roof U-value (W/m²K)", 0.25), g("Floor U-value (W/m²K)", 0.3));
    let wall: f64 = sh.walls.iter().map(|w| w.0).sum();
    let glass: f64 = sh.windows.iter().map(|w| w.0).sum();
    let ua = wall * uw + glass * ug + sh.roof * ur + sh.ground * uf;
    // a cubic metre of air takes 0.33 Wh for each degree
    let air = 0.33 * sh.volume * g("Outside air (changes an hour)", 0.5);
    let south = if doc.kit.place.lat >= 0.0 { -PI / 2.0 } else { PI / 2.0 } + doc.kit.place.north;
    let solar: f64 = sh
        .windows
        .iter()
        .map(|(a, face)| {
            // strongest sun in W/m² by how far the window turns from the sunny side
            let off = ((face - south + PI).rem_euclid(2.0 * PI) - PI).abs().to_degrees();
            let sun = if off < 45.0 { 400.0 } else if off < 135.0 { 550.0 } else { 120.0 };
            a * sun * g("Window solar share", 0.5)
        })
        .sum();
    let u = use_row(doc, &sh.name);
    let inner = sh.area * (u[0] / 100.0 * 130.0 + u[1] + u[2]);
    let (wi, wo) = (g("Inside, heating (°C)", 21.0), g("Winter outside (°C)", -10.0));
    let (si, so) = (g("Inside, cooling (°C)", 24.0), g("Summer outside (°C)", 32.0));
    Heat { ua, air, heating: ((ua + air) * (wi - wo)).max(0.0), cooling: ((ua + air) * (so - si) + solar + inner).max(0.0), solar, inner }
}
const NO_CHANGE: fn(&str) -> Option<f64> = |_| None;
fn none_yet(r: &mut Report) {
    r.note("There is no enclosed room or space yet. Add spaces (Systems tab) or rooms first.");
}
fn energy_model(doc: &Doc) -> Report {
    let mut r = Report::new("Energy Model", &["Space", "Zone", "Area (m²)", "Volume (m³)", "Outside walls (m²)", "Windows (m²)", "Roof (m²)", "On ground (m²)"]);
    let list = shells(doc);
    let sum = |f: &dyn Fn(&Shell) -> f64| s(list.iter().map(f).sum(), 1);
    for x in &list {
        r.row_of(&[x.id], &[x.name.clone(), x.zone.clone(), s(x.area, 1), s(x.volume, 1), s(x.walls.iter().map(|w| w.0).sum(), 1), s(x.windows.iter().map(|w| w.0).sum(), 1), s(x.roof, 1), s(x.ground, 1)]);
    }
    if list.is_empty() {
        none_yet(&mut r);
        return r;
    }
    r.row(&["Whole building".into(), String::new(), sum(&|x| x.area), sum(&|x| x.volume), sum(&|x| x.walls.iter().map(|w| w.0).sum()), sum(&|x| x.windows.iter().map(|w| w.0).sum()), sum(&|x| x.roof), sum(&|x| x.ground)]);
    r.note("What each space borders on outside. Heating and Cooling Loads and Systems Analysis work from this.");
    r
}
fn heat_loads(doc: &Doc) -> Report {
    let mut r = Report::new("Heating and Cooling Loads", &["Space", "Zone", "Area (m²)", "Heating (W)", "Cooling (W)", "of it sun (W)", "of it people and equipment (W)", "Supply air (L/s)"]);
    let mut zones: BTreeMap<String, (f64, f64, f64)> = BTreeMap::new();
    let list = shells(doc);
    for x in &list {
        let h = heat(doc, x, &NO_CHANGE);
        // air 10 degrees cooler than the room carries the cooling
        let air = h.cooling / (1.2 * 1005.0 * 10.0) * 1000.0;
        let z = zones.entry(if x.zone.is_empty() { "(no zone)".into() } else { x.zone.clone() }).or_default();
        *z = (z.0 + x.area, z.1 + h.heating, z.2 + h.cooling);
        r.row_of(&[x.id], &[x.name.clone(), x.zone.clone(), s(x.area, 1), s(h.heating, 0), s(h.cooling, 0), s(h.solar, 0), s(h.inner, 0), s(air, 0)]);
    }
    if list.is_empty() {
        none_yet(&mut r);
        return r;
    }
    for (z, (a, h, c)) in zones {
        r.row(&[format!("Total {}", z), z, s(a, 1), s(h, 0), s(c, 0), String::new(), String::new(), s(c / (1.2 * 1005.0 * 10.0) * 1000.0, 0)]);
    }
    r.note("A steady-state estimate from the Energy Settings table: good for comparing designs, not a replacement for an engineer's calculation.");
    r
}
/// Energy of a year in kWh: heating, cooling, lights and equipment.
pub fn year(doc: &Doc, change: &dyn Fn(&str) -> Option<f64>) -> (f64, f64, f64, f64) {
    let g = |n: &str, u: f64| change(n).unwrap_or_else(|| doc.setting_num("Energy Settings", n, 1, u));
    let (hdd, cdd) = (g("Heating degree days", 3100.0), g("Cooling degree days", 400.0));
    let (mut heat_, mut cool, mut power, mut area) = (0.0, 0.0, 0.0, 0.0);
    for x in shells(doc) {
        let h = heat(doc, &x, change);
        let u = use_row(doc, &x.name);
        // a third of the sun and inner heat helps in winter
        heat_ += ((h.ua + h.air) * hdd * 24.0 / 1000.0 - (h.inner * 2500.0 * 0.35 + h.solar * 500.0 * 0.35) / 1000.0).max(0.0);
        cool += ((h.ua + h.air) * cdd * 24.0 + h.solar * 500.0 + h.inner * 700.0) / 1000.0 / 3.0;
        power += x.area * (u[1] + u[2]) * 2500.0 / 1000.0;
        area += x.area;
    }
    (heat_, cool, power, area)
}
fn energy_year(doc: &Doc) -> Report {
    let mut r = Report::new("Systems Analysis", &["Use", "Energy a year (kWh)", "per m²", "Cost a year", "Carbon a year (kg)"]);
    let (h, c, p, a) = year(doc, &NO_CHANGE);
    if a < 1e-6 {
        none_yet(&mut r);
        return r;
    }
    let (price, co2) = (doc.setting_num("Energy Settings", "Energy price per kWh", 1, 0.25), doc.setting_num("Energy Settings", "Carbon of energy (kg/kWh)", 1, 0.3));
    for (n, x) in [("Heating", h), ("Cooling", c), ("Lights and equipment", p), ("Whole building", h + c + p)] {
        r.row(&[n.into(), s(x, 0), s(x / a, 1), s(x * price, 0), s(x * co2, 0)]);
    }
    r.note(format!("{:.0} m² of rooms. A degree-day estimate from the Energy Settings table.", a));
    r
}
fn scenarios(doc: &Doc) -> Report {
    let mut r = Report::new("Manage Scenarios", &["Scenario", "Heating (kWh)", "Cooling (kWh)", "Whole building (kWh)", "Change"]);
    let sets: &[(&str, &[(&str, f64)])] = &[
        ("As designed", &[]),
        ("Better walls and roof", &[("Wall U-value (W/m²K)", 0.15), ("Roof U-value (W/m²K)", 0.1)]),
        ("Triple glazing", &[("Window U-value (W/m²K)", 0.8), ("Window solar share", 0.4)]),
        ("Airtight with heat recovery", &[("Outside air (changes an hour)", 0.15)]),
        ("Sun-control glass", &[("Window solar share", 0.25)]),
        ("All together", &[("Wall U-value (W/m²K)", 0.15), ("Roof U-value (W/m²K)", 0.1), ("Window U-value (W/m²K)", 0.8), ("Window solar share", 0.3), ("Outside air (changes an hour)", 0.15)]),
    ];
    let mut base = 0.0;
    for (name, set) in sets {
        let (h, c, p, a) = year(doc, &|n| set.iter().find(|x| x.0 == n).map(|x| x.1));
        if a < 1e-6 {
            none_yet(&mut r);
            return r;
        }
        let t = h + c + p;
        if base == 0.0 {
            base = t;
        }
        r.row(&[name.to_string(), s(h, 0), s(c, 0), s(t, 0), format!("{:+.0}%", (t / base - 1.0) * 100.0)]);
    }
    r.note("The same building with other parts. Change the starting values in Energy Settings.");
    r
}

// ---------- structure ----------

fn own_weight(doc: &Doc) -> f64 {
    doc.elems.iter().filter(|e| matches!(e.kind, Kind::Wall | Kind::Floor | Kind::Roof | Kind::Column | Kind::StructColumn | Kind::Beam | Kind::Brace | Kind::Foundation | Kind::WallFooting)).map(|e| {
        let mat = doc.materials_of(e).into_iter().next().unwrap_or_default();
        doc.volume(e) * M3 * doc.setting_num("Material Assets", &mat, 2, 1500.0) * 9.81 / 1000.0
    }).sum()
}
/// All loads in kN by case.
fn by_case(doc: &Doc) -> BTreeMap<String, f64> {
    let mut m: BTreeMap<String, f64> = BTreeMap::new();
    for e in &doc.elems {
        let f = match e.kind {
            Kind::PointLoad => e.num("Force Z (kN)", -10.0),
            Kind::LineLoad => e.num("Force Z (kN/m)", -5.0) * doc.length(e) * M,
            Kind::AreaLoad => e.num("Force Z (kN/m²)", -2.0) * doc.area(e) * M2,
            _ => continue,
        };
        let c = if e.prop("Load Case").is_empty() { "Live".to_string() } else { e.prop("Load Case").to_string() };
        *m.entry(c).or_default() -= f;
    }
    let g = own_weight(doc);
    for r in doc.table("Load Cases") {
        let k: f64 = r.get(2).and_then(|s| s.trim().parse().ok()).unwrap_or(0.0);
        if k != 0.0 {
            *m.entry(r[0].clone()).or_default() += g * k;
        }
    }
    m
}
fn loads(doc: &Doc) -> Report {
    let mut r = Report::new("Loads Report", &["Case or combination", "Downward (kN)"]);
    let m = by_case(doc);
    for (c, x) in &m {
        r.row(&[c.clone(), s(*x, 1)]);
    }
    let cases = ["Dead", "Live", "Snow", "Wind", "Earthquake"];
    for c in doc.table("Load Combinations") {
        let t: f64 = cases.iter().enumerate().map(|(i, n)| c.get(i + 1).and_then(|s| s.trim().parse::<f64>().ok()).unwrap_or(0.0) * m.get(*n).copied().unwrap_or(0.0)).sum();
        r.row(&[format!("Combination {}", c[0]), s(t, 1)]);
    }
    let n = doc.elems.iter().filter(|e| e.kind == Kind::Support).count();
    r.note(format!("Own weight of the structure: {:.1} kN (from the volumes and Material Assets). {} boundary condition(s) placed.", own_weight(doc), n));
    r
}
/// Bending of one member on two supports under the loads that stand on it:
/// greatest moment (kNm), greatest shear (kN).
pub fn beam_forces(len: f64, line: f64, points: &[(f64, f64)]) -> (f64, f64) {
    let ra = line * len * 0.5 + points.iter().map(|(x, p)| p * (len - x) / len).sum::<f64>();
    let rb = line * len + points.iter().map(|p| p.1).sum::<f64>() - ra;
    let mut most: f64 = 0.0;
    for i in 0..=200 {
        let x = len * i as f64 / 200.0;
        let m = ra * x - line * x * x * 0.5 - points.iter().filter(|p| p.0 < x).map(|p| p.1 * (x - p.0)).sum::<f64>();
        most = most.max(m);
    }
    for (x, _) in points {
        let m = ra * x - line * x * x * 0.5 - points.iter().filter(|p| p.0 < *x).map(|p| p.1 * (x - p.0)).sum::<f64>();
        most = most.max(m);
    }
    (most, ra.abs().max(rb.abs()))
}
fn member_check(doc: &Doc) -> Report {
    let mut r = Report::new("Member Check", &["Member", "Span (m)", "Line load (kN/m)", "Point loads (kN)", "Moment (kNm)", "Shear (kN)", "Needs W (cm³)", "Needs I (cm⁴)"]);
    let g = |n: &str, u: f64| doc.setting_num("Structural Settings", n, 1, u);
    let (fy, e_mod, defl) = (g("Steel strength (N/mm²)", 235.0), g("Steel stiffness (N/mm²)", 210000.0), g("Largest deflection, span /", 300.0));
    let members: Vec<&Element> = doc.elems.iter().filter(|e| matches!(e.kind, Kind::AnaMember) && e.pts.len() >= 2 && e.pts[0].dist(e.pts[1]) > 0.5).collect();
    let (members, from) = if members.is_empty() { (doc.elems.iter().filter(|e| e.kind == Kind::Beam && e.pts.len() >= 2).collect(), "beams") } else { (members, "analytical members") };
    for m in &members {
        let (a, b) = (m.pts[0], m.pts[1]);
        let len = a.dist(b) * M;
        let mut line = 0.0;
        let mut pts = vec![];
        for l in doc.elems.iter().filter(|l| l.level == m.level) {
            match l.kind {
                Kind::LineLoad if l.pts.len() >= 2 && l.pts.iter().all(|p| seg_dist(*p, a, b) < 1.0) => line -= l.num("Force Z (kN/m)", -5.0) * (doc.length(l) * M / len).min(1.0),
                Kind::PointLoad if seg_dist(l.pts[0], a, b) < 1.0 => pts.push((seg_closest(l.pts[0], a, b).1 * len, -l.num("Force Z (kN)", -10.0))),
                Kind::AreaLoad if pt_in_poly(a.lerp(b, 0.5), &l.pts) => {
                    // the load goes to the members over it by their length
                    let total: f64 = members.iter().filter(|x| x.level == l.level && pt_in_poly(x.pts[0].lerp(x.pts[1], 0.5), &l.pts)).map(|x| doc.length(x) * M).sum();
                    line -= l.num("Force Z (kN/m²)", -2.0) * doc.area(l) * M2 / total.max(0.1);
                }
                _ => {}
            }
        }
        if line.abs() < 1e-9 && pts.is_empty() {
            continue;
        }
        let (mo, v) = beam_forces(len, line, &pts);
        // an even load of the same moment gives the stiffness: f = 5 M L² / (48 E I)
        let inertia = 5.0 * mo * 1e6 * (len * 1000.0).powi(2) / (48.0 * e_mod * (len * 1000.0 / defl));
        r.row_of(&[m.id], &[format!("{} {}", m.ty, m.id), s(len, 2), s(line, 2), s(pts.iter().map(|p| p.1).sum(), 1), s(mo, 1), s(v, 1), s(mo * 1e6 / fy / 1000.0, 0), s(inertia / 1e4, 0)]);
    }
    r.note(format!("{} of {} {} carry loads. Each is taken as one span on two supports, with the loads as they are entered (no safety factors).", r.rows.len(), members.len(), from));
    r
}
fn bars(doc: &Doc) -> Report {
    let mut r = Report::new("Bar List", &["Type", "Diameter (mm)", "Bars", "Length (m)", "Weight (kg)"]);
    let g = |n: &str, u: f64| doc.setting_num("Reinforcement Settings", n, 1, u);
    let (stock, lap, dens) = (g("Stock length (mm)", 12000.0) / 1000.0, g("Lap length, times the diameter", 50.0), g("Bar weight (kg/m³)", 7850.0));
    let mut m: BTreeMap<(String, i64), (f64, f64, Vec<Id>)> = BTreeMap::new();
    for e in doc.elems.iter().filter(|e| matches!(e.kind, Kind::Rebar | Kind::RebarArea) && !e.ty.contains("Coupler")) {
        let d = e.w * M;
        let mut each = doc.length(e) * M;
        let mut n = e.num("Number", 1.0);
        if e.kind == Kind::RebarArea {
            let first = e.pts.get(1).map(|p| (*p - e.pts[0]).angle()).unwrap_or(0.0);
            let ways: &[f64] = if e.ty.contains("Path") { &[PI / 2.0] } else { &[0.0, PI / 2.0] };
            let l: Vec<f64> = ways.iter().flat_map(|w| crate::render::hatch(&e.pts, e.d.max(0.1), first + w)).map(|x| x.0.dist(x.1) * M).collect();
            n = l.len() as f64;
            each = if n > 0.0 { l.iter().sum::<f64>() / n } else { 0.0 };
        } else if e.ty.contains("Stirrup") {
            each = 2.0 * (e.num("Link Width (mm)", 200.0) + e.num("Link Height (mm)", 400.0)) / 1000.0 + 20.0 * d;
        } else {
            each = each.max(e.num("Rise (mm)", 0.0) / 1000.0) + if e.ty.contains("Hooks") { 2.0 * e.h.max(mm(100.0)) * M } else { 0.0 };
        }
        // longer than a delivered bar: each joint laps
        each += ((each / stock).ceil() - 1.0).max(0.0) * lap * d;
        let x = m.entry((e.ty.clone(), (d * 1000.0).round() as i64)).or_default();
        x.0 += n;
        x.1 += n * each;
        x.2.push(e.id);
    }
    let mut all = 0.0;
    for ((t, d), (n, l, ids)) in m {
        let w = l * PI * 0.25 * (d as f64 / 1000.0).powi(2) * dens;
        all += w;
        r.row_of(&ids, &[t, d.to_string(), s(n, 0), s(l, 1), s(w, 0)]);
    }
    r.note(format!("{:.0} kg of reinforcement in all.", all));
    r
}
/// The carbon of one element's materials (kgCO2e), and whether every material was known.
fn carbon_of(doc: &Doc, e: &Element, assets: &[Vec<String>]) -> (f64, bool) {
    let v = doc.volume(e) * M3;
    if v <= 0.0 {
        return (0.0, true);
    }
    let layers = doc.layers.iter().find(|l| l.0 == e.kind && l.1 == e.ty).map(|l| l.2.clone()).unwrap_or_default();
    let total: f64 = layers.iter().map(|l| l.1).sum();
    let parts: Vec<(String, f64)> = if total > 1e-6 {
        layers.into_iter().map(|(n, t)| (n, v * t / total)).collect()
    } else {
        vec![(doc.materials_of(e).into_iter().next().unwrap_or_default(), v)]
    };
    let mut sum = 0.0;
    let mut known = true;
    for (n, v) in parts {
        let low = n.to_lowercase();
        let row = assets.iter().find(|a| a[0] == n).or_else(|| assets.iter().filter(|a| !low.is_empty() && low.contains(&a[0].to_lowercase())).max_by_key(|a| a[0].len()));
        match row.and_then(|a| a.get(5)).and_then(|x| x.trim().parse::<f64>().ok()) {
            Some(c) => sum += v * c,
            None => known = false,
        }
    }
    (sum, known)
}
/// Forma-like results view: the carbon by category, each row selecting its elements.
fn carbon_view(doc: &Doc) -> Report {
    let mut r = Report::new("Carbon Results", &["Category", "Elements", "Carbon (kgCO2e)", "Share"]);
    let assets = doc.table("Material Assets");
    let mut by: BTreeMap<String, (Vec<Id>, f64)> = BTreeMap::new();
    let mut unknown = 0;
    for e in doc.elems.iter().filter(|e| !e.kind.is_anno() && !e.linked && !matches!(e.kind, Kind::Room | Kind::Space | Kind::Mass | Kind::Topo) && e.prop("In Parts").is_empty()) {
        let (c, known) = carbon_of(doc, e, &assets);
        unknown += (!known) as usize;
        if c > 0.0 {
            let x = by.entry(e.kind.label().to_string()).or_default();
            x.0.push(e.id);
            x.1 += c;
        }
    }
    let all: f64 = by.values().map(|x| x.1).sum();
    let mut rows: Vec<(String, (Vec<Id>, f64))> = by.into_iter().collect();
    rows.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
    for (k, (ids, c)) in rows {
        r.row_of(&ids, &[k, ids.len().to_string(), s(c, 0), format!("{:.0}%", if all > 0.0 { c / all * 100.0 } else { 0.0 })]);
    }
    r.row(&["All".into(), String::new(), s(all, 0), "100%".into()]);
    r.note(format!("Volumes times the numbers in Material Assets; click a row to select its elements{}.", if unknown > 0 { format!(". {} element(s) have a material not in that table", unknown) } else { String::new() }));
    r
}
fn carbon(doc: &Doc) -> Report {
    let mut r = Report::new("Total Carbon Analysis", &["Material", "Volume (m³)", "Weight (t)", "Carbon (kgCO2e)", "Cost"]);
    let mut m: BTreeMap<String, f64> = BTreeMap::new();
    for e in doc.elems.iter().filter(|e| !e.kind.is_anno() && !e.linked && !matches!(e.kind, Kind::Room | Kind::Space | Kind::Mass | Kind::Topo) && e.prop("In Parts").is_empty()) {
        let v = doc.volume(e) * M3;
        if v <= 0.0 {
            continue;
        }
        let layers = doc.layers.iter().find(|l| l.0 == e.kind && l.1 == e.ty).map(|l| l.2.clone()).unwrap_or_default();
        let total: f64 = layers.iter().map(|l| l.1).sum();
        if total > 1e-6 {
            for (n, t) in layers {
                *m.entry(if n.is_empty() { "(no material)".into() } else { n }).or_default() += v * t / total;
            }
        } else {
            *m.entry(doc.materials_of(e).into_iter().next().unwrap_or("(no material)".into())).or_default() += v;
        }
    }
    let assets = doc.table("Material Assets");
    let mut sum = (0.0, 0.0);
    let mut unknown = 0;
    for (n, v) in m {
        // the row of that name, else one whose name is part of it
        let low = n.to_lowercase();
        let row = assets.iter().find(|a| a[0] == n).or_else(|| assets.iter().filter(|a| low.contains(&a[0].to_lowercase())).max_by_key(|a| a[0].len()));
        let g = |i: usize| row.and_then(|a| a.get(i)).and_then(|x| x.trim().parse::<f64>().ok()).unwrap_or(0.0);
        unknown += row.is_none() as usize;
        sum = (sum.0 + v * g(5), sum.1 + v * g(4));
        r.row(&[n, s(v, 2), s(v * g(2) / 1000.0, 2), if row.is_some() { s(v * g(5), 0) } else { "not known".into() }, s(v * g(4), 0)]);
    }
    let (h, c, p, _) = year(doc, &NO_CHANGE);
    let run = (h + c + p) * doc.setting_num("Energy Settings", "Carbon of energy (kg/kWh)", 1, 0.3);
    r.row(&["All materials".into(), String::new(), String::new(), s(sum.0, 0), s(sum.1, 0)]);
    r.row(&["Running the building for 50 years".into(), String::new(), String::new(), s(run * 50.0, 0), String::new()]);
    r.note(format!("Volumes times the numbers in Material Assets{}.", if unknown > 0 { format!("; {} material(s) are not in that table", unknown) } else { String::new() }));
    r
}

// ---------- ways out ----------

/// Doors that lead outside on a level: one side is in no closed region.
pub fn exits(doc: &Doc, level: Id) -> Vec<(Id, P2, P2)> {
    let faces = doc.level_faces(level);
    doc.elems
        .iter()
        .filter(|d| d.kind == Kind::Door && d.host.and_then(|h| doc.get(h)).map(|h| h.level == level).unwrap_or(false))
        .filter_map(|d| {
            let (c, _, n, hw) = doc.hosted_frame(d)?;
            let side = |k: f64| c + n * ((hw + 1.5) * k);
            let inside = |p: P2| faces.iter().any(|f| pt_in_poly(p, f));
            match (inside(side(1.0)), inside(side(-1.0))) {
                (true, false) => Some((d.id, side(1.0), side(-1.0))),
                (false, true) => Some((d.id, side(-1.0), side(1.0))),
                _ => None,
            }
        })
        .collect()
}
/// The shortest way out of every room of a level: room, exit, path.
pub fn ways_out(doc: &Doc, level: Id) -> Vec<(Id, Option<(Id, Vec<P2>)>)> {
    let out = exits(doc, level);
    doc.elems
        .iter()
        .filter(|e| e.kind == Kind::Room && e.level == level && !e.pts.is_empty())
        .map(|r| {
            let long = |w: &[P2]| w.windows(2).map(|x| x[0].dist(x[1])).sum::<f64>();
            let best = out.iter().filter_map(|(d, _, outside)| Some((*d, doc.path_of_travel(level, r.pts[0], *outside)?))).min_by(|a, b| long(&a.1).total_cmp(&long(&b.1)));
            (r.id, best)
        })
        .collect()
}
fn routes(doc: &Doc, active: Id) -> Report {
    let level = doc.view(active).filter(|v| v.kind.is_plan()).map(|v| v.level).or(doc.levels.first().map(|l| l.id)).unwrap_or(0);
    let mut r = Report::new("Route Analysis", &["Room", "Way out (m)", "Time (s)", "Finding"]);
    for (id, best) in ways_out(doc, level) {
        let e = doc.get(id).unwrap();
        let name = format!("{} {}", e.mark, e.text);
        match best {
            Some((_, w)) => {
                let l: f64 = w.windows(2).map(|x| x[0].dist(x[1])).sum();
                r.row_of(&[id], &[name, s(l * M, 1), s((l / crate::more::WALK_SPEED).ceil(), 0), if l * M > 30.0 { "longer than 30 m".into() } else { "in order".into() }]);
            }
            None => r.row_of(&[id], &[name, "-".into(), "-".into(), "no way out on this level".into()]),
        }
    }
    r.note(format!("{} from the middle of each room to the nearest outside door, at walking pace. {} outside door(s).", doc.level_name(level), exits(doc, level).len()));
    r
}
fn rooms(doc: &Doc, sel: &[Id]) -> Report {
    let mut r = Report::new("Room Report", &["Number", "Name", "Level", "Area", "Perimeter", "Volume"]);
    for e in doc.elems.iter().filter(|e| matches!(e.kind, Kind::Room | Kind::Space | Kind::Area) && (sel.is_empty() || sel.contains(&e.id))) {
        let size = doc.room_size(e);
        r.row_of(&[e.id], &[e.mark.clone(), e.text.clone(), doc.level_name(e.level), size.map(|x| doc.area_text(x.0)).unwrap_or("not enclosed".into()), size.map(|x| fmt_len(x.1, doc.units)).unwrap_or_default(), fmt_vol(doc.volume(e), doc.units)]);
    }
    r.note(format!("{} rooms, spaces and areas.", r.rows.len()));
    r
}
fn everything(doc: &Doc) -> Report {
    let mut r = Report::new("Project Report", &["Category", "Type", "Count", "Length", "Area", "Volume"]);
    let mut m: BTreeMap<(&str, String), (usize, f64, f64, f64, Vec<Id>)> = BTreeMap::new();
    for e in doc.elems.iter().filter(|e| !e.kind.is_anno() && !e.linked) {
        let x = m.entry((e.kind.label(), e.ty.clone())).or_default();
        x.0 += 1;
        if e.kind.geo() == Geo::Line {
            x.1 += doc.length(e);
        }
        x.2 += doc.area(e);
        x.3 += doc.volume(e);
        x.4.push(e.id);
    }
    for ((k, t), (n, l, a, v, ids)) in m {
        let some = |x: f64, t: String| if x > 0.0 { t } else { String::new() };
        r.row_of(&ids, &[k.into(), t, n.to_string(), some(l, fmt_len(l, doc.units)), some(a, doc.area_text(a)), some(v, fmt_vol(v, doc.units))]);
    }
    r.note(format!("{}: {} level(s), {} view(s) and sheet(s).", doc.info.name, doc.levels.len(), doc.views.len()));
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_beam_bends_as_the_textbook_says() {
        let (m, v) = beam_forces(8.0, 5.0, &[]);
        assert!((m - 40.0).abs() < 1e-6 && (v - 20.0).abs() < 1e-6);
        let (m, v) = beam_forces(6.0, 0.0, &[(3.0, 12.0)]);
        assert!((m - 18.0).abs() < 1e-6 && (v - 6.0).abs() < 1e-6);
    }
    #[test]
    fn friction_in_a_duct_is_about_what_tables_give() {
        // 500 L/s through a 315 mm round duct: tables give about 1.4 to 1.6 Pa/m at 6.4 m/s
        let (v, p) = loss(0.5, 0.315, 0.315, true, 1.0, 0.00009, 1.2, 1.5e-5);
        assert!((v - 6.416).abs() < 0.01 && p > 1.3 && p < 1.7, "{} {}", v, p);
    }
    #[test]
    fn flows_add_up_toward_the_machine() {
        let mut d = Doc::new(UnitSys::Metric);
        let l = d.levels[0].id;
        let mut add = |k: Kind, pts: Vec<P2>| {
            let mut e = d.make(k, l, None);
            e.pts = pts;
            e.off = 9.0;
            let i = e.id;
            d.elems.push(e);
            i
        };
        add(Kind::MechEquip, vec![p2(0.0, 0.0)]);
        let main = add(Kind::Duct, vec![p2(0.0, 0.0), p2(20.0, 0.0)]);
        let side = add(Kind::Duct, vec![p2(20.0, 0.0), p2(20.0, 10.0)]);
        add(Kind::AirTerminal, vec![p2(20.0, 10.0)]);
        add(Kind::AirTerminal, vec![p2(10.0, 0.0)]);
        let n = networks(&d, Kind::Duct);
        assert_eq!(n.len(), 1);
        let (q, _) = flows(&d, &n[0], Kind::Duct);
        assert_eq!((q[&main], q[&side]), (200.0, 100.0));
    }
    #[test]
    fn the_sample_house_has_heat_loads_and_ways_out() {
        let d = Doc::sample();
        let list = shells(&d);
        assert!(!list.is_empty());
        let h: f64 = list.iter().map(|x| heat(&d, x, &NO_CHANGE).heating).sum();
        assert!(h > 500.0 && h < 100000.0, "{}", h);
        for id in ["check_ducts", "check_pipes", "check_circuits", "system_browser", "sizing", "pressure_loss", "panel_schedules", "energy_model", "heating_cooling", "systems_analysis", "scenarios", "load_report", "loads_report", "carbon", "carbon_view", "results_explorer", "bar_list", "route_analysis", "project_report", "rooms_report"] {
            let r = run(id, &d, &[], d.views[0].id).unwrap();
            assert!(!r.notes.is_empty() && r.rows.iter().all(|x| x.len() == r.head.len()), "{}", id);
            assert_eq!(r.rows.len(), r.ids.len());
            assert!(r.html().contains("</table>"));
        }
    }
}
