//! Writes changed words into a copy of one of the original program's files. Own code, worked
//! out from the bytes of sample files; the original's own code was not used.
//!
//! What is written, and how:
//! - Words change (names, numbers of sheets and rooms, marks, comments, details of the
//!   project), notes and views in a few ways, and placed things that stand by themselves can
//!   be moved, taken away or added as copies. Everything else is carried over byte for byte.
//! - An element's record keeps its check value (Adler-32 of its data) and its length before
//!   and after the data. Records stand in packed blocks; each block has a frame with the
//!   number of records, the packed size and the size of the data.
//! - Long streams are stored in pages with check bits that can repair damage: many small
//!   Hamming codes side by side, bit i of the page belonging to code i mod `lanes`.
//! - The elements of a model end with a 64-byte mark by which the original vouches for data it
//!   wrote itself. Data changed here was not written by it, so that mark is left empty, the
//!   way some of the original's own sample files have it. It is never copied or imitated.
//! - The file that was opened is never written to: the result always goes to another file.

use crate::geom::P2;
use crate::model::*;
use crate::rvt_place;
use crate::rvt::{find_bytes, for_each_record, frame, gzip_blocks, read_classes, read_container, stream_blocks, u16le, u32le, u64le, utf16_text, Block, Frame, Layout, Obj, Record, Stream, Val, PAGE_DATA, PAGE_EXTRA};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;

// ---------------------------------------------------------------------------------------------
// Pages and their check bits
// ---------------------------------------------------------------------------------------------

/// check bits of a lane, the divisor, the most bytes a page may hold to use this code, and the
/// width of the mark that tells how many whole bytes at the end of the last row are empty
const CODES: [(u32, u32, usize, u32); 6] = [(4, 0x13, 105, 4), (5, 0x25, 245, 4), (6, 0x43, 548, 4), (7, 0x83, 1274, 5), (9, 0x211, 4747, 7), (11, 0x805, PAGE_DATA, 9)];
/// lengths of a last page no sample showed, so it is not known which code they take
fn unsure(len: usize) -> bool {
    (246..341).contains(&len) || (4748..5447).contains(&len)
}

/// One page with its check bits after it.
pub fn with_checks(content: &[u8]) -> Vec<u8> {
    let Page { r, divisor, lanes, rows, size, mark, empty, stored } = Page::of(content.len());
    let mut out = content.to_vec();
    out.resize(stored, 0);
    for k in (0..mark).filter(|k| empty >> k & 1 == 1) {
        let i = size - mark + k;
        out[i >> 3] |= 1 << (i & 7);
    }
    // what is left when each lane is divided by the divisor, all lanes at once
    let mut left = vec![0u32; lanes];
    let keep = (1u32 << r) - 1;
    for row in 0..rows {
        for (lane, l) in left.iter_mut().enumerate() {
            let i = row * lanes + lane;
            let bit = (out[i >> 3] >> (i & 7) & 1) as u32;
            let top = *l >> (r - 1) & 1 ^ bit;
            *l = (*l << 1) & keep ^ if top == 1 { divisor & keep } else { 0 };
        }
    }
    for k in 0..r as usize {
        for (lane, l) in left.iter().enumerate() {
            if l >> (r as usize - 1 - k) & 1 == 1 {
                let i = (rows + k) * lanes + lane;
                out[i >> 3] |= 1 << (i & 7);
            }
        }
    }
    out
}

/// A whole stream's content cut into pages, each with its check bits.
pub fn into_pages(content: &[u8]) -> Vec<u8> {
    content.chunks(PAGE_DATA).flat_map(with_checks).collect()
}

/// The content of a stream stored in pages, without the check bits: the last page is cut to
/// its true length, which is found by writing it again. None when that does not work out.
pub fn from_pages(stored: &[u8]) -> Option<Vec<u8>> {
    let whole = PAGE_DATA + PAGE_EXTRA;
    let mut out = vec![];
    for page in stored.chunks(whole) {
        if page.len() == whole {
            out.extend_from_slice(&page[..PAGE_DATA]);
            continue;
        }
        // (the check bits and empty bytes take at most some hundreds of bytes; a length fits
        // when it gives this size and the page's own mark says as many empty bytes)
        let from = page.len().saturating_sub(1000);
        let len = (from..page.len()).rev().find(|n| {
            let p = Page::of(*n);
            let marked = (0..p.mark).fold(0, |m, k| {
                let i = p.size - p.mark + k;
                m | ((page.get(i >> 3).copied().unwrap_or(0) >> (i & 7) & 1) as usize) << k
            });
            p.stored == page.len() && p.empty == marked && with_checks(&page[..*n]) == page
        })?;
        out.extend_from_slice(&page[..len]);
    }
    Some(out)
}

/// How a page of some length is laid out.
struct Page {
    /// check bits of a lane, the divisor
    r: u32,
    divisor: u32,
    lanes: usize,
    rows: usize,
    /// bits before the check bits; the last `mark` of them tell the number of empty bytes
    size: usize,
    mark: usize,
    empty: usize,
    /// bytes with the check bits
    stored: usize,
}
impl Page {
    fn of(len: usize) -> Page {
        let (r, divisor, _, mark) = *CODES.iter().find(|c| len <= c.2).unwrap_or(&CODES[5]);
        let need = len * 8 + mark as usize;
        let most = (1usize << r) - 1 - r as usize;
        // an odd number of lanes, 65 at least, with full rows as soon as it is more than that
        let lanes = need.div_ceil(most).max(65) | 1;
        let rows = if lanes > 65 { most } else { need.div_ceil(lanes) };
        let size = lanes * rows;
        Page { r, divisor, lanes, rows, size, mark: mark as usize, empty: (size - need) / 8, stored: (lanes * (rows + r as usize)).div_ceil(8) }
    }
}

/// The check value kept beside an element's data.
pub fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for part in data.chunks(5000) {
        for x in part {
            a += *x as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}

// ---------------------------------------------------------------------------------------------
// Words inside an element's record
// ---------------------------------------------------------------------------------------------

/// Where in an element's record some words stand.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// a field of the element itself
    Own(&'static str),
    /// a field of an object the element points at: the pointing field, then the field
    Linked(&'static str, &'static str),
    /// a typed-in value, by the number of its kind
    Set(i64),
    /// a detail of the project, by its number
    Detail(i64),
    /// the words of a text note
    Note,
    /// a text note moved by this much
    NoteBy(f64, f64),
    /// the scale of a drawing (100 for 1 : 100)
    Scale(f64),
    /// the detail level of a drawing: 1 coarse, 2 medium, 3 fine
    Fineness(i32),
    /// the display style of a drawing, by the original's number
    Style(i32),
    /// a placed thing moved and turned about the upright: x, y and direction before and
    /// after, and the number of the floor it stands on and stays on (-1: it stands by itself)
    Moved([f64; 3], [f64; 3], i64),
    /// a placed thing taken away
    Gone,
    /// a new thing that is a copy of the placed thing with this number: x, y and direction of
    /// the one in the file and of the copy, and the floor as for a moved thing
    Copied([f64; 3], [f64; 3], i64),
    /// a placed thing given another type: written as a copy of the thing with this number,
    /// which has that type, standing in its stead under its own number; x, y and direction of
    /// that thing and of this one, and the floor as for a moved thing
    Retyped(i64, [f64; 3], [f64; 3], i64, f64),
}

/// Things that stand on a floor can move in the copy as long as they stay on that floor: a
/// level one, with the thing's new place inside its outline and outside its openings. The
/// floor's number is written into their change; without it the move is turned down.
pub fn on_floors(changes: &mut [Change], file: &Doc, parts: &crate::rvt_parts::Parts) {
    let hosts: HashMap<i64, i64> = parts.instance_ids.iter().copied().zip(parts.instances.iter().map(|i| i.host_id)).filter(|x| x.1 > 0).collect();
    for c in changes.iter_mut() {
        let Some(host) = hosts.get(&c.id).copied() else { continue };
        let Some(Place::Moved(_, to, on)) = c.places.first_mut() else { continue };
        let at = crate::geom::p2(to[0], to[1]);
        let level = |e: &Element| {
            // (a floor with a true shape: every face that looks up is level)
            let tops_level = file.shape_faces(e).is_none_or(|faces| faces.iter().map(|f| crate::render::Face { mat: 0, uv: None, id: 0, pts: f.0.clone(), color: [0; 3], alpha: 255, edges: None }.normal()).all(|n| n[2] < 0.5 || n[2] > 0.999_999));
            e.slope.abs() < 1e-9 && e.p3.is_empty() && tops_level
        };
        let stays = file.elems.iter().any(|e| e.file_id == host && e.kind == Kind::Floor && !e.linked && e.pts.len() >= 3 && level(e) && crate::geom::pt_in_poly(at, &e.pts) && !file.cuts_of(e).iter().any(|cut| crate::geom::pt_in_poly(at, &cut.0)));
        if stays {
            *on = host;
        }
    }
}

/// One change of words: the element's number in the file, where they stand, what they were
/// and what they become.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub id: i64,
    /// where they can stand; the first place that holds the old words counts
    pub places: Vec<Place>,
    pub from: String,
    pub to: String,
    /// what it is, for the report to the person
    pub what: String,
}

const MOST_LETTERS: usize = 1000;

/// Words that can be written: no line breaks or other control letters, not overly long.
pub fn writable(t: &str) -> bool {
    !t.chars().any(|c| c.is_control()) && t.encode_utf16().count() <= MOST_LETTERS
}

fn find_words(objs: &[Obj], place: &Place) -> Option<String> {
    let e = objs.first()?;
    match place {
        Place::Own(field) => e.text(field).map(|t| t.to_string()),
        Place::Linked(by, field) => e.link(by).and_then(|i| objs.get(i)).and_then(|o| o.text(field)).map(|t| t.to_string()),
        Place::Set(n) => objs.iter().find_map(|o| {
            let Some(Val::Rows(rows)) = o.get("m_paramSet") else { return None };
            rows.iter().find_map(|row| {
                let get = |k: &str| row.iter().find(|(x, _)| x == k).map(|(_, v)| v);
                match (get("m_paramId"), get("m_value")) {
                    (Some(Val::Int(i)), Some(Val::Text(t))) if i == n => Some(t.clone()),
                    _ => None,
                }
            })
        }),
        _ => None,
    }
}

/// The place of a project detail's words in the record: where their count of letters stands.
fn find_detail(data: &[u8], number: i64, words: &str) -> Option<usize> {
    let key: Vec<u8> = number.to_le_bytes().into_iter().chain(counted(words)).collect();
    find_bytes(data, &key).map(|o| o + 8)
}

/// Words as the file keeps them: the count of letters, then two bytes a letter.
fn counted(t: &str) -> Vec<u8> {
    let units: Vec<u16> = t.encode_utf16().collect();
    (units.len() as u32).to_le_bytes().into_iter().chain(units.iter().flat_map(|u| u.to_le_bytes())).collect()
}

/// The element's data with the change made, or what is in the way of it.
fn change_record(layout: &Layout, class: u16, data: &[u8], c: &Change) -> Result<Vec<u8>, &'static str> {
    let record = Record { id: c.id, class, data, header: false };
    match c.places.first() {
        Some(Place::Note) => return rvt_place::note_words(layout, &record, &c.from, &c.to),
        Some(Place::NoteBy(x, y)) => return rvt_place::note_by(layout, &record, *x, *y),
        Some(Place::Scale(s)) => return rvt_place::view_scale(layout, &record, *s),
        Some(Place::Fineness(n)) => return rvt_place::view_fineness(layout, &record, *n),
        Some(Place::Style(n)) => return rvt_place::view_style(layout, &record, *n),
        Some(Place::Moved(from, to, on)) => return rvt_place::thing_moved(layout, &record, *from, *to, *on),
        // (these change which records there are: the partition's own pass makes them)
        Some(Place::Gone | Place::Copied(..) | Place::Retyped(..)) => return Err("the element was not found in the file"),
        _ => {}
    }
    if !writable(&c.to) {
        return Err("it has line breaks or is too long");
    }
    let mut why = "the old words were not found in the file";
    for place in &c.places {
        match change_place(layout, class, data, c, place) {
            Ok(new) => return Ok(new),
            Err(w) => why = w,
        }
    }
    Err(why)
}

/// An element's set of typed-in words: the number and the words of each row.
fn set_rows(objs: &[Obj]) -> Option<Vec<(i64, String)>> {
    let set = objs.first()?.link(WORDS).and_then(|i| objs.get(i))?;
    let Some(Val::Rows(rows)) = set.get("m_paramSet") else { return None };
    rows.iter()
        .map(|row| {
            let get = |k: &str| row.iter().find(|(x, _)| x == k).map(|(_, v)| v);
            match (get("m_paramId"), get("m_value")) {
                (Some(Val::Int(i)), Some(Val::Text(t))) => Some((*i, t.clone())),
                _ => None,
            }
        })
        .collect()
}

/// Puts a new row into the element's set of typed-in words, in the order of the numbers.
fn add_row(layout: &Layout, here: &Record, objs: &[Obj], number: i64, words: &str) -> Result<Vec<u8>, &'static str> {
    const NO: &str = "BIMCraft cannot add words of this kind to it";
    let (_, _, places) = layout.graph_with_places(here);
    let link = objs.first().and_then(|e| e.link(WORDS));
    let classes: Vec<u16> = objs.iter().map(|o| o.class).collect();
    let write = |rows: &[(i64, String)]| -> Vec<u8> {
        let mut v = (rows.len() as u32).to_le_bytes().to_vec();
        for (i, t) in rows {
            v.extend_from_slice(&i.to_le_bytes());
            v.extend(counted(t));
        }
        v
    };
    let (mut more, new, expect) = match link {
        Some(i) => {
            // it has a set already (often an empty one): the set is written again with the row
            let rows = set_rows(objs).ok_or(NO)?;
            let from = *places.starts.get(i).ok_or(NO)?;
            let old = write(&rows);
            if here.data.get(from..from + old.len()) != Some(&old[..]) {
                return Err(NO);
            }
            let mut more = rows.clone();
            let at = if rows.windows(2).all(|w| w[0].0 < w[1].0) { rows.iter().position(|r| r.0 > number).unwrap_or(rows.len()) } else { rows.len() };
            more.insert(at, (number, words.to_string()));
            let mut new = here.data[..from].to_vec();
            new.extend(write(&more));
            new.extend_from_slice(&here.data[from + old.len()..]);
            (more, new, classes)
        }
        None => {
            // it has none: the empty reference is filled in, and the set goes where the order
            // of the element's references puts it among the objects
            let class = layout.number("ParamValueSetAString");
            let k = places.spots.iter().position(|s| s.2 == WORDS && s.1 == 0).filter(|_| class != 0).ok_or(NO)?;
            let before = places.spots[..k].iter().filter(|s| s.1 != 0).count();
            let place = objs.first().ok_or(NO)?.links.iter().take(before).map(|l| l.1).max().unwrap_or(0) + 1;
            let at = places.starts.get(place).copied().unwrap_or(here.data.len());
            let spot = places.spots[k].0;
            let more = vec![(number, words.to_string())];
            let mut new = here.data[..spot].to_vec();
            new.extend_from_slice(&u32::MAX.to_le_bytes());
            new.extend_from_slice(&class.to_le_bytes());
            new.extend_from_slice(&here.data[spot + 4..at]);
            new.extend(write(&more));
            new.extend_from_slice(&here.data[at..]);
            let mut expect = classes;
            expect.insert(place, class);
            (more, new, expect)
        }
    };
    more.retain(|r| !r.1.is_empty() || r.0 != number);
    let (again, whole) = layout.graph(&Record { id: here.id, class: here.class, data: &new, header: false });
    let right = whole && set_rows(&again).map(|mut r| {
        r.retain(|r| !r.1.is_empty() || r.0 != number);
        r
    }).as_ref() == Some(&more) && again.iter().map(|o| o.class).eq(expect);
    if right { Ok(new) } else { Err(NO) }
}
/// The field by which an element points at its set of typed-in words.
const WORDS: &str = "m_pParamValueSetAString";

fn change_place(layout: &Layout, class: u16, data: &[u8], c: &Change, place: &Place) -> Result<Vec<u8>, &'static str> {
    let old = counted(&c.from);
    let swap = |at: usize| -> Vec<u8> {
        let mut v = data[..at].to_vec();
        v.extend(counted(&c.to));
        v.extend_from_slice(&data[at + old.len()..]);
        v
    };
    if let Place::Detail(n) = place {
        let at = find_detail(data, *n, &c.from).ok_or("the old words were not found in the file")?;
        return Ok(swap(at));
    }
    fn record(id: i64, class: u16, data: &[u8]) -> Record<'_> {
        Record { id, class, data, header: false }
    }
    let here = record(c.id, class, data);
    let (objs, whole) = layout.graph(&here);
    if !whole {
        return Err("part of it is stored in a way BIMCraft does not know");
    }
    let now = find_words(&objs, place);
    if now.as_deref() != Some(c.from.as_str()) {
        return match (place, now, c.from.is_empty()) {
            (Place::Set(n), None, true) => add_row(layout, &here, &objs, *n, &c.to),
            _ => Err("the old words were not found in the file"),
        };
    }
    // the same words can stand in a record more than once: each is tried, and the one is
    // taken that changes the wanted value when the record is read again to its exact end
    for at in layout.text_places(&here) {
        if data.get(at..at + old.len()) != Some(&old[..]) {
            continue;
        }
        let new = swap(at);
        let (again, whole) = layout.graph(&record(c.id, class, &new));
        let right = whole && find_words(&again, place).as_deref() == Some(c.to.as_str()) && again.iter().map(|o| o.class).eq(objs.iter().map(|o| o.class));
        if right {
            return Ok(new);
        }
    }
    Err("the place of the words was not found")
}

// ---------------------------------------------------------------------------------------------
// What changed since the file was opened
// ---------------------------------------------------------------------------------------------

/// The words that changed between the project as the file gives it and as it is now, and plain
/// lines on changes that cannot be written into the file.
pub fn find_changes(file: &Doc, now: &Doc, details: &[(i64, String)]) -> (Vec<Change>, Vec<String>) {
    find_changes_with(file, now, details, &|_| true)
}

/// The same; `free` says of an element of the file whether it stands by itself (a thing
/// placed anew is written as a copy of one like it, and one that stands by itself is best).
pub fn find_changes_with(file: &Doc, now: &Doc, details: &[(i64, String)], free: &dyn Fn(i64) -> bool) -> (Vec<Change>, Vec<String>) {
    let mut out: Vec<Change> = vec![];
    // changes of notes, places and drawings
    let mut other: Vec<Change> = vec![];
    let put = |id: i64, place: Place, from: &str, to: &str, what: String| Change { id, places: vec![place], from: from.to_string(), to: to.to_string(), what };
    let mut lost: BTreeMap<&str, usize> = BTreeMap::new();
    let mut lose = |what: &'static str, n: usize| {
        if n > 0 {
            *lost.entry(what).or_insert(0) += n;
        }
    };
    let mut add = |id: i64, places: Vec<Place>, from: &str, to: &str, what: String| {
        if from != to {
            out.push(Change { id, places, from: from.to_string(), to: to.to_string(), what });
        }
    };
    // (lengths that differ by less than a hair are the same)
    let near = |x: f64| (x * 1.0e5).round() as i64;
    let spot = |p: P2| (near(p.x), near(p.y));

    // the project's own details
    for (number, what, a, b) in [
        (-1006317, "project name", &file.info.name, &now.info.name),
        (-1006316, "project number", &file.info.number, &now.info.number),
        (-1006319, "client", &file.info.client, &now.info.client),
        (-1006318, "project address", &file.info.address, &now.info.address),
        (-1006320, "project status", &file.info.status, &now.info.status),
        (-1006321, "project issue date", &file.info.issue_date, &now.info.issue_date),
    ] {
        if a != b {
            let old = details.iter().find(|d| d.0 == number).map(|d| d.1.as_str()).unwrap_or("");
            add(PROJECT, vec![Place::Detail(number)], old, b, format!("{what} \"{b}\""));
        }
    }
    lose("the project's author", (file.info.author != now.info.author) as usize);

    // levels and grids
    for a in &file.levels {
        match now.levels.iter().find(|b| b.file_id == a.file_id && a.file_id != 0) {
            Some(b) => {
                add(a.file_id, vec![Place::Own("m_text")], &a.name, &b.name, format!("level \"{}\"", b.name));
                lose("levels set to another height", (near(a.elev) != near(b.elev)) as usize);
            }
            None => lose("levels taken away", 1),
        }
    }
    lose("new levels", now.levels.len().saturating_sub(file.levels.iter().filter(|a| now.levels.iter().any(|b| b.file_id == a.file_id)).count()));
    for a in &file.grids {
        match now.grids.iter().find(|b| b.file_id == a.file_id && a.file_id != 0) {
            Some(b) => {
                add(a.file_id, vec![Place::Own("m_text")], &a.name, &b.name, format!("grid \"{}\"", b.name));
                lose("grids moved", (spot(a.a) != spot(b.a) || spot(a.b) != spot(b.b) || a.mid.map(spot) != b.mid.map(spot)) as usize);
            }
            None => lose("grids taken away", 1),
        }
    }
    lose("new grids", now.grids.len().saturating_sub(file.grids.iter().filter(|a| now.grids.iter().any(|b| b.file_id == a.file_id)).count()));

    // drawings, sheets and schedules
    let own = |d: &Doc| -> BTreeMap<i64, View> {
        let mut m = BTreeMap::new();
        for v in d.views.iter().filter(|v| v.file_id != 0) {
            m.entry(v.file_id).or_insert_with(|| v.clone());
        }
        m
    };
    let (was, is) = (own(file), own(now));
    for (id, a) in &was {
        let Some(b) = is.get(id) else {
            lose("drawings, sheets or schedules taken away", 1);
            continue;
        };
        let what = match b.kind {
            ViewKind::Sheet => "sheet",
            ViewKind::Schedule => "schedule",
            _ => "view",
        };
        add(*id, vec![Place::Own("m_viewName")], &a.name, &b.name, format!("{what} \"{}\"", b.name));
        add(*id, vec![Place::Own("m_sheetNumber")], &a.sheet_no, &b.sheet_no, format!("sheet number \"{}\"", b.sheet_no));
        let title = |v: &View| v.words.iter().find(|w| w.0 == -1005114).map(|w| w.1.clone()).unwrap_or_default();
        add(*id, vec![Place::Own("m_viewDescription")], &title(a), &title(b), format!("title on the sheet \"{}\"", title(b)));
        let crop = |v: &View| v.crop.map(|c| (spot(c.0), spot(c.1)));
        let placed = |v: &View| v.placed.iter().map(|p| spot(p.pos)).collect::<Vec<_>>();
        let set = crop(a) != crop(b) || a.hidden_kinds != b.hidden_kinds || a.hidden_elems.len() != b.hidden_elems.len() || placed(a) != placed(b) || a.phase != b.phase;
        lose("drawings or sheets with other settings (crop, hidden things, what is placed where)", set as usize);
        let table = |v: &View| (v.sched_cols.clone(), v.sched_sort.clone(), v.sched_group.clone(), v.sched_fold, v.sched_total.clone(), v.sched_filters.clone());
        lose("schedules with other columns, filters or sorting", (table(a) != table(b)) as usize);
        let template = a.words.iter().any(|w| w.0 == -1005199 && w.1 != "<None>");
        if near(a.scale) != near(b.scale) || a.detail != b.detail || a.style != b.style {
            if template || a.no_scale || matches!(a.kind, ViewKind::Sheet | ViewKind::Schedule) {
                lose("drawings whose view template or kind sets their scale, detail level and style", 1);
            } else {
                if near(a.scale) != near(b.scale) {
                    other.push(put(*id, Place::Scale(b.scale), "", "", format!("scale 1 : {} of {what} \"{}\"", (b.scale * 100.0).round() / 100.0, b.name)));
                }
                if a.detail != b.detail {
                    let name = ["coarse", "medium", "fine"][b.detail.min(2) as usize];
                    other.push(put(*id, Place::Fineness(b.detail.min(2) as i32 + 1), "", "", format!("detail level {name} of {what} \"{}\"", b.name)));
                }
                if a.style != b.style {
                    let (number, name) = [(1, "wireframe"), (2, "hidden line"), (SHADED, "shaded"), (7, "consistent colours"), (6, "realistic")][b.style.min(4) as usize];
                    other.push(put(*id, Place::Style(number), "", "", format!("display style {name} of {what} \"{}\"", b.name)));
                }
            }
        }
    }
    lose("numbers and names of areas and spaces", file.areas.iter().zip(&now.areas).filter(|(a, b)| a.number != b.number || a.name != b.name).count());
    // (some drawings BIMCraft makes itself on opening are in both)
    let extra = |d: &Doc, m: &BTreeMap<i64, View>| d.views.len() - m.len();
    lose("new drawings, sheets or schedules", extra(now, &is).saturating_sub(extra(file, &was)));

    // everything that stands in the model; pieces of one thing share its number
    let level = |d: &Doc, id: Id| d.levels.iter().find(|l| l.id == id).map(|l| l.file_id).unwrap_or(0);
    let shape_of = |d: &Doc, e: &Element| {
        (e.kind, e.ty.clone(), e.pts.iter().map(|p| spot(*p)).collect::<Vec<_>>(), [e.w, e.h, e.d, e.off, e.rot, e.slope].map(near), level(d, e.level), (e.flip, e.flip2, e.demolished, e.phase, e.gone))
    };
    // (projects saved before BIMCraft kept the numbers of notes: a note with the same place in
    // the list, and the same words or the same spot, is the same note)
    let mut notes: HashMap<Id, i64> = HashMap::new();
    if !now.elems.iter().any(|e| e.kind == Kind::Text && e.file_id != 0) {
        let by_id: HashMap<Id, &Element> = now.elems.iter().filter(|e| e.kind == Kind::Text && !e.pinned && !e.linked).map(|e| (e.id, e)).collect();
        for a in file.elems.iter().filter(|e| e.kind == Kind::Text && e.file_id != 0) {
            let at = |e: &Element| e.pts.first().map(|p| spot(*p));
            if by_id.get(&a.id).is_some_and(|b| b.text == a.text || at(a) == at(b)) {
                notes.insert(a.id, a.file_id);
            }
        }
    }
    let number = |d: &Doc, e: &Element| if e.file_id == 0 && std::ptr::eq(d, now) { notes.get(&e.id).copied().unwrap_or(0) } else { e.file_id };
    let own = |d: &Doc| -> BTreeMap<i64, Vec<Element>> {
        let mut m: BTreeMap<i64, Vec<Element>> = BTreeMap::new();
        for e in d.elems.iter().filter(|e| !e.linked) {
            let n = number(d, e);
            if n != 0 {
                m.entry(n).or_default().push(e.clone());
            }
        }
        for v in m.values_mut() {
            v.sort_by_key(|e| e.id);
        }
        m
    };
    let (was, is) = (own(file), own(now));
    // (one placed thing, not a note: its records can be taken out of the copy or copied in it)
    let placed = |a: &[Element]| a.len() == 1 && a[0].pts.len() == 1 && a[0].kind != Kind::Text;
    let words = |x: &Element, y: &Element| (x.mark != y.mark || x.comments != y.comments || x.text != y.text) as usize;
    // things that stand in the file by themselves, by their type, size and level, to write new
    // things and things given another type from
    let bare = |d: &Doc, e: &Element| {
        let mut b = e.clone();
        b.pts.clear();
        b.rot = 0.0;
        shape_of(d, &b)
    };
    let like: Vec<_> = was.iter().filter(|(_, a)| placed(a)).map(|(id, a)| (bare(file, &a[0]), *id, &a[0])).collect();
    for (id, a) in &was {
        let Some(b) = is.get(id) else {
            if placed(a) {
                let mark = if a[0].mark.is_empty() { String::new() } else { format!(" {}", a[0].mark) };
                other.push(put(*id, Place::Gone, "", "", format!("{}{mark} taken away ({})", a[0].kind.label().to_lowercase(), a[0].ty)));
            } else {
                lose("elements taken away", 1);
            }
            continue;
        };
        // (a copy made here keeps the number of what it was copied from: it counts as new)
        for y in b.iter().skip(a.len()) {
            let x = &a[0];
            let mut back = y.clone();
            back.pts = x.pts.clone();
            back.rot = x.rot;
            if placed(a) && y.pts.len() == 1 && shape_of(file, x) == shape_of(now, &back) {
                let (p, q) = (x.pts[0], y.pts[0]);
                other.push(put(*id, Place::Copied([p.x, p.y, x.rot], [q.x, q.y, y.rot], -1), "", "", format!("new {} ({}), a copy of one in the file", x.kind.label().to_lowercase(), y.ty)));
                lose("marks, comments and other words of new copies", words(x, y));
            } else {
                lose("new elements", 1);
            }
        }
        let same = b.len() >= a.len() && a.iter().zip(b).all(|(x, y)| shape_of(file, x) == shape_of(now, y));
        if !same && a.len() == 1 && !b.is_empty() && a[0].pts.len() == 1 && b[0].pts.len() == 1 {
            // only moved (and turned): that can be written
            let (x, y) = (&a[0], &b[0]);
            let note = x.kind == Kind::Text;
            let mut back = y.clone();
            back.pts = x.pts.clone();
            if !note {
                back.rot = x.rot;
            }
            let (p, q) = (x.pts[0], y.pts[0]);
            let mut retyped = false;
            if shape_of(file, x) != shape_of(now, &back) {
                // another type (and with it another size): written from a thing of that type that
                // stands in the file by itself, on the same level, with the type's own size (either
                // way round) and the same words; one standing free of hosts first, then the one
                // nearest in height above its level
                let mut other_type = x.clone();
                other_type.ty = y.ty.clone();
                let only_type = !note && placed(a) && x.ty != y.ty && {
                    let (t, u) = (bare(file, &other_type), bare(now, y));
                    (t.0, t.4, t.5) == (u.0, u.4, u.5)
                };
                let u = bare(now, y);
                let sized = |z: &Element| near(z.h) == near(y.h) && ((near(z.w), near(z.d)) == (near(y.w), near(y.d)) || (near(z.w), near(z.d)) == (near(y.d), near(y.w)));
                let rank = |l: &&(_, i64, &Element)| (!free(l.1), (l.2.off - y.off).abs());
                let donor = only_type.then(|| like.iter().filter(|l| (&l.0 .0, &l.0 .1, l.0 .4, &l.0 .5) == (&u.0, &u.1, u.4, &u.5) && l.1 != *id && words(l.2, y) == 0 && sized(l.2)).min_by(|a, b| rank(a).partial_cmp(&rank(b)).unwrap_or(std::cmp::Ordering::Equal))).flatten();
                match donor {
                    Some((_, from, z)) if words(x, y) == 0 => {
                        let r = z.pts[0];
                        let mark = if y.mark.is_empty() { String::new() } else { format!(" {}", y.mark) };
                        // (at its own height above the level: the bottom of the shape it takes
                        // stands where the bottom of its box stands in BIMCraft)
                        let rise = if near(z.off) == near(y.off) { 0.0 } else { y.off - z.off };
                        other.push(put(*id, Place::Retyped(*from, [r.x, r.y, z.rot], [q.x, q.y, y.rot], -1, rise), "", "", format!("{}{mark} given the type {}", x.kind.label().to_lowercase(), y.ty)));
                        retyped = true;
                    }
                    _ if only_type => lose("things given a type that no thing standing by itself on their level has, with the type's size and the same words", 1),
                    _ => lose(if note { "text notes with another size or direction" } else { "elements resized, set to another height or of another type" }, 1),
                }
            }
            if !retyped && (spot(p) != spot(q) || (!note && near(x.rot) != near(y.rot))) {
                if note {
                    let words: String = y.text.split_whitespace().take(6).collect::<Vec<_>>().join(" ");
                    other.push(put(*id, Place::NoteBy(q.x - p.x, q.y - p.y), "", "", format!("note \"{words}\" moved")));
                } else {
                    let mark = if y.mark.is_empty() { String::new() } else { format!(" {}", y.mark) };
                    other.push(put(*id, Place::Moved([p.x, p.y, x.rot], [q.x, q.y, y.rot], -1), "", "", format!("{}{mark} moved ({})", x.kind.label().to_lowercase(), y.ty)));
                }
            }
        } else {
            lose("elements moved, resized or of another type", !same as usize);
        }
        // (of a wall that came in as several pieces, the first one whose words changed counts)
        let pair = |f: &dyn Fn(&Element) -> String| a.iter().zip(b).find(|(x, y)| f(x) != f(y)).map(|(x, y)| (f(x), f(y)));
        let first = &a[0];
        let what = first.kind.label().to_lowercase();
        if let Some((from, to)) = pair(&|e| e.mark.clone()) {
            let places = if first.kind == Kind::Room { vec![Place::Set(-1006901)] } else { vec![Place::Linked("m_oFamInstSpec", "m_doorNumber"), Place::Set(-1001203)] };
            add(*id, places, &from, &to, format!("{} \"{to}\" ({what})", if first.kind == Kind::Room { "room number" } else { "mark" }));
        }
        if let Some((from, to)) = pair(&|e| e.text.clone()) {
            if first.kind == Kind::Room {
                add(*id, vec![Place::Set(-1006900)], &from, &to, format!("room name \"{to}\""));
            } else if first.kind == Kind::Text {
                let words: String = to.split_whitespace().take(8).collect::<Vec<_>>().join(" ");
                other.push(put(*id, Place::Note, &from, &to, format!("note \"{words}\"")));
            } else {
                lose("things with other words", 1);
            }
        }
        // (a room's finishes, department and whatever else the schedules name)
        if first.kind == Kind::Room {
            for (p, q) in first.params.iter().filter_map(|p| b[0].params.iter().find(|q| q.0 == p.0).map(|q| (p, q))) {
                add(*id, vec![Place::Set(p.0)], &p.1, &q.1, format!("\"{}\" of room {}", q.1, b[0].mark));
            }
            // (one the room had no value for in the file has no place there yet)
            lose("room values that were empty in the file", b[0].params.iter().filter(|q| !q.1.is_empty() && !first.params.iter().any(|p| p.0 == q.0)).count());
        }
        lose("values of the project's own parameters", a.iter().zip(b).any(|(x, y)| x.props != y.props) as usize);
        if let Some((_, to)) = pair(&|e| e.comments.clone()) {
            // (BIMCraft shows a door's family as its comment: the file's own comment is among its words)
            let from = first.params.iter().find(|p| p.0 == COMMENTS).map(|p| p.1.clone()).unwrap_or_default();
            add(*id, vec![Place::Set(COMMENTS)], &from, &to, format!("comments \"{to}\" ({what})"));
        }
    }
    lose("new elements", is.keys().filter(|k| !was.contains_key(k)).count());
    // what has no number in the file: notes, lines, dimensions and all that was drawn here
    // (pinned ones belong to title blocks and other families: BIMCraft fills in their labels)
    let loose = |d: &Doc| {
        let mut m: HashMap<_, i64> = HashMap::new();
        for e in d.elems.iter().filter(|e| number(d, e) == 0 && !e.linked && !e.pinned) {
            *m.entry((e.kind, e.text.clone(), e.pts.iter().map(|p| spot(*p)).collect::<Vec<_>>())).or_insert(0) += 1;
        }
        m
    };
    // a thing placed here anew is written as a copy of one in the file that has the same type,
    // size and level (`like`, above)
    let (was, is) = (loose(file), loose(now));
    let mut anew = 0;
    for y in now.elems.iter().filter(|e| number(now, e) == 0 && !e.linked && !e.pinned && e.pts.len() == 1 && e.kind != Kind::Text) {
        if like.is_empty() || was.contains_key(&(y.kind, y.text.clone(), y.pts.iter().map(|p| spot(*p)).collect::<Vec<_>>())) {
            continue;
        }
        let shape = bare(now, y);
        let Some((_, id, x)) = like.iter().find(|l| l.0 == shape && free(l.1)).or_else(|| like.iter().find(|l| l.0 == shape)) else { continue };
        let (p, q) = (x.pts[0], y.pts[0]);
        other.push(put(*id, Place::Copied([p.x, p.y, x.rot], [q.x, q.y, y.rot], -1), "", "", format!("new {} ({}), written as a copy of one in the file", x.kind.label().to_lowercase(), y.ty)));
        lose("marks, comments and other words of new copies", words(x, y));
        anew += 1;
    }
    let more = |a: &HashMap<_, i64>, b: &HashMap<_, i64>| -> usize { a.iter().map(|(k, n)| (n - b.get(k).copied().unwrap_or(0)).max(0) as usize).sum() };
    lose("new or changed elements, notes and lines", more(&is, &was).saturating_sub(anew));
    lose("notes and lines taken away or changed", more(&was, &is));

    // the original keeps names apart: two levels, sheets or views must not end up the same
    let taken = |c: &Change| -> bool {
        let same = |names: Vec<&String>| names.iter().filter(|n| **n == &c.to).count() > 1;
        match c.places.first() {
            Some(Place::Own("m_text")) => same(now.levels.iter().map(|l| &l.name).collect()) || same(now.grids.iter().map(|g| &g.name).collect()),
            Some(Place::Own("m_sheetNumber")) => same(now.views.iter().filter(|v| v.kind == ViewKind::Sheet).map(|v| &v.sheet_no).collect()),
            Some(Place::Own("m_viewName")) => {
                let kind = now.views.iter().find(|v| v.file_id == c.id).map(|v| v.kind);
                kind != Some(ViewKind::Sheet) && same(now.views.iter().filter(|v| Some(v.kind) == kind).map(|v| &v.name).collect())
            }
            _ => false,
        }
    };
    let (double, mut out): (Vec<Change>, Vec<Change>) = out.into_iter().partition(|c| c.to.is_empty() && matches!(c.places.first(), Some(Place::Own("m_text" | "m_viewName" | "m_sheetNumber"))) || taken(c));
    let mut lines: Vec<String> = double.iter().map(|c| format!("{}: the name is empty or used twice", c.what)).collect();
    lines.extend(lost.iter().map(|(what, n)| format!("{what}: {n}")));
    out.extend(other);
    (out, lines)
}

/// Stands for the one record that holds the project's details (its number is looked up).
const PROJECT: i64 = i64::MIN;
/// The original's number for the shaded style.
const SHADED: i32 = 4;
/// The original's number for the comments of a placed element.
const COMMENTS: i64 = -1010106;

/// Reads the file again, compares it with the project, and writes a copy with the changed
/// words to `to`. Gives plain lines on what was written and what was not.
pub fn save_copy(source: &std::path::Path, now: &Doc, to: &std::path::Path) -> Result<Vec<String>, String> {
    let same = |a: &std::path::Path, b: &std::path::Path| match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    };
    if same(source, to) {
        return Err("Choose another name: the file you opened is never written over.".into());
    }
    let (f, extras) = crate::orig::read_all(source)?;
    if f.kind.starts_with("family") {
        return Err("Families cannot be saved this way, only projects and templates.".into());
    }
    let (file, _) = crate::orig::to_doc_with(&f, &now.info.name, &extras);
    let mut file = file;
    file.info.name = now.from_file.name.clone();
    let stands: std::collections::HashSet<i64> = extras.parts.instance_ids.iter().copied().zip(extras.parts.instances.iter().map(|i| i.host_id)).filter(|x| x.1 <= 0).map(|x| x.0).collect();
    let (mut changes, mut lost) = find_changes_with(&file, now, &extras.sheets.project, &|id| stands.contains(&id));
    // (what carries something else must not move without it)
    let carries: std::collections::HashSet<i64> = extras.parts.instances.iter().map(|i| i.host_id).collect();
    let before = changes.len();
    changes.retain(|c| !(matches!(c.places.first(), Some(Place::Moved(..))) && carries.contains(&c.id)));
    if changes.len() < before {
        lost.push(format!("moved things that carry other things: {}", before - changes.len()));
    }
    on_floors(&mut changes, &file, &extras.parts);
    for c in changes.iter_mut().filter(|c| c.id == PROJECT) {
        c.id = extras.sheets.project_id;
    }
    drop(extras);
    let bytes = std::fs::read(source).map_err(|e| format!("Could not read the file: {e}"))?;
    let (copy, done) = changed_copy(&bytes, &changes)?;
    check_made(&bytes, &copy, &changes, Some(&done)).map_err(|e| format!("The copy was not saved, because {e}."))?;
    // (written under another name first, so that a half-written file never carries the name)
    let part = to.with_extension("part");
    std::fs::write(&part, &copy).and_then(|_| std::fs::rename(&part, to)).map_err(|e| format!("Could not save: {e}"))?;
    let mut lines = vec![];
    let good = done.iter().filter(|d| d.is_ok()).count();
    lines.push(match good {
        0 => "The copy was saved, but it holds no changes.".to_string(),
        1 => "The copy was saved with 1 change:".to_string(),
        n => format!("The copy was saved with {n} changes:"),
    });
    for (c, _) in changes.iter().zip(&done).filter(|(_, d)| d.is_ok()).take(40) {
        lines.push(format!("   {}", c.what));
    }
    if good > 40 {
        lines.push(format!("   and {} more", good - 40));
    }
    let failed: Vec<String> = changes.iter().zip(&done).filter_map(|(c, d)| d.as_ref().err().map(|why| format!("   {}: {why}", c.what))).collect();
    if changes.iter().zip(&done).any(|(c, d)| d.is_ok() && matches!(c.places.first(), Some(Place::Moved(..)))) {
        lines.push("Tags and dimensions beside moved things were not moved along: check them in the original.".to_string());
    }
    if !failed.is_empty() || !lost.is_empty() {
        lines.push("Not in the copy (keep the BIMCraft project too, it has everything):".to_string());
        let more = failed.len().saturating_sub(25);
        lines.extend(failed.into_iter().take(25));
        if more > 0 {
            lines.push(format!("   and {more} more like these"));
        }
        lines.extend(lost.iter().map(|l| format!("   {l}")));
    }
    if changes.iter().zip(&done).any(|(c, d)| d.is_ok() && matches!(c.places.first(), Some(Place::Retyped(..)))) {
        lines.push("Things given another type were written from a thing of that type in the file: they keep their middle, direction, height above the level, mark, comments and tags, and take its other values.".to_string());
    }
    if changes.iter().zip(&done).any(|(c, d)| d.is_ok() && matches!(c.places.first(), Some(Place::Copied(..)))) {
        lines.push("New things carry the mark and other words of the thing they were copied from, and no tags.".to_string());
    }
    lines.push("Copies made this way of a sample project opened in the original program (release 2027) without complaint, but what it shows of the changes in each view was not compared: open the copy there and look it over before you rely on it. The file you opened was not touched.".to_string());
    Ok(lines)
}

// ---------------------------------------------------------------------------------------------
// The elements' packed blocks
// ---------------------------------------------------------------------------------------------

const FRAME: usize = 26;
const BLOCK_START: [u8; 2] = [0x63, 0x0F];
const BLOCK_END: [u8; 2] = [0x5C, 0x0F];
const MARK: [u8; 2] = [0x7E, 0x0F];
/// blocks hold up to this much unpacked data; an element with more data is cut into pieces of
/// this size, each in a block of its own (kinds 6 for the first, 7 for those between, 5 for
/// the last; 4 is a block of whole records)
const BLOCK_MOST: usize = 131_072;

/// One block with its frame: kind, number of records, the data size the frame states.
fn framed(partition: &[u8], kind: u32, count: usize, size: usize, data: &[u8]) -> Vec<u8> {
    let gz = pack(data);
    let packed = (gz.len() as u32 + 8).to_le_bytes();
    let mut out = BLOCK_START.to_vec();
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&(count as u32).to_le_bytes());
    out.extend_from_slice(&packed);
    out.extend_from_slice(&(size as u32).to_le_bytes());
    out.extend_from_slice(partition);
    out.extend_from_slice(&gz);
    out.extend_from_slice(&BLOCK_END);
    out.extend_from_slice(&packed);
    out
}

/// Records as blocks. `fixed`: the part of each record the frame does not count.
fn into_blocks(partition: &[u8], records: &[Vec<u8>], fixed: usize) -> Vec<u8> {
    let mut out = vec![];
    let mut from = 0;
    while from < records.len() {
        let r = &records[from];
        if fixed == 20 && r.len() > BLOCK_MOST + 20 {
            let (first, rest) = r[..r.len() - 4].split_at(16 + BLOCK_MOST);
            out.extend(framed(partition, 6, 1, BLOCK_MOST, first));
            let n = rest.len().div_ceil(BLOCK_MOST);
            for (i, piece) in rest.chunks(BLOCK_MOST).enumerate() {
                if i + 1 < n {
                    out.extend(framed(partition, 7, 0, BLOCK_MOST, piece));
                } else {
                    out.extend(framed(partition, 5, 0, piece.len(), &[piece, &r[r.len() - 4..]].concat()));
                }
            }
            from += 1;
            continue;
        }
        let (mut to, mut total) = (from, 0);
        while to < records.len() && (to == from || (total + records[to].len() <= BLOCK_MOST + 20 && records[to].len() <= BLOCK_MOST + 20)) {
            total += records[to].len();
            to += 1;
        }
        let data = records[from..to].concat();
        out.extend(framed(partition, 4, to - from, data.len() - fixed * (to - from), &data));
        from = to;
    }
    out
}

/// A gzip block as these files keep them.
fn pack(data: &[u8]) -> Vec<u8> {
    pack_at(data, 6)
}

fn pack_at(data: &[u8], level: u32) -> Vec<u8> {
    let out = vec![0x1F, 0x8B, 0x08, 0, 0, 0, 0, 0, 0, 0x0B];
    let mut enc = flate2::write::DeflateEncoder::new(out, flate2::Compression::new(level));
    let _ = enc.write_all(data);
    let mut out = enc.finish().unwrap_or_default();
    let mut crc = flate2::Crc::new();
    crc.update(data);
    out.extend_from_slice(&crc.sum().to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out
}

// ---------------------------------------------------------------------------------------------
// Things taken away and new copies
// ---------------------------------------------------------------------------------------------
//
// A placed thing has three records in its partition (a header, the thing itself, and how it is
// drawn), a row in the element table, and its number in the list of its category. Taking it
// away removes all five; a copy gets all five anew under the next free number, which the end
// of the element table keeps. A thing is only taken away when nothing else in the model's own
// data names its number.

/// What is found out about the wanted changes before anything is changed, by going through
/// the model's own elements once.
#[derive(Default)]
struct Plan {
    /// moved and copied things: the box around them before and after
    boxes: HashMap<usize, ([f64; 6], [f64; 6])>,
    /// their headers, to see that the box stands in them
    headers: HashMap<usize, Vec<u8>>,
    /// which records of a thing were found: 1 the thing, 2 how it is drawn, 4 its header
    seen: HashMap<usize, u8>,
    /// changes that cannot be made, and why
    refused: HashMap<usize, &'static str>,
    /// the numbers the copies get
    new_ids: HashMap<usize, i64>,
    /// things to take away that something else in the file names
    named: std::collections::HashSet<i64>,
    /// true when some of the file could not be looked through
    unread: bool,
    /// for things given another type: the records of the thing of that type, by the change
    /// and the record (1, 2 or 4 as in `seen`), and which of them were found
    donors: HashMap<(usize, u8), Vec<u8>>,
    donor_seen: HashMap<usize, u8>,
}

/// Numbers of elements to look for anywhere in the data.
struct Watch {
    ids: std::collections::HashSet<u64>,
    low: Vec<bool>,
}

impl Watch {
    fn new(ids: impl Iterator<Item = i64>) -> Watch {
        let ids: std::collections::HashSet<u64> = ids.map(|i| i as u64).collect();
        let mut low = vec![false; 1 << 16];
        for i in &ids {
            low[(*i & 0xFFFF) as usize] = true;
        }
        Watch { ids, low }
    }

    /// Calls `found` for every watched number that stands in the data, at any place.
    fn scan(&self, data: &[u8], mut found: impl FnMut(i64)) {
        if self.ids.is_empty() || data.len() < 8 {
            return;
        }
        for o in 0..=data.len() - 8 {
            if self.low[data[o] as usize | (data[o + 1] as usize) << 8] {
                let v = u64le(data, o).unwrap_or(0);
                if self.ids.contains(&v) {
                    found(v as i64);
                }
            }
        }
    }
}

const ODD_NUMBER: &str = "its own number is kept in a way BIMCraft does not know";

fn structural(c: &Change) -> Option<([[f64; 3]; 2], i64, u8)> {
    match c.places.first() {
        Some(Place::Moved(f, t, on)) => Some(([*f, *t], *on, 0)),
        Some(Place::Copied(f, t, on)) => Some(([*f, *t], *on, 1)),
        Some(Place::Gone) => Some(([[0.0; 3]; 2], -1, 2)),
        // (the thing itself only has to stand by itself: it keeps its place in this pass)
        Some(Place::Retyped(_, _, t, on, _)) => Some(([*t, *t], *on, 3)),
        _ => None,
    }
}

/// Goes through a partition's own elements for what the plan needs to know.
fn look_ahead(layout: &Layout, header: u16, content: &[u8], changes: &[Change], watch: &Watch, plan: &mut Plan) -> Option<()> {
    let (blocks, _) = first_run(content)?;
    let kind_of = |k: usize| u32le(content, blocks[k].0 + 2).unwrap_or(0);
    let unpack = |k: usize| gzip_blocks(&content[blocks[k].0 + FRAME..blocks[k].1], 1 << 30).pop().filter(|b| b.verified);
    let mut next = 0;
    while next < blocks.len() {
        let kind = kind_of(next);
        let b = unpack(next);
        next += 1;
        let Some(mut b) = b else {
            plan.unread = true;
            continue;
        };
        if kind == 6 {
            // (a large element goes on over the blocks that follow)
            while next < blocks.len() && matches!(kind_of(next), 5 | 7) {
                let last = kind_of(next) == 5;
                match unpack(next) {
                    Some(more) => b.data.extend(more.data),
                    None => plan.unread = true,
                }
                next += 1;
                if last {
                    break;
                }
            }
        } else if kind != 4 {
            watch.scan(&b.data, |w| drop(plan.named.insert(w)));
            continue;
        }
        let mut o = 0;
        while o < b.data.len() {
            let Frame::Whole { id, start, end, header: head } = frame(&b.data, o, header, layout.limit) else {
                watch.scan(&b.data[o..], |w| drop(plan.named.insert(w)));
                break;
            };
            let data = &b.data[start..end];
            let mut own = 0;
            watch.scan(data, |w| {
                if w == id {
                    own += 1;
                } else {
                    plan.named.insert(w);
                }
            });
            for (i, c) in changes.iter().enumerate().filter(|(_, c)| end - start >= 2 && matches!(c.places.first(), Some(Place::Retyped(d, ..)) if *d == id)) {
                // the records of the thing whose type this one takes, moved to its place
                let Some(Place::Retyped(_, from, to, on, rise)) = c.places.first() else { continue };
                let class = u16le(data, 0).unwrap_or(0);
                let bit = if head { 4 } else if rvt_place::is_drawn(layout, class) { 2 } else { 1 };
                let seen = plan.donor_seen.entry(i).or_insert(0);
                if *seen & bit != 0 {
                    plan.refused.insert(i, "the thing of that type stands in the file more than once");
                }
                *seen |= bit;
                plan.donors.insert((i, bit), data.to_vec());
                if head {
                    if own != 1 {
                        plan.refused.insert(i, ODD_NUMBER);
                    }
                    plan.headers.insert(i, data.to_vec());
                    continue;
                }
                let r = Record { id, class, data, header: false };
                match rvt_place::thing_moved(layout, &r, *from, *to, *on).and_then(|new| rvt_place::thing_raised(layout, &Record { id, class, data: &new, header: false }, *rise)) {
                    Err(why) => drop(plan.refused.insert(i, why)),
                    Ok(new) => {
                        let wanted = match bit {
                            2 if data.len() <= 2 => 0,
                            2 => 2,
                            _ => 1,
                        };
                        if own != wanted {
                            plan.refused.insert(i, ODD_NUMBER);
                        }
                        if bit == 2 {
                            let moved = Record { id, class, data: &new, header: false };
                            if let (Some(was), Some(now)) = (rvt_place::drawn_box(layout, &r), rvt_place::drawn_box(layout, &moved)) {
                                plan.boxes.insert(i, (was, now));
                            }
                        }
                    }
                }
            }
            for (i, c) in changes.iter().enumerate().filter(|(_, c)| c.id == id && end - start >= 2) {
                let Some((by, on, kind)) = structural(c) else { continue };
                let class = u16le(data, 0).unwrap_or(0);
                let bit = if head { 4 } else if rvt_place::is_drawn(layout, class) { 2 } else { 1 };
                let seen = plan.seen.entry(i).or_insert(0);
                let twice = *seen & bit != 0;
                *seen |= bit;
                if twice && kind != 0 {
                    plan.refused.insert(i, "it stands in the file more than once");
                }
                if head {
                    if kind == 1 && own != 1 {
                        plan.refused.insert(i, ODD_NUMBER);
                    }
                    if kind < 2 {
                        plan.headers.insert(i, data.to_vec());
                    }
                    continue;
                }
                let r = Record { id, class, data, header: false };
                match rvt_place::thing_moved(layout, &r, by[0], by[1], on) {
                    Err(why) => drop(plan.refused.insert(i, why)),
                    Ok(_) if kind == 3 => {}
                    Ok(new) => {
                        let wanted = match bit {
                            2 if data.len() <= 2 => 0,
                            2 => 2,
                            _ => 1,
                        };
                        if kind == 1 && own != wanted {
                            plan.refused.insert(i, ODD_NUMBER);
                        }
                        if bit == 2 {
                            let moved = Record { id, class, data: &new, header: false };
                            if let (Some(was), Some(now)) = (rvt_place::drawn_box(layout, &r), rvt_place::drawn_box(layout, &moved)) {
                                plan.boxes.insert(i, (was, now));
                            }
                        }
                    }
                }
            }
            o = end + 4;
        }
    }
    Some(())
}

/// Decides which of the changes that move, add or take away things can be made, and gives
/// the copies their numbers.
fn settle(plan: &mut Plan, changes: &[Change], streams: &[Stream], shared: Option<&Shared>, watch: &Watch) {
    for s in streams.iter().filter(|s| s.name.starts_with("Global/") && s.name != TABLE && s.name != LISTS) {
        if watch.ids.is_empty() {
            break;
        }
        let blocks = stream_blocks(&s.data, 1 << 30);
        plan.unread |= blocks.is_empty() || blocks.iter().any(|b| !b.verified);
        for b in &blocks {
            watch.scan(&b.data, |w| drop(plan.named.insert(w)));
        }
    }
    let mut next = shared.map(|s| s.next()).unwrap_or(0);
    for (i, c) in changes.iter().enumerate() {
        let Some((_, _, kind)) = structural(c) else { continue };
        let seen = plan.seen.get(&i).copied().unwrap_or(0);
        if plan.refused.contains_key(&i) || seen == 0 {
            continue;
        }
        let no_box = matches!((plan.boxes.get(&i), plan.headers.get(&i)), (Some((was, now)), Some(h)) if rvt_place::header_box(h, was, now).is_none());
        let why = if kind == 3 && (seen != 7 || plan.donor_seen.get(&i) != Some(&7)) {
            Some("it is kept in a way BIMCraft cannot give another type yet")
        } else if kind == 3 {
            no_box.then_some("the box around it is kept in a way BIMCraft does not know")
        } else if kind == 0 && seen & 3 != 3 {
            Some("only a part of it could be moved")
        } else if kind != 0 && seen != 7 {
            Some("it is kept in a way BIMCraft cannot copy or take away yet")
        } else if no_box {
            Some("the box around it is kept in a way BIMCraft does not know")
        } else if kind != 0 && !shared.is_some_and(|s| s.knows(c.id)) {
            Some("this file lists its elements in a way BIMCraft cannot change yet")
        } else if kind == 2 && plan.unread {
            Some("part of the file could not be read, so it is not known what else refers to it")
        } else if kind == 2 && plan.named.contains(&c.id) {
            Some("other things in the file refer to it")
        } else {
            None
        };
        match why {
            Some(why) => drop(plan.refused.insert(i, why)),
            None if kind == 1 => {
                next += 1;
                plan.new_ids.insert(i, next);
            }
            None => {}
        }
    }
}

/// A record of a copy: the data of the one in the file with the copy's own number in it,
/// standing at the copy's place. `bit`: 1 the thing, 2 how it is drawn, 4 its header.
fn copy_of(layout: &Layout, ids: (i64, i64), old: &[u8], bit: u8, by: [[f64; 3]; 2], on: i64, rise: f64, boxes: Option<&([f64; 6], [f64; 6])>) -> Result<Vec<u8>, &'static str> {
    let (id, new) = ids;
    if bit == 4 {
        let d = rvt_place::with_number(old, id, new, 1).ok_or(ODD_NUMBER)?;
        return match boxes {
            Some((was, now)) => rvt_place::header_box(&d, was, now).ok_or(ODD_NUMBER),
            None => Ok(d),
        };
    }
    let times = match bit {
        2 if old.len() <= 2 => 0,
        2 => 2,
        _ => 1,
    };
    let d = rvt_place::with_number(old, id, new, times).ok_or(ODD_NUMBER)?;
    let class = u16le(&d, 0).unwrap_or(0);
    let r = Record { id: new, class, data: &d, header: false };
    if bit == 1 && layout.graph(&r).0.first().and_then(|o| o.int("m_id")) != Some(new) {
        return Err(ODD_NUMBER);
    }
    let moved = rvt_place::thing_moved(layout, &r, by[0], by[1], on)?;
    rvt_place::thing_raised(layout, &Record { id: new, class, data: &moved, header: false }, rise)
}

const TABLE: &str = "Global/ElemTable";
const LISTS: &str = "Global/Latest";
/// A row of the element table: a number that is the element's own unless it came into the
/// model as a copy, three numbers of saves (made, seen, changed), the element's number (the
/// rows stand in its order), one more number, and four empty bytes.
const ROW: usize = 40;
/// Where the element's number stands in its row.
const ROW_ID: usize = 20;
/// What follows the rows; the last number handed out stands 12 bytes into it.
const TABLE_TAIL: usize = 24;

/// The two shared parts of the file that list its elements: the element table with a row for
/// each, and the lists of elements by category.
struct Shared {
    table_head: Vec<u8>,
    table: Vec<u8>,
    rows: usize,
    /// the row of each element, and how many rows it has (a few elements have two)
    index: HashMap<i64, (usize, usize)>,
    lists_head: Vec<u8>,
    lists: Vec<u8>,
}

impl Shared {
    fn read(streams: &[Stream]) -> Option<Shared> {
        // eight bytes, then one packed block that ends the stream
        let part = |name: &str| -> Option<(Vec<u8>, Vec<u8>)> {
            let s = streams.iter().find(|s| s.name == name)?;
            let content = from_pages(&s.data)?;
            let mut blocks = stream_blocks(&s.data, 1 << 30);
            if blocks.len() != 1 {
                return None;
            }
            let b = blocks.remove(0);
            let n = content.len();
            let fits = n > 26 && content[8..11] == [0x1F, 0x8B, 0x08] && b.verified && b.offset == 8 && u32le(&content, n - 4) == Some(b.data.len() as u32) && into_pages(&content) == s.data;
            fits.then(|| (content[..8].to_vec(), b.data))
        };
        let (table_head, table) = part(TABLE)?;
        let (lists_head, lists) = part(LISTS)?;
        let rows = u32le(&table, 2)? as usize;
        if rows == 0 || table.len() != 6 + rows * ROW + TABLE_TAIL {
            return None;
        }
        let mut s = Shared { table_head, table, rows, index: HashMap::new(), lists_head, lists };
        for k in 0..rows {
            s.index.entry(s.id(k)).or_insert((k, 0)).1 += 1;
        }
        // (the rows stand in the order of the elements' numbers, and no number is above the
        // last one handed out)
        let first = |k: usize| u64le(&s.table, 6 + k * ROW).unwrap_or(0) as i64;
        let fits = (1..rows).all(|k| s.id(k - 1) < s.id(k)) && s.id(rows - 1) <= s.next() && (0..rows).all(|k| first(k) <= s.next());
        fits.then_some(s)
    }

    fn id(&self, row: usize) -> i64 {
        u64le(&self.table, 6 + row * ROW + ROW_ID).unwrap_or(0) as i64
    }

    /// The last number handed out to an element.
    fn next(&self) -> i64 {
        u64le(&self.table, 6 + self.rows * ROW + 12).unwrap_or(0) as i64
    }

    fn row(&self, id: i64) -> Option<usize> {
        self.index.get(&id).filter(|r| r.1 == 1).map(|r| r.0)
    }

    /// True when the element has its row and, if a list by category names it, stands in it
    /// in the way BIMCraft knows.
    fn knows(&self, id: i64) -> bool {
        self.row(id).is_some() && listed(&self.lists, id).is_some()
    }

    /// Both parts as the file stores them, without the elements taken away and with the
    /// copies (the number copied from, the copy's number).
    fn changed(&self, gone: &[i64], copies: &[(i64, i64)]) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
        let mut table = self.table[..6].to_vec();
        let mut n = 0u32;
        for k in (0..self.rows).filter(|k| !gone.contains(&self.id(*k))) {
            table.extend_from_slice(&self.table[6 + k * ROW..6 + (k + 1) * ROW]);
            n += 1;
        }
        for (from, new) in copies {
            let k = self.row(*from)?;
            let mut row = self.table[6 + k * ROW..6 + (k + 1) * ROW].to_vec();
            row[..8].copy_from_slice(&new.to_le_bytes());
            row[ROW_ID..ROW_ID + 8].copy_from_slice(&new.to_le_bytes());
            table.extend(row);
            n += 1;
        }
        table[2..6].copy_from_slice(&n.to_le_bytes());
        let mut tail = self.table[6 + self.rows * ROW..].to_vec();
        if let Some(most) = copies.iter().map(|c| c.1).max() {
            tail[12..20].copy_from_slice(&most.to_le_bytes());
        }
        table.extend(tail);
        let mut lists = self.lists.clone();
        let count = |lists: &mut Vec<u8>, at: usize, by: i64| -> Option<usize> {
            let n = u32le(lists, at)? as i64;
            lists[at..at + 4].copy_from_slice(&((n + by) as u32).to_le_bytes());
            Some(n as usize)
        };
        for id in gone {
            let Some((at, k)) = listed(&lists, *id)? else { continue };
            count(&mut lists, at, -1)?;
            lists.drain(at + 4 + k * 8..at + 12 + k * 8);
        }
        // (a copy stands in a list when the one it was made from does)
        for (from, new) in copies {
            let Some((at, _)) = listed(&lists, *from)? else { continue };
            let n = count(&mut lists, at, 1)?;
            let k = (0..n).find(|k| u64le(&lists, at + 4 + k * 8).is_some_and(|v| v as i64 > *new)).unwrap_or(n);
            let o = at + 4 + k * 8;
            lists.splice(o..o, new.to_le_bytes());
        }
        let lists = if lists == self.lists { None } else { Some(shared_part(&self.lists_head, &lists)?) };
        Some((shared_part(&self.table_head, &table)?, lists))
    }
}

/// Where an element stands in the lists by category: Some(None) when no list names it (not
/// every element stands in one), None when it is named in a way BIMCraft does not know.
fn listed(data: &[u8], id: i64) -> Option<Option<(usize, usize)>> {
    if find_bytes(data, &id.to_le_bytes()).is_none() {
        return Some(None);
    }
    list_place(data, id).map(Some)
}

/// A shared part as the file stores it: its first bytes as they were, the data packed, all
/// in pages. (Packed a little harder or softer when the length is one no sample showed.)
fn shared_part(head: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    [6, 7, 5, 8, 4, 9].into_iter().map(|level| [head, &pack_at(data, level)[..]].concat()).find(|c| !unsure(c.len() % PAGE_DATA)).map(|c| into_pages(&c))
}

/// Where an element stands in the lists by category: the place of its list's count, and its
/// place in the list. Each list is a category's (negative) number, a count, and the elements'
/// numbers in rising order. None unless the element stands in exactly one such list and
/// nowhere else in the data.
fn list_place(data: &[u8], id: i64) -> Option<(usize, usize)> {
    let key = id.to_le_bytes();
    let hit = find_bytes(data, &key)?;
    if find_bytes(&data[hit + 1..], &key).is_some() {
        return None;
    }
    let at = |o: usize| u64le(data, o).map(|v| v as i64);
    let mut start = hit;
    for k in 0.. {
        if start < 12 {
            return None;
        }
        let count = u32le(data, start - 4)? as usize;
        let category = at(start - 12)?;
        if count > k && count <= (data.len() - start) / 8 && (-9_999_999..-1_000_000).contains(&category) && (1..count).all(|n| at(start + (n - 1) * 8) < at(start + n * 8)) {
            return Some((start - 4, k));
        }
        // (the numbers rise: a list cannot begin before a number that is not smaller)
        if start < 20 || !at(start - 8).is_some_and(|p| p > 0 && p < at(start).unwrap_or(0)) {
            return None;
        }
        start -= 8;
    }
    None
}

/// Makes the changes in one partition's content. `done` gets a line for each change made or
/// not made, by its place in `changes`. None when nothing in it changed.
fn change_partition(layout: &Layout, header: u16, content: &[u8], changes: &[Change], plan: &Plan, done: &mut [Option<Result<(), &'static str>>], halves: &mut [u8]) -> Option<Vec<u8>> {
    // the model's own elements come first, down to the first mark
    let (blocks, first_mark) = first_run(content)?;
    let mut new_blocks: Vec<(usize, usize, Vec<u8>)> = vec![];
    let word = |at: usize, o: usize| u32le(content, at + o).unwrap_or(0) as usize;
    let unpack = |at: usize, end: usize| gzip_blocks(&content[at + FRAME..end], 1 << 30).pop().filter(|b| b.verified);
    let mut next = 0;
    while next < blocks.len() {
        let (frame_at, mut end) = blocks[next];
        next += 1;
        let (kind, mut count, mut sum) = (word(frame_at, 2), word(frame_at, 6), word(frame_at, 14));
        let Some(mut b) = unpack(frame_at, end) else { continue };
        if kind == 6 {
            // (a large element goes on over the blocks that follow; its number comes first)
            let wanted = changes.iter().any(|c| u64le(&b.data, 0) == Some(c.id as u64));
            while next < blocks.len() && matches!(word(blocks[next].0, 2), 5 | 7) {
                if wanted {
                    match unpack(blocks[next].0, blocks[next].1) {
                        Some(more) => b.data.extend(more.data),
                        None => b.data.clear(),
                    }
                }
                let last = word(blocks[next].0, 2) == 5;
                end = blocks[next].1;
                next += 1;
                if last {
                    break;
                }
            }
            if !wanted {
                continue;
            }
            (count, sum) = (1, b.data.len().saturating_sub(20));
        } else if kind != 4 {
            continue;
        }
        // the records of the block, with those to change
        let mut out: Vec<Vec<u8>> = vec![];
        let (mut o, mut any, mut read) = (0, false, 0);
        // (the changes made in this block)
        let mut here: Vec<usize> = vec![];
        while o < b.data.len() {
            read += 1;
            match frame(&b.data, o, header, layout.limit) {
                Frame::Whole { id, start, end, header: head } => {
                    let old = &b.data[start..end];
                    let bit = if head {
                        4
                    } else if rvt_place::is_drawn(layout, u16le(old, 0).unwrap_or(0)) {
                        2
                    } else {
                        1
                    };
                    // a record in its frame (headers carry no check value)
                    let in_frame = |id: i64, data: &[u8]| -> Vec<u8> {
                        let mut rec = id.to_le_bytes().to_vec();
                        if !head {
                            rec.extend_from_slice(&adler32(data).to_le_bytes());
                        }
                        rec.extend_from_slice(&(data.len() as u32).to_le_bytes());
                        rec.extend_from_slice(data);
                        rec.extend_from_slice(&(data.len() as u32).to_le_bytes());
                        rec
                    };
                    let mut data = old.to_vec();
                    let (mut touched, mut gone) = (false, false);
                    let mut copies: Vec<Vec<u8>> = vec![];
                    for (i, c) in changes.iter().enumerate().filter(|(_, c)| c.id == id && end - start >= 2) {
                        let place = c.places.first();
                        if let (Some(_), Some(why)) = (structural(c), plan.refused.get(&i)) {
                            done[i] = Some(Err(why));
                            continue;
                        }
                        match place {
                            Some(Place::Gone) => {
                                gone = true;
                                halves[i] |= bit;
                                done[i].get_or_insert(Ok(()));
                                here.push(i);
                            }
                            Some(Place::Copied(from, to, on)) => {
                                // (made from the record as the file has it, whatever else changes in it)
                                let made = plan.new_ids.get(&i).ok_or("the element was not found in the file").and_then(|new| copy_of(layout, (id, *new), old, bit, [*from, *to], *on, 0.0, plan.boxes.get(&i)).map(|d| in_frame(*new, &d)));
                                match made {
                                    Ok(rec) => {
                                        copies.push(rec);
                                        halves[i] |= bit;
                                        done[i].get_or_insert(Ok(()));
                                        here.push(i);
                                    }
                                    Err(why) => done[i] = Some(Err(why)),
                                }
                            }
                            Some(Place::Retyped(donor, from, to, on, rise)) => {
                                // the records of the thing of that type, under this one's number, at its place
                                let made = plan.donors.get(&(i, bit)).ok_or("it is kept in a way BIMCraft cannot give another type yet").and_then(|d| copy_of(layout, (*donor, id), d, bit, [*from, *to], *on, *rise, plan.boxes.get(&i)));
                                match made {
                                    Ok(new) => {
                                        data = new;
                                        touched = true;
                                        halves[i] |= bit;
                                        done[i].get_or_insert(Ok(()));
                                        here.push(i);
                                    }
                                    Err(why) => done[i] = Some(Err(why)),
                                }
                            }
                            Some(Place::Moved(..)) if head => {
                                // the box around it, which its header keeps too
                                if let Some(new) = plan.boxes.get(&i).and_then(|(was, now)| rvt_place::header_box(&data, was, now)) {
                                    data = new;
                                    touched = true;
                                    halves[i] |= 4;
                                    here.push(i);
                                }
                            }
                            _ if head => {}
                            _ => match change_record(layout, u16le(&data, 0).unwrap_or(0), &data, c) {
                                Ok(new) => {
                                    data = new;
                                    touched = true;
                                    // (a move must succeed in every record: one failure stays a failure)
                                    if !(matches!(place, Some(Place::Moved(..))) && matches!(done[i], Some(Err(_)))) {
                                        done[i] = Some(Ok(()));
                                    }
                                    halves[i] |= bit;
                                    here.push(i);
                                }
                                // (the same element can stand in another part with other data)
                                Err(why) => {
                                    if matches!(place, Some(Place::Moved(..))) {
                                        done[i] = Some(Err(why));
                                    }
                                    done[i].get_or_insert(Err(why));
                                }
                            },
                        }
                    }
                    any |= gone || touched || !copies.is_empty();
                    if !gone {
                        out.push(if touched { in_frame(id, &data) } else { b.data[o..end + 4].to_vec() });
                    }
                    out.extend(copies);
                    o = end + 4;
                }
                _ => {
                    out.push(b.data[o..].to_vec());
                    break;
                }
            }
        }
        if !any {
            continue;
        }
        // (every record was understood: the frame's own count says so)
        if read != count {
            for i in here {
                done[i] = Some(Err("the elements beside it are stored in a way BIMCraft does not know"));
            }
            continue;
        }
        // the frame counts the data less a fixed part for each record
        let fixed = (b.data.len() - sum.min(b.data.len())) / count.max(1);
        new_blocks.push((frame_at, end + 6, into_blocks(&content[frame_at + 18..frame_at + FRAME], &out, fixed)));
    }
    if new_blocks.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(content.len() + 4096);
    let mut at = 0;
    for (from, to, new) in &new_blocks {
        out.extend_from_slice(&content[at..*from]);
        out.extend_from_slice(new);
        at = *to;
    }
    out.extend_from_slice(&content[at..first_mark]);
    // the mark and the words after it are left empty: this data is not the original's own
    let (mark, words) = mark_sizes(content, first_mark)?;
    out.extend_from_slice(&MARK);
    out.extend_from_slice(&[0; 8]);
    out.extend_from_slice(&content[first_mark + 10 + mark + words..]);
    Some(out)
}

/// How many bytes the mark and the words after it take (0 and 0 where they are empty).
fn mark_sizes(content: &[u8], at: usize) -> Option<(usize, usize)> {
    let mark = u32le(content, at + 2)? as usize;
    if mark > 1024 {
        return None;
    }
    let words = u32le(content, at + 6 + mark)? as usize * 2;
    (words <= 2048 && at + 10 + mark + words <= content.len()).then_some((mark, words))
}

/// The blocks of the first run of elements (where each frame starts and where its packed data
/// ends) and the place of the mark the run ends with, after a closing frame of zeros.
fn first_run(content: &[u8]) -> Option<(Vec<(usize, usize)>, usize)> {
    let mut at = 18;
    let mut blocks = vec![];
    while content.get(at..at + 2) == Some(&BLOCK_START[..]) {
        let packed = u32le(content, at + 10)? as usize;
        if packed == 0 {
            let mark = [at + 18, at + FRAME].into_iter().find(|m| content.get(*m..*m + 2) == Some(&MARK[..]))?;
            return mark_sizes(content, mark).map(|_| (blocks, mark));
        }
        let end = at + FRAME + packed.checked_sub(8)?;
        if content.get(end..end + 2) != Some(&BLOCK_END[..]) || u32le(content, end + 2) != Some(packed as u32) {
            return None;
        }
        blocks.push((at, end));
        at = end + 6;
    }
    None
}

// ---------------------------------------------------------------------------------------------
// The container
// ---------------------------------------------------------------------------------------------

const END: u32 = 0xFFFF_FFFE;
const FREE: u32 = 0xFFFF_FFFF;
const FAT_SECTOR: u32 = 0xFFFF_FFFD;
const DIFAT_SECTOR: u32 = 0xFFFF_FFFC;

/// The container written anew with some streams replaced. Names, dates and the order of the
/// directory stay as they are; every stream is laid down in one piece.
pub fn rewrite_container(bytes: &[u8], new: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    let odd = || "The file is laid out in a way BIMCraft cannot write.".to_string();
    let streams = read_container(bytes)?;
    let major = u16le(bytes, 0x1A).ok_or_else(odd)?;
    let shift = u16le(bytes, 0x1E).ok_or_else(odd)? as u32;
    let ss = 1usize << shift;
    let per = ss / 4;
    let cutoff = u32le(bytes, 0x38).ok_or_else(odd)? as usize;
    // the directory, kept as it is but for where streams start and how long they are
    let mut dir = read_chain(bytes, u32le(bytes, 0x30).ok_or_else(odd)?, ss).ok_or_else(odd)?;
    let paths = entry_paths(&dir).ok_or_else(odd)?;
    let mut body: Vec<u8> = vec![];
    let mut fat: Vec<u32> = vec![];
    let mut put = |data: &[u8], fat: &mut Vec<u32>| -> u32 {
        if data.is_empty() {
            return END;
        }
        let start = fat.len();
        let n = data.len().div_ceil(ss);
        body.extend_from_slice(data);
        body.resize((start + n) * ss, 0);
        for i in 0..n {
            fat.push(if i + 1 == n { END } else { (start + i + 1) as u32 });
        }
        start as u32
    };
    let (mut mini, mut minifat): (Vec<u8>, Vec<u32>) = (vec![], vec![]);
    for (i, path) in &paths {
        let data: &[u8] = match new.get(path) {
            Some(d) => d,
            None => &streams.iter().find(|s| s.name == *path).ok_or_else(odd)?.data,
        };
        let start = if data.len() >= cutoff {
            put(data, &mut fat)
        } else if data.is_empty() {
            END
        } else {
            let start = minifat.len();
            let n = data.len().div_ceil(64);
            mini.extend_from_slice(data);
            mini.resize((start + n) * 64, 0);
            for k in 0..n {
                minifat.push(if k + 1 == n { END } else { (start + k + 1) as u32 });
            }
            start as u32
        };
        set_entry(&mut dir, *i, start, data.len() as u64);
    }
    let mini_start = put(&mini, &mut fat);
    set_entry(&mut dir, 0, mini_start, mini.len() as u64);
    let mut minifat_bytes: Vec<u8> = minifat.iter().flat_map(|v| v.to_le_bytes()).collect();
    while minifat_bytes.len() % ss != 0 {
        minifat_bytes.extend_from_slice(&FREE.to_le_bytes());
    }
    let minifat_start = put(&minifat_bytes, &mut fat);
    let dir_start = put(&dir, &mut fat);
    // the allocation table must also cover itself and the list of its own sectors
    let used = fat.len();
    let (mut n_fat, mut n_difat) = (0usize, 0usize);
    loop {
        let want = (used + n_fat + n_difat).div_ceil(per);
        let list = want.saturating_sub(109).div_ceil(per - 1);
        if want == n_fat && list == n_difat {
            break;
        }
        (n_fat, n_difat) = (want, list);
    }
    fat.extend(std::iter::repeat(FAT_SECTOR).take(n_fat));
    fat.extend(std::iter::repeat(DIFAT_SECTOR).take(n_difat));
    fat.resize(n_fat * per, FREE);
    let fat_at: Vec<u32> = (used..used + n_fat).map(|n| n as u32).collect();
    let mut out = vec![0u8; ss];
    out[..512].copy_from_slice(bytes.get(..512).ok_or_else(odd)?);
    let mut head = |o: usize, v: u32| out[o..o + 4].copy_from_slice(&v.to_le_bytes());
    head(0x28, if major >= 4 { (dir.len() / ss) as u32 } else { 0 });
    head(0x2C, n_fat as u32);
    head(0x30, dir_start);
    head(0x3C, minifat_start);
    head(0x40, (minifat_bytes.len() / ss) as u32);
    head(0x44, if n_difat > 0 { (used + n_fat) as u32 } else { END });
    head(0x48, n_difat as u32);
    for i in 0..109 {
        head(0x4C + i * 4, fat_at.get(i).copied().unwrap_or(FREE));
    }
    out.extend_from_slice(&body);
    out.extend(fat.iter().flat_map(|v| v.to_le_bytes()));
    for k in 0..n_difat {
        for i in 0..per - 1 {
            out.extend_from_slice(&fat_at.get(109 + k * (per - 1) + i).copied().unwrap_or(FREE).to_le_bytes());
        }
        out.extend_from_slice(&(if k + 1 == n_difat { END } else { (used + n_fat + k + 1) as u32 }).to_le_bytes());
    }
    if out.len() as u64 >= 0x7FFF_FF00 {
        return Err("The file would be larger than 2 GB, which BIMCraft does not write.".into());
    }
    Ok(out)
}

fn set_entry(dir: &mut [u8], i: usize, start: u32, size: u64) {
    let e = &mut dir[i * 128..i * 128 + 128];
    e[0x74..0x78].copy_from_slice(&start.to_le_bytes());
    e[0x78..0x80].copy_from_slice(&size.to_le_bytes());
}

/// The bytes of a chain of sectors.
fn read_chain(bytes: &[u8], start: u32, ss: usize) -> Option<Vec<u8>> {
    let sector = |n: u32| bytes.get((n as usize + 1) * ss..(n as usize + 2) * ss);
    let mut tables: Vec<u32> = (0..109).filter_map(|i| u32le(bytes, 0x4C + i * 4)).filter(|s| *s < DIFAT_SECTOR).collect();
    let mut next = u32le(bytes, 0x44)?;
    let mut turns = 0;
    while next < DIFAT_SECTOR && turns < 100_000 {
        let s = sector(next)?;
        tables.extend((0..ss / 4 - 1).filter_map(|i| u32le(s, i * 4)).filter(|s| *s < DIFAT_SECTOR));
        next = u32le(s, ss - 4)?;
        turns += 1;
    }
    let mut out = vec![];
    let mut s = start;
    while s < DIFAT_SECTOR {
        out.extend_from_slice(sector(s)?);
        if out.len() > 64 << 20 {
            return None;
        }
        s = u32le(sector(*tables.get(s as usize / (ss / 4))?)?, s as usize % (ss / 4) * 4)?;
    }
    Some(out)
}

/// The place in the directory and the full name of every stream.
fn entry_paths(dir: &[u8]) -> Option<Vec<(usize, String)>> {
    let n = dir.len() / 128;
    let at = |i: usize, o: usize| u32le(dir, i * 128 + o);
    let mut out = vec![];
    let mut seen = vec![false; n];
    let mut stack = vec![(at(0, 0x4C)?, String::new())];
    while let Some((id, prefix)) = stack.pop() {
        let i = id as usize;
        if i >= n || std::mem::replace(&mut seen[i], true) {
            continue;
        }
        let letters = (u16le(dir, i * 128 + 0x40)? as usize).clamp(2, 64) - 2;
        let name = utf16_text(&dir[i * 128..i * 128 + letters]);
        let path = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        stack.push((at(i, 0x44)?, prefix.clone()));
        stack.push((at(i, 0x48)?, prefix));
        match dir[i * 128 + 0x42] {
            1 => stack.push((at(i, 0x4C)?, path)),
            2 => out.push((i, path)),
            _ => {}
        }
    }
    out.sort();
    Some(out)
}

// ---------------------------------------------------------------------------------------------
// The whole file
// ---------------------------------------------------------------------------------------------

/// The partitions' place in order: by number, as the original counts them up.
pub fn partition_number(name: &str) -> u64 {
    name.rsplit('/').next().and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// The bytes of a copy of the file with the changes made, and for each change whether it was
/// made or what was in the way.
pub fn changed_copy(bytes: &[u8], changes: &[Change]) -> Result<(Vec<u8>, Vec<Result<(), &'static str>>), String> {
    // a moved thing stands in two records, the thing itself and how it is drawn: when only one
    // of them could be changed, the copy is made again without that move
    let mut failed: BTreeMap<usize, &'static str> = BTreeMap::new();
    loop {
        let keep: Vec<usize> = (0..changes.len()).filter(|i| !failed.contains_key(i)).collect();
        let some: Vec<Change> = keep.iter().map(|i| changes[*i].clone()).collect();
        let (out, done, halves) = changed_once(bytes, &some)?;
        let before = failed.len();
        for (k, i) in keep.iter().enumerate() {
            // (a thing taken away or copied stands in three records, its header being the third)
            let part = match changes[*i].places.first() {
                Some(Place::Moved(..)) => halves[k] & 3 != 0 && (halves[k] & 3 != 3 || done[k].is_err()),
                Some(Place::Gone | Place::Copied(..) | Place::Retyped(..)) => halves[k] != 0 && (halves[k] != 7 || done[k].is_err()),
                _ => false,
            };
            if part {
                failed.insert(*i, done[k].err().unwrap_or("only a part of it could be changed"));
            }
        }
        if failed.len() == before {
            let mut all: Vec<Result<(), &'static str>> = (0..changes.len()).map(|i| Err(failed.get(&i).copied().unwrap_or(""))).collect();
            for (k, i) in keep.iter().enumerate() {
                all[*i] = done[k];
            }
            return Ok((out, all));
        }
    }
}

type Outcome = (Vec<u8>, Vec<Result<(), &'static str>>, Vec<u8>);
fn changed_once(bytes: &[u8], changes: &[Change]) -> Result<Outcome, String> {
    let streams = read_container(bytes)?;
    let classes = streams.iter().find(|s| s.name == "Formats/Latest").map(|s| stream_blocks(&s.data, 64 << 20)).unwrap_or_default();
    let Some(first) = classes.first().filter(|b| b.verified) else { return Err("The class list could not be unpacked.".into()) };
    let (classes, whole) = read_classes(&first.data);
    let layout = Layout::new(&classes);
    let header = layout.number("ElementHeader");
    if !whole || header == 0 {
        return Err("The class list could not be read.".into());
    }
    let mut done: Vec<Option<Result<(), &'static str>>> = vec![None; changes.len()];
    let mut halves = vec![0u8; changes.len()];
    let mut new: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut parts: Vec<&Stream> = streams.iter().filter(|s| s.name.starts_with("Partitions/")).collect();
    parts.sort_by_key(|s| partition_number(&s.name));
    // things moved, added or taken away: what the file says of them is looked up first
    let mut plan = Plan::default();
    let lists = changes.iter().any(|c| matches!(structural(c), Some((_, _, 1 | 2))));
    let shared = if lists { Shared::read(&streams) } else { None };
    if changes.iter().any(|c| structural(c).is_some()) {
        // (and the things whose records others of their type are written from)
        let donors = changes.iter().filter_map(|c| match c.places.first() {
            Some(Place::Retyped(d, ..)) => Some(*d),
            _ => None,
        });
        let watch = Watch::new(changes.iter().filter(|c| matches!(structural(c), Some((_, _, 1 | 2)))).map(|c| c.id).chain(donors));
        for s in &parts {
            let read = from_pages(&s.data).and_then(|content| look_ahead(&layout, header, &content, changes, &watch, &mut plan));
            plan.unread |= read.is_none();
        }
        settle(&mut plan, changes, &streams, shared.as_ref(), &watch);
    }
    for s in parts {
        // only a stream that can be written back exactly as it was is changed at all
        let Some(content) = from_pages(&s.data) else {
            if changes.is_empty() {
                continue;
            }
            return Err("Part of this file is laid out in a way BIMCraft cannot write (an older release, or damaged).".into());
        };
        if into_pages(&content) != s.data {
            return Err("Part of this file is laid out in a way BIMCraft cannot write.".into());
        }
        if let Some(changed) = change_partition(&layout, header, &content, changes, &plan, &mut done, &mut halves) {
            new.insert(s.name.clone(), into_pages(&changed));
            if unsure(changed.len() % PAGE_DATA) {
                return Err("The changed data came out at a length BIMCraft cannot write yet. Change one more name by a letter and try again.".into());
            }
        }
    }
    // the element table and the lists by category, for what was taken away or added whole
    let made = |i: usize, kind: u8| matches!(structural(&changes[i]), Some((_, _, k)) if k == kind) && done[i] == Some(Ok(())) && halves[i] == 7;
    let gone: Vec<i64> = (0..changes.len()).filter(|i| made(*i, 2)).map(|i| changes[i].id).collect();
    let copies: Vec<(i64, i64)> = (0..changes.len()).filter(|i| made(*i, 1)).filter_map(|i| Some((changes[i].id, *plan.new_ids.get(&i)?))).collect();
    if !gone.is_empty() || !copies.is_empty() {
        let (table, lists) = shared.as_ref().and_then(|s| s.changed(&gone, &copies)).ok_or("The file's list of elements could not be written anew.")?;
        new.insert(TABLE.to_string(), table);
        if let Some(lists) = lists {
            new.insert(LISTS.to_string(), lists);
        }
    }
    let out = rewrite_container(bytes, &new)?;
    Ok((out, done.into_iter().map(|d| d.unwrap_or(Err("the element was not found in the file"))).collect(), halves))
}

/// Reads a finished copy again and compares it with the file it was made from: the same
/// streams, the same elements, and no other element changed. The plain-words reason when not.
pub fn check_copy(before: &[u8], after: &[u8], changes: &[Change]) -> Result<(), String> {
    check_made(before, after, changes, None)
}

/// The same, knowing which of the changes were made: things taken away must be gone from the
/// partitions, the element table and the lists by category, and every copy must stand in all
/// of them, whole, under a new number.
pub fn check_made(before: &[u8], after: &[u8], changes: &[Change], done: Option<&[Result<(), &'static str>]>) -> Result<(), String> {
    use std::collections::HashSet;
    let (a, b) = (read_container(before)?, read_container(after)?);
    if a.len() != b.len() || a.iter().zip(&b).any(|(x, y)| x.name != y.name) {
        return Err("the copy does not hold the same parts".into());
    }
    let may: HashSet<i64> = changes.iter().map(|c| c.id).collect();
    let made = |i: usize, kind: u8| matches!(structural(&changes[i]), Some((_, _, k)) if k == kind) && done.is_none_or(|d| d.get(i).is_some_and(|r| r.is_ok()));
    let gone: HashSet<i64> = (0..changes.len()).filter(|i| made(*i, 2)).map(|i| changes[i].id).collect();
    let copies = (0..changes.len()).filter(|i| made(*i, 1)).count();
    let lists_change = !gone.is_empty() || copies > 0;
    let mut new_ids: HashSet<i64> = HashSet::new();
    if lists_change {
        let odd = || "the list of elements does not hold what it should".to_string();
        let unpacked = |st: &[Stream], name: &str| st.iter().find(|s| s.name == name).and_then(|s| stream_blocks(&s.data, 1 << 30).into_iter().next()).filter(|b| b.verified).map(|b| b.data);
        let rows = |t: &[u8]| -> Option<(Vec<Vec<u8>>, Vec<u8>)> {
            let n = u32le(t, 2)? as usize;
            (t.len() == 6 + n * ROW + TABLE_TAIL).then(|| ((0..n).map(|k| t[6 + k * ROW..6 + (k + 1) * ROW].to_vec()).collect(), t[6 + n * ROW..].to_vec()))
        };
        let id_of = |r: &Vec<u8>| u64le(r, ROW_ID).unwrap_or(0) as i64;
        let (p, p_tail) = unpacked(&a, TABLE).and_then(|t| rows(&t)).ok_or_else(odd)?;
        let (q, q_tail) = unpacked(&b, TABLE).and_then(|t| rows(&t)).ok_or_else(odd)?;
        let kept: Vec<&Vec<u8>> = p.iter().filter(|r| !gone.contains(&id_of(r))).collect();
        let last = u64le(&p_tail, 12).unwrap_or(0) as i64;
        if p.len() - kept.len() != gone.len() || q.len() != kept.len() + copies || kept.iter().zip(&q).any(|(x, y)| *x != y) {
            return Err(odd());
        }
        let added: Vec<i64> = q[kept.len()..].iter().map(id_of).collect();
        if added.iter().zip(added.iter().skip(1)).any(|(x, y)| x >= y) || added.first().is_some_and(|x| *x <= last) {
            return Err(odd());
        }
        let mut tail = p_tail.clone();
        if let Some(most) = added.last() {
            tail[12..20].copy_from_slice(&most.to_le_bytes());
        }
        if tail != q_tail {
            return Err(odd());
        }
        new_ids = added.into_iter().collect();
        let (l, m) = (unpacked(&a, LISTS).ok_or_else(odd)?, unpacked(&b, LISTS).ok_or_else(odd)?);
        let times = |d: &[u8], id: &i64| {
            let key = id.to_le_bytes();
            let (mut from, mut n) = (0, 0);
            while let Some(at) = find_bytes(&d[from..], &key) {
                n += 1;
                from += at + 8;
            }
            n
        };
        // (not every element stands in a list: those that did are out of it, and no copy stands twice)
        let (out, put): (usize, usize) = (gone.iter().map(|g| times(&l, g)).sum(), new_ids.iter().map(|n| times(&m, n)).sum());
        if m.len() + 8 * out != l.len() + 8 * put || gone.iter().any(|g| times(&m, g) != 0) || new_ids.iter().any(|n| times(&m, n) > 1) {
            return Err("the lists by category do not hold what they should".into());
        }
    }
    let mut new_seen: HashMap<i64, usize> = HashMap::new();
    let classes = a.iter().find(|s| s.name == "Formats/Latest").map(|s| stream_blocks(&s.data, 64 << 20)).unwrap_or_default();
    let (classes, _) = read_classes(&classes.first().ok_or("the class list could not be read")?.data);
    let layout = Layout::new(&classes);
    let header = layout.number("ElementHeader");
    for (x, y) in a.iter().zip(&b) {
        if x.data == y.data {
            continue;
        }
        if lists_change && (x.name == TABLE || x.name == LISTS) {
            continue;
        }
        if !x.name.starts_with("Partitions/") {
            return Err(format!("{} changed, though nothing in it should", x.name));
        }
        // the model's own elements, record by record; what follows them must be the same
        let look = |data: &[u8]| -> Option<(Vec<(i64, bool, usize, u32)>, Vec<u8>)> {
            let c = from_pages(data)?;
            let (run, mark) = first_run(&c)?;
            let mut blocks: Vec<Block> = vec![];
            for (at, end) in run {
                blocks.push(gzip_blocks(&c[at + FRAME..end], 1 << 30).pop().filter(|b| b.verified)?);
            }
            let mut list = vec![];
            let walk = for_each_record(&blocks, header, layout.limit, |r| list.push((r.id, r.header, r.data.len(), adler32(r.data))));
            let (m, w) = mark_sizes(&c, mark)?;
            (walk.unknown_blocks == 0).then(|| (list, c[mark + 10 + m + w..].to_vec()))
        };
        let (p, q) = (look(&x.data).ok_or("a part could not be read")?, look(&y.data).ok_or("a changed part does not read back")?);
        for r in q.0.iter().filter(|r| new_ids.contains(&r.0)) {
            *new_seen.entry(r.0).or_insert(0) += 1;
        }
        let (was, is): (Vec<_>, Vec<_>) = (p.0.iter().filter(|r| !gone.contains(&r.0)).collect(), q.0.iter().filter(|r| !new_ids.contains(&r.0)).collect());
        if p.1 != q.1 || was.len() != is.len() {
            return Err("a part holds other elements than before".into());
        }
        if was.iter().zip(&is).any(|(m, n)| (m.0, m.1) != (n.0, n.1) || (m != n && !may.contains(&m.0))) {
            return Err("an element changed that should not have".into());
        }
    }
    // (a copy has a header, the thing itself, and how it is drawn)
    if new_ids.iter().any(|n| new_seen.get(n) != Some(&3)) {
        return Err("a new element is not whole".into());
    }
    Ok(())
}

/// The numbers of elements a partition holds more than once would be ambiguous; used by tests.
#[allow(dead_code)]
pub fn count_elements(bytes: &[u8]) -> Option<HashMap<i64, usize>> {
    let streams = read_container(bytes).ok()?;
    let classes = streams.iter().find(|s| s.name == "Formats/Latest").map(|s| stream_blocks(&s.data, 64 << 20))?;
    let (classes, _) = read_classes(&classes.first()?.data);
    let layout = Layout::new(&classes);
    let header = layout.number("ElementHeader");
    let mut n: HashMap<i64, usize> = HashMap::new();
    for s in streams.iter().filter(|s| s.name.starts_with("Partitions/")) {
        for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
            if !r.header && r.class != 0 {
                *n.entry(r.id).or_insert(0) += 1;
            }
        });
    }
    Some(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rvt::{read_streams, without_page_extras};
    const SAMPLES: &str = "C:/ProgramData/Autodesk/Revit 2027/Samples";
    /// Where the sample projects are: Revit's own folder on Windows, else the copies kept
    /// beside the project for testing.
    fn samples() -> std::path::PathBuf {
        let own = std::path::Path::new(SAMPLES);
        if own.is_dir() { own.to_path_buf() } else { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("handoff/samples") }
    }

    /// For study: where given words stand in a file (`BIMCRAFT_STUDY_WORDS=file|word|word`).
    #[test]
    fn study_words() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_WORDS") else { return };
        let a: Vec<&str> = what.split('|').collect();
        let st = read_streams(std::path::Path::new(a[0])).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        let keys: Vec<(String, Vec<u8>)> = a[1..].iter().map(|t| (t.to_string(), counted(t))).collect();
        let mut first: HashMap<i64, Vec<String>> = Default::default();
        for s in &st {
            let b = stream_blocks(&s.data, 1 << 30);
            if !s.name.starts_with("Partitions/") {
                let all: Vec<u8> = if b.is_empty() { s.data.clone() } else { b.into_iter().flat_map(|b| b.data).collect() };
                for (t, k) in &keys {
                    let n = all.windows(k.len() - 4).filter(|w| **w == k[4..]).count();
                    if n > 0 {
                        println!("{t:?} in {} {n} times", s.name)
                    }
                }
                continue;
            }
            let (mut run, mut inh) = (0, true);
            for_each_record(&b, header, layout.limit, |r| {
                if r.header {
                    if !inh {
                        run += 1
                    }
                    inh = true
                } else {
                    inh = false
                }
                if run > 0 {
                    return;
                }
                if !r.header && r.class != 0 {
                    first.entry(r.id).or_default().push(format!("{}:{}", s.name, r.class));
                }
                for (t, k) in &keys {
                    let n = r.data.windows(k.len()).filter(|w| w == k).count();
                    if n > 0 {
                        let (o, whole) = layout.graph(r);
                        let hold: Vec<String> = o.iter().enumerate().flat_map(|(i, x)| x.vals.iter().map(move |v| (i, x.class, v))).filter(|(_, _, (_, v))| format!("{v:?}").contains(&format!("{t:?}"))).map(|(i, c, (k, _))| format!("{i}:{}.{k}", layout.by_index(c).map(|c| c.name.as_str()).unwrap_or("-"))).collect();
                        println!("{t:?} in {} {} element {} class {} {n} times, whole {whole}, {hold:?}", s.name, if r.header { "header" } else { "data" }, r.id, layout.by_index(r.class).map(|c| c.name.as_str()).unwrap_or("-"));
                    }
                }
            });
        }
        let more: Vec<_> = first.iter().filter(|(_, v)| v.len() > 1).collect();
        println!("{} elements, {} stand more than once; such as {:?}", first.len(), more.len(), more.iter().take(6).collect::<Vec<_>>());
    }

    #[test]
    fn study_notes_kept() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_RTF") else { return };
        let st = read_streams(std::path::Path::new(&what)).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        let note = layout.number("TextNote");
        let (mut all, mut whole_n, mut shown, mut one) = (0, 0, 0, 0);
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
                if r.header || r.class != note || note == 0 {
                    return;
                }
                all += 1;
                let (objs, whole) = layout.graph(r);
                whole_n += whole as usize;
                let wide: Vec<u8> = "{\\rtf".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
                let at = find_bytes(r.data, &wide);
                let narrow = find_bytes(r.data, b"{\\rtf");
                one += narrow.is_some() as usize;
                if shown < 8 && all % 9 == 1 {
                    shown += 1;
                    let from = narrow.or(at).unwrap_or(0);
                    println!("NOTE {} whole {whole} len {} wide {at:?} narrow {narrow:?} before {:02x?}", r.id, r.data.len(), &r.data[from.saturating_sub(12)..from]);
                    let t = crate::rvt_sheets::formatted_text(r.data).unwrap_or_default();
                    println!("   {:?} {}", t.len(), String::from_utf8_lossy(&t).escape_debug());
                    println!("   {:?}", objs.iter().map(|o| format!("{} {:?}", layout.by_index(o.class).map(|c| c.name.as_str()).unwrap_or("-"), o.vals.iter().filter(|v| matches!(v.1, Val::Text(_) | Val::Num(_) | Val::Nums(_) | Val::Int(_))).collect::<Vec<_>>())).collect::<Vec<_>>());
                }
            });
        }
        println!("NOTES {all}, whole {whole_n}, one byte a letter {one}");
    }

    #[test]
    fn study_moves() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_MOVES") else { return };
        let path = std::path::Path::new(&what);
        let mut parts = crate::rvt_parts::Parts::new();
        crate::rvt::read_with(path, &mut |l, r| parts.take(l, r)).unwrap();
        parts.finish();
        let mut want: BTreeMap<i64, i64> = BTreeMap::new();
        let mut per: BTreeMap<i64, usize> = BTreeMap::new();
        for (i, id) in parts.instances.iter().zip(&parts.instance_ids) {
            let cat = parts.category_of(i.symbol_id);
            let n = per.entry(cat).or_insert(0);
            *n += 1;
            if *n == 5 && [-2000080, -2001360, -2001120, -2001160, -2001000, -2000151, -2001140].contains(&cat) {
                want.insert(*id, cat);
            }
        }
        println!("COUNTS {per:?}");
        let st = read_streams(path).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
                let Some(cat) = want.get(&r.id) else { return };
                let (objs, whole) = layout.graph(r);
                println!("REC {} cat {cat} header {} whole {whole} len {}", r.id, r.header, r.data.len());
                for o in objs.iter() {
                    let n: Vec<String> = o.vals.iter().filter(|v| !matches!(v.1, Val::Other | Val::Flag(false))).map(|v| format!("{}={:?}", v.0, v.1)).map(|t| t.chars().take(230).collect()).collect();
                    println!("   {} {}", layout.by_index(o.class).map(|c| c.name.as_str()).unwrap_or("-"), n.join(" "));
                }
            });
        }
    }

    /// For study: which placed families stand free, and how their places are kept.
    #[test]
    fn study_free() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_FREE") else { return };
        let st = read_streams(std::path::Path::new(&what)).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        let (fam, drawn) = (layout.number("FamilyInstance"), layout.number("GElement"));
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        let mut free: HashMap<i64, bool> = HashMap::new();
        let mut shown = 0;
        let name = |c: u16| layout.by_index(c).map(|c| c.name.clone()).unwrap_or_default();
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
                if r.header {
                    return;
                }
                if r.class == fam {
                    let (objs, whole, _) = layout.graph_with_places(r);
                    let e = &objs[0];
                    *seen.entry(format!("all, whole {whole}")).or_insert(0) += 1;
                    if !whole || !e.own(false) {
                        return;
                    }
                    let (host, sup) = (e.int("m_hostId"), e.int("m_superInstanceId"));
                    *seen.entry(format!("host {} super {} sub {} view {}", host != Some(-1), sup != Some(-1), format!("{:?}", e.get("m_subInstTable")).len() > 20, e.int("m_ownerDBViewId") != Some(-1))).or_insert(0) += 1;
                    if host != Some(-1) || sup != Some(-1) {
                        return;
                    }
                    let Some(t) = objs.iter().find(|o| name(o.class) == "InstanceInfo") else { return };
                    let (Some(or), Some(m)) = (t.part_nums("m_Trf", "m_or", 3), t.part_nums("m_Trf", "m_3x3", 9)) else { return };
                    let (Some(o), Some(d), Some(z)) = (e.nums("m_instOrigin", 3), e.nums("m_RefDir", 3), e.nums("m_zAxis", 3)) else { return };
                    let near = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
                    let turned = !near(&m[..3], &[1.0, 0.0, 0.0]);
                    let plain = near(&or[..2], &o[..2]);
                    let grouped = objs.iter().any(|o| name(o.class) == "ElementGroupMembership");
                    *seen.entry(format!("FREE grouped {grouped} origin same xy {plain} z {} turned {turned} dir is x {} z-axis same {}", near(&or[2..], &o[2..]), near(d, &m[..3]), near(z, &m[6..]))).or_insert(0) += 1;
                    if plain && !grouped {
                        for o in &objs {
                            *seen.entry(format!("CLASS {}", name(o.class))).or_insert(0) += 1;
                        }
                        free.insert(r.id, true);
                    } else if shown < 8 {
                        shown += 1;
                        println!("{} or {or:?} inst {o:?} 3x3 {m:?} dir {d:?}", r.id);
                    }
                } else if free.contains_key(&r.id) {
                    let (objs, whole) = layout.graph(r);
                    let mut c: Vec<String> = objs.iter().map(|o| name(o.class)).collect();
                    c.dedup();
                    c.truncate(6);
                    *seen.entry(format!("DRAWN {} whole {whole} {c:?}", r.class == drawn)).or_insert(0) += 1;
                }
            });
        }
        for s in &seen {
            println!("{s:?}");
        }
    }

    /// For study: the placed families that stand by themselves, with their type's name and the
    /// fields that might say which type they are (BIMCRAFT_STUDY_TYPES = a file).
    #[test]
    fn study_types() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_TYPES") else { return };
        let st = read_streams(std::path::Path::new(&what)).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        let fam = layout.number("FamilyInstance");
        let name = |c: u16| layout.by_index(c).map(|c| c.name.clone()).unwrap_or_default();
        let mut by_type: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
                if r.header || r.class != fam {
                    return;
                }
                let (objs, whole, _) = layout.graph_with_places(r);
                let e = &objs[0];
                if !whole || e.int("m_hostId") != Some(-1) || e.int("m_superInstanceId") != Some(-1) || e.int("m_ownerDBViewId") != Some(-1) || objs.iter().any(|o| name(o.class) == "ElementGroupMembership") {
                    return;
                }
                let ty = format!("{}", e.int("m_masterSymbolId").unwrap_or(-1));
                let fields: Vec<String> = e.vals.iter().filter(|(k, _)| k.to_lowercase().contains("sym") || k.to_lowercase().contains("type") || k.to_lowercase().contains("fam")).map(|(k, v)| format!("{k}={v:?}")).collect();
                if by_type.values().map(|v| v.len()).sum::<usize>() < 3 {
                    println!("{} {ty}: {}", r.id, fields.join(" ").chars().take(600).collect::<String>());
                    for o in objs.iter().skip(1) {
                        println!("    {} {}", name(o.class), o.vals.iter().map(|(k, v)| format!("{k}={v:?}")).collect::<Vec<_>>().join(" ").chars().take(300).collect::<String>());
                    }
                }
                by_type.entry(ty).or_default().push(r.id);
            });
        }
        for (t, ids) in &by_type {
            println!("TYPE {t}: {} {:?}", ids.len(), &ids[..ids.len().min(6)]);
        }
    }

    /// For study: every value of some things' records (BIMCRAFT_STUDY_DUMP = a sample's file
    /// name, then the things' numbers), with each thing's height above its level as BIMCraft has it.
    #[test]
    fn study_dump() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_DUMP") else { return };
        let mut words = what.split_whitespace();
        let source = samples().join(words.next().unwrap());
        let ids: Vec<i64> = words.map(|w| w.parse().unwrap()).collect();
        let (f, extras) = crate::orig::read_all(&source).unwrap();
        let (d, _) = crate::orig::to_doc_with(&f, "Project", &extras);
        for e in d.elems.iter().filter(|e| ids.contains(&e.file_id)) {
            println!("THING {} {} off={} w={} h={} d={} at={:?}", e.file_id, e.ty, e.off, e.w, e.h, e.d, e.pts[0]);
        }
        let st = read_streams(&source).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        let name = |c: u16| layout.by_index(c).map(|c| c.name.clone()).unwrap_or_default();
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
                if r.header || !ids.contains(&r.id) {
                    return;
                }
                let (objs, _, _) = layout.graph_with_places(r);
                println!("RECORD {} {}", r.id, name(r.class));
                for o in &objs {
                    println!("  {}", name(o.class));
                    for (k, v) in &o.vals {
                        println!("    {k}={}", format!("{v:?}").chars().take(400).collect::<String>());
                    }
                }
            });
        }
    }

    /// For study: placed things that can move in a copy, by family, with their types
    /// (BIMCRAFT_STUDY_SWAP = a sample's file name).
    #[test]
    fn study_swap() {
        let Ok(file) = std::env::var("BIMCRAFT_STUDY_SWAP") else { return };
        let source = samples().join(&file);
        let (f, extras) = crate::orig::read_all(&source).unwrap();
        let (mut d, _) = crate::orig::to_doc_with(&f, "Project", &extras);
        d.from_file = FromFile { file: file.clone().into(), size: 0, name: "Project".into() };
        let same = d.clone();
        let mut fams: BTreeMap<(String, String), BTreeMap<String, Vec<i64>>> = BTreeMap::new();
        for e in d.elems.iter_mut().filter(|e| e.pts.len() == 1 && e.file_id != 0 && !e.linked && !matches!(e.kind, Kind::Text | Kind::Door | Kind::Window | Kind::Room)) {
            e.pts[0].x += 1.0;
            fams.entry((format!("{:?}", e.kind), e.family.clone())).or_default().entry(e.ty.clone()).or_default().push(e.file_id);
        }
        let (changes, _) = find_changes(&same, &d, &extras.sheets.project);
        let to = std::env::temp_dir().join(format!("bimcraft-swap-{}.rvt", std::process::id()));
        let lines = save_copy(&source, &d, &to).unwrap();
        let _ = std::fs::remove_file(&to);
        let moved: std::collections::HashSet<String> = lines.iter().filter(|l| l.contains(" moved (")).map(|l| l.trim().to_string()).collect();
        println!("{} changes, {} moved", changes.len(), moved.len());
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for l in moved.iter() {
            *kinds.entry(l.split(" moved (").nth(1).unwrap_or("").to_string()).or_default() += 1;
        }
        println!("{kinds:#?}");
        for l in lines.iter().filter(|l| l.starts_with("   ") && !l.contains(" moved (")).take(30) {
            println!("  {l}");
        }
        for ((kind, fam), types) in fams.iter().filter(|(_, t)| t.len() > 1) {
            let t: Vec<String> = types.iter().map(|(t, ids)| format!("{t} x{} {:?}", ids.len(), &ids[..ids.len().min(3)])).collect();
            println!("{kind} {fam}: {}", t.join(" | "));
        }
    }

    /// For study: everything the file keeps for some elements (`file|number|number`).
    #[test]
    fn study_elements() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_ELEMENTS") else { return };
        let a: Vec<&str> = what.split('|').collect();
        let want: Vec<i64> = a[1..].iter().filter_map(|t| t.parse().ok()).collect();
        let st = read_streams(std::path::Path::new(a[0])).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
                if !want.contains(&r.id) {
                    return;
                }
                let (objs, whole) = layout.graph(r);
                println!("REC {} header {} whole {whole} len {}", r.id, r.header, r.data.len());
                if r.header {
                    let nums: Vec<(usize, f64)> = (0..r.data.len().saturating_sub(8)).filter_map(|o| u64le(r.data, o).map(|b| (o, f64::from_bits(b)))).filter(|(_, x)| x.abs() > 1e-3 && x.abs() < 1e5 && x.to_bits().trailing_zeros() < 40).collect();
                    println!("   possible numbers {nums:?}");
                }
                for o in objs.iter() {
                    let n: Vec<String> = o.vals.iter().filter(|v| !matches!(v.1, Val::Flag(false))).map(|v| format!("{}={:?}", v.0, v.1)).filter(|t| !t.contains("=Ref(0, 0)")).map(|t| t.chars().take(330).collect()).collect();
                    println!("   {} {}", layout.by_index(o.class).map(|c| c.name.as_str()).unwrap_or("-"), n.join(" "));
                }
            });
        }
    }

    #[test]
    fn study_sets() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_SETS") else { return };
        let st = read_streams(std::path::Path::new(&what)).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        let mut shown = 0;
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            let c = from_pages(&s.data).unwrap();
            let (run, _) = first_run(&c).unwrap();
            let mut kinds = vec![];
            for (at, end) in &run {
                let f = &c[*at..*at + FRAME];
                let b = gzip_blocks(&c[at + FRAME..*end], 1 << 30).pop().unwrap();
                let w = |o| u32le(f, o).unwrap();
                if w(2) != 4 {
                    kinds.push(format!("{}:{}r sum {} unpacked {} starts {:02x?} ends {:02x?}", w(2), w(6), w(14), b.data.len(), &b.data[..20.min(b.data.len())], &b.data[b.data.len().saturating_sub(8)..]));
                }
            }
            for k in kinds.iter().take(14) {
                println!("{} {k}", s.name);
            }
            for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
                if r.header || r.class == 0 {
                    return;
                }
                let name = layout.by_index(r.class).map(|c| c.name.clone()).unwrap_or_default();
                if !["SWall", "FamilyInstance", "RoomElem", "Floor"].contains(&name.as_str()) {
                    return;
                }
                let (objs, whole, p) = layout.graph_with_places(r);
                let Some(link) = objs[0].link("m_pParamValueSetAString").filter(|_| whole) else {
                    *seen.entry(format!("{name} without")).or_insert(0) += 1;
                    return;
                };
                *seen.entry(format!("{name} with")).or_insert(0) += 1;
                let set = &objs[link];
                *seen.entry(format!("set class {} place {link} first references {:?}", layout.by_index(set.class).map(|c| c.name.as_str()).unwrap_or(""), p.spots.iter().take(5).map(|s| s.1 as i32).collect::<Vec<_>>())).or_insert(0) += 1;
                if shown < 12 {
                    shown += 1;
                    let end = p.starts.get(link + 1).copied().unwrap_or(r.data.len());
                    println!("{name} {} rows {:?} bytes {:02x?} own links {:?}", r.id, set_rows(&objs).map(|r| r.into_iter().map(|r| r.0).collect::<Vec<_>>()), &r.data[p.starts[link]..end.min(p.starts[link] + 60)], objs[0].links);
                }
            });
        }
        let mut seen: Vec<_> = seen.into_iter().collect();
        seen.sort_by_key(|s| std::cmp::Reverse(s.1));
        for s in seen.iter().take(40) {
            println!("{s:?}");
        }
    }

    /// For study: the placed things that stand by themselves, with the numbers their records
    /// hold (`BIMCRAFT_STUDY_PLAIN=file`), to find two of one family with different types.
    #[test]
    fn study_plain() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_PLAIN") else { return };
        let st = read_streams(std::path::Path::new(&what)).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        let fam = layout.number("FamilyInstance");
        let name = |c: u16| layout.by_index(c).map(|c| c.name.clone()).unwrap_or_default();
        let plain = ["FamilyInstance", "ParamValueSetAString", "ParamValueSetDouble", "ParamValueSetInt", "ParamValueSetElementId", "GeomTable", "CellList", "InstanceInfo", "FamilyParams", "FamInstDesignPropertyManager", "FamilyInstancePatternHelper", "ElectricalFamInstDesignPropertyManager", "AnalyticalSpaceBoundingCell", "AnalyticalElementParametersCell"];
        let table = stream_blocks(&st.iter().find(|s| s.name == "Global/ElemTable").unwrap().data, 1 << 30);
        let d = &table[0].data;
        let listed: std::collections::HashSet<i64> = (0..u32le(d, 2).unwrap() as usize).filter_map(|k| u64le(d, 6 + k * 40)).map(|v| v as i64).collect();
        let mut rows: Vec<(i64, i64, String)> = vec![];
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
                if r.header || r.class != fam || !listed.contains(&r.id) {
                    return;
                }
                let (objs, whole) = layout.graph(r);
                let e = &objs[0];
                if !whole || e.int("m_ownerDBViewId") != Some(-1) || objs.iter().any(|o| !plain.contains(&name(o.class).as_str())) {
                    return;
                }
                let ints: Vec<String> = e.vals.iter().filter_map(|v| if let Val::Int(n) = v.1 { Some(format!("{}={n}", v.0)) } else { None }).filter(|t| !t.ends_with("=-1") && !t.ends_with("=0")).collect();
                let sym = e.vals.iter().find_map(|v| if let Val::Int(n) = v.1 { (v.0.to_lowercase().contains("symbol")).then_some(n) } else { None }).unwrap_or(0);
                rows.push((sym, r.id, format!("len {} host {:?} {}", r.data.len(), e.int("m_hostId"), ints.join(" "))));
            });
        }
        rows.sort();
        println!("{} plain things", rows.len());
        for r in rows.iter().take(60) {
            println!("PLAIN type {} id {} {}", r.0, r.1, r.2.chars().take(300).collect::<String>());
        }
    }

    /// For study: how the records of a partition are laid out in blocks, whether they stand in
    /// the order of their numbers, and where else the numbers of some elements are named
    /// (`BIMCRAFT_STUDY_BLOCKS=file|number|number`).
    #[test]
    fn study_blocks() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_BLOCKS") else { return };
        let a: Vec<&str> = what.split('|').collect();
        let want: Vec<i64> = a[1..].iter().filter_map(|t| t.parse().ok()).collect();
        let st = read_streams(std::path::Path::new(a[0])).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        let name = |c: u16| layout.by_index(c).map(|c| c.name.clone()).unwrap_or_default();
        for s in st.iter().filter(|s| !s.name.starts_with("Partitions/") && s.name.starts_with("Global/")) {
            let data: Vec<u8> = stream_blocks(&s.data, 1 << 30).into_iter().flat_map(|b| b.data).collect();
            for id in &want {
                let n = (0..data.len().saturating_sub(8)).filter(|o| u64le(&data, *o) == Some(*id as u64)).count();
                println!("GLOBAL {} names {id} {n} time(s)", s.name);
            }
        }
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            let content = from_pages(&s.data).unwrap();
            let (run, mark) = first_run(&content).unwrap();
            println!("PART {} blocks in the first run {} mark at {} of {}", s.name, run.len(), mark, content.len());
            let mut last = [i64::MIN; 2];
            let mut sorted = [true; 2];
            let mut lines = vec![];
            for (k, (at, end)) in run.iter().enumerate() {
                let kind = u32le(&content, at + 2).unwrap();
                let count = u32le(&content, at + 6).unwrap();
                let size = u32le(&content, at + 14).unwrap();
                let Some(b) = gzip_blocks(&content[at + FRAME..*end], 1 << 30).pop() else { continue };
                let mut ids: Vec<(i64, bool, u16, usize)> = vec![];
                let mut o = 0;
                while o < b.data.len() {
                    match frame(&b.data, o, header, layout.limit) {
                        Frame::Whole { id, start, end, header: h } => {
                            ids.push((id, h, u16le(&b.data, start).unwrap_or(0), end - start));
                            let rec = &b.data[start..end];
                            for w in &want {
                                let n = (0..rec.len().saturating_sub(7)).filter(|o| u64le(rec, *o) == Some(*w as u64)).count();
                                if n > 0 {
                                    println!("NAMED {w} in record of {id} header {h} class {} {n} time(s), block {k}", name(u16le(rec, 0).unwrap_or(0)));
                                }
                            }
                            o = end + 4;
                        }
                        _ => break,
                    }
                }
                for (id, h, _, _) in &ids {
                    let i = *h as usize;
                    if *id < last[i] {
                        sorted[i] = false;
                    }
                    last[i] = *id;
                }
                lines.push(format!("block {k} kind {kind} count {count} size {size} data {} read {} headers {} first {:?} last {:?} frame {:02x?}", b.data.len(), ids.len(), ids.iter().filter(|i| i.1).count(), ids.first().map(|i| i.0), ids.last().map(|i| i.0), &content[at + 18..at + FRAME]));
            }
            println!("   elements in order {} headers in order {}", sorted[0], sorted[1]);
            for l in lines.iter().take(8).chain(lines.iter().rev().take(6).rev()) {
                println!("   {l}");
            }
        }
    }

    /// For study: the picture files a project names, and where (`BIMCRAFT_STUDY_PICTURES=file`).
    #[test]
    fn study_pictures() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_PICTURES") else { return };
        let st = read_streams(std::path::Path::new(&what)).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        let name = |c: u16| layout.by_index(c).map(|c| c.name.clone()).unwrap_or_default();
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        let mut shown = 0;
        fn texts(v: &Val, out: &mut Vec<String>) {
            match v {
                Val::Text(t) => out.push(t.clone()),
                Val::Rows(rows) => rows.iter().flatten().for_each(|(_, v)| texts(v, out)),
                _ => {}
            }
        }
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
                if r.header || r.class == 0 {
                    return;
                }
                // (cheap look first: the letters of a picture file's ending, two bytes each)
                let has = |e: &str| {
                    let k: Vec<u8> = e.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
                    find_bytes(r.data, &k).is_some()
                };
                if ![".png", ".jpg", ".PNG", ".JPG", ".bmp", ".tif", ".jpeg"].iter().any(|e| has(e)) {
                    return;
                }
                let (objs, whole) = layout.graph(r);
                *seen.entry(format!("{} whole {whole}", name(r.class))).or_insert(0) += 1;
                for o in &objs {
                    for (k, v) in &o.vals {
                        let mut t = vec![];
                        texts(v, &mut t);
                        for t in t.iter().filter(|t| t.to_lowercase().contains(".png") || t.to_lowercase().contains(".jpg") || t.to_lowercase().contains(".bmp") || t.to_lowercase().contains(".tif")) {
                            if shown < 60 {
                                shown += 1;
                                println!("PICTURE {} {}.{k} = {:?}", r.id, name(o.class), t.chars().take(200).collect::<String>());
                            }
                        }
                    }
                }
                if shown < 60 && !whole {
                    println!("PICTURE {} {} not read whole, {} bytes, {} objects", r.id, name(r.class), r.data.len(), objs.len());
                }
            });
        }
        for s in &seen {
            println!("SEEN {s:?}");
        }
    }

    /// For study: how the shared parts of a file are stored, and what stands around the
    /// numbers of some elements in them (`BIMCRAFT_STUDY_GLOBAL=file|number|number`).
    #[test]
    fn study_global() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_GLOBAL") else { return };
        let a: Vec<&str> = what.split('|').collect();
        let want: Vec<i64> = a[1..].iter().filter_map(|t| t.parse().ok()).collect();
        let st = read_streams(std::path::Path::new(a[0])).unwrap();
        for s in st.iter().filter(|s| !s.name.starts_with("Partitions/")) {
            let paged = from_pages(&s.data);
            let content = paged.clone().unwrap_or_else(|| s.data.clone());
            let starts: Vec<usize> = (0..content.len().saturating_sub(3)).filter(|o| content[*o..*o + 3] == [0x1F, 0x8B, 0x08]).take(6).collect();
            let blocks = stream_blocks(&s.data, 1 << 30);
            println!("STREAM {} stored {} paged {:?} same again {} gzip at {starts:?} blocks {} sizes {:?} verified {:?}", s.name, s.data.len(), paged.as_ref().map(|c| c.len()), paged.as_ref().is_some_and(|c| into_pages(c) == s.data), blocks.len(), blocks.iter().map(|b| b.data.len()).take(6).collect::<Vec<_>>(), blocks.iter().map(|b| b.verified).take(6).collect::<Vec<_>>());
            println!("   first bytes {:02x?}", &content[..content.len().min(40)]);
            println!("   last bytes {:02x?}", &content[content.len().saturating_sub(24)..]);
            if s.name == "Global/ElemTable" {
                // is the packed data the whole stream, and does packing it again give the same bytes?
                if let (Some(at), Some(b)) = (starts.first(), blocks.first()) {
                    let again = pack(&b.data);
                    println!("   packed again: {} bytes, stream after the start {}; the same {}", again.len(), content.len() - at, content[*at..].starts_with(&again));
                }
            }
            if !s.name.starts_with("Global/") || s.name == "Global/ElemTable" {
                continue;
            }
            let data: Vec<u8> = blocks.into_iter().flat_map(|b| b.data).collect();
            // lists of rising numbers: where each starts, how many, what stands before and after
            if s.name == "Global/Latest" {
                let table = stream_blocks(&st.iter().find(|s| s.name == "Global/ElemTable").unwrap().data, 1 << 30);
                let t = &table[0].data;
                let rows = u32le(t, 2).unwrap() as usize;
                let listed: std::collections::HashSet<i64> = (0..rows).filter_map(|k| u64le(t, 6 + k * 40).map(|v| v as i64)).collect();
                println!("   the element table has {rows} rows; its first bytes {:02x?}; its tail {:02x?}", &t[..6], &t[6 + rows * 40..]);
                let mut o = 0;
                let mut total = 0;
                while o + 16 <= data.len() {
                    let mut n = 1;
                    let v = |k: usize| u64le(&data, o + k * 8).map(|v| v as i64);
                    while let (Some(a), Some(b)) = (v(n - 1), v(n)) {
                        if a > 0 && b > a && b < 1 << 40 {
                            n += 1;
                        } else {
                            break;
                        }
                    }
                    if n >= 24 {
                        let known = (0..n).filter(|k| listed.contains(&v(*k).unwrap())).count();
                        println!("   LIST at {o}: {n} numbers {}..{} ({known} of them in the element table); before {:02x?}; after {:02x?}", v(0).unwrap(), v(n - 1).unwrap(), &data[o.saturating_sub(24)..o], &data[o + n * 8..(o + n * 8 + 24).min(data.len())]);
                        total += n;
                        o += n * 8;
                    } else {
                        o += 1;
                    }
                }
                println!("   numbers in lists: {total}");
            }
            for id in &want {
                for o in (0..data.len().saturating_sub(8)).filter(|o| u64le(&data, *o) == Some(*id as u64)) {
                    let from = o.saturating_sub(48);
                    let near: Vec<i64> = (0..14).filter_map(|k| u64le(&data, from + k * 8).map(|v| v as i64)).collect();
                    println!("   {id} at {o} of {}: {near:?}", data.len());
                }
            }
        }
    }

    /// For study: a changed copy of a file, to try in the original
    /// (`BIMCRAFT_STUDY_MAKE=file|copy to write|move:number:x:y:turn|level:word`).
    #[test]
    fn study_make() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_MAKE") else { return };
        let a: Vec<&str> = what.split('|').collect();
        let bytes = std::fs::read(a[0]).unwrap();
        let mut changes: Vec<Change> = vec![];
        for op in &a[2..] {
            let p: Vec<&str> = op.split(':').collect();
            let num = |i: usize| p.get(i).and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0);
            let id = p.get(1).and_then(|t| t.parse::<i64>().ok()).unwrap_or(0);
            match p[0] {
                "move" => changes.push(Change { id, places: vec![Place::Moved([0.0; 3], [num(2), num(3), num(4)], -1)], from: String::new(), to: String::new(), what: op.to_string() }),
                "copy" => changes.push(Change { id, places: vec![Place::Copied([0.0; 3], [num(2), num(3), num(4)], -1)], from: String::new(), to: String::new(), what: op.to_string() }),
                "gone" => changes.push(Change { id, places: vec![Place::Gone], from: String::new(), to: String::new(), what: op.to_string() }),
                "level" => {
                    let st = read_container(&bytes).unwrap();
                    let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
                    let (classes, _) = read_classes(&blocks[0].data);
                    let layout = Layout::new(&classes);
                    let (header, level) = (layout.number("ElementHeader"), layout.number("Level"));
                    let mut found: Option<(i64, String)> = None;
                    for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
                        for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
                            if !r.header && r.class == level && found.is_none() {
                                found = layout.graph(r).0.first().and_then(|o| o.text("m_text")).map(|t| (r.id, t.to_string()));
                            }
                        });
                    }
                    let (id, name) = found.unwrap();
                    changes.push(Change { id, places: vec![Place::Own("m_text")], from: name.clone(), to: format!("{name} {}", p[1]), what: format!("level {id} {name}") });
                }
                _ => panic!("unknown: {op}"),
            }
        }
        {
            let st = read_container(&bytes).unwrap();
            for name in [TABLE, LISTS] {
                let s = st.iter().find(|s| s.name == name).unwrap();
                let content = from_pages(&s.data).unwrap();
                let blocks = stream_blocks(&s.data, 1 << 30);
                println!("SHARED {name}: blocks {} offset {} verified {} size at the end {:?} data {} gzip {:02x?}", blocks.len(), blocks[0].offset, blocks[0].verified, u32le(&content, content.len() - 4), blocks[0].data.len(), &content[8..11]);
            }
            let shared = Shared::read(&st);
            println!("SHARED read {}", shared.is_some());
            if let Some(s) = &shared {
                for c in &changes {
                    println!("SHARED {} row {:?} list {:?} last number {}", c.id, s.row(c.id), list_place(&s.lists, c.id), s.next());
                }
            } else {
                let t = stream_blocks(&st.iter().find(|s| s.name == TABLE).unwrap().data, 1 << 30).remove(0).data;
                let rows = u32le(&t, 2).unwrap() as usize;
                let id = |k: usize| u64le(&t, 6 + k * ROW).unwrap() as i64;
                let unsorted: Vec<(usize, i64, i64)> = (1..rows).filter(|k| id(k - 1) >= id(*k)).map(|k| (k, id(k - 1), id(k))).take(5).collect();
                println!("SHARED table {} rows {rows} wanted {} unsorted {unsorted:?} last number {:?} last row {}", t.len(), 6 + rows * ROW + TABLE_TAIL, u64le(&t, 6 + rows * ROW + 12), id(rows - 1));
            }
        }
        let (copy, done) = changed_copy(&bytes, &changes).unwrap();
        for (c, d) in changes.iter().zip(&done) {
            println!("MADE {} {:?}: {d:?}", c.what, c.places[0]);
        }
        println!("CHECK {:?}", check_made(&bytes, &copy, &changes, Some(&done)));
        // what BIMCraft itself reads from the copy
        let ids = |bytes: &[u8]| -> Vec<i64> {
            let st = read_container(bytes).unwrap();
            let t = stream_blocks(&st.iter().find(|s| s.name == TABLE).unwrap().data, 1 << 30).remove(0).data;
            (0..u32le(&t, 2).unwrap() as usize).filter_map(|k| u64le(&t, 6 + k * ROW + ROW_ID).map(|v| v as i64)).collect()
        };
        {
            let st = read_container(&bytes).unwrap();
            let t = stream_blocks(&st.iter().find(|s| s.name == TABLE).unwrap().data, 1 << 30).remove(0).data;
            let rows = u32le(&t, 2).unwrap() as usize;
            let col = |k: usize, o: usize| u64le(&t, 6 + k * ROW + o).unwrap() as i64;
            let word = |k: usize, o: usize| u32le(&t, 6 + k * ROW + o).unwrap();
            let want = [55476747i64, 55477272, 55477522, 55477572, 54341724, 42482285, 42493001];
            for k in (0..rows).filter(|k| want.contains(&col(*k, 0)) || want.contains(&col(*k, 20)) || want.contains(&col(*k, 28))) {
                println!("WANT ROW {k}: {} saves {} {} {} second {} third {} last {}", col(k, 0), word(k, 8), word(k, 12), word(k, 16), col(k, 20), col(k, 28), word(k, 36));
            }
            let firsts: std::collections::HashSet<i64> = (0..rows).map(|k| col(k, 0)).collect();
            let seconds: std::collections::HashSet<i64> = (0..rows).map(|k| col(k, 20)).collect();
            println!("SETS first numbers that are no second number {}; second numbers that are no first number {}", firsts.iter().filter(|v| !seconds.contains(v)).count(), seconds.iter().filter(|v| !firsts.contains(v)).count());
            let distinct: std::collections::HashSet<i64> = (0..rows).map(|k| col(k, 0)).collect();
            println!("DISTINCT {} of {rows}; highest number {:?}; highest second number {:?}; last handed out {:?}", distinct.len(), distinct.iter().max(), (0..rows).map(|k| col(k, 20)).max(), u64le(&t, 6 + rows * ROW + 12));
            println!("ORDER rows {rows}: not rising by number {}, by the second number {}, by the first save {}; second number other than the number {}", (1..rows).filter(|k| col(k - 1, 0) >= col(*k, 0)).count(), (1..rows).filter(|k| col(k - 1, 20) >= col(*k, 20)).count(), (1..rows).filter(|k| word(k - 1, 8) > word(*k, 8)).count(), (0..rows).filter(|k| col(*k, 0) != col(*k, 20)).count());
            for k in (0..rows).filter(|k| changes.iter().any(|c| c.id == col(*k, 0))).chain(rows - 3..rows).chain(2955..2959) {
                println!("ROW {k}: {} saves {} {} {} second {} third {} last {}", col(k, 0), word(k, 8), word(k, 12), word(k, 16), col(k, 20), col(k, 28), word(k, 36));
            }
        }
        let (was, is) = (ids(&bytes), ids(&copy));
        println!("ROWS {} then {}; new {:?}; gone {:?}", was.len(), is.len(), is.iter().filter(|i| !was.contains(i)).collect::<Vec<_>>(), was.iter().filter(|i| !is.contains(i)).collect::<Vec<_>>());
        std::fs::write(a[1], &copy).unwrap();
        println!("WROTE {} bytes to {} (the file was {})", copy.len(), a[1], bytes.len());
    }

    /// For study: the parts of a file with their sizes, and the rows of the element table
    /// beside where each element's records stand (`BIMCRAFT_STUDY_TABLE=file|number|number`).
    #[test]
    fn study_table() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_TABLE") else { return };
        let a: Vec<&str> = what.split('|').collect();
        let want: Vec<i64> = a[1..].iter().filter_map(|t| t.parse().ok()).collect();
        let st = read_streams(std::path::Path::new(a[0])).unwrap();
        for s in &st {
            let blocks = stream_blocks(&s.data, 1 << 30);
            println!("STREAM {} stored {} blocks {} unpacked {} verified {}", s.name, s.data.len(), blocks.len(), blocks.iter().map(|b| b.data.len()).sum::<usize>(), blocks.iter().filter(|b| b.verified).count());
        }
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        // where each element's records stand: partition, how many records, their sizes
        let mut at: HashMap<i64, Vec<(u64, bool, u16, usize)>> = HashMap::new();
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            let n = partition_number(&s.name);
            for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| at.entry(r.id).or_default().push((n, r.header, r.class, r.data.len())));
        }
        let t = stream_blocks(&st.iter().find(|s| s.name == "Global/ElemTable").unwrap().data, 1 << 30);
        for (k, b) in t.iter().enumerate() {
            println!("TABLE block {k} len {} verified {} head {:02x?}", b.data.len(), b.verified, &b.data[..b.data.len().min(24)]);
        }
        let d = &t[0].data;
        let n = u32le(d, 2).unwrap() as usize;
        println!("rows {n}, bytes after the rows {}", d.len() as i64 - 6 - n as i64 * 40);
        println!("tail {:02x?}", &d[(6 + n * 40).min(d.len())..d.len().min(6 + n * 40 + 64)]);
        // each column of four bytes: how many different values, the least and the most
        for col in 0..10 {
            let mut vals: Vec<u32> = (0..n).filter_map(|k| u32le(d, 6 + k * 40 + col * 4)).collect();
            vals.sort();
            let (lo, hi) = (vals.first().copied().unwrap_or(0), vals.last().copied().unwrap_or(0));
            vals.dedup();
            println!("column {col}: {} different, {lo}..{hi}, some {:?}", vals.len(), &vals[..vals.len().min(8)]);
        }
        let mut ids: Vec<i64> = (0..n).filter_map(|k| u64le(d, 6 + k * 40)).map(|v| v as i64).collect();
        println!("ids sorted in the table: {}, least {:?}, most {:?}", ids.windows(2).all(|w| w[0] < w[1]), ids.first(), ids.last());
        let in_table: std::collections::HashSet<i64> = ids.iter().copied().collect();
        println!("elements with records but no row: {}, rows without records: {}", at.keys().filter(|i| !in_table.contains(i)).count(), ids.iter().filter(|i| !at.contains_key(i)).count());
        ids.truncate(6);
        for id in ids.iter().chain(&want) {
            let Some(k) = (0..n).find(|k| u64le(d, 6 + k * 40) == Some(*id as u64)) else {
                println!("ROW {id}: none; records {:?}", at.get(id));
                continue;
            };
            let row = &d[6 + k * 40..6 + k * 40 + 40];
            let cols: Vec<u32> = (2..10).filter_map(|c| u32le(row, c * 4)).collect();
            println!("ROW {id} (row {k}): {cols:?}; records {:?}", at.get(id));
        }
    }

    #[test]
    fn study_pages() {
        let Ok(dir) = std::env::var("BIMCRAFT_STUDY_PAGES") else { return };
        for f in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "rte" || e == "rfa" || e == "rvt")).take(14) {
            for s in read_streams(&f).unwrap().iter().filter(|s| s.name.starts_with("Global/") || s.name.starts_with("Formats/")) {
                let c = without_page_extras(&s.data);
                let Some(b) = gzip_blocks(&c, 1 << 30).pop() else { continue };
                let mut d = flate2::bufread::DeflateDecoder::new(&c[b.offset + 10..]);
                std::io::copy(&mut d, &mut std::io::sink()).unwrap();
                let end = b.offset + 18 + d.total_in() as usize;
                let n = end % PAGE_DATA;
                let page = &s.data[s.data.len() / (PAGE_DATA + PAGE_EXTRA) * (PAGE_DATA + PAGE_EXTRA)..];
                if page.len() < n { continue }
                let made = with_checks(&page[..n]);
                let diff = made.iter().zip(page).filter(|(a, b)| a != b).count();
                println!("{} n {n} stored {} made {} differ {diff} bytes after {:02x?}", s.name, page.len(), made.len(), &page[n..(n + 6).min(page.len())]);
            }
        }
    }

    /// Changed names, numbers, marks and comments of a sample project go into a copy, and
    /// reading the copy gives the changed project back with nothing else different.
    #[test]
    fn changed_words_come_back() {
        for (file, kinds) in [("Snowdon Towers Sample Structural.rvt", 5), ("Snowdon Towers Sample HVAC.rvt", 5)] {
            let source = samples().join(file);
            if !source.is_file() {
                continue;
            }
            let (f, extras) = crate::orig::read_all(&source).unwrap();
            let (mut d, _) = crate::orig::to_doc_with(&f, "Project", &extras);
            d.from_file = FromFile { file: file.into(), size: 0, name: "Project".into() };
            assert_eq!(find_changes(&d, &d, &extras.sheets.project), (vec![], vec![]), "nothing changed yet");
            let same = d.clone();
            d.levels[0].name = "Lowest floor, with a much longer name than it had".into();
            if let Some(g) = d.grids.first_mut() {
                g.name = "Ω1".into();
            }
            d.info.number = "2026-77".into();
            d.info.name = "Tower with another name".into();
            let v = d.views.iter_mut().find(|v| v.kind == ViewKind::Sheet).unwrap();
            (v.name, v.sheet_no) = ("First sheet".into(), "Z-999".into());
            let v = d.views.iter_mut().find(|v| v.kind == ViewKind::Plan && v.file_id != 0).unwrap();
            v.name = "A plan".into();
            let mut marked = 0;
            for e in d.elems.iter_mut().filter(|e| e.file_id != 0 && e.kind != Kind::Room) {
                if marked < 6 && e.params.iter().any(|p| !p.1.is_empty()) {
                    e.mark = format!("M{marked}");
                    e.comments = format!("Seen {marked}");
                    marked += 1;
                }
            }
            let to = std::env::temp_dir().join(format!("bimcraft-test-{}-{}", std::process::id(), file));
            let lines = save_copy(&source, &d, &to).unwrap();
            println!("{file}:\n{}", lines.join("\n"));
            let (f, extras) = crate::orig::read_all(&to).unwrap();
            let (mut again, _) = crate::orig::to_doc_with(&f, "Tower with another name", &extras);
            let details = extras.sheets.project.clone();
            std::fs::remove_file(&to).unwrap();
            assert_eq!(f.blocks.0, f.blocks.1);
            assert!(details.contains(&(-1006316, "2026-77".into())) && details.contains(&(-1006317, "Tower with another name".into())), "{details:?}");
            let written = |d: &Doc| (d.levels.iter().map(|l| l.name.clone()).collect::<Vec<_>>(), d.grids.iter().map(|l| l.name.clone()).collect::<Vec<_>>(), d.views.iter().filter(|v| v.file_id != 0).map(|v| (v.file_id, (v.name.clone(), v.sheet_no.clone()))).collect::<BTreeMap<_, _>>());
            assert_eq!(written(&d), written(&again));
            assert!(again.views.iter().any(|v| v.sheet_no == "Z-999" && v.name == "First sheet") && again.views.iter().any(|v| v.name == "A plan"));
            // put back, the copy is the project it was made from
            again.info = same.info.clone();
            again.from_file = same.from_file.clone();
            let (back, lost) = find_changes(&same, &again, &details);
            println!("   differences found: {} {:?}", back.len(), lost);
            assert!(back.len() >= kinds && lost.is_empty(), "{lost:?}");
        }
    }

    /// For study: what the file keeps of some classes (`file|class|class`), the first few of each.
    #[test]
    fn study_classes() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_CLASSES") else { return };
        let a: Vec<&str> = what.split('|').collect();
        let st = read_streams(std::path::Path::new(a[0])).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        let mut n: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
                let name = layout.by_index(r.class).map(|c| c.name.clone()).unwrap_or_default();
                if r.header || !a[1..].contains(&name.as_str()) {
                    return;
                }
                let (objs, whole) = layout.graph(r);
                let c = n.entry(name.clone()).or_insert((0, 0));
                c.0 += 1;
                c.1 += whole as usize;
                if c.0 > 3 {
                    return;
                }
                println!("REC {name} {} whole {whole} len {}", r.id, r.data.len());
                for o in objs.iter().take(14) {
                    let n: Vec<String> = o.vals.iter().filter(|v| !matches!(v.1, Val::Other | Val::Ref(..))).map(|v| format!("{}={:?}", v.0, v.1)).map(|t| t.chars().take(260).collect()).collect();
                    println!("   {} {}", layout.by_index(o.class).map(|c| c.name.as_str()).unwrap_or("-"), n.join(" "));
                }
            });
        }
        println!("COUNTS {n:?}");
        println!("NAMES {:?}", classes.iter().map(|c| c.name.as_str()).filter(|c| c.contains("Stair") || c.contains("Railing") || c.contains("Baluster")).collect::<Vec<_>>());
    }

    /// For study: how placed furniture and planting is drawn when it has a shape of its own.
    #[test]
    fn study_drawn() {
        let Ok(what) = std::env::var("BIMCRAFT_STUDY_DRAWN") else { return };
        let path = std::path::Path::new(&what);
        let (f, extras) = crate::orig::read_all(path).unwrap();
        let (d, _) = crate::orig::to_doc_with(&f, "Project", &extras);
        let want: std::collections::HashSet<i64> = d.elems.iter().filter(|e| e.file_id != 0 && !e.linked && (e.kind == Kind::Furniture || e.cat == -2001360)).map(|e| e.file_id).collect();
        let st = read_streams(path).unwrap();
        let blocks = stream_blocks(&st.iter().find(|s| s.name == "Formats/Latest").unwrap().data, 1 << 30);
        let (classes, _) = read_classes(&blocks[0].data);
        let layout = Layout::new(&classes);
        let header = layout.number("ElementHeader");
        let drawn = layout.number("GElement");
        let mut seen: BTreeMap<String, (usize, i64)> = BTreeMap::new();
        for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
            for_each_record(&stream_blocks(&s.data, 1 << 30), header, layout.limit, |r| {
                if r.header || r.class != drawn || !want.contains(&r.id) {
                    return;
                }
                let (objs, whole) = layout.graph(r);
                let mut names: Vec<&str> = objs.iter().map(|o| layout.by_index(o.class).map(|c| c.name.as_str()).unwrap_or("-")).collect();
                names.sort();
                names.dedup();
                seen.entry(format!("{whole} {names:?}")).or_insert((0, r.id)).0 += 1;
            });
        }
        for s in &seen {
            println!("DRAWN {s:?}");
        }
    }

    /// For study: the display styles the files' drawings have.
    #[test]
    fn study_styles() {
        let Ok(dir) = std::env::var("BIMCRAFT_STUDY_STYLES") else { return };
        for f in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "rte" || e == "rvt")) {
            let Ok(r) = crate::rvt::read(&f) else { continue };
            let mut n: BTreeMap<(String, i64), usize> = BTreeMap::new();
            for v in &r.views {
                *n.entry((v.kind.clone(), v.surfaces)).or_insert(0) += 1;
            }
            println!("STYLES {:?} {n:?}", f.file_name());
        }
    }

    /// Notes with other words or in another spot, drawings with another scale, detail level
    /// and style, and things moved and turned go into a copy and come back from it.
    #[test]
    fn changed_notes_drawings_and_places_come_back() {
        for (file, things) in [("Snowdon Towers Sample Structural.rvt", false), ("Snowdon Towers Sample Architectural.rvt", true)] {
            let source = samples().join(file);
            if !source.is_file() {
                continue;
            }
            let (f, extras) = crate::orig::read_all(&source).unwrap();
            let (mut d, _) = crate::orig::to_doc_with(&f, "Project", &extras);
            d.from_file = FromFile { file: file.into(), size: 0, name: "Project".into() };
            assert_eq!(find_changes(&d, &d, &extras.sheets.project), (vec![], vec![]), "nothing changed yet");
            let same = d.clone();
            let (mut words, mut moved_notes, mut moved) = (0, 0, 0);
            for e in d.elems.iter_mut().filter(|e| e.kind == Kind::Text && e.file_id != 0) {
                // every note gets a word more, every third one is moved too
                e.text = match words % 3 {
                    0 => format!("{} Ω{words}", e.text),
                    1 => format!("New {}", e.text),
                    _ => e.text.replacen(' ', " {really} ", 1) + "\nlast line",
                };
                words += 1;
                if words % 3 == 0 {
                    e.pts[0] = e.pts[0] + crate::geom::p2(0.25, -0.5);
                    moved_notes += 1;
                }
            }
            let mut views = 0;
            for v in d.views.iter_mut().filter(|v| v.file_id != 0 && !matches!(v.kind, ViewKind::Sheet | ViewKind::Schedule) && !v.no_scale).filter(|v| v.words.iter().any(|w| w.0 == -1005199 && w.1 == "<None>")) {
                v.scale = if v.scale == 50.0 { 20.0 } else { 50.0 };
                v.detail = (v.detail + 1) % 3;
                v.style = (v.style + 1) % 4;
                views += 1;
            }
            if things {
                for e in d.elems.iter_mut().filter(|e| e.file_id != 0 && !e.linked && (e.kind == Kind::Furniture || e.cat == -2001360)) {
                    e.pts[0] = e.pts[0] + crate::geom::p2(1.5, -2.25);
                    if moved % 2 == 1 {
                        e.rot += 0.5;
                    }
                    moved += 1;
                }
            }
            let (mut all, lost) = find_changes(&same, &d, &extras.sheets.project);
            on_floors(&mut all, &same, &extras.parts);
            let on_floor = all.iter().filter(|c| matches!(c.places[0], Place::Moved(_, _, on) if on > 0)).count();
            println!("{file}: {words} notes with other words, {moved_notes} moved, {views} drawings, {moved} things ({on_floor} staying on their floor); {} changes, {lost:?}", all.len());
            let bytes = std::fs::read(&source).unwrap();
            let (copy, done) = changed_copy(&bytes, &all).unwrap();
            check_copy(&bytes, &copy, &all).unwrap();
            drop(bytes);
            let mut why: BTreeMap<(String, &str), usize> = BTreeMap::new();
            for (c, r) in all.iter().zip(&done) {
                let kind = format!("{:?}", c.places[0]).split('(').next().unwrap_or("").to_string();
                *why.entry((kind, r.err().unwrap_or("written"))).or_insert(0) += 1;
            }
            for w in &why {
                println!("   {w:?}");
            }
            let to = std::env::temp_dir().join(format!("bimcraft-test-places-{}-{}", std::process::id(), file));
            std::fs::write(&to, &copy).unwrap();
            drop(copy);
            let (f, extras) = crate::orig::read_all(&to).unwrap();
            let (again, _) = crate::orig::to_doc_with(&f, "Project", &extras);
            std::fs::remove_file(&to).unwrap();
            let flat = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
            let by: HashMap<i64, &Element> = again.elems.iter().filter(|e| e.file_id != 0 && !e.linked).map(|e| (e.file_id, e)).collect();
            let before: HashMap<i64, &Element> = same.elems.iter().filter(|e| e.file_id != 0 && !e.linked).map(|e| (e.file_id, e)).collect();
            let now: HashMap<i64, &Element> = d.elems.iter().filter(|e| e.file_id != 0 && !e.linked).map(|e| (e.file_id, e)).collect();
            let angle = |a: f64, b: f64| ((a - b).sin().abs() < 1e-6) && (a - b).cos() > 0.0;
            for (c, r) in all.iter().zip(&done) {
                let want = if r.is_ok() { &now } else { &before };
                match c.places[0] {
                    Place::Note => assert_eq!(flat(&by[&c.id].text), flat(&want[&c.id].text)),
                    Place::NoteBy(..) if r.is_ok() => assert!((by[&c.id].pts[0].x - want[&c.id].pts[0].x).abs() < 1e-6),
                    Place::Moved(..) => {
                        let (a, b) = (by[&c.id], want[&c.id]);
                        assert!(a.pts[0].dist(b.pts[0]) < 1e-5 && angle(a.rot, b.rot), "{} {:?} {:?} {} {}", c.what, a.pts, b.pts, a.rot, b.rot);
                    }
                    Place::Scale(s) if r.is_ok() => assert!(again.views.iter().any(|v| v.file_id == c.id && (v.scale - s).abs() < 1e-6)),
                    Place::Fineness(n) if r.is_ok() => assert!(again.views.iter().any(|v| v.file_id == c.id && v.detail as i32 + 1 == n)),
                    Place::Style(_) if r.is_ok() => assert!(d.views.iter().any(|v| v.file_id == c.id && again.views.iter().any(|w| w.file_id == c.id && w.style == v.style))),
                    _ => {}
                }
            }
            // nothing else moved
            let still = before.iter().filter(|(id, a)| !all.iter().any(|c| c.id == **id) && by.get(id).is_none_or(|b| a.pts.len() != b.pts.len() || a.pts.iter().zip(&b.pts).any(|(p, q)| p.dist(*q) > 1e-6))).count();
            assert_eq!(still, 0, "things that should have stayed");
            let good = |k: &str| why.iter().filter(|w| w.0 .0 == k && w.0 .1 == "written").map(|w| *w.1).sum::<usize>();
            assert!(good("Note") * 10 >= words * 9, "{why:?}");
            assert!(good("Scale") > 0 && good("Fineness") > 0 && good("Style") > 0);
            assert!(!things || good("Moved") > 100);
            // things that stand on a floor and stay on it are written too; those that would
            // leave it are turned down
            let floor_ok = all.iter().zip(&done).filter(|(c, r)| r.is_ok() && matches!(c.places[0], Place::Moved(_, _, on) if on > 0)).count();
            assert!(!things || on_floor == 0 || floor_ok > 0, "{on_floor} {floor_ok}");
            println!("   on a floor: {on_floor} allowed, {floor_ok} written");
        }
    }

    /// Furniture taken away, copied and placed anew: what can be written is gone from the
    /// copy or stands in it under a new number, and everything else is as it was.
    #[test]
    fn things_are_taken_away_and_added() {
        let mut total = (0, 0);
        for file in ["Snowdon Towers Sample Architectural.rvt", "サンプル意匠.rvt"] {
            let (gone, added) = taken_away_and_added(file);
            total = (total.0 + gone, total.1 + added);
        }
        assert!(total.0 > 0 && total.1 > 0, "{total:?}");
    }

    fn taken_away_and_added(file: &str) -> (usize, usize) {
        let source = samples().join(file);
        if !source.is_file() {
            return (1, 1);
        }
        let (f, extras) = crate::orig::read_all(&source).unwrap();
        let (mut d, _) = crate::orig::to_doc_with(&f, "Project", &extras);
        d.from_file = FromFile { file: file.into(), size: 0, name: "Project".into() };
        let same = d.clone();
        let ids: Vec<Id> = d.elems.iter().filter(|e| e.file_id != 0 && !e.linked && e.pts.len() == 1 && (e.kind == Kind::Furniture || matches!(e.cat, -2001360 | -2001160))).map(|e| e.id).collect();
        let mut placed = 0;
        for (n, id) in ids.iter().enumerate() {
            let k = d.elems.iter().position(|e| e.id == *id).unwrap();
            match n % 4 {
                0 => drop(d.elems.remove(k)),
                1 => {
                    let mut y = d.elems[k].clone();
                    y.id = d.new_id();
                    y.pts[0] = y.pts[0] + crate::geom::p2(0.75, 0.5);
                    y.rot += 0.25;
                    d.elems.push(y);
                }
                2 if placed < 60 => {
                    let mut y = d.elems[k].clone();
                    y.id = d.new_id();
                    y.file_id = 0;
                    y.pts[0] = y.pts[0] + crate::geom::p2(-0.5, 0.75);
                    d.elems.push(y);
                    placed += 1;
                }
                _ => {}
            }
        }
        let stands: std::collections::HashSet<i64> = extras.parts.instance_ids.iter().copied().zip(extras.parts.instances.iter().map(|i| i.host_id)).filter(|x| x.1 <= 0).map(|x| x.0).collect();
        let (all, lost) = find_changes_with(&same, &d, &extras.sheets.project, &|id| stands.contains(&id));
        println!("{file}: {} things; {} changes, {lost:?}", ids.len(), all.len());
        let bytes = std::fs::read(&source).unwrap();
        let (copy, done) = changed_copy(&bytes, &all).unwrap();
        check_made(&bytes, &copy, &all, Some(&done)).unwrap();
        drop(bytes);
        let mut why: BTreeMap<(String, &str), usize> = BTreeMap::new();
        for (c, r) in all.iter().zip(&done) {
            let kind = format!("{:?}", c.places[0]).split('(').next().unwrap_or("").to_string();
            *why.entry((kind, r.err().unwrap_or("written"))).or_insert(0) += 1;
        }
        for w in &why {
            let some: Vec<i64> = all.iter().zip(&done).filter(|(c, r)| format!("{:?}", c.places[0]).starts_with(&w.0 .0) && r.err().unwrap_or("written") == w.0 .1).map(|(c, _)| c.id).take(4).collect();
            println!("   {w:?} {some:?}");
        }
        let to = std::env::temp_dir().join(format!("bimcraft-test-things-{}-{}", std::process::id(), file));
        std::fs::write(&to, &copy).unwrap();
        drop(copy);
        let (f, extras) = crate::orig::read_all(&to).unwrap();
        let (again, _) = crate::orig::to_doc_with(&f, "Project", &extras);
        std::fs::remove_file(&to).unwrap();
        let own = |d: &Doc| -> HashMap<i64, Element> { d.elems.iter().filter(|e| e.file_id != 0 && !e.linked).map(|e| (e.file_id, e.clone())).collect() };
        let (before, after) = (own(&same), own(&again));
        let mut new: Vec<&Element> = after.iter().filter(|(id, _)| !before.contains_key(id)).map(|(_, e)| e).collect();
        let (mut gone, mut added) = (0, 0);
        for (c, r) in all.iter().zip(&done) {
            match c.places[0] {
                Place::Gone => {
                    assert_eq!(after.contains_key(&c.id), r.is_err(), "{}", c.what);
                    gone += r.is_ok() as usize;
                }
                Place::Copied(_, to, _) if r.is_ok() => {
                    // the copy stands where it was put, is of the same type, and the one it was made from stayed
                    let k = new.iter().position(|e| e.pts[0].dist(crate::geom::p2(to[0], to[1])) < 1e-5 && e.ty == before[&c.id].ty && ((e.rot - to[2]).sin().abs() < 1e-6));
                    assert!(k.is_some(), "{} {to:?}", c.what);
                    new.remove(k.unwrap());
                    assert!(after[&c.id].pts[0].dist(before[&c.id].pts[0]) < 1e-6);
                    added += 1;
                }
                _ => {}
            }
        }
        println!("   taken away {gone}, added {added}");
        assert!(new.is_empty(), "elements nobody asked for: {}", new.len());
        assert_eq!(after.len() + gone, before.len() + added);
        // nothing else moved or went
        let still = before.iter().filter(|(id, a)| !all.iter().any(|c| c.id == **id && matches!(c.places[0], Place::Gone)) && after.get(id).is_none_or(|b| a.pts.len() != b.pts.len() || a.pts.iter().zip(&b.pts).any(|(p, q)| p.dist(*q) > 1e-6))).count();
        assert_eq!(still, 0, "things that should have stayed");
        (gone, added)
    }

    /// A large project with rooms: names, numbers and finishes of rooms, and a level's name.
    /// What was changed in a schedule and has no place in the file yet is said, not passed over.
    #[test]
    fn schedule_changes_without_a_place_are_listed() {
        let mut a = Doc::sample();
        let v = a.views.iter().position(|v| v.name == "Wall Schedule").unwrap();
        a.views[v].file_id = 11;
        a.levels.iter_mut().zip(100..).for_each(|(l, n)| l.file_id = n);
        a.grids.iter_mut().zip(200..).for_each(|(g, n)| g.file_id = n);
        let room = a.elems.iter().position(|e| e.kind == Kind::Room).unwrap();
        a.elems[room].file_id = 12;
        let mut b = a.clone();
        b.views[v].sched_fold = true;
        b.elems[room].params.push((-1006903, "Oak".into()));
        b.elems[room].set_prop("Finish", "Oak");
        let (back, lost) = find_changes(&a, &b, &[]);
        assert!(back.is_empty() && lost.len() == 3, "{lost:?}");
        assert!(find_changes(&a, &a, &[]).1.is_empty());
    }

    #[test]
    fn room_words_come_back() {
        let file = "Snowdon Towers Sample Architectural.rvt";
        let source = samples().join(file);
        if !source.is_file() {
            return;
        }
        let clock = std::time::Instant::now();
        let (f, extras) = crate::orig::read_all(&source).unwrap();
        let (mut d, _) = crate::orig::to_doc_with(&f, "Project", &extras);
        println!("opened after {:?}", clock.elapsed());
        d.from_file = FromFile { file: file.into(), size: 0, name: "Project".into() };
        let same = d.clone();
        d.levels[1].name = "Street".into();
        let mut n = 0;
        let mut finishes = 0;
        for e in d.elems.iter_mut().filter(|e| e.kind == Kind::Room) {
            if n < 10 {
                e.text = format!("Room {n}");
                e.mark = format!("R-{n:03}");
                n += 1;
                for p in e.params.iter_mut().filter(|p| !(-1006925..=-1006900).contains(&p.0) && p.1.chars().all(|c| c.is_alphabetic())).take(1) {
                    p.1 = "Painted blue".into();
                    finishes += 1;
                }
            }
        }
        let door = d.elems.iter_mut().find(|e| e.kind == Kind::Door && !e.linked && e.mark == "S15").unwrap();
        door.mark = "S15-new".into();
        let to = std::env::temp_dir().join(format!("bimcraft-test-{}-{}", std::process::id(), file));
        let clock = std::time::Instant::now();
        let lines = save_copy(&source, &d, &to).unwrap();
        println!("saved in {:?}, {finishes} finishes:\n{}", clock.elapsed(), lines.join("\n"));
        let (f, extras) = crate::orig::read_all(&to).unwrap();
        let (mut again, _) = crate::orig::to_doc_with(&f, "Project", &extras);
        println!("sizes {} and {}", std::fs::metadata(&source).unwrap().len(), std::fs::metadata(&to).unwrap().len());
        std::fs::remove_file(&to).unwrap();
        again.from_file = same.from_file.clone();
        let (back, lost) = find_changes(&same, &again, &extras.sheets.project);
        println!("{} differences, {lost:?}", back.len());
        assert!(back.iter().filter(|c| c.what.starts_with("room n")).count() == n * 2 && lost.is_empty());
        assert!(again.elems.iter().any(|e| e.mark == "S15-new"));
        assert!(!lines.iter().any(|l| l.starts_with("Not in the copy")), "{lines:#?}");
    }

    /// A placed thing given another type of its family comes back with that type, at its place,
    /// under its own number.
    #[test]
    fn type_change_comes_back() {
        let file = "jpn1.rvt";
        let source = samples().join(file);
        if !source.is_file() {
            return;
        }
        let (f, extras) = crate::orig::read_all(&source).unwrap();
        let (mut d, _) = crate::orig::to_doc_with(&f, "Project", &extras);
        d.from_file = FromFile { file: file.into(), size: 0, name: "Project".into() };
        let same = d.clone();
        let (thing, other) = (53621385, 53615342);
        let z = d.elems.iter().find(|e| e.file_id == other).unwrap().clone();
        let e = d.elems.iter_mut().find(|e| e.file_id == thing).unwrap();
        let (at, was, off) = (e.pts[0], e.ty.clone(), e.off);
        assert_ne!(e.ty, z.ty);
        let id = e.id;
        d.set_type(id, &z.ty);
        let to = std::env::temp_dir().join(format!("bimcraft-test-{}-type-{}", std::process::id(), file));
        let lines = save_copy(&source, &d, &to).unwrap();
        println!("{}", lines.join("\n"));
        let keep = std::env::var("BIMCRAFT_KEEP_COPY").ok();
        let (f, extras) = crate::orig::read_all(&to).unwrap();
        if let Some(k) = &keep {
            std::fs::copy(&to, k).unwrap();
        }
        std::fs::remove_file(&to).unwrap();
        let (again, _) = crate::orig::to_doc_with(&f, "Project", &extras);
        let e = again.elems.iter().find(|e| e.file_id == thing).unwrap();
        assert_eq!((e.ty.as_str(), e.pts[0].dist(at) < 1e-6), (z.ty.as_str(), true), "{was}");
        // (its size is that of the thing it was written from, which has the type's own size: the
        // one at 710 is narrower than its type, so the one at 675 is used; its height above the
        // level is its own, 1300, as BIMCraft keeps it)
        let t = d.find_type(z.kind, &z.ty).unwrap();
        assert!((e.w - t.w).abs() < 1e-6 && (e.h - t.h).abs() < 1e-6 && (e.d - t.d).abs() < 1e-6 && (e.off - off).abs() < 1e-6 && (z.off - off).abs() > 0.1, "{} {} {} {}", e.w, e.h, e.d, e.off);
        assert_eq!(again.elems.iter().filter(|e| e.file_id == thing).count(), same.elems.iter().filter(|e| e.file_id == thing).count());
        assert!(lines.iter().any(|l| l.contains("given the type")) && !lines.iter().any(|l| l.starts_with("Not in the copy")), "{lines:#?}");
    }

    /// Every partition's first run of elements is found down to its mark.
    #[test]
    fn runs_are_found() {
        let mut n = 0;
        for f in ["rac_basic_sample_family.rfa", "rst_basic_sample_family.rfa", "Snowdon Towers Sample HVAC.rvt", "Snowdon Towers Sample Structural.rvt"] {
            let Ok(st) = read_streams(&samples().join(f)) else { continue };
            for s in st.iter().filter(|s| s.name.starts_with("Partitions/")) {
                let c = from_pages(&s.data).unwrap();
                if first_run(&c).is_none() {
                    println!("{f} {} starts {:02x?}", s.name, &c[..64]);
                    let mut at = 18;
                    while c[at..at + 2] == BLOCK_START && u32le(&c, at + 10) != Some(0) {
                        at += FRAME + u32le(&c, at + 10).unwrap() as usize - 8 + 6;
                    }
                    println!("   stops at {at}: {:02x?}", &c[at..(at + 64).min(c.len())]);
                    continue;
                }
                let (blocks, mark) = first_run(&c).unwrap();
                println!("{f} {}: {} blocks, mark at {mark} of {}, sizes {:?}, then {:02x?}", s.name, blocks.len(), c.len(), mark_sizes(&c, mark), c[mark + 10 + mark_sizes(&c, mark).map(|m| m.0 + m.1).unwrap()..].iter().take(14).collect::<Vec<_>>());
                n += 1;
            }
        }
        println!("{n} partitions");
    }

    /// Every stream that is stored in pages can be written again exactly as it was, and so can
    /// the container as far as its streams go.
    #[test]
    fn unchanged_files_write_back_the_same() {
        let mut files: Vec<std::path::PathBuf> = vec![];
        for dir in [samples().to_string_lossy().into_owned().as_str(), "C:/ProgramData/Autodesk/RVT 2027/Templates/English"] {
            files.extend(std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| ["rvt", "rte", "rfa", "rft"].iter().any(|x| e == *x))));
        }
        let (mut same, mut odd) = (0, vec![]);
        for f in files.iter().filter(|f| std::fs::metadata(f).map(|m| m.len() < 60 << 20).unwrap_or(false)) {
            let bytes = std::fs::read(f).unwrap();
            let name = f.file_name().unwrap().to_string_lossy().to_string();
            let streams = read_container(&bytes).unwrap();
            for s in streams.iter().filter(|s| ["Partitions/", "Global/", "Formats/", "Contents"].iter().any(|p| s.name.starts_with(p))) {
                if from_pages(&s.data).map(|c| into_pages(&c) == s.data) == Some(true) {
                    same += 1;
                } else {
                    odd.push(format!("{name}: {} ({} bytes)", s.name, s.data.len()));
                }
            }
            let again = read_container(&rewrite_container(&bytes, &BTreeMap::new()).unwrap()).unwrap();
            assert!(streams.len() == again.len() && streams.iter().zip(&again).all(|(a, b)| a.name == b.name && a.data == b.data), "{name}: the container did not come back the same");
        }
        println!("{same} streams written back the same, {} not: {:#?}", odd.len(), odd);
        assert!(files.is_empty() || same > odd.len() * 50);
    }
}
