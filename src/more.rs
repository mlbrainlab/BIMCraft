//! A second set of tools: ceilings found from the walls, beam systems, trimming to one line,
//! scaling, callouts, groups, view templates, graphics set by element, path of travel and more.
//! The parts that only change the project are functions of `Doc`, so they can be tested.

use crate::app::*;
use crate::geom::*;
use crate::model::*;
use crate::render::*;
use crate::units::*;
use eframe::egui;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// Tools that work by clicking in a drawing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Extra {
    AutoCeiling,
    MirrorPick,
    TrimOne,
    TrimMany,
    SplitGap,
    MeasureAlong,
    Scale,
    SpotCoord,
    SpotSlope,
    MaterialTag,
    BeamSystem,
    Callout,
    NewElevation,
    Travel,
}

/// What the tools of this file remember between clicks.
pub struct MoreState {
    pub gap: f64,
    pub beam_gap: f64,
    pub factor: f64,
    pub by_number: bool,
    pub copies: usize,
    pub copy_gap: f64,
    pub find: String,
    pub swap: String,
    pub case: bool,
    pub here: bool,
    pub name: String,
    pub picked: HashSet<Id>,
    pub look: Look,
    pub whole_kind: bool,
    pub along: Vec<Id>,
}
impl Default for MoreState {
    fn default() -> Self {
        MoreState {
            gap: mm(25.0),
            beam_gap: mm(1800.0),
            factor: 2.0,
            by_number: false,
            copies: 1,
            copy_gap: mm(300.0),
            find: String::new(),
            swap: String::new(),
            case: false,
            here: false,
            name: String::new(),
            picked: HashSet::new(),
            look: Look::default(),
            whole_kind: false,
            along: vec![],
        }
    }
}

/// Walking speed used by Path of Travel, in feet a second (3 miles an hour).
pub const WALK_SPEED: f64 = 4.4;

/// Devices that are placed as electrical fixtures of their own type: command, type name.
const DEVICES: &[(&str, &str)] = &[
    ("dev_comm", "Communication Device"),
    ("dev_data", "Data Device"),
    ("dev_fire", "Fire Alarm Device"),
    ("dev_light", "Lighting Switch"),
    ("dev_nurse", "Nurse Call Device"),
    ("dev_security", "Security Device"),
    ("dev_phone", "Telephone Device"),
    ("dev_control", "Mechanical Control Device"),
];

fn is_run(k: Kind) -> bool {
    matches!(k, Kind::Duct | Kind::Pipe | Kind::CableTray | Kind::Conduit)
}

impl Doc {
    /// Makes a line element end (or begin) where it meets the line through `a` and `b`,
    /// keeping the part that was clicked. False when the two run the same way.
    pub fn extend_to(&mut self, id: Id, clicked: P2, a: P2, b: P2) -> bool {
        let Some(e) = self.get(id).filter(|e| e.kind.geo() == Geo::Line && e.pts.len() >= 2).cloned() else { return false };
        let Some((x, _, _)) = line_isect(e.pts[0], e.pts[1], a, b) else { return false };
        let dir = e.pts[1] - e.pts[0];
        let l2 = dir.dot(dir).max(1e-12);
        let (tc, tx) = ((clicked - e.pts[0]).dot(dir) / l2, (x - e.pts[0]).dot(dir) / l2);
        let keep_start = tc < tx;
        if let Some(m) = self.get_mut(id) {
            m.pts[if keep_start { 1 } else { 0 }] = x;
        }
        if !keep_start {
            // doors and windows are measured from the start of the wall
            let shift = (x - e.pts[0]).dot(dir.norm());
            for h in self.elems.iter_mut().filter(|h| h.host == Some(id) && h.kind.geo() == Geo::Hosted) {
                if let Some(q) = h.pts.first_mut() {
                    q.x -= shift;
                }
            }
        }
        true
    }

    /// Cuts a wall or line in two and leaves an open joint between the halves. A door or
    /// window that would stand in the joint stops it.
    pub fn split_with_gap(&mut self, id: Id, at: P2, gap: f64) -> Result<Id, &'static str> {
        let Some(e) = self.get(id).filter(|e| e.kind.geo() == Geo::Line && e.pts.len() >= 2 && !matches!(e.kind, Kind::Stair | Kind::Ramp | Kind::SectionMark)).cloned() else { return Err("Split works on walls, beams, pipes and lines.") };
        let (a, b) = (e.pts[0], e.pts[1]);
        let len = a.dist(b);
        let cut = seg_closest(at, a, b).1 * len;
        let (from, to) = (cut - gap * 0.5, cut + gap * 0.5);
        if from < 0.05 || to > len - 0.05 {
            return Err("Click further from the ends.");
        }
        let hosted = |h: &Element| h.host == Some(id) && h.kind.geo() == Geo::Hosted && !h.pts.is_empty();
        if self.elems.iter().any(|h| hosted(h) && h.pts[0].x + h.w * 0.5 > from && h.pts[0].x - h.w * 0.5 < to) {
            return Err("A door or window is in the way there.");
        }
        let dir = (b - a).norm();
        let new = self.new_id();
        for h in self.elems.iter_mut().filter(|h| hosted(h)) {
            if h.pts[0].x > to {
                h.pts[0].x -= to;
                h.host = Some(new);
            }
        }
        if let Some(m) = self.get_mut(id) {
            m.pts[1] = a + dir * from;
        }
        let mut e2 = e;
        e2.id = new;
        e2.pts = vec![a + dir * to, b];
        self.elems.push(e2);
        Ok(new)
    }

    /// Scales elements about a point. Sizes that belong to a type (how thick a wall is, how
    /// wide a door) stay; lengths, outlines, places and pictures change.
    pub fn scale_elements(&mut self, ids: &[Id], about: P2, by: f64) -> usize {
        let set: HashSet<Id> = ids.iter().copied().collect();
        let mut n = 0;
        for e in &mut self.elems {
            if e.pinned {
                continue;
            }
            if e.kind.geo() == Geo::Hosted {
                // a door keeps its share of the wall's length
                if e.host.map(|h| set.contains(&h)).unwrap_or(false) {
                    e.pts.iter_mut().for_each(|p| p.x *= by);
                }
            } else if set.contains(&e.id) {
                e.pts.iter_mut().for_each(|p| *p = about + (*p - about) * by);
                if e.kind == Kind::Image {
                    e.w *= by;
                    e.h *= by;
                }
                n += 1;
            }
        }
        n
    }

    /// Copies of the chosen runs beside them, each `gap` further out. Runs that meet at a
    /// corner keep meeting: their copies are lengthened or shortened to the new corner.
    pub fn parallel_runs(&mut self, ids: &[Id], copies: usize, gap: f64) -> Vec<Id> {
        let runs: Vec<Element> = self.elems.iter().filter(|e| ids.contains(&e.id) && is_run(e.kind) && e.pts.len() >= 2 && e.pts[0].dist(e.pts[1]) > 1e-6).cloned().collect();
        let near = |a: P2, b: P2| a.dist(b) < 0.02;
        // which side of each run is "out": the same side all along a chain of runs
        let mut side = vec![0.0f64; runs.len()];
        for start in 0..runs.len() {
            if side[start] != 0.0 {
                continue;
            }
            side[start] = 1.0;
            let mut todo = vec![start];
            while let Some(i) = todo.pop() {
                for j in 0..runs.len() {
                    if side[j] != 0.0 {
                        continue;
                    }
                    let (p, q) = (&runs[i].pts, &runs[j].pts);
                    let onward = near(p[1], q[0]) || near(p[0], q[1]);
                    let facing = near(p[1], q[1]) || near(p[0], q[0]);
                    if onward || facing {
                        side[j] = if onward { side[i] } else { -side[i] };
                        todo.push(j);
                    }
                }
            }
        }
        let mut made = vec![];
        for c in 1..=copies {
            let moved: Vec<(P2, P2)> = runs.iter().zip(&side).map(|(r, s)| {
                let out = (r.pts[1] - r.pts[0]).norm().perp() * (s * gap * c as f64);
                (r.pts[0] + out, r.pts[1] + out)
            }).collect();
            for (i, r) in runs.iter().enumerate() {
                let mut ends = [moved[i].0, moved[i].1];
                for (k, end) in ends.iter_mut().enumerate() {
                    let met = runs.iter().enumerate().find(|(j, o)| *j != i && (near(o.pts[0], r.pts[k]) || near(o.pts[1], r.pts[k])));
                    if let Some((j, _)) = met {
                        if let Some((x, _, _)) = line_isect(moved[i].0, moved[i].1, moved[j].0, moved[j].1) {
                            *end = x;
                        }
                    }
                }
                let mut e = r.clone();
                e.id = self.new_id();
                e.group = 0;
                e.pts = ends.to_vec();
                made.push(e.id);
                self.elems.push(e);
            }
        }
        made
    }

    /// Runs of ducts, pipes, trays and conduits with an end that meets nothing.
    pub fn open_ends(&self) -> Vec<Id> {
        let runs: Vec<&Element> = self.elems.iter().filter(|e| is_run(e.kind) && !e.linked && e.pts.len() >= 2).collect();
        let things: Vec<&Element> = self.elems.iter().filter(|e| matches!(e.kind, Kind::AirTerminal | Kind::MechEquip | Kind::Plumbing | Kind::Sprinkler | Kind::ElecEquip | Kind::ElecFixture | Kind::Light) && !e.pts.is_empty()).collect();
        let met = |r: &Element, p: P2| {
            runs.iter().any(|o| o.id != r.id && o.level == r.level && (o.kind == r.kind) && (o.off - r.off).abs() < (o.h + r.h).max(0.5) && seg_dist(p, o.pts[0], o.pts[1]) < (o.w.max(r.w) * 0.5).max(0.1))
                || things.iter().any(|t| t.level == r.level && t.pts[0].dist(p) < t.w.max(t.d) * 0.75 + 0.1)
        };
        runs.iter().filter(|r| !met(r, r.pts[0]) || !met(r, r.pts[1])).map(|r| r.id).collect()
    }

    /// The beams of a beam system: parallel to the first side of the outline, evenly spaced,
    /// never further apart than `gap`, none on the edges themselves.
    pub fn beam_lines(outline: &[P2], gap: f64) -> Vec<(P2, P2)> {
        if outline.len() < 3 || gap < 1e-3 {
            return vec![];
        }
        let along = (outline[1] - outline[0]).norm();
        let across = along.perp();
        let offs: Vec<f64> = outline.iter().map(|p| (*p - outline[0]).dot(across)).collect();
        let (lo, hi) = (offs.iter().copied().fold(f64::MAX, f64::min), offs.iter().copied().fold(f64::MIN, f64::max));
        let bays = ((hi - lo) / gap - 1e-6).ceil().clamp(1.0, 2000.0);
        let mut out = vec![];
        for i in 1..bays as usize {
            let at = lo + (hi - lo) * i as f64 / bays;
            let mut cuts = vec![];
            for k in 0..outline.len() {
                let m = (k + 1) % outline.len();
                let (d0, d1) = (offs[k] - at, offs[m] - at);
                if (d0 > 0.0) != (d1 > 0.0) {
                    cuts.push((outline[k].lerp(outline[m], d0 / (d0 - d1)) - outline[0]).dot(along));
                }
            }
            cuts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            for c in cuts.chunks_exact(2).filter(|c| c[1] - c[0] > 0.05) {
                out.push((outline[0] + across * at + along * c[0], outline[0] + across * at + along * c[1]));
            }
        }
        out
    }

    /// The words of a spot coordinate or a spot slope, one line each.
    pub fn spot_lines(&self, e: &Element) -> Vec<String> {
        let p = e.pts.first().copied().unwrap_or(p2(0.0, 0.0));
        if e.ty.starts_with("Spot Coordinate") {
            return vec![format!("N {}", fmt_len(p.y, self.units)), format!("E {}", fmt_len(p.x, self.units))];
        }
        let slope = e.host.and_then(|h| self.get(h)).map(|h| self.slope_of(h)).unwrap_or(0.0);
        if slope.abs() < 1e-6 {
            return vec!["No slope".into()];
        }
        match self.units {
            UnitSys::Metric => vec![format!("{:.1}%  ({:.1}°)", slope * 100.0, slope.atan().to_degrees())],
            UnitSys::Imperial => vec![format!("{:.2}\" / 1'-0\"", slope * 12.0)],
        }
    }
    /// Rise over run of a sloping element; 0 for a level one.
    pub fn slope_of(&self, e: &Element) -> f64 {
        match e.kind {
            Kind::Ramp | Kind::Stair if e.pts.len() >= 2 => {
                let (lo, hi) = self.z_range(e);
                let run = if e.kind == Kind::Stair { let c = self.stair_calc(e); c.run.max(c.tread) } else { e.pts[0].dist(e.pts[1]) };
                if run > 1e-6 { (hi - lo) / run } else { 0.0 }
            }
            Kind::Roof => e.slope,
            _ => 0.0,
        }
    }

    /// Swaps words in text notes and 3D text; gives how many places changed.
    pub fn replace_text(&mut self, find: &str, swap: &str, case: bool, view: Option<Id>) -> usize {
        if find.is_empty() {
            return 0;
        }
        let mut n = 0;
        for e in self.elems.iter_mut().filter(|e| matches!(e.kind, Kind::Text | Kind::ModelText) && view.map(|v| e.view == Some(v)).unwrap_or(true)) {
            let (text, k) = swap_words(&e.text, find, swap, case);
            if k > 0 {
                e.text = text;
                n += k;
            }
        }
        n
    }

    /// Puts copies of notes, lines, dimensions and tags of one drawing into another.
    pub fn copy_notes(&mut self, from: Id, to: Id) -> usize {
        let notes: Vec<Element> = self.elems.iter().filter(|e| e.view == Some(from)).cloned().collect();
        let map: HashMap<Id, Id> = notes.iter().map(|e| (e.id, self.new_id())).collect();
        let mut groups = HashMap::new();
        let n = notes.len();
        for mut e in notes {
            e.id = map[&e.id];
            e.view = Some(to);
            if let Some(h) = e.host.and_then(|h| map.get(&h)) {
                e.host = Some(*h);
            }
            if e.group != 0 {
                e.group = *groups.entry(e.group).or_insert_with(|| self.new_id());
            }
            self.elems.push(e);
        }
        n
    }

    /// Every element of the groups that any of these belong to, after the ones given.
    pub fn with_groups(&self, ids: &[Id]) -> Vec<Id> {
        let groups: HashSet<Id> = self.elems.iter().filter(|e| e.group != 0 && ids.contains(&e.id)).map(|e| e.group).collect();
        let mut out = ids.to_vec();
        if !groups.is_empty() {
            out.extend(self.elems.iter().filter(|e| groups.contains(&e.group) && !ids.contains(&e.id)).map(|e| e.id));
        }
        out
    }

    /// The shortest way on foot between two points of a level: round walls, columns and
    /// furniture, and through doors. None when there is no way.
    pub fn path_of_travel(&self, level: Id, a: P2, b: P2) -> Option<Vec<P2>> {
        let here = |e: &&Element| e.level == level && !e.demolished && !e.linked;
        let walls: Vec<&Element> = self.elems.iter().filter(here).filter(|e| matches!(e.kind, Kind::Wall | Kind::CurtainWall) && e.pts.len() >= 2).collect();
        let boxes: Vec<Vec<P2>> = self.elems.iter().filter(here).filter(|e| matches!(e.kind, Kind::Column | Kind::StructColumn | Kind::Furniture | Kind::Plumbing | Kind::MechEquip | Kind::ElecEquip) && !e.ty.contains("Person") && !e.pts.is_empty() && e.w > 0.2 && e.d > 0.2).map(|e| rect_pts(e.pts[0], e.w, e.d, e.rot)).filter(|r| !pt_in_poly(a, r) && !pt_in_poly(b, r)).collect();
        // the part of the plan to look at: everything on the level, with room to walk around it
        let (mut lo, mut hi) = (p2(a.x.min(b.x), a.y.min(b.y)), p2(a.x.max(b.x), a.y.max(b.y)));
        for p in walls.iter().flat_map(|w| w.pts.iter()) {
            lo = p2(lo.x.min(p.x), lo.y.min(p.y));
            hi = p2(hi.x.max(p.x), hi.y.max(p.y));
        }
        (lo, hi) = (lo - p2(6.0, 6.0), hi + p2(6.0, 6.0));
        let step = ((hi.x - lo.x).max(hi.y - lo.y) / 700.0).max(0.25);
        let (nx, ny) = (((hi.x - lo.x) / step) as usize + 1, ((hi.y - lo.y) / step) as usize + 1);
        let mut shut = vec![false; nx * ny];
        let spot = |i: usize, j: usize| lo + p2(i as f64 * step, j as f64 * step);
        let mut mark = |from: P2, to: P2, inside: &dyn Fn(P2) -> bool| {
            let cell = |v: f64, l: f64, n: usize| (((v - l) / step).max(0.0) as usize).min(n - 1);
            for j in cell(from.y, lo.y, ny)..=(cell(to.y, lo.y, ny) + 1).min(ny - 1) {
                for i in cell(from.x, lo.x, nx)..=(cell(to.x, lo.x, nx) + 1).min(nx - 1) {
                    if inside(spot(i, j)) {
                        shut[j * nx + i] = true;
                    }
                }
            }
        };
        for w in &walls {
            let (p, q) = (w.pts[0], w.pts[1]);
            let len = p.dist(q);
            // (at least wide enough that no step can jump across)
            let half = (w.w * 0.5).max(step * 0.75);
            let doors: Vec<(f64, f64)> = self.elems.iter().filter(|d| d.kind == Kind::Door && d.host == Some(w.id) && !d.pts.is_empty()).map(|d| (d.pts[0].x - d.w * 0.5, d.pts[0].x + d.w * 0.5)).collect();
            let m = p2(half, half);
            mark(p2(p.x.min(q.x), p.y.min(q.y)) - m, p2(p.x.max(q.x), p.y.max(q.y)) + m, &|c| {
                let (on, t) = seg_closest(c, p, q);
                on.dist(c) <= half && !doors.iter().any(|d| t * len > d.0 && t * len < d.1)
            });
        }
        for r in &boxes {
            let (mut l, mut h) = (r[0], r[0]);
            for p in r {
                l = p2(l.x.min(p.x), l.y.min(p.y));
                h = p2(h.x.max(p.x), h.y.max(p.y));
            }
            mark(l, h, &|c| pt_in_poly(c, r));
        }
        let cell_of = |p: P2| ((((p.x - lo.x) / step).round() as usize).min(nx - 1), (((p.y - lo.y) / step).round() as usize).min(ny - 1));
        let free_near = |p: P2| {
            let (ci, cj) = cell_of(p);
            let mut best: Option<(f64, usize)> = None;
            for j in cj.saturating_sub(4)..=(cj + 4).min(ny - 1) {
                for i in ci.saturating_sub(4)..=(ci + 4).min(nx - 1) {
                    let d = spot(i, j).dist(p);
                    if !shut[j * nx + i] && best.map(|b| d < b.0).unwrap_or(true) {
                        best = Some((d, j * nx + i));
                    }
                }
            }
            best.map(|b| b.1)
        };
        let (start, goal) = (free_near(a)?, free_near(b)?);
        // the usual search: the most promising place first, by way so far and the straight rest
        let place = |n: usize| spot(n % nx, n / nx);
        let mut cost = vec![f32::MAX; nx * ny];
        let mut from = vec![u32::MAX; nx * ny];
        let mut open = BinaryHeap::new();
        cost[start] = 0.0;
        open.push((std::cmp::Reverse(0u64), start));
        while let Some((_, n)) = open.pop() {
            if n == goal {
                break;
            }
            let (i, j) = ((n % nx) as i64, (n / nx) as i64);
            for (di, dj) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (x, y) = (i + di, j + dj);
                if x < 0 || y < 0 || x >= nx as i64 || y >= ny as i64 {
                    continue;
                }
                let m = y as usize * nx + x as usize;
                // (no squeezing between two corners)
                if shut[m] || shut[j as usize * nx + x as usize] || shut[y as usize * nx + i as usize] {
                    continue;
                }
                let c = cost[n] + if di != 0 && dj != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
                if c + 1e-4 < cost[m] {
                    cost[m] = c;
                    from[m] = n as u32;
                    let rest = place(m).dist(place(goal)) / step;
                    open.push((std::cmp::Reverse(((c as f64 + rest) * 1000.0) as u64), m));
                }
            }
        }
        if cost[goal] == f32::MAX {
            return None;
        }
        let mut cells = vec![goal];
        while *cells.last()? != start {
            cells.push(from[*cells.last()?] as usize);
        }
        cells.reverse();
        let mut steps: Vec<P2> = vec![a];
        steps.extend(cells.iter().map(|c| place(*c)));
        steps.push(b);
        // pull the string tight: go straight wherever nothing is in between
        let clear = |p: P2, q: P2| {
            let n = (p.dist(q) / (step * 0.4)).ceil().max(1.0) as usize;
            (0..=n).all(|k| {
                let (i, j) = cell_of(p.lerp(q, k as f64 / n as f64));
                !shut[j * nx + i]
            })
        };
        let mut out = vec![a];
        let mut i = 0;
        while i + 1 < steps.len() {
            let mut far = i + 1;
            let mut look = i + 1;
            while look < steps.len() && (look - i < 4 || clear(steps[i], steps[look])) {
                if look == i + 1 || clear(steps[i], steps[look]) {
                    far = look;
                }
                look += 1;
            }
            out.push(steps[far]);
            i = far;
        }
        Some(out)
    }
}

/// Swaps words in a text; gives the new text and how many places changed.
pub fn swap_words(text: &str, find: &str, swap: &str, case: bool) -> (String, usize) {
    let (t, f): (Vec<char>, Vec<char>) = (text.chars().collect(), find.chars().collect());
    let same = |a: char, b: char| a == b || (!case && a.to_lowercase().eq(b.to_lowercase()));
    let (mut out, mut i, mut n) = (String::new(), 0, 0);
    while i < t.len() {
        if !f.is_empty() && i + f.len() <= t.len() && (0..f.len()).all(|k| same(t[i + k], f[k])) {
            out.push_str(swap);
            i += f.len();
            n += 1;
        } else {
            out.push(t[i]);
            i += 1;
        }
    }
    (out, n)
}

impl Extra {
    pub fn title(self) -> &'static str {
        match self {
            Extra::AutoCeiling => "Automatic Ceiling",
            Extra::MirrorPick => "Mirror - Pick Axis",
            Extra::TrimOne => "Trim/Extend Single Element",
            Extra::TrimMany => "Trim/Extend Multiple Elements",
            Extra::SplitGap => "Split with Gap",
            Extra::MeasureAlong => "Measure Along An Element",
            Extra::Scale => "Scale",
            Extra::SpotCoord => "Spot Coordinate",
            Extra::SpotSlope => "Spot Slope",
            Extra::MaterialTag => "Material Tag",
            Extra::BeamSystem => "Beam System",
            Extra::Callout => "Callout",
            Extra::NewElevation => "Elevation",
            Extra::Travel => "Path of Travel",
        }
    }
    pub fn prompt(self, need_sel: bool, first: bool) -> &'static str {
        match self {
            Extra::AutoCeiling => "Automatic Ceiling: click inside closed walls.",
            Extra::MirrorPick if need_sel => "Mirror: click an element first.",
            Extra::MirrorPick => "Mirror: click the wall, line or grid to mirror about.",
            Extra::TrimOne | Extra::TrimMany if first => "Trim/Extend: click the line to trim or extend to.",
            Extra::TrimOne => "Trim/Extend: click the element to change, on the part to keep.",
            Extra::TrimMany => "Trim/Extend: click each element to change, on the part to keep. Esc to finish.",
            Extra::SplitGap => "Split with Gap: click a wall or line where the joint should be.",
            Extra::MeasureAlong => "Measure: click walls or lines; their lengths are added up.",
            Extra::Scale if need_sel => "Scale: click an element first.",
            Extra::Scale => "Scale: click the point to scale from, then a point on the element, then where that point should go.",
            Extra::SpotCoord => "Spot Coordinate: click a point.",
            Extra::SpotSlope => "Spot Slope: click a roof, ramp or stair.",
            Extra::MaterialTag => "Material Tag: click an element.",
            Extra::BeamSystem => "Beam System: draw the outline; the beams run along its first side.",
            Extra::Callout => "Callout: click two opposite corners of the part to show larger.",
            Extra::NewElevation => "Elevation: click where to stand, then the direction to look in.",
            Extra::Travel => "Path of Travel: click the start, then the end.",
        }
    }
}

impl App {
    /// Commands of this file. False when the command is not one of them.
    pub fn more_cmd(&mut self, id: &str) -> bool {
        let tool = match id {
            "auto_ceiling" => Some(Extra::AutoCeiling),
            "mirror_pick" => Some(Extra::MirrorPick),
            "trim_one" => Some(Extra::TrimOne),
            "trim_many" => Some(Extra::TrimMany),
            "split_gap" => Some(Extra::SplitGap),
            "measure_along" => Some(Extra::MeasureAlong),
            "scale" => Some(Extra::Scale),
            "spot_coord" => Some(Extra::SpotCoord),
            "spot_slope" => Some(Extra::SpotSlope),
            "material_tag" => Some(Extra::MaterialTag),
            "beam_system" => Some(Extra::BeamSystem),
            "callout" => Some(Extra::Callout),
            "new_elevation" => Some(Extra::NewElevation),
            "travel" => Some(Extra::Travel),
            _ => None,
        };
        if let Some(t) = tool {
            self.more.along.clear();
            self.set_tool(Tool::More(t));
            self.tool_cmd = id.to_string();
            return true;
        }
        if let Some((_, name)) = DEVICES.iter().find(|d| d.0 == id) {
            if self.doc.find_type(Kind::ElecFixture, name).is_none() {
                self.doc.types.push(ElemType { kind: Kind::ElecFixture, name: name.to_string(), w: mm(120.0), h: mm(120.0), d: mm(60.0), material: "Plastic".into() });
            }
            self.cur_type.insert(Kind::ElecFixture, name.to_string());
            self.set_tool(Tool::Place(Kind::ElecFixture));
            self.tool_cmd = id.to_string();
            return true;
        }
        let v = self.av();
        match id {
            "paste_levels" | "paste_views" => {
                if self.clip.is_empty() {
                    self.status = "Nothing has been copied yet.".into();
                } else {
                    self.more.picked.clear();
                    self.dlg = Dlg::More(if id == "paste_levels" { "Select Levels" } else { "Select Views" });
                }
            }
            "parallel_runs" => {
                if self.sel.iter().any(|i| self.doc.get(*i).map(|e| is_run(e.kind)).unwrap_or(false)) {
                    self.dlg = Dlg::More("Parallel Runs");
                } else {
                    self.status = "Select pipes, conduits, ducts or cable trays first.".into();
                }
            }
            "find_replace" => self.dlg = Dlg::More("Find/Replace"),
            "sel_sets" | "sel_save" | "sel_load" => {
                self.more.name.clear();
                self.dlg = Dlg::More("Selection Sets");
            }
            "opt_add" => {
                let known = self.doc.table("Design Options").iter().any(|r| r.len() > 1 && format!("{}: {}", r[0], r[1]) == self.active_opt);
                if self.active_opt.is_empty() || !known {
                    self.status = "Choose the design option in the status bar first (it says Main Model now).".into();
                } else if self.sel.is_empty() {
                    self.status = "Select what goes into the design option first.".into();
                } else {
                    self.push_undo();
                    let (opt, ids) = (self.active_opt.clone(), self.sel.clone());
                    let mut n = 0;
                    for id in ids {
                        if let Some(e) = self.doc.get_mut(id) {
                            e.set_prop("Option", &opt);
                            n += 1;
                        }
                    }
                    self.status = format!("{n} element(s) now belong to {opt}.");
                }
            }
            "opt_pick" => {
                let opt = self.sel.first().and_then(|i| self.doc.get(*i)).map(|e| e.prop("Option").to_string()).unwrap_or_default();
                if self.sel.len() != 1 {
                    self.status = "Select one element of the design option to edit.".into();
                } else if opt.is_empty() {
                    self.status = "That element belongs to the main model, not to a design option.".into();
                } else if !self.doc.table("Design Options").iter().any(|r| r.len() > 1 && format!("{}: {}", r[0], r[1]) == opt) {
                    self.status = format!("{opt} is not one of the project's design options (Manage > Design Options).");
                } else {
                    self.active_opt = opt.clone();
                    self.status = format!("{opt} is the active design option now.");
                }
            }
            "templates" => {
                self.more.name.clear();
                self.dlg = Dlg::More("View Templates");
            }
            "override" => {
                if self.sel.iter().any(|i| self.doc.get(*i).is_some()) {
                    let first = self.sel.first().copied().unwrap_or(0);
                    self.more.look = v.looks.iter().find(|l| l.0 == first).map(|l| l.1.clone()).unwrap_or_default();
                    self.more.whole_kind = false;
                    self.dlg = Dlg::More("View-Specific Element Graphics");
                } else {
                    self.status = "Select elements first.".into();
                }
            }
            "group" => {
                let ids: Vec<Id> = self.sel.iter().copied().filter(|i| self.doc.get(*i).is_some()).collect();
                if ids.len() < 2 {
                    self.status = "Select two or more elements to group.".into();
                } else {
                    self.push_undo();
                    let g = self.doc.new_id();
                    for i in &ids {
                        if let Some(e) = self.doc.get_mut(*i) {
                            e.group = g;
                        }
                    }
                    self.status = format!("Grouped {} elements: they are now selected, moved and copied together.", ids.len());
                }
            }
            "ungroup" => {
                let ids = self.doc.with_groups(&self.sel);
                if ids.iter().any(|i| self.doc.get(*i).map(|e| e.group != 0).unwrap_or(false)) {
                    self.push_undo();
                    for i in &ids {
                        if let Some(e) = self.doc.get_mut(*i) {
                            e.group = 0;
                        }
                    }
                    self.status = "Ungrouped.".into();
                } else {
                    self.status = "Select a group first.".into();
                }
            }
            "open_ends" => {
                self.sel = self.doc.open_ends();
                self.status = match self.sel.len() {
                    0 => "Every duct, pipe, tray and conduit is connected at both ends.".into(),
                    n => format!("{} run(s) have an end that meets nothing. They are selected.", n),
                };
            }
            "dup_detail" => {
                self.push_undo();
                let mut c = v.clone();
                c.id = self.doc.new_id();
                c.name = format!("{} Copy", v.name);
                c.src = None;
                if let Some(m) = v.src.and_then(|s| self.doc.get(s)).cloned() {
                    let mark = self.doc.new_id();
                    c.src = Some(mark);
                    self.doc.elems.push(Element { id: mark, ..m });
                }
                for p in &mut c.placed {
                    p.id = self.doc.new_id();
                }
                let i = c.id;
                self.doc.views.push(c);
                let n = self.doc.copy_notes(v.id, i);
                self.open_view(i);
                self.status = format!("Copied the view with its {} note(s), lines and tags.", n);
            }
            "view_list" => {
                if let Some(i) = self.doc.views.iter().find(|x| x.sched_of == "views" && x.name == "View List").map(|x| x.id) {
                    self.open_view(i);
                } else {
                    self.push_undo();
                    let i = self.doc.new_id();
                    let col = |head: &str, what: &str| SchedCol { head: head.into(), what: what.into(), ..Default::default() };
                    let cols = vec![col("View Name", "name"), col("Associated Level", "level"), col("Scale  1 :", "scale"), col("Detail Level", "detail"), col("Sheet Number", "sheet number"), col("Sheet Name", "sheet name")];
                    self.doc.views.push(View { id: i, kind: ViewKind::Schedule, name: "View List".into(), scale: 1.0, sched_of: "views".into(), sched_cols: cols, sched_sort: vec![0], sched_group: vec![0], ..Default::default() });
                    self.open_view(i);
                }
            }
            "struct_plan" => {
                use Kind::*;
                self.push_undo();
                let off = [Furniture, Plumbing, MechEquip, AirTerminal, Sprinkler, Light, ElecFixture, ElecEquip, Duct, Pipe, CableTray, Conduit, Room, RoomSep, Ceiling, SiteComp, Railing, Generic];
                let mut last = None;
                for l in self.doc.levels.clone() {
                    let name = format!("{} - Structural", l.name);
                    if !self.doc.views.iter().any(|x| x.kind == ViewKind::Plan && x.name == name) {
                        let (i, scale) = (self.doc.new_id(), self.doc.default_scale());
                        self.doc.views.push(View { id: i, kind: ViewKind::Plan, name, level: l.id, scale, hidden_kinds: off.into_iter().collect(), ..Default::default() });
                        last.get_or_insert(i);
                    }
                }
                match last {
                    Some(i) => {
                        self.open_view(i);
                        self.status = "Made a structural plan for every level: furniture, services and rooms are switched off in it.".into();
                    }
                    None => self.status = "Every level already has a structural plan.".into(),
                }
            }
            "start_view" => {
                self.push_undo();
                self.doc.start_view = if self.doc.start_view == v.id { 0 } else { v.id };
                self.status = if self.doc.start_view == 0 { "No starting view: the project opens on its first plan.".into() } else { format!("The project now opens on \"{}\".", v.name) };
            }
            "import_image" => self.import_image(&v),
            _ => return false,
        }
        true
    }

    fn import_image(&mut self, v: &View) {
        if self.shot.is_some() {
            return;
        }
        if matches!(v.kind, ViewKind::ThreeD | ViewKind::Schedule) {
            self.status = "Open a plan, elevation, drafting view or sheet to bring a picture into.".into();
            return;
        }
        let Some(path) = crate::buttons::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "bmp"]).pick_file() else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let img = match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| image::load_from_memory(&b).map_err(|e| e.to_string())) {
            Ok(i) => i,
            Err(e) => {
                self.status = format!("Could not read that picture: {}", e);
                return;
            }
        };
        // (very large pictures are made smaller, so the project stays quick to save)
        let img = if img.width().max(img.height()) > 3000 { img.thumbnail(3000, 3000) } else { img };
        let mut png = std::io::Cursor::new(vec![]);
        if img.write_to(&mut png, image::ImageFormat::Png).is_err() || img.width() == 0 || img.height() == 0 {
            self.status = "Could not read that picture.".into();
            return;
        }
        self.push_undo();
        let pic = self.doc.new_id();
        self.doc.pictures.push(Picture { id: pic, name: name.clone(), w: img.width(), h: img.height(), png: to_base64(png.get_ref()) });
        // as wide as 100 mm on paper, in the middle of what is shown
        let w = mm(100.0) * v.scale.max(1.0);
        let h = w * img.height() as f64 / img.width() as f64;
        let c = self.cams.get(&v.id).map(|c| c.c).unwrap_or(p2(0.0, 0.0));
        let id = self.doc.new_id();
        self.doc.elems.push(Element { id, kind: Kind::Image, level: v.level, view: Some(v.id), pts: vec![c - p2(w * 0.5, h * 0.5)], host: Some(pic), w, h, ..Default::default() });
        self.sel = vec![id];
        self.status = format!("Brought in {}. Drag it into place; Scale changes its size.", name);
    }

    /// After a click or a box: a group is chosen as a whole.
    pub fn grow_groups(&mut self) {
        self.sel = self.doc.with_groups(&self.sel);
    }

    /// Ends the outline of a beam system and puts in its beams.
    pub fn finish_beams(&mut self) {
        let v = self.av();
        let pts = std::mem::take(&mut self.pts);
        let lines = Doc::beam_lines(&pts, self.more.beam_gap);
        if lines.is_empty() {
            self.status = "The outline is too small for that spacing.".into();
            return;
        }
        self.push_undo();
        let ty = self.ty_of(Kind::Beam);
        let group = self.doc.new_id();
        let n = lines.len();
        for (a, b) in lines {
            let mut e = self.doc.make(Kind::Beam, v.level, ty.as_deref());
            e.pts = vec![a, b];
            e.group = group;
            self.doc.elems.push(e);
        }
        self.status = format!("Added {} beams as one group.", n);
    }

    /// Adds lines and words to a drawing as one group; gives the group's number.
    pub fn add_note_group(&mut self, v: &View, lines: &[(P2, P2)], dashed: bool, at: P2, text: &str) -> Id {
        let group = self.doc.new_id();
        for (a, b) in lines {
            let mut e = self.doc.make(Kind::DetailLine, v.level, None);
            e.view = Some(v.id);
            e.pts = vec![*a, *b];
            e.flip = dashed;
            e.group = group;
            self.doc.elems.push(e);
        }
        let mut t = self.doc.make(Kind::Text, v.level, None);
        t.view = Some(v.id);
        t.pts = vec![at];
        t.text = text.to_string();
        t.group = group;
        self.doc.elems.push(t);
        group
    }

    #[allow(clippy::too_many_arguments)]
    pub fn more_click(&mut self, t: Extra, p: P2, raw: P2, prims: &[Prim], v: &View, cam: Cam, fill_first: bool) {
        let tol = 6.0 / cam.z;
        let u = self.doc.units;
        let plan = v.kind.is_plan();
        let flat_view = !matches!(v.kind, ViewKind::ThreeD | ViewKind::Schedule | ViewKind::Sheet);
        match t {
            Extra::AutoCeiling => {
                if !plan {
                    self.status = "Open a floor plan or a ceiling plan for this.".into();
                    return;
                }
                let mut around: Vec<Vec<P2>> = self.doc.level_faces(v.level).into_iter().filter(|f| pt_in_poly(raw, f)).collect();
                around.sort_by(|a, b| poly_area(a).abs().partial_cmp(&poly_area(b).abs()).unwrap_or(std::cmp::Ordering::Equal));
                let room = || self.doc.elems.iter().filter(|e| e.kind == Kind::Room && e.level == v.level).find_map(|e| self.doc.room_poly(e).filter(|f| pt_in_poly(raw, f)));
                let Some(outline) = around.into_iter().next().or_else(room) else {
                    self.status = "That point is not inside a closed loop of walls.".into();
                    return;
                };
                self.push_undo();
                let ty = self.ty_of(Kind::Ceiling);
                let mut e = self.doc.make(Kind::Ceiling, v.level, ty.as_deref());
                e.pts = outline;
                self.sel = vec![e.id];
                self.status = format!("Added a ceiling of {}.", self.doc.area_text(self.doc.area(&e)));
                self.doc.elems.push(e);
            }
            Extra::MirrorPick | Extra::Scale if self.sel.is_empty() => {
                if let Some(h) = pick(prims, raw, tol, fill_first) {
                    self.sel = vec![h];
                    self.grow_groups();
                    self.status = self.prompt();
                }
            }
            Extra::MirrorPick => {
                let ids = self.sel.clone();
                if !plan && ids.iter().any(|i| self.doc.get(*i).map(|e| !e.kind.is_anno()).unwrap_or(false)) {
                    self.status = "Use a floor plan to mirror building elements.".into();
                    return;
                }
                let Some((_, a, b)) = self.axis_at(prims, raw, tol * 1.5) else {
                    self.status = "Click a wall, line or grid.".into();
                    return;
                };
                self.push_undo();
                if self.keep_original {
                    let new = self.duplicate(&ids);
                    self.xform(&new, Xf::Mirror(a, b), v, false);
                    self.sel = new;
                } else {
                    self.xform(&ids, Xf::Mirror(a, b), v, false);
                }
                self.set_tool(Tool::Select);
                self.status = "Mirrored.".into();
            }
            Extra::TrimOne | Extra::TrimMany => match self.align_ref {
                None => {
                    if let Some((_, a, b)) = self.axis_at(prims, raw, tol * 1.5) {
                        self.align_ref = Some((a, b));
                        self.status = t.prompt(false, false).into();
                    }
                }
                Some((a, b)) => {
                    let Some(id) = pick(prims, raw, tol * 1.5, false) else { return };
                    let ok = self.doc.get(id).map(|e| e.kind.geo() == Geo::Line && e.pts.len() >= 2 && !matches!(e.kind, Kind::Stair | Kind::SectionMark) && !e.pinned && (plan || e.kind.is_anno())).unwrap_or(false);
                    if !ok {
                        self.status = "Trim/Extend works on walls, beams, pipes and lines.".into();
                        return;
                    }
                    self.push_undo();
                    if self.doc.extend_to(id, raw, a, b) {
                        self.status = "Changed. Click the next one, or Esc to finish.".into();
                    } else {
                        self.undo.pop();
                        self.status = "Those two run the same way, so they never meet.".into();
                    }
                    if t == Extra::TrimOne {
                        self.align_ref = None;
                    }
                }
            },
            Extra::SplitGap => {
                let Some(id) = pick(prims, raw, tol * 1.5, false) else { return };
                self.push_undo();
                let gap = self.more.gap;
                self.status = match self.doc.split_with_gap(id, p, gap) {
                    Ok(_) => format!("Split, with a joint of {}.", fmt_len(gap, u)),
                    Err(why) => {
                        self.undo.pop();
                        why.into()
                    }
                };
            }
            Extra::MeasureAlong => {
                let Some(id) = pick(prims, raw, tol * 1.5, false) else { return };
                let Some(e) = self.doc.get(id) else { return };
                if !matches!(e.kind.geo(), Geo::Line | Geo::Poly) {
                    self.status = "Click a wall, a line or something with an outline.".into();
                    return;
                }
                match self.more.along.iter().position(|i| *i == id) {
                    Some(i) => {
                        self.more.along.remove(i);
                    }
                    None => self.more.along.push(id),
                }
                let total: f64 = self.more.along.iter().filter_map(|i| self.doc.get(*i)).map(|e| if e.kind.geo() == Geo::Poly { poly_perimeter(&e.pts) } else { e.pts.windows(2).map(|w| w[0].dist(w[1])).sum() }).sum();
                self.sel = self.more.along.clone();
                self.status = format!("{} element(s), total length {}. Click more to add them.", self.sel.len(), fmt_len(total, u));
            }
            Extra::Scale => {
                let ids = self.sel.clone();
                if !plan && ids.iter().any(|i| self.doc.get(*i).map(|e| !e.kind.is_anno()).unwrap_or(false)) {
                    self.status = "Use a floor plan to scale building elements.".into();
                    return;
                }
                self.pts.push(p);
                let by = if self.more.by_number {
                    self.more.factor
                } else if self.pts.len() == 3 {
                    let before = self.pts[0].dist(self.pts[1]);
                    if before < 1e-6 { 0.0 } else { self.pts[0].dist(self.pts[2]) / before }
                } else {
                    return;
                };
                let about = self.pts[0];
                self.pts.clear();
                if !(0.001..=1000.0).contains(&by) {
                    self.status = "That would make it nothing at all. Pick points further apart.".into();
                    return;
                }
                self.push_undo();
                let n = self.doc.scale_elements(&ids, about, by);
                self.set_tool(Tool::Select);
                self.status = format!("Scaled {} element(s) by {:.3}.", n, by);
            }
            Extra::SpotCoord | Extra::SpotSlope => {
                if !flat_view || (t == Extra::SpotCoord && !plan) {
                    self.status = "Open a floor plan for this.".into();
                    return;
                }
                let host = if t == Extra::SpotSlope {
                    let h = pick(prims, raw, tol, true).filter(|i| self.doc.get(*i).map(|e| self.doc.slope_of(e) > 1e-6).unwrap_or(false));
                    if h.is_none() {
                        self.status = "Nothing sloping there. Click a roof, ramp or stair.".into();
                        return;
                    }
                    h
                } else {
                    None
                };
                self.push_undo();
                let name = if host.is_some() { "Spot Slope 2.5 mm" } else { "Spot Coordinate 2.5 mm" };
                if self.doc.find_type(Kind::SpotElev, name).is_none() {
                    self.doc.types.push(ElemType { kind: Kind::SpotElev, name: name.into(), w: 0.0, h: mm(2.5), d: 0.0, material: String::new() });
                }
                let mut e = self.doc.make(Kind::SpotElev, v.level, Some(name));
                e.view = Some(v.id);
                e.pts = vec![if host.is_some() { raw } else { p }];
                e.host = host;
                self.status = self.doc.spot_lines(&e).join("   ");
                self.doc.elems.push(e);
            }
            Extra::MaterialTag => {
                let hit = pick(prims, raw, tol, fill_first).filter(|i| self.doc.get(*i).map(|e| !e.kind.is_anno() && !self.doc.materials_of(e).is_empty()).unwrap_or(false));
                let Some(id) = hit.filter(|_| flat_view) else {
                    self.status = "Click an element that has a material.".into();
                    return;
                };
                self.push_undo();
                self.add_tag(id, raw, v.id);
                if let Some(tag) = self.doc.elems.last_mut() {
                    tag.text = MATERIAL_TAG.into();
                }
                self.status = format!("Tagged with its material ({}).", self.doc.elems.last().map(|t| self.doc.tag_text(t).replace('\n', ", ")).unwrap_or_default());
            }
            Extra::BeamSystem => {
                if !plan {
                    self.status = "Open a floor plan to draw a beam system.".into();
                    return;
                }
                if self.rect_mode {
                    self.pts.push(p);
                    if self.pts.len() == 2 {
                        let (a, b) = (self.pts[0], self.pts[1]);
                        self.pts = vec![a, p2(b.x, a.y), b, p2(a.x, b.y)];
                        self.finish_beams();
                    }
                } else if self.pts.len() >= 3 && p.dist(self.pts[0]) < 8.0 / cam.z {
                    self.finish_beams();
                } else if self.pts.last().map(|l| l.dist(p) > 1e-4).unwrap_or(true) {
                    self.pts.push(p);
                }
            }
            Extra::Callout => {
                if !matches!(v.kind, ViewKind::Plan | ViewKind::Ceiling | ViewKind::Elevation) {
                    self.status = "Callouts are drawn in a plan or an elevation.".into();
                    return;
                }
                self.pts.push(raw);
                if self.pts.len() < 2 {
                    return;
                }
                let (a, b) = (self.pts[0], self.pts[1]);
                self.pts.clear();
                let (lo, hi) = (p2(a.x.min(b.x), a.y.min(b.y)), p2(a.x.max(b.x), a.y.max(b.y)));
                if hi.x - lo.x < 0.5 || hi.y - lo.y < 0.5 {
                    self.status = "Draw a larger box.".into();
                    return;
                }
                self.push_undo();
                let mut n = 1;
                while self.doc.views.iter().any(|x| x.name == format!("Callout {} of {}", n, v.name)) {
                    n += 1;
                }
                let name = format!("Callout {} of {}", n, v.name);
                let id = self.doc.new_id();
                // twice as large as the drawing it is taken from
                self.doc.views.push(View { id, name: name.clone(), crop: Some((lo, hi)), scale: (v.scale * 0.5).max(1.0), src: None, detail: 2, placed: vec![], ..v.clone() });
                let c = [lo, p2(hi.x, lo.y), hi, p2(lo.x, hi.y)];
                let box_lines: Vec<(P2, P2)> = (0..4).map(|i| (c[i], c[(i + 1) % 4])).collect();
                self.add_note_group(v, &box_lines, true, p2(lo.x, hi.y + mm(4.5) * v.scale), &name);
                self.set_tool(Tool::Select);
                self.status = format!("Made \"{}\". It is in the Project Browser.", name);
            }
            Extra::NewElevation => {
                if !plan {
                    self.status = "Open a floor plan to add an elevation.".into();
                    return;
                }
                self.pts.push(p);
                if self.pts.len() < 2 {
                    return;
                }
                let way = raw - self.pts[0];
                self.pts.clear();
                if way.len() < 1e-6 {
                    return;
                }
                self.push_undo();
                let mut n = 1;
                while self.doc.views.iter().any(|x| x.name == format!("Elevation {}", n)) {
                    n += 1;
                }
                // (close to a quarter turn means exactly a quarter turn)
                let quarter = std::f64::consts::FRAC_PI_2;
                let near = (way.angle() / quarter).round() * quarter;
                let dir = if (way.angle() - near).abs() < 0.09 { near } else { way.angle() };
                let (id, scale) = (self.doc.new_id(), self.doc.default_scale());
                self.doc.views.push(View { id, kind: ViewKind::Elevation, name: format!("Elevation {}", n), dir: dir.rem_euclid(std::f64::consts::TAU), scale, ..Default::default() });
                self.open_view(id);
                self.set_tool(Tool::Select);
                self.status = format!("Made Elevation {}: the whole building seen in that direction.", n);
            }
            Extra::Travel => {
                if !plan {
                    self.status = "Open a floor plan for this.".into();
                    return;
                }
                self.pts.push(raw);
                if self.pts.len() < 2 {
                    return;
                }
                let (a, b) = (self.pts[0], self.pts[1]);
                self.pts.clear();
                let Some(way) = self.doc.path_of_travel(v.level, a, b) else {
                    self.status = "There is no way between those points: every way is closed by walls.".into();
                    return;
                };
                let long: f64 = way.windows(2).map(|w| w[0].dist(w[1])).sum();
                let words = format!("{}, {} s", fmt_len(long, u), (long / WALK_SPEED).ceil());
                self.push_undo();
                let lines: Vec<(P2, P2)> = way.windows(2).map(|w| (w[0], w[1])).collect();
                self.add_note_group(v, &lines, true, way[way.len() / 2] + p2(0.5, 0.5), &words);
                self.status = format!("Path of travel: {} at walking pace.", words);
            }
        }
    }

    /// The straight edge under the pointer: a grid's whole line, a wall's middle line, else
    /// the edge itself.
    fn axis_at(&self, prims: &[Prim], raw: P2, tol: f64) -> Option<(Id, P2, P2)> {
        let Some((id, a, b)) = crate::canvas::nearest_seg(prims, raw, tol, None) else {
            // inside a thick wall, away from its edges: the wall's middle line
            let e = pick(prims, raw, tol, true).and_then(|i| self.doc.get(i))?;
            return (e.kind.geo() == Geo::Line && e.pts.len() >= 2 && self.av().kind.is_plan()).then(|| (e.id, e.pts[0], e.pts[1]));
        };
        if let Some(g) = self.doc.grids.iter().find(|g| g.id == id) {
            return Some((id, g.a, g.b));
        }
        match self.doc.get(id) {
            Some(e) if e.kind.geo() == Geo::Line && e.pts.len() >= 2 && self.av().kind.is_plan() && self.tool == Tool::More(Extra::MirrorPick) => Some((id, e.pts[0], e.pts[1])),
            _ => (a.dist(b) > 1e-6).then_some((id, a, b)),
        }
    }

    /// What the options bar offers for these tools.
    pub fn more_options(&mut self, ui: &mut egui::Ui, t: Extra) {
        let u = self.doc.units;
        ui.label(egui::RichText::new(t.title()).strong());
        match t {
            Extra::SplitGap => {
                ui.label("Joint Gap:");
                crate::ui::len_edit(ui, &mut self.more.gap, u);
                self.more.gap = self.more.gap.clamp(0.005, 1.0);
            }
            Extra::BeamSystem => {
                ui.label("Beam Spacing, at most:");
                crate::ui::len_edit(ui, &mut self.more.beam_gap, u);
                self.more.beam_gap = self.more.beam_gap.clamp(0.25, 100.0);
                ui.checkbox(&mut self.rect_mode, "Rectangle");
            }
            Extra::Scale => {
                ui.radio_value(&mut self.more.by_number, false, "Graphical");
                ui.radio_value(&mut self.more.by_number, true, "Numerical");
                ui.add_enabled(self.more.by_number, egui::DragValue::new(&mut self.more.factor).speed(0.01).range(0.01..=100.0).prefix("Scale: "));
            }
            Extra::MirrorPick => {
                ui.checkbox(&mut self.keep_original, "Copy");
            }
            _ => {}
        }
    }

    /// The windows of these tools.
    pub fn more_dialog(&mut self, ui: &mut egui::Ui, which: &'static str, close: &mut bool) {
        let u = self.doc.units;
        let here = self.active;
        match which {
            "Select Levels" | "Select Views" => {
                let levels = which == "Select Levels";
                ui.label(if levels { "Paste the copied elements on:" } else { "Paste the copied notes and lines into:" });
                let list: Vec<(Id, String)> = if levels {
                    self.doc.levels.iter().rev().map(|l| (l.id, format!("{}   ({})", l.name, fmt_len(l.elev, u)))).collect()
                } else {
                    self.doc.views.iter().filter(|v| !matches!(v.kind, ViewKind::ThreeD | ViewKind::Schedule)).map(|v| (v.id, format!("{}: {}", v.kind.one(), v.name))).collect()
                };
                egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                    for (id, name) in &list {
                        let mut on = self.more.picked.contains(id);
                        if ui.checkbox(&mut on, name).changed() {
                            if on {
                                self.more.picked.insert(*id);
                            } else {
                                self.more.picked.remove(id);
                            }
                        }
                    }
                });
                if ui.add_enabled(!self.more.picked.is_empty(), egui::Button::new("OK")).clicked() {
                    let mut all = vec![];
                    let picked = self.more.picked.clone();
                    for (id, _) in list.iter().filter(|l| picked.contains(&l.0)) {
                        let mut src: Vec<Element> = self.clip.iter().filter(|e| e.kind.is_anno() != levels).cloned().collect();
                        if !levels {
                            src.iter_mut().for_each(|e| e.view = Some(*id));
                        }
                        all.extend(self.insert_copies(src, levels.then_some(*id)));
                    }
                    self.status = if all.is_empty() { if levels { "Nothing copied stands on a level: notes are pasted into views.".into() } else { "Nothing copied belongs to a view: building elements are pasted on levels.".into() } } else { format!("Pasted {} element(s).", all.len()) };
                    self.sel = all;
                    *close = true;
                }
            }
            "Parallel Runs" => {
                ui.horizontal(|ui| {
                    ui.label("Horizontal number:");
                    ui.add(egui::DragValue::new(&mut self.more.copies).range(1..=50));
                });
                ui.horizontal(|ui| {
                    ui.label("Horizontal offset:");
                    crate::ui::len_edit(ui, &mut self.more.copy_gap, u);
                });
                ui.label("A minus sign puts them on the other side.");
                if ui.button("OK").clicked() {
                    let ids = self.sel.clone();
                    let new = self.doc.parallel_runs(&ids, self.more.copies, self.more.copy_gap);
                    self.status = format!("Added {} parallel run(s).", new.len());
                    self.sel = new;
                    *close = true;
                }
            }
            "Find/Replace" => {
                egui::Grid::new("find_grid").num_columns(2).show(ui, |ui| {
                    ui.label("Find:");
                    ui.add(egui::TextEdit::singleline(&mut self.more.find).desired_width(230.0));
                    ui.end_row();
                    ui.label("Replace with:");
                    ui.add(egui::TextEdit::singleline(&mut self.more.swap).desired_width(230.0));
                    ui.end_row();
                });
                ui.checkbox(&mut self.more.case, "Match case");
                ui.checkbox(&mut self.more.here, "Only in the current view");
                let found: Vec<Id> = self.doc.elems.iter().filter(|e| matches!(e.kind, Kind::Text | Kind::ModelText) && (!self.more.here || e.view == Some(here)) && swap_words(&e.text, &self.more.find, "", self.more.case).1 > 0).map(|e| e.id).collect();
                ui.label(format!("Found in {} note(s).", found.len()));
                ui.horizontal(|ui| {
                    if ui.add_enabled(!found.is_empty(), egui::Button::new("Select All")).clicked() {
                        self.sel = found.clone();
                        self.status = format!("Selected {} note(s).", found.len());
                        *close = true;
                    }
                    if ui.add_enabled(!found.is_empty(), egui::Button::new("Replace All")).clicked() {
                        let (f, s) = (self.more.find.clone(), self.more.swap.clone());
                        let n = self.doc.replace_text(&f, &s, self.more.case, self.more.here.then_some(here));
                        self.status = format!("Replaced {} time(s).", n);
                        *close = true;
                    }
                });
            }
            "Selection Sets" => {
                let count = self.sel.iter().filter(|i| self.exists(**i)).count();
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.more.name).desired_width(190.0).hint_text("Name"));
                    if ui.add_enabled(count > 0 && !self.more.name.trim().is_empty(), egui::Button::new(format!("Save Selection ({})", count))).clicked() {
                        let name = self.more.name.trim().to_string();
                        self.doc.sel_sets.retain(|s| s.0 != name);
                        self.doc.sel_sets.push((name, self.sel.clone()));
                        self.doc.sel_sets.sort_by(|a, b| natural_cmp(&a.0, &b.0));
                        self.more.name.clear();
                    }
                });
                ui.separator();
                if self.doc.sel_sets.is_empty() {
                    ui.label("No sets are saved yet. Select some elements, type a name and save.");
                }
                let mut gone = None;
                for (i, (name, ids)) in self.doc.sel_sets.clone().into_iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.button("Select").clicked() {
                            self.sel = ids.iter().copied().filter(|i| self.exists(*i)).collect();
                            self.status = format!("Selected {} element(s) of \"{}\".", self.sel.len(), name);
                            *close = true;
                        }
                        if ui.button("Delete").clicked() {
                            gone = Some(i);
                        }
                        ui.label(format!("{}  ({})", name, ids.len()));
                    });
                }
                if let Some(i) = gone {
                    self.doc.sel_sets.remove(i);
                }
            }
            "View Templates" => {
                ui.label("A template keeps a view's scale, detail level, visual style, what is switched off and its graphics by category.");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.more.name).desired_width(190.0).hint_text("Name"));
                    if ui.add_enabled(!self.more.name.trim().is_empty(), egui::Button::new("Create from Current View")).clicked() {
                        let name = self.more.name.trim().to_string();
                        if let Some(v) = self.doc.view(here).cloned() {
                            self.doc.templates.retain(|t| t.name != name);
                            self.doc.templates.push(View { id: 0, name, ..Default::default() }.styled_as(&v));
                            self.more.name.clear();
                        }
                    }
                });
                ui.separator();
                if self.doc.templates.is_empty() {
                    ui.label("No templates yet.");
                }
                let mut gone = None;
                for (i, t) in self.doc.templates.clone().into_iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.button("Apply to Current View").clicked() {
                            if let Some(v) = self.doc.view_mut(here) {
                                *v = v.clone().styled_as(&t);
                            }
                            self.status = format!("Applied \"{}\".", t.name);
                            *close = true;
                        }
                        if ui.button("Delete").clicked() {
                            gone = Some(i);
                        }
                        ui.label(&t.name);
                    });
                }
                if let Some(i) = gone {
                    self.doc.templates.remove(i);
                }
            }
            "View-Specific Element Graphics" => {
                ui.label(format!("{} element(s) selected; this changes the current view only.", self.sel.len()));
                ui.checkbox(&mut self.more.whole_kind, "Whole categories of the selection");
                for (label, color, usual) in [("Line colour", &mut self.more.look.line, [0u8, 0, 0]), ("Surface colour", &mut self.more.look.fill, [255, 200, 120])] {
                    ui.horizontal(|ui| {
                        let mut on = color.is_some();
                        if ui.checkbox(&mut on, label).changed() {
                            *color = on.then_some(usual);
                        }
                        if let Some(c) = color {
                            ui.color_edit_button_srgb(c);
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.label("Line weight:");
                    ui.add(egui::DragValue::new(&mut self.more.look.pen).range(0..=16));
                    ui.label("(0: as it is)");
                });
                ui.checkbox(&mut self.more.look.half, "Halftone");
                ui.horizontal(|ui| {
                    let apply = ui.button("Apply").clicked();
                    let reset = ui.button("Reset").clicked();
                    if apply || reset {
                        let look = if reset { Look::default() } else { self.more.look.clone() };
                        let kinds: HashSet<Kind> = self.sel.iter().filter_map(|i| self.doc.get(*i)).map(|e| e.kind).collect();
                        let ids: Vec<Id> = self.sel.iter().copied().filter(|i| self.doc.get(*i).is_some()).collect();
                        let whole = self.more.whole_kind;
                        if let Some(v) = self.doc.view_mut(here) {
                            if whole {
                                v.kind_looks.retain(|l| !kinds.contains(&l.0));
                                if look != Look::default() {
                                    v.kind_looks.extend(kinds.iter().map(|k| (*k, look.clone())));
                                    v.kind_looks.sort_by_key(|l| l.0);
                                }
                            } else {
                                v.looks.retain(|l| !ids.contains(&l.0));
                                if look != Look::default() {
                                    v.looks.extend(ids.iter().map(|i| (*i, look.clone())));
                                }
                            }
                        }
                        self.sel.clear();
                        *close = true;
                    }
                });
            }
            _ => {}
        }
    }
}

impl View {
    /// This view with the looks of another: scale, detail, style, what is switched off and the
    /// graphics set for whole categories.
    pub fn styled_as(mut self, o: &View) -> View {
        self.scale = o.scale;
        self.detail = o.detail;
        self.style = o.style;
        self.hidden_kinds = o.hidden_kinds.clone();
        self.kind_looks = o.kind_looks.clone();
        self.phase_filter = o.phase_filter.clone();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed() -> (Doc, Id) {
        // a 20 by 10 ft room with a wall across the middle that has a 3 ft door near its end
        let mut d = Doc::new(UnitSys::Imperial);
        let l = d.levels[0].id;
        let mut walls = vec![];
        for (a, b) in [((0.0, 0.0), (20.0, 0.0)), ((20.0, 0.0), (20.0, 10.0)), ((20.0, 10.0), (0.0, 10.0)), ((0.0, 10.0), (0.0, 0.0)), ((10.0, 0.0), (10.0, 10.0))] {
            let mut w = d.make(Kind::Wall, l, None);
            w.pts = vec![p2(a.0, a.1), p2(b.0, b.1)];
            walls.push(w.id);
            d.elems.push(w);
        }
        let mut door = d.make(Kind::Door, l, None);
        door.host = Some(walls[4]);
        door.w = 3.0;
        door.pts = vec![p2(8.0, 0.0)];
        d.elems.push(door);
        (d, walls[4])
    }

    #[test]
    fn a_path_goes_through_the_door() {
        let (mut d, _) = boxed();
        let l = d.levels[0].id;
        let (a, b) = (p2(3.0, 2.0), p2(17.0, 2.0));
        let way = d.path_of_travel(l, a, b).expect("a way through the door");
        let long: f64 = way.windows(2).map(|w| w[0].dist(w[1])).sum();
        // straight would be 14 ft; by the near edge of the door (y = 6.5) it is at least 16.6
        assert!(long > 16.6 && long < 19.0, "{long}");
        assert!(way.windows(2).all(|w| (w[0].x - 10.0) * (w[1].x - 10.0) > 0.0 || { let t = (10.0 - w[0].x) / (w[1].x - w[0].x); let y = w[0].y + (w[1].y - w[0].y) * t; (6.4..=9.6).contains(&y) }), "{way:?}");
        d.elems.retain(|e| e.kind != Kind::Door);
        assert!(d.path_of_travel(l, a, b).is_none());
    }

    #[test]
    fn trimming_splitting_and_scaling_keep_doors_in_place() {
        let (mut d, mid) = boxed();
        let door = d.elems.iter().find(|e| e.kind == Kind::Door).map(|e| e.id).unwrap();
        // cut away the first 4 ft of the wall: the door stays 8 ft from the old start
        assert!(d.extend_to(mid, p2(10.0, 9.0), p2(0.0, 4.0), p2(20.0, 4.0)));
        assert!((d.get(mid).unwrap().pts[0].y - 4.0).abs() < 1e-9 && (d.get(door).unwrap().pts[0].x - 4.0).abs() < 1e-9);
        assert!(d.split_with_gap(mid, p2(10.0, 8.0), 0.1).is_err());
        let new = d.split_with_gap(mid, p2(10.0, 5.0), 0.1).unwrap();
        assert!(d.get(door).unwrap().host == Some(new) && (d.get(door).unwrap().pts[0].x - 2.95).abs() < 1e-9);
        assert!((d.get(new).unwrap().pts[0].y - 5.05).abs() < 1e-9 && (d.get(mid).unwrap().pts[1].y - 4.95).abs() < 1e-9);
        d.scale_elements(&[new], p2(10.0, 10.0), 2.0);
        assert!((d.get(new).unwrap().pts[0].y - 0.1).abs() < 1e-9 && (d.get(door).unwrap().pts[0].x - 5.9).abs() < 1e-9);
    }

    #[test]
    fn beams_fill_an_outline_evenly() {
        let l = Doc::beam_lines(&[p2(0.0, 0.0), p2(20.0, 0.0), p2(20.0, 16.0), p2(0.0, 16.0)], 6.0);
        assert!(l.len() == 2 && (l[0].0.y - 16.0 / 3.0).abs() < 1e-9 && (l[1].0.y - 32.0 / 3.0).abs() < 1e-9 && (l[0].0.dist(l[0].1) - 20.0).abs() < 1e-9);
        assert!(Doc::beam_lines(&[p2(0.0, 0.0), p2(20.0, 0.0), p2(20.0, 5.0), p2(0.0, 5.0)], 6.0).is_empty());
    }

    #[test]
    fn parallel_runs_keep_their_corners() {
        let mut d = Doc::new(UnitSys::Metric);
        let l = d.levels[0].id;
        let mut ids = vec![];
        // the second run is drawn toward the corner, the first away from its start
        for (a, b) in [((0.0, 0.0), (10.0, 0.0)), ((10.0, 8.0), (10.0, 0.0))] {
            let mut e = d.make(Kind::Pipe, l, None);
            e.pts = vec![p2(a.0, a.1), p2(b.0, b.1)];
            ids.push(e.id);
            d.elems.push(e);
        }
        let new = d.parallel_runs(&ids, 2, 1.0);
        assert_eq!(new.len(), 4);
        let pts = |i: usize| d.get(new[i]).unwrap().pts.clone();
        // one to the left of the first run: y = 1, and the corner moves to (9, 1)
        assert!((pts(0)[1].x - 9.0).abs() < 1e-9 && (pts(0)[1].y - 1.0).abs() < 1e-9 && pts(0)[1].dist(pts(1)[1]) < 1e-9, "{:?} {:?}", pts(0), pts(1));
        assert!((pts(2)[1].x - 8.0).abs() < 1e-9 && (pts(2)[1].y - 2.0).abs() < 1e-9);
        // the two pipes meet at their corner and end in the open: both count
        d.elems.retain(|e| !new.contains(&e.id));
        assert_eq!(d.open_ends().len(), 2);
    }

    /// Clicks in the view in front, the way the window does.
    fn click(app: &mut App, at: P2) {
        let v = app.av();
        let prims = view_prims(&app.doc, &v, &Hide::default());
        let Tool::More(t) = app.tool else { panic!("no tool: {}", app.status) };
        app.more_click(t, at, at, &prims, &v, Cam { c: p2(0.0, 0.0), z: 40.0 }, false);
    }

    #[test]
    fn the_tools_work_by_clicking() {
        let (d, mid) = boxed();
        let plan = d.views.iter().find(|v| v.kind == ViewKind::Plan).map(|v| v.id).unwrap();
        let mut app = App::with(d, None);
        app.open_view(plan);
        let count = |a: &App, k: Kind| a.doc.elems.iter().filter(|e| e.kind == k).count();

        // a ceiling in the left half: 10 by 10 ft, less half the thickness of the walls
        assert!(app.more_cmd("auto_ceiling"));
        click(&mut app, p2(5.0, 5.0));
        let c = app.doc.elems.last().cloned().unwrap();
        let t = app.doc.get(mid).unwrap().w;
        assert!(c.kind == Kind::Ceiling && (app.doc.area(&c) - (10.0 - t) * (10.0 - t)).abs() < 0.01, "{}", app.doc.area(&c));
        click(&mut app, p2(50.0, 50.0));
        assert!(count(&app, Kind::Ceiling) == 1 && app.status.contains("not inside"));
        app.do_undo();
        assert_eq!(count(&app, Kind::Ceiling), 0);

        // beams in a rectangle of 18 by 9 ft, at most 3 ft apart: two inside, as one group
        app.more_cmd("beam_system");
        app.more.beam_gap = 3.0;
        click(&mut app, p2(1.0, 0.5));
        click(&mut app, p2(19.0, 9.5));
        assert_eq!(count(&app, Kind::Beam), 2);
        let g = app.doc.elems.last().unwrap().group;
        app.sel = vec![app.doc.elems.last().unwrap().id];
        app.grow_groups();
        assert!(g != 0 && app.sel.len() == 2);
        app.more_cmd("ungroup");
        assert!(app.doc.elems.iter().all(|e| e.group == 0));

        // the middle wall trimmed at a line across it, then mirrored about the left wall
        let mut line = app.doc.make(Kind::DetailLine, app.doc.levels[0].id, None);
        line.view = Some(plan);
        line.pts = vec![p2(8.0, 2.0), p2(12.0, 2.0)];
        app.doc.elems.push(line);
        app.more_cmd("trim_one");
        click(&mut app, p2(8.5, 2.0));
        click(&mut app, p2(10.0, 4.5));
        assert!((app.doc.get(mid).unwrap().pts[0].y - 2.0).abs() < 1e-9, "{}", app.status);
        app.sel = vec![mid];
        app.more_cmd("mirror_pick");
        click(&mut app, p2(0.0, 3.0));
        assert!(app.doc.elems.iter().any(|e| e.kind == Kind::Wall && (e.pts[0].x + 10.0).abs() < 1e-6 && (e.pts[1].x + 10.0).abs() < 1e-6), "{}", app.status);

        // a path, its words, and a spot coordinate
        app.more_cmd("travel");
        click(&mut app, p2(3.0, 1.0));
        click(&mut app, p2(17.0, 1.0));
        assert!(app.status.starts_with("Path of travel"), "{}", app.status);
        app.more_cmd("spot_coord");
        click(&mut app, p2(3.0, 4.0));
        assert_eq!(app.doc.spot_lines(app.doc.elems.last().unwrap()), vec!["N 4' - 0\"".to_string(), "E 3' - 0\"".to_string()]);
        app.more_cmd("material_tag");
        click(&mut app, p2(20.0, 5.0));
        assert!(!app.doc.tag_text(app.doc.elems.last().unwrap()).is_empty() && app.doc.elems.last().unwrap().kind == Kind::Tag, "{}", app.status);

        // twice as large by number
        let line = app.doc.elems.iter().find(|e| e.kind == Kind::DetailLine && e.group == 0).map(|e| e.id).unwrap();
        app.sel = vec![line];
        app.more_cmd("scale");
        app.more.by_number = true;
        click(&mut app, p2(8.0, 2.0));
        assert!((app.doc.length(app.doc.get(line).unwrap()) - 8.0).abs() < 1e-9);

        // a callout shows its part at twice the scale and holds nothing from outside
        app.more_cmd("callout");
        click(&mut app, p2(8.0, -1.0));
        click(&mut app, p2(12.0, 5.0));
        let c = app.doc.views.last().cloned().unwrap();
        assert!(c.name.starts_with("Callout 1") && c.scale == app.doc.view(plan).unwrap().scale * 0.5);
        let walls: Vec<Prim> = view_prims(&app.doc, &c, &Hide::default()).into_iter().filter(|p| app.doc.get(p.id).map(|e| e.kind == Kind::Wall).unwrap_or(false)).collect();
        assert!(!walls.is_empty() && walls.iter().flat_map(|p| shape_pts(&p.shape)).all(|q| q.x > 7.9 && q.x < 12.1 && q.y < 5.1));

        // an elevation looking (about) north, and lists that open
        app.more_cmd("new_elevation");
        click(&mut app, p2(10.0, -20.0));
        click(&mut app, p2(10.1, -10.0));
        assert!(app.av().kind == ViewKind::Elevation && (app.av().dir - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        app.more_cmd("view_list");
        let (head, rows) = app.doc.schedule(&app.av());
        assert!(head[0] == "View Name" && rows.iter().any(|r| r[0] == "Elevation 1"), "{rows:?}");
        app.open_view(plan);
        app.more_cmd("dup_detail");
        let copy = app.active;
        assert!(copy != plan && app.doc.elems.iter().any(|e| e.view == Some(copy)));
        app.more_cmd("start_view");
        let doc = app.doc.clone();
        assert_eq!(App::with(doc, None).active, copy);
        app.more_cmd("struct_plan");
        assert!(app.av().name.ends_with("Structural"));
        app.more_cmd("dev_fire");
        assert!(app.tool == Tool::Place(Kind::ElecFixture) && app.ty_of(Kind::ElecFixture).as_deref() == Some("Fire Alarm Device"));
    }

    #[test]
    fn words_groups_and_looks() {
        assert_eq!(swap_words("Door, door and DOOR", "door", "gate", false), ("gate, gate and gate".into(), 3));
        assert_eq!(swap_words("Door, door", "door", "gate", true), ("Door, gate".into(), 1));
        let (mut d, mid) = boxed();
        let v = d.views[0].id;
        let first = d.elems[0].id;
        d.get_mut(mid).unwrap().group = 99;
        d.get_mut(first).unwrap().group = 99;
        assert_eq!(d.with_groups(&[mid]), vec![mid, first]);
        // a look changes the colour of that element in that view, and it is saved
        d.view_mut(v).unwrap().looks.push((mid, Look { line: Some([200, 0, 0]), ..Default::default() }));
        let d2: Doc = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert!(d2 == d);
        let prims = view_prims(&d2, d2.view(v).unwrap(), &Hide::default());
        assert!(prims.iter().filter(|p| p.id == mid).all(|p| p.color == [200, 0, 0]) && prims.iter().any(|p| p.id == first && p.color == [0, 0, 0]));
        // notes copied to another view belong to it
        let mut t = d.make(Kind::Text, d.levels[0].id, None);
        t.view = Some(v);
        t.pts = vec![p2(0.0, 0.0)];
        d.elems.push(t);
        let other = d.views[1].id;
        assert!(d.copy_notes(v, other) == 1 && d.elems.iter().filter(|e| e.view == Some(other)).count() == 1);
    }

    /// Runs every command there is, and draws the window each one opens.
    #[test]
    fn every_command_runs_and_its_window_draws() {
        use crate::catalog::*;
        use eframe::egui;
        let mut ids: Vec<&str> = every().into_iter().map(|e| e.3).chain(DROPS.iter().flat_map(|d| d.1).map(|e| e.1)).filter(|i| !i.is_empty() && *i != "exit").collect();
        ids.sort();
        ids.dedup();
        let mut quiet = vec![];
        let mut bad: Vec<String> = vec![];
        let mut titles = std::collections::BTreeSet::new();
        for id in &ids {
            for chosen in [false, true] {
                // (a picture name keeps windows of the system, saved options and other programs away)
                let mut app = App::with(Doc::sample(), Some("none.png".into()));
                let ctx = egui::Context::default();
                let wall = app.doc.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().id;
                if chosen {
                    app.sel = vec![wall];
                }
                app.status.clear();
                let (dlg, tool, view, before) = (app.dlg.clone(), app.tool, app.active, app.doc.clone());
                app.cmd(id, &ctx);
                if app.status.contains("not built") {
                    bad.push(app.status.clone());
                }
                if !chosen && app.status.is_empty() && app.dlg == dlg && app.tool == tool && app.active == view && app.doc == before {
                    quiet.push(*id);
                }
                if app.dlg != Dlg::None {
                    if let Dlg::Kit(t) = app.dlg {
                        titles.insert(t);
                    }
                    let open = app.dlg.clone();
                    let before = app.doc.clone();
                    for _ in 0..3 {
                        let _ = ctx.run_pass(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), ..Default::default() }, |ctx| app.dialogs(ctx));
                    }
                    if app.dlg != open {
                        bad.push(format!("{id}: its window closed by itself"));
                    }
                    if app.doc != before {
                        bad.push(format!("{id}: its window changes the project by only being open"));
                    }
                }
                for v in app.doc.views.clone() {
                    view_prims(&app.doc, &v, &Hide::default());
                }
            }
        }
        println!("{} commands, {} windows; without any word: {:?}", ids.len(), titles.len(), quiet);
        assert!(bad.is_empty(), "{:#?}", bad);
    }

    #[test]
    fn every_listed_command_is_known() {
        // each button and each entry of a list names a command the program has
        let src = [include_str!("app.rs"), include_str!("more.rs"), include_str!("steps.rs"), include_str!("panels.rs"), include_str!("look.rs"), include_str!("reports.rs"), include_str!("links.rs"), include_str!("team.rs"), include_str!("extras.rs"), include_str!("family_ui.rs"), include_str!("cloud.rs"), include_str!("chat.rs")].concat();
        for id in crate::catalog::every().into_iter().map(|e| e.3).chain(crate::catalog::DROPS.iter().flat_map(|d| d.1).map(|e| e.1)) {
            assert!(src.contains(&format!("\"{}\"", id)), "{id} does nothing");
        }
        for id in crate::catalog::TABS.iter().flat_map(|t| t.panels).flat_map(|p| p.btns).map(|b| b.id).chain(crate::catalog::DROPS.iter().flat_map(|d| d.1).map(|e| e.1)).chain(crate::catalog::KEYS.iter().map(|k| k.1)).filter(|i| !i.is_empty()) {
            assert!(src.contains(&format!("\"{}\"", id)), "{id} does nothing");
        }
    }
}
