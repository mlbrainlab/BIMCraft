//! Drawings and solids other CAD programs read and write: DWG and DXF with a layer for every
//! category, 3D models as DWG solids, SAT, and the scene formats FBX, COLLADA and glTF. The
//! bytes of these files are the work of the library acadrust (MPL-2.0); what goes into them,
//! and what is made of them, is decided here.
use crate::geom::*;
use crate::model::*;
use crate::read::{Body, Drawing};
use crate::render::*;
use crate::units::*;
use acadrust::entities::acis::{primitives::build_planar_body, SatCoedge, SatConeSurface, SatDocument, SatEdge, SatEllipseCurve, SatLoop, SatPoint, SatPointer, SatToken, SatVertex, Sense};
use acadrust::entities::{solid3d::Solid3D, Face3D, Hatch, LwPolyline, PolylineEdge, Text, TextHorizontalAlignment, TextVerticalAlignment};
use acadrust::entities::{BoundaryEdge, BoundaryPath, Circle, EntityCommon};
use acadrust::io::interchange as scene;
use acadrust::tables::{Layer, LineType};
use acadrust::types::{Vector2, Vector3};
use acadrust::{CadDocument, Color, DwgReader, DwgWriter, DxfVersion, DxfWriter, EntityType, Line, LineWeight};
use std::collections::{BTreeMap, HashMap};

type V3 = [f64; 3];

/// Drawing units in a foot, and the number drawings know that unit by.
fn unit(u: UnitSys) -> (f64, i16) {
    match u {
        UnitSys::Metric => (304.8, 4),
        UnitSys::Imperial => (12.0, 1),
    }
}
/// The widths of lines a drawing may have, in hundredths of a millimetre.
const WEIGHTS: [i16; 24] = [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];
fn weight(pen: u8) -> LineWeight {
    let w = (pen_mm(pen) * 100.0).round() as i16;
    LineWeight::Value(*WEIGHTS.iter().min_by_key(|x| (**x - w).abs()).unwrap())
}
/// Black is the colour that turns white on a dark screen.
fn color(c: [u8; 3]) -> Color {
    if c.iter().all(|x| *x < 16) { Color::Index(7) } else { Color::Rgb { r: c[0], g: c[1], b: c[2] } }
}
fn blank(doc: &Doc) -> CadDocument {
    // (2013: every program of the last thirteen years opens it)
    let mut d = CadDocument::with_version(DxfVersion::AC1027);
    d.header.insertion_units = unit(doc.units).1;
    d.header.measurement = (doc.units == UnitSys::Metric) as i16;
    let mut dashed = LineType::new("DASHED");
    dashed.description = "__ __ __".into();
    let on = unit(doc.units).0 * mm(6.0);
    dashed.elements = vec![acadrust::tables::LineTypeElement::dash(on), acadrust::tables::LineTypeElement::space(on * 0.5)];
    dashed.pattern_length = on * 1.5;
    let _ = d.line_types.add(dashed);
    d
}
/// The layer of an element's category, made when it is the first of it.
fn layer(d: &mut CadDocument, doc: &Doc, id: Id) -> String {
    let name: String = match doc.get(id) {
        Some(e) => e.kind.label().chars().map(|c| if "<>/\\\":;?*|=',`".contains(c) { '-' } else { c }).collect(),
        None if id == 0 => "0".into(),
        None => "Levels and Grids".into(),
    };
    if !d.layers.contains(&name) {
        let mut l = Layer::new(name.clone());
        l.color = Color::Index(7);
        let _ = d.layers.add(l);
    }
    name
}

/// What a view or sheet shows, as a flat drawing at its true size.
pub fn flat(doc: &Doc, prims: &[Prim]) -> CadDocument {
    let mut d = blank(doc);
    let k = unit(doc.units).0;
    let v3 = |p: P2| Vector3::new(p.x * k, p.y * k, 0.0);
    let v2 = |p: &P2| Vector2::new(p.x * k, p.y * k);
    // filled areas lie under the lines
    for p in prims {
        let (Some(f), Shape::Poly(pts)) = (p.fill, &p.shape) else { continue };
        if f[3] < 30 || f[..3].iter().all(|c| *c > 250) || pts.len() < 3 {
            continue;
        }
        let mut h = Hatch::solid();
        h.common.layer = layer(&mut d, doc, p.id);
        h.common.color = color([f[0], f[1], f[2]]);
        let mut path = BoundaryPath::new();
        path.add_edge(BoundaryEdge::Polyline(PolylineEdge::new(pts.iter().map(v2).collect(), true)));
        h.add_path(path);
        let _ = d.add_entity(EntityType::Hatch(Box::new(h)));
    }
    for p in prims {
        if p.pen == 0 && !matches!(p.shape, Shape::Text { .. }) {
            continue;
        }
        let mut c = EntityCommon::new();
        c.layer = layer(&mut d, doc, p.id);
        c.color = color(p.color);
        if p.pen > 0 {
            c.line_weight = weight(p.pen);
        }
        if p.dash {
            c.linetype = "DASHED".into();
        }
        let long = |pts: &[P2], closed: bool, c: EntityCommon| {
            let mut l = LwPolyline::from_points(pts.iter().map(v2).collect());
            l.is_closed = closed;
            l.common = c;
            EntityType::LwPolyline(l)
        };
        match &p.shape {
            Shape::Line(a, b) => {
                let mut l = Line::from_points(v3(*a), v3(*b));
                l.common = c;
                let _ = d.add_entity(EntityType::Line(l));
            }
            Shape::Poly(v) if v.len() > 1 => drop(d.add_entity(long(v, true, c))),
            Shape::Open(v) if v.len() > 1 => drop(d.add_entity(long(v, false, c))),
            Shape::Circle(m, r) => {
                let mut o = Circle::new();
                (o.center, o.radius, o.common) = (v3(*m), r * k, c);
                let _ = d.add_entity(EntityType::Circle(o));
            }
            Shape::Text { p: at, s, h, center, rot, align } => {
                let lines: Vec<&str> = s.split('\n').collect();
                let step = h * 1.4;
                for (i, t) in lines.iter().enumerate().filter(|(_, t)| !t.trim().is_empty()) {
                    // the foot of each line of words
                    let down = if *center { ((lines.len() - 1) as f64 * 0.5 - i as f64) * step - h * 0.5 } else { -(i as f64) * step - h };
                    let q = v3(*at + p2(0.0, down).rot(*rot));
                    let mut w = Text::with_value(t.replace('°', "%%d").replace('±', "%%p"), q).with_height(h * k).with_rotation(*rot);
                    let side = if *center || *align == 1 { TextHorizontalAlignment::Center } else if *align == 2 { TextHorizontalAlignment::Right } else { TextHorizontalAlignment::Left };
                    if side != TextHorizontalAlignment::Left {
                        w.alignment_point = Some(q);
                    }
                    (w.horizontal_alignment, w.vertical_alignment, w.common) = (side, TextVerticalAlignment::Baseline, c.clone());
                    let _ = d.add_entity(EntityType::Text(w));
                }
            }
            _ => {}
        }
    }
    d
}
/// The whole building as solids, and as loose faces where a shape is not closed.
pub fn model(doc: &Doc) -> CadDocument {
    let mut d = blank(doc);
    let k = unit(doc.units).0;
    for e in doc.elems.iter().filter(|e| !e.kind.is_anno() && !e.linked) {
        let (solids, faces) = elem_geometry(doc, e);
        if faces.is_empty() && solids.is_empty() {
            continue;
        }
        let mut c = EntityCommon::new();
        c.layer = layer(&mut d, doc, e.id);
        c.color = color(faces.first().map(|f| f.color).or(solids.first().map(|s| s.color)).unwrap_or([0; 3]));
        match bodies(&solids, &faces, k) {
            Some(list) => {
                for b in list {
                    let mut s = Solid3D::new();
                    s.acis_data = acadrust::entities::solid3d::AcisData::from_sat_document(&b);
                    s.common = c.clone();
                    let _ = d.add_entity(EntityType::Solid3D(s));
                }
            }
            None => {
                let at = |p: &V3| Vector3::new(p[0] * k, p[1] * k, p[2] * k);
                for f in &faces {
                    let mut put = |q: [&V3; 4], hidden: [bool; 4]| {
                        let mut x = Face3D::new(at(q[0]), at(q[1]), at(q[2]), at(q[3]));
                        x.common = c.clone();
                        x.invisible_edges.set_first_invisible(hidden[0]);
                        x.invisible_edges.set_second_invisible(hidden[1]);
                        x.invisible_edges.set_third_invisible(hidden[2]);
                        x.invisible_edges.set_fourth_invisible(hidden[3]);
                        let _ = d.add_entity(EntityType::Face3D(x));
                    };
                    if f.pts.len() == 4 && flat_round(f) {
                        put([&f.pts[0], &f.pts[1], &f.pts[2], &f.pts[3]], [false; 4]);
                    } else {
                        let n = f.pts.len();
                        for t in corners(f) {
                            // only the sides of the face itself are seen
                            let inner = |a: usize, b: usize| (a + 1) % n != b && (b + 1) % n != a;
                            put([&f.pts[t[0]], &f.pts[t[1]], &f.pts[t[2]], &f.pts[t[2]]], [inner(t[0], t[1]), inner(t[1], t[2]), true, inner(t[2], t[0])]);
                        }
                    }
                }
            }
        }
    }
    d
}
pub fn dwg(d: &CadDocument) -> Result<Vec<u8>, String> {
    DwgWriter::write_to_vec(d).map_err(|e| format!("The drawing could not be written: {e}"))
}
pub fn dxf(d: &CadDocument) -> Result<Vec<u8>, String> {
    DxfWriter::new(d).write_to_vec().map_err(|e| format!("The drawing could not be written: {e}"))
}

// ---------- solids ----------

/// The triangles of a face that lies in any plane.
fn corners(f: &Face) -> Vec<[usize; 3]> {
    let n = f.normal();
    let a = n.map(f64::abs);
    let drop = if a[2] >= a[0] && a[2] >= a[1] { 2 } else if a[1] >= a[0] { 1 } else { 0 };
    let (x, y) = ((drop + 1) % 3, (drop + 2) % 3);
    let s = if n[drop] < 0.0 { -1.0 } else { 1.0 };
    triangulate(&f.pts.iter().map(|p| p2(p[x] * s, p[y])).collect::<Vec<_>>())
}
/// Whether a face with four corners has no inward one.
fn flat_round(f: &Face) -> bool {
    let t = corners(f);
    t.len() == 2 && {
        let n = f.normal();
        (0..4).all(|i| {
            let (a, b, c) = (f.pts[i], f.pts[(i + 1) % 4], f.pts[(i + 2) % 4]);
            let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - b[0], c[1] - b[1], c[2] - b[2]]);
            (u[1] * v[2] - u[2] * v[1]) * n[0] + (u[2] * v[0] - u[0] * v[2]) * n[1] + (u[0] * v[1] - u[1] * v[0]) * n[2] > 0.0
        })
    }
}
/// A closed body from faces that meet along whole sides; nothing when there is a gap.
fn closed(faces: &[Face], k: f64) -> Option<SatDocument> {
    let mut pts: Vec<V3> = vec![];
    let mut seen: HashMap<[i64; 3], usize> = HashMap::new();
    let mut rings = vec![];
    for f in faces {
        let mut ring: Vec<usize> = vec![];
        for p in &f.pts {
            let q = p.map(|x| x * k);
            let at = *seen.entry(q.map(|x| (x * 1000.0).round() as i64)).or_insert_with(|| {
                pts.push(q);
                pts.len() - 1
            });
            if ring.last() != Some(&at) && ring.first() != Some(&at) {
                ring.push(at);
            }
        }
        if ring.len() >= 3 {
            rings.push(ring);
        }
    }
    // (the side a face looks to has to be outside)
    let mut vol = 0.0;
    for r in &rings {
        for i in 1..r.len() - 1 {
            let (a, b, c) = (pts[r[0]], pts[r[i]], pts[r[i + 1]]);
            vol += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
        }
    }
    if vol < 0.0 {
        rings.iter_mut().for_each(|r| r.reverse());
    }
    build_planar_body(&pts, &rings)
}
fn bodies(solids: &[Solid], faces: &[Face], k: f64) -> Option<Vec<SatDocument>> {
    if faces.len() > 2000 {
        return None;
    }
    if let Some(one) = closed(faces, k) {
        return Some(vec![one]);
    }
    let each: Vec<SatDocument> = solids
        .iter()
        .filter_map(|s| {
            let mut f = vec![];
            solid_faces(s, &mut f);
            closed(&f, k)
        })
        .collect();
    (!each.is_empty() && each.len() == solids.len()).then_some(each)
}
/// Several bodies as one file: each one's records go behind the last one's.
fn join(list: Vec<SatDocument>) -> Option<SatDocument> {
    let n = list.len();
    let mut it = list.into_iter();
    let mut all = it.next()?;
    for d in it {
        let by = all.records.len() as i32;
        let shift = |p: &mut SatPointer| {
            if p.0 >= 0 {
                p.0 += by;
            }
        };
        for mut r in d.records {
            r.index += by;
            r.raw_text = None;
            shift(&mut r.attribute);
            for t in &mut r.tokens {
                if let SatToken::Pointer(p) = t {
                    shift(p);
                }
            }
            all.records.push(r);
        }
    }
    all.header.num_records = all.records.len();
    all.header.num_bodies = n;
    Some(all)
}
/// The building as ACIS solids in text form. Gives how many bodies there are, and how many
/// things have no closed shape and stay out.
pub fn sat(doc: &Doc) -> Result<(Vec<u8>, usize, usize), String> {
    let k = unit(doc.units).0;
    let (mut all, mut out) = (vec![], 0);
    for e in doc.elems.iter().filter(|e| !e.kind.is_anno() && !e.linked) {
        let (solids, faces) = elem_geometry(doc, e);
        if faces.is_empty() && solids.is_empty() {
            continue;
        }
        match bodies(&solids, &faces, k) {
            Some(l) => all.extend(l),
            None => out += 1,
        }
    }
    let n = all.len();
    let mut one = join(all).ok_or("There is nothing in this project with a closed shape.")?;
    one.header.product_id = "BIMCraft".into();
    // (how many millimetres one unit is)
    one.header.spatial_resolution = if doc.units == UnitSys::Metric { 1.0 } else { 25.4 };
    Ok((one.to_sat_string().into_bytes(), n, out))
}
/// The flat faces of ACIS solids, with round sides as short straight pieces, and how many
/// faces are curved and stay out.
fn sat_faces(d: &SatDocument) -> (Vec<Vec<V3>>, usize) {
    let (turn, by, scale) = d.placement();
    let place = |p: V3| -> V3 { std::array::from_fn(|c| (p[0] * turn[0][c] + p[1] * turn[1][c] + p[2] * turn[2][c]) * scale + by[c]) };
    let corner = |p: SatPointer| -> Option<V3> {
        let v = SatVertex::from_record(d.resolve(p)?)?;
        let q = SatPoint::from_record(d.resolve(v.point())?)?.position();
        Some([q.0, q.1, q.2])
    };
    let (mut out, mut curved) = (vec![], 0);
    for f in d.faces() {
        let surface = d.resolve(f.surface());
        let plane = surface.is_some_and(|s| s.entity_type.starts_with("plane"));
        let tube = surface.and_then(SatConeSurface::from_record);
        if !plane && tube.is_none() {
            curved += 1;
            continue;
        }
        let mut rings: Vec<Vec<V3>> = vec![];
        let mut l = f.first_loop();
        for _ in 0..1000 {
            let Some(one) = d.resolve(l).and_then(SatLoop::from_record) else { break };
            let first = one.first_coedge();
            let (mut c, mut ring) = (first, vec![]);
            for _ in 0..100_000 {
                let Some(co) = d.resolve(c).and_then(SatCoedge::from_record) else { break };
                let Some(e) = d.resolve(co.edge()).and_then(SatEdge::from_record) else { break };
                let back = co.sense() == Sense::Reversed;
                let (a, b) = (corner(e.start_vertex()), corner(e.end_vertex()));
                if let (Some(a), Some(b)) = (a, b) {
                    let mut way = vec![a];
                    if let Some(o) = d.resolve(e.curve()).filter(|r| r.entity_type.starts_with("ellipse")).and_then(SatEllipseCurve::from_record) {
                        way = round(&o, a, b, e.sense() == Sense::Reversed);
                    }
                    way.push(b);
                    if back {
                        way.reverse();
                    }
                    way.pop();
                    ring.extend(way);
                }
                c = co.next();
                if c == first || c.is_null() {
                    break;
                }
            }
            if ring.len() > 2 {
                rings.push(ring);
            }
            l = one.next_loop();
            if l.is_null() {
                break;
            }
        }
        if let Some(t) = tube {
            match rolled(&t, &rings, f.sense() == Sense::Reversed) {
                Some(l) => out.extend(l.into_iter().map(|r| r.into_iter().map(place).collect::<Vec<_>>())),
                None => curved += 1,
            }
            continue;
        }
        if f.sense() == Sense::Reversed {
            rings.iter_mut().for_each(|r| r.reverse());
        }
        out.extend(with_holes(rings).into_iter().map(|r| r.into_iter().map(place).collect::<Vec<_>>()));
    }
    (out, curved)
}
/// The side of a cylinder or cone between its edges as triangles: it is unrolled, cut into
/// triangles there, and rolled up again.
fn rolled(s: &SatConeSurface, rings: &[Vec<V3>], inside: bool) -> Option<Vec<Vec<V3>>> {
    let full = std::f64::consts::TAU;
    let t3 = |p: (f64, f64, f64)| [p.0, p.1, p.2];
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (c, n, u) = (t3(s.center()), t3(s.axis()), t3(s.major_axis()));
    let v = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]];
    let r = dot(u, u).sqrt().max(1e-9);
    let ratio = s.ratio().abs().max(1e-6);
    // every edge as a way on the unrolled side; one that goes all round ends a full turn on
    let mut ways: Vec<(Vec<P2>, Vec<V3>, bool)> = vec![];
    for ring in rings {
        let spot = |p: &V3| {
            let q: V3 = std::array::from_fn(|i| p[i] - c[i]);
            p2((dot(q, v) / ratio).atan2(dot(q, u)), dot(q, n))
        };
        let mut way: Vec<P2> = vec![];
        let (mut pts, mut at) = (ring.clone(), 0.0);
        pts.push(ring[0]);
        for p in &pts {
            let mut q = spot(p);
            if !way.is_empty() {
                q.x += ((at - q.x) / full).round() * full;
            }
            at = q.x;
            way.push(q);
        }
        let round = (way[way.len() - 1].x - way[0].x).abs() > 3.0;
        if !round {
            way.pop();
            pts.pop();
        }
        ways.push((way, pts, round));
    }
    let (mut flat, mut pts) = (vec![], vec![]);
    let (turns, others): (Vec<_>, Vec<_>) = ways.into_iter().partition(|w| w.2);
    match (turns.len(), others.len()) {
        (0, 1) => (flat, pts) = (others[0].0.clone(), others[0].1.clone()),
        // two edges all round: one there, the other one back
        (2, 0) => {
            let (a, mut b) = (turns[0].clone(), turns[1].clone());
            let way = |w: &[P2]| w[w.len() - 1].x > w[0].x;
            if way(&a.0) == way(&b.0) {
                b.0.reverse();
                b.1.reverse();
            }
            // both begin at the same place
            let end = a.0[a.0.len() - 1].x;
            let by = b.0.iter().enumerate().min_by(|x, y| {
                let off = |q: &P2| { let d = (q.x - end).rem_euclid(full); d.min(full - d) };
                off(x.1).total_cmp(&off(y.1))
            })?.0;
            let m = b.0.len() - 1;
            flat.extend(a.0.iter().copied());
            pts.extend(a.1.iter().copied());
            let dir = (b.0[m].x - b.0[0].x).signum();
            let base = b.0[by].x;
            for i in 0..=m {
                let j = (by + i) % m;
                let mut x = (b.0[j].x - base) * dir;
                x = x.rem_euclid(full);
                if i == 0 {
                    x = 0.0;
                } else if i == m || x < 1e-9 {
                    x = full;
                }
                flat.push(p2(end + dir * x, b.0[j].y));
                pts.push(b.1[j]);
            }
        }
        _ => return None,
    }
    let wide: Vec<P2> = flat.iter().map(|q| p2(q.x * r, q.y)).collect();
    let mut out = vec![];
    let mut sum = 0.0;
    for t in strip(&wide)? {
        sum += poly_area(&[wide[t[0]], wide[t[1]], wide[t[2]]]).abs();
        let mut f = vec![pts[t[0]], pts[t[1]], pts[t[2]]];
        // it looks away from the axis, or towards it
        let (a, b): (V3, V3) = (std::array::from_fn(|i| f[1][i] - f[0][i]), std::array::from_fn(|i| f[2][i] - f[0][i]));
        let m = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let mid: V3 = std::array::from_fn(|i| (f[0][i] + f[1][i] + f[2][i]) / 3.0 - c[i]);
        let h = dot(mid, n);
        let away: V3 = std::array::from_fn(|i| mid[i] - n[i] * h);
        if (dot(m, away) < 0.0) != inside {
            f.swap(1, 2);
        }
        out.push(f);
    }
    ((sum - poly_area(&wide).abs()).abs() < 1e-4 * poly_area(&wide).abs().max(1e-9) && !out.is_empty()).then_some(out)
}
/// Cuts an outline into triangles that use every one of its points, also those in the middle
/// of a straight side, by the shortest cut each time.
fn strip(p: &[P2]) -> Option<Vec<[usize; 3]>> {
    if p.len() > 600 {
        return None;
    }
    let mut idx: Vec<usize> = (0..p.len()).collect();
    if poly_area(p) < 0.0 {
        idx.reverse();
    }
    let tiny = 1e-10 * poly_area(p).abs().max(1e-9);
    let mut out = vec![];
    while idx.len() > 3 {
        let m = idx.len();
        let mut best: Option<(f64, usize)> = None;
        for i in 0..m {
            let (a, b, c) = (p[idx[(i + m - 1) % m]], p[idx[i]], p[idx[(i + 1) % m]]);
            let cut = a.dist(c);
            if (b - a).cross(c - b) <= tiny || best.is_some_and(|x| x.0 <= cut) {
                continue;
            }
            let inside = |q: P2| (b - a).cross(q - a) > -tiny && (c - b).cross(q - b) > -tiny && (a - c).cross(q - c) > -tiny;
            if (0..m).filter(|k| *k != i && *k != (i + 1) % m && *k != (i + m - 1) % m).any(|k| inside(p[idx[k]])) {
                continue;
            }
            best = Some((cut, i));
        }
        let i = best?.1;
        out.push([idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]]);
        idx.remove(i);
    }
    out.push([idx[0], idx[1], idx[2]]);
    Some(out)
}
/// The way along an ellipse from one point to another, without the last point.
fn round(o: &SatEllipseCurve, a: V3, b: V3, against: bool) -> Vec<V3> {
    let t3 = |p: (f64, f64, f64)| [p.0, p.1, p.2];
    let (c, n, u, r) = (t3(o.center()), t3(o.normal()), t3(o.major_axis()), o.ratio());
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let v = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]].map(|x| x * r);
    let (lu, lv) = (dot(u, u).max(1e-18), dot(v, v).max(1e-18));
    let at = |p: V3| {
        let q: V3 = std::array::from_fn(|i| p[i] - c[i]);
        (dot(q, v) / lv).atan2(dot(q, u) / lu)
    };
    let (s, mut e) = (at(a), at(b));
    let full = std::f64::consts::TAU;
    if against {
        while e > s - 1e-9 {
            e -= full;
        }
    } else {
        while e < s + 1e-9 {
            e += full;
        }
    }
    let k = ((e - s).abs() / (full / 24.0)).ceil().max(1.0) as usize;
    (0..k)
        .map(|i| {
            let (sin, cos) = (s + (e - s) * i as f64 / k as f64).sin_cos();
            std::array::from_fn(|x| c[x] + u[x] * cos + v[x] * sin)
        })
        .collect()
}
/// One outline from an outline and its holes, joined by cuts there and back.
fn with_holes(mut rings: Vec<Vec<V3>>) -> Vec<Vec<V3>> {
    if rings.len() < 2 {
        return rings;
    }
    let size = |r: &Vec<V3>| {
        let mut n = [0.0; 3];
        for i in 1..r.len() - 1 {
            let (u, v): (V3, V3) = (std::array::from_fn(|k| r[i][k] - r[0][k]), std::array::from_fn(|k| r[i + 1][k] - r[0][k]));
            n[0] += u[1] * v[2] - u[2] * v[1];
            n[1] += u[2] * v[0] - u[0] * v[2];
            n[2] += u[0] * v[1] - u[1] * v[0];
        }
        (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
    };
    rings.sort_by(|a, b| size(b).total_cmp(&size(a)));
    let mut one = rings.remove(0);
    for h in rings {
        let far = |a: &V3, b: &V3| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>();
        let (mut best, mut at) = (f64::MAX, (0, 0));
        for (i, p) in one.iter().enumerate() {
            for (j, q) in h.iter().enumerate() {
                if far(p, q) < best {
                    (best, at) = (far(p, q), (i, j));
                }
            }
        }
        let mut way: Vec<V3> = h[at.1..].iter().chain(&h[..=at.1]).copied().collect();
        way.push(one[at.0]);
        one.splice(at.0 + 1..at.0 + 1, way);
    }
    vec![one]
}
/// A body with a round side is all triangles, so that only its true edges get lines.
fn triangles_only(f: &mut Vec<Vec<V3>>) {
    if f.iter().any(|p| p.len() > 3) && f.iter().filter(|p| p.len() == 3).count() > 12 {
        *f = std::mem::take(f)
            .into_iter()
            .flat_map(|pts| {
                let one = Face { mat: 0, uv: None, id: 0, pts, color: [0; 3], alpha: 255, edges: None };
                corners(&one).into_iter().map(|t| t.map(|i| one.pts[i]).to_vec()).collect::<Vec<_>>()
            })
            .collect();
    }
}
/// Reads a SAT file. `k`: its unit in feet when it does not say.
pub fn read_sat(text: &str, k: f64) -> Result<(Vec<Body>, usize), String> {
    let d = SatDocument::parse(text).map_err(|e| format!("This is not a SAT file this program can read: {e:?}"))?;
    let mm_each = d.header.spatial_resolution;
    let k = if mm_each > 0.0 && (mm_each - 10.0).abs() > 1e-9 { mm_each / 304.8 } else { k };
    let mut curved = 0;
    let mut out = vec![];
    for (i, one) in d.split_bodies().iter().enumerate() {
        let (mut f, c) = sat_faces(one);
        curved += c;
        triangles_only(&mut f);
        if !f.is_empty() {
            out.push(crate::read::mesh(format!("Solid {}", i + 1), f.into_iter().map(|p| p.into_iter().map(|q| q.map(|x| x * k)).collect()).collect()));
        }
    }
    Ok((out, curved))
}

/// Reads a drawing of the kind its file's ending says: DWG, DGN or else DXF.
pub fn read_drawing(bytes: Vec<u8>, end: &str, k: f64) -> Result<(Drawing, usize), String> {
    match end {
        "dwg" => read_dwg(bytes, k),
        "dgn" => crate::dgn::read(&bytes, k),
        _ => Ok((crate::read::dxf(&String::from_utf8_lossy(&bytes), k), 0)),
    }
}
/// Reads a DWG drawing: as the DXF it would be, and the flat faces of its solids. `k`: its
/// unit in feet when it does not say. Gives also how many curved faces were left out.
pub fn read_dwg(bytes: Vec<u8>, k: f64) -> Result<(Drawing, usize), String> {
    let bad = |e: &dyn std::fmt::Display| format!("This drawing could not be read: {e}");
    let mut d = DwgReader::from_stream(std::io::Cursor::new(bytes)).read().map_err(|e| bad(&e))?;
    let k = match d.header.insertion_units {
        1 => 1.0 / 12.0,
        2 => 1.0,
        4 => 1.0 / 304.8,
        5 => 1.0 / 30.48,
        6 => 1.0 / 0.3048,
        _ => k,
    };
    let (mut faces, mut curved) = (vec![], 0);
    for e in d.entities() {
        let data = match e {
            EntityType::Solid3D(s) => &s.acis_data,
            EntityType::Region(s) => &s.acis_data,
            EntityType::Body(s) => &s.acis_data,
            _ => continue,
        };
        if let Some(sat) = data.parse() {
            let (mut f, c) = sat_faces(&sat);
            triangles_only(&mut f);
            faces.extend(f.into_iter().map(|p| p.into_iter().map(|q| q.map(|x| x * k)).collect::<Vec<V3>>()));
            curved += c;
        }
    }
    // (older drawings are told in the words of a newer one, so nothing in them is lost)
    if d.version < DxfVersion::AC1021 {
        d.version = DxfVersion::AC1027;
    }
    let text = DxfWriter::new(&d).write_to_vec().map_err(|e| bad(&e))?;
    let mut out = crate::read::dxf(&String::from_utf8_lossy(&text), k);
    out.faces.extend(faces);
    Ok((out, curved))
}

// ---------- scenes ----------

/// The building as a scene: a node for every thing, its faces sorted by colour.
fn to_scene(doc: &Doc) -> scene::Scene {
    let mut s = scene::Scene::new(0.3048, scene::UpAxis::Z);
    let mut paints: BTreeMap<[u8; 4], usize> = BTreeMap::new();
    for e in doc.elems.iter().filter(|e| !e.kind.is_anno()) {
        let faces = elem_geometry(doc, e).1;
        if faces.is_empty() {
            continue;
        }
        let mut m = scene::MeshData { name: format!("{} {}", e.kind.label(), e.id), ..Default::default() };
        let mut groups: BTreeMap<usize, Vec<[u32; 3]>> = BTreeMap::new();
        for f in &faces {
            let key = [f.color[0], f.color[1], f.color[2], f.alpha];
            let paint = *paints.entry(key).or_insert_with(|| {
                let c = |x: u8| scene::srgb_to_linear(x as f32 / 255.0);
                let mut p = scene::Material::named(&format!("Colour {:02X}{:02X}{:02X}{}", key[0], key[1], key[2], if key[3] < 255 { " clear" } else { "" }), [c(key[0]), c(key[1]), c(key[2]), key[3] as f32 / 255.0]);
                (p.roughness, p.double_sided) = (0.9, true);
                s.materials.push(p);
                s.materials.len() - 1
            });
            let base = m.positions.len() as u32;
            let n = f.normal();
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
            for p in &f.pts {
                m.positions.push(*p);
                m.normals.push(n.map(|x| (x / l) as f32));
            }
            groups.entry(paint).or_default().extend(corners(f).into_iter().map(|t| t.map(|i| base + i as u32)));
        }
        m.groups = groups.into_iter().map(|(p, triangles)| scene::TriangleGroup { material: Some(p), triangles }).collect();
        s.meshes.push(m);
        let name = format!("{}{}", s.meshes.last().unwrap().name, if e.ty.is_empty() { String::new() } else { format!(" - {}", e.ty) });
        s.nodes.push(scene::Node { name, parent: None, local: scene::IDENTITY, mesh: Some(s.meshes.len() - 1) });
    }
    s
}
/// Writes the building as FBX, COLLADA or glTF: the file's ending says which.
pub fn write_scene(doc: &Doc, to: &std::path::Path) -> Result<usize, String> {
    let s = to_scene(doc);
    if s.nodes.is_empty() {
        return Err("There is nothing in this project with a shape.".into());
    }
    scene::write_file(&s, to).map_err(|e| format!("The file could not be written: {e}"))?;
    Ok(s.nodes.len())
}
/// Reads FBX, COLLADA and glTF files. `k`: their unit in feet when they do not say.
pub fn read_scene(from: &std::path::Path, k: f64) -> Result<Vec<Body>, String> {
    let ask = scene::ReadOptions { fallback_unit: Some(k * 0.3048), ..Default::default() };
    let s = scene::read_file(from, &ask).map_err(|e| format!("This file could not be read: {e}"))?;
    let s = s.converted(0.3048, scene::UpAxis::Z);
    let mut out = vec![];
    for (name, m) in s.baked() {
        let faces: Vec<Vec<V3>> = m.groups.iter().flat_map(|g| &g.triangles).map(|t| t.iter().map(|i| m.positions[*i as usize]).collect()).collect();
        if !faces.is_empty() {
            out.push(crate::read::mesh(name, faces));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("bimcraft-cad-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }
    fn span(p: impl Iterator<Item = V3>) -> (V3, V3) {
        p.fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| (std::array::from_fn(|i| lo[i].min(p[i])), std::array::from_fn(|i| hi[i].max(p[i]))))
    }
    fn near(a: (V3, V3), b: (V3, V3), by: f64) -> bool {
        (0..3).all(|i| (a.0[i] - b.0[i]).abs() < by && (a.1[i] - b.1[i]).abs() < by)
    }

    #[test]
    fn drawings_come_back_from_dwg_and_dxf() {
        for units in [UnitSys::Metric, UnitSys::Imperial] {
            let mut doc = Doc::sample();
            doc.units = units;
            let v = doc.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
            let prims = view_prims(&doc, &v, &Hide::default());
            let d = flat(&doc, &prims);
            assert!(d.layers.contains("Walls") && d.layers.contains("Doors"), "{:?}", d.layers.names().collect::<Vec<_>>());
            let size = span(prims.iter().filter(|p| p.pen > 0).flat_map(|p| match &p.shape {
                Shape::Line(a, b) => vec![*a, *b],
                Shape::Poly(v) | Shape::Open(v) => v.clone(),
                _ => vec![],
            }).map(|p| [p.x, p.y, 0.0]));
            let words = prims.iter().filter(|p| matches!(&p.shape, Shape::Text { s, .. } if s.contains("Kitchen"))).count();
            let a = read_dwg(dwg(&d).unwrap(), 1.0).unwrap().0;
            let b = crate::read::dxf(&String::from_utf8(dxf(&d).unwrap()).unwrap(), 1.0);
            for x in [&a, &b] {
                // (circles are no lines in what went in, and are in what comes back)
                let s = span(x.lines.iter().flat_map(|l| [l.0, l.1]));
                assert!((0..2).all(|i| s.0[i] < size.0[i] + 1e-3 && s.1[i] > size.1[i] - 1e-3 && s.0[i] > size.0[i] - 6.0 && s.1[i] < size.1[i] + 6.0), "{s:?} {size:?}");
                assert_eq!(x.words.iter().filter(|w| w.3.contains("Kitchen")).count(), words);
            }
            assert_eq!((a.lines.len(), a.words.len()), (b.lines.len(), b.words.len()));
        }
    }
    #[test]
    fn solids_come_back_from_dwg_and_sat() {
        let doc = Doc::sample();
        let all = span(all_faces(&doc).into_iter().flat_map(|f| f.pts));
        let d = model(&doc);
        let solids = d.entities().filter(|e| matches!(e, EntityType::Solid3D(_))).count();
        assert!(solids > 20, "{solids}");
        let (back, curved) = read_dwg(dwg(&d).unwrap(), 1.0).unwrap();
        assert!(curved == 0 && near(span(back.faces.iter().flatten().copied()), all, 1e-2), "{:?} {:?}", span(back.faces.iter().flatten().copied()), all);
        let (text, n, out) = sat(&doc).unwrap();
        println!("{solids} solids in the drawing, {n} bodies, {out} left out");
        let (list, curved) = read_sat(&String::from_utf8(text).unwrap(), 1.0).unwrap();
        assert_eq!((list.len(), curved), (n, 0));
        // one box keeps its size
        let mut doc = Doc::new(UnitSys::Metric);
        let l = doc.levels[0].id;
        let mut e = doc.make(Kind::Floor, l, None);
        e.pts = vec![p2(0.0, 0.0), p2(10.0, 0.0), p2(10.0, 4.0), p2(0.0, 4.0)];
        e.h = 1.0;
        doc.elems.push(e);
        let size = span(all_faces(&doc).into_iter().flat_map(|f| f.pts));
        let (text, n, out) = sat(&doc).unwrap();
        assert_eq!((n, out), (1, 0));
        let (list, _) = read_sat(&String::from_utf8(text).unwrap(), 1.0).unwrap();
        assert_eq!(list[0].faces.len(), 6);
        assert!(near(span(list[0].faces.iter().flat_map(|f| f.pts.iter().map(|p| p.map(|x| x as f64)))), size, 1e-4));
    }
    #[test]
    fn round_bodies_come_in_with_their_sides() {
        use acadrust::entities::acis::primitives as p;
        let size = |f: &[Vec<V3>]| -> f64 {
            // the volume inside, when every face looks outside
            f.iter().map(|r| (1..r.len() - 1).map(|i| { let (a, b, c) = (r[0], r[i], r[i + 1]); a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]) }).sum::<f64>()).sum::<f64>() / 6.0
        };
        let (f, curved) = sat_faces(&p::build_cylinder([0.0, 0.0, 0.0], 2.0, 6.0));
        assert_eq!(curved, 0);
        let s = span(f.iter().flatten().copied());
        assert!(near(s, ([-2.0, -2.0, 0.0], [2.0, 2.0, 6.0]), 1e-6), "{s:?}");
        let want = 0.5 * 24.0 * 4.0 * (std::f64::consts::TAU / 24.0).sin() * 6.0;
        assert!((size(&f) - want).abs() < 1e-6 && f.len() == 50, "{} {want} {}", size(&f), f.len());
        // a ball has no edge to begin at
        assert_eq!(sat_faces(&p::build_sphere([0.0; 3], 1.0)).1, 1);
    }
    #[test]
    fn a_hole_is_cut_into_its_face() {
        let sq = |a: f64, b: f64| vec![[a, a, 0.0], [b, a, 0.0], [b, b, 0.0], [a, b, 0.0]];
        let mut hole = sq(3.0, 5.0);
        hole.reverse();
        let l = with_holes(vec![hole, sq(0.0, 10.0)]);
        let flat: Vec<P2> = l[0].iter().map(|p| p2(p[0], p[1])).collect();
        assert!(l.len() == 1 && (poly_area(&flat) - 96.0).abs() < 1e-9);
    }
    /// Real drawings of other programs: BIMCRAFT_CAD names a folder of them.
    #[test]
    fn real_drawings_are_read() {
        let Ok(dir) = std::env::var("BIMCRAFT_CAD") else { return };
        let mut dirs = vec![std::path::PathBuf::from(dir)];
        let (mut good, mut bad, mut empty) = (0, 0, 0);
        while let Some(d) = dirs.pop() {
            for f in std::fs::read_dir(&d).into_iter().flatten().flatten().map(|f| f.path()) {
                if f.is_dir() {
                    dirs.push(f);
                    continue;
                }
                let end = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                if end != "dwg" && end != "dxf" {
                    continue;
                }
                let bytes = std::fs::read(&f).unwrap();
                let name = f.file_name().unwrap().to_string_lossy().to_string();
                let got = std::panic::catch_unwind(|| if end == "dwg" { read_dwg(bytes, 1.0) } else { Ok((crate::read::dxf(&String::from_utf8_lossy(&bytes), 1.0), 0)) });
                match got {
                    Ok(Ok((d, curved))) => {
                        let s = span(d.lines.iter().flat_map(|l| [l.0, l.1]).chain(d.faces.iter().flatten().copied()));
                        let none = d.lines.is_empty() && d.faces.is_empty() && d.words.is_empty();
                        empty += none as i32;
                        good += 1;
                        if none || good % 40 == 1 || curved > 0 || std::env::var("BIMCRAFT_CAD_ALL").is_ok() {
                            println!("{name}: {} lines, {} words, {} faces, {curved} curved left out, {s:.2?}", d.lines.len(), d.words.len(), d.faces.len());
                        }
                    }
                    Ok(Err(e)) => {
                        bad += 1;
                        println!("{name}: {e}");
                    }
                    Err(_) => {
                        bad += 1;
                        println!("{name}: STOPPED");
                    }
                }
            }
        }
        println!("{good} read ({empty} empty), {bad} not");
    }
    #[test]
    fn scenes_come_back_at_their_size() {
        let doc = Doc::sample();
        let all = span(all_faces(&doc).into_iter().flat_map(|f| f.pts));
        for end in ["fbx", "dae", "glb", "gltf"] {
            let to = temp(&format!("house.{end}"));
            let n = write_scene(&doc, &to).unwrap();
            let l = read_scene(&to, 1.0).unwrap();
            assert_eq!(l.len(), n, "{end}");
            assert!(near(span(l.iter().flat_map(|b| &b.faces).flat_map(|f| f.pts.iter().map(|p| p.map(|x| x as f64)))), all, 1e-2), "{end}");
        }
    }
}
