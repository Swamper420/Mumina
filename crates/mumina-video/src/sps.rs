//! The H.264 sequence parameter set: which level a format needs, what an encoder promised, and
//! filling in what players need when it left that out.

/// `(level_idc, macroblocks per second, macroblocks per frame, max kbit/s in High profile)`,
/// H.264 table A-1.
const LEVELS: [(u8, u32, u32, u32); 16] = [
    (10, 1_485, 99, 80),
    (11, 3_000, 396, 240),
    (12, 6_000, 396, 480),
    (13, 11_880, 396, 960),
    (20, 11_880, 396, 2_500),
    (21, 19_800, 792, 5_000),
    (22, 20_250, 1_620, 5_000),
    (30, 40_500, 1_620, 12_500),
    (31, 108_000, 3_600, 17_500),
    (32, 216_000, 5_120, 25_000),
    (40, 245_760, 8_192, 25_000),
    (41, 245_760, 8_192, 62_500),
    (42, 522_240, 8_704, 62_500),
    (50, 589_824, 22_080, 168_750),
    (51, 983_040, 36_864, 300_000),
    (52, 2_073_600, 36_864, 300_000),
];

/// Lowest level (as `level_idc`, so 52 is 5.2) that covers this format. `None` above 5.2.
#[must_use]
pub fn required_level(width: u32, height: u32, fps: u32, kbps: u32) -> Option<u8> {
    let (mb_w, mb_h) = (width.div_ceil(16), height.div_ceil(16));
    let frame = mb_w.checked_mul(mb_h)?;
    let rate = frame.checked_mul(fps)?;
    LEVELS
        .iter()
        .find(|&&(_, max_rate, max_frame, max_kbps)| {
            let longest_side = (f64::from(max_frame) * 8.0).sqrt() as u32;
            rate <= max_rate
                && frame <= max_frame
                && mb_w.max(mb_h) <= longest_side
                && kbps <= max_kbps
        })
        .map(|&(level, ..)| level)
}

/// What the stream says about itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpsInfo {
    pub profile_idc: u8,
    pub level_idc: u8,
    pub width: u32,
    pub height: u32,
    /// The colours are declared as BT.709 in limited range.
    pub bt709_limited: bool,
    /// Pictures come out in the order they went in, and the stream says so. Players that are not
    /// told may hold pictures back.
    pub no_reordering: bool,
}

impl SpsInfo {
    /// Parse an SPS NAL unit (without start code).
    #[must_use]
    pub fn parse(unit: &[u8]) -> Option<Self> {
        Some(Layout::parse(&unescape(unit))?.info)
    }
}

/// `unit` with BT.709 limited range colours and "no reordering" declared, or `None` if it already
/// says so or can't be understood. FFmpeg's wrappers for some encoders drop one or the other.
#[must_use]
pub fn complete(unit: &[u8]) -> Option<Vec<u8>> {
    let raw = unescape(unit);
    let layout = Layout::parse(&raw)?;
    if layout.info.bt709_limited && layout.info.no_reordering {
        return None;
    }
    let mut out = BitWriter::default();
    out.copy(&raw, 0..layout.vui_flag);
    out.bits(1, 1); // vui_parameters_present_flag
    match &layout.vui {
        Some(vui) => out.copy(&raw, vui.aspect_and_overscan.clone()),
        None => out.bits(0, 2),
    }
    out.bits(1, 1); // video_signal_type_present_flag
    out.bits(5, 3); // video_format: unspecified
    out.bits(0, 1); // video_full_range_flag
    out.bits(1, 1); // colour_description_present_flag
    for _ in 0..3 {
        out.bits(1, 8); // primaries, transfer, matrix: BT.709
    }
    match &layout.vui {
        Some(vui) => out.copy(&raw, vui.chroma_to_pic_struct.clone()),
        None => out.bits(0, 5),
    }
    match layout.vui.as_ref().and_then(|vui| vui.restriction.clone()) {
        Some(restriction) => out.copy(&raw, restriction),
        None => {
            out.bits(1, 1); // bitstream_restriction_flag
            out.bits(1, 1); // motion_vectors_over_pic_boundaries_flag
            out.ue(0); // max_bytes_per_pic_denom: no limit
            out.ue(0); // max_bits_per_mb_denom: no limit
            out.ue(16); // log2_max_mv_length_horizontal
            out.ue(16); // log2_max_mv_length_vertical
            out.ue(0); // max_num_reorder_frames
            out.ue(layout.num_ref_frames.max(1)); // max_dec_frame_buffering
        }
    }
    out.bits(1, 1); // rbsp_stop_one_bit
    let done = escape(&out.bytes);
    // Never hand out something that can't be read back.
    let info = SpsInfo::parse(&done)?;
    (info.bt709_limited
        && (info.width, info.height) == (layout.info.width, layout.info.height)
        && info.level_idc == layout.info.level_idc)
        .then_some(done)
}

/// Where the parts of a VUI lie, as bit ranges.
struct Vui {
    aspect_and_overscan: std::ops::Range<usize>,
    chroma_to_pic_struct: std::ops::Range<usize>,
    /// Including its flag, if that is set.
    restriction: Option<std::ops::Range<usize>>,
}

struct Layout {
    info: SpsInfo,
    num_ref_frames: u32,
    /// Position of `vui_parameters_present_flag`.
    vui_flag: usize,
    vui: Option<Vui>,
}

impl Layout {
    fn parse(raw: &[u8]) -> Option<Self> {
        let mut r = BitReader { data: raw, pos: 0 };
        if r.bits(8)? & 0x1F != u32::from(crate::h264::NAL_SPS) {
            return None;
        }
        let profile_idc = r.bits(8)? as u8;
        r.bits(8)?;
        let level_idc = r.bits(8)? as u8;
        r.ue()?;
        let mut chroma_format = 1;
        let mut separate_planes = false;
        if matches!(
            profile_idc,
            100 | 110 | 122 | 244 | 44 | 83 | 86 | 118 | 128 | 138 | 139 | 134 | 135
        ) {
            chroma_format = r.ue()?;
            if chroma_format == 3 {
                separate_planes = r.flag()?;
            }
            r.ue()?;
            r.ue()?;
            r.flag()?;
            if r.flag()? {
                for list in 0..if chroma_format == 3 { 12 } else { 8 } {
                    if r.flag()? {
                        r.scaling_list(if list < 6 { 16 } else { 64 })?;
                    }
                }
            }
        }
        r.ue()?; // log2_max_frame_num_minus4
        match r.ue()? {
            0 => {
                r.ue()?;
            }
            1 => {
                r.flag()?;
                r.se()?;
                r.se()?;
                for _ in 0..r.ue()?.min(255) {
                    r.se()?;
                }
            }
            _ => {}
        }
        let num_ref_frames = r.ue()?;
        r.flag()?;
        let mb_w = r.ue()?.checked_add(1)?;
        let map_h = r.ue()?.checked_add(1)?;
        let frame_mbs_only = r.flag()?;
        if !frame_mbs_only {
            r.flag()?;
        }
        r.flag()?;
        let mut crop = [0u32; 4];
        if r.flag()? {
            for side in &mut crop {
                *side = r.ue()?;
            }
        }
        let field_factor = 2 - u32::from(frame_mbs_only);
        let (sub_w, sub_h) = match chroma_format {
            _ if separate_planes => (1, 1),
            1 => (2, 2),
            2 => (2, 1),
            _ => (1, 1),
        };
        let trim = |full: u32, a: u32, b: u32, unit: u32| {
            full.checked_sub(a.checked_add(b)?.checked_mul(unit)?)
        };
        let width = trim(mb_w.checked_mul(16)?, crop[0], crop[1], sub_w)?;
        let height = trim(
            map_h.checked_mul(16)?.checked_mul(field_factor)?,
            crop[2],
            crop[3],
            sub_h * field_factor,
        )?;

        let vui_flag = r.pos;
        let mut info = SpsInfo {
            profile_idc,
            level_idc,
            width,
            height,
            bt709_limited: false,
            no_reordering: false,
        };
        let vui = if r.flag()? {
            Some(r.vui(&mut info)?)
        } else {
            None
        };
        Some(Self {
            info,
            num_ref_frames,
            vui_flag,
            vui,
        })
    }
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl BitReader<'_> {
    fn bits(&mut self, count: u32) -> Option<u32> {
        let mut value = 0;
        for _ in 0..count {
            let byte = *self.data.get(self.pos / 8)?;
            value = value << 1 | u32::from(byte >> (7 - self.pos % 8) & 1);
            self.pos += 1;
        }
        Some(value)
    }

    fn flag(&mut self) -> Option<bool> {
        Some(self.bits(1)? == 1)
    }

    fn ue(&mut self) -> Option<u32> {
        let mut zeros = 0;
        while !self.flag()? {
            zeros += 1;
            if zeros > 31 {
                return None;
            }
        }
        Some((1 << zeros) - 1 + self.bits(zeros)?)
    }

    fn se(&mut self) -> Option<i32> {
        let v = self.ue()?;
        let half = (v / 2) as i32;
        Some(if v % 2 == 1 { half + 1 } else { -half })
    }

    fn scaling_list(&mut self, size: usize) -> Option<()> {
        let (mut last, mut next) = (8i32, 8i32);
        for _ in 0..size {
            if next != 0 {
                next = (last + self.se()?).rem_euclid(256);
            }
            if next != 0 {
                last = next;
            }
        }
        Some(())
    }

    fn vui(&mut self, info: &mut SpsInfo) -> Option<Vui> {
        let start = self.pos;
        if self.flag()? && self.bits(8)? == 255 {
            self.bits(32)?;
        }
        if self.flag()? {
            self.flag()?;
        }
        let aspect_and_overscan = start..self.pos;
        if self.flag()? {
            self.bits(3)?;
            let full_range = self.flag()?;
            if self.flag()? {
                let colours = [self.bits(8)?, self.bits(8)?, self.bits(8)?];
                info.bt709_limited = !full_range && colours == [1, 1, 1];
            }
        }
        let start = self.pos;
        if self.flag()? {
            self.ue()?;
            self.ue()?;
        }
        if self.flag()? {
            self.bits(32)?;
            self.bits(32)?;
            self.flag()?;
        }
        let nal_hrd = self.flag()?;
        if nal_hrd {
            self.hrd()?;
        }
        let vcl_hrd = self.flag()?;
        if vcl_hrd {
            self.hrd()?;
        }
        if nal_hrd || vcl_hrd {
            self.flag()?;
        }
        self.flag()?;
        let chroma_to_pic_struct = start..self.pos;
        let start = self.pos;
        let restriction = if self.flag()? {
            self.flag()?;
            for _ in 0..4 {
                self.ue()?;
            }
            info.no_reordering = self.ue()? == 0;
            self.ue()?;
            Some(start..self.pos)
        } else {
            None
        };
        Some(Vui {
            aspect_and_overscan,
            chroma_to_pic_struct,
            restriction,
        })
    }

    fn hrd(&mut self) -> Option<()> {
        let count = self.ue()?;
        self.bits(8)?;
        for _ in 0..=count.min(31) {
            self.ue()?;
            self.ue()?;
            self.flag()?;
        }
        self.bits(20)?;
        Some(())
    }
}

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    len: usize,
}

impl BitWriter {
    fn bits(&mut self, value: u32, count: u32) {
        for i in (0..count).rev() {
            if self.len.is_multiple_of(8) {
                self.bytes.push(0);
            }
            if value >> i & 1 == 1
                && let Some(last) = self.bytes.last_mut()
            {
                *last |= 0x80 >> (self.len % 8);
            }
            self.len += 1;
        }
    }

    fn ue(&mut self, value: u32) {
        let v = value + 1;
        let len = 32 - v.leading_zeros();
        self.bits(0, len - 1);
        self.bits(v, len);
    }

    fn copy(&mut self, from: &[u8], range: std::ops::Range<usize>) {
        for pos in range {
            self.bits(u32::from(from[pos / 8] >> (7 - pos % 8) & 1), 1);
        }
    }
}

/// Drop the emulation prevention bytes.
fn unescape(unit: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(unit.len());
    let mut zeros = 0;
    for &b in unit {
        if zeros >= 2 && b == 3 {
            zeros = 0;
            continue;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        out.push(b);
    }
    out
}

/// Put emulation prevention bytes back.
fn escape(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + 4);
    let mut zeros = 0;
    for &b in raw {
        if zeros >= 2 && b <= 3 {
            out.push(3);
            zeros = 0;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        out.push(b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// High profile, 4.0, 1920x1080 with cropping, and whatever VUI `vui` writes.
    fn sps(vui: impl FnOnce(&mut BitWriter)) -> Vec<u8> {
        let mut w = BitWriter::default();
        for byte in [0x67, 100, 0, 40] {
            w.bits(byte, 8);
        }
        w.ue(0); // sps id
        w.ue(1); // 4:2:0
        w.ue(0);
        w.ue(0);
        w.bits(0, 2); // bypass, scaling matrix
        w.ue(0);
        w.ue(2); // poc type
        w.ue(1); // reference frames
        w.bits(0, 1);
        w.ue(119);
        w.ue(67);
        w.bits(0b111, 3); // frames only, direct 8x8, cropping
        for side in [0, 0, 0, 4] {
            w.ue(side);
        }
        vui(&mut w);
        w.bits(1, 1);
        escape(&w.bytes)
    }

    #[test]
    fn levels_of_the_offered_formats() {
        let level = |w, h, fps, kbps| required_level(w, h, fps, kbps);
        assert_eq!(level(1920, 1080, 30, 5_000), Some(40));
        assert_eq!(level(1920, 1080, 60, 8_000), Some(42));
        assert_eq!(level(1920, 1080, 120, 14_000), Some(51));
        assert_eq!(level(2560, 1440, 60, 15_000), Some(51));
        assert_eq!(level(2560, 1440, 120, 28_000), Some(52));
        assert_eq!(level(3840, 2160, 30, 18_000), Some(51));
        assert_eq!(level(3840, 2160, 60, 32_000), Some(52));
        assert_eq!(level(3840, 2160, 120, 32_000), None);
        // The bitrate alone can ask for more.
        assert_eq!(level(640, 360, 30, 450), Some(30));
        assert_eq!(level(640, 360, 30, 20_000), Some(32));
        // Portrait.
        assert_eq!(level(2160, 3840, 60, 32_000), Some(52));
    }

    #[test]
    fn a_missing_vui_is_added() {
        let bare = sps(|w| w.bits(0, 1));
        let info = SpsInfo::parse(&bare).expect("parse");
        assert_eq!(
            (info.profile_idc, info.level_idc, info.width, info.height),
            (100, 40, 1920, 1080)
        );
        assert!(!info.bt709_limited && !info.no_reordering);

        let done = complete(&bare).expect("needs completing");
        let info = SpsInfo::parse(&done).expect("parse");
        assert_eq!((info.width, info.height), (1920, 1080));
        assert!(info.bt709_limited && info.no_reordering);
        assert_eq!(complete(&done), None, "nothing left to do");
    }

    #[test]
    fn existing_vui_fields_survive() {
        let with_timing = sps(|w| {
            w.bits(1, 1);
            w.bits(1, 1); // aspect ratio
            w.bits(1, 8);
            w.bits(0, 1); // overscan
            w.bits(0, 1); // no video signal type
            w.bits(0, 1); // no chroma location
            w.bits(1, 1); // timing
            w.bits(0, 24); // needs emulation prevention
            w.bits(1, 8);
            w.bits(120, 32);
            w.bits(1, 1);
            w.bits(0, 3); // HRDs, pic_struct
            w.bits(0, 1); // no restriction
        });
        let done = complete(&with_timing).expect("needs completing");
        let raw = unescape(&done);
        let vui = Layout::parse(&raw).expect("parse").vui.expect("vui");
        let mut r = BitReader {
            data: &raw,
            pos: vui.aspect_and_overscan.start,
        };
        assert_eq!((r.bits(1), r.bits(8)), (Some(1), Some(1)));
        r.pos = vui.chroma_to_pic_struct.start;
        assert_eq!((r.bits(1), r.bits(1)), (Some(0), Some(1)));
        assert_eq!((r.bits(32), r.bits(32)), (Some(1), Some(120)));
        // No start code may appear inside the unit.
        assert!(!done.windows(3).any(|w| w[0] == 0 && w[1] == 0 && w[2] < 3));
    }

    #[test]
    fn broken_input_is_refused() {
        for len in 0..8 {
            assert_eq!(SpsInfo::parse(&sps(|w| w.bits(0, 1))[..len]), None);
        }
        assert_eq!(complete(&[0x67, 0xFF, 0xFF]), None);
        assert_eq!(SpsInfo::parse(&[0x68, 0xEB, 0xE3, 0xCB]), None);
    }
}
