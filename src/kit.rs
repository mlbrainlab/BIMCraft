//! What the third set of tools adds to a project: own values of elements, cuts, the shapes of
//! trims, masses, reinforcement, steel parts, fittings, loads and ground with heights, and
//! what a view remembers beyond its scale and style.

use crate::geom::*;
use crate::model::*;
use crate::render::{bar, Face, Solid};
use crate::units::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub type V3 = [f64; 3];

/// A piece taken out of an element: an outline seen from above and the heights it covers,
/// measured from the element's level.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Cut {
    pub pts: Vec<P2>,
    pub z0: f64,
    pub z1: f64,
    /// what made it ("Opening", "Cope", "Reveal" ...)
    #[serde(default)]
    pub what: String,
}

/// A rule of a view filter: which value, how it is compared, with what.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Filter {
    pub name: String,
    pub kinds: Vec<Kind>,
    pub field: String,
    /// "equals", "contains", "does not equal", "is greater than", "is less than"
    pub test: String,
    pub value: String,
}

/// Where a camera stands and what it looks at.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Eye {
    pub pos: V3,
    pub target: V3,
    /// how wide it sees, in degrees
    pub fov: f64,
    /// the path of a walkthrough: the places the camera passes
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<V3>,
    #[serde(default)]
    pub frame: usize,
    #[serde(default)]
    pub frames: usize,
}

/// Numbers found on a grid of places (daylight, wind, people ...), drawn as colours.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Findings {
    pub view: Id,
    pub name: String,
    pub unit: String,
    pub lo: P2,
    pub step: f64,
    pub nx: usize,
    /// row by row from the lowest; a place without a value holds a negative infinity mark (-1e30)
    pub vals: Vec<f32>,
}
pub const NO_VALUE: f32 = -1.0e30;

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Link {
    pub name: String,
    pub path: String,
    /// "Building Model", "IFC", "CAD", "Topography", "PDF", "Image", "Point Cloud", "Coordination Model"
    pub what: String,
    pub loaded: bool,
    pub ids: Vec<Id>,
    /// the view its lines are in, the unit of its file in feet (0: the file says), its page
    pub view: Id,
    pub unit: f64,
    pub page: usize,
    /// tied to its file: what comes in cannot be changed here
    pub linked: bool,
    /// where its first element came in, and how far it was moved since
    pub at: P2,
    pub by: P2,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CloudPoints {
    pub id: Id,
    pub name: String,
    pub pts: Vec<([f32; 3], [u8; 3])>,
}

/// The sun and the place on earth.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    /// hours ahead of Greenwich
    pub zone: f64,
    /// how far true north is turned from up on the drawing (radians, against the clock)
    pub north: f64,
    /// shared coordinates of the project's zero point: east, north, height (feet)
    pub shared: V3,
    pub month: u32,
    pub day: u32,
    pub hour: f64,
}
impl Default for Place {
    fn default() -> Self {
        Place { name: "Boston, MA".into(), lat: 42.36, lon: -71.06, zone: -5.0, north: 0.0, shared: [0.0; 3], month: 6, day: 21, hour: 10.0 }
    }
}

/// One box of a visual program.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Node {
    pub what: String,
    pub text: String,
    pub at: [f32; 2],
    /// which boxes feed its inputs (0: none, else place in the list + 1)
    pub from: Vec<usize>,
}

/// Everything the third set of tools keeps in a project.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DocKit {
    /// Settings kept as tables, by name; a table that is not here still has its usual rows.
    pub tables: BTreeMap<String, Vec<Vec<String>>>,
    pub filters: Vec<Filter>,
    pub findings: Vec<Findings>,
    pub links: Vec<Link>,
    pub clouds: Vec<std::sync::Arc<CloudPoints>>,
    pub place: Place,
    pub scripts: Vec<(String, String)>,
    /// the kinds of data programs store on elements: the fields of each, and what they hold
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub schemas: BTreeMap<String, BTreeMap<String, String>>,
    pub nodes: Vec<Node>,
    /// the shared folder of the team's central project
    pub central: String,
    /// the state of it this copy was last brought together with, and the number of this copy
    pub rev: usize,
    pub slot: u64,
    /// what was copied from other projects and is compared with them
    pub watched: Vec<crate::team::Watched>,
    /// height of the work plane above its level, and the level
    pub plane: (Id, f64),
    pub show_plane: bool,
    pub hide_mass: bool,
    pub smooth_ground: bool,
    pub guide: f64,
    /// pictures made by Render, newest last
    pub gallery: Vec<Id>,
    /// components made here, and the shapes they give with the values in use
    pub families: Vec<crate::family::Family>,
    pub family_shapes: ShapeStore,
}

/// What a view keeps beyond the basics.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewKit {
    pub eye: Option<Eye>,
    /// filters in use: name, look, whether what it finds shows at all
    pub filters: Vec<(String, Look, bool)>,
    /// the view this one depends on
    pub parent: Id,
    /// the scope box it is cut to
    pub scope: Id,
    pub displaced: Vec<(Id, V3)>,
    /// elements whose hidden edges show dashed
    pub through: Vec<Id>,
    /// cut shapes changed in this view
    pub profiles: Vec<(Id, Vec<P2>)>,
    /// edges drawn with another line: ends, pen (0: invisible), colour
    pub linework: Vec<(P2, P2, u8, [u8; 3])>,
    /// "" or what rooms, spaces, areas or ducts are coloured by
    pub fill: String,
    /// show the guide grid on a sheet
    pub guide: bool,
    pub flow: bool,
    pub option: String,
    pub framing: Id,
}

/// The kinds added by these tools with their usual types: name, width, height, depth (mm), material.
pub const KIT_TYPES: &[(Kind, &str, f64, f64, f64, &str)] = &[
    (Kind::Trim, "Wall Sweep 50 x 100 mm", 50.0, 100.0, 0.0, "Timber"),
    (Kind::Trim, "Cornice 120 x 150 mm", 120.0, 150.0, 0.0, "Plaster"),
    (Kind::Trim, "Fascia 25 x 200 mm", 25.0, 200.0, 0.0, "Timber"),
    (Kind::Trim, "Gutter 125 x 100 mm", 125.0, 100.0, 0.0, "Steel"),
    (Kind::Trim, "Slab Edge 150 x 300 mm", 150.0, 300.0, 0.0, "Reinforced concrete"),
    (Kind::Mass, "Mass", 0.0, 9000.0, 0.0, ""),
    (Kind::InPlace, "In-Place Component", 0.0, 1000.0, 0.0, "Timber"),
    (Kind::Rebar, "Straight Bar 16 mm", 16.0, 0.0, 200.0, "Steel"),
    (Kind::Rebar, "Stirrup 10 mm", 10.0, 0.0, 200.0, "Steel"),
    (Kind::Rebar, "Bar with Hooks 12 mm", 12.0, 150.0, 200.0, "Steel"),
    (Kind::Rebar, "Coupler 20 mm", 40.0, 0.0, 0.0, "Steel"),
    (Kind::RebarArea, "Area Reinforcement 12 mm", 12.0, 0.0, 200.0, "Steel"),
    (Kind::RebarArea, "Path Reinforcement 12 mm", 12.0, 0.0, 200.0, "Steel"),
    (Kind::RebarArea, "Fabric Sheet 6 mm", 6.0, 0.0, 150.0, "Steel"),
    (Kind::Steel, "Base Plate Connection", 300.0, 20.0, 300.0, "Steel"),
    (Kind::Steel, "End Plate Connection", 160.0, 300.0, 12.0, "Steel"),
    (Kind::Steel, "Fin Plate Connection", 100.0, 200.0, 10.0, "Steel"),
    (Kind::Steel, "Steel Plate 200 x 200 x 10", 200.0, 10.0, 200.0, "Steel"),
    (Kind::Steel, "Bolts M20, 2 x 2", 80.0, 60.0, 80.0, "Steel"),
    (Kind::Steel, "Anchors M20, 2 x 2", 200.0, 400.0, 200.0, "Steel"),
    (Kind::Steel, "Shear Studs 19 mm, row of 10", 1800.0, 100.0, 19.0, "Steel"),
    (Kind::Steel, "Fillet Weld 6 mm", 150.0, 6.0, 6.0, "Steel"),
    (Kind::Fitting, "Duct Elbow", 400.0, 300.0, 400.0, "Galvanised steel"),
    (Kind::Fitting, "Duct Tee", 400.0, 300.0, 400.0, "Galvanised steel"),
    (Kind::Fitting, "Duct Transition", 400.0, 300.0, 300.0, "Galvanised steel"),
    (Kind::Fitting, "Volume Damper", 420.0, 320.0, 150.0, "Galvanised steel"),
    (Kind::Fitting, "Fire Damper", 440.0, 340.0, 200.0, "Galvanised steel"),
    (Kind::Fitting, "Pipe Elbow", 70.0, 70.0, 70.0, "Copper"),
    (Kind::Fitting, "Pipe Tee", 80.0, 70.0, 80.0, "Copper"),
    (Kind::Fitting, "Gate Valve", 90.0, 160.0, 120.0, "Brass"),
    (Kind::Fitting, "Pump", 400.0, 450.0, 300.0, "Steel"),
    (Kind::Fitting, "Cable Tray Bend", 300.0, 100.0, 300.0, "Galvanised steel"),
    (Kind::Fitting, "Cable Tray Tee", 350.0, 100.0, 350.0, "Galvanised steel"),
    (Kind::Fitting, "Conduit Bend", 40.0, 40.0, 40.0, "Steel"),
    (Kind::Fitting, "Junction Box", 100.0, 50.0, 100.0, "Steel"),
    (Kind::Space, "Space", 0.0, 0.0, 0.0, ""),
    (Kind::Area, "Gross Building", 0.0, 0.0, 0.0, ""),
    (Kind::Area, "Rentable", 0.0, 0.0, 0.0, ""),
    (Kind::PointLoad, "Point Load", 0.0, 1000.0, 0.0, ""),
    (Kind::LineLoad, "Line Load", 0.0, 1000.0, 0.0, ""),
    (Kind::AreaLoad, "Area Load", 0.0, 1000.0, 0.0, ""),
    (Kind::Support, "Fixed", 400.0, 400.0, 400.0, ""),
    (Kind::Support, "Pinned", 400.0, 400.0, 400.0, ""),
    (Kind::Support, "Roller", 400.0, 400.0, 400.0, ""),
    (Kind::AnaMember, "Analytical Member", 60.0, 60.0, 0.0, ""),
    (Kind::AnaMember, "Analytical Link", 30.0, 30.0, 0.0, ""),
    (Kind::AnaPanel, "Analytical Panel", 0.0, 10.0, 0.0, ""),
    (Kind::Decal, "Decal", 1000.0, 1000.0, 0.0, ""),
    (Kind::Opening, "Vertical Opening", 0.0, 1000.0, 0.0, ""),
    (Kind::GlassRoof, "Curtain System 1500 x 1500 mm", 1500.0, 50.0, 1500.0, "Glass"),
    (Kind::Part, "Part", 0.0, 100.0, 0.0, ""),
    (Kind::Wire, "Arc Wire", 0.0, 0.0, 0.0, ""),
    (Kind::Wire, "Spline Wire", 0.0, 0.0, 0.0, ""),
    (Kind::Wire, "Chamfered Wire", 0.0, 0.0, 0.0, ""),
    (Kind::Symbol, "North Arrow", 15.0, 15.0, 0.0, ""),
    (Kind::Symbol, "Centreline", 8.0, 8.0, 0.0, ""),
    (Kind::Symbol, "Graphic Scale", 60.0, 5.0, 0.0, ""),
    (Kind::Symbol, "Note Circle", 8.0, 8.0, 0.0, ""),
    (Kind::DetailItem, "Brick 215 x 102 x 65", 215.0, 65.0, 0.0, ""),
    (Kind::DetailItem, "Timber Stud 100 x 50", 100.0, 50.0, 0.0, ""),
    (Kind::DetailItem, "Steel I-Section 200 x 100", 100.0, 200.0, 0.0, ""),
    (Kind::DetailItem, "Break Line", 600.0, 100.0, 0.0, ""),
    (Kind::RepeatDetail, "Brick Courses", 215.0, 65.0, 75.0, ""),
    (Kind::RepeatDetail, "Studs at 400 mm", 100.0, 50.0, 400.0, ""),
    (Kind::Insulation, "Batt Insulation 100 mm", 100.0, 0.0, 0.0, ""),
];

/// The kinds these tools add, in the order lists show them.
pub const KIT_KINDS: &[Kind] = &[
    Kind::Trim, Kind::Mass, Kind::InPlace, Kind::Rebar, Kind::RebarArea, Kind::Steel, Kind::Fitting, Kind::Space, Kind::SpaceSep, Kind::Area, Kind::AreaLine,
    Kind::PointLoad, Kind::LineLoad, Kind::AreaLoad, Kind::Support, Kind::AnaMember, Kind::AnaPanel, Kind::Decal, Kind::PointCloud, Kind::Part, Kind::Opening,
    Kind::GlassRoof, Kind::Matchline, Kind::ScopeBox, Kind::PlanRegion, Kind::Wire, Kind::Symbol, Kind::DetailItem, Kind::RepeatDetail, Kind::Insulation,
    Kind::RadDim, Kind::LegendBox, Kind::ContourLabel,
];

impl Doc {
    /// True for an element that has been taken apart: its parts are drawn in its place.
    pub fn in_parts(&self, e: &Element) -> bool {
        !e.prop("In Parts").is_empty() && self.elems.iter().any(|p| p.kind == Kind::Part && p.host == Some(e.id))
    }
}

impl Element {
    /// True for the thin grey outlines of other files an opened project names (a project
    /// linked here shows whole).
    pub fn faint(&self) -> bool {
        self.linked && self.prop("Link").is_empty()
    }
    pub fn prop(&self, name: &str) -> &str {
        self.props.get(name).map(|s| s.as_str()).unwrap_or("")
    }
    pub fn num(&self, name: &str, usual: f64) -> f64 {
        self.props.get(name).and_then(|s| s.trim().split(' ').next().and_then(|s| s.parse().ok())).unwrap_or(usual)
    }
    pub fn set_prop(&mut self, name: &str, value: impl ToString) {
        let v = value.to_string();
        if v.is_empty() {
            self.props.remove(name);
        } else {
            self.props.insert(name.to_string(), v);
        }
    }
    /// Other elements named in one of its own values ("12 40 7").
    pub fn ids_in(&self, name: &str) -> Vec<Id> {
        self.prop(name).split_whitespace().filter_map(|s| s.parse().ok()).collect()
    }
    pub fn add_id(&mut self, name: &str, id: Id) {
        let mut l = self.ids_in(name);
        if !l.contains(&id) {
            l.push(id);
        }
        self.set_prop(name, l.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(" "));
    }
    pub fn drop_id(&mut self, name: &str, id: Id) {
        let l: Vec<String> = self.ids_in(name).into_iter().filter(|i| *i != id).map(|i| i.to_string()).collect();
        self.set_prop(name, l.join(" "));
    }
}

// ---------- outlines ----------

/// A polygon as convex pieces.
pub fn convex_parts(p: &[P2]) -> Vec<Vec<P2>> {
    if p.len() < 3 {
        return vec![];
    }
    let q = ccw(p.to_vec());
    if is_convex(&q) {
        return vec![q];
    }
    triangulate(&q).iter().map(|t| ccw(vec![q[t[0]], q[t[1]], q[t[2]]])).filter(|t| poly_area(t).abs() > 1e-9).collect()
}
/// What is left of convex pieces once a convex outline is taken out of them.
pub fn take_out(pieces: Vec<Vec<P2>>, hole: &[P2]) -> Vec<Vec<P2>> {
    let hole = ccw(hole.to_vec());
    let n = hole.len();
    let mut out = vec![];
    for piece in pieces {
        if !convex_overlap(&piece, &hole, 1e-7) {
            out.push(piece);
            continue;
        }
        let mut rest = piece;
        for i in 0..n {
            let inward = (hole[(i + 1) % n] - hole[i]).norm().perp();
            let away = clip_half(&rest, hole[i], inward);
            if away.len() >= 3 && poly_area(&away).abs() > 1e-7 {
                out.push(away);
            }
            rest = clip_half(&rest, hole[i], inward * -1.0);
            if rest.len() < 3 {
                break;
            }
        }
    }
    out
}
/// A polygon without some others, as convex pieces.
pub fn poly_without(p: &[P2], holes: &[Vec<P2>]) -> Vec<Vec<P2>> {
    let mut out = convex_parts(p);
    for h in holes {
        for part in convex_parts(h) {
            out = take_out(out, &part);
        }
    }
    out
}
/// The part of a polygon inside another, as convex pieces.
pub fn poly_inside(p: &[P2], within: &[P2]) -> Vec<Vec<P2>> {
    let mut out = vec![];
    for a in convex_parts(p) {
        for b in convex_parts(within) {
            let mut r = a.clone();
            let n = b.len();
            for i in 0..n {
                r = clip_half(&r, b[i], (b[(i + 1) % n] - b[i]).norm().perp() * -1.0);
                if r.len() < 3 {
                    break;
                }
            }
            if r.len() >= 3 && poly_area(&r).abs() > 1e-7 {
                out.push(r);
            }
        }
    }
    out
}
pub fn round_pts(c: P2, r: f64, n: usize) -> Vec<P2> {
    (0..n).map(|i| c + p2(r, 0.0).rot(i as f64 * std::f64::consts::TAU / n as f64)).collect()
}
pub fn bounds(pts: &[P2]) -> (P2, P2) {
    pts.iter().fold((p2(f64::MAX, f64::MAX), p2(f64::MIN, f64::MIN)), |(l, h), p| (p2(l.x.min(p.x), l.y.min(p.y)), p2(h.x.max(p.x), h.y.max(p.y))))
}

/// Solids with some upright prisms taken out of them.
pub fn cut_solids(solids: Vec<Solid>, cuts: &[(Vec<P2>, f64, f64)]) -> Vec<Solid> {
    let mut now: Vec<Solid> = solids.into_iter().flat_map(|s| convex_parts(&s.poly).into_iter().map(move |p| Solid { poly: p, ..s.clone() })).collect();
    for (outline, c0, c1) in cuts {
        for hole in convex_parts(outline) {
            let mut next = vec![];
            for s in now {
                let (a, b) = (s.z0.max(*c0), s.z1.min(*c1));
                if b - a < 1e-6 || !convex_overlap(&s.poly, &hole, 1e-7) {
                    next.push(s);
                    continue;
                }
                if a - s.z0 > 1e-6 {
                    next.push(Solid { z1: a, ..s.clone() });
                }
                if s.z1 - b > 1e-6 {
                    next.push(Solid { z0: b, ..s.clone() });
                }
                for p in take_out(vec![s.poly.clone()], &hole) {
                    next.push(Solid { poly: p, z0: a, z1: b, ..s.clone() });
                }
            }
            now = next;
        }
    }
    now
}

/// The outside of a body made of touching pieces: faces between pieces are left out, and only
/// true edges are drawn as lines.
pub fn skin(solids: &[Solid]) -> Vec<Face> {
    // the same steps in height everywhere, so that neighbours match
    let mut zs: Vec<f64> = solids.iter().flat_map(|s| [s.z0, s.z1]).collect();
    zs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let mut parts: Vec<Solid> = vec![];
    for s in solids {
        let mut z = s.z0;
        for &t in zs.iter().filter(|t| **t > s.z0 + 1e-6 && **t < s.z1 - 1e-6) {
            parts.push(Solid { z0: z, z1: t, ..s.clone() });
            z = t;
        }
        parts.push(Solid { z0: z, ..s.clone() });
    }
    let boxes: Vec<(P2, P2)> = parts.iter().map(|s| bounds(&s.poly)).collect();
    let inside = |p: V3| -> bool {
        parts.iter().zip(&boxes).any(|(s, b)| p[2] > s.z0 && p[2] < s.z1 && p[0] > b.0.x && p[0] < b.1.x && p[1] > b.0.y && p[1] < b.1.y && pt_in_poly(p2(p[0], p[1]), &s.poly))
    };
    const E: f64 = 2.0e-3;
    // an edge counts when the body does not simply run on flat past it
    let real = |a: V3, b: V3| -> bool {
        let m = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5];
        let d = p2(b[0] - a[0], b[1] - a[1]);
        let mut n = 0;
        for i in 0..16 {
            let (s, c) = ((i as f64 + 0.37) * std::f64::consts::TAU / 16.0).sin_cos();
            let q = if d.len() < 1e-9 {
                [m[0] + c * E, m[1] + s * E, m[2]]
            } else {
                let w = d.norm().perp();
                [m[0] + w.x * c * E, m[1] + w.y * c * E, m[2] + s * E]
            };
            n += inside(q) as usize;
        }
        n != 16 && n != 8 && n != 0
    };
    let mut out = vec![];
    for s in &parts {
        let p = &s.poly;
        let m = p.len();
        for (z, up) in [(s.z1, true), (s.z0, false)] {
            let dz = if up { E } else { -E };
            // only what the pieces on the other side leave open
            let over: Vec<&Solid> = parts.iter().zip(&boxes).filter(|(o, b)| z + dz > o.z0 && z + dz < o.z1 && b.0.x < bounds(p).1.x && b.1.x > bounds(p).0.x && b.0.y < bounds(p).1.y && b.1.y > bounds(p).0.y).map(|o| o.0).collect();
            let mut open = vec![p.clone()];
            if !over.is_empty() {
                open = convex_parts(p);
                for hole in over.iter().flat_map(|o| convex_parts(&o.poly)) {
                    open = take_out(open, &hole);
                }
                open.retain(|q| poly_area(q).abs() > 1e-6);
            }
            for q in open {
                let k = q.len();
                let mut pts: Vec<V3> = q.iter().map(|q| [q.x, q.y, z]).collect();
                let edges = (0..k).map(|i| (pts[i], pts[(i + 1) % k])).filter(|(a, b)| real(*a, *b)).collect();
                if !up {
                    pts.reverse();
                }
                out.push(Face { mat: 0, uv: None, id: s.id, pts, color: s.color, alpha: s.alpha, edges: Some(edges) });
            }
        }
        for i in 0..m {
            let (a, b) = (p[i], p[(i + 1) % m]);
            let len = a.dist(b);
            if len < 1e-6 {
                continue;
            }
            // cut where neighbours have corners along this side
            let mut ts = vec![0.0, 1.0];
            for (o, bx) in parts.iter().zip(&boxes) {
                if bx.1.x < a.x.min(b.x) - E || bx.0.x > a.x.max(b.x) + E || bx.1.y < a.y.min(b.y) - E || bx.0.y > a.y.max(b.y) + E {
                    continue;
                }
                for q in &o.poly {
                    let (on, t) = seg_closest(*q, a, b);
                    if on.dist(*q) < 1e-5 && t * len > 1e-5 && (1.0 - t) * len > 1e-5 {
                        ts.push(t);
                    }
                }
            }
            ts.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
            ts.dedup_by(|x, y| (*x - *y).abs() * len < 1e-5);
            let outward = (b - a).norm().perp() * -E;
            for w in ts.windows(2) {
                let (u, v) = (a.lerp(b, w[0]), a.lerp(b, w[1]));
                let mid = u.lerp(v, 0.5) + outward;
                if inside([mid.x, mid.y, (s.z0 + s.z1) * 0.5]) {
                    continue;
                }
                let pts = vec![[u.x, u.y, s.z0], [v.x, v.y, s.z0], [v.x, v.y, s.z1], [u.x, u.y, s.z1]];
                let edges = (0..4).map(|k| (pts[k], pts[(k + 1) % 4])).filter(|(a, b)| real(*a, *b)).collect();
                out.push(Face { mat: 0, uv: None, id: s.id, pts, color: s.color, alpha: s.alpha, edges: Some(edges) });
            }
        }
    }
    out
}

/// A level or sloping face without some outlines (seen from above).
fn face_without(f: &Face, holes: &[Vec<P2>]) -> Vec<Face> {
    let flat: Vec<P2> = f.pts.iter().map(|p| p2(p[0], p[1])).collect();
    if poly_area(&flat).abs() < 1e-6 || !holes.iter().any(|h| !poly_inside(&flat, h).is_empty()) {
        return vec![f.clone()];
    }
    let o = f.pts[0];
    let n = f.normal();
    let z = |q: P2| if n[2].abs() < 1e-9 { o[2] } else { o[2] - (n[0] * (q.x - o[0]) + n[1] * (q.y - o[1])) / n[2] };
    let mut lines: Vec<(P2, P2)> = vec![];
    for p in holes.iter().map(|h| h.as_slice()).chain([flat.as_slice()]) {
        lines.extend((0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])));
    }
    poly_without(&flat, holes)
        .into_iter()
        .map(|p| {
            let m = p.len();
            let on = |a: P2, b: P2| lines.iter().any(|l| [a, b].iter().all(|q| seg_dist(*q, l.0, l.1) < 1e-5));
            let edges = (0..m).map(|i| (p[i], p[(i + 1) % m])).filter(|(a, b)| on(*a, *b)).map(|(a, b)| ([a.x, a.y, z(a)], [b.x, b.y, z(b)])).collect();
            let mut pts: Vec<V3> = p.iter().map(|q| [q.x, q.y, z(*q)]).collect();
            if n[2] < 0.0 {
                pts.reverse();
            }
            Face { pts, edges: Some(edges), ..f.clone() }
        })
        .collect()
}

/// The name of the side a face looks to, for painting one face of an element.
pub fn face_side(n: V3) -> String {
    if n[2] > 0.5 {
        "top".into()
    } else if n[2] < -0.5 {
        "bottom".into()
    } else {
        format!("{}", (n[1].atan2(n[0]).to_degrees() / 5.0).round() as i64 * 5 % 360)
    }
}

impl Doc {
    /// The outlines and heights that are taken out of an element.
    pub fn cuts_of(&self, e: &Element) -> Vec<(Vec<P2>, f64, f64)> {
        let base = self.elev(e.level);
        let mut out: Vec<(Vec<P2>, f64, f64)> = e.cuts.iter().map(|c| (c.pts.clone(), base + c.z0, base + c.z1)).collect();
        for id in e.ids_in("Cut by") {
            if let Some(o) = self.get(id).filter(|o| o.id != e.id) {
                for s in crate::render::shape_geometry(self, o).0 {
                    out.push((s.poly, s.z0, s.z1));
                }
            }
        }
        if matches!(e.kind, Kind::Floor | Kind::Roof | Kind::Ceiling) {
            let (z0, z1) = self.z_range(e);
            let (lo, hi) = bounds(&e.pts);
            for o in self.elems.iter().filter(|o| matches!(o.kind, Kind::Shaft | Kind::Opening) && o.pts.len() >= 3 && !o.demolished && !o.faint() && o.prop("Link") == e.prop("Link")) {
                let hit = if o.kind == Kind::Opening {
                    o.host == Some(e.id)
                } else {
                    let (a, b) = self.z_range(o);
                    a < z1 + 1e-6 && b > z0 - 1e-6
                };
                let (l, h) = bounds(&o.pts);
                if hit && l.x < hi.x && h.x > lo.x && l.y < hi.y && h.y > lo.y {
                    out.push((o.pts.clone(), -1.0e5, 1.0e5));
                }
            }
        }
        out
    }
    /// The area of an element's outline that openings and cuts take away.
    pub fn cut_area(&self, e: &Element) -> f64 {
        let holes: Vec<Vec<P2>> = self.cuts_of(e).into_iter().map(|c| c.0).collect();
        if holes.is_empty() || e.pts.len() < 3 {
            return 0.0;
        }
        (poly_area(&e.pts).abs() - poly_without(&e.pts, &holes).iter().map(|p| poly_area(p).abs()).sum::<f64>()).max(0.0)
    }
    pub fn table(&self, name: &str) -> Vec<Vec<String>> {
        self.kit.tables.get(name).cloned().unwrap_or_else(|| crate::panels::usual(name))
    }
    /// A value of a settings table: the row whose first cell is `row`, and the column by place.
    pub fn setting(&self, table: &str, row: &str, col: usize) -> String {
        self.table(table).iter().find(|r| r.first().map(|s| s == row).unwrap_or(false)).and_then(|r| r.get(col)).cloned().unwrap_or_default()
    }
    pub fn setting_num(&self, table: &str, row: &str, col: usize, usual: f64) -> f64 {
        let t = self.setting(table, row, col);
        t.trim().split(' ').next().and_then(|s| s.parse().ok()).unwrap_or(usual)
    }
    /// Something to read off an element by name, for filters, tags and scripts.
    pub fn value_of(&self, e: &Element, field: &str) -> String {
        let len = |x: f64| format!("{}", (x / MM * 100.0).round() / 100.0);
        match field {
            "Category" => e.kind.label().into(),
            "Type" => e.ty.clone(),
            "Mark" | "Number" => e.mark.clone(),
            "Name" | "Text" => e.text.clone(),
            "Comments" => e.comments.clone(),
            "Family" => e.family.clone(),
            "Level" => self.level_name(if let (Geo::Hosted, Some(h)) = (e.kind.geo(), e.host.and_then(|h| self.get(h))) { h.level } else { e.level }),
            "Length" => len(self.length(e)),
            "Width" => len(e.w),
            "Height" => len(e.h),
            "Offset" => len(e.off),
            "Area" => format!("{:.3}", self.area(e) * 0.09290304),
            "Volume" => format!("{:.3}", self.volume(e) * 0.028316846592),
            "Material" => self.materials_of(e).join(", "),
            "Phase" => self.phases.get((e.phase as usize).wrapping_sub(1)).cloned().unwrap_or_default(),
            "Structural" => if e.structural { "Yes" } else { "No" }.into(),
            f => e.prop(f).to_string(),
        }
    }
    pub fn passes(&self, f: &Filter, e: &Element) -> bool {
        if !f.kinds.is_empty() && !f.kinds.contains(&e.kind) {
            return false;
        }
        let v = self.value_of(e, &f.field);
        let nums = || Some((v.trim().parse::<f64>().ok()?, f.value.trim().parse::<f64>().ok()?));
        match f.test.as_str() {
            "contains" => v.to_lowercase().contains(&f.value.to_lowercase()),
            "does not equal" => !v.eq_ignore_ascii_case(&f.value),
            "is greater than" => nums().map(|(a, b)| a > b).unwrap_or(false),
            "is less than" => nums().map(|(a, b)| a < b).unwrap_or(false),
            _ => v.eq_ignore_ascii_case(&f.value) || nums().map(|(a, b)| (a - b).abs() < 1e-6).unwrap_or(false),
        }
    }
    /// The closed regions areas are found from: area boundary lines, and the walls of their level.
    pub fn bound_segs(&self, kind: Kind, level: Id) -> Vec<(P2, P2, f64)> {
        self.elems
            .iter()
            .filter(|e| e.level == level && e.pts.len() >= 2 && e.pts[0].dist(e.pts[1]) > 1e-6 && !e.demolished)
            .filter_map(|e| {
                let half = match (kind, e.kind) {
                    (Kind::Area, Kind::AreaLine) | (Kind::Space, Kind::SpaceSep) => 0.0,
                    (Kind::Area, _) => return None,
                    (_, Kind::RoomSep) => 0.0,
                    (_, Kind::Wall | Kind::CurtainWall) if e.room_bounding => e.w * 0.5,
                    _ => return None,
                };
                Some((e.pts[0], e.pts[1], half))
            })
            .collect()
    }

    // ---------- ground with heights ----------
    /// The ground as triangles between its points, inside its outline.
    pub fn ground_mesh(&self, e: &Element) -> Vec<[V3; 3]> {
        if e.p3.len() < 3 {
            return vec![];
        }
        let z0 = self.elev(e.level) + e.off;
        let pts: Vec<P2> = e.p3.iter().map(|p| p2(p[0], p[1])).collect();
        let outline = ccw(e.pts.clone());
        let mut out = vec![];
        for t in delaunay(&pts) {
            let tri = [e.p3[t[0]], e.p3[t[1]], e.p3[t[2]]].map(|p| [p[0], p[1], p[2] + z0]);
            let flat: Vec<P2> = tri.iter().map(|p| p2(p[0], p[1])).collect();
            if outline.len() < 3 || flat.iter().all(|p| pt_in_poly(*p, &outline) || (0..outline.len()).any(|i| seg_dist(*p, outline[i], outline[(i + 1) % outline.len()]) < 1e-3)) {
                let c = flat.iter().fold(p2(0.0, 0.0), |s, p| s + *p) * (1.0 / 3.0);
                if outline.len() < 3 || pt_in_poly(c, &outline) {
                    out.push(tri);
                }
                continue;
            }
            for piece in poly_inside(&flat, &outline) {
                for k in 1..piece.len() - 1 {
                    out.push([piece[0], piece[k], piece[k + 1]].map(|q| [q.x, q.y, plane_z(&tri, q)]));
                }
            }
        }
        out
    }
    /// The height of the ground (or a flat floor) at a place.
    pub fn ground_at(&self, q: P2) -> Option<f64> {
        for e in self.elems.iter().filter(|e| e.kind == Kind::Topo && e.host.is_none() && e.pts.len() >= 3) {
            if e.p3.len() < 3 {
                if pt_in_poly(q, &e.pts) {
                    return Some(self.elev(e.level) + e.off);
                }
                continue;
            }
            for t in self.ground_mesh(e) {
                if pt_in_poly(q, &[p2(t[0][0], t[0][1]), p2(t[1][0], t[1][1]), p2(t[2][0], t[2][1])]) {
                    return Some(plane_z(&t, q));
                }
            }
        }
        None
    }
    /// Contour lines of the ground: pieces with their height.
    pub fn contours(&self, e: &Element, step: f64) -> Vec<(P2, P2, f64)> {
        let mut out = vec![];
        for t in self.ground_mesh(e) {
            let (lo, hi) = t.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p[2]), h.max(p[2])));
            let mut k = (lo / step).ceil();
            while k * step <= hi && out.len() < 60000 {
                let z = k * step + 1e-7;
                let mut ends = vec![];
                for i in 0..3 {
                    let (a, b) = (t[i], t[(i + 1) % 3]);
                    if (a[2] > z) != (b[2] > z) {
                        ends.push(p2(a[0], a[1]).lerp(p2(b[0], b[1]), (z - a[2]) / (b[2] - a[2])));
                    }
                }
                if ends.len() == 2 {
                    out.push((ends[0], ends[1], k * step));
                }
                k += 1.0;
            }
        }
        out
    }
    pub fn contour_step(&self) -> f64 {
        mm(self.setting_num("Site Settings", "Contour interval (mm)", 1, 1000.0).max(10.0))
    }
}

pub fn plane_z(t: &[V3; 3], q: P2) -> f64 {
    let (a, b, c) = (p2(t[0][0], t[0][1]), p2(t[1][0], t[1][1]), p2(t[2][0], t[2][1]));
    let d = (b - a).cross(c - a);
    if d.abs() < 1e-12 {
        return t[0][2];
    }
    let (v, w) = ((q - a).cross(c - a) / d, (b - a).cross(q - a) / d);
    t[0][2] + v * (t[1][2] - t[0][2]) + w * (t[2][2] - t[0][2])
}

/// Triangles between points so that none is needlessly thin (Delaunay's rule).
pub fn delaunay(pts: &[P2]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return vec![];
    }
    let (lo, hi) = bounds(pts);
    let c = lo.lerp(hi, 0.5);
    let r = lo.dist(hi).max(1.0) * 50.0;
    // (points on a regular grid lie on shared circles: a tiny, always equal shift keeps that apart)
    let mut p: Vec<P2> = pts.iter().enumerate().map(|(i, q)| *q + p2(((i * 7919) % 1013) as f64, ((i * 104729) % 997) as f64) * (r * 1e-11)).collect();
    p.push(c + p2(-r, -r));
    p.push(c + p2(r, -r));
    p.push(c + p2(0.0, r));
    let circle = |t: &[usize; 3], p: &[P2]| -> (P2, f64) {
        let (a, b, c) = (p[t[0]], p[t[1]] - p[t[0]], p[t[2]] - p[t[0]]);
        let d = 2.0 * b.cross(c);
        if d.abs() < 1e-18 {
            return (a, f64::MAX);
        }
        let o = p2(c.y * b.dot(b) - b.y * c.dot(c), b.x * c.dot(c) - c.x * b.dot(b)) * (1.0 / d);
        (a + o, o.dot(o))
    };
    let first = [n, n + 1, n + 2];
    let mut tris = vec![(first, circle(&first, &p))];
    for i in 0..n {
        let q = p[i];
        let mut sides: HashMap<(usize, usize), (usize, usize, usize)> = HashMap::new();
        tris.retain(|(t, (o, r2))| {
            if (q - *o).dot(q - *o) >= *r2 {
                return true;
            }
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                sides.entry((a.min(b), a.max(b))).or_insert((a, b, 0)).2 += 1;
            }
            false
        });
        let mut rim: Vec<(usize, usize)> = sides.values().filter(|s| s.2 == 1).map(|s| (s.0, s.1)).collect();
        rim.sort();
        for (a, b) in rim {
            let t = if (p[b] - p[a]).cross(q - p[a]) > 0.0 { [a, b, i] } else { [b, a, i] };
            tris.push((t, circle(&t, &p)));
        }
    }
    tris.into_iter().map(|t| t.0).filter(|t| t.iter().all(|i| *i < n)).collect()
}

// ---------- shapes ----------

fn tube(id: Id, a: V3, b: V3, w: f64, color: [u8; 3], out: &mut Vec<Face>) {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if l < 1e-9 {
        return;
    }
    let flat = p2(d[0], d[1]);
    let s = if flat.len() < 1e-9 { p2(1.0, 0.0) } else { flat.norm().perp() };
    let side = [s.x * w * 0.5, s.y * w * 0.5, 0.0];
    let f = [d[0] / l, d[1] / l, d[2] / l];
    let up = [(side[1] * f[2] - side[2] * f[1]), (side[2] * f[0] - side[0] * f[2]), (side[0] * f[1] - side[1] * f[0])];
    let at = |c: V3, i: f64, j: f64| [c[0] + side[0] * i + up[0] * j, c[1] + side[1] * i + up[1] * j, c[2] + side[2] * i + up[2] * j];
    let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let top = ring.map(|(i, j)| at(a, i, j));
    let bot = ring.map(|(i, j)| at(b, i, j));
    crate::render::hexa(id, color, top, bot, out);
}
fn arrow3(id: Id, tip: V3, up: f64, color: [u8; 3], out: &mut Vec<Face>) {
    tube(id, [tip[0], tip[1], tip[2] + up], [tip[0], tip[1], tip[2] + up * 0.25], 0.06, color, out);
    let r = up.abs() * 0.1;
    let z = tip[2] + up * 0.25;
    let c = [[tip[0] - r, tip[1] - r, z], [tip[0] + r, tip[1] - r, z], [tip[0] + r, tip[1] + r, z], [tip[0] - r, tip[1] + r, z]];
    for i in 0..4 {
        let mut pts = vec![c[i], c[(i + 1) % 4], tip];
        if up > 0.0 {
            pts.reverse();
        }
        out.push(Face { mat: 0, uv: None, id, pts, color, alpha: 254, edges: None });
    }
}

thread_local! {
    static TILES: std::cell::RefCell<HashMap<(Id, usize), Option<image::RgbImage>>> = Default::default();
}
/// A stored picture made small (at most 48 across), for pictures on walls in 3D.
pub fn tiles_of(doc: &Doc, pic: Id) -> Option<image::RgbImage> {
    let p = doc.pictures.iter().find(|p| p.id == pic)?;
    TILES.with(|t| t.borrow_mut().entry((pic, p.png.len())).or_insert_with(|| image::load_from_memory(&from_base64(&p.png)).ok().map(|i| i.thumbnail(48, 48).to_rgb8())).clone())
}

/// Rings of a body that narrows or domes upward: (share of the height, share of the size).
fn rings(form: &str, taper: f64) -> Vec<(f64, f64)> {
    match form {
        "Dome" => (0..=8).map(|i| (i as f64 * std::f64::consts::FRAC_PI_2 / 8.0).sin_cos()).map(|(s, c)| (s, c.max(0.0))).collect(),
        "Pyramid" => vec![(0.0, 1.0), (1.0, 0.0)],
        _ if taper.abs() > 1e-6 => vec![(0.0, 1.0), (1.0, (1.0 - taper).max(0.0))],
        _ => vec![],
    }
}

/// The shape of the kinds these tools add. Solids are kept for sections; `true` means the
/// faces are complete and none should be made from the solids.
pub fn kit_geometry(doc: &Doc, e: &Element) -> Option<(Vec<Solid>, Vec<Face>, bool)> {
    use Kind::*;
    if !KIT_KINDS.contains(&e.kind) || e.pts.is_empty() {
        return None;
    }
    let id = e.id;
    let (z0, z1) = doc.z_range(e);
    let col = doc.color_of(e);
    let mut solids: Vec<Solid> = vec![];
    let mut faces: Vec<Face> = vec![];
    let sol = |poly: Vec<P2>, a: f64, b: f64, color: [u8; 3], alpha: u8| Solid { id, poly, z0: a, z1: b, color, alpha };
    let line = e.pts.len() >= 2;
    match e.kind {
        Trim if line => {
            let (a, b) = (e.pts[0], e.pts[1]);
            let n = (b - a).norm().perp() * if e.flip { -1.0 } else { 1.0 };
            let strip = |from: f64, to: f64, lo: f64, hi: f64| sol(vec![a + n * from, b + n * from, b + n * to, a + n * to], lo, hi, col, 255);
            if e.ty.contains("Gutter") {
                let t = mm(8.0);
                solids = vec![strip(0.0, e.w, z0, z0 + t), strip(0.0, t, z0 + t, z1), strip(e.w - t, e.w, z0 + t, z1)];
            } else if e.ty.contains("Cornice") {
                solids = vec![strip(0.0, e.w * 0.4, z0, z0 + e.h * 0.5), strip(0.0, e.w, z0 + e.h * 0.5, z1)];
            } else {
                solids = vec![strip(0.0, e.w, z0, z1)];
            }
        }
        Mass | InPlace if e.pts.len() >= 3 => {
            if e.kind == Mass && doc.kit.hide_mass {
                return Some((vec![], vec![], true));
            }
            let alpha = if e.kind == Mass { 150 } else { 255 };
            let r = rings(e.prop("Form"), e.slope);
            if r.is_empty() {
                solids.push(sol(e.pts.clone(), z0, z1, col, alpha));
            } else {
                let base = ccw(e.pts.clone());
                let c = poly_centroid(&base);
                let m = base.len();
                let ring = |k: usize| -> Vec<V3> { base.iter().map(|p| c.lerp(*p, r[k].1)).map(|p| [p.x, p.y, z0 + (z1 - z0) * r[k].0]).collect() };
                faces.push(Face { mat: 0, uv: None, id, pts: ring(0).into_iter().rev().collect(), color: col, alpha, edges: None });
                for k in 0..r.len() - 1 {
                    let (lo, hi) = (ring(k), ring(k + 1));
                    for i in 0..m {
                        let j = (i + 1) % m;
                        let pts = if r[k + 1].1 < 1e-6 { vec![lo[i], lo[j], hi[i]] } else { vec![lo[i], lo[j], hi[j], hi[i]] };
                        faces.push(Face { mat: 0, uv: None, id, pts, color: col, alpha, edges: None });
                    }
                }
                if r[r.len() - 1].1 > 1e-6 {
                    faces.push(Face { mat: 0, uv: None, id, pts: ring(r.len() - 1), color: col, alpha, edges: None });
                }
                for k in 0..12 {
                    let t = (k as f64 + 0.5) / 12.0;
                    let w = r.windows(2).find(|w| t <= w[1].0).map(|w| w[0].1 + (w[1].1 - w[0].1) * (t - w[0].0) / (w[1].0 - w[0].0).max(1e-9)).unwrap_or(0.0);
                    if w > 0.01 {
                        solids.push(sol(base.iter().map(|p| c.lerp(*p, w)).collect(), z0 + (z1 - z0) * k as f64 / 12.0, z0 + (z1 - z0) * (k + 1) as f64 / 12.0, col, alpha));
                    }
                }
                return Some((solids, faces, true));
            }
        }
        Rebar if line => {
            let (a, b) = (e.pts[0], e.pts[1]);
            let dir = (b - a).norm();
            let n = (e.num("Number", 1.0) as usize).clamp(1, 80);
            let z = z0;
            for i in 0..n {
                if e.ty.contains("Stirrup") {
                    // closed links across the member, one after another along it
                    let at = a + dir * (e.d.max(0.05) * i as f64);
                    if at.dist(a) > a.dist(b) + 1e-6 {
                        break;
                    }
                    let s = dir.perp() * (mm(e.num("Link Width (mm)", 200.0)) * 0.5);
                    let h = mm(e.num("Link Height (mm)", 400.0));
                    let c = [[(at - s).x, (at - s).y, z], [(at + s).x, (at + s).y, z], [(at + s).x, (at + s).y, z + h], [(at - s).x, (at - s).y, z + h]];
                    for k in 0..4 {
                        tube(id, c[k], c[(k + 1) % 4], e.w, col, &mut faces);
                    }
                    continue;
                }
                let o = dir.perp() * (e.d * i as f64);
                let (p, q) = (a + o, b + o);
                tube(id, [p.x, p.y, z], [q.x, q.y, z], e.w, col, &mut faces);
                if e.ty.contains("Hooks") {
                    for s in [p, q] {
                        tube(id, [s.x, s.y, z], [s.x, s.y, z + e.h.max(mm(100.0))], e.w, col, &mut faces);
                    }
                }
            }
            return Some((solids, faces, true));
        }
        RebarArea if e.pts.len() >= 3 => {
            let first = (e.pts[1] - e.pts[0]).angle();
            let ways: &[f64] = if e.ty.contains("Path") { &[std::f64::consts::FRAC_PI_2] } else { &[0.0, std::f64::consts::FRAC_PI_2] };
            for (k, w) in ways.iter().enumerate() {
                for (a, b) in crate::render::hatch(&e.pts, e.d.max(0.1), first + w).into_iter().take(400) {
                    let z = z0 + e.w * k as f64;
                    tube(id, [a.x, a.y, z], [b.x, b.y, z], e.w, col, &mut faces);
                }
            }
            return Some((solids, faces, true));
        }
        Steel => {
            let c = e.pts[0];
            let ax = p2(1.0, 0.0).rot(e.rot);
            let grid = |dx: f64, dy: f64| [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(i, j)| c + ax * (dx * i) + ax.perp() * (dy * j));
            let bolt = |q: P2, lo: f64, hi: f64, r: f64| [sol(round_pts(q, r, 6), lo, hi, [110, 112, 118], 255), sol(round_pts(q, r * 1.7, 6), hi, hi + r * 1.2, [90, 92, 98], 255)];
            if e.ty.contains("Base Plate") {
                solids.push(sol(rect_pts(c, e.w, e.d, e.rot), z0, z0 + e.h, col, 255));
                for q in grid(e.w * 0.7, e.d * 0.7) {
                    solids.extend(bolt(q, z0 - mm(150.0), z0 + e.h + mm(15.0), mm(10.0)));
                }
            } else if e.ty.contains("End Plate") || e.ty.contains("Fin Plate") {
                // an upright plate across (end plate) or along (fin plate) the beam
                let along = e.ty.contains("Fin");
                let (dx, dy) = if along { (e.w, e.d) } else { (e.d, e.w) };
                solids.push(sol(rect_pts(c, dx, dy, e.rot), z0, z1, col, 255));
                let side = if along { ax.perp() } else { ax };
                for k in [0.2, 0.5, 0.8] {
                    let z = z0 + e.h * k;
                    for s in if along { vec![0.0] } else { vec![-0.25, 0.25] } {
                        let q = c + if along { ax * 0.0 } else { ax.perp() * (e.w * s) };
                        let (p, r) = (q - side * mm(25.0), q + side * mm(25.0));
                        tube(id, [p.x, p.y, z], [r.x, r.y, z], mm(20.0), [100, 102, 108], &mut faces);
                    }
                }
            } else if e.ty.contains("Anchor") {
                for q in grid(e.w, e.d) {
                    solids.extend(bolt(q, z0 - e.h, z0 + mm(40.0), mm(10.0)));
                }
            } else if e.ty.contains("Bolts") {
                for q in grid(e.w, e.d) {
                    solids.extend(bolt(q, z0 - e.h * 0.5, z0 + e.h * 0.5, mm(10.0)));
                }
            } else if e.ty.contains("Studs") {
                for i in 0..10 {
                    let q = c + ax * (e.w * (i as f64 / 9.0 - 0.5));
                    solids.push(sol(round_pts(q, e.d * 0.5, 6), z0, z1, col, 255));
                    solids.push(sol(round_pts(q, e.d * 0.85, 6), z1 - mm(10.0), z1, col, 255));
                }
            } else {
                solids.push(sol(rect_pts(c, e.w, e.d.max(0.01), e.rot), z0, z1.max(z0 + 0.01), col, 255));
            }
        }
        Fitting => {
            let c = e.pts[0];
            let (zc, h) = (doc.elev(e.level) + e.off, e.h);
            let (lo, hi) = (zc - h * 0.5, zc + h * 0.5);
            if e.ty.contains("Elbow") || e.ty.contains("Bend") {
                solids.push(sol(round_pts(c, e.w.max(e.d) * 0.56, 8).iter().map(|p| *p).collect(), lo, hi, col, 255));
            } else if e.ty.contains("Transition") {
                let ax = p2(1.0, 0.0).rot(e.rot) * (e.d * 0.5);
                let n = p2(1.0, 0.0).rot(e.rot).perp();
                let to = mm(e.num("Second Width (mm)", e.w / MM * 0.7)) * 0.5;
                solids.push(sol(vec![c - ax - n * (e.w * 0.5), c + ax - n * to, c + ax + n * to, c - ax + n * (e.w * 0.5)], lo, hi, col, 255));
            } else if e.ty.contains("Valve") {
                solids.push(sol(rect_pts(c, e.d, e.w, e.rot), zc - e.w * 0.5, zc + e.w * 0.5, col, 255));
                solids.push(sol(round_pts(c, e.w * 0.1, 6), zc + e.w * 0.5, zc + h, col, 255));
                solids.push(sol(round_pts(c, e.w * 0.6, 10), zc + h, zc + h + mm(12.0), [200, 40, 40], 255));
            } else {
                solids.push(sol(rect_pts(c, e.d.max(0.05), e.w, e.rot), lo, hi, col, 255));
                if e.ty.contains("Damper") {
                    solids.push(sol(rect_pts(c + p2(0.0, e.w * 0.5 + mm(40.0)).rot(e.rot), mm(60.0), mm(80.0), e.rot), zc - mm(40.0), zc + mm(40.0), [200, 60, 40], 255));
                }
            }
        }
        PointLoad => {
            let up = e.h.max(1.0) * if e.num("Force Z (kN)", -10.0) > 0.0 { -1.0 } else { 1.0 };
            arrow3(id, [e.pts[0].x, e.pts[0].y, z0], up, col, &mut faces);
            return Some((solids, faces, true));
        }
        LineLoad if line => {
            let (a, b) = (e.pts[0], e.pts[1]);
            let n = ((a.dist(b) / 3.0).ceil() as usize).clamp(1, 40);
            for i in 0..=n {
                let q = a.lerp(b, i as f64 / n as f64);
                arrow3(id, [q.x, q.y, z0], e.h.max(1.0), col, &mut faces);
            }
            tube(id, [a.x, a.y, z0 + e.h.max(1.0)], [b.x, b.y, z0 + e.h.max(1.0)], 0.06, col, &mut faces);
            return Some((solids, faces, true));
        }
        AreaLoad if e.pts.len() >= 3 => {
            let m = e.pts.len();
            let top = z0 + e.h.max(1.0);
            for i in 0..m {
                let (a, b) = (e.pts[i], e.pts[(i + 1) % m]);
                arrow3(id, [a.x, a.y, z0], e.h.max(1.0), col, &mut faces);
                tube(id, [a.x, a.y, top], [b.x, b.y, top], 0.06, col, &mut faces);
            }
            let c = poly_centroid(&e.pts);
            arrow3(id, [c.x, c.y, z0], e.h.max(1.0), col, &mut faces);
            faces.push(Face { mat: 0, uv: None, id, pts: ccw(e.pts.clone()).iter().map(|p| [p.x, p.y, top]).collect(), color: col, alpha: 60, edges: None });
            return Some((solids, faces, true));
        }
        Support => {
            let c = e.pts[0];
            let (r, z) = (e.w * 0.5, doc.elev(e.level) + e.off);
            if e.ty == "Fixed" {
                solids.push(sol(rect_pts(c, e.w, e.w, 0.0), z - e.h * 0.4, z, col, 255));
            } else {
                let b = rect_pts(c, e.w, e.w, 0.0);
                for i in 0..4 {
                    let (p, q) = (b[i], b[(i + 1) % 4]);
                    faces.push(Face { mat: 0, uv: None, id, pts: vec![[p.x, p.y, z - e.h], [q.x, q.y, z - e.h], [c.x, c.y, z]], color: col, alpha: 255, edges: None });
                }
                if e.ty == "Roller" {
                    solids.push(sol(round_pts(c, r, 10), z - e.h - r * 0.6, z - e.h - r * 0.1, col, 255));
                }
            }
        }
        AnaMember if line => {
            let up = e.num("Rise (mm)", 0.0);
            tube(id, [e.pts[0].x, e.pts[0].y, z0], [e.pts[1].x, e.pts[1].y, z0 + mm(up)], e.w.max(0.05), col, &mut faces);
            return Some((solids, faces, true));
        }
        AnaPanel if e.pts.len() >= 3 => solids.push(sol(e.pts.clone(), z0, z1, col, 120)),
        Part if e.pts.len() >= 3 => solids.push(sol(e.pts.clone(), z0, z1, part_color(e).unwrap_or(col), 255)),
        GlassRoof if e.pts.len() >= 3 => {
            solids.push(sol(e.pts.clone(), z0, z0 + mm(25.0), [185, 215, 235], 110));
            let first = (e.pts[1] - e.pts[0]).angle();
            for (w, gap) in [(0.0, e.d), (std::f64::consts::FRAC_PI_2, e.w)] {
                for (a, b) in crate::render::hatch(&e.pts, gap.max(0.5), first + w).into_iter().take(300) {
                    solids.push(sol(bar(a, b, mm(50.0)), z0 - mm(50.0), z0 + mm(50.0), [90, 95, 100], 255));
                }
            }
            for i in 0..e.pts.len() {
                solids.push(sol(bar(e.pts[i], e.pts[(i + 1) % e.pts.len()], mm(60.0)), z0 - mm(60.0), z0 + mm(60.0), [90, 95, 100], 255));
            }
        }
        Decal => {
            let c = e.pts[0];
            let d = p2(1.0, 0.0).rot(e.rot);
            let out_by = mm(6.0);
            let n = d.perp() * -1.0;
            let flat = e.prop("Lies Flat") == "Yes";
            let at = |i: f64, j: f64| -> V3 {
                if flat {
                    let q = c + d * (e.w * (i - 0.5)) + d.perp() * (e.h * (j - 0.5));
                    [q.x, q.y, z0 + out_by]
                } else {
                    let q = c + d * (e.w * (i - 0.5)) + n * out_by;
                    [q.x, q.y, z0 + e.h * j]
                }
            };
            let pic = e.host_pic().and_then(|p| tiles_of(doc, p));
            match pic {
                Some(img) => {
                    let (w, h) = img.dimensions();
                    for y in 0..h {
                        for x in 0..w {
                            let (i0, i1) = (x as f64 / w as f64, (x + 1) as f64 / w as f64);
                            let (j1, j0) = (1.0 - y as f64 / h as f64, 1.0 - (y + 1) as f64 / h as f64);
                            faces.push(Face { mat: 0, uv: None, id, pts: vec![at(i0, j0), at(i1, j0), at(i1, j1), at(i0, j1)], color: img.get_pixel(x, y).0, alpha: 255, edges: Some(vec![]) });
                        }
                    }
                }
                None => faces.push(Face { mat: 0, uv: None, id, pts: vec![at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)], color: part_color(e).unwrap_or(col), alpha: 255, edges: None }),
            }
            return Some((solids, faces, true));
        }
        PointCloud => {
            if let Some(cl) = e.host_pic().and_then(|i| doc.kit.clouds.iter().find(|c| c.id == i)) {
                let s = mm(25.0);
                for (p, color) in &cl.pts {
                    let q = p2(p[0] as f64, p[1] as f64).rot(e.rot) + e.pts[0];
                    let z = p[2] as f64 + z0;
                    faces.push(Face { mat: 0, uv: None, id, pts: vec![[q.x + s, q.y, z], [q.x, q.y + s, z], [q.x - s * 0.5, q.y - s * 0.5, z + s]], color: *color, alpha: 254, edges: Some(vec![]) });
                }
            }
            return Some((solids, faces, true));
        }
        _ => return Some((solids, faces, true)),
    }
    for s in &solids {
        crate::render::solid_faces(s, &mut faces);
    }
    Some((solids, faces, true))
}

/// The faces of ground with heights, its sides down to its thickness, and of parts laid on it.
pub fn ground_faces(doc: &Doc, e: &Element) -> Option<Vec<Face>> {
    if e.kind != Kind::Topo {
        return None;
    }
    let col = part_color(e).unwrap_or_else(|| doc.color_of(e));
    if let Some(h) = e.host.and_then(|h| doc.get(h)).filter(|h| h.kind == Kind::Topo && h.p3.len() >= 3) {
        // a part of the ground with a surface of its own: the ground under it, a little higher
        let mut out = vec![];
        for t in doc.ground_mesh(h) {
            let flat = [p2(t[0][0], t[0][1]), p2(t[1][0], t[1][1]), p2(t[2][0], t[2][1])];
            for p in poly_inside(&flat, &e.pts) {
                out.push(Face { mat: 0, uv: None, id: e.id, pts: p.iter().map(|q| [q.x, q.y, plane_z(&t, *q) + mm(20.0)]).collect(), color: col, alpha: 255, edges: Some(vec![]) });
            }
        }
        return Some(out);
    }
    if e.p3.len() < 3 {
        return None;
    }
    let mesh = doc.ground_mesh(e);
    let mut sides: HashMap<[i64; 4], (V3, V3, usize)> = HashMap::new();
    let key = |a: V3, b: V3| {
        let r = |x: f64| (x * 1000.0).round() as i64;
        let (p, q) = ([r(a[0]), r(a[1])], [r(b[0]), r(b[1])]);
        if p < q { [p[0], p[1], q[0], q[1]] } else { [q[0], q[1], p[0], p[1]] }
    };
    let mut out = vec![];
    let low = mesh.iter().flatten().map(|p| p[2]).fold(f64::MAX, f64::min) - e.h.max(0.5);
    for t in &mesh {
        let up = (t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0]) > 0.0;
        let t = if up { *t } else { [t[0], t[2], t[1]] };
        for i in 0..3 {
            sides.entry(key(t[i], t[(i + 1) % 3])).or_insert((t[i], t[(i + 1) % 3], 0)).2 += 1;
        }
        let edges = if doc.kit.smooth_ground { Some(vec![]) } else { None };
        out.push(Face { mat: 0, uv: None, id: e.id, pts: t.to_vec(), color: col, alpha: 255, edges });
    }
    let mut rim: Vec<_> = sides.into_iter().filter(|s| s.1 .2 == 1).collect();
    rim.sort_by_key(|s| s.0);
    for (_, (a, b, _)) in rim {
        let c = col.map(|x| (x as f64 * 0.7) as u8);
        out.push(Face { mat: 0, uv: None, id: e.id, pts: vec![[a[0], a[1], low], [b[0], b[1], low], b, a], color: c, alpha: 255, edges: Some(vec![(a, b)]) });
    }
    Some(out)
}

/// A colour written in an element's own values ("200,120,60").
pub fn part_color(e: &Element) -> Option<[u8; 3]> {
    color_text(e.prop("Colour"))
}
pub fn color_text(s: &str) -> Option<[u8; 3]> {
    let n: Vec<u8> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (n.len() == 3).then(|| [n[0], n[1], n[2]])
}
impl Element {
    /// The picture or the point cloud an element shows.
    pub fn host_pic(&self) -> Option<Id> {
        self.prop("Picture").parse().ok()
    }
}

/// Cuts, openings and paint, applied to the shape of any element.
pub fn finish(doc: &Doc, e: &Element, shape: (Vec<Solid>, Vec<Face>)) -> (Vec<Solid>, Vec<Face>) {
    let (mut solids, mut faces) = shape;
    if e.kind == Kind::Topo {
        if let Some(f) = ground_faces(doc, e) {
            return (vec![], f);
        }
    }
    let cuts = if e.kind.is_anno() || e.faint() { vec![] } else { doc.cuts_of(e) };
    if !cuts.is_empty() && e.shape.is_none() {
        if solids.is_empty() {
            let holes: Vec<Vec<P2>> = cuts.iter().map(|c| c.0.clone()).collect();
            faces = faces.iter().flat_map(|f| if f.normal()[2].abs() > 0.05 { face_without(f, &holes) } else { vec![f.clone()] }).collect();
        } else {
            solids = cut_solids(solids, &cuts);
            faces = skin(&solids);
        }
    }
    if e.props.keys().any(|k| k.starts_with("Paint ")) {
        for f in &mut faces {
            let side = format!("Paint {}", face_side(f.normal()));
            let name = e.props.get(&side).or_else(|| e.props.get("Paint all"));
            if let Some((n, c)) = name.and_then(|n| doc.material_color(n).map(|c| (n, c))) {
                (f.color, f.mat) = (c, crate::pattern::key(n));
            }
        }
    }
    (solids, faces)
}

impl Doc {
    /// The colour of a material by name: from the project, the list of materials, or the few
    /// materials the usual types name.
    pub fn material_color(&self, name: &str) -> Option<[u8; 3]> {
        if let Some(c) = self.paints.get(name) {
            return Some(*c);
        }
        if let Some(c) = color_text(&self.setting("Material Assets", name, 1)) {
            return Some(c);
        }
        let n = name.to_lowercase();
        Some(match () {
            _ if n.contains("brick") => [178, 92, 70],
            _ if n.contains("concrete") => [170, 170, 168],
            _ if n.contains("glass") => [150, 200, 230],
            _ if n.contains("timber") || n.contains("wood") => [186, 140, 92],
            _ if n.contains("steel") || n.contains("metal") => [140, 148, 158],
            _ if n.contains("gypsum") || n.contains("plaster") || n.contains("paint") => [238, 236, 230],
            _ if n.contains("copper") => [184, 115, 60],
            _ if n.contains("tile") => [200, 200, 190],
            _ if n.contains("grass") => [110, 160, 80],
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cube() -> Solid {
        Solid { id: 1, poly: rect_pts(p2(0.0, 0.0), 10.0, 10.0, 0.0), z0: 0.0, z1: 10.0, color: [0; 3], alpha: 255 }
    }
    fn vol(s: &[Solid]) -> f64 {
        s.iter().map(|s| poly_area(&s.poly).abs() * (s.z1 - s.z0)).sum()
    }
    /// The volume inside faces that all look outwards (the sum of their signed cones).
    fn closed(f: &[Face]) -> f64 {
        let mut v = 0.0;
        for x in f {
            for k in 1..x.pts.len() - 1 {
                let (a, b, c) = (x.pts[0], x.pts[k], x.pts[k + 1]);
                v += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
            }
        }
        v
    }
    #[test]
    fn a_hole_takes_out_its_volume_and_shows_its_edges() {
        let s = cut_solids(vec![cube()], &[(rect_pts(p2(0.0, 0.0), 4.0, 2.0, 0.0), 3.0, 8.0)]);
        assert!((vol(&s) - (1000.0 - 40.0)).abs() < 1e-6, "{}", vol(&s));
        let f = skin(&s);
        assert!((closed(&f) - 960.0).abs() < 1e-6, "{}", closed(&f));
        // the outside of the cube shows no line inside its faces: only the cube's own edges
        let outer: f64 = f.iter().filter(|x| x.pts.iter().all(|p| p[2] > 9.999)).flat_map(|x| x.edges.clone().unwrap()).map(|(a, b)| p2(a[0], a[1]).dist(p2(b[0], b[1]))).sum();
        assert!((outer - 40.0).abs() < 1e-6, "{}", outer);
    }
    #[test]
    fn an_l_shaped_outline_can_be_cut() {
        let l = vec![p2(0.0, 0.0), p2(10.0, 0.0), p2(10.0, 4.0), p2(4.0, 4.0), p2(4.0, 10.0), p2(0.0, 10.0)];
        let a: f64 = poly_without(&l, &[rect_pts(p2(4.0, 2.0), 2.0, 2.0, 0.3)]).iter().map(|p| poly_area(p).abs()).sum();
        assert!((a - 60.0).abs() < 1e-6, "{}", a);
    }
    #[test]
    fn triangles_fill_a_grid_of_points() {
        let pts: Vec<P2> = (0..36).map(|i| p2((i % 6) as f64, (i / 6) as f64)).collect();
        let a: f64 = delaunay(&pts).iter().map(|t| poly_area(&[pts[t[0]], pts[t[1]], pts[t[2]]]).abs()).sum();
        assert!((a - 25.0).abs() < 1e-6, "{}", a);
    }
    #[test]
    fn contours_follow_a_slope() {
        let mut d = Doc::new(UnitSys::Metric);
        let l = d.levels[0].id;
        let mut e = d.make(Kind::Topo, l, None);
        e.pts = vec![p2(0.0, 0.0), p2(100.0, 0.0), p2(100.0, 50.0), p2(0.0, 50.0)];
        e.p3 = e.pts.iter().map(|p| [p.x, p.y, p.x * 0.1]).collect();
        let c = d.contours(&e, 2.0);
        assert!(c.iter().all(|(a, b, z)| (a.x - z * 10.0).abs() < 1e-3 && (b.x - z * 10.0).abs() < 1e-3));
        let id = e.id;
        d.elems.push(e);
        assert!((d.ground_at(p2(50.0, 20.0)).unwrap() - d.elev(l) - 5.0).abs() < 1e-6);
        assert!(!ground_faces(&d, d.get(id).unwrap()).unwrap().is_empty());
    }
    #[test]
    fn a_shaft_opens_the_floors_it_passes() {
        let mut d = Doc::new(UnitSys::Metric);
        let l = d.levels[0].id;
        let mut f = d.make(Kind::Floor, l, None);
        f.pts = rect_pts(p2(0.0, 0.0), 20.0, 20.0, 0.0);
        let id = f.id;
        d.elems.push(f);
        let mut s = d.make(Kind::Shaft, l, None);
        s.pts = rect_pts(p2(0.0, 0.0), 4.0, 5.0, 0.0);
        s.off = -2.0;
        s.h = 12.0;
        d.elems.push(s);
        assert!((d.area(d.get(id).unwrap()) - 380.0).abs() < 1e-6);
    }
}
