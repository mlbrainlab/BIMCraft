//! Files linked to the project or brought into it: building models, IFC, drawings, shapes, PDF
//! line work, pictures, ground, point clouds and gbXML; and what can be taken over from
//! another project.

use crate::app::*;
use crate::geom::*;
use crate::kit::*;
use crate::model::*;
use crate::panels::Report;
use crate::read;
use crate::units::*;
use eframe::egui;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A window that asks how a file comes in.
pub struct Ask {
    pub id: &'static str,
    pub title: &'static str,
    pub what: &'static str,
    /// stays tied to its file (it can be loaded again)
    pub link: bool,
    pub exts: &'static [&'static str],
    /// the file does not say its unit
    pub unit: bool,
    pub note: &'static str,
}
pub const ASKS: &[Ask] = &[
    Ask { id: "link_model", title: "Link Building Model", what: "Building Model", link: true, exts: &["bimcraft", "atrium", "rvt", "rte"], unit: false, note: "Shows another project in this one. It cannot be changed here and is not counted in schedules." },
    Ask { id: "link_ifc", title: "Link IFC", what: "IFC", link: true, exts: &["ifc"], unit: false, note: "Walls, slabs, doors and everything else with a shape, where the file puts it." },
    Ask { id: "link_cad", title: "Link CAD", what: "CAD", link: true, exts: &["dwg", "dxf", "dgn"], unit: true, note: "The drawing's lines, arcs and words in the current view. 3D faces and flat-sided solids become shapes." },
    Ask { id: "import_cad", title: "Import Drawing or 3D Shape", what: "CAD", link: false, exts: &["dwg", "dxf", "dgn", "skp", "sat", "fbx", "dae", "glb", "gltf", "obj", "stl"], unit: true, note: "Lines come into the current view; 3D shapes into the model. Of solids in DWG and SAT files the flat and simply rounded faces come in. DGN files of version 7 and 8 are read. SketchUp files must be saved by SketchUp 2021 or later." },
    Ask { id: "link_dwf", title: "Link DWF", what: "DWF", link: true, exts: &["dwfx", "dwf", "xps", "oxps"], unit: false, note: "The lines and words of one page in the current view, as large as the page at this view's scale. Both kinds of DWF are read; 3D pages are not." },
    Ask { id: "link_topo", title: "Link Topography", what: "Topography", link: true, exts: &["csv", "txt", "xyz", "dxf", "dwg", "dgn"], unit: true, note: "Points with heights: one on each line (x, y, height), or the points and lines of a DWG or DXF." },
    Ask { id: "ground_import", title: "Ground from Import", what: "Topography", link: false, exts: &["csv", "txt", "xyz", "dxf", "dwg", "dgn"], unit: true, note: "Makes ground from points with heights: one on each line (x, y, height), or the points and lines of a DWG or DXF." },
    Ask { id: "link_pdf", title: "Link PDF", what: "PDF", link: true, exts: &["pdf"], unit: false, note: "The lines of one page in the current view, as large as the page at this view's scale. Scanned pages hold no lines." },
    Ask { id: "import_pdf", title: "Import PDF", what: "PDF", link: false, exts: &["pdf"], unit: false, note: "The lines of one page in the current view, as large as the page at this view's scale. Scanned pages hold no lines." },
    Ask { id: "link_image", title: "Link Image", what: "Image", link: true, exts: &["png", "jpg", "jpeg", "bmp", "tif", "tiff"], unit: false, note: "A picture in the current view. Load it again when the file changes." },
    Ask { id: "coord_model", title: "Coordination Model", what: "Coordination Model", link: true, exts: &["ifc", "dwg", "dxf", "dgn", "skp", "sat", "fbx", "dae", "glb", "gltf", "obj", "stl"], unit: true, note: "A model of someone else's to check against, drawn in one pale colour." },
    Ask { id: "point_cloud", title: "Point Cloud", what: "Point Cloud", link: true, exts: &["xyz", "pts", "ply", "txt", "csv"], unit: true, note: "Scanned points with or without colours. Very large clouds are thinned out evenly." },
    Ask { id: "import_gbxml", title: "Import gbXML", what: "gbXML", link: false, exts: &["xml", "gbxml"], unit: false, note: "The spaces of an energy model: name, outline and height." },
    Ask { id: "load_component", title: "Load Component File", what: "Component", link: false, exts: &["rfa", "rft", "obj", "stl", "bimcraft"], unit: true, note: "A family file adds its types; a 3D shape becomes a component in the middle of the view; a project adds the types it has and this one lacks." },
    Ask { id: "load_group", title: "Load as Group", what: "Group", link: false, exts: &["bimcraft", "atrium"], unit: false, note: "Everything another project has built, as one group on the current level." },
];
/// The most points kept of a cloud and of ground (more would make drawing slow).
pub const CLOUD_MOST: usize = 60_000;
pub const GROUND_MOST: usize = 2_000;
const LINES_MOST: usize = 25_000;
const UNITS: &[(&str, f64)] = &[("Millimetres", 1.0 / 304.8), ("Centimetres", 1.0 / 30.48), ("Metres", 1.0 / 0.3048), ("Inches", 1.0 / 12.0), ("Feet", 1.0)];

#[derive(Default)]
pub struct LinksState {
    pub unit: usize,
    pub page: usize,
    pub centre: bool,
    /// another project that was opened to take things from
    pub other: Option<Box<Doc>>,
    pub other_name: String,
    pub picks: BTreeSet<String>,
}

/// Reads a whole other project, of this program or the original one.
pub fn read_project(path: &Path) -> Result<Doc, String> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "rvt" || ext == "rte" {
        let (f, extras) = crate::orig::read_all(path)?;
        if f.kind.starts_with("family") {
            return Err("That is a family, not a project.".into());
        }
        return Ok(crate::orig::to_doc_with(&f, "Linked", &extras).0);
    }
    let found = |d: Doc| {
        let mut d = d;
        beside(&mut d, path);
        d
    };
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let d: Doc = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if d.levels.is_empty() { Err("That project has no levels.".into()) } else { Ok(found(d)) }
}
/// A place on another computer (a Windows network path): looked at only when the person asks,
/// since Windows reaches out to that computer with the person's sign-in.
pub fn far(p: &str) -> bool {
    let p = p.trim_start();
    p.starts_with("\\\\") || p.starts_with("//") || p.starts_with("\\/") || p.starts_with("/\\")
}
/// Links that name only a file are looked for beside the project.
pub fn beside(d: &mut Doc, project: &Path) {
    for l in d.kit.links.iter_mut().filter(|l| !l.path.is_empty() && Path::new(&l.path).is_relative()) {
        l.path = project.with_file_name(&l.path).display().to_string();
    }
}

impl Doc {
    /// The level a height belongs to: the highest one not above it, else the lowest.
    pub fn level_under(&self, z: f64) -> Id {
        self.levels.iter().filter(|l| l.elev <= z + 0.1).max_by(|a, b| a.elev.total_cmp(&b.elev)).or_else(|| self.levels.iter().min_by(|a, b| a.elev.total_cmp(&b.elev))).map(|l| l.id).unwrap_or(0)
    }
    /// Takes over the elements of another project: types, layers, shapes and pictures come
    /// along, and levels are matched by height. Gives the new ids.
    pub fn merge_elements(&mut self, o: &Doc, take: &dyn Fn(&Element) -> bool) -> Vec<Id> {
        let list: Vec<&Element> = o.elems.iter().filter(|e| take(e)).collect();
        let ids: HashMap<Id, Id> = list.iter().map(|e| (e.id, self.new_id())).collect();
        let mut groups: HashMap<Id, Id> = HashMap::new();
        let mut defs: HashMap<u64, u64> = HashMap::new();
        let mut pics: HashMap<Id, Id> = HashMap::new();
        let mut out = vec![];
        for e in list {
            let mut n = e.clone();
            n.id = ids[&e.id];
            if e.group != 0 {
                n.group = *groups.entry(e.group).or_insert_with(|| self.new_id());
            }
            if e.kind == Kind::Image {
                if let Some(p) = e.host.and_then(|h| o.pictures.iter().find(|p| p.id == h)) {
                    n.host = Some(*pics.entry(p.id).or_insert_with(|| {
                        let id = self.new_id();
                        self.pictures.push(Picture { id, ..p.clone() });
                        id
                    }));
                }
            } else if let Some(h) = e.host {
                let Some(h) = ids.get(&h) else { continue };
                n.host = Some(*h);
            }
            if !e.kind.is_anno() {
                let z = o.elev(e.level);
                n.level = self.level_under(z);
                n.off += z - self.elev(n.level);
                if let Some(t) = e.top {
                    let top = o.elev(t);
                    n.top = self.levels.iter().find(|l| (l.elev - top).abs() < 0.01).map(|l| l.id);
                    if n.top.is_none() {
                        let (a, b) = o.z_range(e);
                        n.h = b - a;
                        n.d = if matches!(e.kind, Kind::Wall | Kind::CurtainWall) { 0.0 } else { n.d };
                    }
                }
            }
            if let Some(s) = n.shape.as_ref().filter(|s| s.family) {
                if let Some(d) = o.kit.family_shapes.0.get(&s.def) {
                    Arc::make_mut(&mut self.kit.family_shapes.0).insert(s.def, d.clone());
                }
            } else if let Some(s) = &mut n.shape {
                let def = s.def;
                s.def = *defs.entry(def).or_insert_with(|| {
                    let mut k = self.new_id();
                    while self.shapes.0.contains_key(&k) {
                        k = self.new_id();
                    }
                    if let Some(d) = o.shapes.0.get(&def) {
                        Arc::make_mut(&mut self.shapes.0).insert(k, d.clone());
                    }
                    k
                });
            }
            if let Some(c) = e.host_pic() {
                if let Some(p) = o.pictures.iter().find(|p| p.id == c) {
                    let id = *pics.entry(p.id).or_insert_with(|| {
                        let id = self.new_id();
                        self.pictures.push(Picture { id, ..p.clone() });
                        id
                    });
                    n.set_prop("Picture", id);
                } else if let Some(p) = o.kit.clouds.iter().find(|p| p.id == c) {
                    let id = self.new_id();
                    self.kit.clouds.push(Arc::new(CloudPoints { id, ..p.as_ref().clone() }));
                    n.set_prop("Picture", id);
                }
            }
            for key in ["Cut by", "Joined", "Not Joined"] {
                if !n.prop(key).is_empty() {
                    let l: Vec<String> = n.ids_in(key).iter().filter_map(|i| ids.get(i)).map(|i| i.to_string()).collect();
                    n.set_prop(key, l.join(" "));
                }
            }
            if self.find_type(e.kind, &e.ty).is_none() {
                if let Some(t) = o.find_type(e.kind, &e.ty) {
                    self.types.push(t.clone());
                    self.layers.extend(o.layers.iter().filter(|l| l.0 == e.kind && l.1 == e.ty).cloned());
                }
            }
            out.push(n.id);
            self.elems.push(n);
        }
        for (k, c) in &o.paints {
            self.paints.entry(k.clone()).or_insert(*c);
        }
        self.take_patterns(o);
        out
    }
    /// Things with shapes of their own become generic elements where they stand.
    pub fn add_bodies(&mut self, bodies: Vec<read::Body>, pale: bool) -> Vec<Id> {
        let mut out = vec![];
        let mut key = self.shapes.0.keys().next_back().copied().unwrap_or(0);
        let mut defs = vec![];
        for b in bodies {
            let mut lo = [f32::MAX; 3];
            let mut hi = [f32::MIN; 3];
            for p in b.faces.iter().flat_map(|f| &f.pts) {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            if lo[0] > hi[0] {
                continue;
            }
            let o = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5, lo[2]];
            let m = |p: &[f32; 3]| [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
            let mut faces = b.faces;
            for f in &mut faces {
                f.pts.iter_mut().for_each(|p| *p = m(p));
                f.lines.iter_mut().flatten().for_each(|l| *l = [m(&l[0]), m(&l[1])]);
                if pale {
                    f.paint = Some([190, 205, 222]);
                }
            }
            key = self.new_id().max(key + 1);
            defs.push((key, ShapeDef { faces, ..Default::default() }));
            let level = self.level_under(lo[2] as f64);
            let id = self.new_id();
            let class = b.class.trim_start_matches("IFC").to_lowercase();
            let ty = if b.name.is_empty() { class.clone() } else { b.name };
            self.elems.push(Element {
                id,
                kind: Kind::Generic,
                ty,
                comments: class,
                level,
                off: lo[2] as f64 - self.elev(level),
                pts: vec![p2(o[0] as f64, o[1] as f64)],
                w: (hi[0] - lo[0]) as f64,
                d: (hi[1] - lo[1]) as f64,
                h: (hi[2] - lo[2]) as f64,
                shape: Some(ShapeUse { def: key, m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0], top: (hi[2] - lo[2]) as f64, family: false, wall: None, hole: None }),
                ..Default::default()
            });
            out.push(id);
        }
        Arc::make_mut(&mut self.shapes.0).extend(defs);
        out
    }
    fn add_lines(&mut self, v: &View, lines: &[(P2, P2)], words: &[(P2, f64, f64, String)]) -> Vec<Id> {
        let group = self.new_id();
        let mut out = vec![];
        for (a, b) in lines.iter().filter(|l| l.0.dist(l.1) > 1e-6).take(LINES_MOST) {
            let id = self.new_id();
            self.elems.push(Element { id, kind: Kind::DetailLine, level: v.level, view: Some(v.id), pts: vec![*a, *b], group, ..Default::default() });
            out.push(id);
        }
        for (p, h, turn, t) in words {
            let mut e = self.make(Kind::Text, v.level, None);
            (e.view, e.pts, e.rot, e.text, e.group) = (Some(v.id), vec![*p], *turn, t.clone(), group);
            // (note heights are kept as they print)
            e.h = h / v.scale.max(1.0);
            out.push(e.id);
            self.elems.push(e);
        }
        out
    }
    pub fn shift(&mut self, ids: &[Id], by: P2) {
        let set: BTreeSet<Id> = ids.iter().copied().collect();
        // (the measured points of a dimension stay on what stays)
        let moving: std::collections::HashSet<Id> = ids.iter().copied().collect();
        let stay: std::collections::HashMap<Id, usize> = self.elems.iter().filter(|e| e.links.is_some() && set.contains(&e.id)).map(|e| (e.id, self.free_from(e, &moving))).collect();
        for e in self.elems.iter_mut().filter(|e| set.contains(&e.id) && e.kind.geo() != Geo::Hosted) {
            e.pts.iter_mut().skip(stay.get(&e.id).copied().unwrap_or(0)).chain(e.outline.iter_mut()).chain(e.cuts.iter_mut().flat_map(|c| c.pts.iter_mut())).for_each(|p| *p = *p + by);
            for p in &mut e.p3 {
                p[0] += by.x;
                p[1] += by.y;
            }
        }
    }
    fn middle_of(&self, ids: &[Id]) -> P2 {
        let pts: Vec<P2> = ids.iter().filter_map(|i| self.get(*i)).filter(|e| e.kind.geo() != Geo::Hosted).flat_map(|e| e.pts.iter().copied()).collect();
        if pts.is_empty() {
            return p2(0.0, 0.0);
        }
        let (a, b) = bounds(&pts);
        a.lerp(b, 0.5)
    }
    /// Reads a file into the project the way a link says; gives the new elements and a word
    /// about what came in.
    pub fn bring_in(&mut self, l: &Link) -> Result<(Vec<Id>, String), String> {
        let path = PathBuf::from(&l.path);
        // (only a plain file: a project may name anything, such as a device that never ends)
        if !path.is_file() {
            return Err("It is not a file that can be read.".into());
        }
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let bytes = || std::fs::read(&path).map_err(|e| format!("Could not read it: {}", e));
        let text = || bytes().map(|b| String::from_utf8_lossy(&b).to_string());
        let v = self.view(l.view).cloned().unwrap_or_default();
        let flat = !matches!(v.kind, ViewKind::ThreeD | ViewKind::Schedule) && v.id != 0;
        let k = if l.unit > 0.0 { l.unit } else { 1.0 };
        let (ids, mut words) = match l.what.as_str() {
            "Building Model" | "Group" => {
                let o = read_project(&path)?;
                let ids = self.merge_elements(&o, &|e| !e.kind.is_anno() && !e.linked && !matches!(e.kind, Kind::Room | Kind::RoomSep | Kind::SectionMark | Kind::RefPlane | Kind::Space | Kind::SpaceSep | Kind::Area | Kind::AreaLine | Kind::ScopeBox | Kind::PlanRegion | Kind::Matchline | Kind::AnaMember | Kind::AnaPanel));
                if l.what == "Group" {
                    self.bring_families(&o, Some(&ids));
                }
                let n = ids.len();
                (ids, format!("{} elements", n))
            }
            "PDF" => {
                if !flat {
                    return Err("Open a plan, elevation, drafting view or sheet first.".into());
                }
                let (lines, pages) = read::pdf(bytes()?, l.page)?;
                if lines.is_empty() {
                    return Err(format!("Page {} holds no lines (it may be a scan). Bring it in as a picture instead.", l.page + 1));
                }
                let s = v.scale.max(1.0);
                let lines: Vec<(P2, P2)> = lines.iter().map(|(a, b)| (*a * s, *b * s)).collect();
                (self.add_lines(&v, &lines, &[]), format!("{} lines of page {} of {}", lines.len().min(LINES_MOST), l.page + 1, pages))
            }
            "DWF" => {
                if !flat {
                    return Err("Open a plan, elevation, drafting view or sheet first.".into());
                }
                let (lines, texts, pages) = crate::dwf::read(&bytes()?, l.page)?;
                if lines.is_empty() && texts.is_empty() {
                    return Err(format!("Page {} holds no lines.", l.page + 1));
                }
                let s = v.scale.max(1.0);
                let lines: Vec<(P2, P2)> = lines.iter().map(|(a, b)| (*a * s, *b * s)).collect();
                let texts: Vec<_> = texts.into_iter().map(|(p, h, r, t)| (p * s, h * s, r, t)).collect();
                let words = format!("{} lines and {} words of page {} of {}", lines.len().min(LINES_MOST), texts.len(), l.page + 1, pages);
                (self.add_lines(&v, &lines, &texts), words)
            }
            "Image" => {
                if !flat {
                    return Err("Open a plan, elevation, drafting view or sheet first.".into());
                }
                let img = image::load_from_memory(&bytes()?).map_err(|e| format!("Could not read that picture: {}", e))?;
                let img = if img.width().max(img.height()) > 3000 { img.thumbnail(3000, 3000) } else { img };
                let mut png = std::io::Cursor::new(vec![]);
                img.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
                let pic = self.new_id();
                self.pictures.push(Picture { id: pic, name: l.name.clone(), w: img.width(), h: img.height(), png: to_base64(png.get_ref()) });
                let w = mm(100.0) * v.scale.max(1.0);
                let h = w * img.height() as f64 / img.width().max(1) as f64;
                let id = self.new_id();
                self.elems.push(Element { id, kind: Kind::Image, level: v.level, view: Some(v.id), pts: vec![p2(0.0, 0.0)], host: Some(pic), w, h, ..Default::default() });
                (vec![id], "one picture".into())
            }
            "Topography" => {
                let mut pts = if ext == "dxf" || ext == "dwg" || ext == "dgn" {
                    let d = crate::cad::read_drawing(bytes()?, &ext, k)?.0;
                    d.points.into_iter().chain(d.lines.iter().flat_map(|l| [l.0, l.1])).chain(d.faces.into_iter().flatten()).collect()
                } else {
                    read::points(&text()?, k)
                };
                // one height for each place
                let mut seen = std::collections::HashSet::new();
                pts.retain(|p| seen.insert(((p[0] * 20.0).round() as i64, (p[1] * 20.0).round() as i64)));
                let found = pts.len();
                let pts = read::thin(&pts, GROUND_MOST);
                let outline = read::hull(&pts.iter().map(|p| p2(p[0], p[1])).collect::<Vec<_>>());
                if outline.len() < 3 {
                    return Err("No points with heights were found in it.".into());
                }
                let level = self.level_under(0.0);
                let base = self.elev(level);
                let mut e = self.make(Kind::Topo, level, None);
                e.pts = outline;
                e.p3 = pts.iter().map(|p| [p[0], p[1], p[2] - base]).collect();
                let id = e.id;
                self.elems.push(e);
                (vec![id], if found > pts.len() { format!("ground from {} of {} points", pts.len(), found) } else { format!("ground from {} points", found) })
            }
            "Point Cloud" => {
                let all = read::cloud(&bytes()?, k);
                if all.is_empty() {
                    return Err("No points were found in it.".into());
                }
                let pts = read::thin(&all, CLOUD_MOST);
                let pic = self.new_id();
                let n = pts.len() as f64;
                let mid = pts.iter().fold(p2(0.0, 0.0), |s, p| s + p2(p.0[0] as f64, p.0[1] as f64) * (1.0 / n));
                let low = pts.iter().map(|p| p.0[2]).fold(f32::MAX, f32::min);
                let words = if all.len() > pts.len() { format!("{} of {} points", pts.len(), all.len()) } else { format!("{} points", all.len()) };
                let pts = pts.into_iter().map(|(p, c)| ([p[0] - mid.x as f32, p[1] - mid.y as f32, p[2] - low], c)).collect();
                self.kit.clouds.push(Arc::new(CloudPoints { id: pic, name: l.name.clone(), pts }));
                let level = self.level_under(low as f64);
                let id = self.new_id();
                let mut e = Element { id, kind: Kind::PointCloud, ty: l.name.clone(), level, off: low as f64 - self.elev(level), pts: vec![mid], ..Default::default() };
                e.set_prop("Picture", pic);
                self.elems.push(e);
                (vec![id], words)
            }
            "gbXML" => {
                let spaces = read::gbxml(&text()?);
                if spaces.is_empty() {
                    return Err("No spaces were found in it.".into());
                }
                let mut ids = vec![];
                for (name, outline, z, h) in spaces {
                    let level = self.level_under(z);
                    let mut e = self.make(Kind::Space, level, None);
                    e.text = name;
                    e.pts = vec![inner_point(&outline)];
                    (e.outline, e.h) = (outline, h);
                    ids.push(e.id);
                    self.elems.push(e);
                }
                let n = ids.len();
                (ids, format!("{} spaces", n))
            }
            "Component" if ext == "bimcraft" => {
                let o = read_project(&path)?;
                let n = self.take_types(&o);
                return Ok((vec![], format!("{} types", n)));
            }
            _ => match ext.as_str() {
                "ifc" => {
                    let (levels, bodies) = read::ifc(&text()?)?;
                    let n = bodies.len();
                    if n == 0 {
                        return Err("Nothing with a shape was found in it.".into());
                    }
                    (self.add_bodies(bodies, l.what == "Coordination Model"), format!("{} things on {} storeys", n, levels.len()))
                }
                "obj" | "stl" => {
                    let b = if ext == "obj" { read::obj(&text()?, k) } else { read::stl(&bytes()?, k) };
                    if b.is_empty() {
                        return Err("No shape was found in it.".into());
                    }
                    let n = b.len();
                    (self.add_bodies(b, l.what == "Coordination Model"), format!("{} shape(s)", n))
                }
                "skp" => {
                    let (b, left, pictures) = crate::skp::read_all(&bytes()?)?;
                    // (its materials' pictures, kept in the project for the realistic style;
                    // a material of that name the project has keeps its own)
                    for (name, pic) in pictures {
                        self.mat_pics.entry(name).or_insert(pic);
                    }
                    if b.is_empty() {
                        return Err("No faces were found in it.".into());
                    }
                    let (n, faces) = (b.len(), b.iter().map(|b| b.faces.len()).sum::<usize>());
                    let mut more = String::new();
                    for (count, what) in [(left.edges, "loose edge(s)"), (left.hidden, "hidden part(s)"), (left.broken, "broken face(s)")] {
                        if count > 0 {
                            more += &format!(", without {count} {what}");
                        }
                    }
                    if left.cut {
                        more += ", cut short because it is very large";
                    }
                    (self.add_bodies(b, l.what == "Coordination Model"), format!("{n} shape(s) with {faces} faces{more}"))
                }
                "sat" => {
                    let (b, curved) = crate::cad::read_sat(&text()?, k)?;
                    if b.is_empty() {
                        return Err("No solid with flat faces was found in it.".into());
                    }
                    let n = b.len();
                    (self.add_bodies(b, l.what == "Coordination Model"), format!("{} solid(s){}", n, if curved > 0 { format!(" without {curved} curved face(s)") } else { String::new() }))
                }
                "fbx" | "dae" | "glb" | "gltf" => {
                    let b = crate::cad::read_scene(std::path::Path::new(&path), k)?;
                    if b.is_empty() {
                        return Err("No shape was found in it.".into());
                    }
                    let n = b.len();
                    (self.add_bodies(b, l.what == "Coordination Model"), format!("{} shape(s)", n))
                }
                _ => {
                    let (d, curved) = crate::cad::read_drawing(bytes()?, &ext, k)?;
                    let mut ids = if d.faces.is_empty() { vec![] } else { self.add_bodies(vec![read::mesh(l.name.clone(), d.faces.clone())], l.what == "Coordination Model") };
                    let lines: Vec<(P2, P2)> = d.lines.iter().map(|(a, b)| (p2(a[0], a[1]), p2(b[0], b[1]))).collect();
                    if !lines.is_empty() || !d.words.is_empty() {
                        if flat {
                            ids.extend(self.add_lines(&v, &lines, &d.words));
                        } else if ids.is_empty() {
                            return Err("That drawing is flat: open a plan, elevation or drafting view first.".into());
                        }
                    }
                    if ids.is_empty() {
                        return Err("No lines or shapes were found in it.".into());
                    }
                    let cut = if lines.len() > LINES_MOST { format!(" (the first {})", LINES_MOST) } else { String::new() };
                    let left = if curved > 0 { format!(" ({curved} of kinds not read left out)") } else { String::new() };
                    (ids, format!("{} lines{}, {} words, {} faces{left}", lines.len(), cut, d.words.len(), d.faces.len()))
                }
            },
        };
        // survey coordinates far from the drawing's zero point come to it
        let mid = self.middle_of(&ids);
        if mid.len() > 20_000.0 && l.what != "Building Model" {
            self.shift(&ids, mid * -1.0);
            words += ", moved to the middle of the project because its coordinates are far away";
        }
        let set: BTreeSet<Id> = ids.iter().copied().collect();
        let group = if matches!(l.what.as_str(), "Group") { self.new_id() } else { 0 };
        for e in self.elems.iter_mut().filter(|e| set.contains(&e.id)) {
            if l.linked {
                e.linked = true;
                e.pinned = true;
                e.room_bounding = false;
                e.set_prop("Link", &l.name);
            }
            if group != 0 {
                e.group = group;
            }
        }
        Ok((ids, words))
    }
    /// Types and layers the other project has and this one lacks.
    pub fn take_types(&mut self, o: &Doc) -> usize {
        let mut n = 0;
        self.bring_families(&o, None);
        for t in &o.types {
            if self.find_type(t.kind, &t.name).is_none() {
                self.types.push(t.clone());
                self.layers.extend(o.layers.iter().filter(|l| l.0 == t.kind && l.1 == t.name).cloned());
                n += 1;
            }
        }
        n
    }
    /// Takes a link's elements away and, when asked, reads its file again in the same place.
    pub fn reload_link(&mut self, i: usize, load: bool) -> Result<String, String> {
        let mut l = self.kit.links.get(i).cloned().ok_or("There is no such link.")?;
        let first = |d: &Doc, ids: &[Id]| ids.iter().filter_map(|i| d.get(*i)).find(|e| e.kind.geo() != Geo::Hosted && !e.pts.is_empty()).map(|e| e.pts[0]);
        // where it was moved to since it came in
        if let Some(p) = first(self, &l.ids) {
            l.by = p - l.at;
        }
        let mut new = vec![];
        let mut words = format!("Unloaded {}.", l.name);
        if load {
            let (ids, w) = self.bring_in(&l)?;
            words = format!("Loaded {} again: {}.", l.name, w);
            new = ids;
        }
        self.forget(&l.ids);
        if load {
            l.at = first(self, &new).unwrap_or(p2(0.0, 0.0));
            let by = l.by;
            self.shift(&new, by);
        }
        l.ids = new;
        l.loaded = load;
        self.kit.links[i] = l;
        Ok(words)
    }
    /// Removes a link's elements and the pictures and points only they used.
    pub fn forget(&mut self, ids: &[Id]) {
        let set: BTreeSet<Id> = ids.iter().copied().collect();
        let mut data: BTreeSet<Id> = BTreeSet::new();
        for e in self.elems.iter().filter(|e| set.contains(&e.id)) {
            data.extend(e.host_pic());
            if e.kind == Kind::Image {
                data.extend(e.host);
            }
        }
        // (nothing else stands on them: a whole-project removal would also follow hosts)
        self.elems.retain(|e| !set.contains(&e.id));
        let used = |i: Id, d: &Vec<Element>| d.iter().any(|e| e.host == Some(i) || e.host_pic() == Some(i));
        let gone: BTreeSet<Id> = data.into_iter().filter(|i| !used(*i, &self.elems)).collect();
        self.pictures.retain(|p| !gone.contains(&p.id));
        self.kit.clouds.retain(|c| !gone.contains(&c.id));
        let shapes: BTreeSet<u64> = self.elems.iter().filter_map(|e| e.shape.as_ref().map(|s| s.def)).collect();
        if self.shapes.0.keys().any(|k| !shapes.contains(k)) && !set.is_empty() {
            Arc::make_mut(&mut self.shapes.0).retain(|k, _| shapes.contains(k));
        }
    }
    /// The rooms or spaces of the project as a gbXML file: outlines, walls, windows, doors.
    pub fn gbxml(&self) -> String {
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
        let m = |x: f64| format!("{:.4}", x * 0.3048);
        let kind = if self.elems.iter().any(|e| e.kind == Kind::Space) { Kind::Space } else { Kind::Room };
        let rooms: Vec<(&Element, Vec<P2>, f64, f64)> = self
            .elems
            .iter()
            .filter(|e| e.kind == kind)
            .filter_map(|e| {
                let z = self.elev(e.level);
                let top = self.level_above(e.level).map(|l| l.elev).unwrap_or(z + mm(3000.0));
                Some((e, ccw(self.room_poly(e)?), z, top))
            })
            .collect();
        let ring = |pts: &[[f64; 3]]| -> String {
            let p: String = pts.iter().map(|p| format!("<CartesianPoint><Coordinate>{}</Coordinate><Coordinate>{}</Coordinate><Coordinate>{}</Coordinate></CartesianPoint>", m(p[0]), m(p[1]), m(p[2]))).collect();
            format!("<PolyLoop>{}</PolyLoop>", p)
        };
        let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gbXML xmlns=\"http://www.gbxml.org/schema\" temperatureUnit=\"C\" lengthUnit=\"Meters\" areaUnit=\"SquareMeters\" volumeUnit=\"CubicMeters\" useSIUnitsForResults=\"true\" version=\"6.01\">\n<Campus id=\"campus\">\n");
        let pl = &self.kit.place;
        s += &format!("<Location><Name>{}</Name><Latitude>{}</Latitude><Longitude>{}</Longitude></Location>\n", esc(&pl.name), pl.lat, pl.lon);
        let total: f64 = rooms.iter().map(|r| poly_area(&r.1).abs()).sum::<f64>() * 0.3048 * 0.3048;
        s += &format!("<Building id=\"building\" buildingType=\"Unknown\">\n<Area>{:.3}</Area>\n", total);
        for l in &self.levels {
            s += &format!("<BuildingStorey id=\"storey{}\"><Name>{}</Name><Level>{}</Level></BuildingStorey>\n", l.id, esc(&l.name), m(l.elev));
        }
        for (e, p, z0, z1) in &rooms {
            let at = |z: f64| p.iter().map(|q| [q.x, q.y, z]).collect::<Vec<_>>();
            let area = poly_area(p).abs() * 0.3048 * 0.3048;
            s += &format!("<Space id=\"space{}\" buildingStoreyIdRef=\"storey{}\">\n<Name>{}</Name>\n<Area>{:.3}</Area>\n<Volume>{:.3}</Volume>\n<ShellGeometry id=\"shell{}\" unit=\"Meters\"><ClosedShell>", e.id, e.level, esc(format!("{} {}", e.mark, e.text).trim()), area, area * (z1 - z0) * 0.3048, e.id);
            let mut low = at(*z0);
            low.reverse();
            s += &ring(&low);
            s += &ring(&at(*z1));
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                s += &ring(&[[a.x, a.y, *z0], [b.x, b.y, *z0], [b.x, b.y, *z1], [a.x, a.y, *z1]]);
            }
            s += "</ClosedShell></ShellGeometry>\n</Space>\n";
        }
        s += "</Building>\n";
        let mut n = 0;
        let mut surface = |kind: &str, spaces: &[Id], pts: &[[f64; 3]], open: &str, s: &mut String| {
            n += 1;
            let adj: String = spaces.iter().map(|i| format!("<AdjacentSpaceId spaceIdRef=\"space{}\"/>", i)).collect();
            *s += &format!("<Surface id=\"surface{}\" surfaceType=\"{}\">{}<PlanarGeometry>{}</PlanarGeometry>{}</Surface>\n", n, kind, adj, ring(pts), open);
        };
        let lowest = self.levels.iter().map(|l| l.elev).fold(f64::MAX, f64::min);
        for (e, p, z0, z1) in &rooms {
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                if a.dist(b) < 0.2 {
                    continue;
                }
                let d = (b - a).norm();
                let mid = a.lerp(b, 0.5);
                let wall = self.elems.iter().find(|w| matches!(w.kind, Kind::Wall | Kind::CurtainWall) && w.level == e.level && w.pts.len() >= 2 && (w.pts[1] - w.pts[0]).norm().cross(d).abs() < 0.05 && seg_dist(mid, w.pts[0], w.pts[1]) < w.w * 0.5 + 0.15);
                let beyond = mid - d.perp() * (wall.map(|w| w.w).unwrap_or(0.0) + 0.3);
                let other = rooms.iter().find(|o| o.0.level == e.level && o.0.id != e.id && pt_in_poly(beyond, &o.1)).map(|o| o.0.id);
                // (a wall between two rooms is written once)
                if other.map(|o| o < e.id).unwrap_or(false) {
                    continue;
                }
                let mut open = String::new();
                for h in self.elems.iter().filter(|h| matches!(h.kind, Kind::Door | Kind::Window) && wall.map(|w| h.host == Some(w.id)).unwrap_or(false)) {
                    let Some((c, _, _, _)) = self.hosted_frame(h) else { continue };
                    let (q, t) = seg_closest(c, a, b);
                    if !(0.001..=0.999).contains(&t) {
                        continue;
                    }
                    let (h0, h1) = self.z_range(h);
                    let (x, y) = (q - d * (h.w * 0.5), q + d * (h.w * 0.5));
                    open += &format!("<Opening id=\"opening{}_{}\" openingType=\"{}\"><PlanarGeometry>{}</PlanarGeometry></Opening>", h.id, e.id, if h.kind == Kind::Door { "NonSlidingDoor" } else { "FixedWindow" }, ring(&[[x.x, x.y, h0], [y.x, y.y, h0], [y.x, y.y, h1], [x.x, x.y, h1]]));
                }
                let mut sp = vec![e.id];
                sp.extend(other);
                let what = if wall.is_none() { "Air" } else if other.is_some() { "InteriorWall" } else { "ExteriorWall" };
                surface(what, &sp, &[[a.x, a.y, *z0], [b.x, b.y, *z0], [b.x, b.y, *z1], [a.x, a.y, *z1]], &open, &mut s);
            }
            let c = e.pts[0];
            let above = rooms.iter().find(|o| (o.2 - z1).abs() < 0.1 && pt_in_poly(c, &o.1)).map(|o| o.0.id);
            let mut sp = vec![e.id];
            sp.extend(above);
            surface(if above.is_some() { "InteriorFloor" } else { "Roof" }, &sp, &p.iter().map(|q| [q.x, q.y, *z1]).collect::<Vec<_>>(), "", &mut s);
            if (z0 - lowest).abs() < 0.1 {
                surface("SlabOnGrade", &[e.id], &p.iter().rev().map(|q| [q.x, q.y, *z0]).collect::<Vec<_>>(), "", &mut s);
            }
        }
        s + "</Campus>\n</gbXML>\n"
    }
}
/// A place surely inside an outline.
pub fn inner_point(p: &[P2]) -> P2 {
    let c = poly_centroid(p);
    if pt_in_poly(c, p) {
        return c;
    }
    convex_parts(p).iter().max_by(|a, b| poly_area(a).abs().total_cmp(&poly_area(b).abs())).map(|t| poly_centroid(t)).unwrap_or(c)
}

impl App {
    pub fn links_cmd(&mut self, id: &str) -> bool {
        if let Some(a) = ASKS.iter().find(|a| a.id == id) {
            self.kit.links.centre = matches!(a.what, "PDF" | "DWF" | "Image" | "Component");
            self.kit.links.unit = if self.doc.units == UnitSys::Metric { 0 } else { 3 };
            if a.what == "Topography" || a.what == "Point Cloud" {
                self.kit.links.unit = if self.doc.units == UnitSys::Metric { 2 } else { 4 };
            }
            self.dlg = Dlg::Kit(a.title);
            return true;
        }
        match id {
            "manage_links" => self.dlg = Dlg::Kit("Manage Links"),
            "manage_images" => self.dlg = Dlg::Kit("Manage Images"),
            "decal" | "decal_types" => self.dlg = Dlg::Kit("Decals"),
            "insert_views" | "insert_2d" | "transfer_standards" => {
                self.kit.links.other = None;
                self.kit.links.picks.clear();
                self.dlg = Dlg::Kit(match id {
                    "insert_views" => "Insert Views from File",
                    "insert_2d" => "Insert 2D Elements from File",
                    _ => "Transfer Project Standards",
                });
            }
            "import_weights" => {
                let Some(path) = self.ask_file("Line weights", &["csv", "txt", "bimcraft"]) else { return true };
                let rows = if path.extension().map(|e| e == "bimcraft").unwrap_or(false) {
                    read_project(&path).map(|o| o.table("Line Weights"))
                } else {
                    std::fs::read_to_string(&path).map(|t| weights(&t)).map_err(|e| e.to_string())
                };
                match rows {
                    Ok(r) if !r.is_empty() => {
                        self.push_undo();
                        let mut t = self.doc.table("Line Weights");
                        let n = r.len();
                        for new in r {
                            if let Some(old) = t.iter_mut().find(|o| o[0] == new[0]) {
                                *old = new;
                            }
                        }
                        self.doc.kit.tables.insert("Line Weights".into(), t);
                        self.status = format!("Took over the widths of {} pens.", n);
                    }
                    Ok(_) => self.status = "No line weights were found: each line needs a pen number and a width in mm.".into(),
                    Err(e) => self.status = format!("Could not read it: {}", e),
                }
            }
            "export_gbxml" => {
                if self.shot.is_some() {
                    return true;
                }
                if !self.doc.elems.iter().any(|e| matches!(e.kind, Kind::Room | Kind::Space)) {
                    self.status = "Place rooms or spaces first: a gbXML file describes those.".into();
                    return true;
                }
                if let Some(p) = crate::buttons::FileDialog::new().add_filter("gbXML", &["xml"]).set_file_name("model.xml").save_file() {
                    self.status = match std::fs::write(&p, self.doc.gbxml()) {
                        Ok(_) => format!("Exported {}", p.display()),
                        Err(e) => format!("Could not export: {}", e),
                    };
                }
            }
            "export_types" => {
                let u = self.doc.units;
                let mut r = Report::new("Types in This Project", &["Category", "Type", "Width", "Height", "Depth", "Material", "Used"]);
                for t in &self.doc.types {
                    let n = self.doc.elems.iter().filter(|e| e.kind == t.kind && e.ty == t.name).count();
                    r.row(&[t.kind.label().into(), t.name.clone(), fmt_len(t.w, u), fmt_len(t.h, u), fmt_len(t.d, u), t.material.clone(), n.to_string()]);
                }
                self.show_report(r);
            }
            _ => return false,
        }
        true
    }
    pub fn ask_file(&self, name: &str, exts: &[&str]) -> Option<PathBuf> {
        if self.shot.is_some() {
            return None;
        }
        crate::buttons::FileDialog::new().add_filter(name, exts).pick_file()
    }
    /// Brings a file in as the window about it says.
    pub fn take_file(&mut self, a: &Ask, path: PathBuf) {
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ext == "rfa" || ext == "rft" {
            self.open_path(path);
            return;
        }
        let mut name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let plain = name.clone();
        let mut n = 2;
        while self.doc.kit.links.iter().any(|l| l.name == name) {
            name = format!("{} ({})", plain, n);
            n += 1;
        }
        let v = self.av();
        let mut l = Link { name: name.clone(), path: path.display().to_string(), what: a.what.into(), loaded: true, view: v.id, unit: if a.unit { UNITS[self.kit.links.unit.min(4)].1 } else { 0.0 }, page: self.kit.links.page, linked: a.link, ..Default::default() };
        self.push_undo();
        match self.doc.bring_in(&l) {
            Ok((ids, words)) => {
                let first = |d: &Doc| ids.iter().filter_map(|i| d.get(*i)).find(|e| e.kind.geo() != Geo::Hosted && !e.pts.is_empty()).map(|e| e.pts[0]).unwrap_or(p2(0.0, 0.0));
                l.at = first(&self.doc);
                if self.kit.links.centre {
                    let c = self.cams.get(&v.id).map(|c| c.c).filter(|_| v.kind.is_plan() || v.kind != ViewKind::ThreeD).unwrap_or(p2(0.0, 0.0));
                    let by = c - self.doc.middle_of(&ids);
                    // (a picture hangs on its lower left corner)
                    let by = if a.what == "Image" { c - self.doc.get(ids[0]).map(|e| p2(e.w, e.h) * 0.5).unwrap_or(p2(0.0, 0.0)) } else { by };
                    self.doc.shift(&ids, by);
                }
                l.ids = ids.clone();
                if a.link {
                    self.doc.kit.links.push(l);
                } else if ids.len() < 5000 {
                    self.sel = ids;
                }
                self.status = format!("{} {}: {}.", if a.link { "Linked" } else { "Brought in" }, name, words);
                self.pic_tex = Default::default();
            }
            Err(why) => {
                self.undo.pop();
                self.status = format!("{}: {}", name, why);
            }
        }
    }
    pub fn acquire_place(&mut self) {
        let Some(p) = self.ask_file("BIMCraft project", &["bimcraft"]) else { return };
        match read_project(&p) {
            Ok(o) => {
                self.doc.kit.place = o.kit.place;
                self.status = "Took over the other project's place and shared coordinates.".into();
            }
            Err(e) => self.status = format!("Could not read it: {}", e),
        }
    }
    pub fn publish_place(&mut self) {
        let Some(p) = self.ask_file("BIMCraft project", &["bimcraft"]) else { return };
        let done = read_project(&p).and_then(|mut o| {
            o.kit.place = self.doc.kit.place.clone();
            let s = serde_json::to_string_pretty(&o).map_err(|e| e.to_string())?;
            std::fs::write(&p, s).map_err(|e| e.to_string())
        });
        self.status = match done {
            Ok(_) => "Wrote this project's place and shared coordinates into the other one.".into(),
            Err(e) => format!("Could not do it: {}", e),
        };
    }

    pub fn links_dialog(&mut self, ui: &mut egui::Ui, which: &'static str, close: &mut bool) -> bool {
        if let Some(a) = ASKS.iter().find(|a| a.title == which) {
            ui.set_max_width(440.0);
            ui.label(a.note);
            ui.add_space(4.0);
            let s = &mut self.kit.links;
            if a.unit {
                ui.horizontal(|ui| {
                    ui.label("Unit of the file, when it does not say:");
                    egui::ComboBox::from_id_salt("file unit").selected_text(UNITS[s.unit.min(4)].0).show_ui(ui, |ui| {
                        for (i, (n, _)) in UNITS.iter().enumerate() {
                            ui.selectable_value(&mut s.unit, i, *n);
                        }
                    });
                });
            }
            if matches!(a.what, "PDF" | "DWF") {
                ui.horizontal(|ui| {
                    ui.label("Page:");
                    let mut p = s.page + 1;
                    ui.add(egui::DragValue::new(&mut p).range(1..=9999));
                    s.page = p - 1;
                });
            }
            if !matches!(a.what, "gbXML" | "Group" | "Building Model") {
                ui.radio_value(&mut s.centre, false, "Zero point on zero point");
                ui.radio_value(&mut s.centre, true, "In the middle of the view");
            }
            ui.add_space(4.0);
            if ui.button("Choose File...").clicked() {
                if let Some(p) = self.ask_file(a.title, a.exts) {
                    self.take_file(a, p);
                    *close = true;
                }
            }
            return true;
        }
        match which {
            "Manage Links" => self.manage_links(ui),
            "Manage Images" => self.manage_images(ui, false, close),
            "Decals" => self.manage_images(ui, true, close),
            "Insert Views from File" | "Insert 2D Elements from File" | "Transfer Project Standards" => self.take_over(ui, which, close),
            _ => return false,
        }
        true
    }
    fn manage_links(&mut self, ui: &mut egui::Ui) {
        if self.doc.kit.links.is_empty() {
            ui.label("Nothing is linked. Use the Link list on the Insert tab.");
            return;
        }
        let mut act: Option<(usize, u8)> = None;
        egui::Grid::new("links").num_columns(5).striped(true).show(ui, |ui| {
            for h in ["Name", "Kind", "State", "File", ""] {
                ui.strong(h);
            }
            ui.end_row();
            for (i, l) in self.doc.kit.links.iter().enumerate() {
                ui.label(&l.name);
                ui.label(&l.what);
                ui.label(if !l.loaded { "Unloaded" } else if far(&l.path) { "Loaded, on another computer" } else if Path::new(&l.path).exists() { "Loaded" } else { "Loaded, file not found" });
                ui.add(egui::Label::new(&l.path).truncate()).on_hover_text(&l.path);
                ui.horizontal(|ui| {
                    for (k, n) in ["Reload", "Reload From...", "Unload", "Select", "Remove"].iter().enumerate() {
                        if ui.small_button(*n).clicked() {
                            act = Some((i, k as u8));
                        }
                    }
                });
                ui.end_row();
            }
        });
        let Some((i, what)) = act else { return };
        match what {
            0 | 2 => {
                self.push_undo();
                match self.doc.reload_link(i, what == 0) {
                    Ok(w) => self.status = w,
                    Err(e) => {
                        self.undo.pop();
                        self.status = e;
                    }
                }
            }
            1 => {
                let exts: Vec<&str> = ASKS.iter().find(|a| a.what == self.doc.kit.links[i].what).map(|a| a.exts.to_vec()).unwrap_or_default();
                if let Some(p) = self.ask_file("Linked file", &exts) {
                    self.push_undo();
                    self.doc.kit.links[i].path = p.display().to_string();
                    match self.doc.reload_link(i, true) {
                        Ok(w) => self.status = w,
                        Err(e) => {
                            self.do_undo();
                            self.redo.clear();
                            self.status = e;
                        }
                    }
                }
            }
            3 => self.sel = self.doc.kit.links[i].ids.clone(),
            _ => {
                self.push_undo();
                let l = self.doc.kit.links.remove(i);
                self.doc.forget(&l.ids);
                self.sel.clear();
                self.status = format!("Removed the link {}.", l.name);
            }
        }
        self.pic_tex = Default::default();
        self.kit.look.thumbs.clear();
    }
    fn manage_images(&mut self, ui: &mut egui::Ui, decal: bool, close: &mut bool) {
        ui.label(if decal { "Choose the picture, then click the face that gets it." } else { "The pictures kept in this project." });
        if ui.button("Add a picture...").clicked() {
            if let Some(p) = self.ask_file("Pictures", &["png", "jpg", "jpeg", "bmp", "tif", "tiff"]) {
                let name = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                match std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| image::load_from_memory(&b).map_err(|e| e.to_string())) {
                    Ok(i) => {
                        let i = if i.width().max(i.height()) > 3000 { i.thumbnail(3000, 3000) } else { i };
                        self.keep_picture(&name, &i);
                    }
                    Err(e) => self.status = format!("Could not read that picture: {}", e),
                }
            }
        }
        let list: Vec<(Id, u32, u32)> = self.doc.pictures.iter().map(|p| (p.id, p.w, p.h)).collect();
        if list.is_empty() {
            ui.label("There are none yet.");
        }
        let mut go = None;
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for (id, w, h) in list {
                ui.horizontal(|ui| {
                    self.thumb(ui, id, 110.0);
                    ui.vertical(|ui| {
                        if let Some(p) = self.doc.pictures.iter_mut().find(|p| p.id == id) {
                            ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(200.0));
                        }
                        let n = self.doc.elems.iter().filter(|e| (e.kind == Kind::Image && e.host == Some(id)) || e.host_pic() == Some(id)).count();
                        ui.label(format!("{} x {} pixels, placed {} time(s)", w, h, n));
                        ui.horizontal(|ui| {
                            if decal && ui.button("Place on a Face").clicked() {
                                go = Some(id);
                            }
                            self.picture_buttons(ui, id);
                            if ui.add_enabled(n == 0 && !self.doc.kit.gallery.contains(&id), egui::Button::new("Delete")).clicked() {
                                self.doc.pictures.retain(|p| p.id != id);
                            }
                        });
                    });
                });
                ui.separator();
            }
        });
        if let Some(id) = go {
            self.kit.pic = id;
            self.start_step("decal_place");
            *close = true;
        }
    }
    /// Views, notes or settings out of another project.
    fn take_over(&mut self, ui: &mut egui::Ui, which: &'static str, close: &mut bool) {
        if ui.button("Choose Project...").clicked() {
            if let Some(p) = self.ask_file("Projects", &["bimcraft", "atrium", "rvt", "rte"]) {
                match read_project(&p) {
                    Ok(o) => {
                        self.kit.links.other = Some(Box::new(o));
                        self.kit.links.other_name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        self.kit.links.picks.clear();
                    }
                    Err(e) => self.status = format!("Could not read it: {}", e),
                }
            }
        }
        let Some(o) = self.kit.links.other.take() else {
            ui.label("Choose the project to take from.");
            return;
        };
        ui.label(format!("From {}:", self.kit.links.other_name));
        let list: Vec<String> = match which {
            "Transfer Project Standards" => parts_of(&o),
            "Insert 2D Elements from File" => o.views.iter().filter(|v| !matches!(v.kind, ViewKind::Schedule) && o.elems.iter().any(|e| e.view == Some(v.id))).map(|v| view_key(v)).collect(),
            _ => o.views.iter().filter(|v| matches!(v.kind, ViewKind::Schedule | ViewKind::Drafting | ViewKind::Legend)).map(|v| view_key(v)).collect(),
        };
        if list.is_empty() {
            ui.label("It has nothing of this kind.");
        }
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            for n in &list {
                let mut on = self.kit.links.picks.contains(n);
                if ui.checkbox(&mut on, n).changed() {
                    if on {
                        self.kit.links.picks.insert(n.clone());
                    } else {
                        self.kit.links.picks.remove(n);
                    }
                }
            }
        });
        let picks = self.kit.links.picks.clone();
        ui.horizontal(|ui| {
            if ui.button("All").clicked() {
                self.kit.links.picks = list.iter().cloned().collect();
            }
            if ui.add_enabled(!picks.is_empty(), egui::Button::new("OK")).clicked() {
                self.push_undo();
                let n = match which {
                    "Transfer Project Standards" => self.doc.take_standards(&o, &picks),
                    "Insert 2D Elements from File" => {
                        let here = self.av();
                        if matches!(here.kind, ViewKind::ThreeD | ViewKind::Schedule) {
                            self.status = "Open a plan, elevation, drafting view or sheet first.".into();
                            0
                        } else {
                            let from: Vec<Id> = o.views.iter().filter(|v| picks.contains(&view_key(v))).map(|v| v.id).collect();
                            self.doc.take_notes(&o, &from, |_| here.id, here.level)
                        }
                    }
                    _ => self.doc.take_views(&o, &picks),
                };
                if n > 0 {
                    self.status = format!("Took over {} thing(s) from {}.", n, self.kit.links.other_name);
                    *close = true;
                } else {
                    self.undo.pop();
                }
            }
        });
        self.kit.links.other = Some(o);
    }
}
fn view_key(v: &View) -> String {
    format!("{}: {}", v.kind.one(), v.name)
}
/// What of a project's settings can be handed over.
fn parts_of(o: &Doc) -> Vec<String> {
    let mut l = vec!["Types and their layers".to_string(), "Materials".into()];
    if !o.kit.filters.is_empty() {
        l.push("Filters".into());
    }
    if !o.templates.is_empty() {
        l.push("View Templates".into());
    }
    if !o.phases.is_empty() {
        l.push("Phases and phase filters".into());
    }
    if !o.kit.scripts.is_empty() {
        l.push("Scripts".into());
    }
    l.push("Units and snaps".into());
    l.extend(o.kit.tables.keys().cloned());
    l
}
/// Pen numbers with widths from lines of text ("3, 0.25").
fn weights(t: &str) -> Vec<Vec<String>> {
    t.lines()
        .filter_map(|l| {
            let n: Vec<&str> = l.split([',', ';', '\t', ' ']).filter(|s| !s.trim().is_empty()).collect();
            let pen: usize = n.first()?.trim().parse().ok()?;
            let w: f64 = n.get(1)?.trim().parse().ok()?;
            ((1..=16).contains(&pen) && w > 0.0 && w < 100.0).then(|| vec![pen.to_string(), format!("{:.2}", w)])
        })
        .collect()
}
impl Doc {
    pub fn take_standards(&mut self, o: &Doc, picks: &BTreeSet<String>) -> usize {
        let mut n = 0;
        for p in picks {
            n += match p.as_str() {
                "Types and their layers" => self.take_types(o),
                "Materials" => {
                    let mut k = 0;
                    for (m, c) in &o.paints {
                        k += self.paints.insert(m.clone(), *c).is_none() as usize;
                    }
                    self.take_patterns(o);
                    k.max(1)
                }
                "Filters" => {
                    for f in &o.kit.filters {
                        self.kit.filters.retain(|x| x.name != f.name);
                        self.kit.filters.push(f.clone());
                    }
                    o.kit.filters.len()
                }
                "View Templates" => {
                    for t in &o.templates {
                        self.templates.retain(|x| x.name != t.name);
                        self.templates.push(t.clone());
                    }
                    o.templates.len()
                }
                "Phases and phase filters" => {
                    // (elements name phases by their place, so new ones go to the end)
                    for p in &o.phases {
                        if !self.phases.contains(p) {
                            self.phases.push(p.clone());
                        }
                    }
                    for f in &o.phase_filters {
                        if !self.phase_filters.iter().any(|x| x.0 == f.0) {
                            self.phase_filters.push(f.clone());
                        }
                    }
                    1
                }
                "Scripts" => {
                    for s in &o.kit.scripts {
                        self.kit.scripts.retain(|x| x.0 != s.0);
                        self.kit.scripts.push(s.clone());
                    }
                    o.kit.scripts.len()
                }
                "Units and snaps" => {
                    self.units = o.units;
                    self.snaps = o.snaps.clone();
                    1
                }
                t => {
                    if let Some(r) = o.kit.tables.get(t) {
                        self.kit.tables.insert(t.to_string(), r.clone());
                        1
                    } else {
                        0
                    }
                }
            };
        }
        n
    }
    /// Copies the notes of some views of another project into views of this one.
    pub fn take_notes(&mut self, o: &Doc, from: &[Id], to: impl Fn(Id) -> Id, level: Id) -> usize {
        let ids = self.merge_elements(o, &|e| e.kind.is_anno() && e.view.map(|v| from.contains(&v)).unwrap_or(false) && (e.host.is_none() || e.kind == Kind::Image));
        let set: BTreeSet<Id> = ids.iter().copied().collect();
        for e in self.elems.iter_mut().filter(|e| set.contains(&e.id)) {
            e.view = e.view.map(&to);
            e.level = level;
        }
        ids.len()
    }
    pub fn take_views(&mut self, o: &Doc, picks: &BTreeSet<String>) -> usize {
        let mut n = 0;
        for v in o.views.iter().filter(|v| picks.contains(&view_key(v))) {
            let id = self.new_id();
            let mut name = v.name.clone();
            let mut k = 2;
            while self.views.iter().any(|x| x.kind == v.kind && x.name == name) {
                name = format!("{} {}", v.name, k);
                k += 1;
            }
            let level = self.level_under(o.elev(v.level));
            self.views.push(View { id, name, level, placed: vec![], hidden_elems: Default::default(), ..v.clone() });
            self.take_notes(o, &[v.id], |_| id, level);
            n += 1;
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn folder(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("bimcraft-test-{}-{}", name, std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }
    fn ask(id: &str) -> &'static Ask {
        ASKS.iter().find(|a| a.id == id).unwrap()
    }
    /// Only for study: BIMCRAFT_STUDY_SKP_IN names a SketchUp file and BIMCRAFT_STUDY_SKP_OUT a
    /// project to save: the sample house's views with only that model in them, the 3D view in
    /// the realistic style.
    #[test]
    fn study_skp_project() {
        let (Ok(file), Ok(out)) = (std::env::var("BIMCRAFT_STUDY_SKP_IN"), std::env::var("BIMCRAFT_STUDY_SKP_OUT")) else { return };
        let d = Doc::sample();
        let plan = d.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
        let mut app = App::with(d.clone(), None);
        app.open_view(plan.id);
        app.links_cmd("import_cad");
        app.take_file(ask("import_cad"), PathBuf::from(file));
        println!("{}", app.status);
        let mut doc = app.doc.clone();
        let old: std::collections::HashSet<Id> = d.elems.iter().map(|e| e.id).collect();
        doc.elems.retain(|e| !old.contains(&e.id));
        for v in doc.views.iter_mut().filter(|v| v.kind == ViewKind::ThreeD) {
            v.style = 4;
        }
        std::fs::write(out, serde_json::to_vec(&doc).unwrap()).unwrap();
    }
    #[test]
    fn sketchup_pictures_come_in_and_are_drawn() {
        // (a SketchUp study file; only where the private samples are)
        let Ok(b) = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/skp/uvvar.skp")) else { return };
        let dir = folder("skp-pictures");
        let path = dir.join("uvvar.skp");
        std::fs::write(&path, b).unwrap();
        let d = Doc::sample();
        let plan = d.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
        let mut app = App::with(d.clone(), None);
        app.open_view(plan.id);
        app.links_cmd("import_cad");
        app.take_file(ask("import_cad"), path);
        assert!(app.status.starts_with("Brought"), "{}", app.status);
        // the picture is kept in the project, and comes back from its saved file
        let (name, pic) = app.doc.mat_pics.iter().find(|p| p.0.starts_with("UVTile (SketchUp ")).expect("the picture of UVTile");
        let (name, pic) = (name.clone(), pic.clone());
        // its faces name it; faces of a plain colour name no material
        let faces: Vec<u32> = app.doc.elems.iter().filter(|e| !d.elems.iter().any(|o| o.id == e.id)).filter_map(|e| e.shape.as_ref()).filter_map(|s| app.doc.shapes.0.get(&s.def)).flat_map(|s| s.faces.iter().map(|f| f.mat)).collect();
        assert!(faces.iter().filter(|m| **m == crate::pattern::key(&name)).count() >= 10 && faces.iter().all(|m| *m == 0 || *m == crate::pattern::key(&name)));
        assert!((pic.w - 20.0 / 12.0).abs() < 1e-6 && pic.inline.len() > 1000);
        let again: Doc = serde_json::from_str(&serde_json::to_string(&app.doc).unwrap()).unwrap();
        let img = again.mat_pic_image(crate::pattern::pic_key(&pic.file)).expect("the kept picture reads");
        assert_eq!((img.width(), img.height()), (512, 512));
        // a realistic 3D view draws it on the faces
        let mut v = app.doc.views.iter().find(|v| v.kind == ViewKind::ThreeD).expect("a 3D view").clone();
        v.style = 4;
        let want = crate::pattern::pic_key(&pic.file);
        let tex = crate::render::view_prims(&again, &v, &Default::default()).iter().filter(|p| matches!(&p.shape, crate::render::Shape::Tex { pic, .. } if *pic == want)).count();
        assert!(tex >= 10, "{tex} pieces with the picture");
        if let Ok(out) = std::env::var("BIMCRAFT_STUDY_SKP_SAVE") {
            if let Some(w) = again.views.iter().position(|w| w.id == v.id) {
                let mut again = again;
                again.views[w].style = 4;
                // (only what came in, for the picture)
                let old: std::collections::HashSet<Id> = d.elems.iter().map(|e| e.id).collect();
                again.elems.retain(|e| !old.contains(&e.id));
                std::fs::write(out, serde_json::to_vec(&again).unwrap()).unwrap();
            }
        }
    }
    #[test]
    fn files_come_in_move_and_load_again() {
        let dir = folder("links");
        let d = Doc::sample();
        let file = |n: &str, b: Vec<u8>| {
            let p = dir.join(n);
            std::fs::write(&p, b).unwrap();
            p
        };
        let plan = d.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
        let model = file("other.bimcraft", serde_json::to_vec(&d).unwrap());
        let files = [
            ("link_model", model.clone()),
            ("link_ifc", file("m.ifc", crate::files_out::ifc(&d).into_bytes())),
            ("coord_model", file("m.obj", crate::export::obj(&d).into_bytes())),
            ("import_cad", file("m.stl", crate::files_out::stl(&d))),
            ("link_cad", file("p.dxf", crate::export::dxf(&crate::render::view_prims(&d, &plan, &Default::default()), UnitSys::Metric).into_bytes())),
            ("link_pdf", file("p.pdf", crate::files_out::pdf(&d, &[plan.clone()], &Default::default()))),
            ("link_dwf", file("p.dwfx", crate::dwf::write(&d, &[plan.clone()], &Default::default()))),
            ("link_dwf", file("p.dwf", crate::dwf_old::sample())),
            ("link_cad", file("p.dgn", crate::dgn::flat(&d, &crate::render::view_prims(&d, &plan, &Default::default())))),
            ("import_cad", file("m.dgn", crate::dgn::model(&d))),
            ("import_cad", file("m.skp", crate::skp::tests::sample())),
            ("link_topo", file("g.csv", b"x,y,z\n0,0,0\n30,0,1\n30,30,4\n0,30,2\n15,15,3\n".to_vec())),
            ("point_cloud", file("c.xyz", b"0 0 0 255 0 0\n1 0 0 0 255 0\n1 1 2 0 0 255\n".to_vec())),
            ("import_gbxml", file("g.xml", d.gbxml().into_bytes())),
            ("load_group", model.clone()),
        ];
        let rows = |d: &Doc| d.elems.iter().filter(|e| e.kind == Kind::Wall && !e.linked).count();
        for (id, path) in files {
            let mut app = App::with(d.clone(), None);
            app.open_view(plan.id);
            app.links_cmd(id);
            app.take_file(ask(id), path);
            println!("{id}: {}", app.status);
            assert!(app.status.starts_with("Linked") || app.status.starts_with("Brought"), "{id}: {}", app.status);
            assert!(app.doc.elems.len() > d.elems.len(), "{id}");
            for v in app.doc.views.clone() {
                crate::render::view_prims(&app.doc, &v, &Default::default());
            }
            if ask(id).link {
                assert_eq!(rows(&app.doc), rows(&d));
                let l = app.doc.kit.links[0].clone();
                let before = app.doc.clone();
                // moved by hand, then loaded again: it stays where it was put
                app.doc.shift(&l.ids, p2(5.0, 0.0));
                let at = |d: &Doc| d.middle_of(&d.kit.links[0].ids);
                let want = at(&app.doc);
                app.doc.reload_link(0, true).unwrap();
                assert!(at(&app.doc).dist(want) < 1e-6, "{id}");
                assert_eq!(app.doc.elems.len(), before.elems.len());
                app.doc.reload_link(0, false).unwrap();
                assert_eq!(app.doc.elems.len(), d.elems.len());
                assert!(app.doc.shapes == d.shapes && app.doc.kit.clouds.is_empty());
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// Only for looking at: with BIMCRAFT_LOOK naming a folder and BIMCRAFT_STUDY_DWF a DWF
    /// file, writes a project there whose sheet shows one page of that file.
    #[test]
    fn look_at_a_dwf_page() {
        let (Ok(folder), Ok(file)) = (std::env::var("BIMCRAFT_LOOK"), std::env::var("BIMCRAFT_STUDY_DWF")) else { return };
        let page = std::env::var("BIMCRAFT_STUDY_PAGE").ok().and_then(|p| p.parse().ok()).unwrap_or(0);
        let mut d = Doc::sample();
        let v = d.views.iter().find(|v| v.kind == ViewKind::Sheet).unwrap().clone();
        d.elems.retain(|e| e.view != Some(v.id));
        d.views.iter_mut().filter(|x| x.id == v.id).for_each(|x| x.placed.clear());
        let (lines, texts, pages) = crate::dwf::read(&std::fs::read(&file).unwrap(), page).unwrap();
        println!("{} lines and {} words of page {} of {}", lines.len(), texts.len(), page + 1, pages);
        d.add_lines(&v, &lines, &texts);
        std::fs::write(PathBuf::from(folder).join("olddwf.bimcraft"), serde_json::to_vec(&d).unwrap()).unwrap();
    }
    /// Only for looking at: with BIMCRAFT_LOOK naming a folder and BIMCRAFT_STUDY_CAD a
    /// drawing file, writes a project there with that drawing linked into an empty plan.
    #[test]
    fn look_at_a_linked_drawing() {
        let (Ok(folder), Ok(file)) = (std::env::var("BIMCRAFT_LOOK"), std::env::var("BIMCRAFT_STUDY_CAD")) else { return };
        let mut d = Doc::sample();
        let plan = d.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
        d.elems.clear();
        let id = if std::env::var("BIMCRAFT_STUDY_3D").is_ok() { "import_cad" } else { "link_cad" };
        let mut app = App::with(d, None);
        app.open_view(plan.id);
        app.links_cmd(id);
        app.take_file(ask(id), PathBuf::from(file));
        println!("LOOK {}", app.status);
        std::fs::write(PathBuf::from(folder).join("cad.bimcraft"), serde_json::to_vec(&app.doc).unwrap()).unwrap();
    }
    #[test]
    fn spaces_make_the_round_trip_through_gbxml() {
        let d = Doc::sample();
        let rooms: Vec<f64> = d.elems.iter().filter(|e| e.kind == Kind::Room).filter_map(|e| d.room_poly(e)).map(|p| poly_area(&p).abs()).collect();
        let back: Vec<f64> = read::gbxml(&d.gbxml()).iter().map(|s| poly_area(&s.1).abs()).collect();
        assert!(!rooms.is_empty() && rooms.len() == back.len());
        assert!(rooms.iter().zip(&back).all(|(a, b)| (a - b).abs() < 0.01), "{:?} {:?}", rooms, back);
    }
    #[test]
    fn standards_views_and_notes_are_taken_over() {
        let mut o = Doc::sample();
        o.types.push(ElemType { kind: Kind::Wall, name: "Special".into(), w: 1.0, h: 0.0, d: 0.0, material: "Brick".into() });
        o.kit.tables.insert("Revisions".into(), vec![vec!["1".into(), "today".into(), "first".into(), "Yes".into()]]);
        let v = o.new_id();
        o.views.push(View { id: v, kind: ViewKind::Drafting, name: "Foot detail".into(), ..Default::default() });
        let mut e = o.make(Kind::DetailLine, 0, None);
        (e.view, e.pts) = (Some(v), vec![p2(0.0, 0.0), p2(1.0, 0.0)]);
        o.elems.push(e);
        let mut d = Doc::new(UnitSys::Metric);
        let picks = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        assert!(d.take_standards(&o, &picks(&["Types and their layers", "Revisions"])) > 1);
        assert!(d.find_type(Kind::Wall, "Special").is_some() && d.table("Revisions").len() == 1);
        let name = parts_key(&o, v);
        assert_eq!(d.take_views(&o, &picks(&[&name])), 1);
        let new = d.views.iter().find(|x| x.name == "Foot detail").unwrap().id;
        assert!(d.elems.iter().any(|e| e.view == Some(new)));
        assert_eq!(weights("Pen Width\n1 0.13\n2, 0.2\n99 1"), vec![vec!["1", "0.13"], vec!["2", "0.20"]]);
    }
    fn parts_key(o: &Doc, v: Id) -> String {
        view_key(o.view(v).unwrap())
    }
}
