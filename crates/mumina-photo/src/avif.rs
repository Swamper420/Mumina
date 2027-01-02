//! Opens AVIF pictures: a tree of boxes (the same as HEIC) around pictures compressed with AV1.
//!
//! Large pictures may be split into tiles, and transparency is a second, gray picture. Which way
//! is up is noted beside them. The boxes are read here, and [`av1`] decodes each tile.

mod av1;

use std::io;
use std::sync::Arc;

use image::error::{DecodingError, ImageFormatHint};
use image::error::{UnsupportedError, UnsupportedErrorKind};
use image::metadata::Orientation;
use image::{DynamicImage, ImageError, ImageFormat, ImageResult, Limits, RgbaImage};

use crate::metadata::bmff::{BoxAt, Cursor, Extents, child, children, item_extents, read};

const MAX_GRID_TILES: u64 = 1024;
const DEFAULT_MAX_PIXELS: u32 = 64_000_000;

/// What a file says about one of its pictures, in the order it applies.
#[derive(Clone)]
enum Property {
    Size(u32, u32),
    Turn(Orientation),
    Icc(Arc<[u8]>),
    Alpha,
    Other,
}

struct Reference {
    kind: [u8; 4],
    from: u32,
    to: Vec<u32>,
}

/// The boxes of a file that describe its pictures.
struct Index {
    primary: u32,
    kinds: Vec<(u32, [u8; 4])>,
    extents: Vec<Extents>,
    references: Vec<Reference>,
    properties: Vec<(u32, Property)>,
}

/// Tiles of one size, row by row. The last ones may reach over the edge.
struct Grid {
    columns: u32,
    width: u32,
    height: u32,
    tiles: Vec<u32>,
}

fn brands(start: &[u8]) -> &[u8] {
    if start.get(4..8) != Some(b"ftyp") {
        return &[];
    }
    let len = u32::from_be_bytes([start[0], start[1], start[2], start[3]]) as usize;
    start.get(8..len.min(start.len())).unwrap_or_default()
}

/// Whether a file starts like an AVIF picture or animation.
#[must_use]
pub fn is_avif(start: &[u8]) -> bool {
    let (brands, _) = brands(start).as_chunks::<4>();
    brands.iter().any(|b| matches!(b, b"avif" | b"avis"))
}

/// Whether it moves.
#[must_use]
pub fn is_animated(start: &[u8]) -> bool {
    brands(start).as_chunks::<4>().0.contains(b"avis")
}

/// Decode the picture (of an animation: its still) upright, with its colour profile.
/// `ImageError::Unsupported` for animations without a still.
pub fn open(bytes: &[u8], mut limits: Limits) -> ImageResult<(DynamicImage, Option<Vec<u8>>)> {
    let index = Index::read(bytes).map_err(broken)?;
    let Some(index) = index else {
        return Err(unsupported("an animation without a still picture"));
    };
    let main = index.primary;
    let alpha = index.references.iter().find_map(|r| {
        let ours = &r.kind == b"auxl" && r.to.contains(&main);
        (ours && index.has_alpha_property(r.from)).then_some(r.from)
    });
    let premultiplied = alpha.is_some_and(|a| {
        let mut prem = index.references.iter().filter(|r| &r.kind == b"prem");
        prem.any(|r| r.from == main && r.to.contains(&a))
    });

    let color = index.layout(bytes, main)?;
    let alpha = alpha.map(|a| index.layout(bytes, a)).transpose()?;
    if alpha.as_ref().is_some_and(|a| {
        a.tiles.len() != color.tiles.len() || (a.width, a.height) != (color.width, color.height)
    }) {
        return Err(broken("transparency of another shape than the picture"));
    }

    limits.check_dimensions(color.width, color.height)?;
    let single = color.tiles.len() == 1;
    if !single {
        limits.reserve_buffer(color.width, color.height, image::ColorType::Rgba8)?;
    }
    let mut whole = None;
    for (i, &tile) in color.tiles.iter().enumerate() {
        let data = index.data(bytes, tile)?;
        let see_through = match &alpha {
            Some(a) => Some(index.data(bytes, a.tiles[i])?),
            None => None,
        };
        let pixels = decode_tile(&data, see_through.as_deref(), premultiplied, &limits)?;
        if single {
            whole = Some(pixels);
            break;
        }
        // Every tile but those at the edges must fill its place, or the picture has holes.
        let (w, h) = pixels.dimensions();
        let rows = color.tiles.len() as u32 / color.columns;
        if u64::from(w) * u64::from(color.columns) < u64::from(color.width)
            || u64::from(h) * u64::from(rows) < u64::from(color.height)
        {
            return Err(broken("tiles smaller than the picture"));
        }
        let i = i as u32;
        let (x, y) = (i % color.columns * w, i / color.columns * h);
        let canvas = whole.get_or_insert_with(|| RgbaImage::new(color.width, color.height));
        image::imageops::replace(canvas, &pixels, x.into(), y.into());
    }
    let mut picture = DynamicImage::ImageRgba8(whole.ok_or_else(|| broken("no picture"))?);
    let mut icc = None;
    for property in index.of(main) {
        match property {
            Property::Turn(turn) => picture.apply_orientation(*turn),
            Property::Icc(profile) => icc = Some(profile.to_vec()),
            _ => {}
        }
    }
    Ok((picture, icc))
}

impl Index {
    /// `None` without a still picture.
    fn read(bytes: &[u8]) -> io::Result<Option<Self>> {
        let file = &mut io::Cursor::new(bytes);
        let top = children(file, 0, bytes.len() as u64)?;
        let Some(meta) = top.iter().find(|b| &b.kind == b"meta") else {
            return Ok(None);
        };
        let inner = BoxAt {
            body: meta.body + 4, // version and flags
            ..*meta
        };
        let Some(primary) = child(file, &inner, b"pitm")? else {
            return Ok(None);
        };
        let data = read(file, primary.body, primary.end)?;
        let mut at = Cursor { data: &data, at: 0 };
        let id_len = if at.num(4)? >> 24 == 0 { 2 } else { 4 };
        let primary = at.num(id_len)? as u32;

        let mut kinds = Vec::new();
        if let Some(info) = child(file, &inner, b"iinf")? {
            let wide = read(file, info.body, info.body + 1)?[0] > 0;
            for entry in children(file, info.body + if wide { 8 } else { 6 }, info.end)? {
                let data = read(file, entry.body, entry.end)?;
                let mut at = Cursor { data: &data, at: 0 };
                let id_len = match at.num(4)? >> 24 {
                    2 => 2,
                    3 => 4,
                    _ => continue,
                };
                let id = at.num(id_len)? as u32;
                at.num(2)?; // protection
                kinds.push((id, (at.num(4)? as u32).to_be_bytes()));
            }
        }
        Ok(Some(Self {
            primary,
            kinds,
            extents: item_extents(file, &inner)?,
            references: references(file, &inner)?,
            properties: properties(file, &inner)?,
        }))
    }

    fn of(&self, item: u32) -> impl Iterator<Item = &Property> {
        let ours = self.properties.iter().filter(move |(id, _)| *id == item);
        ours.map(|(_, property)| property)
    }

    fn has_alpha_property(&self, item: u32) -> bool {
        self.of(item).any(|p| matches!(p, Property::Alpha))
    }

    fn data(&self, bytes: &[u8], item: u32) -> ImageResult<Vec<u8>> {
        let parts = self.extents.iter().find(|(id, _)| *id == item);
        let mut out = Vec::new();
        for &(from, len) in parts.map_or(&[][..], |(_, parts)| parts) {
            let from = usize::try_from(from).unwrap_or(usize::MAX);
            // A length of zero means the rest of the file.
            let to = match usize::try_from(len).unwrap_or(usize::MAX) {
                0 => bytes.len(),
                len => from.saturating_add(len),
            };
            let part = bytes.get(from..to);
            // Parts that overlap could add up to far more than the file.
            let part = part.filter(|p| out.len() + p.len() <= bytes.len());
            out.extend_from_slice(part.ok_or_else(|| broken("cut off"))?);
        }
        Ok(out)
    }

    /// The tiles of an item. A plain picture is a grid of one.
    fn layout(&self, bytes: &[u8], item: u32) -> ImageResult<Grid> {
        let kind = self.kinds.iter().find(|(id, _)| *id == item);
        match kind.map(|(_, kind)| kind) {
            Some(b"av01") => {
                let size = self.of(item).find_map(|p| match p {
                    Property::Size(w, h) => Some((*w, *h)),
                    _ => None,
                });
                let (width, height) = size.ok_or_else(|| broken("no size"))?;
                Ok(Grid {
                    columns: 1,
                    width,
                    height,
                    tiles: vec![item],
                })
            }
            Some(b"grid") => {
                let data = self.data(bytes, item)?;
                let mut at = Cursor { data: &data, at: 0 };
                at.num(1).map_err(broken)?;
                let side = if at.num(1).map_err(broken)? & 1 == 0 {
                    2
                } else {
                    4
                };
                let rows = at.num(1).map_err(broken)? + 1;
                let columns = at.num(1).map_err(broken)? as u32 + 1;
                let tile_count = rows
                    .checked_mul(u64::from(columns))
                    .ok_or_else(|| broken("too many tiles"))?;
                if tile_count > MAX_GRID_TILES {
                    return Err(broken("too many tiles"));
                }
                let width = at.num(side).map_err(broken)? as u32;
                let height = at.num(side).map_err(broken)? as u32;
                let mut parts = self.references.iter();
                let tiles = parts
                    .find(|r| &r.kind == b"dimg" && r.from == item)
                    .map(|r| r.to.clone())
                    .unwrap_or_default();
                if tiles.len() as u64 != tile_count {
                    return Err(broken("missing tiles"));
                }
                Ok(Grid {
                    columns,
                    width,
                    height,
                    tiles,
                })
            }
            _ => Err(unsupported("not an AV1 picture")),
        }
    }
}

fn references(file: &mut io::Cursor<&[u8]>, inner: &BoxAt) -> io::Result<Vec<Reference>> {
    let Some(list) = child(file, inner, b"iref")? else {
        return Ok(Vec::new());
    };
    let id_len = match read(file, list.body, list.body + 1)?[0] {
        0 => 2,
        _ => 4,
    };
    let mut out = Vec::new();
    for b in children(file, list.body + 4, list.end)? {
        let data = read(file, b.body, b.end)?;
        let mut at = Cursor { data: &data, at: 0 };
        let from = at.num(id_len)? as u32;
        let count = at.num(2)?;
        let to = (0..count).map(|_| at.num(id_len).map(|id| id as u32));
        out.push(Reference {
            kind: b.kind,
            from,
            to: to.collect::<io::Result<_>>()?,
        });
    }
    Ok(out)
}

fn properties(file: &mut io::Cursor<&[u8]>, inner: &BoxAt) -> io::Result<Vec<(u32, Property)>> {
    let Some(all) = child(file, inner, b"iprp")? else {
        return Ok(Vec::new());
    };
    let mut known = Vec::new();
    let mut out = Vec::new();
    for b in children(file, all.body, all.end)? {
        if &b.kind == b"ipco" {
            for p in children(file, b.body, b.end)? {
                known.push(property(&p.kind, &read(file, p.body, p.end)?)?);
            }
        } else if &b.kind == b"ipma" {
            let data = read(file, b.body, b.end)?;
            let mut at = Cursor { data: &data, at: 0 };
            let head = at.num(4)?;
            let id_len = if head >> 24 == 0 { 2 } else { 4 };
            // The top bit says whether a reader must know the property.
            let (index_len, mask) = if head & 1 == 0 {
                (1, 0x7f)
            } else {
                (2, 0x7fff)
            };
            for _ in 0..at.num(4)? {
                let id = at.num(id_len)? as u32;
                for _ in 0..at.num(1)? {
                    let index = (at.num(index_len)? & mask) as usize;
                    match index.checked_sub(1).and_then(|i| known.get(i)) {
                        None | Some(Property::Other) => {}
                        Some(p) => out.push((id, p.clone())),
                    }
                }
            }
        }
    }
    Ok(out)
}

fn property(kind: &[u8; 4], data: &[u8]) -> io::Result<Property> {
    let mut at = Cursor { data, at: 0 };
    Ok(match kind {
        b"ispe" => {
            at.num(4)?;
            Property::Size(at.num(4)? as u32, at.num(4)? as u32)
        }
        // Quarter turns to the left.
        b"irot" => Property::Turn(match at.num(1)? & 3 {
            1 => Orientation::Rotate270,
            2 => Orientation::Rotate180,
            3 => Orientation::Rotate90,
            _ => Orientation::NoTransforms,
        }),
        b"imir" => Property::Turn(match at.num(1)? & 1 {
            0 => Orientation::FlipVertical,
            _ => Orientation::FlipHorizontal,
        }),
        b"colr" if matches!(data.get(..4), Some(b"prof" | b"rICC")) => {
            Property::Icc(Arc::from(&data[4..]))
        }
        b"auxC" => {
            let name = data.get(4..).unwrap_or_default();
            let name = name.split(|&b| b == 0).next().unwrap_or_default();
            match name {
                b"urn:mpeg:mpegB:cicp:systems:auxiliary:alpha" | b"urn:mpeg:hevc:2015:auxid:1" => {
                    Property::Alpha
                }
                _ => Property::Other,
            }
        }
        _ => Property::Other,
    })
}

/// One AV1 picture, with its transparency.
fn decode_tile(
    color: &[u8],
    alpha: Option<&[u8]>,
    premultiplied: bool,
    limits: &Limits,
) -> ImageResult<RgbaImage> {
    // The boxes may lie about the size, so the decoder checks it again. A finished pixel takes
    // four bytes, and at most about as many while decoding.
    let max_pixels = match limits.max_alloc {
        Some(alloc) => u32::try_from(alloc / 8).unwrap_or(u32::MAX).max(1),
        None => DEFAULT_MAX_PIXELS,
    };
    let decode = |data: &[u8]| -> ImageResult<av1::Frame> {
        let frame = av1::Frame::decode(data, max_pixels).map_err(broken)?;
        limits.check_dimensions(frame.width(), frame.height())?;
        Ok(frame)
    };
    let mut pixels = decode(color)?.to_rgba().map_err(broken)?;
    if let Some(alpha) = alpha {
        let alpha = decode(alpha)?;
        if (alpha.width(), alpha.height()) != pixels.dimensions() {
            return Err(broken("transparency of another size than the picture"));
        }
        alpha.write_alpha(&mut pixels).map_err(broken)?;
        if premultiplied {
            for p in pixels.pixels_mut().filter(|p| p[3] != 0) {
                let a = u16::from(p[3]);
                for c in &mut p.0[..3] {
                    *c = ((u16::from(*c) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
    }
    Ok(pixels)
}

fn broken(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> ImageError {
    ImageError::Decoding(DecodingError::new(
        ImageFormatHint::Exact(ImageFormat::Avif),
        e,
    ))
}

fn unsupported(what: &str) -> ImageError {
    ImageError::Unsupported(UnsupportedError::from_format_and_kind(
        ImageFormat::Avif.into(),
        UnsupportedErrorKind::GenericFeature(what.into()),
    ))
}

#[cfg(test)]
mod tests;
