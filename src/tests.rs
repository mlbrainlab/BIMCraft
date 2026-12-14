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
        // a project made this way saves and reopens as an Atrium project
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
        assert!(cover.placed.iter().any(|p| d.views.iter().any(|v| v.id == p.view && v.sheet_list)));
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
        if std::env::var("ATRIUM_SHOW").is_ok() {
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
        assert!(count(Kind::Room) > 100 && d.elems.iter().any(|e| e.kind == Kind::Room && e.text == "Live/Work Unit"));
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
        let shaped = |k: Kind| d.elems.iter().filter(|e| e.kind == k && e.shape.is_some()).count();
        assert!(shaped(Kind::Door) > 100 && shaped(Kind::Window) > 100 && shaped(Kind::Furniture) > 1000 && shaped(Kind::Roof) > 10 && shaped(Kind::Floor) > 100, "{} doors, {} windows, {} furniture, {} roofs, {} floors with a shape", shaped(Kind::Door), shaped(Kind::Window), shaped(Kind::Furniture), shaped(Kind::Roof), shaped(Kind::Floor));
        // stairs, railings, wall trims, curtain panels and mullions come in by their true shapes
        let named = |k: Kind, ty: &str| d.elems.iter().filter(|e| e.kind == k && e.ty == ty && e.shape.is_some()).count();
        let got = [named(Kind::Stair, "Stair Run"), named(Kind::Stair, "Stair Landing"), named(Kind::Railing, "Railing"), named(Kind::Generic, "Curtain Panel"), named(Kind::Generic, "Curtain Wall Mullion"), named(Kind::Generic, "Wall Sweep")];
        assert!(got[0] > 30 && got[1] > 10 && got[2] > 100 && got[3] > 100 && got[4] > 100 && got[5] > 100, "runs, landings, railings, panels, mullions, trims: {:?}", got);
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
            println!("schedule {:?}: {} rows, columns {:?}, first row {:?}", v.name, rows.len(), head, rows.first());
            assert!(head.len() == v.sched_cols.len() && rows.iter().all(|r| r.len() == head.len()));
        }
        assert!(lists.len() >= 15, "{} schedules", lists.len());
        let doors = lists.iter().find(|v| v.name == "Door Schedule").expect("the door schedule");
        let (head, rows) = d.schedule(doors);
        assert!(head.iter().any(|h| h == "Mark") && head.iter().any(|h| h == "Width") && head.iter().any(|h| h == "Height"), "{:?}", head);
        assert_eq!(rows.len(), count(Kind::Door));
        let width = head.iter().position(|h| h == "Width").unwrap();
        assert!(rows.iter().all(|r| !r[width].is_empty()));
        // (the family's name, which Atrium shows as a door's comment, is not the original's comment)
        let comments = head.iter().position(|h| h == "Comments").unwrap();
        assert!(rows.iter().all(|r| r[comments].is_empty()));
        let lights = lists.iter().find(|v| v.name == "Lighting Fixture Schedule (Iron Bridge Accounting)").expect("a lighting schedule");
        let (head, rows) = d.schedule(lights);
        let (ty, family) = (head.iter().position(|h| h == "Type").unwrap(), head.iter().position(|h| h == "Family").unwrap());
        assert!(rows.iter().any(|r| !r[family].is_empty() && !r[ty].is_empty() && !r[ty].contains(" : ")), "{:?}", rows.first());
        let rooms = lists.iter().find(|v| v.name == "Room Schedule").expect("the room schedule");
        let (head, rows) = d.schedule(rooms);
        assert!(head.iter().any(|h| h == "Name") && rows.len() == count(Kind::Room) && rows.iter().any(|r| r.iter().any(|c| c.ends_with("SF"))), "{:?} {:?}", head, rows.first());
        let levels = lists.iter().find(|v| v.sched_of == "levels").expect("a level schedule");
        assert_eq!(d.schedule(levels).1.len(), d.levels.len());
        // panels are see-through, and the curtain walls they stand in draw none of their own
        let bare = d.elems.iter().filter(|e| e.kind == Kind::CurtainWall && e.bare).count();
        assert!(bare >= 5, "{bare} curtain walls with panels of their own");
        let panel = d.elems.iter().find(|e| e.ty == "Curtain Panel").unwrap();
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
        // a project with shapes saves and reopens as an Atrium project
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
    assert_eq!(crate::app::detail_for_scale(UnitSys::Metric, 50.0), 1);
    assert_eq!(crate::app::detail_for_scale(UnitSys::Metric, 10.0), 2);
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
    assert_eq!(roof_parts(roof).len(), 4);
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

#[test]
fn lengths_format_and_parse() {
    assert_eq!(fmt_len(mm(1200.0), UnitSys::Metric), "1200");
    assert_eq!(fmt_len(10.5417, UnitSys::Imperial), "10' - 6 1/2\"");
    assert!((parse_len("10' 6 1/2\"", UnitSys::Imperial).unwrap() - 10.541666).abs() < 1e-4);
    assert!((parse_len("2.5m", UnitSys::Metric).unwrap() - mm(2500.0)).abs() < 1e-9);
    assert_eq!(crate::app::next_name("Level 2"), "Level 3");
    assert_eq!(crate::app::next_name("A"), "B");
}
