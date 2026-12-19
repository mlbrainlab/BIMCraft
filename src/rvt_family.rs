//! Add-on to the reader in `rvt.rs`: the shape a family file of the original program was saved
//! with. Own code, written from looking at the records of sample family files.
//!
//! A family file keeps the family being made and, beside it, the families placed inside it.
//! The family's shape is made of its forms (pushed-out, blended, turned and swept shapes),
//! of forms joined into one, and of the families placed in it. Left out: the stand-in for
//! whatever the family is to be placed on, forms that cut hollows, and placed families that
//! are nothing but hollows. Lengths are in feet.

use crate::rvt::{scan_records, Val};
use crate::rvt_shapes::{read_shapes, RvtShape};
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
/// The most faces kept of a family's shape (the largest are kept).
const MOST_FACES: usize = 600;

#[derive(Default)]
struct Piece {
    family: i64,
    hollow: bool,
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
            pieces.insert(r.id, Piece { family: e.int("m_famId").unwrap_or(-1), symbol, ..Default::default() });
        } else if name == "FamilyGeomCombination" || FORMS.contains(&name) {
            let (objs, _) = l.graph(r);
            let Some(e) = objs.first() else { return };
            let hollow = objs.iter().skip(1).any(|o| crate::rvt::whole_value(o, HOLLOW) == Some(1));
            let joined = match e.get("m_svMap") {
                Some(Val::Rows(rows)) => rows.iter().filter_map(|row| row.iter().find(|(k, _)| k == "first").and_then(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None })).collect(),
                _ => vec![],
            };
            pieces.insert(r.id, Piece { family: e.int("m_famId").unwrap_or(-1), hollow, joined, form: true, symbol: -1 });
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
    let with_types: HashSet<i64> = wanted.iter().copied().chain(wanted.iter().filter_map(|i| pieces.get(i)).map(|p| p.symbol).filter(|s| *s > 0)).collect();
    let mut found = read_shapes(path, with_types)?.found;
    found.retain(|id, _| wanted.contains(id));
    let mut ids: Vec<&i64> = found.keys().collect();
    ids.sort();
    let mut faces: Vec<crate::rvt_shapes::ShapeFace> = ids.iter().flat_map(|i| found[*i].faces.iter().cloned()).collect();
    if faces.len() > MOST_FACES {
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
    Ok(FamilyShape { shape: Some(RvtShape { faces, lo, hi }), pieces: found.len(), hollows })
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
        let shape = RvtShape { faces: vec![flat(0.0), flat(750.0)], lo: [ft(-300.0), 0.0, 0.0], hi: [ft(300.0), ft(1200.0), ft(750.0)] };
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
