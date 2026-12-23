//! A minimal Ogg Opus (RFC 7845) writer for custom sounds.

/// 20 ms packets per page: a page lasts one second and stays well under Ogg's 255 segments.
const PACKETS_PER_PAGE: usize = 50;
const PACKET_FRAMES: u64 = 960;

/// Wrap 20 ms stereo Opus `packets` into an Ogg stream playing `frames` 48 kHz frames after
/// `pre_skip`.
pub(super) fn mux(packets: &[Vec<u8>], pre_skip: u16, frames: u64) -> Vec<u8> {
    let mut out = Vec::new();
    let mut head = Vec::from(*b"OpusHead");
    head.extend([1, 2]);
    head.extend(pre_skip.to_le_bytes());
    head.extend(48_000_u32.to_le_bytes());
    head.extend([0; 3]);
    page(&mut out, 0, 2, 0, &[head]);
    let vendor = b"mumina";
    let mut tags = Vec::from(*b"OpusTags");
    tags.extend((vendor.len() as u32).to_le_bytes());
    tags.extend(vendor);
    tags.extend(0_u32.to_le_bytes());
    page(&mut out, 1, 0, 0, &[tags]);

    let end = u64::from(pre_skip) + frames;
    let last = packets.len().div_ceil(PACKETS_PER_PAGE);
    let mut granule = 0;
    for (i, chunk) in packets.chunks(PACKETS_PER_PAGE).enumerate() {
        let is_last = i + 1 == last;
        granule += chunk.len() as u64 * PACKET_FRAMES;
        let position = if is_last { end.min(granule) } else { granule };
        #[allow(clippy::cast_possible_truncation)] // a page per second
        let sequence = i as u32 + 2;
        page(
            &mut out,
            sequence,
            if is_last { 4 } else { 0 },
            position,
            chunk,
        );
    }
    out
}

/// One page of whole packets.
fn page(out: &mut Vec<u8>, sequence: u32, flags: u8, granule: u64, packets: &[Vec<u8>]) {
    let start = out.len();
    out.extend(b"OggS");
    out.extend([0, flags]);
    out.extend(granule.to_le_bytes());
    out.extend(*b"Mumi");
    out.extend(sequence.to_le_bytes());
    out.extend([0; 4]);
    let mut lacing = Vec::new();
    for packet in packets {
        lacing.extend(std::iter::repeat_n(255_u8, packet.len() / 255));
        #[allow(clippy::cast_possible_truncation)] // below 255
        lacing.push((packet.len() % 255) as u8);
    }
    debug_assert!(lacing.len() <= 255, "too many segments for one page");
    #[allow(clippy::cast_possible_truncation)]
    out.push(lacing.len() as u8);
    out.extend(&lacing);
    for packet in packets {
        out.extend(packet);
    }
    let crc = checksum(&out[start..]);
    out[start + 22..start + 26].copy_from_slice(&crc.to_le_bytes());
}

/// Ogg's CRC-32: polynomial 0x04c11db7, not reflected, no inversion.
fn checksum(page: &[u8]) -> u32 {
    page.iter().fold(0, |mut crc, &byte| {
        crc ^= u32::from(byte) << 24;
        for _ in 0..8 {
            crc = (crc << 1) ^ (if crc >> 31 == 1 { 0x04c1_1db7 } else { 0 });
        }
        crc
    })
}
