//! How the added kinds and the added view settings show in drawings: filters, scope boxes,
//! plan regions, colour fills, legends, contours, wires, keynotes and the rest.

use crate::geom::*;
use crate::kit::*;
use crate::model::*;
use crate::render::*;
use crate::units::*;
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const GREY: [u8; 3] = [110, 110, 110];
const WHITE: Option<[u8; 4]> = Some([255, 255, 255, 255]);

/// Colours given one after another to the values of a colour fill (BIMCraft's own choice).
pub const PALETTE: [[u8; 3]; 14] = [
    [166, 206, 227], [178, 223, 138], [253, 191, 111], [202, 178, 214], [251, 154, 153], [255, 242, 153], [141, 211, 199], [190, 186, 218], [128, 177, 211], [179, 222, 105],
    [252, 205, 229], [217, 217, 217], [204, 235, 197], [255, 218, 185],
];

/// The view with everything worked in that depends on the project's settings. `None` when the
/// view can be drawn as it is.
pub fn prepared(doc: &Doc, v: &View) -> Option<View> {
    let k = &doc.kit;
    let pens = k.tables.get("Line Weights").map(|t| {
        let mut p = PEN_WIDTHS;
        for (i, r) in t.iter().take(16).enumerate() {
            if let Some(x) = r.get(1).and_then(|s| s.trim().parse::<f64>().ok()) {
                p[i] = x.clamp(0.01, 20.0);
            }
        }
        p
    });
    if let Ok(mut p) = PENS.write() {
        if *p != pens {
            *p = pens;
        }
    }
    let styles = k.tables.get("Object Styles");
    let worksets: Vec<String> = k.tables.get("Worksets").map(|t| t.iter().filter(|r| r.get(2).map(|s| s == "No").unwrap_or(false)).map(|r| r[0].clone()).collect()).unwrap_or_default();
    let options = k.tables.get("Design Options").filter(|t| !t.is_empty());
    let parent = (v.kit.parent != 0).then(|| doc.view(v.kit.parent)).flatten();
    if styles.is_none() && worksets.is_empty() && options.is_none() && v.kit.filters.is_empty() && v.kit.scope == 0 && parent.is_none() && v.kit.framing == 0 {
        return None;
    }
    let mut n = v.clone();
    if let Some(p) = parent {
        // a dependent view follows its parent in everything but its own crop
        n = View { id: v.id, name: v.name.clone(), crop: v.crop, kit: ViewKit { parent: p.id, scope: v.kit.scope, ..p.kit.clone() }, src: p.src, ..p.clone() };
    }
    if let Some(b) = doc.get(n.kit.scope).filter(|b| b.pts.len() >= 3) {
        let (lo, hi) = bounds(&b.pts);
        if n.kind.is_plan() {
            n.crop = Some((lo, hi));
        } else if matches!(n.kind, ViewKind::Elevation) {
            let r = p2(n.dir.sin(), -n.dir.cos());
            let us: Vec<f64> = b.pts.iter().map(|p| p.dot(r)).collect();
            let z = doc.elev(b.level) + b.off;
            n.crop = Some((p2(us.iter().copied().fold(f64::MAX, f64::min), z), p2(us.iter().copied().fold(f64::MIN, f64::max), z + b.h.max(10.0))));
        } else if n.kind == ViewKind::ThreeD {
            for e in doc.elems.iter().filter(|e| !e.kind.is_anno() && !e.pts.is_empty() && e.kind.geo() != Geo::Hosted) {
                if !e.pts.iter().any(|p| p.x >= lo.x && p.x <= hi.x && p.y >= lo.y && p.y <= hi.y) {
                    n.hidden_elems.insert(e.id);
                }
            }
        }
    }
    if let Some(t) = styles {
        for r in t {
            let Some(kind) = ALL_KINDS.iter().find(|k| k.label() == r[0]) else { continue };
            if n.kind_looks.iter().any(|l| l.0 == *kind) {
                continue;
            }
            let l = Look { pen: r.get(1).and_then(|s| s.trim().parse().ok()).unwrap_or(0), line: r.get(2).and_then(|s| color_text(s)), fill: r.get(3).and_then(|s| color_text(s)), half: false };
            if l != Look::default() {
                n.kind_looks.push((*kind, l));
            }
        }
    }
    let mut looks = vec![];
    for (name, look, shown) in &n.kit.filters.clone() {
        let Some(f) = k.filters.iter().find(|f| f.name == *name) else { continue };
        for e in doc.elems.iter().filter(|e| doc.passes(f, e)) {
            if !shown {
                n.hidden_elems.insert(e.id);
            } else if *look != Look::default() && !looks.iter().any(|l: &(Id, Look)| l.0 == e.id) {
                looks.push((e.id, look.clone()));
            }
        }
    }
    looks.append(&mut n.looks);
    n.looks = looks;
    if !worksets.is_empty() || options.is_some() {
        for e in &doc.elems {
            if worksets.iter().any(|w| w == e.prop("Workset")) && !e.prop("Workset").is_empty() {
                n.hidden_elems.insert(e.id);
            }
            if let (Some(t), o) = (options, e.prop("Option")) {
                if !o.is_empty() && !option_shows(t, &n.kit.option, o) {
                    n.hidden_elems.insert(e.id);
                }
            }
        }
    }
    Some(n)
}
/// Whether something of a design option ("set: option") shows: the option the view asks for,
/// else the main one of its set.
fn option_shows(t: &[Vec<String>], asked: &str, of: &str) -> bool {
    let set = of.split(':').next().unwrap_or("");
    if asked.split(':').next().unwrap_or("") == set && !asked.is_empty() {
        return asked == of;
    }
    t.iter().find(|r| format!("{}: {}", r[0], r.get(1).map(|s| s.as_str()).unwrap_or("")) == of).map(|r| r.get(2).map(|s| s == "Yes").unwrap_or(false)).unwrap_or(true)
}

/// True when a plan region makes a plan show something that its own range would leave out.
pub fn in_region(doc: &Doc, v: &View, e: &Element, z0: f64, z1: f64) -> bool {
    let Some(p) = e.pts.first() else { return false };
    if !v.kind.is_plan() {
        return false;
    }
    doc.elems.iter().filter(|r| r.kind == Kind::PlanRegion && r.level == v.level && r.pts.len() >= 3 && r.id != e.id).any(|r| {
        let base = doc.elev(v.level);
        let (lo, hi) = (base + mm(r.num("Bottom (mm)", 0.0)), base + mm(r.num("Top (mm)", 4000.0)));
        let m = e.pts.iter().fold(p2(0.0, 0.0), |s, q| s + *q) * (1.0 / e.pts.len() as f64);
        z0 < hi && z1 > lo && (pt_in_poly(*p, &r.pts) || pt_in_poly(m, &r.pts))
    })
}

/// Ground with contour lines, and floors with openings. False when it is drawn the plain way.
pub fn plan_ground(c: &mut Ctx, e: &Element, shaded: bool) -> bool {
    let doc = c.doc;
    let col = doc.color_of(e);
    if e.kind == Kind::Topo && e.p3.len() >= 3 {
        if shaded {
            for t in doc.ground_mesh(e) {
                c.push(e.id, Shape::Poly(t.iter().map(|p| p2(p[0], p[1])).collect()), 0, BLACK, Some([col[0], col[1], col[2], 255]), false);
            }
        }
        let step = doc.contour_step();
        for (a, b, z) in doc.contours(e, step) {
            let major = ((z / step).round() as i64) % 5 == 0;
            c.cline(e.id, a, b, if major { 3 } else { 1 }, [120, 100, 70], false);
        }
        c.push(e.id, Shape::Poly(e.pts.clone()), 1, [90, 130, 70], None, true);
        return true;
    }
    let holes: Vec<Vec<P2>> = doc.cuts_of(e).into_iter().map(|h| h.0).collect();
    if holes.is_empty() {
        return false;
    }
    if shaded {
        for p in poly_without(&e.pts, &holes) {
            c.push(e.id, Shape::Poly(p), 0, BLACK, Some([col[0], col[1], col[2], 255]), false);
        }
    }
    c.push(e.id, Shape::Poly(e.pts.clone()), 1, BLACK, None, false);
    for h in holes {
        c.push(e.id, Shape::Poly(h), 2, BLACK, None, false);
    }
    true
}

/// Walls whose shape in this plan is not a plain strip: a changed cut profile, or pieces taken
/// out at the height the plan is cut.
pub fn plan_wall(c: &mut Ctx, w: &Element, shaded: bool) -> bool {
    let col = if shaded { c.doc.color_of(w) } else { [232, 232, 232] };
    let fill = if c.v.style == 0 { None } else { Some([col[0], col[1], col[2], 255]) };
    if let Some((_, p)) = c.v.kit.profiles.iter().find(|p| p.0 == w.id) {
        let p = p.clone();
        c.poly(w.id, p, 5, fill);
        return true;
    }
    let cut_at = c.doc.elev(c.v.level) + mm(1200.0);
    let holes: Vec<Vec<P2>> = c.doc.cuts_of(w).into_iter().filter(|h| h.1 < cut_at && h.2 > cut_at).map(|h| h.0).collect();
    if holes.is_empty() {
        return false;
    }
    let strip = bar(w.pts[0], w.pts[1], w.w);
    let parts: Vec<Solid> = poly_without(&strip, &holes).into_iter().map(|poly| Solid { id: w.id, poly, z0: 0.0, z1: 1.0, color: col, alpha: 255 }).collect();
    for s in &parts {
        c.push(w.id, Shape::Poly(s.poly.clone()), 0, BLACK, fill, false);
    }
    for f in skin(&parts) {
        if f.normal()[2] > 0.5 {
            for (a, b) in f.edges.unwrap_or_default() {
                c.line(w.id, p2(a[0], a[1]), p2(b[0], b[1]), 5);
            }
        }
    }
    true
}

fn cross(c: &mut Ctx, id: Id, p: P2, s: f64, col: [u8; 3]) {
    c.cline(id, p - p2(s, s), p + p2(s, s), 1, col, false);
    c.cline(id, p - p2(s, -s), p + p2(s, -s), 1, col, false);
}

/// Plans of the added building kinds.
pub fn plan_kit(c: &mut Ctx, e: &Element, shaded: bool) {
    use Kind::*;
    let (id, pm, doc) = (e.id, c.pm, c.doc);
    let Some(&p) = e.pts.first() else { return };
    let line = e.pts.len() >= 2;
    let col = doc.color_of(e);
    let tint = |a: u8| if shaded { Some([col[0], col[1], col[2], a]) } else { None };
    match e.kind {
        Trim if line => {
            let n = (e.pts[1] - p).norm().perp() * if e.flip { -e.w } else { e.w };
            c.poly(id, vec![p, e.pts[1], e.pts[1] + n, p + n], 1, tint(255).or(WHITE));
        }
        Mass if doc.kit.hide_mass => {}
        Mass | InPlace | Part | GlassRoof | AnaPanel if e.pts.len() >= 3 => {
            c.push(id, Shape::Poly(e.pts.clone()), 3, if e.kind == Mass { [70, 100, 140] } else { BLACK }, tint(if e.kind == Mass { 130 } else { 255 }), false);
            if e.kind == GlassRoof {
                let first = (e.pts[1] - p).angle();
                for (a, b) in hatch(&e.pts, e.d.max(0.5), first).into_iter().chain(hatch(&e.pts, e.w.max(0.5), first + FRAC_PI_2)) {
                    c.line(id, a, b, 1);
                }
            }
        }
        Rebar | RebarArea => {
            for f in shape_geometry(doc, e).1.iter().filter(|f| f.normal()[2] > 0.5).take(800) {
                let q: Vec<P2> = f.pts.iter().map(|p| p2(p[0], p[1])).collect();
                if q.len() == 4 {
                    c.cline(id, q[0].lerp(q[1], 0.5), q[2].lerp(q[3], 0.5), 2, col, false);
                }
            }
            if e.kind == RebarArea {
                c.push(id, Shape::Poly(e.pts.clone()), 1, col, None, true);
            }
        }
        Steel | Fitting | Support => {
            let (solids, faces) = shape_geometry(doc, e);
            for s in solids {
                c.push(id, Shape::Poly(s.poly), 1, BLACK, tint(255).or(WHITE), false);
            }
            for f in faces.iter().filter(|f| f.normal()[2] > 0.5) {
                c.push(id, Shape::Poly(f.pts.iter().map(|p| p2(p[0], p[1])).collect()), 1, BLACK, tint(255), false);
            }
        }
        Space | Area => cross(c, id, p, 4.0 * pm, if e.kind == Space { [60, 160, 90] } else { [150, 90, 180] }),
        SpaceSep | AreaLine if line => c.cline(id, p, e.pts[1], 2, if e.kind == AreaLine { [150, 60, 180] } else { [60, 160, 90] }, e.kind == SpaceSep),
        PointLoad => {
            cross(c, id, p, 2.0 * pm, col);
            c.push(id, Shape::Circle(p, 2.0 * pm), 2, col, None, false);
            c.text(id, p + p2(3.0 * pm, 3.0 * pm), &format!("{} kN", e.num("Force Z (kN)", -10.0)), 2.0, false, 0.0);
        }
        LineLoad if line => {
            c.cline(id, p, e.pts[1], 4, col, false);
            c.text(id, p.lerp(e.pts[1], 0.5) + p2(0.0, 3.0 * pm), &format!("{} kN/m", e.num("Force Z (kN/m)", -5.0)), 2.0, true, 0.0);
        }
        AreaLoad if e.pts.len() >= 3 => {
            c.push(id, Shape::Poly(e.pts.clone()), 2, col, None, true);
            for (a, b) in hatch(&e.pts, 4.0 * pm, 0.785) {
                c.cline(id, a, b, 1, col, false);
            }
            c.text(id, poly_centroid(&e.pts), &format!("{} kN/m²", e.num("Force Z (kN/m²)", -2.0)), 2.0, true, 0.0);
        }
        AnaMember if line => {
            c.cline(id, p, e.pts[1], 3, col, e.ty.contains("Link"));
            for q in [p, e.pts[1]] {
                c.push(id, Shape::Circle(q, 0.8 * pm), 1, col, Some([col[0], col[1], col[2], 255]), false);
            }
        }
        Decal => {
            let d = p2(1.0, 0.0).rot(e.rot) * (e.w * 0.5);
            if e.prop("Lies Flat") == "Yes" {
                c.push(id, Shape::Poly(rect_pts(p, e.w, e.h, e.rot)), 1, [40, 110, 170], tint(255), false);
            } else {
                c.cline(id, p - d, p + d, 4, [40, 110, 170], false);
            }
        }
        PointCloud => {
            if let Some(cl) = e.host_pic().and_then(|i| doc.kit.clouds.iter().find(|x| x.id == i)) {
                let every = (cl.pts.len() / 12000).max(1);
                let s = 0.15 * pm;
                for (q, col) in cl.pts.iter().step_by(every) {
                    let q = p2(q[0] as f64, q[1] as f64).rot(e.rot) + p;
                    c.push(id, Shape::Poly(vec![q - p2(s, s), q + p2(s, -s), q + p2(s, s), q + p2(-s, s)]), 0, *col, Some([col[0], col[1], col[2], 255]), false);
                }
            }
        }
        Opening if e.pts.len() >= 3 => {
            c.poly(id, e.pts.clone(), 2, None);
            let m = e.pts.len();
            for i in 0..m / 2 {
                c.cline(id, e.pts[i], e.pts[(i + m / 2) % m], 1, GREY, false);
            }
        }
        Matchline if line => {
            c.cline(id, p, e.pts[1], 7, [60, 60, 60], true);
            c.text(id, p.lerp(e.pts[1], 0.5) + p2(0.0, 3.0 * pm), if e.text.is_empty() { "MATCHLINE" } else { &e.text }, 3.0, true, 0.0);
        }
        ScopeBox | PlanRegion if e.pts.len() >= 3 => {
            let col = if e.kind == ScopeBox { [0, 150, 90] } else { [90, 90, 200] };
            c.push(id, Shape::Poly(e.pts.clone()), 2, col, None, true);
            let (lo, hi) = bounds(&e.pts);
            c.text(id, p2(lo.x, hi.y + 4.0 * pm), if e.kind == ScopeBox { &e.text } else { "Plan Region" }, 2.5, false, 0.0);
        }
        _ => {}
    }
}

/// What a colour fill writes for an element, when the view's scheme is about it.
pub fn fill_value(doc: &Doc, scheme: &str, e: &Element) -> Option<String> {
    let (of, by) = scheme.split_once(" by ")?;
    let kind = match of {
        "Rooms" => Kind::Room,
        "Spaces" => Kind::Space,
        "Areas" => Kind::Area,
        "Ducts" => Kind::Duct,
        "Pipes" => Kind::Pipe,
        _ => return None,
    };
    if e.kind != kind {
        return None;
    }
    Some(match by {
        "Name" => e.text.clone(),
        "Number" => e.mark.clone(),
        "Area" => {
            let m2 = doc.area(e) * 0.09290304;
            let lo = [0.0, 10.0, 20.0, 40.0, 80.0].iter().rev().find(|x| m2 >= **x).copied().unwrap_or(0.0);
            if lo >= 80.0 { "80 m² and more".into() } else { format!("{:.0} to {:.0} m²", lo, [10.0, 20.0, 40.0, 80.0].iter().find(|x| **x > lo).unwrap()) }
        }
        "Size" => format!("{} x {}", fmt_len(e.w, doc.units), fmt_len(e.h, doc.units)),
        "System" => e.comments.clone(),
        f => e.prop(f).to_string(),
    })
    .map(|s| if s.trim().is_empty() { "(none)".into() } else { s })
}
/// The values of the colour fill of a view with their colours, in order.
pub fn fill_colors(doc: &Doc, v: &View) -> BTreeMap<String, [u8; 3]> {
    let mut m: BTreeMap<String, [u8; 3]> = doc.elems.iter().filter(|e| e.level == v.level).filter_map(|e| fill_value(doc, &v.kit.fill, e)).map(|s| (s, [0; 3])).collect();
    for (i, (name, c)) in m.iter_mut().enumerate() {
        *c = color_text(&doc.setting("Colour Schemes", name, 1)).unwrap_or(PALETTE[i % PALETTE.len()]);
    }
    m
}

/// Colours from blue over green to red for a share between 0 and 1.
pub fn heat(t: f64) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0) * 4.0;
    let f = t.fract();
    let mix = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|i| (a[i] + (b[i] - a[i]) * f) as u8);
    match t as usize {
        0 => mix([60.0, 80.0, 190.0], [60.0, 180.0, 220.0]),
        1 => mix([60.0, 180.0, 220.0], [90.0, 200.0, 110.0]),
        2 => mix([90.0, 200.0, 110.0], [245.0, 215.0, 80.0]),
        3 => mix([245.0, 215.0, 80.0], [220.0, 60.0, 40.0]),
        _ => [220, 60, 40],
    }
}

/// What lies over the building and under the notes: colour fills, findings and changed lines.
pub fn under_notes(c: &mut Ctx, _hide: &Hide) {
    let (doc, v, pm) = (c.doc, c.v, c.pm);
    if v.kind.is_plan() {
        let mut low: Vec<Prim> = vec![];
        if !v.kit.fill.is_empty() {
            let colors = fill_colors(doc, v);
            for e in doc.elems.iter().filter(|e| e.level == v.level) {
                let Some(col) = fill_value(doc, &v.kit.fill, e).and_then(|s| colors.get(&s)) else { continue };
                let poly = if e.kind.geo() == Geo::Line && e.pts.len() >= 2 { Some(bar(e.pts[0], e.pts[1], e.w.max(0.1))) } else { doc.room_poly(e) };
                if let Some(p) = poly {
                    low.push(Prim { id: e.id, shape: Shape::Poly(p), pen: 0, color: BLACK, fill: Some([col[0], col[1], col[2], 255]), dash: false });
                }
            }
        }
        if let Some(f) = doc.kit.findings.iter().rev().find(|f| f.view == v.id && f.nx > 0) {
            let good = || f.vals.iter().copied().filter(|x| *x > NO_VALUE * 0.5);
            let (lo, hi) = good().fold((f32::MAX, f32::MIN), |(l, h), x| (l.min(x), h.max(x)));
            let span = (hi - lo).max(1e-6);
            for (i, x) in f.vals.iter().enumerate().filter(|x| *x.1 > NO_VALUE * 0.5) {
                let a = f.lo + p2((i % f.nx) as f64, (i / f.nx) as f64) * f.step;
                let col = heat(((x - lo) / span) as f64);
                let s = f.step * 1.01;
                low.push(Prim { id: 0, shape: Shape::Poly(vec![a, a + p2(s, 0.0), a + p2(s, s), a + p2(0.0, s)]), pen: 0, color: BLACK, fill: Some([col[0], col[1], col[2], 255]), dash: false });
            }
            // the scale of colours beside it
            let at = f.lo + p2((f.nx as f64 + 1.0) * f.step, 0.0);
            c.text(0, at + p2(0.0, 48.0 * pm), &format!("{} ({})", f.name, f.unit), 3.0, false, 0.0);
            for i in 0..=8 {
                let t = i as f64 / 8.0;
                let col = heat(t);
                let q = at + p2(0.0, i as f64 * 4.5 * pm);
                c.push(0, Shape::Poly(vec![q, q + p2(6.0 * pm, 0.0), q + p2(6.0 * pm, 4.5 * pm), q + p2(0.0, 4.5 * pm)]), 1, GREY, Some([col[0], col[1], col[2], 255]), false);
                c.text(0, q + p2(8.0 * pm, 3.6 * pm), &format!("{:.1}", lo as f64 + t * (hi - lo) as f64), 2.2, false, 0.0);
            }
        }
        if !low.is_empty() {
            let ground = |id: Id| doc.get(id).map(|e| matches!(e.kind, Kind::Topo | Kind::Floor | Kind::Ceiling)).unwrap_or(false);
            let at = c.out.iter().position(|p| !ground(p.id)).unwrap_or(c.out.len());
            c.out.splice(at..at, low);
        }
    }
    if v.kit.flow {
        // which way ducts and pipes run
        for e in doc.elems.iter().filter(|e| matches!(e.kind, Kind::Duct | Kind::Pipe) && e.level == v.level && e.pts.len() >= 2 && v.kind.is_plan()) {
            let (a, b) = if e.prop("One Way") == "Back" { (e.pts[1], e.pts[0]) } else { (e.pts[0], e.pts[1]) };
            let m = a.lerp(b, 0.5);
            let d = (b - a).norm() * (4.0 * pm);
            c.arrow(e.id, m - d, m + d, 2);
        }
    }
    for (a, b, pen, color) in v.kit.linework.clone() {
        if pen == 0 {
            c.cline(0, a, b, 6, [255, 255, 255], false);
        } else {
            c.cline(0, a, b, pen, color, false);
        }
    }
}

/// A detail line with one of the project's line styles: pen, colour and pattern.
pub fn styled_line(c: &mut Ctx, e: &Element) -> bool {
    let style = e.prop("Line Style").to_string();
    if style.is_empty() {
        return false;
    }
    let pen = c.doc.setting_num("Line Styles", &style, 1, 2.0).clamp(1.0, 16.0) as u8;
    let col = color_text(&c.doc.setting("Line Styles", &style, 2)).unwrap_or(BLACK);
    let pattern = c.doc.setting("Line Styles", &style, 3);
    pattern_line(c, e.id, e.pts[0], e.pts[1], pen, col, &pattern);
    true
}
/// A line in one of the project's line patterns ("12 4 2 4": dash, gap, dash, gap in mm).
pub fn pattern_line(c: &mut Ctx, id: Id, a: P2, b: P2, pen: u8, col: [u8; 3], pattern: &str) {
    let steps: Vec<f64> = c.doc.setting("Line Patterns", pattern, 1).split_whitespace().filter_map(|s| s.parse::<f64>().ok()).map(|x| x.max(0.2) * c.pm).collect();
    let len = a.dist(b);
    if steps.len() < 2 || len / steps.iter().sum::<f64>() > 2000.0 {
        c.cline(id, a, b, pen, col, false);
        return;
    }
    let d = (b - a).norm();
    let (mut t, mut i) = (0.0, 0);
    while t < len {
        let e = (t + steps[i % steps.len()]).min(len);
        if i % 2 == 0 {
            c.cline(id, a + d * t, a + d * e, pen, col, false);
        }
        t = e;
        i += 1;
    }
}
/// A filled region with one of the project's fill patterns.
pub fn patterned(c: &mut Ctx, e: &Element) -> bool {
    let name = e.prop("Fill Pattern").to_string();
    if name.is_empty() || e.kind != Kind::Region {
        return false;
    }
    if let Some(p) = c.doc.patterns.get(&name) {
        c.poly(e.id, e.pts.clone(), 2, WHITE);
        for (a, b) in p.lines(&e.pts, c.pm / MM, 3_000) {
            c.cline(e.id, a, b, 1, BLACK, false);
        }
        return true;
    }
    let gap = c.doc.setting_num("Fill Patterns", &name, 1, 2.0).max(0.3) * c.pm;
    let ang = c.doc.setting_num("Fill Patterns", &name, 2, 45.0).to_radians();
    let crossed = c.doc.setting("Fill Patterns", &name, 3) == "Yes";
    let col = color_text(&c.doc.setting("Fill Patterns", &name, 4)).unwrap_or(BLACK);
    c.poly(e.id, e.pts.clone(), 2, WHITE);
    let mut lines = hatch(&e.pts, gap, ang);
    if crossed {
        lines.extend(hatch(&e.pts, gap, ang + FRAC_PI_2));
    }
    for (a, b) in lines {
        c.cline(e.id, a, b, 1, col, false);
    }
    true
}
/// The marks at the two ends of a dimension line.
pub fn dim_ends(c: &mut Ctx, id: Id, mark: &str, a: P2, b: P2, along: P2, out: P2) {
    let s = 1.3 * c.pm;
    for (q, d) in [(a, along), (b, along * -1.0)] {
        match mark {
            "Arrow" => c.poly(id, vec![q, q + d * (s * 2.0) + out * (s * 0.45), q + d * (s * 2.0) - out * (s * 0.45)], 1, Some([0, 0, 0, 255])),
            "Open arrow" => {
                c.line(id, q, q + d * (s * 2.0) + out * (s * 0.6), 1);
                c.line(id, q, q + d * (s * 2.0) - out * (s * 0.6), 1);
            }
            "Dot" => c.push(id, Shape::Circle(q, s * 0.5), 1, BLACK, Some([0, 0, 0, 255]), false),
            _ => {
                let t = (along + out).norm() * s;
                c.line(id, q - t, q + t, 4);
            }
        }
    }
}

// ---------- notes that work out their own words ----------

impl Doc {
    /// The keynote of an element: its own, else its type's.
    pub fn keynote_of(&self, e: &Element) -> String {
        let own = e.prop("Keynote");
        if own.is_empty() { self.setting("Keynotes by Type", &e.ty, 1) } else { own.to_string() }
    }
}
pub fn special_tag(doc: &Doc, tag: &Element, h: &Element) -> String {
    let u = doc.units;
    match tag.text.as_str() {
        "<keynote:element>" => doc.keynote_of(h),
        "<keynote:material>" => {
            let m = doc.materials_of(h).into_iter().next().unwrap_or_default();
            let k = doc.setting("Keynotes by Type", &m, 1);
            if k.is_empty() { m } else { k }
        }
        "<keynote:user>" => tag.prop("Keynote").to_string(),
        "<beam>" => {
            let (_, top) = doc.z_range(h);
            format!("{}\nT.O.S. {}", h.ty, fmt_len(top, u))
        }
        "<rebar>" => format!("{} x {}\nat {}", h.num("Number", 1.0), h.ty, fmt_len(h.d, u)),
        "<reinforcement>" => format!("{}\nat {}", h.ty, fmt_len(h.d, u)),
        "<beam system>" => {
            // how many beams of the system, of what, and how far apart
            let all: Vec<&Element> = doc.elems.iter().filter(|o| o.kind == Kind::Beam && h.group != 0 && o.group == h.group).collect();
            let gap = match (all.first(), all.get(1)) {
                (Some(a), Some(b)) if a.pts.len() >= 2 && b.pts.len() >= 2 => crate::geom::seg_dist(b.pts[0], a.pts[0], a.pts[1]).min(crate::geom::seg_dist(b.pts[1], a.pts[0], a.pts[1])),
                _ => 0.0,
            };
            format!("{} x {}\nat {}", all.len(), h.ty, fmt_len(gap, u))
        }
        _ => String::new(),
    }
}
/// Tags that are more than a box with words. True when the whole tag is drawn.
pub fn tag_shape(c: &mut Ctx, e: &Element, words: &str, h_mm: f64) -> bool {
    let Some(h) = e.host.and_then(|h| c.doc.get(h)).cloned() else { return false };
    let (id, pm, p) = (e.id, c.pm, e.pts[0]);
    match e.text.as_str() {
        "<span>" => {
            // a double arrow the way the slab spans, with a half symbol at each end
            let d = p2(1.0, 0.0).rot(h.num("Span Direction (°)", 0.0).to_radians());
            let r = 9.0 * pm;
            c.arrow(id, p, p + d * r, 2);
            c.arrow(id, p, p - d * r, 2);
            c.line(id, p - d.perp() * (r * 0.6), p + d.perp() * (r * 0.6), 2);
            true
        }
        "<stair path>" if h.pts.len() >= 2 => {
            let s = c.doc.stair_calc(&h);
            let d = (h.pts[1] - h.pts[0]).norm();
            let o = d.perp() * (p - h.pts[0]).dot(d.perp());
            if h.pts.len() > 2 {
                let way = c.doc.stair_plan(&h).path;
                let d = if way.len() > 1 { (way[1] - way[0]).norm() } else { d };
                c.push(id, Shape::Circle(way[0], 0.8 * pm), 1, BLACK, Some([0, 0, 0, 255]), false);
                for k in 1..way.len() {
                    if k + 1 < way.len() { c.line(id, way[k - 1], way[k], 2) } else { c.arrow(id, way[k - 1], way[k], 2) }
                }
                c.text(id, way[0] - d * (4.0 * pm), "UP", 2.5, true, 0.0);
                return true;
            }
            c.push(id, Shape::Circle(h.pts[0] + o, 0.8 * pm), 1, BLACK, Some([0, 0, 0, 255]), false);
            c.arrow(id, h.pts[0] + o, h.pts[0] + o + d * s.run, 2);
            c.text(id, h.pts[0] + o - d * (4.0 * pm), "UP", 2.5, true, 0.0);
            true
        }
        "<treads>" if h.pts.len() >= 2 => {
            let s = c.doc.stair_calc(&h);
            let d = (h.pts[1] - h.pts[0]).norm();
            let o = d.perp() * (p - h.pts[0]).dot(d.perp());
            if h.pts.len() > 2 {
                for t in c.doc.stair_plan(&h).treads {
                    c.text(id, poly_centroid(&t.poly), &format!("{}", t.step), 2.0, true, 0.0);
                }
                return true;
            }
            for i in 0..s.n.saturating_sub(1) {
                c.text(id, h.pts[0] + o + d * ((i as f64 + 0.5) * s.tread), &format!("{}", i + 1), 2.0, true, 0.0);
            }
            true
        }
        "<bending>" if h.pts.len() >= 2 => {
            // the bar's shape, not to scale, with the length of each leg
            let u = c.doc.units;
            let (w, t) = (14.0 * pm, 6.0 * pm);
            let len = fmt_len(h.pts[0].dist(h.pts[1]), u);
            if h.ty.contains("Stirrup") {
                c.poly(id, vec![p, p + p2(w * 0.6, 0.0), p + p2(w * 0.6, t), p + p2(0.0, t)], 3, None);
                c.text(id, p + p2(w * 0.3, -1.0 * pm), &fmt_len(mm(h.num("Link Width (mm)", 200.0)), u), 2.0, true, 0.0);
                c.text(id, p + p2(w * 0.7, t * 0.7), &fmt_len(mm(h.num("Link Height (mm)", 400.0)), u), 2.0, false, 0.0);
            } else {
                c.line(id, p, p + p2(w, 0.0), 3);
                if h.ty.contains("Hooks") {
                    c.line(id, p, p + p2(0.0, t), 3);
                    c.line(id, p + p2(w, 0.0), p + p2(w, t), 3);
                    c.text(id, p + p2(w + pm, t), &fmt_len(h.h.max(mm(100.0)), u), 2.0, false, 0.0);
                }
                c.text(id, p + p2(w * 0.5, -1.5 * pm), &len, 2.0, true, 0.0);
            }
            c.text(id, p + p2(0.0, t + 4.0 * pm), &h.ty, 2.0, false, 0.0);
            true
        }
        "<rebar>" => {
            // a leader to every bar of the set
            let d = (h.pts[1] - h.pts[0]).norm().perp();
            let m = h.pts[0].lerp(h.pts[1], 0.5);
            let n = h.num("Number", 1.0) as usize;
            for i in 0..n.min(40) {
                let q = m + d * (h.d * i as f64);
                c.line(id, p, q, 1);
                c.push(id, Shape::Circle(q, 0.5 * pm), 1, BLACK, Some([0, 0, 0, 255]), false);
            }
            let wide = words.split('\n').map(|l| l.chars().count()).max().unwrap_or(1) as f64 * 0.62 * h_mm * pm;
            c.poly(id, vec![p + p2(-wide * 0.55, -h_mm * 1.7 * pm), p + p2(wide * 0.55, -h_mm * 1.7 * pm), p + p2(wide * 0.55, h_mm * 1.7 * pm), p + p2(-wide * 0.55, h_mm * 1.7 * pm)], 1, WHITE);
            c.text(id, p + p2(0.0, h_mm * pm * 0.7), words, h_mm, true, 0.0);
            true
        }
        _ => false,
    }
}

/// The lines of a legend: a colour or line for each row, and its words.
pub fn legend_rows(doc: &Doc, v: &View, of: &str) -> Vec<(Option<[u8; 3]>, String)> {
    let mut out: Vec<(Option<[u8; 3]>, String)> = vec![];
    match of {
        "Colour Fill Legend" => out.extend(fill_colors(doc, v).into_iter().map(|(n, c)| (Some(c), n))),
        "Duct Legend" | "Pipe Legend" => {
            let k = if of == "Duct Legend" { Kind::Duct } else { Kind::Pipe };
            let m: BTreeMap<String, [u8; 3]> = doc.elems.iter().filter(|e| e.kind == k).map(|e| (if e.comments.is_empty() { "No system".to_string() } else { e.comments.clone() }, doc.color_of(e))).collect();
            out.extend(m.into_iter().map(|(n, c)| (Some(c), n)));
        }
        "Keynote Legend" => {
            let used: std::collections::BTreeSet<String> =
                doc.elems.iter().filter(|t| t.kind == Kind::Tag && t.text.starts_with("<keynote")).map(|t| doc.tag_text(t)).filter(|s| !s.is_empty()).collect();
            let mut t = doc.table("Keynotes");
            t.retain(|r| used.contains(&r[0]));
            t.sort_by(|a, b| natural_cmp(&a[0], &b[0]));
            out.extend(t.into_iter().map(|r| (None, format!("{}   {}", r[0], r.get(1).cloned().unwrap_or_default()))));
        }
        _ => {}
    }
    if out.is_empty() {
        out.push((None, "(nothing to list)".into()));
    }
    out
}

/// The notes these tools add.
pub fn note_kit(c: &mut Ctx, e: &Element) {
    use Kind::*;
    let (id, pm, doc) = (e.id, c.pm, c.doc);
    let Some(&p) = e.pts.first() else { return };
    let line = e.pts.len() >= 2;
    let u = doc.units;
    match e.kind {
        Wire if line => {
            let b = e.pts[1];
            let (d, n) = ((b - p).norm(), (b - p).norm().perp());
            let len = p.dist(b);
            let side = if e.flip { -1.0 } else { 1.0 };
            let pts: Vec<P2> = if e.ty.starts_with("Chamfered") {
                let k = (len * 0.2).min(3.0);
                vec![p, p + (d + n * side) * k, b - d * k + n * (side * k), b]
            } else if e.ty.starts_with("Spline") {
                (0..=24).map(|i| i as f64 / 24.0).map(|t| p.lerp(b, t) + n * (side * len * 0.1 * (t * TAU).sin())).collect()
            } else {
                (0..=24).map(|i| i as f64 / 24.0).map(|t| p.lerp(b, t) + n * (side * len * 0.18 * (t * PI).sin())).collect()
            };
            let mid = pts[pts.len() / 2];
            let along = (pts[pts.len() / 2] - pts[pts.len() / 2 - 1]).norm();
            let last = (pts[pts.len() - 1], (pts[pts.len() - 1] - pts[pts.len() - 2]).norm());
            c.push(id, Shape::Open(pts), 2, BLACK, None, false);
            // a tick for every conductor: live ones short, neutral long, earth with a dot
            let (hot, neutral, ground) = (e.num("Hot Conductors", 1.0) as i32, e.num("Neutral Conductors", 1.0) as i32, e.num("Ground Conductors", 1.0) as i32);
            for i in 0..(hot + neutral + ground).min(12) {
                let q = mid + along * (1.2 * pm * (i as f64 - (hot + neutral + ground) as f64 * 0.5));
                let h = if i < hot { 1.0 } else { 1.8 } * pm;
                c.line(id, q - along.perp() * h, q + along.perp() * h, 1);
                if i >= hot + neutral {
                    c.push(id, Shape::Circle(q + along.perp() * h, 0.35 * pm), 1, BLACK, Some([0, 0, 0, 255]), false);
                }
            }
            if e.prop("Home Run") == "Yes" {
                c.arrow(id, last.0, last.0 + last.1 * (6.0 * pm), 2);
                c.text(id, last.0 + last.1 * (8.0 * pm), &e.mark, 2.5, false, 0.0);
            }
        }
        RadDim if e.pts.len() >= 3 => {
            let (o, q, at) = (e.pts[0], e.pts[1], e.pts[2]);
            let r = o.dist(q);
            let h = if e.h > 0.0 { e.h / MM } else { 2.5 };
            if e.ty.contains("Arc") && e.pts.len() >= 4 {
                let a0 = (q - o).angle();
                let da = ((at - o).angle() - a0).rem_euclid(TAU);
                let big = e.pts[3].dist(o).max(r * 0.3);
                c.push(id, Shape::Open((0..=32).map(|i| o + p2(big, 0.0).rot(a0 + da * i as f64 / 32.0)).collect()), 1, BLACK, None, false);
                for (x, s) in [(a0, 1.0), (a0 + da, -1.0)] {
                    let d = p2(1.0, 0.0).rot(x);
                    c.line(id, o + d * (r + pm), o + d * (big + 1.5 * pm), 1);
                    dim_ends(c, id, "Arrow", o + d * big, o + d * big, d.perp() * s, d);
                }
                let m = o + p2(big + h * pm, 0.0).rot(a0 + da * 0.5);
                c.text(id, m, &fmt_len(r * da, u), h, true, 0.0);
                return;
            }
            let d = (at - o).norm();
            let edge = o + d * r;
            let (start, words) = if e.ty.contains("Diameter") { (o - d * r, format!("Ø {}", fmt_len(r * 2.0, u))) } else { (o, format!("R {}", fmt_len(r, u))) };
            let far = if o.dist(at) > r { at } else { edge };
            c.line(id, start, far, 1);
            dim_ends(c, id, "Arrow", edge, edge, d * -1.0, d.perp());
            if e.ty.contains("Diameter") {
                dim_ends(c, id, "Arrow", start, start, d, d.perp());
            } else {
                cross(c, id, o, 1.0 * pm, BLACK);
            }
            c.text(id, at + p2(1.0 * pm, 1.5 * h * pm), &words, h, false, 0.0);
        }
        Insulation if line => {
            let b = e.pts[1];
            let (d, n) = ((b - p).norm(), (b - p).norm().perp() * (e.w * 0.5));
            let len = p.dist(b);
            c.line(id, p + n, b + n, 1);
            c.line(id, p - n, b - n, 1);
            let k = ((len / (e.w * 0.5).max(0.05)).round() as usize).clamp(1, 600) * 8;
            let pts = (0..=k).map(|i| p + d * (len * i as f64 / k as f64 + e.w * 0.12 * (i as f64 * PI * 0.25 * 2.0).sin()) + n * (0.95 * (i as f64 * PI / 8.0).cos())).collect();
            c.push(id, Shape::Open(pts), 1, BLACK, None, false);
        }
        RepeatDetail if line => {
            let d = (e.pts[1] - p).norm();
            let k = ((p.dist(e.pts[1]) / e.d.max(0.02)) as usize).min(2000);
            for i in 0..=k {
                let at = p + d * (e.d * i as f64);
                // each piece stands across the line it repeats along
                c.poly(id, vec![at, at + d * e.h, at + d * e.h + d.perp() * e.w, at + d.perp() * e.w], 2, WHITE);
            }
        }
        DetailItem => {
            let q = |x: f64, y: f64| p + p2(x * e.w, y * e.h).rot(e.rot);
            if e.ty.contains("I-Section") {
                let (f, w) = (0.06, 0.07);
                c.poly(id, vec![q(-0.5, -0.5), q(0.5, -0.5), q(0.5, -0.5 + f), q(w * 0.5, -0.5 + f), q(w * 0.5, 0.5 - f), q(0.5, 0.5 - f), q(0.5, 0.5), q(-0.5, 0.5), q(-0.5, 0.5 - f), q(-w * 0.5, 0.5 - f), q(-w * 0.5, -0.5 + f), q(-0.5, -0.5 + f)], 3, Some([150, 150, 155, 255]));
            } else if e.ty.contains("Break Line") {
                c.poly(id, vec![q(-0.5, 0.0), q(0.5, 0.0), q(0.5, -4.0), q(-0.5, -4.0)], 0, WHITE);
                c.push(id, Shape::Open(vec![q(-0.6, 0.0), q(-0.08, 0.0), q(-0.04, 0.5), q(0.04, -0.5), q(0.08, 0.0), q(0.6, 0.0)]), 2, BLACK, None, false);
            } else {
                let pts = vec![q(-0.5, -0.5), q(0.5, -0.5), q(0.5, 0.5), q(-0.5, 0.5)];
                c.poly(id, pts.clone(), 3, WHITE);
                if e.ty.contains("Timber") {
                    c.line(id, pts[0], pts[2], 1);
                    c.line(id, pts[1], pts[3], 1);
                } else {
                    for (a, b) in hatch(&pts, (e.h * 0.25).max(0.01), 0.785) {
                        c.line(id, a, b, 1);
                    }
                }
            }
        }
        Symbol => {
            let r = 5.0 * pm;
            match e.ty.as_str() {
                "North Arrow" => {
                    let up = p2(0.0, 1.0).rot(doc.kit.place.north + e.rot);
                    c.push(id, Shape::Circle(p, r), 1, BLACK, WHITE, false);
                    c.poly(id, vec![p + up * (r * 1.3), p - up * (r * 0.8) + up.perp() * (r * 0.5), p - up * (r * 0.4)], 1, Some([0, 0, 0, 255]));
                    c.poly(id, vec![p + up * (r * 1.3), p - up * (r * 0.8) - up.perp() * (r * 0.5), p - up * (r * 0.4)], 1, WHITE);
                    c.text(id, p + up * (r * 1.9), "N", 4.0, true, 0.0);
                }
                "Centreline" => {
                    c.text(id, p, "C", 4.0, true, 0.0);
                    c.line(id, p - p2(0.6 * pm, 3.0 * pm), p + p2(0.2 * pm, 3.0 * pm), 2);
                }
                "Graphic Scale" => {
                    // a bar of round lengths that stays right whatever the scale
                    let unit = [0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0].iter().map(|m| mm(*m * 1000.0)).find(|l| *l > 10.0 * pm).unwrap_or(mm(200000.0));
                    for i in 0..4 {
                        let a = p + p2(unit * i as f64, 0.0);
                        c.poly(id, vec![a, a + p2(unit, 0.0), a + p2(unit, 2.0 * pm), a + p2(0.0, 2.0 * pm)], 1, Some(if i % 2 == 0 { [0, 0, 0, 255] } else { [255; 4] }));
                    }
                    for i in [0, 1, 2, 4] {
                        c.text(id, p + p2(unit * i as f64, 4.0 * pm), &fmt_len(unit * i as f64, u), 2.0, true, 0.0);
                    }
                }
                "View Reference" => {
                    let target: Id = e.prop("View").parse().unwrap_or(0);
                    let on = doc.views.iter().find(|s| s.placed.iter().any(|x| x.view == target));
                    let nr = on.and_then(|s| s.placed.iter().position(|x| x.view == target)).map(|i| (i + 1).to_string()).unwrap_or("-".into());
                    c.push(id, Shape::Circle(p, r), 2, BLACK, WHITE, false);
                    c.line(id, p - p2(r, 0.0), p + p2(r, 0.0), 1);
                    c.text(id, p + p2(0.0, r * 0.45), &nr, 2.5, true, 0.0);
                    c.text(id, p - p2(0.0, r * 0.45), on.map(|s| s.sheet_no.as_str()).unwrap_or("-"), 2.5, true, 0.0);
                    if let Some(v) = doc.view(target) {
                        c.text(id, p + p2(r * 1.3, 1.0 * pm), &v.name, 2.0, false, 0.0);
                    }
                }
                "Station" => {
                    let Some(h) = e.host.and_then(|h| doc.get(h)).filter(|h| h.pts.len() >= 2) else { return };
                    let (on, t) = seg_closest(p, h.pts[0], h.pts[1]);
                    let m = t * h.pts[0].dist(h.pts[1]) + h.num("Start Station (m)", 0.0) / 0.3048;
                    let n = (h.pts[1] - h.pts[0]).norm().perp();
                    let words = if u == UnitSys::Metric { format!("{}+{:06.2}", (m * 0.3048 / 1000.0) as i64, (m * 0.3048) % 1000.0) } else { format!("{}+{:05.2}", (m / 100.0) as i64, m % 100.0) };
                    c.line(id, on - n * (2.0 * pm), on + n * (8.0 * pm), 1);
                    c.text(id, on + n * (9.0 * pm) + p2(0.0, 1.0 * pm), &words, 2.5, false, 0.0);
                }
                _ => {
                    c.push(id, Shape::Circle(p, r * 0.8), 2, BLACK, WHITE, false);
                    c.text(id, p, &e.text, 2.5, true, 0.0);
                }
            }
        }
        ContourLabel if line => {
            let step = doc.contour_step();
            for g in doc.elems.iter().filter(|g| g.kind == Topo && g.p3.len() >= 3) {
                for (a, b, z) in doc.contours(g, step) {
                    if let Some((x, s, t)) = line_isect(p, e.pts[1], a, b).filter(|x| (0.0..=1.0).contains(&x.1) && (0.0..=1.0).contains(&x.2)) {
                        let _ = (s, t);
                        let words = fmt_len(z, u);
                        let w = words.chars().count() as f64 * 0.7 * pm;
                        c.poly(id, vec![x + p2(-w, -1.4 * pm), x + p2(w, -1.4 * pm), x + p2(w, 1.4 * pm), x + p2(-w, 1.4 * pm)], 0, WHITE);
                        c.text(id, x, &words, 2.0, true, 0.0);
                    }
                }
            }
        }
        LegendBox => {
            let of = e.ty.clone();
            let rows = legend_rows(doc, c.v, &of);
            c.text(id, p, &of, 3.5, false, 0.0);
            for (i, (col, words)) in rows.iter().enumerate() {
                let q = p - p2(0.0, (i as f64 * 6.0 + 10.0) * pm);
                let mut x = 0.0;
                if let Some(col) = col {
                    c.push(id, Shape::Poly(vec![q, q + p2(8.0 * pm, 0.0), q + p2(8.0 * pm, 4.0 * pm), q + p2(0.0, 4.0 * pm)]), 1, BLACK, Some([col[0], col[1], col[2], 255]), false);
                    x = 10.0 * pm;
                }
                c.text(id, q + p2(x, 3.5 * pm), words, 2.5, false, 0.0);
            }
        }
        _ => {}
    }
}

/// The table of revisions in the title strip of a sheet.
pub fn sheet_kit(c: &mut Ctx, right: f64, top: f64, strip: f64) {
    let rows: Vec<Vec<String>> = c.doc.kit.tables.get("Revisions").cloned().unwrap_or_default().into_iter().filter(|r| r.iter().skip(1).any(|s| !s.is_empty())).collect();
    if rows.is_empty() {
        return;
    }
    let x = right - strip + mm(4.0);
    let y = top - mm(36.0);
    c.text(0, p2(x, y), "Revisions", 2.5, false, 0.0);
    for (i, r) in rows.iter().take(14).enumerate() {
        let yy = y - mm(6.0 * (i as f64 + 1.0));
        c.line(0, p2(x, yy + mm(1.0)), p2(right - mm(4.0), yy + mm(1.0)), 1);
        for (k, dx) in [0.0, 10.0, 34.0].iter().enumerate() {
            c.text(0, p2(x + mm(*dx), yy), r.get(k).map(|s| s.as_str()).unwrap_or(""), 2.0, false, 0.0);
        }
    }
}
