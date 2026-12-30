use super::{Malformed, exif};

const EXIF_FLAG: u8 = 0x08;
const XMP_FLAG: u8 = 0x04;

pub fn clean(bytes: &[u8]) -> Result<Vec<u8>, Malformed> {
    let mut out = Vec::with_capacity(bytes.len());
    out.extend(&bytes[..12]);
    let mut at = 12;
    let mut flags_at = None;
    let mut turned = false;
    // What the header says is the file; anything behind it was appended.
    let riff_len = u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| Malformed)?) as usize;
    let file_end = bytes.len().min(riff_len.saturating_add(8));
    while at + 8 <= file_end {
        let len =
            u32::from_le_bytes(bytes[at + 4..at + 8].try_into().map_err(|_| Malformed)?) as usize;
        let data_end = at.checked_add(8 + len).ok_or(Malformed)?;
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
                    flags_at = Some(out.len() + 8);
                }
                let kind = [kind[0], kind[1], kind[2], kind[3]];
                push_chunk(&mut out, kind, data);
            }
            _ => {}
        }
        at = data_end + len % 2;
    }
    if let Some(flags) = flags_at.and_then(|at| out.get_mut(at)) {
        *flags &= !(EXIF_FLAG | XMP_FLAG);
        if turned {
            *flags |= EXIF_FLAG;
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
