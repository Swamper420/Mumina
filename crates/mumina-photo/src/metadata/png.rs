use super::{Malformed, exif};

pub const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Optional chunks that change how the picture looks. All others can hold anything.
const KEEP: [&[u8; 4]; 17] = [
    b"cHRM", b"gAMA", b"iCCP", b"sBIT", b"sRGB", b"cICP", b"mDCV", b"cLLI", b"bKGD", b"hIST",
    b"tRNS", b"pHYs", b"sPLT", b"acTL", b"fcTL", b"fdAT", b"sTER",
];

pub fn clean(bytes: &[u8]) -> Result<Vec<u8>, Malformed> {
    let mut out = Vec::with_capacity(bytes.len());
    out.extend(SIGNATURE);
    let mut at = SIGNATURE.len();
    loop {
        let head = bytes.get(at..at + 8).ok_or(Malformed)?;
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let kind: &[u8; 4] = head[4..8].try_into().map_err(|_| Malformed)?;
        let end = at
            .checked_add(12)
            .and_then(|n| n.checked_add(len))
            .ok_or(Malformed)?;
        let chunk = bytes.get(at..end).ok_or(Malformed)?;
        // A capital first letter means the picture can't be shown without it.
        if kind[0].is_ascii_uppercase() || KEEP.contains(&kind) {
            out.extend(chunk);
        } else if kind == b"eXIf" {
            let orientation = exif::orientation(&chunk[8..8 + len]);
            if orientation != 1 {
                push_chunk(&mut out, *b"eXIf", &exif::only_orientation(orientation));
            }
        }
        if kind == b"IEND" {
            return Ok(out);
        }
        at = end;
    }
}

fn push_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend(kind);
    out.extend(data);
    let crc = crc32(&out[start..]);
    out.extend(crc.to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |c, _| {
            (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg())
        })
    })
}
