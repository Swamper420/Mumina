//! MP4, MOV, HEIC and AVIF: nested boxes that refer to each other by file offset. Nothing may
//! move, so hidden data is overwritten with zeros in place, and its boxes become `free`.

use std::io::{self, Read, Seek, SeekFrom, Write};

/// One change to a file that keeps its length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Patch {
    /// The four letters at this offset become `free`: readers skip the box.
    Free(u64),
    /// This many bytes become zero.
    Zero(u64, u64),
}

/// Boxes nest a few levels deep; more is an attack.
const MAX_DEPTH: u32 = 8;
/// Index tables of a meta track or a picture. A real one is a few kilobytes.
const MAX_TABLE: u64 = 32 * 1024 * 1024;
const XMP_UUID: [u8; 16] = [
    0xbe, 0x7a, 0xcf, 0xcb, 0x97, 0xa9, 0x42, 0xe8, 0x9c, 0x71, 0x99, 0x94, 0x91, 0xe3, 0xaf, 0xac,
];

#[derive(Clone, Copy)]
pub(crate) struct BoxAt {
    pub kind: [u8; 4],
    pub kind_at: u64,
    pub body: u64,
    pub end: u64,
}

/// What to overwrite so that nothing hidden is left: Exif, XMP and the video of a picture. For a
/// film, its user data where that names a place, and telemetry tracks (action cameras log GPS
/// there). Titles and chapters of other films stay.
pub fn hidden_ranges<R: Read + Seek>(file: &mut R) -> io::Result<Vec<Patch>> {
    let end = file.seek(SeekFrom::End(0))?;
    let mut patches = Vec::new();
    let boxes = children(file, 0, end)?;
    let is_picture = match boxes.iter().find(|b| &b.kind == b"ftyp") {
        Some(ftyp) => {
            let brands = read(file, ftyp.body, ftyp.end)?;
            brands
                .as_chunks::<4>()
                .0
                .iter()
                .any(|b| matches!(b, b"mif1" | b"msf1" | b"heic" | b"heix" | b"avif" | b"avis"))
        }
        // Old QuickTime files start without one.
        None if boxes.iter().any(|b| &b.kind == b"moov") => false,
        None => return Ok(patches),
    };
    for b in &boxes {
        match &b.kind {
            b"moov" => film(file, b, &mut patches, 0)?,
            b"meta" if is_picture => picture_items(file, b, &mut patches)?,
            b"meta" => wipe_places(file, b, &mut patches)?,
            // The video of a "motion photo", and Samsung's own data.
            b"mpvd" | b"sefd" if is_picture => wipe(b, &mut patches),
            b"uuid" if b.end - b.body >= 16 && read(file, b.body, b.body + 16)? == XMP_UUID => {
                wipe(b, &mut patches);
            }
            _ => {}
        }
    }
    Ok(patches)
}

/// Overwrites the ranges found by [`hidden_ranges`].
pub fn apply_patches<W: Write + Seek>(file: &mut W, patches: &[Patch]) -> io::Result<()> {
    let zeros = [0u8; 8192];
    for patch in patches {
        match *patch {
            Patch::Free(at) => {
                file.seek(SeekFrom::Start(at))?;
                file.write_all(b"free")?;
            }
            Patch::Zero(at, mut len) => {
                file.seek(SeekFrom::Start(at))?;
                while len > 0 {
                    let n = len.min(zeros.len() as u64);
                    file.write_all(&zeros[..n as usize])?;
                    len -= n;
                }
            }
        }
    }
    file.flush()
}

fn wipe(b: &BoxAt, patches: &mut Vec<Patch>) {
    patches.push(Patch::Free(b.kind_at));
    if b.end > b.body {
        patches.push(Patch::Zero(b.body, b.end - b.body));
    }
}

/// Phones write the location as `©xyz`, `loci` or a key with "location" in its name,
/// and camera/device/software/creation-date metadata in `©mak`, `©mod`, `com.apple.quicktime.`,
/// `com.android.`, or nested XMP `uuid` boxes.
fn wipe_places<R: Read + Seek>(
    file: &mut R,
    b: &BoxAt,
    patches: &mut Vec<Patch>,
) -> io::Result<()> {
    let raw = read(file, b.body, b.end)?;
    if raw.windows(XMP_UUID.len()).any(|w| w == XMP_UUID) {
        wipe(b, patches);
        return Ok(());
    }
    let data = raw.to_ascii_lowercase();
    let has = |what: &[u8]| data.windows(what.len()).any(|w| w == what);
    if has(b"\xa9xyz")
        || has(b"\xa9mak")
        || has(b"\xa9mod")
        || has(b"loci")
        || has(b"location")
        || has(b"gps")
        || has(b"com.apple.quicktime.")
        || has(b"com.android.")
    {
        wipe(b, patches);
    }
    Ok(())
}

fn film<R: Read + Seek>(
    file: &mut R,
    parent: &BoxAt,
    patches: &mut Vec<Patch>,
    depth: u32,
) -> io::Result<()> {
    if depth > MAX_DEPTH {
        return Err(broken());
    }
    for b in children(file, parent.body, parent.end)? {
        match &b.kind {
            b"udta" | b"meta" => wipe_places(file, &b, patches)?,
            b"trak" if is_telemetry(file, &b)? => {
                for (at, len) in samples(file, &b)? {
                    patches.push(Patch::Zero(at, len));
                }
                wipe(&b, patches);
            }
            b"trak" => film(file, &b, patches, depth + 1)?,
            _ => {}
        }
    }
    Ok(())
}

pub(crate) fn child<R: Read + Seek>(
    file: &mut R,
    parent: &BoxAt,
    kind: &[u8; 4],
) -> io::Result<Option<BoxAt>> {
    Ok(children(file, parent.body, parent.end)?
        .into_iter()
        .find(|b| &b.kind == kind))
}

fn is_telemetry<R: Read + Seek>(file: &mut R, track: &BoxAt) -> io::Result<bool> {
    let Some(media) = child(file, track, b"mdia")? else {
        return Ok(false);
    };
    let Some(handler) = child(file, &media, b"hdlr")? else {
        return Ok(false);
    };
    Ok(handler.end - handler.body >= 12
        && read(file, handler.body + 8, handler.body + 12)? == b"meta")
}

/// Where a track's data lies in the file.
fn samples<R: Read + Seek>(file: &mut R, track: &BoxAt) -> io::Result<Vec<(u64, u64)>> {
    let mut table = *track;
    for kind in [b"mdia", b"minf", b"stbl"] {
        match child(file, &table, kind)? {
            Some(b) => table = b,
            None => return Ok(Vec::new()),
        }
    }
    let mut sizes = Vec::new();
    let mut fixed = 0;
    let mut chunks = Vec::new();
    let mut runs = Vec::new(); // (first chunk, samples per chunk)
    for b in children(file, table.body, table.end)? {
        if !matches!(&b.kind, b"stsz" | b"stco" | b"co64" | b"stsc") {
            continue;
        }
        let data = read(file, b.body, b.end)?;
        match &b.kind {
            b"stsz" => {
                fixed = be32(&data, 4)?;
                sizes = data
                    .get(12..)
                    .unwrap_or_default()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| word(b))
                    .collect();
            }
            b"stco" => {
                chunks = entries::<4>(&data).map(|c| u64::from(word(c))).collect();
            }
            b"co64" => {
                chunks = entries::<8>(&data)
                    .map(|c| u64::from(word(c)) << 32 | u64::from(word(&c[4..])))
                    .collect();
            }
            _ => {
                runs = entries::<12>(&data)
                    .map(|c| (word(c), word(&c[4..])))
                    .collect()
            }
        }
    }
    let mut out = Vec::with_capacity(chunks.len());
    let mut sizes = sizes.into_iter();
    let mut run = 0;
    for (i, &at) in chunks.iter().enumerate() {
        while runs
            .get(run + 1)
            .is_some_and(|r| i as u64 + 1 >= u64::from(r.0))
        {
            run += 1;
        }
        let count = runs.get(run).map_or(0, |r| r.1);
        let len: u64 = if fixed > 0 {
            u64::from(fixed) * u64::from(count)
        } else {
            sizes.by_ref().take(count as usize).map(u64::from).sum()
        };
        out.push((at, len));
    }
    let file_end = file.seek(SeekFrom::End(0))?;
    if out
        .iter()
        .any(|&(at, len)| at.saturating_add(len) > file_end)
    {
        return Err(broken());
    }
    Ok(out)
}

/// HEIC and AVIF keep Exif and XMP as items beside the picture. Only their bytes are cleared:
/// the picture's own index stays as it is.
fn picture_items<R: Read + Seek>(
    file: &mut R,
    meta: &BoxAt,
    patches: &mut Vec<Patch>,
) -> io::Result<()> {
    let inner = BoxAt {
        body: meta.body + 4, // version and flags
        ..*meta
    };
    let mut hidden = Vec::new();
    if let Some(info) = child(file, &inner, b"iinf")? {
        let wide = read(file, info.body, info.body + 1)?[0] > 0;
        for entry in children(file, info.body + if wide { 8 } else { 6 }, info.end)? {
            let data = read(file, entry.body, entry.end)?;
            let (id, kind_at) = match data.first() {
                Some(2) => (u32::from(be16(&data, 4)?), 8),
                Some(3) => (be32(&data, 4)?, 10),
                _ => continue,
            };
            let kind = data.get(kind_at..kind_at + 4);
            // The only MIME items cameras write are XMP.
            if kind == Some(b"Exif") || kind == Some(b"mime") {
                hidden.push(id);
            }
        }
    }
    if hidden.is_empty() {
        return Ok(());
    }
    let file_end = file.seek(SeekFrom::End(0))?;
    for (id, extents) in item_extents(file, &inner)? {
        if hidden.contains(&id) {
            for (from, raw_len) in extents {
                // In ISO BMFF `iloc`, length 0 means the extent runs to the end of the file.
                let len = if raw_len == 0 {
                    file_end.saturating_sub(from)
                } else {
                    raw_len
                };
                if len > 0 {
                    patches.push(Patch::Zero(from, len));
                }
            }
        }
    }
    for patch in patches.iter() {
        if let Patch::Zero(from, len) = patch
            && from.saturating_add(*len) > file_end
        {
            return Err(broken());
        }
    }
    Ok(())
}

/// An item of a picture, then offset and length of each of its parts.
pub(crate) type Extents = (u32, Vec<(u64, u64)>);

/// Where the items of a picture lie in the file.
pub(crate) fn item_extents<R: Read + Seek>(
    file: &mut R,
    inner: &BoxAt,
) -> io::Result<Vec<Extents>> {
    let Some(locations) = child(file, inner, b"iloc")? else {
        return Ok(Vec::new());
    };
    let data = read(file, locations.body, locations.end)?;
    let inline = child(file, inner, b"idat")?.map(|b| b.body);
    let mut at = Cursor { data: &data, at: 0 };
    let version = at.num(1)?;
    at.num(3)?;
    let sizes = at.num(2)?;
    let width = |shift: u32| (sizes >> shift & 0xf) as usize;
    let (offset_len, length_len, base_len) = (width(12), width(8), width(4));
    let index_len = if version > 0 { width(0) } else { 0 };
    let id_len = if version < 2 { 2 } else { 4 };
    let count = at.num(id_len)?;
    let mut items = Vec::new();
    for _ in 0..count {
        let id = at.num(id_len)? as u32;
        let method = if version > 0 { at.num(2)? & 0xf } else { 0 };
        at.num(2)?; // which file: always this one
        let base = at.num(base_len)?;
        let extents = at.num(2)?;
        let mut parts = Vec::new();
        for _ in 0..extents {
            at.num(index_len)?;
            let offset = at.num(offset_len)?;
            let len = at.num(length_len)?;
            let start = match method {
                0 => 0,
                1 => inline.ok_or_else(broken)?,
                _ => continue,
            };
            let from = start
                .checked_add(base)
                .and_then(|n| n.checked_add(offset))
                .ok_or_else(broken)?;
            parts.push((from, len));
        }
        items.push((id, parts));
    }
    Ok(items)
}

pub(crate) struct Cursor<'a> {
    pub data: &'a [u8],
    pub at: usize,
}

impl Cursor<'_> {
    pub fn num(&mut self, len: usize) -> io::Result<u64> {
        let bytes = self
            .data
            .get(self.at..self.at + len)
            .filter(|b| b.len() <= 8)
            .ok_or_else(broken)?;
        self.at += len;
        Ok(bytes.iter().fold(0, |n, &b| n << 8 | u64::from(b)))
    }
}

pub(crate) fn children<R: Read + Seek>(
    file: &mut R,
    mut at: u64,
    end: u64,
) -> io::Result<Vec<BoxAt>> {
    let mut out = Vec::new();
    while at.saturating_add(8) <= end {
        let head = read(file, at, at + 8)?;
        let mut body = at + 8;
        let len = match be32(&head, 0)? {
            0 => end - at, // the rest of the file
            1 => {
                body += 8;
                let long = read(file, at + 8, at + 16)?;
                u64::from(be32(&long, 0)?) << 32 | u64::from(be32(&long, 4)?)
            }
            n => u64::from(n),
        };
        let next = at.checked_add(len).ok_or_else(broken)?;
        if next < body || next > end {
            // User data may end with a zero word, and files with junk.
            if out.is_empty() && end - at > 8 {
                return Err(broken());
            }
            break;
        }
        out.push(BoxAt {
            kind: [head[4], head[5], head[6], head[7]],
            kind_at: at + 4,
            body,
            end: next,
        });
        at = next;
    }
    Ok(out)
}

pub(crate) fn read<R: Read + Seek>(file: &mut R, from: u64, to: u64) -> io::Result<Vec<u8>> {
    let len = to
        .checked_sub(from)
        .filter(|n| *n <= MAX_TABLE)
        .ok_or_else(broken)?;
    file.seek(SeekFrom::Start(from))?;
    let mut out = vec![0; len as usize];
    file.read_exact(&mut out)?;
    Ok(out)
}

fn entries<const N: usize>(data: &[u8]) -> std::slice::Iter<'_, [u8; N]> {
    data.get(8..).unwrap_or_default().as_chunks().0.iter()
}

fn word(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn be32(data: &[u8], at: usize) -> io::Result<u32> {
    data.get(at..at + 4).map(word).ok_or_else(broken)
}

fn be16(data: &[u8], at: usize) -> io::Result<u16> {
    let b = data.get(at..at + 2).ok_or_else(broken)?;
    Ok(u16::from_be_bytes([b[0], b[1]]))
}

pub(crate) fn broken() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "damaged file")
}
