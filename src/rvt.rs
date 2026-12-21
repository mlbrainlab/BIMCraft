//! Reads the original program's project, template and family files (.rvt, .rte, .rfa, .rft).
//! Own code, written from looking at the bytes of sample files. Needs only std and flate2.
//!
//! How such a file is laid out, as far as this reader knows it:
//! - The file is a compound file (a small file system in a file) holding named streams.
//! - A stream longer than 64,896 bytes is stored in pages: 64,896 bytes of content, then 353
//!   bytes of check bits that can repair damage (see `rvt_save`). They are left out on reading.
//! - Most streams hold gzip blocks. Each block's check sum is verified after unpacking.
//! - "Formats/Latest" is the class list: every kind of object the file can hold, with the
//!   name and type of each of its fields. Classes are numbered in order of first appearance,
//!   starting at 12.
//! - "Global/ElemTable" lists the ids of the model's elements.
//! - "Partitions/NN" hold the elements. Each element is a record: the element's own fields in
//!   class-list order (parents first), then the objects it points at, then the objects those
//!   point at, and so on. A record is trusted only when reading it this way ends exactly at
//!   its last byte.
//! - All lengths are in feet.
//!
//! `read` never changes the file and never panics on odd input: everything is bounds-checked
//! and anything not understood is left out and mentioned in `notes`.

// The app uses only part of this module; the rest is kept for study and for later features.
#![allow(dead_code)]

use std::io::Read;
use std::path::Path;

/// One stream of the compound file: its path inside the file and its bytes.
pub struct Stream {
    pub name: String,
    pub data: Vec<u8>,
}

pub fn u16le(b: &[u8], o: usize) -> Option<u16> {
    b.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
}
pub fn u32le(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
pub fn u64le(b: &[u8], o: usize) -> Option<u64> {
    b.get(o..o + 8).map(|s| u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

const END: u32 = 0xFFFF_FFFE;
const FREE: u32 = 0xFFFF_FFFF;

/// Reads every stream of a compound file (the "file system in a file" container).
pub fn read_container(bytes: &[u8]) -> Result<Vec<Stream>, String> {
    if bytes.len() < 512 || bytes[..8] != [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1] {
        return Err("This is not a compound file.".into());
    }
    let major = u16le(bytes, 0x1A).unwrap_or(3);
    let shift = u16le(bytes, 0x1E).unwrap_or(9) as u32;
    let mini_shift = u16le(bytes, 0x20).unwrap_or(6) as u32;
    if !(shift == 9 || shift == 12) || mini_shift != 6 {
        return Err("Unusual sector sizes in the file header.".into());
    }
    let ss = 1usize << shift;
    let sector = |n: u32| -> Option<&[u8]> {
        let o = (n as usize).checked_add(1)?.checked_mul(ss)?;
        bytes.get(o..o + ss)
    };
    let fat_count = u32le(bytes, 0x2C).unwrap_or(0) as usize;
    let dir_start = u32le(bytes, 0x30).unwrap_or(END);
    let cutoff = u32le(bytes, 0x38).unwrap_or(4096) as u64;
    let minifat_start = u32le(bytes, 0x3C).unwrap_or(END);
    let mut difat_next = u32le(bytes, 0x44).unwrap_or(END);
    // list of FAT sectors: 109 in the header, the rest in chained DIFAT sectors
    let mut fat_sectors: Vec<u32> = (0..109).filter_map(|i| u32le(bytes, 0x4C + i * 4)).filter(|s| *s < END - 1).collect();
    let mut guard = 0;
    while difat_next < END - 1 && guard < 100_000 {
        guard += 1;
        let Some(s) = sector(difat_next) else { break };
        let per = ss / 4 - 1;
        for i in 0..per {
            let v = u32le(s, i * 4).unwrap_or(FREE);
            if v < END - 1 {
                fat_sectors.push(v);
            }
        }
        difat_next = u32le(s, per * 4).unwrap_or(END);
    }
    fat_sectors.truncate(fat_count.max(1));
    let mut fat: Vec<u32> = Vec::with_capacity(fat_sectors.len() * ss / 4);
    for fs in &fat_sectors {
        let Some(s) = sector(*fs) else { return Err("The file is cut short (allocation table).".into()) };
        fat.extend(s.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])));
    }
    let chain = |start: u32, limit: Option<u64>| -> Vec<u8> {
        let mut out = vec![];
        let mut s = start;
        let mut steps = 0usize;
        while s < END - 1 && steps <= fat.len() {
            steps += 1;
            let Some(sec) = sector(s) else { break };
            out.extend_from_slice(sec);
            if let Some(l) = limit {
                if out.len() as u64 >= l {
                    break;
                }
            }
            s = fat.get(s as usize).copied().unwrap_or(END);
        }
        if let Some(l) = limit {
            out.truncate(l as usize);
        }
        out
    };
    let dir = chain(dir_start, None);
    let minifat_bytes = chain(minifat_start, None);
    let minifat: Vec<u32> = minifat_bytes.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    struct Ent {
        name: String,
        kind: u8,
        left: u32,
        right: u32,
        child: u32,
        start: u32,
        size: u64,
    }
    let ents: Vec<Ent> = dir
        .chunks_exact(128)
        .map(|e| {
            let nl = (u16le(e, 0x40).unwrap_or(0) as usize).min(64);
            let units: Vec<u16> = e[..nl.saturating_sub(2)].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let size = if major >= 4 { u64le(e, 0x78).unwrap_or(0) } else { u32le(e, 0x78).unwrap_or(0) as u64 };
            Ent { name: String::from_utf16_lossy(&units), kind: e[0x42], left: u32le(e, 0x44).unwrap_or(FREE), right: u32le(e, 0x48).unwrap_or(FREE), child: u32le(e, 0x4C).unwrap_or(FREE), start: u32le(e, 0x74).unwrap_or(END), size }
        })
        .collect();
    let Some(root) = ents.first() else { return Err("The file has no directory.".into()) };
    let mini_stream = chain(root.start, Some(root.size));
    let mini_chain = |start: u32, size: u64| -> Vec<u8> {
        let mut out = vec![];
        let mut s = start;
        let mut steps = 0usize;
        while s < END - 1 && steps <= minifat.len() && (out.len() as u64) < size {
            steps += 1;
            let o = s as usize * 64;
            let Some(sec) = mini_stream.get(o..o + 64) else { break };
            out.extend_from_slice(sec);
            s = minifat.get(s as usize).copied().unwrap_or(END);
        }
        out.truncate(size as usize);
        out
    };
    // walk the directory tree (each storage holds a small binary tree of its children)
    let mut out: Vec<Stream> = vec![];
    let mut stack: Vec<(u32, String)> = vec![(root.child, String::new())];
    let mut seen = vec![false; ents.len()];
    while let Some((id, prefix)) = stack.pop() {
        let Some(e) = ents.get(id as usize) else { continue };
        if seen[id as usize] {
            continue;
        }
        seen[id as usize] = true;
        stack.push((e.left, prefix.clone()));
        stack.push((e.right, prefix.clone()));
        let path = if prefix.is_empty() { e.name.clone() } else { format!("{prefix}/{}", e.name) };
        match e.kind {
            1 => stack.push((e.child, path)),
            2 => {
                if e.size > bytes.len() as u64 {
                    continue;
                }
                let data = if e.size < cutoff { mini_chain(e.start, e.size) } else { chain(e.start, Some(e.size)) };
                out.push(Stream { name: path, data });
            }
            _ => {}
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// Long streams are stored in pages: 64,896 bytes of content followed by 353 bytes that are
/// check bits (found by test: leaving them out makes every packed block's check sum agree).
pub const PAGE_DATA: usize = 64_896;
pub const PAGE_EXTRA: usize = 353;

/// The content of a stream with the extra bytes between pages left out.
pub fn without_page_extras(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        let end = (i + PAGE_DATA).min(data.len());
        out.extend_from_slice(&data[i..end]);
        i = end + PAGE_EXTRA;
    }
    out
}

/// One unpacked gzip block of a stream.
pub struct Block {
    /// where its gzip header starts in the (page-cleaned) stream
    pub offset: usize,
    pub data: Vec<u8>,
    /// true when the stored check sum and size agree with the unpacked bytes
    pub verified: bool,
}

/// Unpacks every gzip block found in a stream, in order, and checks each against the check sum
/// and size stored after it. Stops once `cap` unpacked bytes have been collected.
pub fn gzip_blocks(data: &[u8], cap: usize) -> Vec<Block> {
    let mut out = vec![];
    let mut i = 0usize;
    let mut total = 0usize;
    while i + 18 <= data.len() && total <= cap {
        if data[i] == 0x1F && data[i + 1] == 0x8B && data[i + 2] == 0x08 && data[i + 3] == 0 {
            let mut buf = vec![];
            let mut dec = flate2::bufread::DeflateDecoder::new(&data[i + 10..]);
            let finished = dec.by_ref().take((cap - total.min(cap)) as u64 + 1).read_to_end(&mut buf).is_ok();
            let used = dec.total_in() as usize;
            let end = i + 10 + used;
            if finished && !buf.is_empty() && used > 0 {
                let mut crc = flate2::Crc::new();
                crc.update(&buf);
                let verified = u32le(data, end) == Some(crc.sum()) && u32le(data, end + 4) == Some(buf.len() as u32);
                total += buf.len();
                out.push(Block { offset: i, data: buf, verified });
                i = if verified { end + 8 } else { end };
                continue;
            }
        }
        i += 1;
    }
    out
}

/// A stream's packed blocks, with the page layout worked out: tried as stored first, and with
/// the page extras left out when that gives more blocks whose check sums agree.
pub fn stream_blocks(data: &[u8], cap: usize) -> Vec<Block> {
    let plain = gzip_blocks(data, cap);
    if data.len() <= PAGE_DATA || (!plain.is_empty() && plain.iter().all(|b| b.verified)) {
        return plain;
    }
    // (a large stream unpacks to hundreds of megabytes: the first try is let go before the
    // second is made, so that only one of them is in memory at a time)
    let good = |v: &Vec<Block>| v.iter().filter(|b| b.verified).count();
    let good_plain = good(&plain);
    drop(plain);
    let cleaned = gzip_blocks(&without_page_extras(data), cap);
    if good(&cleaned) >= good_plain {
        cleaned
    } else {
        gzip_blocks(data, cap)
    }
}

pub fn read_streams(path: &Path) -> Result<Vec<Stream>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Could not read the file: {e}"))?;
    read_container(&bytes)
}

// ---------------------------------------------------------------------------------------------
// The class list ("Formats/Latest"): every class the file can hold, with its fields.
// ---------------------------------------------------------------------------------------------

/// One field of a class as the class list describes it.
#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    /// 1 flag, 4 whole number, 7 number, 8 text, 0x0b 64-bit id, 0x0d nested array, 0x0e class value
    pub kind: u8,
    /// low part: 0 value, 1 or 3 reference; high part: 0x10 fixed array, 0x50 list, 0x60 text
    pub flags: u8,
    /// further markers; 2 marks a working value that is not kept in the file
    pub extra: u16,
    pub count: u32,
    /// class number for class values
    pub class: u16,
    /// for nested arrays: kind, flags and count of the inner array
    pub inner: Option<(u8, u8, u32)>,
}

#[derive(Clone, Debug)]
pub struct Class {
    pub name: String,
    /// classes are numbered in the order their names first appear, starting at 12
    pub index: u16,
    /// 0 when it has no parent
    pub parent: u16,
    pub version: u32,
    pub fields: Vec<Field>,
}

struct SchemaReader<'a> {
    d: &'a [u8],
    o: usize,
    next: u16,
    depth: u32,
    classes: Vec<Class>,
    ok: bool,
}

impl<'a> SchemaReader<'a> {
    pub fn u16(&mut self) -> u16 {
        let v = u16le(self.d, self.o).unwrap_or_else(|| {
            self.ok = false;
            0
        });
        self.o += 2;
        v
    }
    pub fn u32(&mut self) -> u32 {
        let v = u32le(self.d, self.o).unwrap_or_else(|| {
            self.ok = false;
            0
        });
        self.o += 4;
        v
    }
    pub fn name(&mut self, len: usize) -> String {
        if len == 0 || len > 400 {
            self.ok = false;
            return String::new();
        }
        let Some(s) = self.d.get(self.o..self.o + len) else {
            self.ok = false;
            return String::new();
        };
        self.o += len;
        if !s.iter().all(|c| (0x20..0x7f).contains(c)) {
            self.ok = false;
        }
        String::from_utf8_lossy(s).to_string()
    }
    /// class := 0u16, name, parent tag (with the parent's description inline the first time),
    /// version, field count, fields, count of 16-byte ids, the ids
    pub fn class(&mut self, expect: Option<u16>) -> u16 {
        let index = self.next;
        self.next = self.next.wrapping_add(1);
        self.depth += 1;
        if self.depth > 64 || expect.is_some_and(|e| e != index) || self.u16() != 0 {
            self.ok = false;
        }
        let nl = self.u16() as usize;
        let name = self.name(nl);
        let tag = self.u16();
        if self.ok && tag & 0x8000 != 0 {
            self.class(Some(tag & 0x7fff));
        }
        let version = self.u32();
        let n = self.u32();
        if n > 5000 {
            self.ok = false;
        }
        let mut fields = vec![];
        for _ in 0..n {
            if !self.ok {
                break;
            }
            let fl = self.u32() as usize;
            let fname = self.name(fl);
            let f = self.field(fname);
            fields.push(f);
        }
        let ids = self.u32() as usize;
        if !self.ok || ids > self.d.len() / 16 {
            self.ok = false;
        } else {
            self.o += ids * 16;
        }
        self.depth -= 1;
        if self.ok {
            self.classes.push(Class { name, index, parent: tag & 0x7fff, version, fields });
        }
        index
    }
    pub fn field(&mut self, name: String) -> Field {
        let kind = self.d.get(self.o).copied().unwrap_or(0);
        let flags = self.d.get(self.o + 1).copied().unwrap_or(0);
        self.o += 4;
        let extra = u16le(self.d, self.o.wrapping_sub(2)).unwrap_or(0);
        let mut f = Field { name, kind, flags, extra, count: 0, class: 0, inner: None };
        if kind == 0 || kind > 0x20 {
            self.ok = false;
            return f;
        }
        if flags & 0xf0 == 0x10 {
            f.count = self.u32();
        }
        match kind {
            0x0e => {
                if flags & 0x0f == 0 {
                    let tag = self.u16();
                    f.class = tag & 0x7fff;
                    if self.ok && tag & 0x8000 != 0 {
                        self.class(Some(tag & 0x7fff));
                    }
                }
            }
            0x0d => {
                let il = self.u32() as usize;
                let iname = self.name(il);
                if self.ok {
                    let g = self.field(iname);
                    f.inner = Some((g.kind, g.flags, g.count));
                    f.class = g.class;
                    if g.kind == 0x0e && g.flags & 0x0f == 0 {
                        let tag = self.u16();
                        if self.ok && tag & 0x8000 != 0 {
                            self.class(Some(tag & 0x7fff));
                        }
                    }
                }
            }
            _ => {}
        }
        f
    }
}

/// Reads the class list. Returns the classes read and whether the whole list was understood.
pub fn read_classes(unpacked: &[u8]) -> (Vec<Class>, bool) {
    let mut r = SchemaReader { d: unpacked, o: 0, next: 12, depth: 0, classes: vec![], ok: true };
    let mut whole = true;
    while r.o + 8 < unpacked.len() {
        // the list ends with a few zero bytes
        if unpacked[r.o..].iter().all(|b| *b == 0) {
            break;
        }
        r.class(None);
        if !r.ok {
            whole = false;
            break;
        }
    }
    (r.classes, whole)
}

// ---------------------------------------------------------------------------------------------
// Element records: levels and grids
// ---------------------------------------------------------------------------------------------

/// A value read from an element record.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Flag(bool),
    Int(i64),
    Num(f64),
    Nums(Vec<f64>),
    Text(String),
    /// a reference: the number of the object pointed at and its class number (0, 0 for none)
    Ref(u32, u16),
    /// a list of class values: one row of named values each
    Rows(Vec<Vec<(String, Val)>>),
    /// a run of bytes inside the record: where it starts and how long it is
    Span(usize, usize),
    Other,
}

pub struct Rec<'a> {
    pub d: &'a [u8],
    pub o: usize,
    /// the references met so far, in order: (number, class number, name of the field)
    pub refs: Vec<(u32, u16, String)>,
    /// where the words met so far stand (the place of their count of letters)
    pub texts: Vec<usize>,
    /// where each of the element's own references stands: its place, number and field
    pub spots: Vec<(usize, u32, String)>,
    /// where each object of the record starts
    pub starts: Vec<usize>,
    /// whether to note where every field stands (only for writing: it costs time)
    pub noting: bool,
    /// the fields in the order they stand: the object, the field's name, its first byte
    pub fields: Vec<(usize, String, usize)>,
}

impl<'a> Rec<'a> {
    /// Where a field of an object stands; for a part of a value its names one after the other.
    pub fn field(&self, object: usize, names: &[&str]) -> Option<usize> {
        let mut of_object = self.fields.iter().filter(|f| f.0 == object);
        let mut at = None;
        for n in names {
            at = Some(of_object.find(|f| f.1 == *n)?.2);
        }
        at
    }
    /// a record from its start: the class number has been read already
    pub fn new(d: &'a [u8]) -> Rec<'a> {
        Rec { d, o: 2, refs: vec![], texts: vec![], spots: vec![], starts: vec![], noting: false, fields: vec![] }
    }
    pub fn u8(&mut self) -> Option<u8> {
        let v = *self.d.get(self.o)?;
        self.o += 1;
        Some(v)
    }
    pub fn u32(&mut self) -> Option<u32> {
        let v = u32le(self.d, self.o)?;
        self.o += 4;
        Some(v)
    }
    pub fn f64(&mut self) -> Option<f64> {
        let v = f64::from_bits(u64le(self.d, self.o)?);
        self.o += 8;
        v.is_finite().then_some(v)
    }
    /// a reference: zero, or a number followed by the class number of what it points at
    pub fn reference(&mut self, class_limit: u16, field: &str) -> Option<(u32, u16)> {
        let at = self.o;
        let n = self.u32()?;
        if self.starts.len() == 1 {
            self.spots.push((at, n, field.to_string()));
        }
        if n == 0 {
            return Some((0, 0));
        }
        let c = u16le(self.d, self.o)?;
        self.o += 2;
        if c < 12 || c >= class_limit {
            return None;
        }
        self.refs.push((n, c, field.to_string()));
        Some((n, c))
    }
}

pub struct Layout<'a> {
    pub classes: &'a [Class],
    /// one more than the highest class number
    pub limit: u16,
    /// where each class number sits in `classes` (plus one; zero for none)
    pub slots: Vec<u32>,
}

impl<'a> Layout<'a> {
    pub fn new(classes: &'a [Class]) -> Layout<'a> {
        let limit = classes.iter().map(|c| c.index).max().unwrap_or(0).saturating_add(1);
        let mut slots = vec![0u32; limit as usize + 1];
        for (k, c) in classes.iter().enumerate() {
            if slots[c.index as usize] == 0 {
                slots[c.index as usize] = k as u32 + 1;
            }
        }
        Layout { classes, limit, slots }
    }
    pub fn by_index(&self, i: u16) -> Option<&'a Class> {
        match self.slots.get(i as usize) {
            Some(s) if *s > 0 => self.classes.get(*s as usize - 1),
            _ => None,
        }
    }
    pub fn number(&self, name: &str) -> u16 {
        self.classes.iter().find(|c| c.name == name).map(|c| c.index).unwrap_or(0)
    }
    /// Reads the fields of a class (its parents' fields first). None when a field is of a kind
    /// this reader does not handle or a value is not believable.
    pub fn read(&self, c: &Class, r: &mut Rec, out: &mut Vec<(String, Val)>, depth: u32) -> Option<()> {
        if depth > 8 {
            return None;
        }
        if c.parent != 0 {
            self.read(self.by_index(c.parent)?, r, out, depth + 1)?;
        }
        for f in &c.fields {
            if TRACE.load(std::sync::atomic::Ordering::Relaxed) {
                eprintln!("{}{}.{} kind {:02x} flags {:02x} extra {:04x} at {:#x}", "  ".repeat(depth as usize), c.name, f.name, f.kind, f.flags, f.extra, r.o);
            }
            if f.kind != 0x0d && f.extra & 0x0002 != 0 {
                // a working value: not kept in the file
                continue;
            }
            if r.noting {
                r.fields.push((r.starts.len().saturating_sub(1), f.name.clone(), r.o));
            }
            // sizes of the plain kinds: 1 flag, 2 one byte, 3 two bytes, 4 and 5 four bytes,
            // 6 four bytes (a short number), 7 eight bytes (a number), 0x0b eight bytes
            let size = match f.kind {
                0x01 | 0x02 => 1usize,
                0x03 => 2,
                0x04 | 0x05 | 0x06 => 4,
                0x07 | 0x0b => 8,
                _ => 0,
            };
            let v = match (f.kind, f.flags) {
                (0x06, 0x00) => {
                    let b = r.d.get(r.o..r.o + 4)?;
                    r.o += 4;
                    Val::Num(f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64)
                }
                (0x02, 0x00) | (0x03, 0x00) => {
                    r.d.get(r.o..r.o + size)?;
                    r.o += size;
                    Val::Other
                }
                (0x01, 0x10) | (0x02, 0x10) | (0x03, 0x10) | (0x06, 0x10) | (0x0b, 0x10) => {
                    let n = f.count.min(1 << 20) as usize * size;
                    r.d.get(r.o..r.o + n)?;
                    r.o += n;
                    Val::Other
                }
                (0x01, 0x50) | (0x02, 0x50) | (0x03, 0x50) | (0x06, 0x50) | (0x0b, 0x50) => {
                    let n = r.u32()? as usize;
                    if n > 16 << 20 {
                        return None;
                    }
                    r.d.get(r.o..r.o + n * size)?;
                    r.o += n * size;
                    // a run of bytes (a stored picture, for one): remembered by where it sits in the record
                    if f.kind == 0x02 { Val::Span(r.o - n, n) } else { Val::Other }
                }
                (0x0e, 0x13) => {
                    // a fixed row of plain links, four bytes each: the numbers of objects
                    // written elsewhere in the record
                    let mut v = vec![];
                    for _ in 0..f.count.min(4096) {
                        v.push(r.u32()? as f64);
                    }
                    Val::Nums(v)
                }
                (0x0e, 0x53) => {
                    let n = r.u32()? as usize;
                    if n > 1 << 20 {
                        return None;
                    }
                    r.d.get(r.o..r.o + n * 4)?;
                    r.o += n * 4;
                    Val::Other
                }
                (0x0e, 0x11) => {
                    for _ in 0..f.count.min(4096) {
                        r.reference(self.limit, &f.name)?;
                    }
                    Val::Other
                }
                (0x04, 0x10) | (0x05, 0x10) => {
                    for _ in 0..f.count.min(4096) {
                        r.u32()?;
                    }
                    Val::Other
                }
                (0x04, 0x50) | (0x05, 0x50) => {
                    let n = r.u32()?;
                    if n > 1_000_000 {
                        return None;
                    }
                    r.d.get(r.o..r.o + n as usize * 4)?;
                    r.o += n as usize * 4;
                    Val::Other
                }
                (0x07, 0x50) => {
                    let n = r.u32()?;
                    if n > 1_000_000 {
                        return None;
                    }
                    let b = r.d.get(r.o..r.o + n as usize * 8)?;
                    r.o += n as usize * 8;
                    // short lists of numbers are kept (the places of a free-form surface's grid lines)
                    if n > 0 && n <= 64 {
                        Val::Nums(b.chunks_exact(8).map(|c| f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])).collect())
                    } else {
                        Val::Other
                    }
                }
                (0x0e, 0x10) | (0x0e, 0x50) => {
                    // an array or list of class values, each stored in place
                    let n = if f.flags == 0x10 { f.count } else { r.u32()? };
                    if n > 1_000_000 {
                        return None;
                    }
                    let inner = self.by_index(f.class)?;
                    let mut rows = vec![];
                    for _ in 0..n {
                        let mut sub = vec![];
                        self.read(inner, r, &mut sub, depth + 1)?;
                        // only short lists are kept; long ones are just stepped over
                        if rows.len() < 256 {
                            rows.push(sub);
                        }
                    }
                    Val::Rows(rows)
                }
                (0x01, 0x00) => {
                    let b = r.u8()?;
                    if b > 1 {
                        return None;
                    }
                    Val::Flag(b == 1)
                }
                (0x04, 0x00) | (0x05, 0x00) => Val::Int(r.u32()? as i32 as i64),
                (0x0b, 0x00) => {
                    let v = u64le(r.d, r.o)? as i64;
                    r.o += 8;
                    Val::Int(v)
                }
                (0x07, 0x00) => Val::Num(r.f64()?),
                (0x09, 0x00) => {
                    // a 16-byte identifier
                    r.d.get(r.o..r.o + 16)?;
                    r.o += 16;
                    Val::Other
                }
                (0x07, 0x10) => {
                    let mut v = vec![];
                    for _ in 0..f.count.min(64) {
                        v.push(r.f64()?);
                    }
                    Val::Nums(v)
                }
                (0x0d, 0x50) => {
                    // a list of fixed rows: how many, then each row's plain values
                    let (ik, ifl, ic) = f.inner?;
                    let n = r.u32()? as usize;
                    if n > 1_000_000 || ifl != 0x10 {
                        return None;
                    }
                    let each = match ik {
                        0x07 | 0x0b => 8usize,
                        0x04 | 0x05 | 0x06 => 4,
                        0x01 | 0x02 => 1,
                        _ => return None,
                    };
                    let bytes = n * ic.min(64) as usize * each;
                    r.d.get(r.o..r.o + bytes)?;
                    r.o += bytes;
                    Val::Other
                }
                (0x0d, 0x10) => {
                    let (ik, ifl, ic) = f.inner?;
                    if (ik, ifl) == (0x0e, 0x10) {
                        // rows of class values, each stored in place
                        let inner = self.by_index(f.class)?;
                        let mut sub = vec![];
                        for _ in 0..(f.count.min(64) * ic.min(64)) {
                            sub.clear();
                            self.read(inner, r, &mut sub, depth + 1)?;
                        }
                        out.push((f.name.clone(), Val::Other));
                        continue;
                    }
                    if (ik, ifl) == (0x01, 0x10) {
                        // rows of yes/no values, one byte each; kept as 1 and 0
                        let n = (f.count.min(64) * ic.min(64)) as usize;
                        let b = r.d.get(r.o..r.o + n)?;
                        r.o += n;
                        out.push((f.name.clone(), Val::Nums(b.iter().map(|x| *x as f64).collect())));
                        continue;
                    }
                    if (ik, ifl) != (0x07, 0x10) {
                        return None;
                    }
                    let mut v = vec![];
                    for _ in 0..(f.count.min(64) * ic.min(64)) {
                        v.push(r.f64()?);
                    }
                    Val::Nums(v)
                }
                (0x08, 0x60) => {
                    r.texts.push(r.o);
                    let n = r.u32()? as usize;
                    if n > 1000 {
                        return None;
                    }
                    let b = r.d.get(r.o..r.o + n * 2)?;
                    r.o += n * 2;
                    let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                    let s = String::from_utf16(&units).ok()?;
                    if s.chars().any(|c| c.is_control()) {
                        return None;
                    }
                    Val::Text(s)
                }
                (0x0e, 0x01) if f.class == 0 && f.name == "m_blob" => {
                    // data an add-in keeps on an element: a marker, then (when there is data)
                    // the 16-byte identifier of its layout
                    if r.u32()? == 0xFFFF_FFFF {
                        r.d.get(r.o..r.o + 16)?;
                        r.o += 16;
                    }
                    Val::Other
                }
                (0x0e, 0x01) | (0x0e, 0x02) => {
                    let (n, c) = r.reference(self.limit, &f.name)?;
                    Val::Ref(n, c)
                }
                (0x0e, 0x03) => {
                    Val::Int(r.u32()? as i64)
                }
                (0x0e, 0x51) => {
                    // seen in fittings: four empty bytes in front of this one list when the
                    // fitting names its loss table
                    if f.name == "m_connectorData" && u32le(r.d, r.o) == Some(0) && matches!(u32le(r.d, r.o + 4), Some(1..=64)) && u32le(r.d, r.o + 8) == Some(0xFFFF_FFFF) {
                        r.o += 4;
                    }
                    let n = r.u32()?;
                    if n > 1_000_000 {
                        return None;
                    }
                    for _ in 0..n {
                        r.reference(self.limit, &f.name)?;
                    }
                    Val::Other
                }
                (0x0e, 0x00) => {
                    // a class value stored in place: its own fields follow
                    let inner = self.by_index(f.class)?;
                    let mut sub = vec![];
                    self.read(inner, r, &mut sub, depth + 1)?;
                    match sub.as_slice() {
                        [(_, v)] => v.clone(),
                        [] => Val::Other,
                        // a value with several parts keeps them, as one row
                        _ => Val::Rows(vec![sub]),
                    }
                }
                _ => return None,
            };
            out.push((f.name.clone(), v));
        }
        Some(())
    }
}

/// One record inside a partition: an element's data, or the short header kept beside it.
pub struct Record<'a> {
    pub id: i64,
    /// the class number the record starts with (0 for an empty record)
    pub class: u16,
    /// the record's bytes, class number included
    pub data: &'a [u8],
    /// true for the short per-element header, false for the element itself
    pub header: bool,
}

/// What walking a partition's records came to.
#[derive(Clone, Copy, Debug, Default)]
pub struct Walk {
    pub elements: usize,
    pub headers: usize,
    /// blocks (or parts of blocks) that are not laid out as records this reader knows
    pub unknown_blocks: usize,
}

/// For study: when on, the reader prints every field as it reaches it.
pub static TRACE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// For study prints: stands between the rows of a short list.
static SEP: (String, Val) = (String::new(), Val::Span(0, 0));

const MAX_RECORD: usize = 256 << 20;

pub enum Frame {
    Whole { id: i64, start: usize, end: usize, header: bool },
    Partial,
    Unknown,
}

/// Works out the record that starts at `o`. Two layouts are in use:
/// element: id (8 bytes), check value (4), length (4), data, length again (4);
/// header:  id (8 bytes), length (4), data, length again (4).
pub fn frame(buf: &[u8], o: usize, header_class: u16, class_limit: u16) -> Frame {
    let (Some(id), Some(a), Some(b), Some(c)) = (u64le(buf, o), u32le(buf, o + 8), u32le(buf, o + 12), u16le(buf, o + 16)) else {
        return Frame::Partial;
    };
    let id = id as i64;
    let mut partial = false;
    // element layout
    let len = b as usize;
    if len <= MAX_RECORD && (len == 0 || (len >= 2 && c >= 12 && c < class_limit)) {
        let (start, end) = (o + 16, o + 16 + len);
        match u32le(buf, end) {
            Some(t) if t as usize == len => return Frame::Whole { id, start, end, header: false },
            Some(_) => {}
            None => partial = true,
        }
    }
    // header layout
    let len = a as usize;
    if len <= MAX_RECORD && len >= 2 && (b & 0xFFFF) as u16 == header_class {
        let (start, end) = (o + 12, o + 12 + len);
        match u32le(buf, end) {
            Some(t) if t as usize == len => return Frame::Whole { id, start, end, header: true },
            Some(_) => {}
            None => partial = true,
        }
    }
    if partial {
        Frame::Partial
    } else {
        Frame::Unknown
    }
}

/// Goes through the records of one partition stream, in order. A record larger than a block
/// continues in the blocks that follow it.
pub fn for_each_record(blocks: &[Block], header_class: u16, class_limit: u16, mut each: impl FnMut(&Record)) -> Walk {
    let mut w = Walk::default();
    let mut carry: Vec<u8> = vec![];
    for b in blocks {
        if !b.verified {
            carry.clear();
            w.unknown_blocks += 1;
            continue;
        }
        let joined: Vec<u8>;
        let buf: &[u8] = if carry.is_empty() {
            &b.data
        } else {
            carry.extend_from_slice(&b.data);
            joined = std::mem::take(&mut carry);
            &joined
        };
        let mut o = 0;
        while o < buf.len() {
            // a run of headers ends with an id of all ones and eight zero bytes
            if u64le(buf, o) == Some(u64::MAX) && u64le(buf, o + 8) == Some(0) {
                o += 16;
                continue;
            }
            match frame(buf, o, header_class, class_limit) {
                Frame::Whole { id, start, end, header } => {
                    let data = &buf[start..end];
                    if header {
                        w.headers += 1;
                    } else {
                        w.elements += 1;
                    }
                    each(&Record { id, class: u16le(data, 0).unwrap_or(0), data, header });
                    o = end + 4;
                }
                Frame::Partial if buf.len() - o <= MAX_RECORD => {
                    carry = buf[o..].to_vec();
                    break;
                }
                _ => {
                    w.unknown_blocks += 1;
                    break;
                }
            }
        }
    }
    if !carry.is_empty() {
        w.unknown_blocks += 1;
    }
    w
}

/// One object of a record: the element itself first, then everything it points at.
pub struct Obj {
    pub class: u16,
    pub vals: Vec<(String, Val)>,
    /// field name and the place (in the record's list of objects) of the object it points at
    pub links: Vec<(String, usize)>,
}

impl Obj {
    pub fn get(&self, n: &str) -> Option<&Val> {
        self.vals.iter().find(|(k, _)| k == n).map(|(_, v)| v)
    }
    pub fn int(&self, n: &str) -> Option<i64> {
        match self.get(n) {
            Some(Val::Int(i)) => Some(*i),
            _ => None,
        }
    }
    pub fn num(&self, n: &str) -> Option<f64> {
        match self.get(n) {
            Some(Val::Num(v)) => Some(*v),
            _ => None,
        }
    }
    pub fn nums(&self, n: &str, count: usize) -> Option<&[f64]> {
        match self.get(n) {
            Some(Val::Nums(v)) if v.len() == count => Some(v),
            _ => None,
        }
    }
    pub fn text(&self, n: &str) -> Option<&str> {
        match self.get(n) {
            Some(Val::Text(t)) => Some(t),
            _ => None,
        }
    }
    pub fn flag(&self, n: &str) -> bool {
        matches!(self.get(n), Some(Val::Flag(true)))
    }
    /// A part of a value that has several parts ("m_Trf" has "m_or", its zero point).
    pub fn part(&self, n: &str, part: &str) -> Option<&Val> {
        match self.get(n) {
            Some(Val::Rows(rows)) if rows.len() == 1 => rows[0].iter().find(|(k, _)| k == part).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn part_nums(&self, n: &str, part: &str, count: usize) -> Option<&[f64]> {
        match self.part(n, part) {
            Some(Val::Nums(v)) if v.len() == count => Some(v),
            _ => None,
        }
    }
    pub fn link(&self, n: &str) -> Option<usize> {
        self.links.iter().find(|(k, _)| k == n).map(|(_, t)| *t)
    }
    /// True for an element that stands in the model itself: not a copy kept inside another
    /// element, not part of a family, not on its way out.
    pub fn own(&self, in_family: bool) -> bool {
        self.int("m_unplacedOwnerId") == Some(-1) && (in_family || self.int("m_famId") == Some(-1)) && !self.flag("m_moribund") && !self.flag("m_dummy")
    }
}

impl<'a> Layout<'a> {
    /// Reads a whole record: the element's own fields, then the objects it points at, then the
    /// objects those point at, and so on, each generation in the order its references were
    /// written. The answer is true only when this ends exactly at the record's last byte,
    /// which is the proof that every object was read by the right layout.
    pub fn graph(&self, rec: &Record) -> (Vec<Obj>, bool) {
        let (objs, whole, _) = self.graph_numbered(rec);
        (objs, whole)
    }

    /// The same, and also where each numbered object landed in the list: plain links
    /// (kept as numbers) point at objects by these numbers.
    pub fn graph_numbered(&self, rec: &Record) -> (Vec<Obj>, bool, std::collections::HashMap<u32, usize>) {
        let mut r = Rec::new(rec.data);
        self.walk(rec, &mut r)
    }
    /// The same, and where its words, references and objects stand in the record.
    pub fn graph_with_places<'d>(&self, rec: &Record<'d>) -> (Vec<Obj>, bool, Rec<'d>) {
        let mut r = Rec::new(rec.data);
        r.noting = true;
        let (objs, whole, _) = self.walk(rec, &mut r);
        (objs, whole, r)
    }

    /// Where the words in a record stand: the places of their counts of letters.
    pub fn text_places(&self, rec: &Record) -> Vec<usize> {
        let mut r = Rec::new(rec.data);
        self.walk(rec, &mut r);
        r.texts
    }

    fn walk(&self, rec: &Record, r: &mut Rec) -> (Vec<Obj>, bool, std::collections::HashMap<u32, usize>) {
        let mut objs: Vec<Obj> = vec![];
        let mut queue: std::collections::VecDeque<u16> = Default::default();
        let mut numbered: std::collections::HashMap<u32, usize> = Default::default();
        // objects read or waiting to be read so far
        let mut planned = 1usize;
        let mut next = Some(rec.class);
        while let Some(index) = next {
            let Some(class) = self.by_index(index) else { return (objs, false, numbered) };
            let mut vals = vec![];
            r.starts.push(r.o);
            let ok = self.read(class, r, &mut vals, 0).is_some();
            let mut links = vec![];
            for (n, c, field) in r.refs.drain(..) {
                // an object with a number is written once, however often it is pointed at
                let target = match numbered.get(&n) {
                    Some(t) if n != u32::MAX => *t,
                    _ => {
                        if n != u32::MAX {
                            numbered.insert(n, planned);
                        }
                        queue.push_back(c);
                        planned += 1;
                        planned - 1
                    }
                };
                links.push((field, target));
            }
            objs.push(Obj { class: index, vals, links });
            if !ok || objs.len() > 50_000 {
                return (objs, false, numbered);
            }
            next = queue.pop_front();
        }
        let whole = r.o == rec.data.len();
        (objs, whole, numbered)
    }

    /// The element's own fields and the first few objects it points at, in the order they
    /// are written (the element's lists of typed-in values come first). None unless the
    /// element's own fields all read; reading stops quietly at the first object that does not.
    pub fn own_and_first(&self, rec: &Record, more: usize) -> Option<Vec<Obj>> {
        let class = self.by_index(rec.class)?;
        let mut r = Rec::new(rec.data);
        let mut vals = vec![];
        self.read(class, &mut r, &mut vals, 0)?;
        let mut queue: std::collections::VecDeque<u16> = Default::default();
        let mut seen: std::collections::HashSet<u32> = Default::default();
        for (n, c, _) in r.refs.drain(..) {
            if n == u32::MAX || seen.insert(n) {
                queue.push_back(c);
            }
        }
        let mut objs = vec![Obj { class: rec.class, vals, links: vec![] }];
        while objs.len() <= more {
            let Some(index) = queue.pop_front() else { break };
            let Some(class) = self.by_index(index) else { break };
            let mut vals = vec![];
            if self.read(class, &mut r, &mut vals, 0).is_none() {
                break;
            }
            // (what these point at comes after the whole first row of objects)
            r.refs.clear();
            objs.push(Obj { class: index, vals, links: vec![] });
        }
        Some(objs)
    }

    /// The element's own fields only (not what it points at). None unless all of them read.
    pub fn own_fields(&self, rec: &Record) -> Option<Obj> {
        let class = self.by_index(rec.class)?;
        let mut r = Rec::new(rec.data);
        let mut vals = vec![];
        self.read(class, &mut r, &mut vals, 0)?;
        Some(Obj { class: rec.class, vals, links: vec![] })
    }
}

/// For study: reads a record with all the objects it points at. Gives the number of objects
/// read, whether reading ended exactly at the record's end, the class it stopped in, and one
/// line of values per object.
pub fn record_graph(classes: &[Class], rec: &Record) -> (usize, bool, String, Vec<String>) {
    let layout = Layout::new(classes);
    let (objs, whole) = layout.graph(rec);
    let name = |o: &Obj| layout.by_index(o.class).map(|c| c.name.clone()).unwrap_or_default();
    let last = objs.last().map(name).unwrap_or_default();
    let lines = objs
        .iter()
        .map(|o| {
            let vals: Vec<String> = o
                .vals
                .iter()
                .filter_map(|(k, v)| match v {
                    Val::Int(i) if *i != -1 && *i != 0 => Some(format!("{k}={i}")),
                    Val::Num(n) if *n != 0.0 => Some(format!("{k}={n:.4}")),
                    Val::Nums(n) => Some(format!("{k}={n:.3?}")),
                    Val::Text(t) => Some(format!("{k}={t:?}")),
                    Val::Rows(r) if !r.is_empty() && r.len() <= 6 => Some(format!("{k}={{{}}}", r.iter().flat_map(|row| row.iter().chain(std::iter::once(&SEP))).filter_map(|(n, v)| match v { Val::Nums(x) => Some(format!("{n}={x:.3?}")), Val::Text(t) => Some(format!("{n}={t:?}")), Val::Int(i) => Some(format!("{n}={i}")), Val::Num(x) => Some(format!("{n}={x:.4}")), Val::Flag(b) => Some(format!("{n}={b}")), Val::Span(..) => Some(";".to_string()), _ => None }).collect::<Vec<_>>().join(" "))),
                    Val::Rows(r) if !r.is_empty() => Some(format!("{k}=({} rows)", r.len())),
                    _ => None,
                })
                .collect();
            let links: Vec<String> = o.links.iter().map(|(k, t)| format!("{k}->#{t}")).collect();
            format!("{}: {} {}", name(o), vals.join(" "), links.join(" "))
        })
        .collect();
    (objs.len(), whole, last, lines)
}

/// For study: the plain values of a record's own fields as text, and whether all of them read.
pub fn record_fields(classes: &[Class], rec: &Record) -> (Vec<(String, String)>, bool) {
    let layout = Layout::new(classes);
    let Some(class) = layout.by_index(rec.class) else { return (vec![], false) };
    let mut r = Rec::new(rec.data);
    let mut vals = vec![];
    let whole = layout.read(class, &mut r, &mut vals, 0).is_some();
    let out = vals
        .into_iter()
        .filter_map(|(k, v)| {
            Some((
                k,
                match v {
                    Val::Flag(b) => b.to_string(),
                    Val::Int(i) => i.to_string(),
                    Val::Num(n) => n.to_string(),
                    Val::Nums(n) => format!("{n:?}"),
                    Val::Text(t) => t,
                    Val::Ref(..) | Val::Rows(..) | Val::Span(..) | Val::Other => return None,
                },
            ))
        })
        .collect();
    (out, whole)
}

pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A flat surface: how far it reaches along its own two directions (x from, y from, x to,
/// y to), its origin and the two directions. None unless the directions are unit length and
/// at right angles.
pub struct Flat {
    pub extent: [f64; 4],
    pub origin: [f64; 3],
    pub x: [f64; 3],
    pub y: [f64; 3],
}

pub fn flat(o: &Obj) -> Option<Flat> {
    let (e, p, x, y) = (o.nums("m_Envelope", 4)?, o.nums("m_origin", 3)?, o.nums("m_xVec", 3)?, o.nums("m_yVec", 3)?);
    if (dot(x, x) - 1.0).abs() > 1e-9 || (dot(y, y) - 1.0).abs() > 1e-9 || dot(x, y).abs() > 1e-9 {
        return None;
    }
    if e.iter().chain(p.iter()).any(|v| v.abs() > 1e7) {
        return None;
    }
    Some(Flat { extent: [e[0], e[1], e[2], e[3]], origin: [p[0], p[1], p[2]], x: [x[0], x[1], x[2]], y: [y[0], y[1], y[2]] })
}

/// The numbers of the classes this reader looks for.
struct Wanted {
    header: u16,
    level: u16,
    grid: u16,
    plane: u16,
    wall: u16,
    arc_wall: u16,
    arc: u16,
    cyl: u16,
    line: u16,
    wall_types: [u16; 5],
    stair_type: u16,
    option_set: u16,
    phase: u16,
    all_phases: u16,
    units: u16,
    view_types: [u16; 2],
    phase_filter: u16,
    elev: u16,
    elev_arrow: u16,
    /// the types of levels and of grids, scope boxes, and the collections sheets are sorted into
    datum_types: [u16; 2],
    scope_box: u16,
    collection: u16,
    views: [(u16, &'static str); 8],
}

impl Wanted {
    pub fn new(l: &Layout) -> Wanted {
        Wanted {
            header: l.number("ElementHeader"),
            level: l.number("Level"),
            grid: l.number("Grid"),
            plane: l.number("Plane"),
            wall: l.number("SWall"),
            arc_wall: l.number("ArcWall"),
            arc: l.number("GArc"),
            cyl: l.number("CylSurf"),
            line: l.number("GLine"),
            wall_types: [l.number("BasicWallType"), l.number("WallAttributes"), l.number("CurtainWallType"), l.number("NewCurtainWallType"), l.number("StackedWallType")],
            stair_type: l.number("StairsType"),
            option_set: l.number("DesignOptionSet"),
            phase: l.number("ProjectPhase"),
            all_phases: l.number("AllProjectPhases"),
            units: l.number("UnitsElem"),
            view_types: [l.number("DBViewType"), l.number("DBViewTypeAreaPlan")],
            phase_filter: l.number("PhaseFilterElem"),
            elev: l.number("InteriorElev"),
            elev_arrow: l.number("InteriorElevArrow"),
            datum_types: [l.number("LevelAttributes"), l.number("GridAttributes")],
            scope_box: l.number("VolumeOfInterest"),
            collection: l.number("SheetCollection"),
            views: [
                (l.number("DBViewPlan"), "plan"),
                (l.number("DBViewSection"), "section or elevation"),
                (l.number("DBView3d"), "3D view"),
                (l.number("DBViewDrafting"), "drafting view"),
                (l.number("DBViewAnonDrafting"), "drafting view"),
                (l.number("DBViewLegend"), "legend"),
                (l.number("DBViewSchedule"), "schedule"),
                (l.number("DBViewRendering"), "rendering"),
            ],
        }
    }
}

/// What was gathered from the element records, keyed by element id until the end.
#[derive(Default)]
struct Found {
    levels: Vec<(i64, String, f64)>,
    grids: Vec<(i64, String, [f64; 4])>,
    /// id, wall, base level id, top level id, type id
    walls: Vec<(i64, RvtWall, i64, i64, i64)>,
    wall_types: Vec<(i64, RvtWallType)>,
    stair_types: Vec<(i64, RvtStairType)>,
    views: Vec<(i64, RvtView)>,
    sheets: Vec<(i64, RvtSheet)>,
    curved_grids: usize,
    /// grids that are arcs: a point each passes through between its ends
    grid_mids: Vec<(i64, [f64; 2])>,
    /// true when the file itself is a family: then everything in it is part of that family
    in_family: bool,
    /// curved walls brought in as runs of straight pieces
    curved_ids: Vec<i64>,
    /// records of a wanted class that did not read to their exact end
    unread: usize,
    /// walls that read to their end but have no straight level line or no side faces
    odd_walls: Vec<i64>,
    /// walls whose bottom is known only as a height above their level
    by_level: Vec<(i64, f64)>,
    /// each set of design options and the option that is its main one
    main_options: Vec<(i64, i64)>,
    /// walls that belong to a design option: wall, option
    wall_options: std::collections::HashMap<i64, i64>,
    /// the project's phases of work: their numbers in order, and their names
    phase_order: Vec<i64>,
    phase_names: Vec<(i64, String)>,
    /// how the project writes each kind of measure: measure, unit, the step it rounds to
    rounding: Vec<(String, String, f64)>,
    /// the kinds of view: family (the number the file gives it, 0 for area plans) and name
    view_types: Vec<(i64, (i64, String))>,
    /// the phase filters: name, and how new, existing, demolished and temporary things show
    phase_filters: Vec<(i64, (String, Vec<i64>))>,
    /// elevation markers: the kind of view they make and their arrows; and each arrow's view
    elev_marks: Vec<(i64, (i64, Vec<i64>))>,
    elev_arrows: Vec<(i64, i64)>,
    /// types of levels and grids: name, and for levels what their heights are measured from
    datum_types: Vec<(i64, (String, i64))>,
    scope_boxes: Vec<(i64, String)>,
    collections: Vec<(i64, String)>,
    /// what levels and grids say about themselves: type, scope box, level above, structural,
    /// building story (the last three only for levels)
    datums: Vec<(i64, [i64; 5])>,
}

/// The short name inside one of the file's long names for a measure or unit:
/// "autodesk.spec.aec:area-2.0.0" gives "area".
fn short_name(v: Option<&Val>) -> String {
    let text = match v {
        Some(Val::Rows(r)) if r.len() == 1 => r[0].iter().find_map(|(_, v)| if let Val::Text(t) = v { Some(t.as_str()) } else { None }).unwrap_or(""),
        Some(Val::Text(t)) => t.as_str(),
        _ => "",
    };
    let tail = text.rsplit(':').next().unwrap_or("");
    tail.split('-').next().unwrap_or("").to_string()
}

/// The whole number (or the number of another element) a set of values holds under one number.
pub fn whole_value(o: &Obj, n: i64) -> Option<i64> {
    let Some(Val::Rows(rows)) = o.get("m_paramSet") else { return None };
    rows.iter().find_map(|row| {
        let int = |k: &str| row.iter().find(|(x, _)| x == k).and_then(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None });
        if int("m_paramId") == Some(n) { int("m_value") } else { None }
    })
}

/// A later copy of the same element replaces the earlier one.
pub fn keep<T>(list: &mut Vec<(i64, T)>, id: i64, item: T) {
    match list.iter_mut().find(|x| x.0 == id) {
        Some(x) => x.1 = item,
        None => list.push((id, item)),
    }
}

impl Found {
    pub fn take(&mut self, rec: &Record, layout: &Layout, w: &Wanted) {
        let c = rec.class;
        if c == 0 {
            return;
        }
        if let Some((_, kind)) = w.views.iter().find(|v| v.0 == c) {
            // views need their own fields and, for the phase they show, their typed-in
            // values (setting -1012102 holds the phase's number)
            match layout.own_and_first(rec, 5) {
                Some(objs) if objs[0].int("m_id") == Some(rec.id) => {
                    // (whole-number settings and settings that name another element)
                    let mut sets: Vec<(i64, i64)> = vec![];
                    for o in &objs[1..] {
                        if let Some(Val::Rows(rows)) = o.get("m_paramSet") {
                            for row in rows {
                                let int = |n: &str| row.iter().find(|(k, _)| k == n).and_then(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None });
                                if let (Some(id), Some(value)) = (int("m_paramId"), int("m_value")) {
                                    sets.push((id, value));
                                }
                            }
                        }
                    }
                    self.view(&objs[0], kind, &sets);
                    // how the view shows surfaces (kept with its display settings)
                    if matches!(*kind, "3D view" | "plan" | "section or elevation" | "drafting view" | "legend") {
                        let (all, _) = layout.graph(rec);
                        let surfaces = all.iter().find_map(|o| if let Some(Val::Int(n)) = o.part("m_model", "m_surfaces") { Some(*n) } else { None });
                        if let (Some(n), Some(v)) = (surfaces, self.views.iter_mut().find(|v| v.0 == rec.id)) {
                            v.1.surfaces = n;
                        }
                        // a plan's view range: the heights of its planes (cut, top, bottom, view
                        // depth), each above a level it names (found by looking at the sample
                        // projects: most plans give 4'-0" and 7'-6", the usual cut and top)
                        if *kind == "plan" {
                            let range = all.iter().find_map(|o| {
                                let heights = o.nums("m_viewDepthPlaneOffsets", 5)?;
                                let Some(Val::Rows(rows)) = o.get("m_viewDepthPlaneLevelIds") else { return None };
                                let level = |i: usize| rows.get(i)?.iter().find(|(k, _)| k == "m_id").and_then(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None });
                                let plane = |i: usize| level(i).filter(|_| heights[i].is_finite() && heights[i].abs() < 1.0e4).map(|l| (l, heights[i]));
                                Some([plane(0), plane(1), plane(2), plane(3)])
                            });
                            if let (Some(r), Some(v)) = (range, self.views.iter_mut().find(|v| v.0 == rec.id)) {
                                v.1.range = r;
                            }
                        }
                    }
                    // a sheet also keeps typed-in words, further on in its record
                    if let Some(sheet) = self.sheets.iter_mut().find(|s| s.0 == rec.id) {
                        let (all, _) = layout.graph(rec);
                        if let Some(e) = all.first() {
                            sheet.1.words = crate::rvt_parts::texts(e, &all);
                        }
                    }
                }
                _ => self.unread += 1,
            }
            return;
        }
        if c == w.option_set {
            // a set of design options names the one that counts as part of the building
            if let Some(e) = layout.own_fields(rec).filter(|e| e.int("m_id") == Some(rec.id)) {
                keep(&mut self.main_options, rec.id, e.int("m_mainDesignOption").unwrap_or(-1));
            }
            return;
        }
        if c == w.units {
            // the project's units: for each kind of measure the unit it is written in and
            // the step it is rounded to (families carry units of their own: not these)
            if let Some(e) = layout.own_fields(rec).filter(|e| e.int("m_id") == Some(rec.id) && e.int("m_famId") == Some(-1)) {
                if let Some(Val::Rows(pairs)) = e.part("m_units", "m_formatOptionsMap") {
                    let get = |row: &'_ [(String, Val)], n: &str| -> Option<Val> { row.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone()) };
                    self.rounding = pairs
                        .iter()
                        .filter_map(|p| {
                            let measure = short_name(get(p, "first").as_ref());
                            let Some(Val::Rows(second)) = get(p, "second") else { return None };
                            let how = second.first()?;
                            let unit = short_name(get(how, "m_unitTypeId").as_ref());
                            let Some(Val::Num(step)) = get(how, "m_accuracy") else { return None };
                            Some((measure, unit, step)).filter(|x| !x.0.is_empty() && x.2.is_finite() && x.2 > 0.0)
                        })
                        .collect();
                }
            }
            return;
        }
        if c == w.elev || c == w.elev_arrow {
            // an elevation view gets its kind from the marker whose arrow made it
            if let Some(e) = layout.own_fields(rec).filter(|e| e.int("m_id") == Some(rec.id) && e.own(self.in_family)) {
                if c == w.elev_arrow {
                    if let Some(view) = e.int("m_dbViewId") {
                        keep(&mut self.elev_arrows, rec.id, view);
                    }
                } else if let (Some(kind), Some(Val::Rows(rows))) = (e.int("m_symbolId"), e.get("m_arrowIds")) {
                    let arrows = rows.iter().filter_map(|r| r.iter().find_map(|(_, v)| if let Val::Int(i) = v { Some(*i) } else { None })).filter(|i| *i > 0).collect();
                    keep(&mut self.elev_marks, rec.id, (kind, arrows));
                }
            }
            return;
        }
        if c == w.scope_box || c == w.collection || w.datum_types.contains(&c) {
            let (objs, _) = layout.graph(rec);
            let Some(e) = objs.first().filter(|e| e.int("m_id") == Some(rec.id) && (self.in_family || e.int("m_famId").unwrap_or(-1) == -1)) else { return };
            if c == w.collection {
                keep(&mut self.collections, rec.id, e.text("m_sheetCollectionName").unwrap_or("").to_string());
            } else if c == w.scope_box {
                // (its name is kept among its words)
                if let Some((_, name)) = crate::rvt_parts::texts(e, &objs).into_iter().find(|t| t.0 == -1012205) {
                    keep(&mut self.scope_boxes, rec.id, name);
                }
            } else if let Some(name) = e.link("m_symbolInfo").and_then(|i| objs.get(i)).and_then(|o| o.text("m_name")) {
                keep(&mut self.datum_types, rec.id, (name.to_string(), e.int("m_baseElevation").unwrap_or(0)));
            }
            return;
        }
        if c == w.phase_filter {
            if let Some(e) = layout.own_fields(rec).filter(|e| e.int("m_id") == Some(rec.id) && e.int("m_famId") == Some(-1)) {
                // how things of each standing show, kept right after the name and one yes/no
                // byte: a count of seven, then seven whole numbers for none, past, existing,
                // demolished, new, temporary and future (0 not shown, 1 as they are, 2 drawn
                // differently); new, existing, demolished and temporary are kept
                let name = e.text("m_name").unwrap_or("").to_string();
                let key: Vec<u8> = name.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
                let mut shows = vec![];
                if let Some(at) = (!key.is_empty()).then(|| rec.data.windows(key.len()).position(|w| w == key.as_slice())).flatten() {
                    let from = at + key.len() + 1;
                    let word = |i: usize| rec.data.get(from + i * 4..from + i * 4 + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as i64);
                    if word(0) == Some(7) {
                        let all: Vec<i64> = (1..=7).filter_map(word).collect();
                        if all.len() == 7 && all.iter().all(|x| (0..=2).contains(x)) {
                            shows = vec![all[4], all[2], all[3], all[5]];
                        }
                    }
                }
                keep(&mut self.phase_filters, rec.id, (name, shows));
            }
            return;
        }
        if w.view_types.contains(&c) {
            // a kind of view: its name, and which family of views it belongs to
            let (objs, _) = layout.graph(rec);
            if let Some(e) = objs.first().filter(|e| e.int("m_id") == Some(rec.id) && (self.in_family || e.int("m_famId") == Some(-1))) {
                if let Some(name) = e.link("m_symbolInfo").and_then(|i| objs.get(i)).and_then(|o| o.text("m_name")).filter(|n| !n.is_empty()) {
                    let family = if c == w.view_types[1] { 0 } else { e.int("m_systemFamilyIdx").unwrap_or(-1) };
                    keep(&mut self.view_types, rec.id, (family, name.to_string()));
                }
            }
            return;
        }
        if c == w.phase || c == w.all_phases {
            // the phases of work: each one's name, and one record with their order
            // (families loaded into the file carry phases of their own: those are not the project's)
            if let Some(e) = layout.own_fields(rec).filter(|e| e.int("m_id") == Some(rec.id) && e.int("m_famId") == Some(-1)) {
                if c == w.phase {
                    keep(&mut self.phase_names, rec.id, e.text("m_name").unwrap_or("").to_string());
                } else if let Some(Val::Rows(rows)) = e.get("m_phaseIds") {
                    self.phase_order = rows.iter().filter_map(|r| r.iter().find_map(|(k, v)| match v {
                        Val::Int(i) if k == "m_id" => Some(*i),
                        _ => None,
                    })).collect();
                }
            }
            return;
        }
        if ![w.level, w.grid, w.wall, w.arc_wall, w.stair_type].contains(&c) && !w.wall_types.contains(&c) {
            return;
        }
        let (objs, whole) = layout.graph(rec);
        let Some(e) = objs.first() else { return };
        if !whole || e.int("m_id") != Some(rec.id) {
            self.unread += 1;
            return;
        }
        if c == w.stair_type || w.wall_types.contains(&c) {
            // types: only "part of a family" rules them out
            if !self.in_family && e.int("m_famId") != Some(-1) {
                return;
            }
            let Some(name) = e.link("m_symbolInfo").and_then(|i| objs.get(i)).and_then(|o| o.text("m_name")).filter(|n| !n.is_empty()) else { return };
            if c == w.stair_type {
                if let (Some(r), Some(t), Some(wd)) = (e.num("m_maxRiserHeight"), e.num("m_minTreadDepth"), e.num("m_minRunWidth")) {
                    keep(&mut self.stair_types, rec.id, RvtStairType { name: name.to_string(), max_riser: r, min_tread: t, min_run_width: wd });
                }
            } else {
                let found = crate::rvt_parts::layers_of(e, &objs);
                let layers: Vec<f64> = found.iter().map(|l| l.0).collect();
                let materials = found.iter().map(|l| l.1).collect();
                keep(&mut self.wall_types, rec.id, RvtWallType { texts: crate::rvt_parts::texts(e, &objs), name: name.to_string(), width: layers.iter().sum(), layers, materials });
            }
            return;
        }
        if !e.own(self.in_family) {
            return;
        }
        if c == w.wall || c == w.arc_wall {
            // (a wall that was taken down is kept with the phase it went in: views decide
            // whether it shows;) one inside a design option is kept until the end, when the
            // main options are known
            match e.int("m_designOptionId").filter(|o| *o > 0) {
                Some(o) => self.wall_options.insert(rec.id, o),
                None => self.wall_options.remove(&rec.id),
            };
        }
        if c == w.level || c == w.grid {
            let Some(name) = e.text("m_text").filter(|n| !n.is_empty()) else { return };
            let set = |n: i64| objs[1..].iter().filter_map(|o| whole_value(o, n)).next();
            let facts = [e.int("m_attrId").unwrap_or(-1), set(-1012201).unwrap_or(-1), set(-1007110).unwrap_or(-1), set(-1007112).unwrap_or(0), e.flag("m_isBuildingStory") as i64];
            keep(&mut self.datums, rec.id, facts);
            let surface = e.link("m_pSurface").and_then(|i| objs.get(i));
            let plane = surface.filter(|o| o.class == w.plane).and_then(flat);
            if c == w.level {
                // a level's surface is a level plane; its height is the level's elevation
                if let Some(p) = plane.filter(|p| (p.x[0] * p.y[1] - p.x[1] * p.y[0]).abs() > 1.0 - 1e-9) {
                    let (id, name, z) = (rec.id, name.to_string(), p.origin[2]);
                    match self.levels.iter_mut().find(|x| x.0 == id) {
                        Some(x) => *x = (id, name, z),
                        None => self.levels.push((id, name, z)),
                    }
                }
            } else {
                // a straight grid's surface is an upright plane: one direction level, one upright
                let line = plane.and_then(|p| {
                    let (h, from, to) = if p.x[2].abs() < 1e-9 && p.y[2].abs() > 1.0 - 1e-9 {
                        (p.x, p.extent[0], p.extent[2])
                    } else if p.y[2].abs() < 1e-9 && p.x[2].abs() > 1.0 - 1e-9 {
                        (p.y, p.extent[1], p.extent[3])
                    } else {
                        return None;
                    };
                    (to > from).then_some([p.origin[0] + h[0] * from, p.origin[1] + h[1] * from, p.origin[0] + h[0] * to, p.origin[1] + h[1] * to])
                });
                // a curved grid's surface is an upright round one: the part of the circle
                // between its two angles. (No file at hand holds one: this follows the
                // round sides of curved walls, which are kept the same way.)
                let bend = surface.filter(|o| o.class == w.cyl).and_then(|s| round_line(s.nums("m_Envelope", 4)?, s.nums("m_center", 3)?, s.nums("m_xVec", 3)?, s.nums("m_yVec", 3)?, s.nums("m_zVec", 3)?, s.num("m_radius")?));
                match line.map(|l| (l, None)).or(bend.map(|(l, m)| (l, Some(m)))) {
                    Some((l, m)) => {
                        let (id, name) = (rec.id, name.to_string());
                        match self.grids.iter_mut().find(|x| x.0 == id) {
                            Some(x) => *x = (id, name, l),
                            None => self.grids.push((id, name, l)),
                        }
                        self.grid_mids.retain(|x| x.0 != id);
                        if let Some(m) = m {
                            self.grid_mids.push((id, m));
                        }
                    }
                    None => self.curved_grids += 1,
                }
            }
            return;
        }
        if c == w.arc_wall {
            // a curved wall: its line is an arc lying level; its bottom and top are the reach of
            // its upright round side faces. It comes in as a run of short straight pieces.
            let arc = e.link("m_pCurveDriver").and_then(|i| objs.get(i)).and_then(|d| d.link("m_pCrv")).and_then(|i| objs.get(i)).filter(|o| o.class == w.arc);
            let read = arc.and_then(|a| Some((a.nums("m_endParams", 2)?, a.nums("m_center", 3)?, a.nums("m_xVec", 3)?, a.nums("m_yVec", 3)?, a.num("m_radius")?)));
            let Some((ends, centre, x, y, radius)) = read else {
                self.odd_walls.push(rec.id);
                return;
            };
            let span = ends[1] - ends[0];
            if x[2].abs() > 1e-9 || y[2].abs() > 1e-9 || !(radius > 1e-6) || !(span > 1e-6) || span > std::f64::consts::TAU + 1e-6 || centre.iter().chain([radius].iter()).any(|v| v.abs() > 1e7) {
                self.odd_walls.push(rec.id);
                return;
            }
            let (mut low, mut high) = (f64::MAX, f64::MIN);
            for s in objs.iter().filter(|o| o.class == w.cyl) {
                let (Some(env), Some(c0), Some(z)) = (s.nums("m_Envelope", 4), s.nums("m_center", 3), s.nums("m_zVec", 3)) else { continue };
                if z[2].abs() > 1.0 - 1e-9 && env.iter().chain(c0.iter()).all(|v| v.abs() < 1e7) {
                    for v in [env[1], env[3]] {
                        low = low.min(c0[2] + z[2] * v);
                        high = high.max(c0[2] + z[2] * v);
                    }
                }
            }
            if !(high > low) {
                self.odd_walls.push(rec.id);
                return;
            }
            let pieces = ((span / CURVED_WALL_STEP).ceil() as usize).clamp(1, 48);
            let at = |i: usize| {
                let t = ends[0] + span * i as f64 / pieces as f64;
                [centre[0] + radius * (x[0] * t.cos() + y[0] * t.sin()), centre[1] + radius * (x[1] * t.cos() + y[1] * t.sin())]
            };
            self.walls.retain(|x| x.0 != rec.id);
            for i in 0..pieces {
                let wall = RvtWall { id: rec.id, texts: crate::rvt_parts::texts(e, &objs), phase_id: e.int("m_createdPhaseId").unwrap_or(-1), gone_id: e.int("m_demolishedPhaseId").unwrap_or(-1), lean: [0.0; 2], from: at(i), to: at(i + 1), base_level: String::new(), top_level: String::new(), base: low, height: high - low, type_name: String::new(), flipped: e.flag("m_isFlipped") };
                self.walls.push((rec.id, wall, e.int("m_assocLevelId").unwrap_or(-1), e.int("m_upToLevelId").unwrap_or(-1), e.int("m_WallAttributesId").unwrap_or(-1)));
            }
            if !self.curved_ids.contains(&rec.id) {
                self.curved_ids.push(rec.id);
            }
            return;
        }
        // a straight wall: its line is the curve its driver points at
        let curve = e.link("m_pCurveDriver").and_then(|i| objs.get(i)).and_then(|d| d.link("m_pCrv")).and_then(|i| objs.get(i));
        let Some(curve) = curve.filter(|o| o.class == w.line) else {
            self.odd_walls.push(rec.id);
            return;
        };
        let (Some(ends), Some(o), Some(d)) = (curve.nums("m_endParams", 2), curve.nums("m_origin", 3), curve.nums("m_dirVec", 3)) else {
            self.odd_walls.push(rec.id);
            return;
        };
        if (dot(d, d) - 1.0).abs() > 1e-9 || d[2].abs() > 1e-9 || !(ends[1] - ends[0] > 1e-6) || o.iter().chain(ends.iter()).any(|v| v.abs() > 1e7) {
            self.odd_walls.push(rec.id);
            return;
        }
        let mut ends = [ends[0], ends[1]];
        self.by_level.retain(|x| x.0 != rec.id);
        // bottom and top: the reach of the wall's side faces, which are upright planes along its line
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for p in objs.iter().filter(|o| o.class == w.plane).filter_map(flat) {
            if p.y[2].abs() > 1.0 - 1e-9 && dot(&p.x, d).abs() > 1.0 - 1e-9 {
                for v in [p.extent[1], p.extent[3]] {
                    let z = p.origin[2] + p.y[2] * v;
                    low = low.min(z);
                    high = high.max(z);
                }
            }
        }
        // a leaning wall: its side faces run along its line too, but rise at a slant. How far
        // they move sideways for each unit of height is the wall's lean; its line is given at
        // a height of its own, and is brought down the slant to the wall's bottom.
        let (mut lean, mut at) = ([0.0; 2], [o[0], o[1]]);
        if !(high > low) {
            for p in objs.iter().filter(|o| o.class == w.plane).filter_map(flat) {
                if p.y[2].abs() > LEAN_LEAST && p.y[2].abs() < 1.0 - 1e-9 && dot(&p.x, d).abs() > 1.0 - 1e-9 {
                    for v in [p.extent[1], p.extent[3]] {
                        let z = p.origin[2] + p.y[2] * v;
                        low = low.min(z);
                        high = high.max(z);
                    }
                    lean = [p.y[0] / p.y[2], p.y[1] / p.y[2]];
                }
            }
            if high > low {
                let by = low - o[2];
                at = [o[0] + lean[0] * by, o[1] + lean[1] * by];
            }
        }
        if !(high > low) {
            // a wall without faces of its own. One kind closes the hole a door or window left
            // in another wall: the box it fills is kept with it.
            let fill = e.link("m_miscData").and_then(|i| objs.get(i)).into_iter().chain(objs.iter()).filter_map(|o| o.link("m_infillInfo")).filter_map(|i| objs.get(i)).next();
            let boxed = fill.filter(|f| f.int("m_hostId").unwrap_or(-1) > 0).and_then(|f| f.nums("m_bbox", 6)).filter(|b| b.iter().all(|v| v.abs() < 1e7) && b[5] > b[2] && b[3] >= b[0] && b[4] >= b[1]);
            // (a filling whose box is empty fills nothing: there is no wall to bring in)
            if fill.filter(|f| f.int("m_hostId").unwrap_or(-1) > 0).and_then(|f| f.nums("m_bbox", 6)).is_some_and(|b| b[0] > b[3] && b[1] > b[4] && b[2] > b[5]) {
                self.walls.retain(|x| x.0 != rec.id);
                return;
            }
            let values = crate::rvt_parts::texts(e, &objs);
            let value = |n: i64| values.iter().find(|t| t.0 == n).and_then(|t| t.1.strip_prefix("\u{1}n")).and_then(|t| t.parse::<f64>().ok()).filter(|x| x.abs() < 1e5);
            if let Some(b) = boxed {
                (low, high) = (b[2], b[5]);
                // (its stretch of the wall's line: the box around a wall that stands at an
                // angle is larger than the wall by its thickness)
                let thick = self.wall_types.iter().find(|t| Some(t.0) == e.int("m_WallAttributesId")).map(|t| t.1.width).unwrap_or(0.0);
                let k = if d[0].abs() >= d[1].abs() { 0 } else { 1 };
                let long = ((b[k + 3] - b[k] - thick * d[1 - k].abs()) / d[k].abs()).max(0.0);
                let mid = ((b[0] + b[3]) * 0.5 - o[0]) * d[0] + ((b[1] + b[4]) * 0.5 - o[1]) * d[1];
                ends = [mid - long * 0.5, mid + long * 0.5];
            } else if let (Some(off), Some(tall)) = (value(-1001108), value(-1001101).filter(|h| *h > 1e-3)) {
                // the other kind is a curtain wall whose panels are all things of their own:
                // it stands as far off its level, and as high, as its own values say
                (low, high) = (off, off + tall);
                self.by_level.push((rec.id, off));
            }
            if !(high > low) || !(ends[1] - ends[0] > 1e-6) {
                self.by_level.retain(|x| x.0 != rec.id);
                self.odd_walls.push(rec.id);
                return;
            }
        }
        let wall = RvtWall {
            id: rec.id,
            texts: crate::rvt_parts::texts(e, &objs),
            phase_id: e.int("m_createdPhaseId").unwrap_or(-1), gone_id: e.int("m_demolishedPhaseId").unwrap_or(-1),
            lean,
            from: [at[0] + d[0] * ends[0], at[1] + d[1] * ends[0]],
            to: [at[0] + d[0] * ends[1], at[1] + d[1] * ends[1]],
            base_level: String::new(),
            top_level: String::new(),
            base: low,
            height: high - low,
            type_name: String::new(),
            flipped: e.flag("m_isFlipped"),
        };
        let item = (rec.id, wall, e.int("m_assocLevelId").unwrap_or(-1), e.int("m_upToLevelId").unwrap_or(-1), e.int("m_WallAttributesId").unwrap_or(-1));
        match self.walls.iter_mut().find(|x| x.0 == rec.id) {
            Some(x) => *x = item,
            None => self.walls.push(item),
        }
    }
}

/// The least a leaning wall's side rises for each unit along its slant (the cosine of 80
/// degrees: BIMCraft's own limit, the steepest lean its walls take).
const LEAN_LEAST: f64 = 0.17364817766693033;

/// The ends of a curved grid line, and a point between them, from its upright round surface:
/// the angles its reach runs between, its centre, its three directions and its radius.
pub fn round_line(env: &[f64], c: &[f64], x: &[f64], y: &[f64], z: &[f64], r: f64) -> Option<([f64; 4], [f64; 2])> {
    let span = env[2] - env[0];
    if z[2].abs() < 1.0 - 1e-9 || x[2].abs() > 1e-9 || y[2].abs() > 1e-9 || !(r > 1e-6) || !(span > 1e-6) || span > std::f64::consts::TAU - 1e-6 || c.iter().chain([r].iter()).any(|v| v.abs() > 1e7) {
        return None;
    }
    let at = |t: f64| [c[0] + r * (x[0] * t.cos() + y[0] * t.sin()), c[1] + r * (x[1] * t.cos() + y[1] * t.sin())];
    let (a, b) = (at(env[0]), at(env[2]));
    Some(([a[0], a[1], b[0], b[1]], at(env[0] + span * 0.5)))
}

/// A curved wall comes in as straight pieces of at most this much of a turn each
/// (BIMCraft's own choice: 7.5 degrees keeps the pieces within a hair of the true curve).
const CURVED_WALL_STEP: f64 = std::f64::consts::PI / 24.0;

impl Found {

    pub fn view(&mut self, e: &Obj, kind: &str, sets: &[(i64, i64)]) {
        let set = |n: i64| sets.iter().find(|s| s.0 == n).map(|s| s.1);
        let phase_id = set(-1012102).unwrap_or(-1);
        if !e.own(self.in_family) {
            return;
        }
        let (Some(id), Some(name)) = (e.int("m_id"), e.text("m_viewName").filter(|n| !n.is_empty())) else { return };
        if let Some(number) = e.text("m_sheetNumber").filter(|n| !n.is_empty()) {
            keep(&mut self.sheets, id, RvtSheet { number: number.to_string(), name: name.to_string(), id, words: vec![], collection_id: e.int("m_sheetCollectionId").unwrap_or(-1), issued: e.text("m_issueDate").unwrap_or("").to_string(), unlisted: !e.flag("m_bScheduled") });
            return;
        }
        let kind = match (kind, e.int("m_planViewType")) {
            ("plan", Some(1)) => "floor plan",
            ("plan", Some(2)) => "ceiling plan",
            (k, _) => k,
        };
        // stored as drawing size over real size; 0.01 is 1:100
        let scale = match e.num("m_scale") {
            Some(s) if s > 1e-9 && s <= 1000.0 => {
                let r = 1.0 / s;
                if (r - r.round()).abs() < 1e-6 { r.round() } else { r }
            }
            _ => 0.0,
        };
        let v3 = |n: &str| e.nums(n, 3).filter(|v| v.iter().all(|x| x.is_finite() && x.abs() < 1.0e7)).map(|v| [v[0], v[1], v[2]]);
        keep(&mut self.views, id, RvtView { name: name.to_string(), kind: kind.to_string(), scale, template: e.flag("m_isTemplate"), id, level_id: e.int("m_genElemId").unwrap_or(-1), origin: v3("m_origin"), right: v3("m_horzDir"), up: v3("m_vertDir"), toward: v3("m_viewDir"), phase_id, phase_filter_id: set(-1012103).unwrap_or(-1), detail: set(-1011002).unwrap_or(0), discipline: set(-1005163).unwrap_or(0), type_id: e.int("m_dbViewTypeId").unwrap_or(-1), template_id: e.int("m_viewTemplateId").unwrap_or(-1), title: e.text("m_viewDescription").unwrap_or("").to_string(), scope_box_id: set(-1012202).unwrap_or(-1), surfaces: 0, range: [None; 4] });
    }
}

// ---------------------------------------------------------------------------------------------
// What the app gets
// ---------------------------------------------------------------------------------------------

/// A straight wall. All lengths are in feet, as the file stores them.
#[derive(Clone, Debug, Default)]
pub struct RvtWall {
    /// its own number in the file (the pieces of a curved wall share it)
    pub id: i64,
    /// words kept with the wall, each under the number of its kind of value
    pub texts: Vec<(i64, String)>,
    /// the phase of work the wall was taken down in (the phase's own number in the file), -1 when it stands
    pub gone_id: i64,
    /// the phase of work the wall was made in (the phase's own number in the file), -1 for none
    pub phase_id: i64,
    /// how far the wall moves sideways (x, y) for each unit of height: 0, 0 stands upright
    pub lean: [f64; 2],
    /// the two ends of the wall's line on plan (x, y): of its bottom when it leans
    pub from: [f64; 2],
    pub to: [f64; 2],
    /// name of the level the wall stands on ("" when that level was not read)
    pub base_level: String,
    /// name of the level the wall's top is tied to ("" when it has a height of its own)
    pub top_level: String,
    /// height of the wall's bottom above the model's zero
    pub base: f64,
    pub height: f64,
    pub type_name: String,
    pub flipped: bool,
}

/// A wall type: its name, overall width and the widths of its layers from outside to inside.
/// Curtain walls and stacked walls have no layers of their own: their width is 0.
#[derive(Clone, Debug, Default)]
pub struct RvtWallType {
    /// words kept with the type, each under the number of its kind of value
    pub texts: Vec<(i64, String)>,
    pub name: String,
    pub width: f64,
    pub layers: Vec<f64>,
    /// the material of each layer, by its number in the file
    pub materials: Vec<i64>,
}

/// A stair type's limits.
#[derive(Clone, Debug, Default)]
pub struct RvtStairType {
    pub name: String,
    pub max_riser: f64,
    pub min_tread: f64,
    pub min_run_width: f64,
}

#[derive(Clone, Debug, Default)]
pub struct RvtView {
    pub name: String,
    /// floor plan, ceiling plan, plan, section or elevation, 3D view, drafting view, legend,
    /// schedule or rendering
    pub kind: String,
    /// 100 for 1:100 (0 when the view has no scale)
    pub scale: f64,
    /// true for a view template rather than a view
    pub template: bool,
    /// the view's own number in the file
    pub id: i64,
    /// the level a plan was made from (-1 when none)
    pub level_id: i64,
    /// where the view's own zero point is in the model, and its right, up and toward-the-eye
    /// directions (feet)
    pub origin: Option<[f64; 3]>,
    pub right: Option<[f64; 3]>,
    pub up: Option<[f64; 3]>,
    pub toward: Option<[f64; 3]>,
    /// the phase of work the view shows (the phase's own number in the file), -1 for none
    pub phase_id: i64,
    /// the phase filter the view uses (its own number in the file), -1 for none
    pub phase_filter_id: i64,
    /// 1 coarse, 2 medium, 3 fine; 0 when the view has none
    pub detail: i64,
    /// 1 architectural, 2 structural, 4 mechanical, 8 electrical, 16 plumbing, 4095 coordination
    pub discipline: i64,
    /// the kind of view (its own number in the file), -1 for none
    pub type_id: i64,
    /// the view template the view follows, -1 for none
    pub template_id: i64,
    /// the title the view goes by on a sheet ("" when it uses its name)
    pub title: String,
    /// the scope box the view is tied to (its own number in the file), -1 for none
    pub scope_box_id: i64,
    /// how surfaces show: 1 wireframe, 2 hidden line, 3 and 4 shaded, 5 rendering, 6 and 8
    /// realistic, 7 consistent colours (0 when not known)
    pub surfaces: i64,
    /// a plan's view range: its cut, top, bottom and view depth, each the level it is
    /// measured from and how high above it (feet). The level is the file's own number for it,
    /// or -3 for the plan's own level, -2 for the level above it, -4 (and -1) for no limit
    /// (found by looking at the sample projects)
    pub range: [Option<(i64, f64)>; 4],
}

#[derive(Clone, Debug, Default)]
pub struct RvtSheet {
    pub number: String,
    pub name: String,
    pub id: i64,
    /// words kept with the sheet, each under the number of its kind of value
    pub words: Vec<(i64, String)>,
    /// the collection the sheet belongs to (its own number in the file), -1 for none
    pub collection_id: i64,
    pub issued: String,
    /// true when the sheet is kept out of lists of sheets
    pub unlisted: bool,
}

/// What a family file says about itself in its "PartAtom" text.
#[derive(Clone, Debug, Default)]
pub struct RvtFamily {
    pub name: String,
    pub category: String,
    /// type name, then parameter name and value pairs
    pub types: Vec<(String, Vec<(String, String)>)>,
}

#[derive(Clone, Debug, Default)]
pub struct RvtFile {
    /// project, template, family or family template
    pub kind: String,
    /// the release the file was saved by, e.g. "2027"
    pub format: String,
    pub build: String,
    /// the file's own information lines, without user names and folder paths
    pub info: Vec<(String, String)>,
    pub preview_png: Option<Vec<u8>>,
    /// stream names and sizes
    pub streams: Vec<(String, u64)>,
    pub class_count: usize,
    pub element_count: Option<usize>,
    /// name and elevation in feet, lowest first
    pub levels: Vec<(String, f64)>,
    /// the levels' own numbers in the file, in the same order as `levels`
    pub level_ids: Vec<i64>,
    /// name and the two ends of the grid line in feet (x1, y1, x2, y2)
    pub grids: Vec<(String, [f64; 4])>,
    /// for each grid, a point its line passes through when it is an arc (none: straight)
    pub grid_mids: Vec<Option<[f64; 2]>>,
    /// the grids' own numbers in the file, in the same order as `grids`
    pub grid_ids: Vec<i64>,
    /// what each level and each grid says about itself in words (type, scope box ...), in the
    /// same order as `levels` and `grids`, each under the number of its kind of value
    pub level_words: Vec<Vec<(i64, String)>>,
    pub grid_words: Vec<Vec<(i64, String)>>,
    /// scope boxes and collections of sheets: number and name
    pub scope_boxes: Vec<(i64, String)>,
    pub collections: Vec<(i64, String)>,
    pub walls: Vec<RvtWall>,
    pub wall_types: Vec<RvtWallType>,
    pub stair_types: Vec<RvtStairType>,
    pub views: Vec<RvtView>,
    pub sheets: Vec<RvtSheet>,
    pub family: Option<RvtFamily>,
    /// how many packed blocks were found and how many passed their check sum
    pub blocks: (usize, usize),
    /// plain-words notes on what could not be read
    pub notes: Vec<String>,
    /// the main option of each set of design options: things in any other option are
    /// alternatives and not part of the building
    pub main_options: Vec<i64>,
    /// how many walls were left out as parts of such alternatives
    pub side_walls: usize,
    /// the numbers of those walls: what sits in them goes with them
    pub side_wall_ids: std::collections::BTreeSet<i64>,
    /// the project's phases of work, earliest first: number and name
    pub phases: Vec<(i64, String)>,
    /// the kinds of view: number, family ("Floor Plan", "Section") and name
    pub view_types: Vec<(i64, String, String)>,
    /// the phase filters: number, name, and how new, existing, demolished and temporary
    /// things show (0 as they are, 1 drawn differently, 2 not at all)
    pub phase_filters: Vec<(i64, String, Vec<i64>)>,
    /// how the project writes each kind of measure: the measure ("area", "length"), the
    /// unit ("squareFeet") and the step it rounds to (1 for whole units, 0.01 for two decimals)
    pub rounding: Vec<(String, String, f64)>,
}

pub fn utf16_text(b: &[u8]) -> String {
    let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units)
}

pub fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|i| &hay[*i..*i + needle.len()] == needle)
}

/// The "Key: value" lines at the end of the file information stream.
pub fn basic_info(data: &[u8]) -> Vec<(String, String)> {
    let marker: Vec<u8> = "Worksharing:".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let text = match find_bytes(data, &marker) {
        Some(o) => utf16_text(&data[o..]),
        None => match find_bytes(data, b"Worksharing:") {
            Some(o) => String::from_utf8_lossy(&data[o..]).to_string(),
            None => return vec![],
        },
    };
    let private = ["username", "central model path", "last save path", "author"];
    text.lines()
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim_matches(|c: char| c.is_whitespace() || c.is_control() || c == '\u{0A0D}').to_string()))
        .filter(|(k, _)| !k.is_empty() && k.len() < 120 && !private.contains(&k.to_lowercase().as_str()))
        .collect()
}

pub fn preview(data: &[u8]) -> Option<Vec<u8>> {
    let start = find_bytes(data, &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])?;
    let end = find_bytes(&data[start..], b"IEND").map(|e| (start + e + 8).min(data.len()))?;
    Some(data[start..end].to_vec())
}

pub fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The text between the first `<tag ...>` and `</tag>` at or after `from`. Returns (text, end).
pub fn xml_between(s: &str, tag: &str, from: usize) -> Option<(String, usize)> {
    let open = s.get(from..)?.find(&format!("<{tag}"))? + from;
    let gt = s[open..].find('>')? + open;
    if s[..gt].ends_with('/') {
        return Some((String::new(), gt + 1));
    }
    let close = s[gt..].find(&format!("</{tag}>"))? + gt;
    Some((xml_unescape(s[gt + 1..close].trim()), close + tag.len() + 3))
}

pub fn part_atom(data: &[u8]) -> Option<RvtFamily> {
    let s = String::from_utf8_lossy(data).to_string();
    let mut fam = RvtFamily::default();
    fam.name = xml_between(&s, "title", 0).map(|x| x.0).unwrap_or_default();
    // the last category term is the most specific one
    let mut at = 0;
    while let Some((cat, end)) = xml_between(&s, "category", at) {
        if let Some((term, _)) = xml_between(&cat, "term", 0) {
            fam.category = term;
        }
        at = end;
    }
    let mut at = 0;
    while let Some(open) = s.get(at..).and_then(|r| r.find("<A:part")).map(|o| o + at) {
        let Some(close) = s[open..].find("</A:part>").map(|c| c + open) else { break };
        let body = &s[open..close];
        let name = xml_between(body, "title", 0).map(|x| x.0).unwrap_or_default();
        let mut params = vec![];
        let mut p = body.find("</title>").unwrap_or(0);
        // every remaining element of the part is a parameter: <Name ...>value</Name>
        while let Some(lt) = body.get(p..).and_then(|r| r.find('<')).map(|o| o + p) {
            let rest = &body[lt + 1..];
            if rest.starts_with('/') {
                p = lt + 1;
                continue;
            }
            let name_end = rest.find(|c: char| c == ' ' || c == '>' || c == '/').unwrap_or(rest.len());
            let tag = &rest[..name_end];
            match xml_between(body, tag, lt) {
                Some((value, end)) if !tag.is_empty() && params.len() < 500 => {
                    // a value's unit, when the file names one, goes after the value ("762.00 mm")
                    let open_tag = &rest[..rest.find('>').unwrap_or(rest.len())];
                    let units = open_tag.split("units=\"").nth(1).and_then(|u| u.split('"').next()).unwrap_or("");
                    params.push((tag.replace('_', " "), if units.is_empty() { value } else { format!("{value} {units}") }));
                    p = end.max(lt + 1);
                }
                _ => p = lt + 1,
            }
        }
        if fam.types.len() < 500 {
            fam.types.push((name, params));
        }
        at = close + 9;
    }
    Some(fam)
}

/// Goes through every element record of a file (the model's own and those of the families
/// loaded into it) and hands each to `each` with the class layout. For a second look at a
/// file once it is known which records matter. Never changes the file.
pub fn scan_records(path: &Path, each: &mut dyn FnMut(&Layout, &Record)) -> Result<(), String> {
    let streams = read_streams(path)?;
    let blocks = streams.iter().find(|s| s.name == "Formats/Latest").map(|s| stream_blocks(&s.data, 64 << 20)).unwrap_or_default();
    let Some(first) = blocks.first().filter(|b| b.verified) else { return Err("The class list could not be unpacked.".into()) };
    let (classes, _) = read_classes(&first.data);
    let layout = Layout::new(&classes);
    let header = layout.number("ElementHeader");
    if classes.is_empty() || header == 0 {
        return Err("The class list could not be read.".into());
    }
    let mut budget: usize = 1 << 30;
    for s in streams.iter().filter(|s| s.name.starts_with("Partitions/")) {
        let blocks = stream_blocks(&s.data, budget);
        budget = budget.saturating_sub(blocks.iter().map(|b| b.data.len()).sum());
        for_each_record(&blocks, header, layout.limit, |rec| {
            if !rec.header {
                each(&layout, rec);
            }
        });
        if budget == 0 {
            break;
        }
    }
    Ok(())
}

/// Opens a project, template or family file of the original program and reads what this
/// module understands of it. Never changes the file.
pub fn read(path: &Path) -> Result<RvtFile, String> {
    read_with(path, &mut |_, _| {})
}

/// The same as `read`, and every element record of the model itself (not of the families
/// loaded into it) is also handed to `extra` with the class layout, so add-on readers for
/// more kinds of elements can gather what they understand in the same pass.
pub fn read_with(path: &Path, extra: &mut dyn FnMut(&Layout, &Record)) -> Result<RvtFile, String> {
    let streams = read_streams(path)?;
    let mut f = RvtFile::default();
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    f.kind = match ext.as_str() {
        "rte" => "template",
        "rfa" => "family",
        "rft" => "family template",
        _ => "project",
    }
    .to_string();
    f.streams = streams.iter().map(|s| (s.name.clone(), s.data.len() as u64)).collect();
    let stream = |name: &str| streams.iter().find(|s| s.name == name);
    if !streams.iter().any(|s| s.name == "BasicFileInfo") || !streams.iter().any(|s| s.name.starts_with("Partitions/")) {
        return Err("This compound file does not look like a project, template or family file.".into());
    }
    if let Some(s) = stream("BasicFileInfo") {
        f.info = basic_info(&s.data);
        let get = |k: &str| f.info.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
        f.format = get("Format");
        f.build = get("Build");
        if f.info.is_empty() {
            f.notes.push("The file's information lines are in a layout this reader does not know (an older release).".into());
        }
    }
    f.preview_png = stream("RevitPreview4.0").and_then(|s| preview(&s.data));
    if let Some(s) = stream("PartAtom") {
        f.family = part_atom(&s.data);
    }

    // the class list
    let mut classes: Vec<Class> = vec![];
    match stream("Formats/Latest").map(|s| stream_blocks(&s.data, 64 << 20)) {
        Some(blocks) if blocks.first().is_some_and(|b| b.verified) => {
            let (c, whole) = read_classes(&blocks[0].data);
            if !whole {
                f.notes.push("The class list could only be read in part.".into());
            }
            classes = c;
        }
        _ => f.notes.push("The class list could not be unpacked.".into()),
    }
    f.class_count = classes.len();

    // the element table: a count, then one 40-byte row per element. The element's number
    // stands 20 bytes into its row (the number the row starts with is the same for most
    // elements, but not for those that came into the model as copies).
    let mut ids: std::collections::HashSet<i64> = std::collections::HashSet::new();
    if let Some(b) = stream("Global/ElemTable").map(|s| stream_blocks(&s.data, 256 << 20)).and_then(|mut v| if v.is_empty() { None } else { Some(v.remove(0)) }) {
        if b.verified {
            if let Some(n) = u32le(&b.data, 2) {
                if 6 + n as usize * 40 <= b.data.len() {
                    f.element_count = Some(n as usize);
                    ids = (0..n as usize).filter_map(|k| u64le(&b.data, 6 + k * 40 + 20)).map(|v| v as i64).collect();
                }
            }
        }
    }
    if f.element_count.is_none() {
        f.notes.push("The element table is in a layout this reader does not know, so elements were not counted.".into());
    }

    // element data. A partition holds the model's own elements first, then one run of
    // elements for each family loaded into it; only the first run is the model itself.
    let layout = Layout::new(&classes);
    let wanted = Wanted::new(&layout);
    let mut found = Found { in_family: f.kind.starts_with("family"), ..Default::default() };
    let mut walk = Walk::default();
    let mut budget: usize = 1 << 30;
    for s in streams.iter().filter(|s| s.name.starts_with("Partitions/")) {
        let blocks = stream_blocks(&s.data, budget);
        f.blocks.0 += blocks.len();
        f.blocks.1 += blocks.iter().filter(|b| b.verified).count();
        budget = budget.saturating_sub(blocks.iter().map(|b| b.data.len()).sum());
        if !classes.is_empty() && wanted.header != 0 {
            let (mut run, mut in_headers) = (0usize, true);
            let w = for_each_record(&blocks, wanted.header, layout.limit, |rec| {
                if rec.header {
                    if !in_headers {
                        run += 1;
                    }
                    in_headers = true;
                    return;
                }
                in_headers = false;
                if run == 0 && (ids.is_empty() || ids.contains(&rec.id)) {
                    found.take(rec, &layout, &wanted);
                    extra(&layout, rec);
                } else if run > 0 {
                    // the parts of the families loaded into the file (title blocks and the
                    // like): only the add-on readers look at these
                    extra(&layout, rec);
                }
            });
            walk.elements += w.elements;
            walk.headers += w.headers;
            walk.unknown_blocks += w.unknown_blocks;
        }
        if budget == 0 {
            f.notes.push("The file is very large; only the first part of its element data was read.".into());
            break;
        }
    }
    if f.blocks.1 < f.blocks.0 {
        f.notes.push(format!("{} of {} packed blocks did not pass their check sum and were left out.", f.blocks.0 - f.blocks.1, f.blocks.0));
    }
    if walk.unknown_blocks > 0 {
        f.notes.push(format!("{} stretches of element data are laid out in a way this reader does not know and were skipped.", walk.unknown_blocks));
    }
    let level_name = |id: i64| found.levels.iter().find(|l| l.0 == id).map(|l| l.1.clone()).unwrap_or_default();
    let type_name = |id: i64| found.wall_types.iter().find(|t| t.0 == id).map(|t| t.1.name.clone()).unwrap_or_default();
    f.main_options = found.main_options.iter().map(|m| m.1).collect();
    f.rounding = std::mem::take(&mut found.rounding);
    f.phases = found.phase_order.iter().filter_map(|id| found.phase_names.iter().find(|p| p.0 == *id).map(|p| (*id, p.1.clone()))).collect();
    let side = |id: &i64| found.wall_options.get(id).map(|o| !f.main_options.contains(o)).unwrap_or(false);
    f.side_wall_ids = found.wall_options.iter().filter(|(_, o)| !f.main_options.contains(o)).map(|(id, _)| *id).collect();
    f.side_walls = found.walls.iter().filter(|x| side(&x.0)).map(|x| x.0).collect::<std::collections::BTreeSet<i64>>().len();
    found.curved_ids.retain(|id| !side(id));
    f.walls = found
        .walls
        .iter()
        .filter(|x| !side(&x.0))
        .map(|(id, w, base, top, kind)| RvtWall { id: *id, base_level: level_name(*base), top_level: level_name(*top), type_name: type_name(*kind), ..w.clone() })
        .collect();
    for (id, _) in &found.by_level {
        let Some(level) = f.walls.iter().position(|w| w.id == *id) else { continue };
        let name = &f.walls[level].base_level;
        if let Some(l) = found.levels.iter().find(|l| l.1 == *name) {
            f.walls[level].base += l.2;
        }
    }
    found.levels.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
    f.levels = found.levels.iter().map(|l| (l.1.clone(), l.2)).collect();
    f.level_ids = found.levels.iter().map(|l| l.0).collect();
    f.grids = found.grids.iter().map(|g| (g.1.clone(), g.2)).collect();
    f.grid_ids = found.grids.iter().map(|g| g.0).collect();
    f.grid_mids = found.grids.iter().map(|g| found.grid_mids.iter().find(|m| m.0 == g.0).map(|m| m.1)).collect();
    let about = |id: i64, what: &str| -> Vec<(i64, String)> {
        let Some((_, [kind, scope, above, structural, story])) = found.datums.iter().find(|x| x.0 == id) else { return vec![] };
        let mut words = vec![];
        let kind = found.datum_types.iter().find(|t| t.0 == *kind).map(|t| &t.1);
        if let Some((name, _)) = kind {
            words.push((-1002052, format!("{what}: {name}")));
        }
        words.push((-1012201, found.scope_boxes.iter().find(|b| b.0 == *scope).map(|b| b.1.clone()).unwrap_or_else(|| "None".to_string())));
        if what == "Level" {
            // (heights are measured from one of two points; the level above is the next
            // building story unless the level names another one)
            if let Some((_, base)) = kind {
                words.push((-1007109, if *base == 1 { "Survey Point" } else { "Project Base Point" }.to_string()));
            }
            words.push((-1007110, found.levels.iter().find(|l| l.0 == *above).map(|l| l.1.clone()).unwrap_or_else(|| "Default".to_string())));
            let yes = |n: &i64| if *n != 0 { "Yes" } else { "No" }.to_string();
            words.push((-1007112, yes(structural)));
            words.push((-1007111, yes(story)));
        }
        words
    };
    f.level_words = found.levels.iter().map(|l| about(l.0, "Level")).collect();
    f.grid_words = found.grids.iter().map(|g| about(g.0, "Grid")).collect();
    f.scope_boxes = found.scope_boxes.clone();
    f.collections = found.collections.clone();
    f.wall_types = found.wall_types.into_iter().map(|t| t.1).collect();
    f.stair_types = found.stair_types.into_iter().map(|t| t.1).collect();
    // (the families of views, as the original's lists of views name them)
    f.view_types = found
        .view_types
        .into_iter()
        .map(|(id, (family, name))| {
            let family = match family {
                0 => "Area Plan",
                102 => "3D View",
                103 => "Walkthrough",
                104 => "Rendering",
                105 => "Schedule",
                107 => "Sheet",
                108 => "Drafting View",
                109 => "Floor Plan",
                111 => "Ceiling Plan",
                112 => "Section",
                113 => "Detail View",
                114 => "Elevation",
                117 => "Legend",
                120 => "Structural Plan",
                _ => "",
            };
            (id, family.to_string(), name)
        })
        .collect();
    f.phase_filters = found.phase_filters.into_iter().map(|(id, (name, shows))| (id, name, shows)).collect();
    f.views = found.views.into_iter().map(|v| v.1).collect();
    for v in f.views.iter_mut().filter(|v| v.type_id <= 0) {
        let arrow = found.elev_arrows.iter().find(|a| a.1 == v.id).map(|a| a.0);
        if let Some(mark) = arrow.and_then(|a| found.elev_marks.iter().find(|m| m.1 .1.contains(&a))) {
            v.type_id = mark.1 .0;
        }
    }
    f.sheets = found.sheets.into_iter().map(|s| s.1).collect();
    if !found.curved_ids.is_empty() {
        f.notes.push(format!("{} curved walls came in as runs of short straight pieces.", found.curved_ids.len()));
    }
    if found.curved_grids > 0 {
        f.notes.push(format!("{} grids were left out: their line could not be read.", found.curved_grids));
    }
    if !found.odd_walls.is_empty() {
        #[cfg(test)]
        println!("   walls left out: {:?}", found.odd_walls);
        f.notes.push(format!("{} walls were left out because their outline could not be read.", found.odd_walls.len()));
    }
    if found.unread > 0 {
        f.notes.push(format!("{} levels, grids, walls, types or views were left out because their records did not read cleanly.", found.unread));
    }
    f.notes.push("Read: levels, straight grids, walls (line or arc, bottom, height, type, levels; curved ones as short straight pieces), wall types, stair types, views and sheets. Doors, windows, floors, roofs, ceilings, rooms, areas, groups, placed families and their typed-in values come from a second reading, counted above.".into());
    Ok(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    pub fn page_extras_are_left_out() {
        let data: Vec<u8> = (0..(PAGE_DATA * 2 + PAGE_EXTRA * 2 + 10)).map(|i| if i % (PAGE_DATA + PAGE_EXTRA) < PAGE_DATA { 1 } else { 9 }).collect();
        let clean = without_page_extras(&data);
        assert_eq!(clean.len(), PAGE_DATA * 2 + 10);
        assert!(clean.iter().all(|b| *b == 1));
    }

    #[test]
    pub fn odd_input_is_refused_not_crashed_on() {
        assert!(read_container(&[]).is_err());
        assert!(read_container(&[0u8; 5000]).is_err());
        let mut fake = vec![0u8; 8192];
        fake[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
        fake[0x1E] = 9;
        fake[0x20] = 6;
        let _ = read_container(&fake);
        assert!(gzip_blocks(&[0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 11, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 1000).iter().all(|b| !b.verified));
        assert!(read_classes(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]).0.is_empty());
        // records: nonsense is skipped, a well-formed empty record is counted
        let junk = Block { offset: 0, data: vec![7u8; 300], verified: true };
        let w = for_each_record(&[junk], 20, 100, |_| {});
        assert_eq!((w.elements, w.headers), (0, 0));
        let mut one = vec![];
        one.extend_from_slice(&5u64.to_le_bytes());
        one.extend_from_slice(&[0u8; 4]);
        one.extend_from_slice(&2u32.to_le_bytes());
        one.extend_from_slice(&30u16.to_le_bytes());
        one.extend_from_slice(&2u32.to_le_bytes());
        let mut seen = vec![];
        let w = for_each_record(&[Block { offset: 0, data: one, verified: true }], 20, 100, |r| seen.push((r.id, r.class)));
        assert_eq!((w.elements, w.unknown_blocks), (1, 0));
        assert_eq!(seen, vec![(5, 30)]);
    }

    /// A file cut short or damaged anywhere must give an error or a partial answer, never a crash.
    #[test]
    pub fn damaged_copies_do_not_crash() {
        let path = Path::new(r"C:\ProgramData\Autodesk\RVT 2027\Templates\English\DefaultMetric.rte");
        let Ok(bytes) = std::fs::read(path) else { return };
        let dir = std::env::temp_dir();
        for (k, cut) in [bytes.len() / 3, bytes.len() / 2, bytes.len() - 5000].into_iter().enumerate() {
            let mut copy = bytes[..cut].to_vec();
            // and some overwritten bytes in the middle of what is left
            let mid = copy.len() / 2;
            for b in &mut copy[mid..mid + 4000] {
                *b = b.wrapping_mul(31).wrapping_add(7);
            }
            let p = dir.join(format!("bimcraft_rvt_test_{k}.rte"));
            if std::fs::write(&p, &copy).is_ok() {
                let _ = read(&p);
                let _ = std::fs::remove_file(&p);
            }
        }
    }

    /// Reads the original's own metric and imperial default templates when they are installed.
    #[test]
    pub fn default_templates_give_their_defaults() {
        let metric = Path::new(r"C:\ProgramData\Autodesk\RVT 2027\Templates\English\DefaultMetric.rte");
        let imperial = Path::new(r"C:\ProgramData\Autodesk\RVT 2027\Templates\English-Imperial\default.rte");
        if !metric.exists() || !imperial.exists() {
            return;
        }
        let mm = |ft: f64| ft * 304.8;
        let m = read(metric).unwrap();
        assert_eq!((m.kind.as_str(), m.format.as_str()), ("template", "2027"));
        assert_eq!(m.blocks.0, m.blocks.1);
        assert!(m.class_count > 4000 && m.preview_png.is_some());
        assert_eq!(m.levels.len(), 2);
        assert_eq!(m.levels[0].0, "Level 1");
        assert!((mm(m.levels[1].1) - 4000.0).abs() < 0.01 && m.levels[1].0 == "Level 2");
        let generic = m.wall_types.iter().find(|t| t.name == "Generic - 200mm").unwrap();
        assert!((mm(generic.width) - 200.0).abs() < 0.01 && generic.layers.len() == 1);
        let brick = m.wall_types.iter().find(|t| t.name == "Exterior - Brick on Mtl. Stud").unwrap();
        assert!((mm(brick.width) - 350.0).abs() < 0.01);
        let stair = m.stair_types.iter().find(|s| s.name == "190mm max riser 250mm going").unwrap();
        assert!((mm(stair.max_riser) - 190.0).abs() < 0.01 && (mm(stair.min_tread) - 250.0).abs() < 0.01 && (mm(stair.min_run_width) - 1000.0).abs() < 0.01);
        let plan = m.views.iter().find(|v| v.name == "Level 1" && v.kind == "floor plan").unwrap();
        assert!(plan.scale == 100.0 && !plan.template);
        assert!(m.walls.is_empty() && m.grids.is_empty() && m.sheets.is_empty());

        let i = read(imperial).unwrap();
        assert!((i.levels[1].1 - 10.0).abs() < 1e-9 && i.levels[1].0 == "Level 2");
        let stair = i.stair_types.iter().find(|s| s.name.starts_with("7\" max riser")).unwrap();
        assert!((stair.max_riser * 12.0 - 7.0).abs() < 1e-6 && (stair.min_tread * 12.0 - 11.0).abs() < 1e-6 && (stair.min_run_width - 3.0).abs() < 1e-9);
        let plan = i.views.iter().find(|v| v.name == "Level 1" && v.kind == "floor plan").unwrap();
        assert_eq!(plan.scale, 96.0);
        assert!(i.wall_types.iter().any(|t| t.name == "Generic - 8\"" && (t.width * 12.0 - 8.0).abs() < 1e-6));
    }

    /// Reads the sample project that ships with the original when it is installed.
    #[test]
    pub fn sample_project_gives_levels_grids_and_walls() {
        let path = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\Snowdon Towers Sample Architectural.rvt");
        if !path.exists() {
            return;
        }
        let f = read(path).unwrap();
        assert_eq!(f.kind, "project");
        // the project's units: areas are written in whole square feet (as its schedules show)
        println!("rounding: {:?}", f.rounding.iter().filter(|r| ["area", "length", "volume", "angle"].contains(&r.0.as_str()) || r.0.to_lowercase().contains("watt") || r.0.to_lowercase().contains("power")).collect::<Vec<_>>());
        println!("phase filters: {:?}", f.phase_filters);
        println!("kinds of view: {:?}", f.view_types);
        let area = f.rounding.iter().find(|r| r.0 == "area").expect("the rounding of areas");
        assert_eq!((area.1.as_str(), area.2), ("squareFeet", 1.0));
        assert_eq!(f.blocks.0, f.blocks.1);
        // level names are unique and heights rise with the list
        let mut names: Vec<&str> = f.levels.iter().map(|l| l.0.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), f.levels.len());
        let height = |n: &str| f.levels.iter().find(|l| l.0 == n).map(|l| l.1).unwrap();
        assert!((height("L2") - 8.0 - 1.0 / 12.0).abs() < 1e-6);
        // numbered grids run left to right in order, lettered ones bottom to top
        let grid = |n: &str| f.grids.iter().find(|g| g.0 == n).map(|g| g.1).unwrap();
        for pair in ["1", "2", "3", "4", "5", "6", "7", "8"].windows(2) {
            assert!(grid(pair[0])[0] < grid(pair[1])[0]);
        }
        for pair in ["A", "B", "C", "D", "E"].windows(2) {
            assert!(grid(pair[0])[1] < grid(pair[1])[1]);
        }
        // walls: every one has a type and a base level, and those tied to a top level end
        // within a storey of it
        assert!(f.walls.len() > 1000);
        // 32 of the sample's 33 curved walls come in as runs of short straight pieces (one has
        // no upright round sides to give its height)
        assert!(f.notes.iter().any(|n| n.starts_with("32 curved walls came in")), "{:?}", f.notes);
        assert!(f.walls.iter().all(|w| !w.type_name.is_empty() && w.height > 0.0));
        let tied: Vec<_> = f.walls.iter().filter(|w| !w.top_level.is_empty() && !w.base_level.is_empty()).collect();
        assert!(tied.len() > 500);
        let near = tied.iter().filter(|w| (w.base + w.height - height(&w.top_level)).abs() < 3.0).count();
        assert!(near * 10 > tied.len() * 9, "{near} of {}", tied.len());
        assert!(f.sheets.iter().any(|s| s.number == "A101"));
    }

    /// A family file gives its name, category and types.
    #[test]
    pub fn sample_family_gives_its_types() {
        let path = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\rac_basic_sample_family.rfa");
        if !path.exists() {
            return;
        }
        let f = read(path).unwrap();
        assert_eq!(f.kind, "family");
        let fam = f.family.unwrap();
        assert_eq!(fam.category, "Furniture");
        assert_eq!(fam.types.len(), 3);
        assert!(f.levels.iter().any(|l| l.0 == "Ref. Level"));
    }
}
