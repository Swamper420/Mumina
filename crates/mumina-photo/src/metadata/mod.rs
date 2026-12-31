//! Removes hidden data from picture and video files. The compressed picture is copied as it is,
//! so nothing gets worse; only what other apps can read *about* it goes away: location, camera,
//! dates, comments, embedded previews and the short video inside a "motion photo".
//!
//! Colour profiles and the "turn me" note stay, because the picture would look different
//! without them.

pub(crate) mod bmff;
mod exif;
mod jpeg;
mod png;
mod webp;

pub use bmff::{Patch, apply_patches, hidden_ranges};
pub use exif::orientation as exif_orientation;

/// The file ends early or contradicts itself, so what is hidden in it is unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Malformed;

impl std::fmt::Display for Malformed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the picture file is damaged")
    }
}

impl std::error::Error for Malformed {}

/// The same picture without hidden data. `None` if there was none, or if the format is not one
/// that carries any (GIF, BMP).
pub fn clean_picture(bytes: &[u8]) -> Result<Option<Vec<u8>>, Malformed> {
    let cleaned = if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        jpeg::clean(bytes)?
    } else if bytes.starts_with(png::SIGNATURE) {
        png::clean(bytes)?
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        webp::clean(bytes)?
    } else if bytes.get(4..8) == Some(b"ftyp") {
        let patches = hidden_ranges(&mut std::io::Cursor::new(bytes)).map_err(|_| Malformed)?;
        if patches.is_empty() {
            return Ok(None);
        }
        let mut out = std::io::Cursor::new(bytes.to_vec());
        apply_patches(&mut out, &patches).map_err(|_| Malformed)?;
        out.into_inner()
    } else {
        return Ok(None);
    };
    Ok((cleaned != bytes).then_some(cleaned))
}

#[cfg(test)]
mod tests;
