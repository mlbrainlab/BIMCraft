//! Changes in an element's record that are more than a row of letters: the formatted words and
//! the place of a text note, the scale, detail level and style of a drawing, and the place of
//! a thing that stands by itself. Own code, worked out from the bytes of sample files.
//!
//! Each function gives the record's data with the change made, or says what is in the way.
//! Every one of them reads its result again to the exact last byte before giving it back.

use crate::rvt::{find_bytes, u32le, u64le, Layout, Obj, Rec, Record, Val};
use crate::rvt_sheets::{letters, plain_text};

type Changed = Result<Vec<u8>, &'static str>;
const UNKNOWN: &str = "part of it is stored in a way BIMCraft does not know";

fn name<'a>(layout: &Layout<'a>, class: u16) -> &'a str {
    layout.by_index(class).map(|c| c.name.as_str()).unwrap_or("")
}

/// True for the record that says how an element is drawn (or that nothing is drawn of it).
pub fn is_drawn(layout: &Layout, class: u16) -> bool {
    matches!(name(layout, class), "GElement" | "SerializedDummy")
}

fn whole<'d>(layout: &Layout, r: &Record<'d>) -> Result<(Vec<Obj>, Rec<'d>), &'static str> {
    let (objs, whole, places) = layout.graph_with_places(r);
    if whole && !objs.is_empty() { Ok((objs, places)) } else { Err(UNKNOWN) }
}

/// Reads changed data again: it must hold the same objects and end where it should.
fn again(layout: &Layout, r: &Record, data: &[u8], before: &[Obj]) -> Result<Vec<Obj>, &'static str> {
    let (objs, whole) = layout.graph(&Record { id: r.id, class: r.class, data, header: false });
    if whole && objs.iter().map(|o| o.class).eq(before.iter().map(|o| o.class)) { Ok(objs) } else { Err(UNKNOWN) }
}

/// Writes numbers over the ones that stand at a place, after looking that they do stand there.
fn put(data: &mut [u8], at: Option<usize>, old: &[f64], new: &[f64]) -> Result<(), &'static str> {
    let at = at.ok_or(UNKNOWN)?;
    for (i, (o, n)) in old.iter().zip(new).enumerate() {
        let k = at + i * 8;
        if u64le(data, k) != Some(o.to_bits()) || !n.is_finite() {
            return Err(UNKNOWN);
        }
        data[k..k + 8].copy_from_slice(&n.to_le_bytes());
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Text notes
// ---------------------------------------------------------------------------------------------

/// Words and the signs between them, each a piece of its own.
fn pieces(t: &[char]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = vec![];
    for (i, c) in t.iter().enumerate() {
        match out.last_mut() {
            Some(l) if !c.is_whitespace() && !t[l.1 - 1].is_whitespace() => l.1 = i + 1,
            _ => out.push((i, i + 1)),
        }
    }
    out
}

/// The stretches that differ between two texts: letters from..to of the old one, and the
/// letters of the new one that take their place. Words that stayed are kept.
fn stretches(a: &[char], b: &[char]) -> Vec<((usize, usize), (usize, usize))> {
    let (p, q) = (pieces(a), pieces(b));
    let same = |i: usize, j: usize| a[p[i].0..p[i].1] == b[q[j].0..q[j].1];
    let start = (0..p.len().min(q.len())).take_while(|i| same(*i, *i)).count();
    let end = (0..p.len().min(q.len()) - start).take_while(|i| same(p.len() - 1 - i, q.len() - 1 - i)).count();
    let (n, m) = (p.len() - start - end, q.len() - start - end);
    let spot = |v: &[(usize, usize)], i: usize, len: usize| v.get(i).map(|x| x.0).unwrap_or(len);
    let mut out: Vec<((usize, usize), (usize, usize))> = vec![];
    let mut add = |i: (usize, usize), j: (usize, usize)| {
        out.push(((spot(&p, i.0, a.len()), spot(&p, i.1, a.len())), (spot(&q, j.0, b.len()), spot(&q, j.1, b.len()))));
    };
    if n * m > 4_000_000 {
        add((start, start + n), (start, start + m));
        return out;
    }
    // the longest row of pieces both have, counted from the end
    let w = m + 1;
    let mut best = vec![0u32; (n + 1) * w];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            best[i * w + j] = if same(start + i, start + j) { best[(i + 1) * w + j + 1] + 1 } else { best[(i + 1) * w + j].max(best[i * w + j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && same(start + i, start + j) {
            (i, j) = (i + 1, j + 1);
            continue;
        }
        let (i0, j0) = (i, j);
        while (i < n || j < m) && !(i < n && j < m && same(start + i, start + j)) {
            if j == m || (i < n && best[(i + 1) * w + j] >= best[i * w + j + 1]) {
                i += 1;
            } else {
                j += 1;
            }
        }
        add((start + i0, start + i), (start + j0, start + j));
    }
    out
}

/// True when a command word stands open at the end: the next letter would become part of it.
fn open_command(t: &[u8]) -> bool {
    let word = t.iter().rposition(|b| !(b.is_ascii_alphanumeric() || *b == b'-')).map(|i| i + 1).unwrap_or(0);
    let slashes = t[..word].iter().rev().take_while(|b| **b == b'\\').count();
    slashes % 2 == 1 && t.get(word).is_some_and(|b| b.is_ascii_alphabetic())
}

/// A formatted text with other words. `shown` is the old text as BIMCraft shows it: the same
/// letters, but with line breaks where the box makes the lines turn.
pub fn other_words(rtf: &[u8], shown: &str, to: &str) -> Changed {
    const OTHER: &str = "the old words were not found in the file";
    const LETTERS: &str = "it has letters BIMCraft cannot write";
    let (all, _) = letters(rtf);
    let old: Vec<char> = plain_text(rtf).0.chars().collect();
    // which letter of the file each shown letter is
    let shown: Vec<char> = shown.chars().collect();
    let mut at = vec![];
    let mut k = 0;
    for c in &shown {
        while old.get(k) == Some(&' ') && *c != ' ' && *c != '\n' {
            k += 1;
        }
        if old.get(k) != Some(c) && !(*c == '\n' && old.get(k) == Some(&' ')) {
            return Err(OTHER);
        }
        at.push(k);
        k += 1;
    }
    if old[k.min(old.len())..].iter().any(|c| *c != ' ') {
        return Err(OTHER);
    }
    at.push(k);
    let new: Vec<char> = to.trim_end_matches(['\n', ' ', '\r']).replace('\r', "").chars().collect();
    if new.iter().all(|c| c.is_whitespace()) {
        return Err("a note without words cannot be written");
    }
    if new.len() > 20_000 || new.iter().any(|c| (c.is_control() && *c != '\n' && *c != '\t') || *c as u32 > 0xFFFF) {
        return Err(LETTERS);
    }
    if new.iter().any(|c| !c.is_ascii()) && rtf.windows(4).any(|w| w.starts_with(b"\\uc") && w[3] != b'1') {
        return Err(LETTERS);
    }
    let mut out: Vec<u8> = vec![];
    let mut done = 0;
    let mut expect: Vec<char> = vec![];
    let mut kept = 0;
    let copy = |out: &mut Vec<u8>, part: &[u8]| {
        if part.first().is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'-' || *b == b' ') && open_command(out) {
            out.push(b' ');
        }
        out.extend_from_slice(part);
    };
    for ((a0, a1), (b0, b1)) in stretches(&shown, &new) {
        let (f, t) = (at[a0], if a1 > a0 { at[a1 - 1] + 1 } else { at[a0] });
        expect.extend(&old[kept..f]);
        expect.extend(&new[b0..b1]);
        kept = t;
        // new words go where the first old letter stood, or right after the letter before
        let here = if t > f || f == 0 { all.get(f).map(|l| l.1) } else { all.get(f - 1).map(|l| l.2) };
        let here = here.ok_or(UNKNOWN)?.max(done);
        copy(&mut out, &rtf[done..here]);
        done = here;
        let mut words = vec![];
        for c in &new[b0..b1] {
            match *c {
                '\n' => words.extend_from_slice(b"\\par\r\n"),
                '\t' => words.extend_from_slice(b"\\tab "),
                '\\' | '{' | '}' => words.extend_from_slice(&[b'\\', *c as u8]),
                c if c.is_ascii() => words.push(c as u8),
                c => words.extend(format!("\\u{}?", c as u32 as u16 as i16).bytes()),
            }
        }
        if !words.is_empty() {
            copy(&mut out, &words);
        }
        // the old letters go; what stands between them (signs of format) stays
        for l in &all[f..t] {
            if l.1 > done {
                copy(&mut out, &rtf[done..l.1]);
            }
            done = done.max(l.2);
        }
    }
    copy(&mut out, &rtf[done..]);
    expect.extend(&old[kept..]);
    let expect: String = expect.into_iter().collect();
    if plain_text(&out).0 == expect.trim_end_matches(['\n', ' ']) { Ok(out) } else { Err("its formatting is of a kind BIMCraft cannot write") }
}

/// A note's record with other words.
pub fn note_words(layout: &Layout, r: &Record, from: &str, to: &str) -> Changed {
    if name(layout, r.class) != "TextNote" {
        return Err("the note was not found in the file");
    }
    let (objs, places) = whole(layout, r)?;
    let texts: Vec<(usize, usize)> = objs.iter().filter_map(|o| if let Some(Val::Span(at, n)) = o.get("m_arrRtfStream") { Some((*at, *n)) } else { None }).collect();
    let [(at, n)] = texts[..] else { return Err(UNKNOWN) };
    let bytes = r.data.get(at..at + n).ok_or(UNKNOWN)?;
    // (one byte a letter, with a zero at the end that is counted too)
    let end = bytes.iter().position(|b| *b == 0).ok_or(UNKNOWN)?;
    if !bytes.starts_with(b"{\\rtf") || u32le(r.data, at - 4) != Some(n as u32) {
        return Err(UNKNOWN);
    }
    let new = other_words(&bytes[..end], from, to)?;
    let mut data = r.data.to_vec();
    // the box grows or shrinks with the number of lines
    let lines = |t: &str| t.trim_end().split('\n').count().max(1) as f64;
    if lines(from) != lines(to) {
        if let Some(h) = objs[0].num("m_height") {
            put(&mut data, places.field(0, &["m_height"]), &[h], &[h * lines(to) / lines(from)])?;
        }
    }
    let mut out = data[..at - 4].to_vec();
    out.extend_from_slice(&((new.len() + n - end) as u32).to_le_bytes());
    out.extend_from_slice(&new);
    out.extend_from_slice(&data[at + end..]);
    again(layout, r, &out, &objs)?;
    Ok(out)
}

/// A note's record with the note moved in its drawing.
pub fn note_by(layout: &Layout, r: &Record, x: f64, y: f64) -> Changed {
    if name(layout, r.class) != "TextNote" {
        return Err("the note was not found in the file");
    }
    let (objs, places) = whole(layout, r)?;
    if objs.iter().any(|o| name(layout, o.class).contains("Leader")) {
        return Err("notes with a leader line cannot be moved yet");
    }
    let o = objs[0].nums("m_orig", 3).ok_or(UNKNOWN)?;
    let mut data = r.data.to_vec();
    let new = [o[0] + x, o[1] + y, o[2]];
    put(&mut data, places.field(0, &["m_orig"]), o, &new)?;
    let objs = again(layout, r, &data, &objs)?;
    if objs[0].nums("m_orig", 3) == Some(&new[..]) { Ok(data) } else { Err(UNKNOWN) }
}

// ---------------------------------------------------------------------------------------------
// Drawings
// ---------------------------------------------------------------------------------------------

fn view<'d>(layout: &Layout, r: &Record<'d>) -> Result<(Vec<Obj>, Rec<'d>), &'static str> {
    if is_drawn(layout, r.class) {
        return Err("the drawing was not found in the file");
    }
    let (objs, places) = whole(layout, r)?;
    if objs[0].int("m_viewTemplateId").unwrap_or(-1) != -1 {
        return Err("its view template sets this");
    }
    if objs[0].int("m_primaryViewId").unwrap_or(-1) != -1 || matches!(objs[0].get("m_dependentViewIds"), Some(Val::Rows(v)) if !v.is_empty()) {
        return Err("it is one of several drawings that share this");
    }
    Ok((objs, places))
}

/// A drawing's record with another scale. The file keeps the size drawn over the real size.
pub fn view_scale(layout: &Layout, r: &Record, scale: f64) -> Changed {
    let (objs, places) = view(layout, r)?;
    let old = objs[0].num("m_scale").ok_or("the drawing was not found in the file")?;
    if !(1.0..=24_000.0).contains(&scale) {
        return Err("BIMCraft does not write this scale");
    }
    let mut data = r.data.to_vec();
    put(&mut data, places.field(0, &["m_scale"]), &[old], &[1.0 / scale])?;
    let objs = again(layout, r, &data, &objs)?;
    if objs[0].num("m_scale") == Some(1.0 / scale) { Ok(data) } else { Err(UNKNOWN) }
}

/// The number of a drawing's detail level among its values.
const FINENESS: i64 = -1011002;

fn fineness(objs: &[Obj]) -> Option<i64> {
    let set = objs.get(objs.first()?.link("m_pParamValueSetInt")?)?;
    let Some(Val::Rows(rows)) = set.get("m_paramSet") else { return None };
    rows.iter().find_map(|row| match (row.iter().find(|x| x.0 == "m_paramId"), row.iter().find(|x| x.0 == "m_value")) {
        (Some((_, Val::Int(FINENESS))), Some((_, Val::Int(n)))) => Some(*n),
        _ => None,
    })
}

/// A drawing's record with another detail level.
pub fn view_fineness(layout: &Layout, r: &Record, level: i32) -> Changed {
    let (objs, places) = view(layout, r)?;
    let set = objs[0].link("m_pParamValueSetInt").ok_or("it keeps no detail level of its own")?;
    let ids: Vec<(usize, i64)> = places.fields.iter().filter(|f| f.0 == set && f.1 == "m_paramId").filter_map(|f| Some((f.2, u64le(r.data, f.2)? as i64))).collect();
    let mut data = r.data.to_vec();
    match ids.iter().find(|i| i.1 == FINENESS) {
        Some((at, _)) => {
            let at = places.fields.iter().find(|f| f.0 == set && f.1 == "m_value" && f.2 > *at).ok_or(UNKNOWN)?.2;
            data.get_mut(at..at + 4).ok_or(UNKNOWN)?.copy_from_slice(&level.to_le_bytes());
        }
        None => {
            // a new row, in the order of the numbers
            let head = places.field(set, &["m_paramSet"]).ok_or(UNKNOWN)?;
            if u32le(r.data, head) != Some(ids.len() as u32) {
                return Err(UNKNOWN);
            }
            let at = ids.iter().find(|i| i.1 > FINENESS).map(|i| i.0).unwrap_or(head + 4 + ids.len() * 12);
            data[head..head + 4].copy_from_slice(&(ids.len() as u32 + 1).to_le_bytes());
            let row = [&FINENESS.to_le_bytes()[..], &level.to_le_bytes()[..]].concat();
            data.splice(at..at, row);
        }
    }
    let objs = again(layout, r, &data, &objs)?;
    if fineness(&objs) == Some(level as i64) { Ok(data) } else { Err(UNKNOWN) }
}

/// A drawing's record with another display style.
pub fn view_style(layout: &Layout, r: &Record, style: i32) -> Changed {
    let (objs, places) = view(layout, r)?;
    let of = |objs: &[Obj]| objs.iter().enumerate().find_map(|(k, o)| if let Some(Val::Int(n)) = o.part("m_model", "m_surfaces") { Some((k, *n)) } else { None });
    let (k, old) = of(&objs).ok_or("it keeps no display style of its own")?;
    let at = places.field(k, &["m_model", "m_surfaces"]).ok_or(UNKNOWN)?;
    if u32le(r.data, at) != Some(old as u32) {
        return Err(UNKNOWN);
    }
    let mut data = r.data.to_vec();
    data[at..at + 4].copy_from_slice(&style.to_le_bytes());
    let objs = again(layout, r, &data, &objs)?;
    if of(&objs) == Some((k, style as i64)) { Ok(data) } else { Err(UNKNOWN) }
}

// ---------------------------------------------------------------------------------------------
// Things that stand by themselves
// ---------------------------------------------------------------------------------------------

/// What a placed family may consist of to be moved: none of these hold a place of their own.
const PLAIN: [&str; 14] = [
    "FamilyInstance",
    "ParamValueSetAString",
    "ParamValueSetDouble",
    "ParamValueSetInt",
    "ParamValueSetElementId",
    "GeomTable",
    "CellList",
    "InstanceInfo",
    "FamilyParams",
    "FamInstDesignPropertyManager",
    "ElectricalFamInstDesignPropertyManager",
    "AnalyticalSpaceBoundingCell",
    "AnalyticalElementParametersCell",
    "FamilyInstancePatternHelper",
];
const DRAWN: [&str; 4] = ["GElement", "GGroup", "GInstance", "InstanceInfo"];

/// A placed thing's record (or the one that says how it is drawn) after the thing was moved
/// and turned: `from` and `to` are the x, y and direction of one of its points. `on` is the
/// number of the level floor it stands on and stays on (-1 for none): a thing attached to
/// anything else is turned down.
pub fn thing_moved(layout: &Layout, r: &Record, from: [f64; 3], to: [f64; 3], on: i64) -> Changed {
    let kind = name(layout, r.class);
    if kind == "SerializedDummy" {
        return Ok(r.data.to_vec());
    }
    let drawn = kind == "GElement";
    if !drawn && kind != "FamilyInstance" {
        return Err("only things that stand by themselves can be moved, copied or taken away in the copy yet");
    }
    let (objs, places) = whole(layout, r)?;
    let turn = to[2] - from[2];
    let turned = turn.abs() > 1e-9;
    let (s, c) = turn.sin_cos();
    let dir = |v: &[f64]| if turned { [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]] } else { [v[0], v[1], v[2]] };
    let point = |p: &[f64]| {
        let d = dir(&[p[0] - from[0], p[1] - from[1], p[2]]);
        if turned { [to[0] + d[0], to[1] + d[1], p[2]] } else { [p[0] + to[0] - from[0], p[1] + to[1] - from[1], p[2]] }
    };
    let e = &objs[0];
    let allowed: &[&str] = if drawn { &DRAWN } else { &PLAIN };
    let mut data = r.data.to_vec();
    if !drawn {
        if objs.iter().any(|o| name(layout, o.class) == "ElementGroupMembership") {
            return Err("it is part of a group");
        }
        let host = e.int("m_hostId");
        // (on its floor it has to stand upright: then moving it along the floor keeps it there)
        let upright = e.nums("m_zAxis", 3).is_some_and(|z| z[2] > 0.999_999);
        let on_its_floor = on > 0 && host == Some(on) && upright;
        if !(host == Some(-1) || on_its_floor) || e.int("m_ownerDBViewId") != Some(-1) {
            return Err(if on > 0 || host == Some(-1) { "it is attached to something else" } else { "it is attached to something else, or would leave the floor it stands on" });
        }
        if e.int("m_ownerElemId").unwrap_or(-1) != -1 {
            return Err("it belongs to something else");
        }
        if ["m_explicitHostIds", "m_extraHostIds"].iter().any(|f| matches!(e.get(f), Some(Val::Rows(v)) if !v.is_empty())) {
            return Err("it is attached to something else");
        }
        if e.int("m_superInstanceId") != Some(-1) || !matches!(e.get("m_subInstTable"), Some(Val::Rows(v)) if v.is_empty()) {
            return Err("it is made of several families");
        }
    }
    if objs.iter().any(|o| !allowed.contains(&name(layout, o.class))) {
        return Err(if drawn { "it has a shape of its own" } else { "it is connected to other things" });
    }
    // where the family's own zero point stands, and its directions
    let mut infos = objs.iter().enumerate().filter(|(_, o)| name(layout, o.class) == "InstanceInfo");
    let (Some((k, info)), None) = (infos.next(), infos.next()) else { return Err(UNKNOWN) };
    let (Some(axes), Some(zero)) = (info.part_nums("m_Trf", "m_3x3", 9), info.part_nums("m_Trf", "m_or", 3)) else { return Err(UNKNOWN) };
    // (the nine numbers hold the directions of x, y and z side by side)
    let axis = |i: usize| [axes[i], axes[i + 3], axes[i + 6]];
    let turned_axes = [dir(&axis(0)), dir(&axis(1)), dir(&axis(2))];
    let new_axes: Vec<f64> = (0..9).map(|i| turned_axes[i % 3][i / 3]).collect();
    let new_zero = point(zero);
    put(&mut data, places.field(k, &["m_Trf", "m_3x3"]), axes, &new_axes)?;
    put(&mut data, places.field(k, &["m_Trf", "m_or"]), zero, &new_zero)?;
    if drawn {
        for f in ["m_bBox", "m_tightbBox"] {
            let b = e.nums(f, 6).ok_or(UNKNOWN)?;
            // the box around the moved box
            let corners = [[b[0], b[1], b[2]], [b[3], b[1], b[2]], [b[0], b[4], b[2]], [b[3], b[4], b[2]]].map(|p| point(&p));
            let least = |i: usize| corners.iter().map(|p| p[i]).fold(f64::MAX, f64::min);
            let most = |i: usize| corners.iter().map(|p| p[i]).fold(f64::MIN, f64::max);
            put(&mut data, places.field(0, &[f]), b, &[least(0), least(1), b[2], most(0), most(1), b[5]])?;
        }
    } else {
        let (Some(o), Some(d)) = (e.nums("m_instOrigin", 3), e.nums("m_RefDir", 3)) else { return Err(UNKNOWN) };
        let near = |a: &[f64], b: &[f64], by: f64| a.iter().zip(b).all(|(a, b)| (a - b * by).abs() < 1e-6);
        if !near(&o[..2], &zero[..2], 1.0) {
            return Err("its place is kept in a way BIMCraft cannot move yet");
        }
        put(&mut data, places.field(0, &["m_instOrigin"]), o, &[new_zero[0], new_zero[1], o[2]])?;
        if turned {
            let z = e.nums("m_zAxis", 3).ok_or(UNKNOWN)?;
            if !(near(d, &axis(0), 1.0) || near(d, &axis(0), -1.0)) || z[2].abs() < 0.999_999 {
                return Err("its direction is kept in a way BIMCraft cannot turn yet");
            }
            put(&mut data, places.field(0, &["m_RefDir"]), d, &dir(d))?;
        }
    }
    let objs = again(layout, r, &data, &objs)?;
    if objs[k].part_nums("m_Trf", "m_or", 3) == Some(&new_zero[..]) { Ok(data) } else { Err(UNKNOWN) }
}

/// A placed thing's record (or the one that says how it is drawn) with the thing raised by
/// `by` (lowered when less than nought): its height above its level, the place of the family's
/// own zero point and the box around it. For records `thing_moved` takes.
pub fn thing_raised(layout: &Layout, r: &Record, by: f64) -> Changed {
    let kind = name(layout, r.class);
    if kind == "SerializedDummy" || by == 0.0 {
        return Ok(r.data.to_vec());
    }
    let drawn = kind == "GElement";
    if (!drawn && kind != "FamilyInstance") || !by.is_finite() {
        return Err(UNKNOWN);
    }
    let (objs, places) = whole(layout, r)?;
    let e = &objs[0];
    let mut data = r.data.to_vec();
    let mut infos = objs.iter().enumerate().filter(|(_, o)| name(layout, o.class) == "InstanceInfo");
    let (Some((k, info)), None) = (infos.next(), infos.next()) else { return Err(UNKNOWN) };
    let zero = info.part_nums("m_Trf", "m_or", 3).ok_or(UNKNOWN)?;
    let new_zero = [zero[0], zero[1], zero[2] + by];
    put(&mut data, places.field(k, &["m_Trf", "m_or"]), zero, &new_zero)?;
    if drawn {
        for f in ["m_bBox", "m_tightbBox"] {
            let b = e.nums(f, 6).ok_or(UNKNOWN)?;
            put(&mut data, places.field(0, &[f]), b, &[b[0], b[1], b[2] + by, b[3], b[4], b[5] + by])?;
        }
    } else {
        // (the height above its level stands with its place: the family's zero point less the level's height)
        let o = e.nums("m_instOrigin", 3).ok_or(UNKNOWN)?;
        if e.flag("m_useOffsetPos") {
            return Err("its height is kept in a way BIMCraft cannot change yet");
        }
        put(&mut data, places.field(0, &["m_instOrigin"]), o, &[o[0], o[1], o[2] + by])?;
    }
    let objs = again(layout, r, &data, &objs)?;
    if objs[k].part_nums("m_Trf", "m_or", 3) == Some(&new_zero[..]) { Ok(data) } else { Err(UNKNOWN) }
}

/// The box around a thing, as the record that says how it is drawn keeps it.
pub fn drawn_box(layout: &Layout, r: &Record) -> Option<[f64; 6]> {
    if name(layout, r.class) != "GElement" {
        return None;
    }
    let (objs, whole) = layout.graph(r);
    let b = objs.first().filter(|_| whole)?.nums("m_bBox", 6)?;
    Some([b[0], b[1], b[2], b[3], b[4], b[5]])
}

/// An element's header with the box around the element set anew. The header keeps the same
/// six numbers as the drawn record: they must stand in it exactly once.
pub fn header_box(data: &[u8], was: &[f64; 6], now: &[f64; 6]) -> Option<Vec<u8>> {
    let old: Vec<u8> = was.iter().flat_map(|v| v.to_le_bytes()).collect();
    let at = find_bytes(data, &old)?;
    if find_bytes(&data[at + 1..], &old).is_some() || now.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let mut out = data.to_vec();
    out[at..at + 48].copy_from_slice(&now.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
    Some(out)
}

/// Data with an element's number replaced by another wherever it stands. None unless it
/// stands there exactly `times` times.
pub fn with_number(data: &[u8], old: i64, new: i64, times: usize) -> Option<Vec<u8>> {
    let key = old.to_le_bytes();
    let mut out = data.to_vec();
    let (mut from, mut n) = (0, 0);
    while let Some(at) = find_bytes(&data[from..], &key).map(|o| o + from) {
        out[at..at + 8].copy_from_slice(&new.to_le_bytes());
        n += 1;
        from = at + 8;
    }
    (n == times).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &[u8] = b"{\\rtf1\\ansi\\uc1{\\fonttbl{\\f0 Arial;}}\\pard\\f0\\fs19 Keep the \\b old\\b0  roof dry\\par\r\nand \\'93clean\\'94\\par\r\n}\r\n";

    #[test]
    fn words_change_and_format_stays() {
        assert_eq!(plain_text(NOTE).0, "Keep the old roof dry\nand \u{201c}clean\u{201d}");
        let shown = "Keep the\nold roof dry\nand \u{201c}clean\u{201d}";
        for to in [
            "Keep the\nnew roof dry\nand \u{201c}clean\u{201d}",
            "Keep the\nold roof dry\nand \u{201c}clean\u{201d} always\nthird {line} \\ here",
            "Leave the\nold roof\nΩ wet\nand \u{201c}clean\u{201d}",
            "X",
            "First\nKeep the\nold roof dry\nand \u{201c}clean\u{201d}",
            "\tKeep the\ndry\nand more",
        ] {
            let new = other_words(NOTE, shown, to).unwrap();
            let flat = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
            assert_eq!(flat(&plain_text(&new).0), flat(to), "{}", String::from_utf8_lossy(&new));
        }
        // a line that only turns at the edge of the box stays one line
        let new = other_words(NOTE, shown, "Keep the\nnew roof dry\nand \u{201c}clean\u{201d}").unwrap();
        assert_eq!(plain_text(&new).0, "Keep the new roof dry\nand \u{201c}clean\u{201d}");
        assert!(String::from_utf8_lossy(&new).contains("\\b new\\b0  roof"), "{}", String::from_utf8_lossy(&new));
        assert!(other_words(NOTE, "Something else", "Words").is_err());
        assert!(other_words(NOTE, shown, " ").is_err());
        assert_eq!(other_words(NOTE, shown, shown).unwrap(), NOTE);
    }
}
