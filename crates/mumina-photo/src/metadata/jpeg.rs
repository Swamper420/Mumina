use super::{Malformed, exif};

const EXIF: &[u8] = b"Exif\0\0";
const ICC: &[u8] = b"ICC_PROFILE\0";

/// Keeps the segments that decide how the picture looks. Everything after its end goes too:
/// phones append videos ("motion photos"), depth maps and second pictures there.
pub fn clean(bytes: &[u8]) -> Result<Vec<u8>, Malformed> {
    let mut out = Vec::with_capacity(bytes.len());
    out.extend(&bytes[..2]);
    let mut at = 2;
    let mut orientation = 1;
    // Where the orientation goes: after JFIF, which wants to be first.
    let mut insert_at = 2;
    let mut pictured = false;
    while at < bytes.len() {
        if bytes[at] != 0xff {
            return Err(Malformed);
        }
        while bytes.get(at + 1) == Some(&0xff) {
            at += 1; // fill bytes
        }
        let marker = *bytes.get(at + 1).ok_or(Malformed)?;
        if marker == 0xd9 {
            out.extend([0xff, 0xd9]);
            pictured = true;
            break;
        }
        if matches!(marker, 0x01 | 0xd0..=0xd7) {
            out.extend([0xff, marker]);
            at += 2;
            continue;
        }
        let len = bytes.get(at + 2..at + 4).ok_or(Malformed)?;
        let end = at + 2 + usize::from(u16::from_be_bytes([len[0], len[1]]));
        let body = bytes.get(at + 4..end).ok_or(Malformed)?;
        let segment = &bytes[at..end];
        match marker {
            0xe0 if body.starts_with(b"JFIF\0") => {
                if body.len() > 14 {
                    // Without its embedded preview.
                    out.extend([0xff, 0xe0, 0, 16]);
                    out.extend(&body[..12]);
                    out.extend([0, 0]);
                } else {
                    out.extend(segment);
                }
                insert_at = out.len();
            }
            0xe1 => {
                if let Some(tiff) = body.strip_prefix(EXIF)
                    && orientation == 1
                {
                    orientation = exif::orientation(tiff);
                }
            }
            0xe2 if body.starts_with(ICC) => out.extend(segment),
            0xee if body.starts_with(b"Adobe") => out.extend(segment), // colour transform
            0xe0..=0xef | 0xfe => {}
            _ => out.extend(segment),
        }
        at = end;
        if marker == 0xda {
            pictured = true;
            let scan = scan_len(&bytes[at..]);
            out.extend(&bytes[at..at + scan]);
            at += scan;
        }
    }
    if !pictured {
        return Err(Malformed);
    }
    if orientation != 1 {
        let tiff = exif::only_orientation(orientation);
        let mut segment = vec![0xff, 0xe1, 0, (2 + EXIF.len() + tiff.len()) as u8];
        segment.extend(EXIF);
        segment.extend(tiff);
        out.splice(insert_at..insert_at, segment);
    }
    Ok(out)
}

/// Compressed data goes on until a marker that is neither an escaped 0xff nor a restart.
fn scan_len(data: &[u8]) -> usize {
    data.windows(2)
        .position(|w| w[0] == 0xff && !matches!(w[1], 0x00 | 0xd0..=0xd7 | 0xff))
        .unwrap_or(data.len())
}
