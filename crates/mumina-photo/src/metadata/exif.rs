//! The little of Exif that matters here: reading the orientation, and writing nothing else.

const ORIENTATION: u16 = 0x0112;

/// The orientation (1 to 8) stored in a TIFF-structured Exif block. 1, "upright", if there is
/// none or it makes no sense.
#[must_use]
pub fn orientation(tiff: &[u8]) -> u16 {
    read(tiff).filter(|o| (1..=8).contains(o)).unwrap_or(1)
}

fn read(tiff: &[u8]) -> Option<u16> {
    let little = match tiff.get(..4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let u16_at = |at: usize| {
        let b: [u8; 2] = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let u32_at = |at: usize| {
        let b: [u8; 4] = tiff.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };
    let dir = u32_at(4)? as usize;
    let count = usize::from(u16_at(dir)?);
    (0..count)
        .map(|i| dir + 2 + i * 12)
        .find(|&at| u16_at(at) == Some(ORIENTATION))
        .and_then(|at| u16_at(at + 8))
}

/// An Exif block that says how to turn the picture and nothing more.
pub fn only_orientation(orientation: u16) -> Vec<u8> {
    let mut tiff = b"II*\0\x08\0\0\0\x01\0".to_vec();
    tiff.extend(ORIENTATION.to_le_bytes());
    tiff.extend(3u16.to_le_bytes()); // SHORT
    tiff.extend(1u32.to_le_bytes());
    tiff.extend(orientation.to_le_bytes());
    tiff.extend([0; 6]); // padding of the value, and no further directory
    tiff
}
