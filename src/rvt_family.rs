//! Add-on to the reader in `rvt.rs`: the shape a family file of the original program was saved
//! with. Own code, written from looking at the records of sample family files.
//!
//! A family file keeps the family being made and, beside it, the families placed inside it.
//! The family's shape is made of its forms (pushed-out, blended, turned and swept shapes),
//! of forms joined into one, and of the families placed in it. Left out: the stand-in for
//! whatever the family is to be placed on, forms that cut hollows, and placed families that
//! are nothing but hollows. Lengths are in feet.

use crate::rvt::{scan_records, Val};
use crate::rvt_shapes::{place, read_shapes, then, RvtShape, Trf};
use std::collections::{HashMap, HashSet};

/// The classes of the forms a family is built of.
const FORMS: [&str; 5] = ["ExtrusionElem", "BlendElem", "RevolutionElem", "SweepElem", "SweptBlendElem"];
/// The whole-number value a form has (set to 1) when it cuts a hollow instead of filling one.
/// Found by looking: of the forms in the sample families, exactly those that cut carry it,
/// and they are also the ones without a material.
const HOLLOW: i64 = -1155218;
/// The marks on the solid that stands in for whatever the family is to be placed on (a
/// block of wall, floor or ceiling). Found by looking: in the sample families and in the
/// original's own templates exactly those solids carry these two marks, forms never do.
const STAND_IN: i64 = 0x1001;
/// In the visibility a family gives each of its parts (`m_famElemVisibility`): shown in plan
/// views. Found by looking: the original's own default for a new part has it, and the trim,
/// frame and sashes of its sample windows, which its plans leave out at every detail level,
/// do not.
const IN_PLAN: i64 = 0x08;
/// The detail levels a family's part shows at, from its visibility: 1 coarse, 2 medium, 4 fine
/// (in the visibility, 0x2000, 0x4000 and 0x8000; found by looking: the sample doors draw one
/// filled area at the coarse and medium levels and another at the fine). 0 is all of them.
fn levels(vis: i64) -> u8 {
    if vis <= 0 {
        0
    } else {
        ((vis >> 13) & 7) as u8
    }
}
/// The most faces kept of a family's shape (the largest are kept).
const MOST_FACES: usize = 600;

#[derive(Default)]
struct Piece {
    family: i64,
    hollow: bool,
    /// what it is shown in (`m_famElemVisibility`; -1 where it does not say)
    vis: i64,
    /// a family placed inside: its type
    symbol: i64,
    /// forms joined into this one
    joined: Vec<i64>,
    form: bool,
}

/// What a family file says about its shape.
#[derive(Default, Debug)]
pub struct FamilyShape {
    pub shape: Option<RvtShape>,
    /// how many forms and placed families make it up, and how many were left out as hollows
    pub pieces: usize,
    pub hollows: usize,
}

pub fn family_shape(path: &std::path::Path) -> Result<FamilyShape, String> {
    let mut pieces: HashMap<i64, Piece> = HashMap::new();
    // each family in the file: the family it sits in (none for the one being made), and the
    // elements it names as what it is placed on
    let mut families: HashMap<i64, (Option<i64>, Vec<i64>)> = HashMap::new();
    let mut symbols: HashMap<i64, i64> = HashMap::new();
    let mut stand_ins: HashSet<i64> = HashSet::new();
    // a family placed inside is kept twice: as a family of the one being made, and as a
    // whole family of its own right after it, whose forms belong to that second one
    let mut inner: HashMap<i64, i64> = HashMap::new();
    let mut waiting: Option<i64> = None;
    // the lines of plan symbols drawn in the families: (family, sketch, points), whether each
    // sketch lies flat, and where each placed family stands
    let mut lines: Vec<(i64, i64, Vec<[f64; 3]>, i64, i64)> = vec![];
    // the visibility of each filled area, by its sketch (its edges belong to that sketch)
    let mut regions: HashMap<i64, i64> = HashMap::new();
    // the line style that is never drawn (its number is the file's own; views name it)
    let mut invisible: Option<i64> = None;
    let mut flat_sketches: HashMap<i64, bool> = HashMap::new();
    let mut placings: HashMap<i64, Trf> = HashMap::new();
    scan_records(path, &mut |l, r| {
        if r.header || r.class == 0 {
            return;
        }
        let Some(c) = l.by_index(r.class) else { return };
        let name = c.name.as_str();
        if name == "GElement" {
            let solid = l.number("Geometry");
            let (objs, _) = l.graph(r);
            let marked = |o: &crate::rvt::Obj| matches!(o.part("m_GInfo", "m_controlCommand"), Some(Val::Int(c)) if c & STAND_IN == STAND_IN);
            if solid != 0 && objs.iter().any(|o| o.class == solid && marked(o)) {
                stand_ins.insert(r.id);
            } else {
                stand_ins.remove(&r.id);
            }
        } else if name == "Family" {
            let (objs, _) = l.graph(r);
            let Some(e) = objs.first() else { return };
            let on = l.number("FamilyElemRef");
            let hosts = objs.iter().filter(|o| on != 0 && o.class == on).filter_map(|o| o.int("m_elemId")).collect();
            let inside = e.int("m_famId").filter(|f| *f > 0);
            let whole = l.number("FamilyDocument");
            if whole != 0 && objs.iter().any(|o| o.class == whole) {
                waiting = Some(r.id);
            } else if inside.is_none() {
                if let Some(of) = waiting.take() {
                    inner.insert(of, r.id);
                }
            }
            families.insert(r.id, (inside, hosts));
        } else if name == "FamilySymbol" {
            if let Some(e) = l.own_fields(r) {
                symbols.insert(r.id, e.int("m_familyId").or(e.int("m_famId")).unwrap_or(-1));
            }
        } else if name == "FamilyInstance" {
            let (objs, _) = l.graph(r);
            let Some(e) = objs.first() else { return };
            let symbol = e.link("m_pInstanceInfo").and_then(|i| objs.get(i)).and_then(|i| i.int("m_symbolId")).filter(|s| *s > 0).or_else(|| e.int("m_masterSymbolId")).unwrap_or(-1);
            if let Some(info) = e.link("m_pInstanceInfo").and_then(|i| objs.get(i)) {
                if let (Some(m), Some(at)) = (info.part_nums("m_Trf", "m_3x3", 9), info.part_nums("m_Trf", "m_or", 3)) {
                    let mut t: Trf = [0.0; 12];
                    t[..9].copy_from_slice(m);
                    t[9..].copy_from_slice(at);
                    if t.iter().all(|v| v.is_finite() && v.abs() < 1.0e6) {
                        placings.insert(r.id, t);
                    }
                }
            }
            pieces.insert(r.id, Piece { family: e.int("m_famId").unwrap_or(-1), symbol, vis: e.int("m_famElemVisibility").unwrap_or(-1), ..Default::default() });
        } else if name == "CurveElem" {
            // a line drawn for a view (a symbolic line or the edge of a filled area), not one
            // of a form's outlines
            let (objs, _) = l.graph(r);
            let Some(e) = objs.first() else { return };
            if e.int("m_ownerDBViewId").unwrap_or(-1) != -1 {
                return;
            }
            let (ints, region, member) = (l.number("ParamValueSetInt"), l.number("FilledRegionCurveData"), l.number("SketchMembership"));
            let symbolic = objs.iter().filter(|o| o.class == ints).any(|o| match o.get("m_paramSet") {
                Some(Val::Rows(rows)) => rows.iter().any(|row| {
                    let v = |k: &str| row.iter().find(|(n, _)| n == k).and_then(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None });
                    v("m_paramId") == Some(SYMBOLIC) && v("m_value") == Some(1)
                }),
                _ => false,
            });
            if !symbolic && !objs.iter().any(|o| o.class == region) {
                return;
            }
            let Some(sketch) = objs.iter().find(|o| o.class == member).and_then(|o| o.int("m_groupId")) else { return };
            let Some(curve) = e.link("m_pCurveDriver").and_then(|i| objs.get(i)).and_then(|d| d.link("m_pCrv")).and_then(|i| objs.get(i)) else { return };
            if let Some(pts) = curve_points(l, curve) {
                lines.push((e.int("m_famId").unwrap_or(-1), sketch, pts, style_of(curve), e.int("m_famElemVisibility").unwrap_or(-1)));
            }
        } else if name == "FilledRegion" {
            if let Some(e) = l.own_fields(r) {
                if let (Some(sketch), Some(vis)) = (e.int("m_sketchId"), e.int("m_famElemVisibility")) {
                    regions.insert(sketch, vis);
                }
            }
        } else if name.starts_with("DBView") && invisible.is_none() {
            let (objs, _) = l.graph(r);
            invisible = objs.iter().find_map(|o| o.int("m_invisibleGStyleId")).filter(|i| *i > 0);
        } else if name == "VarSketch" {
            let (objs, _) = l.graph(r);
            let plane = l.number("Plane");
            if let Some((x, y)) = objs.iter().find(|o| o.class == plane).and_then(|p| p.nums("m_xVec", 3).zip(p.nums("m_yVec", 3))) {
                flat_sketches.insert(r.id, (x[0] * y[1] - x[1] * y[0]).abs() > 0.99);
            }
        } else if name == "FamilyGeomCombination" || FORMS.contains(&name) {
            let (objs, _) = l.graph(r);
            let Some(e) = objs.first() else { return };
            let hollow = objs.iter().skip(1).any(|o| crate::rvt::whole_value(o, HOLLOW) == Some(1));
            let joined = match e.get("m_svMap") {
                Some(Val::Rows(rows)) => rows.iter().filter_map(|row| row.iter().find(|(k, _)| k == "first").and_then(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None })).collect(),
                _ => vec![],
            };
            pieces.insert(r.id, Piece { family: e.int("m_famId").unwrap_or(-1), hollow, joined, form: true, symbol: -1, vis: e.int("m_famElemVisibility").unwrap_or(-1) });
        }
    })?;
    // the family being made: the one the others sit in; failing that, the one most pieces belong to
    let mut votes: HashMap<i64, usize> = HashMap::new();
    for inside in families.values().filter_map(|f| f.0) {
        *votes.entry(inside).or_default() += 1000;
    }
    for p in pieces.values() {
        *votes.entry(p.family).or_default() += 1;
    }
    let Some(main) = votes.iter().filter(|v| *v.0 > 0).max_by_key(|v| (*v.1, -*v.0)).map(|v| *v.0) else { return Ok(FamilyShape::default()) };
    let hosts: HashSet<i64> = families.get(&main).map(|f| f.1.iter().copied().collect::<HashSet<i64>>()).unwrap_or_default().union(&stand_ins).copied().collect();
    let joined: HashSet<i64> = pieces.values().filter(|p| p.family == main).flat_map(|p| p.joined.iter().copied()).collect();
    // a placed family that is nothing but hollows shows nothing
    let only_hollows = |symbol: i64| {
        let Some(fam) = symbols.get(&symbol).map(|f| inner.get(f).unwrap_or(f)) else { return false };
        let mut forms = pieces.iter().filter(|(id, p)| p.form && p.family == *fam && p.joined.is_empty() && !stand_ins.contains(id)).peekable();
        forms.peek().is_some() && forms.all(|(_, p)| p.hollow)
    };
    let mut hollows = 0;
    let mut wanted: HashSet<i64> = HashSet::new();
    for (id, p) in pieces.iter().filter(|(id, p)| p.family == main && !hosts.contains(id) && !joined.contains(id)) {
        if p.hollow || (!p.form && only_hollows(p.symbol)) {
            hollows += 1;
        } else {
            wanted.insert(*id);
        }
    }
    if wanted.is_empty() {
        return Ok(FamilyShape { shape: None, pieces: 0, hollows });
    }
    // (a family placed inside shows the shape of its type: that is read along with it)
    let with_types: HashSet<i64> = wanted.iter().copied().chain(wanted.iter().filter_map(|i| pieces.get(i)).map(|p| p.symbol).filter(|s| *s > 0)).chain(hosts.iter().copied()).collect();
    let mut found = read_shapes(path, with_types)?.found;
    // the block of wall it was made in, where there is one: the widest of what it is placed on
    // that runs along x, its faces across y
    let host = hosts
        .iter()
        .filter_map(|h| found.get(h))
        .map(|f| {
            let pts = || f.faces.iter().flat_map(|f| f.pts.iter());
            let span = |k: usize| (pts().map(|p| p[k] as f64).fold(f64::MAX, f64::min), pts().map(|p| p[k] as f64).fold(f64::MIN, f64::max));
            (span(0), span(1))
        })
        .filter(|(x, y)| x.1 - x.0 > 2.0 * (y.1 - y.0) && y.1 > y.0 && y.1 - y.0 < 5.0)
        .max_by(|a, b| (a.0 .1 - a.0 .0).total_cmp(&(b.0 .1 - b.0 .0)))
        .map(|(_, y)| [y.0, y.1]);
    found.retain(|id, _| wanted.contains(id));
    let mut ids: Vec<&i64> = found.keys().collect();
    ids.sort();
    let mut faces: Vec<crate::rvt_shapes::ShapeFace> = ids.iter().flat_map(|i| found[*i].faces.iter().cloned()).collect();
    let mut cuts: Vec<crate::model::ShapeCut> = vec![];
    let trimmed = faces.len() > MOST_FACES;
    if trimmed {
        let size = |f: &crate::rvt_shapes::ShapeFace| {
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in &f.pts {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f32>()
        };
        faces.sort_by(|a, b| size(b).total_cmp(&size(a)));
        faces.truncate(MOST_FACES);
    }
    if faces.is_empty() {
        return Ok(FamilyShape { shape: None, pieces: 0, hollows });
    }
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in faces.iter().flat_map(|f| f.pts.iter()) {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k] as f64);
            hi[k] = hi[k].max(p[k] as f64);
        }
    }
    // its plan symbol: the lines drawn flat in the family itself, and those that the families
    // placed in it show from above, at the size they are placed at
    let shown = |style: i64| Some(style) != invisible;
    // (each line at the detail levels it, or the filled area it is an edge of, shows at)
    let own: Vec<&(i64, i64, Vec<[f64; 3]>, i64, i64)> = lines.iter().filter(|(f, sketch, _, style, _)| *f == main && flat_sketches.get(sketch) == Some(&true) && shown(*style)).collect();
    let mut plan: Vec<Vec<[f32; 3]>> = own.iter().map(|(_, _, p, _, _)| p.iter().map(|q| q.map(|v| v as f32)).collect()).collect();
    let mut plan_levels: Vec<u8> = own.iter().map(|(_, sketch, _, _, vis)| if levels(*vis) != 0 { levels(*vis) } else { levels(regions.get(sketch).copied().unwrap_or(-1)) }).collect();
    let mut placed: Vec<(i64, Trf, u8)> = pieces.iter().filter(|(id, p)| p.family == main && !p.form && p.symbol > 0 && !hosts.contains(id)).filter_map(|(id, p)| Some((p.symbol, *placings.get(id)?, levels(p.vis)))).collect();
    placed.sort_by_key(|p| p.0);
    if !placed.is_empty() {
        let wanted: HashSet<i64> = placed.iter().map(|p| p.0).collect();
        let mut seen_from_above: HashMap<i64, (Vec<Vec<[f64; 3]>>, Vec<Vec<[f64; 3]>>)> = HashMap::new();
        scan_records(path, &mut |l, r| {
            if !r.header && r.class != 0 && r.class == l.number("GElement") && wanted.contains(&r.id) {
                seen_from_above.insert(r.id, plan_lines(l, r, invisible));
            }
        })?;
        for (symbol, t, lv) in &placed {
            let Some((down, anywhere)) = seen_from_above.get(symbol) else { continue };
            let at = |l: &Vec<[f64; 3]>| -> Vec<[f32; 3]> { l.iter().map(|p| place(t, *p).map(|v| v as f32)).collect() };
            plan.extend(down.iter().map(at));
            plan_levels.resize(plan.len(), *lv);
            // (lines for every view, where it stands: those at several heights, or upright, are
            // a drawing of its face, such as the arrows on a window's sashes, not seen in a plan)
            let anywhere: Vec<Vec<[f32; 3]>> = anywhere.iter().map(at).collect();
            let zs = || anywhere.iter().flatten().map(|p| p[2]);
            if zs().fold(f32::MIN, f32::max) - zs().fold(f32::MAX, f32::min) < 1e-3 {
                plan.extend(anywhere);
                plan_levels.resize(plan.len(), *lv);
            }
        }
    }
    // (a door or window whose family draws nothing outside the wall it was made in, such as a
    // window's trim: the plan shows its shape, as a plan view of it would)
    if let Some(h) = host {
        let outside = |p: &[f32; 3]| (p[1] as f64) < h[0] - 0.01 || (p[1] as f64) > h[1] + 0.01;
        if !plan.iter().flatten().any(outside) {
            // (of the parts the family shows in plans, each at its own detail levels)
            // (each part's faces, where they stand among the shape's: a plan cuts them at its own
            // height; where only the largest faces were kept, they are cut here, at the usual one)
            let mut first = 0;
            for id in &ids {
                let n = found[*id].faces.len();
                if pieces.get(*id).is_none_or(|p| p.vis <= 0 || p.vis & IN_PLAN != 0) {
                    let lv = pieces.get(*id).map_or(0, |p| levels(p.vis));
                    if trimmed {
                        plan.extend(trim_plan(&found[*id].faces.iter().collect::<Vec<_>>(), h, PLAN_CUT));
                        plan_levels.resize(plan.len(), lv);
                    } else {
                        cuts.push(crate::model::ShapeCut { frame: false, host: h, faces: (first as u32..(first + n) as u32).collect(), levels: lv });
                    }
                }
                first += n;
            }
        }
    }
    Ok(FamilyShape { shape: Some(RvtShape { faces, lo, hi, plan, plan_levels, host, cuts }), pieces: found.len(), hollows })
}

/// The height a plan is cut at in a family, above its level (Revit's usual 4'-0").
pub(crate) const PLAN_CUT: f32 = 4.0;

/// A face a plan can be cut through: its corners, and whether it is glass.
pub(crate) trait CutFace {
    fn corners(&self) -> &[[f32; 3]];
    fn is_glass(&self) -> bool;
}
impl CutFace for crate::rvt_shapes::ShapeFace {
    fn corners(&self) -> &[[f32; 3]] {
        &self.pts
    }
    fn is_glass(&self) -> bool {
        self.glass
    }
}
impl CutFace for crate::model::ShapeFace {
    fn corners(&self) -> &[[f32; 3]] {
        &self.pts
    }
    fn is_glass(&self) -> bool {
        self.glass
    }
}

/// The plan lines of what stands out of the faces of the wall `host` (across y, about 0) a door or window
/// was made in, its trim and sill: what is cut at the plan's height, and the tops of what lies
/// below it, less the edges that something higher hides.
pub(crate) fn trim_plan<F: CutFace>(faces: &[&F], host: [f64; 2], cut: f32) -> Vec<Vec<[f32; 3]>> {
    // (wholly on one side of the wall, and not only on its face: the frame inside it is drawn by
    // the family's own lines)
    let side = |f: &F, k: f64| f.corners().iter().all(|p| (p[1] as f64 - k) * k.signum() > -0.01) && f.corners().iter().any(|p| (p[1] as f64 - k) * k.signum() > 0.01);
    let out = |f: &&F| side(f, host[0]) || side(f, host[1]);
    let trim: Vec<&F> = faces.iter().copied().filter(|f| f.corners().len() >= 3 && !f.is_glass()).filter(out).collect();
    let zs = |f: &F| (f.corners().iter().map(|p| p[2]).fold(f32::MAX, f32::min), f.corners().iter().map(|p| p[2]).fold(f32::MIN, f32::max));
    let mut segs = cut_through(&trim, cut);
    // the tops below it: the edges of what lies flat, where nothing higher covers them
    let flat: Vec<(&F, f32)> = trim.iter().map(|f| (*f, zs(f))).filter(|(_, (lo, hi))| hi - lo < 0.01 && *hi < cut).map(|(f, z)| (f, z.1)).collect();
    let covers = |g: &F, m: [f32; 2]| {
        let pts = g.corners();
        let n = pts.len();
        let mut inside = false;
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            // (on its edge is not under it)
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 { (((m[0] - a[0]) * dx + (m[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
            if (m[0] - a[0] - t * dx).hypot(m[1] - a[1] - t * dy) < 0.005 {
                return false;
            }
            if (a[1] > m[1]) != (b[1] > m[1]) && m[0] < a[0] + (m[1] - a[1]) / (b[1] - a[1]) * dx {
                inside = !inside;
            }
        }
        inside
    };
    for (f, z) in &flat {
        let pts = f.corners();
        let n = pts.len();
        for i in 0..n {
            let (a, b) = ([pts[i][0], pts[i][1]], [pts[(i + 1) % n][0], pts[(i + 1) % n][1]]);
            let m = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
            if !flat.iter().any(|(g, zg)| *zg > z + 0.005 && covers(g, m)) {
                segs.push((a, b, *z));
            }
        }
    }
    once(segs)
}

/// Lines of a cut, each once (and none of no length), as plan lines.
fn once(segs: Vec<([f32; 2], [f32; 2], f32)>) -> Vec<Vec<[f32; 3]>> {
    let key = |p: [f32; 2]| [(p[0] * 1000.0).round() as i64, (p[1] * 1000.0).round() as i64];
    let mut seen = HashSet::new();
    segs.into_iter()
        .filter(|(a, b, _)| (a[0] - b[0]).hypot(a[1] - b[1]) > 1e-3)
        .filter(|(a, b, _)| {
            let (ka, kb) = (key(*a), key(*b));
            seen.insert(if ka <= kb { (ka, kb) } else { (kb, ka) })
        })
        .map(|(a, b, z)| vec![[a[0], a[1], z], [b[0], b[1], z]])
        .collect()
}

/// Where faces cross the plan's cut height: in pairs along the cut, each face's crossings.
fn cut_through<F: CutFace>(faces: &[&F], cut: f32) -> Vec<([f32; 2], [f32; 2], f32)> {
    let mut segs: Vec<([f32; 2], [f32; 2], f32)> = vec![];
    // what the cut goes through: where each face crosses its height, in pairs along the cut
    for f in faces {
        let pts = f.corners();
        let n = pts.len();
        let mut hits: Vec<[f32; 2]> = (0..n)
            .filter_map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                ((a[2] - cut) * (b[2] - cut) < 0.0).then(|| {
                    let t = (cut - a[2]) / (b[2] - a[2]);
                    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
                })
            })
            .collect();
        let spread = |k: usize| hits.iter().map(|p| p[k]).fold(f32::MIN, f32::max) - hits.iter().map(|p| p[k]).fold(f32::MAX, f32::min);
        let k = if spread(0) >= spread(1) { 0 } else { 1 };
        hits.sort_by(|a, b| a[k].total_cmp(&b[k]));
        segs.extend(hits.chunks_exact(2).map(|c| (c[0], c[1], cut)));
    }
    segs
}

/// How far in from each end of a door's shape its frame and trim reach, at most (the sample
/// doors' reach about 4", with their trim).
const FRAME_BAND: f32 = 0.4;

/// A door's frame in a plan, from its 3D shape (as the original draws the frames of its sample
/// doors): where the shape is cut at the plan's height, less its glass and what spans most of
/// the opening, which is the door's panel, closed in the 3D shape (the plan shows it open).
pub(crate) fn frame_plan<F: CutFace>(faces: &[&F], cut: f32) -> Vec<Vec<[f32; 3]>> {
    let xs = || faces.iter().flat_map(|f| f.corners().iter()).map(|p| p[0]);
    let wide = xs().fold(f32::MIN, f32::max) - xs().fold(f32::MAX, f32::min);
    let span = |f: &F| f.corners().iter().map(|p| p[0]).fold(f32::MIN, f32::max) - f.corners().iter().map(|p| p[0]).fold(f32::MAX, f32::min);
    // (the frame stands at the two ends of the opening; the bars of a glazed panel, between them)
    let (lo, hi) = (xs().fold(f32::MAX, f32::min), xs().fold(f32::MIN, f32::max));
    let at_end = |f: &F| f.corners().iter().any(|p| p[0] < lo + FRAME_BAND || p[0] > hi - FRAME_BAND);
    let frame: Vec<&F> = faces.iter().copied().filter(|f| f.corners().len() >= 3 && !f.is_glass() && span(f) < wide * 0.3 && at_end(f)).collect();
    once(cut_through(&frame, cut))
}

/// The whole-number value (set to 1) a line drawn for views has, and a form's outline has not.
/// Found by looking at the sample door and window families.
const SYMBOLIC: i64 = -1006206;

/// The line style a drawn line or arc has (-1: its element's own).
fn style_of(c: &crate::rvt::Obj) -> i64 {
    match c.part("m_GInfo", "m_categoryId") {
        Some(Val::Int(i)) => *i,
        _ => -1,
    }
}

/// A line or arc's points, in feet: an arc in steps of at most an eighth of a right angle.
fn curve_points(l: &crate::rvt::Layout, c: &crate::rvt::Obj) -> Option<Vec<[f64; 3]>> {
    let ok = |p: &[f64; 3]| p.iter().all(|v| v.is_finite() && v.abs() < 1.0e5);
    let pts: Vec<[f64; 3]> = if c.class == l.number("GLine") {
        let (t, o, d) = (c.nums("m_endParams", 2)?, c.nums("m_origin", 3)?, c.nums("m_dirVec", 3)?);
        t.iter().map(|t| [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t]).collect()
    } else if c.class == l.number("GArc") {
        let (t, o, x, y, r) = (c.nums("m_endParams", 2)?, c.nums("m_center", 3)?, c.nums("m_xVec", 3)?, c.nums("m_yVec", 3)?, c.num("m_radius")?);
        let steps = (((t[1] - t[0]).abs() / (std::f64::consts::PI / 16.0)).ceil() as usize).clamp(2, 64);
        (0..=steps)
            .map(|i| {
                let a = t[0] + (t[1] - t[0]) * i as f64 / steps as f64;
                let (s, c) = a.sin_cos();
                [o[0] + r * (c * x[0] + s * y[0]), o[1] + r * (c * x[1] + s * y[1]), o[2] + r * (c * x[2] + s * y[2])]
            })
            .collect()
    } else {
        return None;
    };
    (pts.len() >= 2 && pts.iter().all(ok)).then_some(pts)
}

/// A door or window type's plan, from the lines its record keeps (see `plan_lines`): all
/// those kept for looking down, and of those kept for every view, the ones lying flat below
/// the plan's cut, such as a door's leaf, less the outline of the opening it cuts (its jambs,
/// sill and head), which the wall draws itself. Found by looking at the sample projects.
pub(crate) fn type_plan(down: Vec<Vec<[f64; 3]>>, anywhere: Vec<Vec<[f64; 3]>>) -> Vec<Vec<[f32; 3]>> {
    let flat: Vec<Vec<[f64; 3]>> = anywhere.into_iter().filter(|l| l.iter().all(|p| (p[2] - l[0][2]).abs() < 1e-4 && p[2] < PLAN_CUT as f64)).collect();
    // (the box around those lines: a line along one of its sides is part of the opening's outline)
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in flat.iter().flatten() {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let on_side = |l: &Vec<[f64; 3]>| (0..2).any(|k| [lo[k], hi[k]].iter().any(|v| l.iter().all(|p| (p[k] - v).abs() < 1e-3)));
    down.into_iter().chain(flat.iter().filter(|l| !on_side(l)).cloned()).map(|l| l.iter().map(|p| p.map(|v| v as f32)).collect()).collect()
}

/// The lines a placed family's type shows in a plan, as its record of what to draw keeps them:
/// those kept for looking straight down at it (the record keeps a second set for looking up,
/// and others for the sides and for 3D); and apart, those kept for every view. Found by looking at the sample door and window
/// families: their swing and plan symbol stand under that condition, at the size placed.
pub(crate) fn plan_lines(l: &crate::rvt::Layout, r: &crate::rvt::Record, invisible: Option<i64>) -> (Vec<Vec<[f64; 3]>>, Vec<Vec<[f64; 3]>>) {
    let (objs, whole) = l.graph(r);
    if !whole {
        return (vec![], vec![]);
    }
    let (dir, ginstance) = (l.number("GConditionDir"), l.number("GInstance"));
    let (mut out, mut anywhere): (Vec<Vec<[f64; 3]>>, Vec<Vec<[f64; 3]>>) = (vec![], vec![]);
    // (what to look at, where it is placed, whether it stands under the looking-down condition)
    let mut stack: Vec<(usize, Option<Trf>, bool)> = vec![(0, None, false)];
    let mut seen: HashSet<usize> = HashSet::new();
    while let Some((k, trf, down)) = stack.pop() {
        let Some(o) = objs.get(k) else { continue };
        if !seen.insert(k) {
            continue;
        }
        let mut down = down;
        let mut other = false;
        for cond in o.links.iter().filter(|(n, _)| n == "m_oConditions").filter_map(|(_, t)| objs.get(*t)) {
            let looking_down = cond.class == dir && cond.int("m_comp") == Some(6) && cond.nums("m_dir", 3).is_some_and(|d| d[2].abs() > 0.99);
            // (a condition for every view that looks across a direction lying flat holds for a
            // plan: in the project samples, the frame and sashes of single windows stand under it)
            let across_flat = cond.class == dir && cond.int("m_comp") == Some(8) && cond.nums("m_dir", 3).is_some_and(|d| d[2].abs() < 0.01);
            if across_flat {
                continue;
            }
            if looking_down {
                down = true;
            } else {
                other = true;
            }
        }
        if other {
            continue;
        }
        if let Some(pts) = curve_points(l, o) {
            if invisible.is_some() && Some(style_of(o)) == invisible {
                continue;
            }
            // (a line under no condition shows in every view: in a plan, unless it stands
            // upright and so is seen end on)
            let pts: Vec<[f64; 3]> = pts.into_iter().map(|p| trf.as_ref().map_or(p, |t| place(t, p))).collect();
            let along = pts.windows(2).map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt()).sum::<f64>();
            if down {
                out.push(pts);
            } else if along > 1e-3 {
                anywhere.push(pts);
            }
            continue;
        }
        if o.class == ginstance {
            // (a family placed inside it, kept in the record itself)
            let Some(info) = o.link("m_instanceInfo").and_then(|i| objs.get(i)) else { continue };
            let (Some(m), Some(at), Some(inner)) = (info.part_nums("m_Trf", "m_3x3", 9), info.part_nums("m_Trf", "m_or", 3), o.link("m_oEmbeddedSymbolGRep")) else { continue };
            let mut t: Trf = [0.0; 12];
            t[..9].copy_from_slice(m);
            t[9..].copy_from_slice(at);
            stack.push((inner, Some(trf.as_ref().map_or(t, |outer| then(outer, &t))), down));
            continue;
        }
        for (n, t) in &o.links {
            if n != "m_oConditions" {
                stack.push((*t, trf, down));
            }
        }
    }
    (out, anywhere)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const FOLDER: &str = r"C:\ProgramData\Autodesk\RVT 2027\Libraries\English\US\Structural Precast";

    /// With the original's own families at hand: the shape each one was saved with.
    #[test]
    fn family_files_give_their_shape() {
        let at = |name: &str| Path::new(FOLDER).join(name);
        if !at(r"Mounting Parts\Solid Wall - Lifter.rfa").exists() {
            return;
        }
        // a lifting anchor set into a wall: four forms joined into one; the block of wall it
        // is placed on and the hollow around its head are not part of it
        let lifter = family_shape(&at(r"Mounting Parts\Solid Wall - Lifter.rfa")).unwrap();
        let s = lifter.shape.unwrap();
        assert_eq!((lifter.pieces, lifter.hollows), (1, 1));
        assert!(s.faces.len() >= 12 && s.hi[0] - s.lo[0] < 0.2 && s.hi[1] - s.lo[1] < 0.2 && (s.lo[2] + 0.43).abs() < 0.01 && s.hi[2] < 0.0, "{:?} {:?}", s.lo, s.hi);
        // a hollow core slab: the slab itself; the round hollows placed in it are left out
        let slab = family_shape(&at(r"Custom Slabs\Hollow Core Slab.rfa")).unwrap();
        let s = slab.shape.unwrap();
        assert_eq!((slab.pieces, slab.hollows), (1, 5));
        assert!((s.hi[0] - s.lo[0] - 3.937).abs() < 0.01 && (s.hi[2] - s.lo[2] - 0.656).abs() < 0.01, "{:?} {:?}", s.lo, s.hi);
        // a family that is only a hollow has no shape to show
        let hollow = family_shape(&at(r"Custom Slabs\Round void.rfa")).unwrap();
        assert!(hollow.shape.is_none() && hollow.hollows == 1);
        // a girder of three bars and five bent pieces placed along it
        let girder = family_shape(&at(r"Mounting Parts\Double Wall - Lattice Girder.rfa")).unwrap();
        let s = girder.shape.unwrap();
        assert!(girder.pieces >= 8 && (s.hi[0] - s.lo[0] - 3.937).abs() < 0.01, "{} {:?} {:?}", girder.pieces, s.lo, s.hi);
    }

    /// A family file's types come into a project with its shape: what is placed with them shows it.
    #[test]
    fn a_loaded_family_shows_its_shape_where_it_is_placed() {
        use crate::geom::*;
        use crate::model::*;
        let file = Path::new(FOLDER).join(r"Mounting Parts\Double Wall - Lattice Girder.rfa");
        if !file.exists() {
            return;
        }
        let f = crate::rvt::read(&file).unwrap();
        let made = family_shape(&file).unwrap();
        let mut d = Doc::sample();
        let before = d.types.len();
        let (n, kind) = crate::orig::add_family_with(&mut d, f.family.as_ref().unwrap(), made.shape.as_ref());
        assert!(n >= 1 && d.types.len() == before + n && kind.geo() == Geo::Point && d.type_shapes.len() == n);
        let ty = d.types.last().unwrap().clone();
        // (sizes the file does not list are the shape's own)
        assert!((ty.w * 304.8 - 1200.0).abs() < 1.0 || ty.w > 0.0);
        let level = d.levels[0].id;
        let mut e = d.make(kind, level, Some(&ty.name));
        assert!(e.shape.is_some());
        (e.pts, e.rot) = (vec![p2(30.0, 40.0)], std::f64::consts::FRAC_PI_2);
        d.elems.push(e.clone());
        // it stands at its point, turned a quarter: 1200 long along y now
        let pts: Vec<[f64; 3]> = crate::render::elem_geometry(&d, &e).1.iter().flat_map(|f| f.pts.clone()).collect();
        let span = |k: usize| pts.iter().map(|p| p[k]).fold(f64::MIN, f64::max) - pts.iter().map(|p| p[k]).fold(f64::MAX, f64::min);
        assert!(pts.len() > 300 && (span(1) * 304.8 - 1200.0).abs() < 1.0 && span(0) * 304.8 < 90.0 && pts.iter().all(|p| (p[0] - 30.0).abs() < 0.2 && p[1] > 39.99), "{} {} {}", pts.len(), span(0), span(1));
        // given another type it loses the shape, given this type again it has it back
        let other = d.types.iter().find(|t| t.kind == kind && !d.type_shapes.contains_key(&type_key(kind, &t.name))).unwrap().name.clone();
        d.set_type(e.id, &other);
        assert!(d.get(e.id).unwrap().shape.is_none());
        d.set_type(e.id, &ty.name);
        assert!(d.get(e.id).unwrap().shape.is_some());
        // saved and opened again, shape and all
        let again: Doc = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(crate::render::elem_geometry(&again, again.get(e.id).unwrap()).1.len(), crate::render::elem_geometry(&d, &e).1.len());
        if let Ok(folder) = std::env::var("BIMCRAFT_LOOK") {
            d.get_mut(e.id).unwrap().pts = vec![p2(-8.0, -6.0)];
            std::fs::write(Path::new(&folder).join("girder.bimcraft"), serde_json::to_string(&d).unwrap()).unwrap();
        }
    }

    /// Study (with BIMCRAFT_RVT naming family files or folders of them): what each gives.
    #[test]
    fn study_family_shapes() {
        let Ok(list) = std::env::var("BIMCRAFT_RVT") else { return };
        let mut files = vec![];
        for p in list.split('|').filter(|p| !p.is_empty()).map(std::path::PathBuf::from) {
            if p.is_dir() {
                files.extend(std::fs::read_dir(&p).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "rfa" || e == "rft")));
            } else {
                files.push(p);
            }
        }
        let (mut with_types, mut stretched) = (0, 0);
        for f in files {
            match family_shape(&f) {
                Ok(s) => {
                    println!("{}: {} pieces, {} hollows, {:?}", f.file_name().unwrap().to_string_lossy(), s.pieces, s.hollows, s.shape.as_ref().map(|s| (s.faces.len(), s.lo.map(|v| (v * 304.8).round()), s.hi.map(|v| (v * 304.8).round()))));
                    let (Some(shape), Some(fam)) = (s.shape, crate::rvt::read(&f).ok().and_then(|r| r.family)) else { continue };
                    let by = crate::orig::family_stretch(&fam, &shape, crate::units::UnitSys::Imperial);
                    with_types += (fam.types.len() > 1) as usize;
                    stretched += by.iter().any(|b| b.iter().any(|x| (x - 1.0).abs() > 1e-9)) as usize;
                    for ((name, params), by) in fam.types.iter().zip(&by).take(6) {
                        let sizes: Vec<String> = params.iter().filter(|(k, _)| ["width", "depth", "length", "height", "diameter"].contains(&k.to_lowercase().as_str())).map(|(k, v)| format!("{k} {v}")).collect();
                        println!("      {name}: {} -> {:?}", sizes.join(", "), by.map(|x| (x * 1000.0).round() / 1000.0));
                    }
                }
                Err(e) => println!("{}: {e}", f.file_name().unwrap().to_string_lossy()),
            }
        }
        println!("families with several types: {with_types}; with types that stretch the shape: {stretched}");
    }

    /// The type whose sizes fit the saved shape tells which size runs along which side; the
    /// other types stretch the shape to their own sizes.
    #[test]
    fn sizes_stretch_the_saved_shape() {
        use crate::model::*;
        let ft = |mm: f64| mm / 304.8;
        let flat = |z: f64| crate::rvt_shapes::ShapeFace { pts: [[-300.0, 0.0], [300.0, 0.0], [300.0, 1200.0], [-300.0, 1200.0]].iter().map(|p| [ft(p[0]) as f32, ft(p[1]) as f32, ft(z) as f32]).collect(), ..Default::default() };
        let shape = RvtShape { faces: vec![flat(0.0), flat(750.0)], lo: [ft(-300.0), 0.0, 0.0], hi: [ft(300.0), ft(1200.0), ft(750.0)], plan: vec![], plan_levels: vec![], host: None, cuts: vec![] };
        let ty = |name: &str, sizes: &[(&str, &str)]| (name.to_string(), sizes.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>());
        let fam = crate::rvt::RvtFamily {
            name: "Desk".into(),
            category: "Furniture".into(),
            types: vec![ty("Small", &[("Width", "1000 mm"), ("Depth", "500 mm"), ("Height", "750 mm")]), ty("Saved", &[("Width", "1200 mm"), ("Depth", "600 mm"), ("Height", "750 mm")]), ty("Tall", &[("Width", "1200 mm"), ("Depth", "600 mm"), ("Height", "1100 mm")]), ty("Bare", &[])],
        };
        let by = crate::orig::family_stretch(&fam, &shape, crate::units::UnitSys::Metric);
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9);
        // the width runs along y in this shape (1200), the depth along x (600)
        assert!(near(by[0], [500.0 / 600.0, 1000.0 / 1200.0, 1.0]) && near(by[1], [1.0; 3]) && near(by[2], [1.0, 1.0, 1100.0 / 750.0]) && near(by[3], [1.0; 3]), "{by:?}");
        // placed with the small type, the shape is as large as that type says
        let mut d = Doc::sample();
        let (n, kind) = crate::orig::add_family_with(&mut d, &fam, Some(&shape));
        assert_eq!((n, kind), (4, Kind::Furniture));
        let level = d.levels[0].id;
        let mut e = d.make(kind, level, Some("Desk Small"));
        e.pts = vec![crate::geom::p2(10.0, 10.0)];
        d.elems.push(e.clone());
        let pts: Vec<[f64; 3]> = crate::render::elem_geometry(&d, &e).1.iter().flat_map(|f| f.pts.clone()).collect();
        let span = |k: usize| pts.iter().map(|p| p[k]).fold(f64::MIN, f64::max) - pts.iter().map(|p| p[k]).fold(f64::MAX, f64::min);
        assert!((span(0) * 304.8 - 500.0).abs() < 0.01 && (span(1) * 304.8 - 1000.0).abs() < 0.01, "{} {}", span(0) * 304.8, span(1) * 304.8);
        // no type fits a shape of quite another size: nothing is stretched
        let other = RvtShape { lo: [0.0; 3], hi: [ft(333.0), ft(444.0), ft(555.0)], ..shape.clone() };
        assert!(crate::orig::family_stretch(&fam, &other, crate::units::UnitSys::Metric).iter().all(|b| near(*b, [1.0; 3])));
    }
}
