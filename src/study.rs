//! Only for working out what files of the original hold (never part of the program):
//! BIMCRAFT_RVT names files (split by |), BIMCRAFT_CLASS classes, BIMCRAFT_ID elements,
//! BIMCRAFT_MOST how many records are shown.
use crate::rvt::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn files() -> Vec<PathBuf> {
    let list = std::env::var("BIMCRAFT_RVT").unwrap_or_default();
    let mut out = vec![];
    for p in list.split('|').filter(|p| !p.is_empty()).map(PathBuf::from) {
        if p.is_dir() {
            out.extend(std::fs::read_dir(&p).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "rvt" || e == "rte")));
        } else {
            out.push(p);
        }
    }
    out.sort();
    out
}
fn words(n: &str) -> Vec<String> {
    std::env::var(n).unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect()
}
fn most() -> usize {
    std::env::var("BIMCRAFT_MOST").ok().and_then(|n| n.parse().ok()).unwrap_or(3)
}

#[test]
fn study_notes() {
    for f in files() {
        println!("== {}", f.file_name().unwrap().to_string_lossy());
        match read(&f) {
            Ok(r) => r.notes.iter().filter(|n| n.contains("left out")).for_each(|n| println!("   {n}")),
            Err(e) => println!("   {e}"),
        }
    }
}
/// How many records of each class whose name holds one of BIMCRAFT_CLASS.
#[test]
fn study_classes() {
    let want = words("BIMCRAFT_CLASS");
    for f in files() {
        let mut n: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        let _ = scan_records(&f, &mut |l, r| {
            let Some(c) = l.by_index(r.class) else { return };
            if want.is_empty() || want.iter().any(|w| c.name.contains(w)) {
                let e = n.entry(c.name.clone()).or_default();
                e.0 += 1;
                e.1 += l.own_fields(r).is_some_and(|o| o.own(true)) as usize;
            }
        });
        println!("== {}", f.file_name().unwrap().to_string_lossy());
        n.iter().for_each(|(k, v)| println!("   {k}: {} ({} placed)", v.0, v.1));
    }
}
/// Every object of the first records of the classes BIMCRAFT_CLASS, or of BIMCRAFT_ID.
#[test]
fn study_records() {
    let (want, ids) = (words("BIMCRAFT_CLASS"), words("BIMCRAFT_ID"));
    let has = std::env::var("BIMCRAFT_HAS").unwrap_or_default();
    for f in files() {
        println!("== {}", f.file_name().unwrap().to_string_lossy());
        let mut n = 0;
        let _ = scan_records(&f, &mut |l, r| {
            let Some(c) = l.by_index(r.class) else { return };
            if n >= most() || !(want.is_empty() || want.contains(&c.name)) || !(ids.is_empty() || ids.contains(&r.id.to_string())) {
                return;
            }
            let (count, whole, last, lines) = record_graph(l.classes, r);
            if !has.is_empty() && !lines.iter().any(|l| l.contains(&has)) {
                return;
            }
            n += 1;
            println!("-- {} {} ({count} objects, whole: {whole}, last {last})", c.name, r.id);
            lines.iter().enumerate().for_each(|(i, l)| println!("   #{i} {}", l.chars().take(900).collect::<String>()));
        });
    }
}
/// The numbered values kept with the elements BIMCRAFT_ID, and some of their facts.
#[test]
fn study_values() {
    let ids = words("BIMCRAFT_ID");
    for f in files() {
        let _ = scan_records(&f, &mut |l, r| {
            if !ids.contains(&r.id.to_string()) || !l.by_index(r.class).is_some_and(|c| c.name != "GElement") {
                return;
            }
            let (objs, _) = l.graph(r);
            println!("{} {:?} flipped {} {:?}", r.id, l.by_index(r.class).map(|c| &c.name), objs[0].flag("m_isFlipped"), crate::rvt_parts::texts(&objs[0], &objs));
        });
    }
}
/// Which records of a file hold a shape: the class of the element, its size and faces.
#[test]
fn study_shapes() {
    for f in files() {
        println!("== {}", f.file_name().unwrap().to_string_lossy());
        let mut names: BTreeMap<i64, String> = BTreeMap::new();
        let _ = scan_records(&f, &mut |l, r| {
            if let Some(c) = l.by_index(r.class).filter(|c| c.name != "GElement") {
                let own = l.own_fields(r);
                let more = own.as_ref().map(|o| format!(" own {} fam {:?} sym {:?} cat {:?}", o.own(true), o.int("m_famId"), o.int("m_symbolId"), o.int("m_categoryId"))).unwrap_or_default();
                names.insert(r.id, format!("{}{}", c.name, more));
            }
        });
        let Ok(s) = crate::rvt_shapes::read_shapes(&f, names.keys().copied().collect()) else { continue };
        let mut found: Vec<_> = s.found.iter().collect();
        found.sort_by_key(|x| *x.0);
        for (id, sh) in found.iter().take(most().max(40)) {
            println!("   {id} {}: {} faces, {:.2?} to {:.2?}", names.get(id).map(|s| s.as_str()).unwrap_or("?"), sh.faces.len(), sh.lo, sh.hi);
        }
        println!("   {} shapes; {:?}", found.len(), s.stats);
    }
}
/// The marks on the solids kept with each kind of element of a file.
#[test]
fn study_marks() {
    for f in files() {
        println!("== {}", f.file_name().unwrap().to_string_lossy());
        let mut names: BTreeMap<i64, String> = BTreeMap::new();
        let mut marks: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
        let _ = scan_records(&f, &mut |l, r| {
            let Some(c) = l.by_index(r.class) else { return };
            if c.name != "GElement" {
                names.insert(r.id, c.name.clone());
                return;
            }
            let solid = l.number("Geometry");
            let (objs, _) = l.graph(r);
            marks.insert(r.id, objs.iter().filter(|o| o.class == solid).filter_map(|o| if let Some(Val::Int(c)) = o.part("m_GInfo", "m_controlCommand") { Some(*c) } else { None }).collect());
        });
        let mut by: BTreeMap<(String, Vec<i64>), Vec<i64>> = BTreeMap::new();
        for (id, m) in marks {
            by.entry((names.get(&id).cloned().unwrap_or_default(), m)).or_default().push(id);
        }
        by.iter().for_each(|(k, v)| println!("   {} {:x?}: {} {:?}", k.0, k.1, v.len(), &v[..v.len().min(6)]));
    }
}
/// Placed families: what stands in the way of moving each in a copy of the file.
#[test]
fn study_placed() {
    for f in files() {
        println!("== {}", f.file_name().unwrap().to_string_lossy());
        let mut names: BTreeMap<i64, String> = BTreeMap::new();
        let mut placed: Vec<(i64, bool, i64, bool, bool, Vec<String>, bool)> = vec![];
        let _ = scan_records(&f, &mut |l, r| {
            let Some(c) = l.by_index(r.class) else { return };
            if c.name != "GElement" && c.name != "SerializedDummy" {
                names.insert(r.id, c.name.clone());
            }
            if c.name != "FamilyInstance" {
                return;
            }
            let (objs, whole) = l.graph(r);
            let Some(e) = objs.first().filter(|o| o.own(false)) else { return };
            let group = objs.iter().any(|o| l.by_index(o.class).is_some_and(|c| c.name == "ElementGroupMembership"));
            let more = ["m_explicitHostIds", "m_extraHostIds"].iter().any(|f| matches!(e.get(f), Some(Val::Rows(v)) if !v.is_empty()));
            let parts = e.int("m_superInstanceId") != Some(-1) || !matches!(e.get("m_subInstTable"), Some(Val::Rows(v)) if v.is_empty());
            let mut kinds: Vec<String> = objs.iter().filter_map(|o| l.by_index(o.class)).map(|c| c.name.clone()).collect();
            kinds.sort();
            kinds.dedup();
            placed.retain(|p| p.0 != r.id);
            placed.push((r.id, group, e.int("m_hostId").unwrap_or(-1), more, parts, kinds, whole && e.int("m_ownerDBViewId") == Some(-1)));
        });
        for want in ["SketchPlane", "Floor"] {
            let mut sets: BTreeMap<String, (usize, i64)> = BTreeMap::new();
            for p in placed.iter().filter(|p| !p.1 && !p.3 && !p.4 && p.6 && names.get(&p.2).is_some_and(|n| n == want)) {
                let e = sets.entry(p.5.join(" ")).or_default();
                (e.0, e.1) = (e.0 + 1, p.0);
            }
            sets.iter().for_each(|(k, n)| println!("   on {want}: {} (such as {}) {k}", n.0, n.1));
        }
        let mut by: BTreeMap<String, usize> = BTreeMap::new();
        let mut odd: BTreeMap<String, usize> = BTreeMap::new();
        for (_, group, host, more, parts, kinds, model) in &placed {
            let host = if *host == -1 { "none".to_string() } else { names.get(host).cloned().unwrap_or("?".into()) };
            *by.entry(format!("{}host {host}{}{}{}", if *model { "" } else { "(in a view or unread) " }, if *group { ", in a group" } else { "" }, if *more { ", more hosts" } else { "" }, if *parts { ", of several families" } else { "" })).or_default() += 1;
            for k in kinds {
                *odd.entry(k.clone()).or_default() += 1;
            }
        }
        by.iter().for_each(|(k, n)| println!("   {n} {k}"));
        println!("   objects: {odd:?}");
    }
}
/// The fields of the classes BIMCRAFT_CLASS.
#[test]
fn study_fields() {
    let want = words("BIMCRAFT_CLASS");
    for f in files().into_iter().take(1) {
        let mut done = false;
        let _ = scan_records(&f, &mut |l, _| {
            if std::mem::replace(&mut done, true) {
                return;
            }
            for c in l.classes.iter().filter(|c| want.contains(&c.name)) {
                println!("{} ({}) after {:?}: {}", c.name, c.index, l.by_index(c.parent).map(|p| &p.name), c.fields.iter().map(|f| format!("{}:{:x}/{:x}", f.name, f.kind, f.flags)).collect::<Vec<_>>().join(" "));
            }
        });
    }
}
/// What some of the project made of a file holds.
#[test]
fn study_project() {
    for f in files() {
        println!("== {}", f.file_name().unwrap().to_string_lossy());
        let Ok((r, x)) = crate::orig::read_all(&f) else { continue };
        let (d, notes) = crate::orig::to_doc_with(&r, "x", &x);
        d.table(crate::rails::TABLE).iter().skip(4).for_each(|r| println!("   {}", r.join(" | ")));
        println!("   {} patterns, {} materials with one", d.patterns.len(), d.mat_looks.len());
        notes.iter().filter(|n| n.contains("ot ") || n.contains("left out")).for_each(|n| println!("   {n}"));
    }
}
