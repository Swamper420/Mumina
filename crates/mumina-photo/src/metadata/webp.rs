use super::{Malformed, exif};

const EXIF_FLAG: u8 = 0x08;
const XMP_FLAG: u8 = 0x04;

pub fn clean(bytes: &[u8]) -> Result<Vec<u8>, Malformed> {
    let mut out = Vec::with_capacity(bytes.len());
    out.extend(&bytes[..12]);
    let mut at = 12;
    let mut flags_positions = Vec::new();
    let mut turned = false;
    // What the header says is the file; anything behind it was appended.
    let riff_len = u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| Malformed)?) as usize;
    let file_end = bytes.len().min(riff_len.saturating_add(8));
    while at + 8 <= file_end {
        let len =
            u32::from_le_bytes(bytes[at + 4..at + 8].try_into().map_err(|_| Malformed)?) as usize;
        let data_end = at
            .checked_add(8)
            .and_then(|v| v.checked_add(len))
            .ok_or(Malformed)?;
        let data = bytes.get(at + 8..data_end).ok_or(Malformed)?;
        match &bytes[at..at + 4] {
            b"EXIF" => {
                let orientation = exif::orientation(data.strip_prefix(b"Exif\0\0").unwrap_or(data));
                if orientation != 1 && !turned {
                    turned = true;
                    push_chunk(&mut out, *b"EXIF", &exif::only_orientation(orientation));
                }
            }
            kind @ (b"VP8 " | b"VP8L" | b"VP8X" | b"ALPH" | b"ANIM" | b"ANMF" | b"ICCP") => {
                if kind == b"VP8X" {
                    flags_positions.push(out.len() + 8);
                }
                let kind = [kind[0], kind[1], kind[2], kind[3]];
                push_chunk(&mut out, kind, data);
            }
            _ => {}
        }
        at = data_end.saturating_add(len % 2);
    }
    for pos in flags_positions {
        if let Some(flags) = out.get_mut(pos) {
            *flags &= !(EXIF_FLAG | XMP_FLAG);
            if turned {
                *flags |= EXIF_FLAG;
            }
        }
    }
    let len = u32::try_from(out.len() - 8).map_err(|_| Malformed)?;
    out[4..8].copy_from_slice(&len.to_le_bytes());
    Ok(out)
}

fn push_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend(kind);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_chunk_length_overflow_and_clears_all_vp8x_flags() {
        // Chunk claiming u32::MAX bytes must return Err(Malformed) instead of wrapping.
        let mut bad = Vec::new();
        bad.extend_from_slice(b"RIFF");
        bad.extend_from_slice(&20u32.to_le_bytes());
        bad.extend_from_slice(b"WEBP");
        bad.extend_from_slice(b"VP8X");
        bad.extend_from_slice(&u32::MAX.to_le_bytes());
        bad.extend_from_slice(&[0u8; 10]);
        assert!(clean(&bad).is_err());

        // Two VP8X chunks both get EXIF/XMP flags cleared.
        let mut body = Vec::new();
        for _ in 0..2 {
            body.extend_from_slice(b"VP8X");
            body.extend_from_slice(&10u32.to_le_bytes());
            let mut flags = [0u8; 10];
            flags[0] = EXIF_FLAG | XMP_FLAG | 0x02;
            body.extend_from_slice(&flags);
        }
        let mut webp = Vec::new();
        webp.extend_from_slice(b"RIFF");
        webp.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        webp.extend_from_slice(b"WEBP");
        webp.extend_from_slice(&body);
        let cleaned = clean(&webp).expect("clean valid webp");
        assert_eq!(cleaned[20], 0x02);
        assert_eq!(cleaned[38], 0x02);
    }
}
