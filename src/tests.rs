//! Checks of the building model's own rules, run with `cargo test`.
use crate::export;
use crate::geom::*;
use crate::model::*;
use crate::render::*;
use crate::units::*;

#[test]
fn sample_rooms_are_enclosed_with_sensible_areas() {
    let d = Doc::sample();
    let rooms: Vec<&Element> = d.elems.iter().filter(|e| e.kind == Kind::Room).collect();
    assert_eq!(rooms.len(), 3);
    let mut total = 0.0;
    for r in &rooms {
        let poly = d.room_poly(r).unwrap_or_else(|| panic!("room {} is not enclosed", r.text));
        let m2 = poly_area(&poly).abs() * 0.09290304;
        assert!(m2 > 10.0 && m2 < 60.0, "room {} has area {}", r.text, m2);
        total += m2;
    }
    // 12 x 8 m outside, minus 300 mm outer walls and 100 mm partitions
    assert!(total > 80.0 && total < 96.0, "total {}", total);
    assert!(d.warnings().is_empty(), "{:?}", d.warnings());
}

/// For study: what the reader says about every sample project.
#[test]
fn study_notes() {
    if std::env::var("BIMCRAFT_STUDY_NOTES").is_err() {
        return;
    }
    for e in std::fs::read_dir("C:/ProgramData/Autodesk/Revit 2027/Samples").unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "rvt")) {
        let f = crate::rvt::read(&e.path()).unwrap();
        println!("{:?}: {:#?}", e.file_name(), f.notes);
    }
}
#[test]
fn stair_follows_riser_rule() {
    let d = Doc::sample();
    let s = d.elems.iter().find(|e| e.kind == Kind::Stair).unwrap();
    let c = d.stair_calc(s);
    // the stair's type sets the tallest riser and the tread; 3000 mm at 190 mm at most is 16 risers
    let (max_r, tread) = (s.h, s.d);
    assert!((max_r - mm(190.0)).abs() < 1e-9 || (max_r - mm(180.0)).abs() < 1e-9);
    assert_eq!(c.n, ((mm(3000.0) / max_r) - 1e-9).ceil() as usize);
    assert!(c.riser <= max_r + 1e-9);
    assert!((c.run - tread * (c.n - 1) as f64).abs() < 1e-6);
    // feet-and-inch projects take the imperial template's limits: 7" risers, 36" wide
    let i = Doc::new(UnitSys::Imperial);
    assert!(i.types.iter().filter(|t| t.kind == Kind::Stair).all(|t| (t.h - 7.0 / 12.0).abs() < 1e-9 && (t.w - 3.0).abs() < 1e-9));
}

/// Opening the original program's own files. Each part is skipped quietly on a computer that
/// does not have the original's sample files.
/// For study (BIMCRAFT_STUDY_LISTROWS = part of a schedule's name; BIMCRAFT_STUDY_FILE = another
/// file than the Architectural sample): prints the rows BIMCraft gives, and the file's sheets.
#[test]
fn study_list_rows() {
    let Ok(want) = std::env::var("BIMCRAFT_STUDY_LISTROWS") else { return };
    let file = std::env::var("BIMCRAFT_STUDY_FILE").unwrap_or(r"C:\ProgramData\Autodesk\Revit 2027\Samples\Snowdon Towers Sample Architectural.rvt".to_string());
    let (f, extras) = crate::orig::read_all(std::path::Path::new(&file)).unwrap();
    let (d, _) = crate::orig::to_doc_with(&f, "Study", &extras);
    for v in d.views.iter().filter(|v| v.name.contains(&want) && !v.sched_cols.is_empty()) {
        let (head, rows) = d.schedule(v);
        println!("LISTROWS {:?}: {} rows; {:?}", v.name, rows.len(), head);
        for r in rows.iter().take(400) {
            println!("   {:?}", r);
        }
    }
    // (how many of each kind, by the phase they were made in and whether they were taken down)
    let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
    for e in &d.elems {
        *kinds.entry(format!("{:?} made in {} {}", e.kind, e.phase, if e.gone > 0 { format!("taken down in {}", e.gone) } else { "standing".to_string() })).or_default() += 1;
    }
    println!("PHASES {:?}", d.phases);
    {
    }
    for (k, n) in kinds.iter().filter(|(k, _)| ["Door", "Window", "Wall ", "Column", "Railing", "Stair", "Floor", "Roof", "Ceiling", "Furniture", "CurtainWall"].iter().any(|w| k.starts_with(w))) {
        println!("KIND {k}: {n}");
    }
    for e in d.elems.iter().filter(|e| matches!(e.kind, Kind::Door | Kind::Window | Kind::Column | Kind::Roof | Kind::Ceiling)) {
        let host = e.host.and_then(|h| d.get(h)).map(|h| format!("{} {:?} {} phase {}", h.file_id, h.kind, h.ty, h.phase)).unwrap_or_default();
        println!("THING\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", e.kind, e.file_id, e.ty, e.phase, e.gone, e.host.is_some(), host, e.level);
    }
    // (curtain panels by type, with the highest numbers they have in the file)
    let mut panels: std::collections::BTreeMap<&str, Vec<i64>> = Default::default();
    for e in d.elems.iter().filter(|e| e.cat == PANELS) {
        panels.entry(e.ty.as_str()).or_default().push(e.file_id);
    }
    for (ty, mut ids) in panels {
        ids.sort();
        println!("PANELS {ty:?}: {}; highest numbers {:?}; phases {:?}", ids.len(), &ids[ids.len().saturating_sub(12)..], d.elems.iter().filter(|e| e.cat == PANELS && e.ty == ty).map(|e| (e.phase, e.demolished)).collect::<std::collections::BTreeSet<_>>());
    }
    for e in d.elems.iter().filter(|e| e.kind == Kind::Room) {
        println!("ROOM\t{} #{}\t{:.0}", e.text, e.mark, d.area(e));
    }
    println!("SHEETS {}", f.sheets.len());
    for s in &f.sheets {
        println!("   sheet {:?} {:?} id {} unlisted {} collection {}", s.number, s.name, s.id, s.unlisted, s.collection_id);
    }
}

#[test]
fn original_files_open_as_projects() {
    use std::path::Path;
    let metric = Path::new(r"C:\ProgramData\Autodesk\RVT 2027\Templates\English\DefaultMetric.rte");
    if metric.exists() {
        let f = crate::rvt::read(metric).unwrap();
        assert_eq!(crate::orig::guess_units(&f), UnitSys::Metric);
        let (d, lines) = crate::orig::to_doc(&f, "Project1");
        assert_eq!(d.levels.len(), 2);
        assert!((d.levels[1].elev - mm(4000.0)).abs() < 1e-6);
        assert!(d.types.iter().any(|t| t.kind == Kind::Wall && t.name == "Generic - 200mm" && (t.w - mm(200.0)).abs() < 1e-6));
        assert!(d.types.iter().any(|t| t.kind == Kind::Stair && (t.h - mm(180.0)).abs() < 1e-6 && (t.d - mm(280.0)).abs() < 1e-6));
        // the template's own drawings come across: a plan for each level at 1:100
        assert!(d.views.iter().filter(|v| v.kind == ViewKind::Plan).count() >= 2 && d.views.iter().any(|v| v.kind == ViewKind::Plan && v.name == "Level 1" && v.scale == 100.0), "{:?}", d.views.iter().map(|v| (v.kind, v.name.clone(), v.scale)).collect::<Vec<_>>());
        assert!(!lines.is_empty());
        // a project made this way saves and reopens as a BIMCraft project
        let back: Doc = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert!(back == d);
    }
    let imperial = Path::new(r"C:\ProgramData\Autodesk\RVT 2027\Templates\English-Imperial\default.rte");
    if imperial.exists() {
        let f = crate::rvt::read(imperial).unwrap();
        assert_eq!(crate::orig::guess_units(&f), UnitSys::Imperial);
        let (d, _) = crate::orig::to_doc(&f, "Project1");
        assert!((d.levels[1].elev - 10.0).abs() < 1e-9);
        assert!(d.views.iter().any(|v| v.kind == ViewKind::Plan && v.name == "Level 1" && v.scale == 96.0), "{:?}", d.views.iter().map(|v| (v.kind, v.name.clone(), v.scale)).collect::<Vec<_>>());
    }
    // a services project: ducts in the colours of what they carry, the file's own views, and
    // a cover sheet with its 3D view and notes where the file puts them
    let hvac = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\Snowdon Towers Sample HVAC.rvt");
    if hvac.exists() {
        let (f, extras) = crate::orig::read_all(hvac).unwrap();
        let (d, _) = crate::orig::to_doc_with(&f, "HVAC", &extras);
        let ducts: Vec<&Element> = d.elems.iter().filter(|e| e.kind == Kind::Duct).collect();
        assert!(ducts.len() > 500, "{} ducts", ducts.len());
        assert!(ducts.iter().any(|e| e.color() == [0, 0, 255]) && ducts.iter().any(|e| e.color() == [255, 0, 255]));
        let cover = d.views.iter().find(|v| v.sheet_no == "M000").unwrap();
        // 42 x 30 inches, read from the frame of the file's own title block
        let (pw, ph) = cover.paper.unwrap();
        assert!((pw - 3.5).abs() < 1e-6 && (ph - 2.5).abs() < 1e-6, "{} x {}", pw, ph);
        // on the cover: the 3D view, the "how to use" drawing and the list of sheets
        assert_eq!(cover.placed.len(), 3);
        let kind_of = |p: &Placed| d.views.iter().find(|v| v.id == p.view).map(|v| v.kind);
        let pl = cover.placed.iter().find(|p| kind_of(p) == Some(ViewKind::ThreeD)).unwrap();
        assert!(pl.anchor.is_some() && (pl.pos.x - 2.1274).abs() < 1e-3 && (pl.pos.y - 1.0885).abs() < 1e-3);
        let three_d = d.views.iter().find(|v| v.id == pl.view).unwrap();
        assert!(three_d.name == "Cover" && three_d.scale == 120.0 && three_d.crop.is_some());
        assert!(cover.placed.iter().any(|p| d.views.iter().any(|v| v.id == p.view && (v.sheet_list || v.sched_of == "sheets"))));
        // the file's own title block: its frame, its texts with the project's details filled
        // in, and its pictures; the title stands on its bottom edge, clear of the line below
        assert!(cover.bare);
        let on_cover = |k: Kind| d.elems.iter().filter(|e| e.kind == k && e.view == Some(cover.id)).count();
        assert!(on_cover(Kind::DetailLine) > 30 && on_cover(Kind::Image) >= 8, "{} lines, {} pictures", on_cover(Kind::DetailLine), on_cover(Kind::Image));
        let title = d.elems.iter().find(|e| e.kind == Kind::Text && e.view == Some(cover.id) && e.text == "Snowdon Towers 2.0").unwrap();
        assert!(title.align == 1 && title.pts[0].y > 2.2, "{:?}", title.pts);
        assert!(d.elems.iter().any(|e| e.kind == Kind::Text && e.view == Some(cover.id) && e.text == "Brownsville, PA"));
        assert!(d.elems.iter().any(|e| e.kind == Kind::Text && e.view == Some(cover.id) && e.text.contains('\n') && e.text.contains("Design")));
        assert!(!d.pictures.is_empty() && d.pictures.iter().all(|p| p.w > 0 && !p.png.is_empty()));
        // the buildings this one is linked to come along as grey walls
        assert!(d.elems.iter().filter(|e| e.linked).count() > 100);
        // elbows, tees and the ways through units fill the gaps between the straight ducts
        assert!(ducts.len() > 2000, "{} ducts with fitting pieces", ducts.len());
        assert!(d.elems.iter().any(|e| e.kind == Kind::Text && e.view == Some(cover.id) && e.text == "Project Location:"));
        assert!(d.views.iter().any(|v| v.kind == ViewKind::Elevation && v.name == "North - Mech"));
        // everything placed on the cover draws on the paper
        let prims = view_prims(&d, cover, &Hide::default());
        assert!(prims.iter().filter(|p| p.id == pl.id).count() > 1000);
        let back: Doc = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert!(back == d);
    }
    // a building project: floors, ceilings, roofs and rooms on their levels, doors and
    // windows in their walls with the size of the hole they cut, furniture and the like as boxes
    let arch = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\Snowdon Towers Sample Architectural.rvt");
    if arch.exists() {
        let t0 = std::time::Instant::now();
        let (f, extras) = crate::orig::read_all(arch).unwrap();
        let t_read = t0.elapsed().as_secs_f64();
        let (d, lines) = crate::orig::to_doc_with(&f, "Architectural", &extras);
        let count = |k: Kind| d.elems.iter().filter(|e| e.kind == k).count();
        if std::env::var("BIMCRAFT_SHOW").is_ok() {
            let shaped = d.elems.iter().filter(|e| e.shape.is_some()).count();
            let kept: usize = d.shapes.0.values().map(|s| s.faces.len()).sum();
            let placed: usize = d.elems.iter().filter_map(|e| e.shape.as_ref()).filter_map(|u| d.shapes.0.get(&u.def)).map(|s| s.faces.len()).sum();
            println!("read in {:.1} s; shapes read {}, kept {} with {} faces; {} elements have one, {} faces placed", t_read, extras.shapes.len(), d.shapes.0.len(), kept, shaped, placed);
            for k in [Kind::Floor, Kind::Roof, Kind::Ceiling, Kind::Door, Kind::Window, Kind::Furniture, Kind::Plumbing, Kind::Light, Kind::SiteComp, Kind::Stair, Kind::Railing, Kind::Generic, Kind::CurtainWall] {
                let of: Vec<&Element> = d.elems.iter().filter(|e| e.kind == k).collect();
                let faces: usize = of.iter().filter_map(|e| e.shape.as_ref()).filter_map(|u| d.shapes.0.get(&u.def)).map(|s| s.faces.len()).sum();
                println!("  {:?}: {} of {} with a shape, {} faces", k, of.iter().filter(|e| e.shape.is_some()).count(), of.len(), faces);
            }
            for v in d.views.iter().filter(|v| (v.kind == ViewKind::ThreeD && v.name == "{3D}") || (v.kind == ViewKind::Plan && v.name == "L1")) {
                let t1 = std::time::Instant::now();
                let prims = view_prims(&d, v, &Hide::default());
                println!("  view {:?}: {} drawn pieces in {:.2} s", v.name, prims.len(), t1.elapsed().as_secs_f64());
            }
        }
        assert!(count(Kind::Floor) > 100 && count(Kind::Ceiling) > 20 && count(Kind::Roof) > 5, "{} floors, {} ceilings, {} roofs", count(Kind::Floor), count(Kind::Ceiling), count(Kind::Roof));
        assert!(count(Kind::Room) > 40 && count(Kind::Room) < 70 && d.elems.iter().any(|e| e.kind == Kind::Room && e.text == "Live/Work Unit"));
        assert!(count(Kind::Door) > 100 && count(Kind::Window) > 100, "{} doors, {} windows", count(Kind::Door), count(Kind::Window));
        assert!(count(Kind::Furniture) > 300 && count(Kind::Plumbing) > 50 && count(Kind::Light) > 100);
        // every door and window sits inside the length of a wall of the project
        for e in d.elems.iter().filter(|e| matches!(e.kind, Kind::Door | Kind::Window)) {
            let host = d.get(e.host.unwrap()).unwrap();
            assert!(matches!(host.kind, Kind::Wall | Kind::CurtainWall) && e.pts[0].x > -0.3 && e.pts[0].x < host.pts[0].dist(host.pts[1]) + 0.3);
            assert!(e.w > 0.3 && e.h > 0.3);
        }
        // true shapes: most doors, windows, furniture and roofs carry one, and it stands where
        // the element stands (a door's or window's width runs along its wall, upright)
        // (the furniture of design alternatives, some hundred pieces, is not part of the building)
        let shaped = |k: Kind| d.elems.iter().filter(|e| e.kind == k && e.shape.is_some()).count();
        assert!(shaped(Kind::Door) > 100 && shaped(Kind::Window) > 100 && shaped(Kind::Furniture) > 800 && shaped(Kind::Roof) > 10 && shaped(Kind::Floor) > 100, "{} doors, {} windows, {} furniture, {} roofs, {} floors with a shape", shaped(Kind::Door), shaped(Kind::Window), shaped(Kind::Furniture), shaped(Kind::Roof), shaped(Kind::Floor));
        // stairs, railings, wall trims, curtain panels and mullions come in by their true shapes
        let named = |k: Kind, ty: &str| d.elems.iter().filter(|e| e.kind == k && e.ty == ty && e.shape.is_some()).count();
        let of_cat = |cat: i64| d.elems.iter().filter(|e| e.cat == cat && e.shape.is_some()).count();
        let got = [named(Kind::Stair, "Stair Run"), named(Kind::Stair, "Stair Landing"), named(Kind::Railing, "Railing"), of_cat(-2000170), of_cat(-2000171), named(Kind::Generic, "Wall Sweep")];
        assert!(got[0] > 30 && got[1] > 10 && got[2] > 100 && got[3] > 100 && got[4] > 100 && got[5] > 100, "runs, landings, railings, panels, mullions, trims: {:?}", got);
        // whole stairs with the file's own step counts: risers times their height is the stair's (give or take the first or last one)
        // height, and the runs of a stair hold its risers between them
        let stairs = d.file_stairs();
        for (s, width, ids) in &stairs {
            println!("STAIR {} {:?} {} to {}: {} risers of {:.4}, tread {:.4}, width {width:.3}, {} parts, rule {:?}, limits {:.4} {:.4} {:.3}", s.stair, s.ty, s.base, s.top, s.risers, s.riser, s.tread, ids.len(), s.rule, s.max_riser, s.min_tread, s.min_width);
            assert!(!s.ty.is_empty() && s.risers > 0 && (s.risers as f64 * s.riser - s.height).abs() < s.riser + 0.01, "{s:?}");
            let runs: u32 = ids.iter().filter_map(|id| d.get(*id)).filter_map(|e| e.steps.as_ref()).map(|s| s.run_risers).sum();
            println!("   risers in its runs {runs}");
        }
        assert!(stairs.len() > 15, "{} stairs", stairs.len());
        assert!(stairs.iter().any(|(s, w, _)| s.risers == 24 && (s.tread - 11.0 / 12.0).abs() < 1e-6 && (w - 44.0 / 12.0).abs() < 1e-6));
        let rails = d.elems.iter().filter(|e| e.rail.as_ref().is_some_and(|r| !r.ty.is_empty() && r.height > 1.0)).count();
        println!("{rails} railings with a type; warnings on stairs {:?}", d.warnings().into_iter().filter(|w| w.0.starts_with("Stair")).map(|w| (w.0, w.1.len())).collect::<Vec<_>>());
        assert!(rails > 50, "{rails} railings with a type");
        // a stair or railing is as high as its shape, and its line runs along it
        for e in d.elems.iter().filter(|e| matches!(e.kind, Kind::Stair | Kind::Railing) && e.shape.is_some()) {
            let (z0, z1) = d.z_range(e);
            let faces = d.shape_faces(e).unwrap();
            let (lo, hi) = faces.iter().flat_map(|f| f.0.iter()).fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[2]), hi.max(p[2])));
            assert!((lo - z0).abs() < 0.01 && (hi - z1).abs() < 0.01, "shape from {lo} to {hi}, element from {z0} to {z1}");
            assert!(e.pts.len() == 2 && e.pts[0].dist(e.pts[1]) > 0.05);
            // every corner of the shape lies within the element's width of its line (seen from above)
            let (a, dir) = (e.pts[0], (e.pts[1] - e.pts[0]).norm());
            let len = e.pts[0].dist(e.pts[1]);
            for p in faces.iter().flat_map(|f| f.0.iter()) {
                let q = crate::geom::p2(p[0], p[1]) - a;
                assert!(q.dot(dir) > -0.01 && q.dot(dir) < len + 0.01 && q.dot(dir.perp()).abs() < e.w * 0.5 + 0.01, "{:?} off the line of {}", p, e.ty);
            }
        }
        // schedules come in with their own names and columns, filled from the project
        let lists: Vec<&View> = d.views.iter().filter(|v| v.kind == ViewKind::Schedule && !v.sched_cols.is_empty()).collect();
        for v in &lists {
            let (head, rows) = d.schedule(v);
            println!("blank columns of {:?} ({:?}): {:?}", v.name, v.sched_kind, v.sched_cols.iter().filter(|c| c.what.is_empty() && !c.hidden).map(|c| c.head.as_str()).collect::<Vec<_>>());
            println!("schedule {:?}: {} rows, fold {} sort {:?} group {:?} filters {:?} total {:?}; rows {:?}", v.name, rows.len(), v.sched_fold, v.sched_sort, v.sched_group, v.sched_filters, v.sched_total, rows.iter().take(6).map(|r| r.join("|")).collect::<Vec<_>>());
            // (for study: every row of the schedule named in BIMCRAFT_ROWS)
            if std::env::var("BIMCRAFT_ROWS").map(|n| n == v.name).unwrap_or(false) {
                for r in &rows {
                    println!("ROW {}", r.join("|"));
                }
            }
            assert!(head.len() == v.sched_cols.iter().filter(|c| !c.hidden).count() && rows.iter().all(|r| r.len() == head.len()));
        }
        assert!(lists.len() >= 15, "{} schedules", lists.len());
        let doors = lists.iter().find(|v| v.name == "Door Schedule").expect("the door schedule");
        let (head, rows) = d.schedule(doors);
        assert!(head.iter().any(|h| h == "Mark") && head.iter().any(|h| h == "Width") && head.iter().any(|h| h == "Height"), "{:?}", head);
        // every door has a row (its filter on marks takes none away here), with its size;
        // the comment column is blank (the family's name BIMCraft shows there is not the original's comment)
        let (mark, width, comments) = (head.iter().position(|h| h == "Mark").unwrap(), head.iter().position(|h| h == "Width").unwrap(), head.iter().position(|h| h == "Comments").unwrap());
        // (the schedule shows the phase "New Construction": doors of the later shop fit-out are not in it)
        assert_eq!(d.phases, ["Legends", "Existing", "New Construction", "Retail Space 108"]);
        assert_eq!(d.phases[doors.phase as usize - 1], "New Construction");
        let by_phase = |n: u8, k: Option<ViewKind>| d.views.iter().filter(|v| v.phase == n && k.map(|k| v.kind == k).unwrap_or(true)).count();
        println!("views by phase 0..4: {:?}; plans: {:?}; elements by phase: {:?}", (0..5).map(|n| by_phase(n, None)).collect::<Vec<_>>(), (0..5).map(|n| by_phase(n, Some(ViewKind::Plan))).collect::<Vec<_>>(), (0..5u8).map(|n| d.elems.iter().filter(|e| e.phase == n).count()).collect::<Vec<_>>());
        // the original's own tables: 141 doors in that phase ("WV_Door Schedule" ends in
        // "Grand total: 141"), of which this schedule's filter takes away the nine openings
        // whose marks end in "OPN", leaving 132 rows (136 stored rows less three of headings and one left empty)
        assert_eq!(d.elems.iter().filter(|e| e.kind == Kind::Door && doors.in_phase(e)).count(), 141);
        assert_eq!(rows.len(), 132);
        // the titles above groups of columns: "Door" over mark and size, "Frame" over its columns
        assert!(doors.sched_heads.len() == 2 && doors.sched_heads[0][0] == "Door" && doors.sched_heads[0][7] == "Frame" && doors.sched_heads[1][1] == "Size", "{:?}", doors.sched_heads);
        let by_type = lists.iter().find(|v| v.name == "WV_Door Schedule").expect("the door schedule by type");
        assert_eq!(d.schedule(by_type).1.last().unwrap()[0], "Grand total: 141");
        assert!(doors.sched_filters.len() == 1 && rows.iter().all(|r| !r[width].is_empty() && r[comments].is_empty() && !r[mark].ends_with("OPN")));
        // sorted by mark, numbers as numbers
        assert!(rows.windows(2).all(|w| crate::model::natural_cmp(&w[0][mark], &w[1][mark]) != std::cmp::Ordering::Greater));
        // a schedule that does not list every wall: a heading row for each family of walls,
        // one row for each type with how many there are
        let walls = lists.iter().find(|v| v.name == "WV_Wall Schedule").expect("the wall schedule");
        let (head, rows) = d.schedule(walls);
        assert_eq!(head, vec!["Type", "Count", "Width"]);
        assert!(walls.sched_fold && rows[0] == vec!["Basic Wall", "", ""] && rows.iter().any(|r| r[0] == "Curtain Wall" && r[1].is_empty()), "{:?}", &rows[..3]);
        let counted: usize = rows.iter().filter_map(|r| r[1].parse::<usize>().ok()).sum();
        // (walls of the later shop fit-out are not part of this schedule's phase)
        assert_eq!(counted, d.elems.iter().filter(|e| matches!(e.kind, Kind::Wall | Kind::CurtainWall) && walls.in_phase(e)).count());
        assert!(counted < count(Kind::Wall) + count(Kind::CurtainWall));
        // an empty row stands between the two families, and no type has two rows
        let at = rows.iter().position(|r| r[0] == "Curtain Wall").unwrap();
        assert!(rows[at - 1].iter().all(|c| c.is_empty()));
        let mut types: Vec<&String> = rows[1..at - 1].iter().map(|r| &r[0]).collect();
        let n = types.len();
        types.sort();
        types.dedup();
        assert_eq!(types.len(), n);
        // a filter on the level, and a schedule that ends in a grand total with its count
        let rooms = lists.iter().find(|v| v.name == "Room Schedule").expect("the room schedule");
        let (head, rows) = d.schedule(rooms);
        let level = head.iter().position(|h| h == "Level").unwrap();
        assert!(!rows.is_empty() && rows.iter().all(|r| r[level] == "L5"), "{:?}", rows.first());
        // the original's own table of this schedule has eight rooms: areas of area plans and
        // rooms of design alternatives are not among them
        assert_eq!(rows.len(), 8, "{rows:?}");
        // their areas, from the outlines the file keeps, are the areas in the original's own table
        let area = head.iter().position(|h| h == "Area").unwrap();
        let mut got: Vec<i64> = rows.iter().map(|r| r[area].trim_end_matches(" SF").replace(',', "").parse::<f64>().map(|a| a.round() as i64).unwrap_or(-1)).collect();
        got.sort();
        assert_eq!(got, [204, 304, 593, 804, 812, 915, 1105, 2234], "{rows:?}");
        // ... and written the way the file's units say: whole square feet ("2234 SF")
        assert!(rows.iter().any(|r| r[area] == "2234 SF") && rows.iter().all(|r| !r[area].contains('.')), "{rows:?}");
        // ... with each room's height as the original last showed it: 12' - 10" indoors,
        // 25' - 0" for the three roof gardens
        let tall = head.iter().position(|h| h == "Unbounded Height").expect("the height column");
        assert_eq!(rows.iter().filter(|r| r[tall] == "12' - 10\"").count(), 5, "{rows:?}");
        assert_eq!(rows.iter().filter(|r| r[tall] == "25' - 0\"").count(), 3, "{rows:?}");
        assert!(rows.iter().find(|r| r[area] == "2234 SF").map(|r| r[tall] == "12' - 10\"").unwrap_or(false));
        // lists of views group the views by their kind, written "family: type" as the
        // original last showed them, with sheet, scale, detail and discipline filled in
        let views = lists.iter().find(|v| v.name == "WV_View List").expect("the list of views");
        let (vhead, vrows) = d.schedule(views);
        for group in ["3D View: 3D Coordination", "Area Plan: Gross Building", "Ceiling Plan: Ceiling Plan", "Drafting View: Detail", "Elevation: Building Elevation", "Elevation: Interior Elevation", "Floor Plan: Enlarged Plan", "Floor Plan: Site Plan", "Section: Wall Section"] {
            assert!(vrows.iter().any(|r| r[0] == group && r[1..].iter().all(|c| c.is_empty())), "no group {group}");
        }
        let col = |n: &str| vhead.iter().position(|h| h.starts_with(n)).unwrap_or_else(|| panic!("no column {n}"));
        let stairs: Vec<&Vec<String>> = vrows.iter().filter(|r| r[col("View Name")].starts_with("Cutaway - Stair")).collect();
        assert_eq!(stairs.len(), 3);
        assert!(stairs.iter().all(|r| r[col("Sheet Number")] == "A902" && r[col("Scale Value")] == "48" && r[col("Detail Level")] == "Fine" && r[col("Discipline")] == "Architectural" && r[col("Phase Filter")] == "Show Complete"), "{stairs:?}");
        // things that were taken down come in with the phase they went in; a view shows them
        // only where its phase filter says so, and then drawn differently
        let gone: Vec<&Element> = d.elems.iter().filter(|e| e.gone != 0).collect();
        println!("taken down: {} (by phase {:?}); phase filters {:?}", gone.len(), (1..5u8).map(|n| gone.iter().filter(|e| e.gone == n).count()).collect::<Vec<_>>(), d.phase_filters);
        assert!(!gone.is_empty() && gone.iter().all(|e| e.gone >= e.phase));
        assert_eq!(d.phase_filters.iter().find(|f| f.0 == "Show Previous + Demo").map(|f| f.1), Some([0, 2, 2, 0]));
        assert_eq!(d.phase_filters.iter().find(|f| f.0 == "Show Complete").map(|f| f.1), Some([1, 1, 0, 0]));
        let old = d.views.iter().find(|v| v.name == "Existing North").expect("the elevation of what stood before");
        assert_eq!(old.phase_filter.as_ref().map(|f| f.0.as_str()), Some("Show Previous + Demo"));
        let shown_gone = gone.iter().filter(|e| old.in_phase(e)).count();
        println!("of those, {} show in {:?} (phase {})", shown_gone, old.name, d.phases[old.phase as usize - 1]);
        assert!(shown_gone > 0 && gone.iter().filter(|e| old.in_phase(e)).all(|e| old.phase_look(e) == 2));
        let north = d.views.iter().find(|v| v.name == "North" && v.kind == ViewKind::Elevation).expect("the north elevation");
        assert_eq!(north.phase_filter.as_ref().map(|f| f.0.as_str()), Some("Show Complete"));
        assert!(gone.iter().all(|e| !north.in_phase(e) || e.gone > north.phase));
        // sizes and ratings come from the families' own tables of values
        let value = |e: &Element, id: i64| e.params.iter().find(|p| p.0 == id).map(|p| p.1.clone()).unwrap_or_default();
        let tally = |k: Kind, id: i64| {
            let mut t: std::collections::BTreeMap<String, usize> = Default::default();
            for e in d.elems.iter().filter(|e| e.kind == k) {
                *t.entry(value(e, id)).or_default() += 1;
            }
            t
        };
        for (k, id) in [(Kind::Door, -1001302), (Kind::Door, -1001206), (Kind::Light, -1150103), (Kind::Light, -1010109), (Kind::Window, -1010103)] {
            println!("family values {k:?} {id}: {:?}", tally(k, id));
        }
        assert!(d.elems.iter().all(|e| e.params.iter().all(|p| !p.1.starts_with('\u{1}'))));
        let (dhead, drows) = d.schedule(doors);
        let thick = dhead.iter().position(|h| h == "Thickness").expect("the thickness column");
        assert!(drows.iter().filter(|r| r[thick] == "0' - 1 3/4\"").count() > 80, "{:?}", tally(Kind::Door, -1001302));
        // ... with the width and height the family states, not the hole's (the original last
        // showed 6' - 0" x 7' - 10", 6' - 0" x 8' - 8" twice, and 3' - 0" x 8' - 0" among others)
        let (wide, high) = (dhead.iter().position(|h| h == "Width").unwrap(), dhead.iter().position(|h| h == "Height").unwrap());
        let mut sizes: std::collections::BTreeMap<String, usize> = Default::default();
        for r in &drows {
            *sizes.entry(format!("{} x {}", r[wide], r[high])).or_default() += 1;
        }
        println!("door sizes {sizes:?}");
        assert!(sizes.get("6' - 0\" x 7' - 10\"") == Some(&1) && sizes.get("6' - 0\" x 8' - 8\"") == Some(&2), "{sizes:?}");
        let rating = dhead.iter().position(|h| h.starts_with("Fire Rating")).expect("the rating column");
        assert!(drows.iter().any(|r| r[rating] == "90 MIN") && drows.iter().any(|r| r[rating] == "NR"), "{:?}", tally(Kind::Door, -1001206));
        // (1076.39 in the file is 100 W, 1614.59 is 150 W)
        let watts = tally(Kind::Light, -1150103);
        assert!(watts.keys().any(|w| w.ends_with(" W")) && watts.keys().all(|w| w.is_empty() || w.ends_with(" W")), "{watts:?}");
        let panes = lists.iter().find(|v| v.name == "Window Schedule").expect("the window schedule");
        let (whead, wrows) = d.schedule(panes);
        let top = whead.iter().position(|h| h == "Head Height").expect("the head height column");
        println!("head heights {:?}", wrows.iter().take(8).map(|r| r[top].as_str()).collect::<Vec<_>>());
        assert!(wrows.iter().all(|r| !r[top].is_empty()));
        // the other list keeps plans at 1 : 96 only
        let eighth = lists.iter().find(|v| v.name.starts_with("WV_View List (Ungrouped")).expect("the list of plans");
        let (ehead, erows) = d.schedule(eighth);
        let scale = ehead.iter().position(|h| h.starts_with("Scale Value")).unwrap();
        assert!(erows.len() > 40 && erows.iter().all(|r| r[0].contains("Plan") && r[scale] == "96"), "{} rows", erows.len());
        let finishes = lists.iter().find(|v| v.name == "Room Finish Schedule").expect("the room finish schedule");
        let (_, rows) = d.schedule(finishes);
        assert_eq!(rows.last().unwrap()[0], format!("Grand total: {}", d.elems.iter().filter(|e| e.kind == Kind::Room && finishes.in_phase(e)).count()));
        // the counts per level are the ones in the original's own table of this schedule
        for words in ["Parking: 6", "L1 - Block 35: 5", "L1 - Block 37: 5", "L1 - Block 43: 2", "L2: 7", "L3: 8", "L4: 10", "L5: 8"] {
            assert!(rows.iter().any(|r| r[0] == words), "no row {words:?} among {:?}", rows.iter().map(|r| r[0].clone()).filter(|c| c.contains(": ")).collect::<Vec<_>>());
        }
        // (its rooms stand in groups by level: a heading row, the rooms, a row with the level's name and count)
        assert!(rows[0][1].is_empty() && rows.iter().any(|r| r[0] == format!("{}: {}", rows[0][0], rows.iter().skip(1).take_while(|x| !x[1].is_empty()).count())), "{:?}", &rows[..3]);
        let levels = lists.iter().find(|v| v.sched_of == "levels").expect("a level schedule");
        assert_eq!(d.schedule(levels).1.len(), d.levels.len());
        // each level has its type, its scope box and whether it is a storey (18 levels, all
        // storeys); the grids stand in three groups by type, as many in each as the original
        // last showed
        let (_, lrows) = d.schedule(levels);
        assert_eq!(lrows.len(), 18);
        assert!(lrows.iter().all(|r| r[1].starts_with("Level: ") && r[7] == "Yes") && lrows.iter().any(|r| r[0] == "L2" && r[4] == "Levels"), "{lrows:?}");
        let count_of = |rows: &[Vec<String>], head: &str, col: usize| -> i64 {
            let at = rows.iter().position(|r| r[0] == head).unwrap_or_else(|| panic!("no group {head:?}"));
            rows[at + 1..].iter().take_while(|r| r.iter().any(|c| !c.is_empty()) && !r[1..].iter().all(|c| c.is_empty())).filter_map(|r| r[col].parse::<i64>().ok()).sum()
        };
        let list = |name: &str| lists.iter().find(|v| v.name == name).unwrap_or_else(|| panic!("no schedule {name:?}"));
        let (_, grows) = d.schedule(list("WV_Grid Schedule"));
        assert_eq!(["Grid: 1/4\" Bubble", "Grid: Dimension Reference", "Grid: No Bubble"].map(|g| count_of(&grows, g, 2)), [17, 1, 10], "{grows:?}");
        // lists of sheets keep to their collection
        assert_eq!(["Sheet Index_SD", "Sheet Index_Retail Space 108", "Sheet Index_Main"].map(|n| d.schedule(list(n)).1.len()), [10, 4, 49]);
        // one row for each floor and material, with the height of the floor's top
        let (_, green) = d.schedule(list("Green Roof Materials"));
        assert_eq!(green.len(), 36);
        for (material, top) in [("Paving - Brick Border", "59' - 11\""), ("Exterior Decking", "46' - 6\""), ("Stone Tiles", "54' - 6 1/2\"")] {
            assert!(green.iter().any(|r| r[4] == material && r[1] == top), "no {material} at {top}: {green:?}");
        }
        // placed families by category: plants, parking spaces, curtain and solar panels, and
        // the fixtures of every category whose type mark begins with FX
        let last = |name: &str| d.schedule(list(name)).1.last().unwrap().clone();
        assert_eq!(last("Planting Schedule")[0], "Grand total: 117");
        let (_, park) = d.schedule(list("Parking Schedule"));
        assert!(park.iter().any(|r| r[0] == "P90" && r[2] == "18"), "{park:?}");
        let (_, solar) = d.schedule(list("Solar Panel Schedule"));
        assert_eq!(last("WV_Entourage Schedule")[0], "Grand total: 10", "{:?}", d.schedule(list("WV_Entourage Schedule")).1);
        assert!(solar.iter().any(|r| r == &["3' - 2\"", "6' - 4\"", "582 SF", "29"]) && last("Solar Panel Schedule")[2] == "2286 SF", "{solar:?}");
        let (_, fx) = d.schedule(list("Fixture Schedule - Retail Space 108"));
        assert_eq!(fx.iter().filter(|r| r[2] == "Furniture").count(), 7, "{fx:?}");
        assert_eq!(fx.last().unwrap()[0], "Grand total: 60");
        // placed groups: the totals, and the counts per type and level, of the original's tables
        assert_eq!(last("WV_Groups")[0], "Grand total: 107");
        let (_, cores) = d.schedule(list("WV_Residential Cores (Type List)"));
        assert_eq!(cores.iter().map(|r| r[1].as_str()).collect::<Vec<_>>(), ["7", "2", "5", "4", "1", "2", "21"], "{cores:?}");
        // levels go by their height, not by their name
        let (_, by_level) = d.schedule(list("WV_Groups"));
        let heads: Vec<&str> = by_level.iter().filter(|r| !r[0].is_empty() && r[1..].iter().all(|c| c.is_empty())).map(|r| r[0].as_str()).collect();
        assert_eq!(heads, ["L1 - Block 35", "L2", "L3", "L4", "L5", "R1", "Block 39 - Parapet", "R2"]);
        // a worked-out column: area over load factor rounded up, plus the add-on, with the
        // numbers of the original's own table
        let (ohead, occupancy) = d.schedule(list("Occupancy Calculation Schedule"));
        let load = ohead.iter().position(|h| h == "Occupancy Load Calculated").unwrap();
        for (number, want) in [("P1", "52"), ("P5", "2"), ("11", "3"), ("12", "29"), ("13", "18"), ("14", "27"), ("15", "15"), ("Parking: 5", "57"), ("L1 - Block 35: 7", "133"), ("L2: 5", "88"), ("L3: 8", "49")] {
            let row = occupancy.iter().find(|r| r[0] == number).unwrap_or_else(|| panic!("no row {number}"));
            assert_eq!(row[load], want, "{row:?}");
        }
        // areas, measured from their own boundary lines: as many as the original lists, with the
        // sizes its own tables last showed (to 1 in 100, or 1 SF for the small ones)
        let sizes = |name: &str| -> Vec<f64> {
            let (head, rows) = d.schedule(list(name));
            let at = head.iter().position(|h| h == "Area").expect("an area column");
            rows.iter().filter(|r| !r[0].starts_with("Grand total")).filter_map(|r| r[at].strip_suffix(" SF").and_then(|v| v.parse::<f64>().ok())).collect()
        };
        let has = |of: &[f64], want: f64| of.iter().any(|v| (v - want).abs() <= (want * 0.01).max(1.0));
        let gross = sizes("WV_Area Schedule (Gross Building)");
        assert_eq!(gross.len(), 14, "{gross:?}");
        for want in [10219.0, 2485.0, 7747.0, 13054.0, 244.0, 403.0, 380.0] {
            assert!(has(&gross, want), "no gross area of {want}: {gross:?}");
        }
        let (ahead, arows) = d.schedule(list("WV_Area Schedule (Gross Building)"));
        let (aname, atype) = (ahead.iter().position(|h| h == "Name").unwrap(), ahead.iter().position(|h| h == "Area Type").unwrap());
        assert!(arows.iter().any(|r| r[aname] == "Outdoor Space" && r[atype] == "Exterior Area") && arows.iter().any(|r| r[aname] == "Level 2 Gross" && r[atype] == "Gross Building Area"), "{arows:?}");
        let rentable = sizes("WV_Area Schedule (Rentable)");
        assert_eq!(rentable.len(), 87, "{rentable:?}");
        for want in [506.0, 1778.0, 2631.0, 1136.0, 2539.0, 2441.0, 1304.0, 1668.0, 2366.0, 10379.0, 250.0, 6701.0, 88.0] {
            assert!(has(&rentable, want), "no rentable area of {want}: {rentable:?}");
        }
        // the sizes the original itself reports for this file (its room and area report and its
        // exchange-file export, release 2027): areas and rooms to 1 in 100 or 1 SF
        for want in [10220.0, 2486.0, 7747.0, 11696.0, 9215.0, 13054.0, 669.0, 1450.0, 381.0, 399.0, 403.0, 244.0] {
            assert!(has(&gross, want), "no gross area of {want}: {gross:?}");
        }
        for (number, want) in [("106", 953.0), ("108", 2296.0), ("109", 1133.0), ("105", 1492.0), ("108.1", 923.0), ("108.2", 1242.0), ("107", 369.0), ("R101", 735.0)] {
            let room = d.elems.iter().find(|e| e.kind == Kind::Room && e.mark == number).unwrap_or_else(|| panic!("no room {number}"));
            assert!((d.area(room) - want).abs() <= (want * 0.01f64).max(1.0), "room {number}: {} for {want}", d.area(room));
        }
        // as many panels of each type, doors, windows and roofs as its export lists: the glazed
        // panels without those of a wall in a design alternative, the roofs and windows
        // without those taken down in a later phase, the doors without the bare openings
        let panels = |ty: &str| d.elems.iter().filter(|e| e.cat == PANELS && e.ty == ty).count();
        assert_eq!(["System Panel : Glazed", "System Panel : Solid"].map(panels), [250, 31]);
        let standing = |kind: Kind| d.elems.iter().filter(|e| e.kind == kind && e.gone == 0).collect::<Vec<_>>();
        assert_eq!(standing(Kind::Roof).len(), 20);
        assert_eq!(d.elems.iter().filter(|e| e.kind == Kind::Roof && e.gone > 0).count(), 5);
        assert_eq!(standing(Kind::Door).iter().filter(|e| !["32\" x 84\"", "60\" x 84\""].contains(&e.ty.as_str())).count(), 133);
        assert_eq!(standing(Kind::Window).iter().filter(|e| e.ty != "Schematic Opening Cut").count(), 116);
        // things come in the colours of their materials: the solar panels in their dark grey
        // and solid, the green roof in more than one colour
        let solar = d.elems.iter().find(|e| e.cat == PANELS && e.ty.contains("Solar") && e.shape.is_some()).expect("a solar panel");
        assert!(d.shape_faces(solar).unwrap().iter().any(|f| !f.2 && f.3 == Some([100, 100, 100])), "{:?}", d.shape_faces(solar).unwrap().iter().map(|f| (f.2, f.3)).collect::<Vec<_>>());
        let walls: std::collections::HashSet<[u8; 3]> = d.elems.iter().filter(|e| e.kind == Kind::Wall).map(|e| d.color_of(e)).collect();
        assert!(walls.len() >= 8, "{walls:?}");
        // materials name the picture their surfaces show, with its real size
        let walnut = d.mat_pics.get("Walnut").expect("the picture of walnut");
        assert!(walnut.file == "Mats/wood_walnut_color.jpg" && (walnut.w - 1.5).abs() < 1e-9 && (walnut.h - 3.0).abs() < 1e-9, "{walnut:?}");
        println!("materials with a picture: {} of {}; such as {:?}", d.mat_pics.len(), d.paints.len(), d.mat_pics.iter().take(8).collect::<Vec<_>>());
        let odd: Vec<_> = d.mat_pics.iter().filter(|(_, p)| !(p.w > 0.0 && p.h > 0.0) || p.file.contains('|') || p.file.to_lowercase().contains("bump")).collect();
        assert!(d.mat_pics.len() >= 20 && odd.is_empty(), "{} {:?}", d.mat_pics.len(), odd);
        // views keep their own style, and one through a camera shows whole
        let view = |name: &str| d.views.iter().find(|v| v.name == name).unwrap_or_else(|| panic!("no view {name:?}"));
        assert_eq!([view("Camera - Exterior Street View (Hidden)").style, view("3D (Shaded) Uncropped").style, view("Camera fr Above (Realistic) wo Point Cloud").style], [1, 3, 4]);
        assert!(view("Camera fr Above (Realistic) wo Point Cloud").crop.is_none());
        // doors and windows carry their own type names
        assert!(d.elems.iter().filter(|e| e.kind == Kind::Door).all(|e| e.ty != "Single Door 900 x 2100"));
        // panels are see-through, and the curtain walls they stand in draw none of their own
        let bare = d.elems.iter().filter(|e| e.kind == Kind::CurtainWall && e.bare).count();
        assert!(bare >= 5, "{bare} curtain walls with panels of their own");
        let panel = d.elems.iter().find(|e| e.cat == PANELS && e.ty == "System Panel : Glazed").expect("a glazed panel");
        assert!(d.shape_faces(panel).unwrap().iter().all(|f| f.2));
        let wall = d.elems.iter().find(|e| e.kind == Kind::CurtainWall && e.bare).unwrap();
        assert!(crate::render::elem_geometry(&d, wall).0.is_empty());
        for e in d.elems.iter().filter(|e| matches!(e.kind, Kind::Door | Kind::Window)) {
            if let Some(u) = &e.shape {
                assert!(u.m[0].abs() > 0.99 && u.m[8] > 0.99, "{:?}", u.m);
                let faces = d.shape_faces(e).unwrap();
                let (z0, z1) = d.z_range(e);
                let (lo, hi) = faces.iter().flat_map(|f| f.0.iter()).fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[2]), hi.max(p[2])));
                // (trim and arches reach a little past the opening)
                assert!(lo > z0 - 3.0 && hi < z1 + 4.0, "shape from {lo} to {hi}, opening from {z0} to {z1}");
            }
        }
        assert!(d.shapes.0.values().any(|s| s.faces.iter().any(|f| f.glass)), "no glass in any shape");
        // glass is see-through, and some roof has a face that really slopes (falls to its drains)
        let sloped = d.elems.iter().filter(|e| e.kind == Kind::Roof).filter_map(|e| d.shape_faces(e)).any(|faces| {
            faces.iter().any(|f| {
                let (lo, hi) = f.0.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[2]), hi.max(p[2])));
                let wide = f.0.iter().map(|p| (p[0] - f.0[0][0]).hypot(p[1] - f.0[0][1])).fold(0.0, f64::max);
                hi - lo > 0.1 && wide > (hi - lo) * 3.0
            })
        });
        assert!(sloped, "no roof has a sloping face");
        // moving an element takes its shape along
        let mut moved = d.clone();
        let chair = moved.elems.iter_mut().find(|e| e.kind == Kind::Furniture && e.shape.is_some()).unwrap();
        let before = d.shape_faces(d.get(chair.id).unwrap()).unwrap()[0].0[0];
        chair.pts[0] = chair.pts[0] + p2(10.0, 0.0);
        let id = chair.id;
        let after = moved.shape_faces(moved.get(id).unwrap()).unwrap()[0].0[0];
        assert!((after[0] - before[0] - 10.0).abs() < 1e-6 && (after[1] - before[1]).abs() < 1e-6);
        // a project with shapes saves and reopens as a BIMCraft project
        let back: Doc = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert!(back.shapes.0.len() == d.shapes.0.len() && back.elems.iter().filter(|e| e.shape.is_some()).count() == d.elems.iter().filter(|e| e.shape.is_some()).count());
        // a 36 x 84 inch door: the hole in the wall is 40 x 88 inches
        assert!(d.elems.iter().any(|e| e.kind == Kind::Door && (e.w - 40.0 / 12.0).abs() < 0.01 && (e.h - 88.0 / 12.0).abs() < 0.01));
        // floors lie at their own height: the lowest level's floors are below the top level's
        let floors: Vec<f64> = d.elems.iter().filter(|e| e.kind == Kind::Floor).map(|e| d.z_range(e).1).collect();
        let spread = floors.iter().cloned().fold(f64::MIN, f64::max) - floors.iter().cloned().fold(f64::MAX, f64::min);
        assert!(spread > 40.0, "floors spread over {} ft", spread);
        assert!(lines.iter().any(|l| l.contains("doors") && l.contains("rooms")));
        // the ground floor plan draws walls that stand on the other blocks' ground levels too
        let plan = d.views.iter().find(|v| v.kind == ViewKind::Plan && v.name == "L1").unwrap();
        let prims = view_prims(&d, plan, &Hide::default());
        let drawn: std::collections::HashSet<Id> = prims.iter().map(|p| p.id).collect();
        let other_block = d.elems.iter().filter(|e| e.kind == Kind::Wall && e.level != plan.level && drawn.contains(&e.id)).count();
        assert!(other_block > 20, "{} walls of other levels on the plan", other_block);
    }
    let family = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\rac_basic_sample_family.rfa");
    if family.exists() {
        let f = crate::rvt::read(family).unwrap();
        let mut d = Doc::new(UnitSys::Metric);
        let before = d.types.len();
        let (n, kind) = crate::orig::add_family(&mut d, f.family.as_ref().unwrap());
        assert_eq!((n, kind), (3, Kind::Furniture));
        assert_eq!(d.types.len(), before + 3);
        let t = d.types.last().unwrap();
        assert!((t.w - mm(915.0)).abs() < 1e-6 && (t.h - mm(762.0)).abs() < 1e-6, "{:?}", t);
    }
}

#[test]
fn ramp_rules_warn() {
    let mut d = Doc::new(UnitSys::Metric);
    let l1 = d.levels[0].id;
    let mut r = d.make(Kind::Ramp, l1, None);
    r.pts = vec![p2(0.0, 0.0), p2(mm(6000.0), 0.0)];
    assert!((r.h - mm(150.0)).abs() < 1e-9);
    d.elems.push(r);
    // 4000 mm rise over 6000 mm is far steeper than 1:12
    assert!(d.warnings().iter().any(|w| w.0.contains("1 : 12")));
}

#[test]
fn defaults_from_the_sheet() {
    let m = Doc::new(UnitSys::Metric);
    assert_eq!(m.default_scale(), 100.0);
    assert_eq!(m.snaps.len_steps.len(), 4);
    assert!((m.snaps.len_steps[0] - mm(1000.0)).abs() < 1e-9);
    assert_eq!(m.snaps.ang_steps.len(), 5);
    let i = Doc::new(UnitSys::Imperial);
    assert_eq!(i.default_scale(), 96.0);
    assert_eq!(i.snaps.len_steps, vec![4.0, 0.5, 1.0 / 12.0, 1.0 / 48.0]);
    assert!(i.types.iter().any(|t| t.kind == Kind::Railing && (t.h - 3.0).abs() < 1e-9));
    assert_eq!(m.types.iter().filter(|t| t.kind == Kind::Stair).count(), 3);
    assert_eq!(crate::app::detail_for_scale(UnitSys::Metric, 100.0), 0);
    assert_eq!(crate::app::detail_for_scale(UnitSys::Metric, 50.0), 0);
    assert_eq!(crate::app::detail_for_scale(UnitSys::Metric, 25.0), 1);
    assert_eq!(crate::app::detail_for_scale(UnitSys::Metric, 10.0), 1);
    assert_eq!(crate::app::detail_for_scale(UnitSys::Metric, 5.0), 2);
}

#[test]
fn every_view_draws_and_exports() {
    let d = Doc::sample();
    for v in &d.views {
        let prims = view_prims(&d, v, &Hide::default());
        if !matches!(v.kind, ViewKind::Ceiling) {
            assert!(!prims.is_empty(), "view {} is empty", v.name);
        }
        let dxf = export::dxf(&prims, d.units);
        assert!(dxf.ends_with("EOF\n"));
        let svg = export::svg(&prims, d.units);
        assert!(svg.contains("<svg"));
    }
    assert!(export::obj(&d).lines().filter(|l| l.starts_with("f ")).count() > 100);
    let roof = d.elems.iter().find(|e| e.kind == Kind::Roof).unwrap();
    assert_eq!(crate::roof::parts(roof).len(), 4);
    let back = export::import_dxf("0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1000\n21\n0\n0\nEOF\n", UnitSys::Metric);
    assert_eq!(back.len(), 1);
    assert!((back[0].1.x - mm(1000.0)).abs() < 1e-9);
}

#[test]
fn schedules_and_save_round_trip() {
    let d = Doc::sample();
    let doors = d.views.iter().find(|v| v.name == "Door Schedule").unwrap();
    let (head, rows) = d.schedule(doors);
    assert_eq!(head[0], "Mark");
    assert_eq!(rows.len(), 3);
    let text = serde_json::to_string(&d).unwrap();
    let back: Doc = serde_json::from_str(&text).unwrap();
    assert!(back == d);
}

/// The sizes of a project of feet and inches are the customary ones, and so are their names.
#[test]
fn types_have_sizes_in_feet_and_inches() {
    for (metric, feet) in [
        ("Single Door 900 x 2100", "Single Door 3'-0\" x 7'-0\""),
        ("Generic Floor 300 mm", "Generic Floor 12\""),
        ("Person 1750 mm", "Person 5'-6\""),
        ("Glass 6 mm", "Glass 1/4\""),
        ("Level 2", "Level 2"),
        ("Type 4 x 2", "Type 4 x 2"),
        ("No number", "No number"),
    ] {
        assert_eq!(name_in_feet(metric), feet);
    }
    let (m, i) = (Doc::new(UnitSys::Metric), Doc::new(UnitSys::Imperial));
    assert_eq!(m.types.len(), i.types.len());
    let mut names = std::collections::BTreeSet::new();
    for t in &i.types {
        assert!(!t.name.contains(" mm"), "{}", t.name);
        assert!(names.insert((t.kind.label(), t.name.clone())), "{} is there twice", t.name);
    }
    for (a, b) in m.types.iter().zip(&i.types) {
        assert!(a.w == 0.0 && b.w == 0.0 || (b.w / a.w - 1.0).abs() < 0.35, "{} {} and {} {}", a.name, a.w, b.name, b.w);
    }
    // the metric name still finds the type
    assert!(i.find_type(Kind::Door, "Single Door 900 x 2100").is_some() && i.find_type(Kind::Door, "Single Door 901 x 2100x").is_none());
}

/// Closing the window with changes that are not saved asks first.
#[test]
fn closing_asks_to_save() {
    use crate::app::{App, Dlg, LEAVE};
    use eframe::egui::{Context, RawInput, ViewportCommand, ViewportEvent, ViewportId};
    let ctx = Context::default();
    let close = |app: &mut App| {
        let mut raw = RawInput::default();
        raw.viewports.entry(ViewportId::ROOT).or_default().events.push(ViewportEvent::Close);
        let o = ctx.run_pass(raw, |ctx| app.closing(ctx));
        o.viewport_output.into_values().flat_map(|v| v.commands).any(|c| matches!(c, ViewportCommand::CancelClose))
    };
    let mut app = App::with(Doc::sample(), None);
    assert!(!close(&mut app) && app.dlg == Dlg::None);
    app.dirty = true;
    assert!(close(&mut app) && app.dlg == Dlg::Discard(LEAVE) && !app.kit.leave);
    // without being asked to close nothing happens; "Don't Save" lets it go
    app.dlg = Dlg::None;
    let _ = ctx.run_pass(RawInput::default(), |ctx| app.closing(ctx));
    assert!(app.dlg == Dlg::None);
    app.run_file_action(LEAVE);
    assert!(app.kit.leave && !close(&mut app));
}

#[test]
fn lengths_format_and_parse() {
    assert_eq!(fmt_len(mm(1200.0), UnitSys::Metric), "1200");
    assert_eq!(fmt_len(10.5417, UnitSys::Imperial), "10' - 6 1/2\"");
    assert!((parse_len("10' 6 1/2\"", UnitSys::Imperial).unwrap() - 10.541666).abs() < 1e-4);
    assert!((parse_len("2.5m", UnitSys::Metric).unwrap() - mm(2500.0)).abs() < 1e-9);
    assert_eq!(crate::app::next_name("Level 2"), "Level 3");
    assert_eq!(crate::app::next_name("A"), "B");
}

/// For study (BIMCRAFT_STUDY_OPENINGS = a project file of the original): how many of its doors
/// and windows came in with the shape the file keeps, and how many fall back to BIMCraft's own.
#[test]
fn study_openings() {
    let Ok(file) = std::env::var("BIMCRAFT_STUDY_OPENINGS") else { return };
    let (f, extras) = crate::orig::read_all(std::path::Path::new(&file)).unwrap();
    let (d, _) = crate::orig::to_doc_with(&f, "Study", &extras);
    for kind in [Kind::Door, Kind::Window] {
        let all: Vec<&Element> = d.elems.iter().filter(|e| e.kind == kind).collect();
        let shaped = all.iter().filter(|e| e.shape.is_some()).count();
        let mut families: std::collections::BTreeMap<(String, bool), usize> = Default::default();
        for e in &all {
            *families.entry((e.family.clone(), e.shape.is_some())).or_default() += 1;
        }
        println!("OPENINGS {:?}: {} in all, {} with the file's shape", kind, all.len(), shaped);
        println!("   TYPES WITH A SHAPE {}", d.type_shapes.keys().filter(|k| k.starts_with(&format!("{kind:?}|"))).count());
        // each type's stored shape, as a box in its own frame (along the wall, across, up)
        let mut seen = std::collections::BTreeSet::new();
        for e in &all {
            let Some(u) = e.shape.as_ref() else { continue };
            if !seen.insert((e.family.clone(), e.ty.clone())) {
                continue;
            }
            let Some(def) = d.shapes.0.get(&u.def) else { continue };
            let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
            for f in &def.faces {
                for p in &f.pts {
                    for k in 0..3 {
                        lo[k] = lo[k].min(p[k] as f64);
                        hi[k] = hi[k].max(p[k] as f64);
                    }
                }
            }
            let r = |v: [f64; 3]| v.map(|x| (x * 1000.0).round() / 1000.0);
            println!("   TYPE {} | {} | w {:.3} h {:.3} sill {:.3} | box {:?} .. {:?} | m {:?}", e.family, e.ty, e.w, e.h, e.d, r(lo), r(hi), u.m.map(|x| (x * 1000.0).round() / 1000.0));
        }
        for ((fam, s), n) in families.iter().take(40) {
            println!("   {n:4} {} {fam}", if *s { "shaped" } else { "SYMBOL" });
        }
    }
}

/// For study (BIMCRAFT_STUDY_FAMILY = a family file of the original): its category, types and
/// the shape it was saved with.
#[test]
fn study_family() {
    let Ok(file) = std::env::var("BIMCRAFT_STUDY_FAMILY") else { return };
    for file in file.split(';') {
        let path = std::path::Path::new(file);
        let (f, _) = crate::orig::read_all(path).unwrap();
        let fam = f.family.as_ref().expect("a family");
        let made = crate::rvt_family::family_shape(path).unwrap_or_default();
        if std::env::var("BIMCRAFT_STUDY_DEPTHS").is_ok() {
            if let Some(sh) = made.shape.as_ref() {
                // the depths (across the wall) where faces stand flat, with the width they span
                let mut at: std::collections::BTreeMap<i64, (f64, usize)> = Default::default();
                for f in &sh.faces {
                    let ys: Vec<f64> = f.pts.iter().map(|p| p[1] as f64).collect();
                    let (lo, hi) = ys.iter().fold((f64::MAX, f64::MIN), |a, y| (a.0.min(*y), a.1.max(*y)));
                    if hi - lo < 1e-4 {
                        let xs: Vec<f64> = f.pts.iter().map(|p| p[0] as f64).collect();
                        let w = xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
                        let e = at.entry((lo * 1000.0).round() as i64).or_default();
                        e.0 = e.0.max(w);
                        e.1 += 1;
                    }
                }
                let low = sh.faces.iter().flat_map(|f| f.pts.iter()).map(|p| p[2] as f64).fold(f64::MAX, f64::min);
                let ys: Vec<f64> = sh.faces.iter().flat_map(|f| f.pts.iter()).filter(|p| (p[2] as f64 - low).abs() < 0.02).map(|p| p[1] as f64).collect();
                println!("LOWEST z {:.3} spans y {:.3} .. {:.3}", low, ys.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MIN, f64::max));
                for f in &sh.faces {
                    let p: Vec<[f64; 3]> = f.pts.iter().map(|q| q.map(|v| v as f64)).collect();
                    if p.len() < 3 { continue }
                    let (a, b, c) = (p[0], p[1], p[2]);
                    let u = [b[0]-a[0], b[1]-a[1], b[2]-a[2]];
                    let v = [c[0]-a[0], c[1]-a[1], c[2]-a[2]];
                    let n = [u[1]*v[2]-u[2]*v[1], u[2]*v[0]-u[0]*v[2], u[0]*v[1]-u[1]*v[0]];
                    let l = (n[0]*n[0]+n[1]*n[1]+n[2]*n[2]).sqrt();
                    if l < 1e-9 { continue }
                    let n = n.map(|x| x / l);
                    let size = p.iter().map(|q| ((q[0]-a[0]).powi(2)+(q[1]-a[1]).powi(2)+(q[2]-a[2]).powi(2)).sqrt()).fold(0.0, f64::max);
                    if n.iter().all(|x| x.abs() < 0.98) && size > 0.5 {
                        println!("SLANTED n {:?} size {:.2} pts {} glass {} first {:?}", n.map(|x| (x*100.0).round()/100.0), size, p.len(), f.glass, p.iter().take(4).map(|q| q.map(|x| (x*100.0).round()/100.0)).collect::<Vec<_>>());
                    }
                }
                println!("DEPTHS {:?}", at.iter().map(|(y, (w, n))| (*y, (w * 100.0).round() / 100.0, *n)).collect::<Vec<_>>());
            }
        }
        println!("FAMILY {:?} category {:?}, {} types, shape {:?}", fam.name, fam.category, fam.types.len(), made.shape.as_ref().map(|s| (s.faces.len(), s.lo, s.hi)));
        for (t, params) in fam.types.iter() {
            let len = |names: &[&str]| params.iter().find(|(n, _)| names.iter().any(|x| n.eq_ignore_ascii_case(x))).map(|(_, v)| (v.clone(), crate::orig::family_len(v, crate::units::UnitSys::Imperial)));
            println!("   {t}: width {:?} height {:?} rough {:?} x {:?}", len(&["Width"]), len(&["Height"]), len(&["Rough Width"]), len(&["Rough Height"]));
        }
    }
}

#[test]
fn family_sizes_with_the_unit_given_twice() {
    use crate::units::UnitSys::Imperial;
    let close = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-9);
    assert!(close(crate::orig::family_len("36\" &quot;", Imperial), 3.0));
    assert!(close(crate::orig::family_len("150 mm mm", Imperial), 150.0 / 304.8));
    assert!(close(crate::orig::family_len("4' - 8 1/2\"", Imperial), 4.0 + 8.5 / 12.0));
    assert!(close(crate::orig::family_len("762.00 mm", Imperial), 762.0 / 304.8));
}

/// A door family's shape fitted to its other sizes matches the shapes a project of the original
/// keeps for those sizes (measured in the residence sample: the opening plus the same trim
/// all round). Skipped where the sample families are not.
#[test]
fn door_family_fitted_to_its_sizes() {
    let file = std::path::Path::new("handoff/samples/doors-windows/Door-Interior-Single-2_Panel-Wood.rfa");
    if !file.exists() {
        return;
    }
    let (f, _) = crate::orig::read_all(file).unwrap();
    let fam = f.family.unwrap();
    let shape = crate::rvt_family::family_shape(file).unwrap().shape.unwrap();
    let (w0, h0, z0) = crate::orig::opening_fit(&fam, &shape, Kind::Door, crate::units::UnitSys::Imperial).expect("the saved size");
    assert!((w0 - 28.0 / 12.0).abs() < 1e-6 && (h0 - 7.0).abs() < 1e-6 && z0 == 0.0, "{w0} {h0} {z0}");
    // (width, height) -> half the width and the top of the project's shape for that size
    for ((w, h), (half, top)) in [((32.0, 96.0), (1.563, 8.229)), ((36.0, 96.0), (1.729, 8.229)), ((28.0, 84.0), (1.396, 7.229))] {
        let (faces, wall, plan) = crate::orig::reshape_opening(&shape, Kind::Door, w0, h0, z0, w / 12.0, h / 12.0);
        // the swing in its plan: round, as wide as the door, from the hinge to the far side
        let arc = plan.iter().find(|k| k.pts.len() > 2).expect("the swing");
        let r = |p: &[f64; 2], c: [f64; 2]| ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt();
        let (a, b) = (arc.pts[0], *arc.pts.last().unwrap());
        let (end, open) = if a[1] < b[1] { (a, b) } else { (b, a) };
        let c = [open[0], end[1]];
        assert!((r(&end, c) - w / 12.0).abs() < 0.003 && arc.pts.iter().all(|p| (r(p, c) - w / 12.0).abs() < 0.003), "{w}: {:?}", arc.pts);
        // the trim keeps its shape: its outer edge stands straight across, at the project's width
        let trim: Vec<&[f64; 2]> = plan.iter().filter(|k| k.pts.len() == 2).flat_map(|k| k.pts.iter()).filter(|p| p[0].abs() > half - 0.01).collect();
        assert!(!trim.is_empty() && trim.iter().all(|p| (p[0].abs() - half).abs() < 0.003), "{w}: {trim:?}");
        let wall = wall.expect("the wall it was made in");
        assert!((wall[0] + 0.198).abs() < 0.005 && (wall[1] - 0.177).abs() < 0.005, "{wall:?}");
        let pts = || faces.iter().flat_map(|f| f.pts.iter());
        let x = pts().map(|p| (p[0] as f64).abs()).fold(0.0, f64::max);
        let z = pts().map(|p| p[2] as f64).fold(0.0, f64::max);
        assert!((x - half).abs() < 0.002 && (z - top).abs() < 0.002, "{w} x {h}: {x} {z}");
    }
    // the family's types come in with their rough openings and their fitted shapes
    let mut d = Doc::sample();
    let (n, kind) = crate::orig::add_family_with(&mut d, &fam, Some(&shape));
    assert_eq!((n, kind), (3, Kind::Door));
    let t = d.types.iter().find(|t| t.name.ends_with("32\" x 96\"")).unwrap();
    assert!((t.w - 34.0 / 12.0).abs() < 1e-6 && (t.h - 97.0 / 12.0).abs() < 1e-6);
    let wall = d.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().clone();
    let mut e = d.make(Kind::Door, wall.level, Some(&t.name.clone()));
    e.host = Some(wall.id);
    e.pts = vec![p2(4.0, 0.0)];
    assert!(e.shape.is_some(), "a door placed with the type shows its shape");
    let a = d.shape_faces(&e).unwrap();
    // in a plan it shows the family's own lines: its swing reaches out of the wall on one side
    let reach = |d: &Doc, e: &Element| {
        let (c, _, n, _) = d.hosted_frame(e).unwrap();
        let across: Vec<f64> = d.plan_marks(e).unwrap().0.iter().flat_map(|k| k.pts.clone()).map(|p| (p[0] - c.x) * n.x + (p[1] - c.y) * n.y).collect();
        (across.iter().cloned().fold(f64::MAX, f64::min), across.iter().cloned().fold(f64::MIN, f64::max))
    };
    let (lo, hi) = reach(&d, &e);
    assert!(hi > 2.5 && lo > -0.8, "{lo} {hi}");
    // its frame is drawn one way at the coarse and medium levels and in more detail at the fine
    let marks = d.plan_marks(&e).unwrap().0;
    let at = |l: u8| marks.iter().filter(|k| k.shows_at(l)).count();
    assert!(at(0) == at(1) && at(0) < at(2) && at(2) < marks.len(), "{} {} {} of {}", at(0), at(1), at(2), marks.len());
    e.flip2 = true;
    let b = d.shape_faces(&e).unwrap();
    assert!(a[0].0[0] != b[0].0[0], "turned to its other side, the shape is mirrored");
    let (lo, hi) = reach(&d, &e);
    assert!(lo < -2.5 && hi < 0.8, "and so is its plan: {lo} {hi}");
}

#[test]
fn window_family_plan_follows_its_visibility() {
    let file = std::path::Path::new("handoff/samples/doors-windows/Window-Double-Hung.rfa");
    if !file.exists() {
        return;
    }
    let (f, _) = crate::orig::read_all(file).unwrap();
    let fam = f.family.unwrap();
    let shape = crate::rvt_family::family_shape(file).unwrap().shape.unwrap();
    // the family shows its trim only outside plans, as the original's plans of it do: none of
    // its plan lines stand out of the wall it was made in
    let host = shape.host.expect("the wall it was made in");
    let side = |plan: &[Vec<[f32; 3]>], k: f64| plan.iter().filter(|l| l.iter().all(|p| (p[1] as f64 - k) * k.signum() > -0.01)).count();
    assert_eq!((side(&shape.plan, host[0]), side(&shape.plan, host[1])), (0, 0));
    assert_eq!(shape.plan_levels.len(), shape.plan.len());
    // a family that did show it would have it from its shape, on both sides of the wall, cut
    // at the plan's height (the casings) and seen below it (the sill)
    let trim = crate::rvt_family::trim_plan(&shape.faces.iter().collect::<Vec<_>>(), host, crate::rvt_family::PLAN_CUT);
    assert!(side(&trim, host[0]) >= 4 && side(&trim, host[1]) >= 4, "{} {}", side(&trim, host[0]), side(&trim, host[1]));
    assert!(trim.iter().any(|l| l.iter().all(|p| p[1] as f64 > host[1] + 0.1)), "the sill's outer edge");
    // nothing above the cut, such as the head casing
    assert!(trim.iter().flatten().all(|p| p[2] <= 4.0 + 1e-3));
    // placed in a wall thicker than the one it was made in, its trim stands on that wall's faces
    let mut d = Doc::sample();
    crate::orig::add_family_with(&mut d, &fam, Some(&shape));
    let t = d.types.iter().find(|t| t.name.contains("20\" x 36\"")).unwrap().clone();
    assert!((t.w - 20.5 / 12.0).abs() < 1e-3, "each type at its own size: {}", t.w);
    let wall = d.elems.iter().find(|e| e.kind == Kind::Wall).unwrap().clone();
    let mut e = d.make(Kind::Window, wall.level, Some(&t.name));
    e.host = Some(wall.id);
    e.pts = vec![p2(4.0, 0.0)];
    let (_, _, _, hw) = d.hosted_frame(&e).unwrap();
    assert!(hw > 0.3, "a thick wall: {hw}");
    assert!(d.plan_marks(&e).is_some_and(|m| !m.0.is_empty()), "it shows its own plan lines");
    // a plan's cut is measured in its shape as its 3D shape stands, from its sill up: a foot
    // above the lowest point of the window in 3D is a foot above the lowest point of its shape
    let def = &d.shapes.0[&e.shape.as_ref().unwrap().def];
    let low = def.faces.iter().flat_map(|f| f.pts.iter()).map(|p| p[2]).fold(f32::MAX, f32::min);
    let placed_low = d.shape_faces(&e).unwrap().iter().flat_map(|f| f.0.iter()).map(|p| p[2]).fold(f64::MAX, f64::min);
    assert!(placed_low > d.elev(e.level) + 1.0, "the window stands on its sill, above its level: {placed_low}");
    let at = d.cut_in_shape(&e, placed_low + 1.0).unwrap();
    assert!((at - (low + 1.0)).abs() < 1e-3, "{at} {low}");
}

/// For study (BIMCRAFT_STUDY_PLACE = a project file to write): the sample house with the door and
/// window families of the folder BIMCRAFT_STUDY_FAMILIES loaded, its doors and windows turned
/// into theirs, and one more of each family's types along its walls.
#[test]
fn study_place_families() {
    let (Ok(out), Ok(folder)) = (std::env::var("BIMCRAFT_STUDY_PLACE"), std::env::var("BIMCRAFT_STUDY_FAMILIES")) else { return };
    let mut d = Doc::sample();
    let mut names: Vec<(Kind, String)> = vec![];
    let mut files: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|x| x == "rfa")).collect();
    files.sort();
    for path in files {
        let (f, _) = crate::orig::read_all(&path).unwrap();
        let fam = f.family.unwrap();
        let made = crate::rvt_family::family_shape(&path).unwrap_or_default();
        let before = d.types.len();
        let (_, kind) = crate::orig::add_family_with(&mut d, &fam, made.shape.as_ref());
        // (the size the file was saved at, and the last listed, fitted)
        let new = &d.types[before..];
        names.extend(new.first().into_iter().chain(new.last().filter(|_| new.len() > 1)).map(|t| (kind, t.name.clone())));
    }
    if let Ok(only) = std::env::var("BIMCRAFT_STUDY_ONLY") {
        names.retain(|(_, n)| only.split(';').any(|o| n.contains(o)));
    }
    let walls: Vec<Element> = d.elems.iter().filter(|e| e.kind == Kind::Wall).cloned().collect();
    // the house's own doors and windows first, then more along each wall
    let own: Vec<Id> = d.elems.iter().filter(|e| matches!(e.kind, Kind::Door | Kind::Window)).map(|e| e.id).collect();
    d.elems.retain(|e| !own.contains(&e.id));
    let mut at: Vec<f64> = vec![2.5; walls.len()];
    for (i, (kind, name)) in names.iter().enumerate() {
        let k = i % walls.len();
        let w = &walls[k];
        let len = w.pts[0].dist(w.pts[1]);
        let mut e = d.make(*kind, w.level, Some(name));
        let room = e.w + 2.0;
        if at[k] + room > len {
            continue;
        }
        e.host = Some(w.id);
        e.pts = vec![p2(at[k] + e.w * 0.5, 0.0)];
        e.flip2 = i % 3 == 1;
        at[k] += room;
        d.elems.push(e);
    }
    for e in d.elems.iter().filter(|e| matches!(e.kind, Kind::Door | Kind::Window)) {
        if let Some((marks, _)) = d.plan_marks(e) {
            let c = d.hosted_frame(e).unwrap().0;
            let dist = |p: &[f64; 2]| ((p[0] - c.x).powi(2) + (p[1] - c.y).powi(2)).sqrt();
            let reach = marks.iter().flat_map(|k| k.pts.iter()).map(dist).fold(0.0, f64::max);
            let arc = marks.iter().filter(|k| k.pts.len() > 2).map(|k| format!("{:.2}->{:.2}", dist(&k.pts[0]), dist(k.pts.last().unwrap()))).collect::<Vec<_>>();
            println!("MARKS {:55} w {:.2} {} marks, reach {:.2}, arcs from middle {:?} flip {} {}", e.ty, e.w, marks.len(), reach, arc, e.flip, e.flip2);
            let (c, dd, n, hw) = d.hosted_frame(e).unwrap();
            if let Ok(dir) = std::env::var("BIMCRAFT_STUDY_MARKS_OUT") {
                // the lines along (x) and across (y) its wall, with the wall's half thickness
                let rel = |p: &[f64; 2]| { let v = p2(p[0] - c.x, p[1] - c.y); [v.x * dd.x + v.y * dd.y, v.x * n.x + v.y * n.y] };
                let lines: Vec<Vec<[f64; 2]>> = marks.iter().map(|k| k.pts.iter().map(rel).collect()).collect();
                let name: String = e.ty.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
                std::fs::write(format!("{dir}/{name}.json"), serde_json::to_string(&serde_json::json!({"half": hw, "w": e.w, "lines": lines, "levels": marks.iter().map(|k| k.levels).collect::<Vec<_>>()})).unwrap()).unwrap();
            }
            let rel = |p: &[f64; 2]| { let v = p2(p[0] - c.x, p[1] - c.y); (v.x * dd.x + v.y * dd.y, v.x * n.x + v.y * n.y) };
            let ys: Vec<f64> = marks.iter().flat_map(|k| k.pts.iter()).map(|p| rel(p).1).collect();
            println!("      across the wall {:.2}..{:.2} (wall half {:.2}), wall {:?} pts {:?}", ys.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MIN, f64::max), hw, e.shape.as_ref().unwrap().wall, e.pts);
        } else {
            println!("MARKS {:55} none", e.ty);
        }
    }
    for t in d.types.iter().filter(|t| t.name.contains("20\" x 36") || t.name.contains("29\" x 41") || t.name.contains("26\" x 44")) {
        println!("TYPE {:?} w {:.3} h {:.3} d {:.3}", t.name, t.w, t.h, t.d);
    }
    println!("PLACED {}", d.elems.iter().filter(|e| matches!(e.kind, Kind::Door | Kind::Window) && e.shape.is_some()).count());
    std::fs::write(out, serde_json::to_string_pretty(&d).unwrap()).unwrap();
}

/// For study (BIMCRAFT_STUDY_CURVES = a family file): its line elements, with the family they
/// belong to, their view and their fields.
#[test]
fn study_family_curves() {
    let Ok(path) = std::env::var("BIMCRAFT_STUDY_CURVES") else { return };
    let mut classes: std::collections::BTreeMap<String, usize> = Default::default();
    crate::rvt::scan_records(std::path::Path::new(&path), &mut |l, r| {
        if r.header || r.class == 0 {
            return;
        }
        let Some(c) = l.by_index(r.class) else { return };
        *classes.entry(c.name.clone()).or_default() += 1;
        if c.name == "CurveElem" && std::env::var("BIMCRAFT_STUDY_BRIEF").is_ok() {
            let (objs, _) = l.graph(r);
            let Some(e) = objs.first() else { return };
            let cls = |o: &crate::rvt::Obj| l.by_index(o.class).map(|c| c.name.clone()).unwrap_or_default();
            let sketch = objs.iter().any(|o| cls(o) == "SketchMembership");
            let ints: Vec<String> = objs.iter().filter(|o| cls(o) == "ParamValueSetInt").flat_map(|o| match o.get("m_paramSet") { Some(crate::rvt::Val::Rows(rows)) => rows.iter().map(|r| format!("{:?}", r.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>())).collect(), _ => vec![] }).collect();
            let crv = objs.iter().find(|o| cls(o) == "GArc").or_else(|| objs.iter().find(|o| cls(o) == "GLine"));
            let geo = crv.map(|c| {
                let cat = match c.part("m_GInfo", "m_categoryId") { Some(crate::rvt::Val::Int(i)) => *i, _ => 0 };
                let fl = match c.part("m_GInfo", "m_flags") { Some(crate::rvt::Val::Int(i)) => *i, _ => 0 };
                if cls(c) == "GLine" {
                    let (t, o, d) = (c.nums("m_endParams", 2).unwrap_or_default(), c.nums("m_origin", 3).unwrap_or_default(), c.nums("m_dirVec", 3).unwrap_or_default());
                    let a: Vec<f64> = (0..3).map(|k| (100.0 * (o[k] + d[k] * t[0])).round() / 100.0).collect();
                    let b: Vec<f64> = (0..3).map(|k| (100.0 * (o[k] + d[k] * t[1])).round() / 100.0).collect();
                    format!("cat {cat} fl {fl:x} LINE {a:?} -> {b:?}")
                } else {
                    let (t, o, r) = (c.nums("m_endParams", 2).unwrap_or_default(), c.nums("m_center", 3).unwrap_or_default(), c.num("m_radius").unwrap_or(0.0));
                    format!("cat {cat} fl {fl:x} ARC c {:?} r {:.2} t {:.2}..{:.2} x {:?} y {:?}", o.iter().map(|v| (v * 100.0).round() / 100.0).collect::<Vec<_>>(), r, t[0], t[1], c.nums("m_xVec", 3), c.nums("m_yVec", 3))
                }
            });
            let owners: Vec<String> = ["m_ownerDBViewId", "m_famId", "m_assocLevelId"].iter().map(|k| format!("{}={:?}", &k[2..], e.int(k))).collect();
            let others: Vec<String> = objs.iter().skip(1).map(cls).filter(|n| !["ParamValueSetInt", "GeomStepList", "GeomTable", "CellList", "CurveElemDriver", "CurveElemGStep", "PatternHelper", "GLine", "GArc"].contains(&n.as_str())).collect();
            println!("C {} sketch {} {} ints {:?} {} also {:?}", r.id, sketch, owners.join(" "), ints, geo.unwrap_or_default(), others);
            return;
        }
        if std::env::var("BIMCRAFT_STUDY_FORMS").is_ok() && ["ExtrusionElem", "BlendElem", "RevolutionElem", "SweepElem", "SweptBlendElem"].contains(&c.name.as_str()) {
            // each form's own fields and the whole-number values it carries
            let (objs, _) = l.graph(r);
            let Some(e) = objs.first() else { return };
            let cls = |o: &crate::rvt::Obj| l.by_index(o.class).map(|c| c.name.clone()).unwrap_or_default();
            let t = e.vals.iter().filter(|(k, _)| !["m_geomSteps", "m_pGeomTable", "m_constrInfo", "m_cellList", "m_docAccess", "m_svMap"].contains(&k.as_str())).map(|(k, v)| format!("{k}={}", format!("{v:?}").chars().take(60).collect::<String>())).collect::<Vec<_>>().join(" ");
            let ints: Vec<String> = objs.iter().filter(|o| cls(o) == "ParamValueSetInt").flat_map(|o| match o.get("m_paramSet") { Some(crate::rvt::Val::Rows(rows)) => rows.iter().map(|r| format!("{:?}", r.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>())).collect(), _ => vec![] }).collect();
            let kinds: std::collections::BTreeSet<String> = objs.iter().skip(1).map(cls).collect();
            println!("FORM {} {} {}\n   ints {:?}\n   has {:?}", r.id, c.name, t.chars().take(1500).collect::<String>(), ints, kinds);
            return;
        }
        if let Ok(field) = std::env::var("BIMCRAFT_STUDY_FIELD") {
            let (objs, _) = l.graph(r);
            for o in &objs {
                if let Some(v) = o.int(&field) {
                    println!("FIELD {} {} {}", c.name, r.id, v);
                }
            }
            return;
        }
        if c.name == "GElement" && std::env::var("BIMCRAFT_STUDY_GSUM").is_ok() {
            // each cached record: its curves, under which view-direction conditions
            let (objs, _) = l.graph(r);
            let cls = |o: &crate::rvt::Obj| l.by_index(o.class).map(|c| c.name.clone()).unwrap_or_default();
            let mut cond_of: std::collections::HashMap<usize, String> = Default::default();
            let mut stack: Vec<(usize, String)> = vec![(0, String::new())];
            let mut seen = std::collections::HashSet::new();
            let mut out: std::collections::BTreeMap<String, usize> = Default::default();
            while let Some((k, cond)) = stack.pop() {
                let Some(o) = objs.get(k) else { continue };
                if !seen.insert(k) { continue }
                let mut cond = cond;
                for (_, t) in o.links.iter().filter(|(n, _)| n == "m_oConditions") {
                    if let Some(cd) = objs.get(*t) {
                        let d = cd.nums("m_dir", 3).map(|d| d.iter().map(|v| v.round() as i64).collect::<Vec<_>>());
                        cond = format!("{cond}{}:{:?}:{:?} ", cls(cd), cd.int("m_comp"), d);
                    }
                }
                let n = cls(o);
                if n == "GArc" || n == "GLine" {
                    let z: Vec<f64> = if n == "GLine" { let (t, or, d) = (o.nums("m_endParams", 2).unwrap_or_default(), o.nums("m_origin", 3).unwrap_or_default(), o.nums("m_dirVec", 3).unwrap_or_default()); vec![or[2] + d[2] * t[0], or[2] + d[2] * t[1]] } else { vec![o.nums("m_center", 3).map(|c| c[2]).unwrap_or(0.0)] };
                    let flat = z.iter().all(|v| (v - z[0]).abs() < 1e-6);
                    let cat = match o.part("m_GInfo", "m_categoryId") { Some(crate::rvt::Val::Int(i)) => *i, _ => 0 };
                    *out.entry(format!("{n} cat {cat} {} [{}]", if flat { "flat" } else { "upright" }, cond)).or_default() += 1;
                }
                cond_of.insert(k, cond.clone());
                for (name, t) in &o.links {
                    if name != "m_oConditions" { stack.push((*t, cond.clone())); }
                }
            }
            if !out.is_empty() {
                println!("GS {} {:?}", r.id, out);
            }
            return;
        }
        if c.name == "GElement" && std::env::var("BIMCRAFT_STUDY_GREP").ok().is_some_and(|w| w.split(',').any(|x| x == r.id.to_string())) {
            let (objs, _) = l.graph(r);
            let cls = |o: &crate::rvt::Obj| l.by_index(o.class).map(|c| c.name.clone()).unwrap_or_default();
            println!("GREP {} ({} objs)", r.id, objs.len());
            for (i, o) in objs.iter().enumerate() {
                let n = cls(o);
                if ["Edge", "EdgeLoop", "Face", "Plane", "CylSurf", "Geometry"].contains(&n.as_str()) {
                    continue;
                }
                let t = o.vals.iter().map(|(k, v)| format!("{k}={v:?}")).collect::<Vec<_>>().join(" ");
                let links = o.links.iter().map(|(k, v)| format!("{k}->{v}")).collect::<Vec<_>>().join(" ");
                println!("   [{i}] {n}: {} | {}", t.chars().take(330).collect::<String>(), links.chars().take(200).collect::<String>());
            }
            return;
        }
        if let Some(want) = std::env::var("BIMCRAFT_STUDY_REC").ok().filter(|w| w.split(',').any(|x| x == r.id.to_string())) {
            let _ = want;
            let (objs, _) = l.graph(r);
            for (i, o) in objs.iter().enumerate().take(8) {
                let name = l.by_index(o.class).map(|c| c.name.clone()).unwrap_or_default();
                let t = o.vals.iter().filter(|(k, _)| !k.starts_with("m_pParam") && !["m_geomSteps","m_pGeomTable","m_constrInfo","m_cellList","m_docAccess","m_locked","m_moribund","m_dummy","m_createdPhaseId","m_demolishedPhaseId","m_designOptionId","m_unplacedOwnerId"].contains(&k.as_str())).map(|(k, v)| format!("{k}={v:?}")).collect::<Vec<_>>().join(" ");
                println!("   <{i}> {name}: {}", t.chars().take(700).collect::<String>());
            }
            let cls = |o: &crate::rvt::Obj| l.by_index(o.class).map(|c| c.name.clone()).unwrap_or_default();
            let mut count: std::collections::BTreeMap<String, usize> = Default::default();
            for o in &objs {
                *count.entry(cls(o)).or_default() += 1;
            }
            println!("REC {} {} {:?}", r.id, c.name, count);
            for o in objs.iter().filter(|o| matches!(cls(o).as_str(), "Plane" | "VarSketch")) {
                println!("   {}: {}", cls(o), o.vals.iter().map(|(k, v)| format!("{k}={v:?}")).collect::<Vec<_>>().join(" ").chars().take(500).collect::<String>());
            }
            for o in objs.iter().filter(|o| matches!(cls(o).as_str(), "GArc" | "GLine")).take(60) {
                let t = o.vals.iter().filter(|(k, _)| k != "m_GInfo").map(|(k, v)| format!("{k}={v:?}")).collect::<Vec<_>>().join(" ");
                let cat = o.part("m_GInfo", "m_categoryId");
                println!("   {} cat {:?} {}", cls(o), cat, t.chars().take(300).collect::<String>());
            }
            return;
        }
        if c.name == "FamilySymbol" && std::env::var("BIMCRAFT_STUDY_BRIEF").is_ok() {
            if let Some(e) = l.own_fields(r) {
                println!("FS {} fam {:?} {:?}", r.id, e.int("m_familyId"), e.int("m_famId"));
            }
            return;
        }
        if c.name == "Family" && std::env::var("BIMCRAFT_STUDY_BRIEF").is_ok() {
            let (objs, _) = l.graph(r);
            if let Some(e) = objs.first() {
                let name = objs.iter().find_map(|o| o.text("m_name").map(|t| t.to_string()));
                println!("FAM {} inside {:?} name {:?}", r.id, e.int("m_famId"), name);
            }
            return;
        }
        if c.name == "FamilyInstance" && std::env::var("BIMCRAFT_STUDY_BRIEF").is_ok() {
            let (objs, _) = l.graph(r);
            println!("FI {} ({} objs)", r.id, objs.len());
            for (i, o) in objs.iter().enumerate().take(40) {
                let name = l.by_index(o.class).map(|c| c.name.clone()).unwrap_or_default();
                let t = o.vals.iter().map(|(k, v)| format!("{k}={v:?}")).collect::<Vec<_>>().join(" ");
                if t.contains("Nums") || i == 0 || name.contains("Info") || name.contains("Param") {
                    println!("   [{i}] {name}: {}", t.chars().take(900).collect::<String>());
                }
            }
            return;
        }
        if c.name.contains("Curve") || c.name.contains("Symbolic") || c.name.contains("Detail") {
            let (objs, _) = l.graph(r);
            println!("REC {} {} ({} objs)", r.id, c.name, objs.len());
            for (i, o) in objs.iter().enumerate().take(12) {
                let name = l.by_index(o.class).map(|c| c.name.clone()).unwrap_or_default();
                println!("   [{i}] {name}: {:?}", o.vals.iter().map(|(k, v)| format!("{k}={v:?}")).collect::<Vec<_>>().join(" ").chars().take(700).collect::<String>());
            }
        }
    })
    .unwrap();
    println!("CLASSES {classes:?}");
}

/// For study (BIMCRAFT_STUDY_PLANS = a folder of family files): the plan lines each one gives.
#[test]
fn study_family_plans() {
    let Ok(folder) = std::env::var("BIMCRAFT_STUDY_PLANS") else { return };
    let mut files: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|x| x == "rfa")).collect();
    files.sort();
    for path in files {
        let s = crate::rvt_family::family_shape(&path).unwrap().shape.unwrap();
        let pts = || s.plan.iter().flatten();
        let lo = [0, 1].map(|k| pts().map(|p| p[k]).fold(f32::MAX, f32::min));
        let hi = [0, 1].map(|k| pts().map(|p| p[k]).fold(f32::MIN, f32::max));
        let arcs = s.plan.iter().filter(|l| l.len() > 2).count();
        if std::env::var("BIMCRAFT_STUDY_PLAN_LINES").is_ok() {
            for l in &s.plan {
                println!("   {} pts {:?} .. {:?}", l.len(), l[0].map(|v| (v * 100.0).round() / 100.0), l.last().unwrap().map(|v| (v * 100.0).round() / 100.0));
            }
        }
        println!("WALL {:60} block {:?} faces rule {:?}", path.file_name().unwrap().to_string_lossy(), s.host, crate::orig::opening_wall(&crate::rvt_shapes::RvtShape { host: None, ..s.clone() }));
        println!("PLAN {:60} {:3} lines ({arcs} curved), x {:.2}..{:.2} y {:.2}..{:.2}; 3D x {:.2}..{:.2} y {:.2}..{:.2}", path.file_name().unwrap().to_string_lossy(), s.plan.len(), lo[0], hi[0], lo[1], hi[1], s.lo[0], s.hi[0], s.lo[1], s.hi[1]);
    }
}

#[test]
fn family_sizes_in_feet_and_inches() {
    use crate::units::UnitSys;
    for u in [UnitSys::Metric, UnitSys::Imperial] {
        let v = crate::orig::family_len("2' - 2\"", u);
        assert!(v.is_some_and(|v| (v - 26.0 / 12.0).abs() < 1e-9), "{u:?}: {v:?}");
        let v = crate::orig::family_len("2' - 10 1/2\"", u);
        assert!(v.is_some_and(|v| (v - 34.5 / 12.0).abs() < 1e-9), "{u:?}: {v:?}");
    }
}

/// For study (BIMCRAFT_STUDY_FIT = family file; BIMCRAFT_STUDY_FIT_TO = width,height in inches):
/// faces of the fitted shape that reach past the frame and trim.
#[test]
fn study_fit_faces() {
    let (Ok(file), Ok(to)) = (std::env::var("BIMCRAFT_STUDY_FIT"), std::env::var("BIMCRAFT_STUDY_FIT_TO")) else { return };
    let file = std::path::Path::new(&file);
    let (f, _) = crate::orig::read_all(file).unwrap();
    let fam = f.family.unwrap();
    let s = crate::rvt_family::family_shape(file).unwrap().shape.unwrap();
    let kind = if fam.category.contains("Door") { Kind::Door } else { Kind::Window };
    let (w0, h0, z0) = crate::orig::opening_fit(&fam, &s, kind, crate::units::UnitSys::Metric).expect("fit");
    let v: Vec<f64> = to.split(',').map(|x| x.parse::<f64>().unwrap() / 12.0).collect();
    let (faces, _, _) = crate::orig::reshape_opening(&s, kind, w0, h0, z0, v[0], v[1]);
    let limit = s.hi[0].max(-s.lo[0]) + (v[0] - w0) * 0.5 + 0.01;
    println!("FIT w0 {w0:.3} h0 {h0:.3} z0 {z0:.3} -> {:.3} x {:.3}; x limit {limit:.3}", v[0], v[1]);
    for (i, (a, b)) in s.faces.iter().zip(&faces).enumerate() {
        let xs = |f: &crate::model::ShapeFace| f.pts.iter().map(|p| p[0].abs()).fold(0.0f32, f32::max) as f64;
        let span = |f: &[[f32; 3]], k: usize| (f.iter().map(|p| p[k]).fold(f32::MAX, f32::min), f.iter().map(|p| p[k]).fold(f32::MIN, f32::max));
        if xs(b) > limit {
            println!("   face {i}: {} pts; saved x {:?} z {:?} -> x {:?} z {:?}", a.pts.len(), span(&a.pts, 0), span(&a.pts, 2), span(&b.pts, 0), span(&b.pts, 2));
        }
    }
}

/// For study (BIMCRAFT_STUDY_TRIM = family file): the 3D faces that stand out of the wall,
/// grouped by how far across the wall they reach.
#[test]
fn study_trim_faces() {
    let Ok(file) = std::env::var("BIMCRAFT_STUDY_TRIM") else { return };
    let s = crate::rvt_family::family_shape(std::path::Path::new(&file)).unwrap().shape.unwrap();
    println!("HOST {:?} lo {:?} hi {:?} plan {}", s.host, s.lo, s.hi, s.plan.len());
    let [a, b] = s.host.unwrap_or([-0.25, 0.25]);
    for (i, f) in s.faces.iter().enumerate() {
        let span = |k: usize| (f.pts.iter().map(|p| p[k]).fold(f32::MAX, f32::min), f.pts.iter().map(|p| p[k]).fold(f32::MIN, f32::max));
        let (y0, y1) = span(1);
        if (y0 as f64) < a - 0.01 || (y1 as f64) > b + 0.01 {
            let r = |v: (f32, f32)| ((v.0 * 100.0).round() / 100.0, (v.1 * 100.0).round() / 100.0);
            println!("  face {i}: x {:?} y {:?} z {:?} glass {}", r(span(0)), r(span(1)), r(span(2)), f.glass);
        }
    }
    for l in &s.plan {
        let r: Vec<_> = l.iter().map(|p| [(p[0] * 100.0).round() / 100.0, (p[1] * 100.0).round() / 100.0]).collect();
        println!("  PLAN {:?}", r);
    }
}

/// For study (BIMCRAFT_STUDY_LEVELS = a folder of family files): how many plan lines each family
/// has at each detail level.
#[test]
fn study_plan_levels() {
    let Ok(dir) = std::env::var("BIMCRAFT_STUDY_LEVELS") else { return };
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "rfa")).collect();
    files.sort();
    for f in files {
        let Ok(s) = crate::rvt_family::family_shape(&f) else { continue };
        let Some(s) = s.shape else { continue };
        let at = |d: u8| s.plan_levels.iter().filter(|l| **l == 0 || *l & (1 << d) != 0).count();
        let mut by: std::collections::BTreeMap<u8, usize> = Default::default();
        for l in &s.plan_levels {
            *by.entry(*l).or_default() += 1;
        }
        println!("LEVELS {:60} coarse {:3} medium {:3} fine {:3} {:?}", f.file_name().unwrap().to_string_lossy(), at(0), at(1), at(2), by);
    }
}

/// For study (BIMCRAFT_STUDY_PROJ_LINES = a project of the original): how many records of each
/// kind that a family's plan lines are made of the project keeps, and which families own them.
#[test]
fn study_project_lines() {
    let Ok(file) = std::env::var("BIMCRAFT_STUDY_PROJ_LINES") else { return };
    let mut count: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
    let mut fams: std::collections::BTreeMap<i64, usize> = Default::default();
    let _ = crate::rvt::scan_records(std::path::Path::new(&file), &mut |l, r| {
        if r.header || r.class == 0 {
            return;
        }
        let Some(c) = l.by_index(r.class) else { return };
        let name = c.name.as_str();
        if !matches!(name, "CurveElem" | "FilledRegion" | "SymbolicCurve" | "Family" | "FamilySymbol" | "ExtrusionElem" | "SweepElem" | "FamilyDocument" | "SketchPlane" | "Sketch") {
            return;
        }
        let e = l.own_fields(r);
        let fam = e.as_ref().and_then(|e| e.int("m_famId")).unwrap_or(-1);
        let n = count.entry(name.to_string()).or_default();
        n.0 += 1;
        if fam > 0 {
            n.1 += 1;
            if name == "CurveElem" {
                *fams.entry(fam).or_default() += 1;
            }
        }
    });
    for (k, (n, f)) in &count {
        println!("RECORDS {k}: {n}, in a family {f}");
    }
    println!("CURVES BY FAMILY: {} families; {:?}", fams.len(), fams.iter().take(20).collect::<Vec<_>>());
}

/// For study (BIMCRAFT_STUDY_PROJ_PLAN = a project of the original): the lines each door and
/// window type's own record keeps for looking down at it. Writes them, with the element's
/// size, as JSON to BIMCRAFT_STUDY_OUT when set.
#[test]
fn study_project_plan_lines() {
    let Ok(file) = std::env::var("BIMCRAFT_STUDY_PROJ_PLAN") else { return };
    let path = std::path::Path::new(&file);
    let (f, extras) = crate::orig::read_all(path).unwrap();
    let (d, _) = crate::orig::to_doc_with(&f, "Study", &extras);
    let mut types: std::collections::BTreeMap<u64, (String, String, f64, f64, Kind)> = Default::default();
    for e in d.elems.iter().filter(|e| matches!(e.kind, Kind::Door | Kind::Window)) {
        if let Some(u) = &e.shape {
            types.entry(u.def).or_insert((e.family.clone(), e.ty.clone(), e.w, d.elems.iter().find(|w| Some(w.id) == e.host).map_or(0.0, |w| w.w), e.kind));
        }
    }
    let wanted: std::collections::HashSet<i64> = types.keys().map(|k| *k as i64).collect();
    let mut found: std::collections::HashMap<i64, (Vec<Vec<[f64; 3]>>, Vec<Vec<[f64; 3]>>)> = Default::default();
    let _ = crate::rvt::scan_records(path, &mut |l, r| {
        if !r.header && r.class != 0 && r.class == l.number("GElement") && wanted.contains(&r.id) {
            found.insert(r.id, crate::rvt_family::plan_lines(l, r, None));
        }
    });
    let mut out = vec![];
    for (k, (fam, ty, w, wall, kind)) in &types {
        let (down, any) = found.get(&(*k as i64)).cloned().unwrap_or_default();
        println!("TYPE {k} {kind:?} {fam} | {ty} | w {w:.3} wall {wall:.3}: down {} anywhere {} found {}", down.len(), any.len(), found.contains_key(&(*k as i64)));
        out.push(serde_json::json!({"family": fam, "type": ty, "w": w, "wall": wall, "down": down, "any": any}));
    }
    if let Ok(o) = std::env::var("BIMCRAFT_STUDY_OUT") {
        std::fs::write(o, serde_json::to_string(&out).unwrap()).unwrap();
    }
}

/// For study (BIMCRAFT_STUDY_CONDS = a project, BIMCRAFT_STUDY_SYMBOL = a type's record): the
/// conditions the lines in that type's record of what to draw stand under, with how many.
#[test]
fn study_symbol_conditions() {
    let (Ok(file), Ok(sym)) = (std::env::var("BIMCRAFT_STUDY_CONDS"), std::env::var("BIMCRAFT_STUDY_SYMBOL")) else { return };
    let sym: i64 = sym.parse().unwrap();
    let _ = crate::rvt::scan_records(std::path::Path::new(&file), &mut |l, r| {
        if r.header || r.class == 0 || r.id != sym || r.class != l.number("GElement") {
            return;
        }
        let (objs, _) = l.graph(r);
        let name = |c: u16| l.by_index(c).map(|c| c.name.clone()).unwrap_or_default();
        // each object's conditions, described
        let cond = |o: &crate::rvt::Obj| -> String {
            o.links.iter().filter(|(n, _)| n == "m_oConditions").filter_map(|(_, t)| objs.get(*t)).map(|c| format!("{}{:?}{:?}{:?}", name(c.class), c.int("m_comp"), c.nums("m_dir", 3), c.int("m_detailLevel"))).collect::<Vec<_>>().join("+")
        };
        // walk down, carrying the conditions seen on the way
        let mut tally: std::collections::BTreeMap<String, usize> = Default::default();
        let mut stack = vec![(0usize, String::new())];
        let mut seen = std::collections::HashSet::new();
        while let Some((k, path)) = stack.pop() {
            let Some(o) = objs.get(k) else { continue };
            if !seen.insert(k) {
                continue;
            }
            let c = cond(o);
            let path = if c.is_empty() { path } else { format!("{path} / {c}") };
            let n = name(o.class);
            if n == "GLine" || n == "GArc" {
                *tally.entry(format!("{n} under [{path}]")).or_default() += 1;
                if std::env::var("BIMCRAFT_STUDY_PTS").is_ok_and(|w| path.contains(&w)) {
                    let pts = o.nums("m_origin", 3).or(o.nums("m_center", 3)).map(|v| v.iter().map(|x| (x * 100.0).round() / 100.0).collect::<Vec<_>>());
                    println!("LINE {n} {pts:?} dir {:?} t {:?} r {:?} [{path}]", o.nums("m_dirVec", 3).map(|v| v.iter().map(|x| (x * 100.0).round() / 100.0).collect::<Vec<_>>()), o.nums("m_endParams", 2), o.num("m_radius"));
                }
            }
            if !c.is_empty() && std::env::var("BIMCRAFT_STUDY_PTS").is_ok() {
                for cd in o.links.iter().filter(|(n, _)| n == "m_oConditions").filter_map(|(_, t)| objs.get(*t)) {
                    if name(cd.class) != "GConditionDir" {
                        println!("CONDOBJ {} {:?}", name(cd.class), cd.vals);
                    }
                }
            }
            for (ln, t) in &o.links {
                if ln != "m_oConditions" {
                    stack.push((*t, path.clone()));
                }
            }
        }
        for (k, n) in tally {
            println!("COND {n:4} {k}");
        }
        for o in objs.iter().take(1) {
            println!("FIELDS {:?}", o.vals.iter().map(|f| f.0.clone()).collect::<Vec<_>>());
        }
    });
}

/// For study (BIMCRAFT_STUDY_PLACED_MARKS = a project, BIMCRAFT_STUDY_OUT = a JSON file): the
/// plan marks of each door and window where they stand, and the walls of the same level.
#[test]
fn study_placed_marks() {
    let (Ok(file), Ok(out)) = (std::env::var("BIMCRAFT_STUDY_PLACED_MARKS"), std::env::var("BIMCRAFT_STUDY_OUT")) else { return };
    let (f, extras) = crate::orig::read_all(std::path::Path::new(&file)).unwrap();
    let (d, _) = crate::orig::to_doc_with(&f, "Study", &extras);
    let level = d.elems.iter().filter(|e| e.kind == Kind::Door).map(|e| e.level).next().unwrap();
    let mut items = vec![];
    let (mut own, mut kept) = (0, 0);
    for e in d.elems.iter().filter(|e| e.level == level && matches!(e.kind, Kind::Door | Kind::Window)) {
        let cut = std::env::var("BIMCRAFT_STUDY_CUT").ok().and_then(|c| c.parse::<f64>().ok()).map(|c| d.elev(level) + c);
        let marks = d.plan_marks_at(e, cut).map(|m| m.0).unwrap_or_default();
        if marks.is_empty() { own += 1 } else { kept += 1 }
        items.push(serde_json::json!({"kind": format!("{:?}", e.kind), "fam": e.family, "marks": marks.iter().map(|k| k.pts.clone()).collect::<Vec<_>>()}));
    }
    let walls: Vec<_> = d.elems.iter().filter(|e| e.level == level && e.kind == Kind::Wall && e.pts.len() >= 2).map(|e| serde_json::json!({"a": [e.pts[0].x, e.pts[0].y], "b": [e.pts[1].x, e.pts[1].y], "w": e.w})).collect();
    println!("MARKS from the file {kept}, BIMCraft's own {own}");
    std::fs::write(out, serde_json::to_string(&serde_json::json!({"items": items, "walls": walls})).unwrap()).unwrap();
}

/// Doors and windows of a project of the original draw the plan lines the project keeps for
/// their types: a swing that reaches out of the wall for a door, lines within the wall for a
/// window; a type that keeps none (the sample sliding doors) keeps BIMCraft's own symbol.
#[test]
fn project_doors_and_windows_show_their_kept_plan_lines() {
    let file = std::path::Path::new("handoff/samples/Pacific Continental Residence Sample.rvt");
    if !file.exists() {
        return;
    }
    let (f, extras) = crate::orig::read_all(file).unwrap();
    let (d, _) = crate::orig::to_doc_with(&f, "Study", &extras);
    // each plan keeps its own cut height (most at the usual 4'-0")
    let cut_of = |name: &str| d.views.iter().find(|v| v.name == name).and_then(|v| v.cut);
    assert_eq!(cut_of("Level 01  (El Cabrillo)"), Some(4.0));
    assert_eq!(cut_of("WV_Level 01"), Some(5.0));
    assert_eq!(cut_of("Level 01  (All) - Foundation"), Some(1.0));
    // and the rest of its view range: top, bottom and view depth above its level, some with
    // no limit
    let range_of = |name: &str| d.views.iter().find(|v| v.name == name).and_then(|v| v.range);
    assert_eq!(range_of("Level 01  (El Cabrillo)"), Some([7.5, 0.0, 0.0]));
    assert_eq!(range_of("Level 01  (All) - Foundation"), Some([2.0, -1.0, -6.0]));
    assert_eq!(range_of("Site (El Cabrillo)"), Some([200.0, -crate::model::UNLIMITED, -crate::model::UNLIMITED]));
    // a door's frame is cut at the plan's height; a plan cut above the whole door still shows it
    let door = d.elems.iter().find(|e| e.kind == Kind::Door && !e.family.contains("Sliding") && d.plan_marks(e).is_some()).unwrap();
    let base = d.elev(door.level);
    let own = d.shapes.0[&door.shape.as_ref().unwrap().def].plan.len();
    for cut in [1.0, 4.0, 5.0, 200.0] {
        let n = d.plan_marks_at(door, Some(base + cut)).unwrap().0.len();
        assert!(n > own + 2, "cut at {cut}: {n} lines, {own} kept by its type");
    }
    let (mut doors, mut windows, mut sliding) = (0, 0, 0);
    for e in d.elems.iter().filter(|e| matches!(e.kind, Kind::Door | Kind::Window)) {
        let marks = d.plan_marks(e).map(|m| m.0).unwrap_or_default();
        if e.family.contains("Sliding") {
            assert!(marks.is_empty(), "{}", e.family);
            sliding += 1;
            continue;
        }
        if marks.is_empty() {
            continue;
        }
        // (how far each line reaches from the middle of the wall)
        let wall = d.elems.iter().find(|w| Some(w.id) == e.host).map_or(1.0, |w| w.w);
        let (c, dir, _, _) = d.hosted_frame(e).unwrap();
        let off = |p: &[f64; 2]| (p2(p[0], p[1]) - c).dot(dir.perp()).abs();
        let reach = marks.iter().flat_map(|k| k.pts.iter()).map(off).fold(0.0, f64::max);
        if e.kind == Kind::Door {
            assert!(reach > wall * 0.5 + 1.0, "{} {reach}", e.family);
            doors += 1;
        } else {
            assert!(reach < wall * 0.5 + 0.05 && marks.len() >= 10, "{} {reach} {}", e.family, marks.len());
            windows += 1;
        }
    }
    assert!(doors >= 20 && windows >= 20 && sliding >= 2, "{doors} {windows} {sliding}");
}

#[test]
fn study_family_faces() {
    // study: the faces of a family's shape inside a box (BIMCRAFT_STUDY_BOX = x0,x1,z0,z1)
    let Ok(f) = std::env::var("BIMCRAFT_STUDY_FACES") else { return };
    let b: Vec<f32> = std::env::var("BIMCRAFT_STUDY_BOX").unwrap_or("-9,9,-9,99".into()).split(',').map(|v| v.parse().unwrap()).collect();
    let s = crate::rvt_family::family_shape(std::path::Path::new(&f)).unwrap().shape.unwrap();
    println!("FACES {} box {:.2?} {:.2?}", s.faces.len(), s.lo, s.hi);
    for (i, f) in s.faces.iter().enumerate() {
        let lo = f.pts.iter().fold([f32::MAX; 3], |m, p| [m[0].min(p[0]), m[1].min(p[1]), m[2].min(p[2])]);
        let hi = f.pts.iter().fold([f32::MIN; 3], |m, p| [m[0].max(p[0]), m[1].max(p[1]), m[2].max(p[2])]);
        if lo[0] >= b[0] && hi[0] <= b[1] && lo[2] >= b[2] && hi[2] <= b[3] {
            println!("F {i} glass {} mat {} lo {:.2?} hi {:.2?} pts {}", f.glass, f.mat, lo, hi, f.pts.len());
        }
    }
}

#[test]
fn door_panels_side_by_side_on_one_face_both_show() {
    // the 2-panel door keeps the fronts of both its panels as one face of two outlines, one
    // above the other: each is an area of its own, not the lower a hole in the upper
    let f = std::path::Path::new("handoff/samples/doors-windows/Door-Interior-Single-2_Panel-Wood.rfa");
    if !f.exists() {
        return;
    }
    let s = crate::rvt_family::family_shape(f).unwrap().shape.unwrap();
    let panel = |z0: f32, z1: f32| {
        s.faces.iter().any(|f| {
            let y = f.pts[0][1];
            let flat = f.pts.iter().all(|p| (p[1] - y).abs() < 1e-3) && (0.09..0.15).contains(&y);
            let zs = f.pts.iter().map(|p| p[2]);
            flat && f.pts.len() == 4 && (zs.clone().fold(f32::MAX, f32::min) - z0).abs() < 0.02 && (zs.fold(f32::MIN, f32::max) - z1).abs() < 0.02
        })
    };
    assert!(panel(0.76, 2.69), "the lower panel's front");
    assert!(panel(3.31, 6.61), "the upper panel's front");
}

#[test]
fn study_view_records() {
    // study: the classes whose names match BIMCRAFT_STUDY_VIEWCLS (a word), counted; with
    // BIMCRAFT_STUDY_VIEWDUMP = a class name, each record's own fields
    let Ok(file) = std::env::var("BIMCRAFT_STUDY_VIEWS") else { return };
    let word = std::env::var("BIMCRAFT_STUDY_VIEWCLS").unwrap_or("View".into());
    let dump = std::env::var("BIMCRAFT_STUDY_VIEWDUMP").ok();
    let mut count: std::collections::BTreeMap<String, usize> = Default::default();
    let _ = crate::rvt::scan_records(std::path::Path::new(&file), &mut |l, r| {
        if r.header || r.class == 0 {
            return;
        }
        let Some(c) = l.by_index(r.class) else { return };
        if word.split(',').any(|w| c.name.contains(w)) {
            *count.entry(c.name.clone()).or_default() += 1;
        }
        if dump.as_deref() == Some(c.name.as_str()) {
            let (objs, _) = l.graph(r);
            println!("REC {} {} ({} objs)", r.id, c.name, objs.len());
            for (i, o) in objs.iter().enumerate() {
                let n = l.by_index(o.class).map(|c| c.name.clone()).unwrap_or_default();
                let t = o.vals.iter().map(|(k, v)| format!("{k}={v:?}")).collect::<Vec<_>>().join(" ");
                println!("   [{i}] {n}: {}", t.chars().take(4000).collect::<String>());
            }
        }
    });
    for (k, n) in &count {
        println!("CLASS {k}: {n}");
    }
}

/// For study (BIMCRAFT_STUDY_CUTS = a project): each plan's cut height, and how many door
/// frame lines its doors give at it.
#[test]
fn study_plan_cuts() {
    let Ok(file) = std::env::var("BIMCRAFT_STUDY_CUTS") else { return };
    let (f, extras) = crate::orig::read_all(std::path::Path::new(&file)).unwrap();
    let (d, _) = crate::orig::to_doc_with(&f, "Study", &extras);
    for v in d.views.iter().filter(|v| matches!(v.kind, crate::model::ViewKind::Plan | crate::model::ViewKind::Ceiling)) {
        let cut = d.elev(v.level) + v.cut.unwrap_or(crate::model::PLAN_CUT);
        let lines: usize = d.elems.iter().filter(|e| e.level == v.level && matches!(e.kind, Kind::Door | Kind::Window)).filter_map(|e| d.plan_marks_at(e, Some(cut))).map(|m| m.0.len()).sum();
        println!("PLAN {:?} {:40} level {:.2} cut {:?} range {:?} marks {}", v.kind, v.name, d.elev(v.level), v.cut, v.range, lines);
    }
}

#[test]
fn ceiling_plans_look_up_from_their_cut() {
    // a ceiling plan is cut above the doors: the wall runs on over them, and a wall lower than
    // its cut is not shown; the floor plan of the same level opens the wall at each door
    let mut d = Doc::sample();
    let door = d.elems.iter().find(|e| e.kind == Kind::Door).unwrap().clone();
    let level = door.level;
    let plan = d.views.iter().find(|v| v.kind == ViewKind::Plan && v.level == level).unwrap().clone();
    let ceiling = d.views.iter().find(|v| v.kind == ViewKind::Ceiling && v.level == level).unwrap().clone();
    let has = |d: &Doc, v: &View, id: Id| view_prims(d, v, &Hide::default()).iter().any(|p| p.id == id);
    assert!(has(&d, &plan, door.id), "the floor plan shows the door");
    assert!(!has(&d, &ceiling, door.id), "the ceiling plan does not");
    let mut low = d.make(Kind::Wall, level, None);
    low.pts = vec![p2(-40.0, -40.0), p2(-30.0, -40.0)];
    low.h = 3.0;
    low.top = None;
    let id = low.id;
    d.elems.push(low);
    assert!(has(&d, &plan, id) && !has(&d, &ceiling, id), "a low wall shows only in the floor plan");
    // a ceiling plan cut lower than the door's head shows it again
    let mut lower = ceiling.clone();
    lower.cut = Some(door.h * 0.5);
    assert!(has(&d, &lower, door.id));
}

#[test]
fn close_project_shows_the_home_screen() {
    use crate::app::{App, Dlg, CLOSE};
    use crate::model::Doc;
    let ctx = egui::Context::default();
    let mut app = App::with(Doc::sample(), Some("none.png".into()));
    // with changes, it asks first; Cancel keeps the project
    app.dirty = true;
    app.cmd("close_project", &ctx);
    assert!(app.dlg == Dlg::Discard(CLOSE) && !app.home);
    // "Don't Save": the home screen, with an empty project behind it
    app.run_file_action(CLOSE);
    assert!(app.home && !app.dirty && app.dlg == Dlg::None);
    // only what starts or opens a project works there
    let walls = app.doc.elems.len();
    app.cmd("wall", &ctx);
    app.cmd("save", &ctx);
    assert!(app.home && app.doc.elems.len() == walls && app.tool == crate::app::Tool::Select);
    app.cmd("open_sample", &ctx);
    assert!(!app.home && !app.doc.elems.is_empty());
    // the home screen draws, with and without projects in its list
    app.run_file_action(CLOSE);
    app.kit.opts.recent = vec!["/no/such/folder/Gone.bimcraft".into()];
    for _ in 0..2 {
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| app.home_screen(ui));
        app.kit.opts.recent.clear();
    }
    assert!(app.home);
    // each project's picture has a file of its own, in the program's own folder
    let (a, b) = (crate::home::pic_path(std::path::Path::new("/a/One.bimcraft")), crate::home::pic_path(std::path::Path::new("/a/Two.rvt")));
    if let (Some(a), Some(b)) = (a, b) {
        assert!(a != b && a.parent() == b.parent() && a.parent().is_some_and(|d| d.ends_with("pictures")));
    }
}
