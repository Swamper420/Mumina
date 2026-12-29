//! Pure-Rust H.264 Annex-B access-unit helpers (no FFmpeg dependency).
//!
//! Used to make every keyframe self-contained (SPS + PPS + IDR) regardless of which hardware
//! encoder produced it, and to derive the RFC 6381 `avc1.PPCCLL` codec string for WebCodecs.

/// NAL unit type numbers we care about.
pub const NAL_SLICE: u8 = 1;
pub const NAL_IDR: u8 = 5;
pub const NAL_SEI: u8 = 6;
pub const NAL_SPS: u8 = 7;
pub const NAL_PPS: u8 = 8;
pub const NAL_AUD: u8 = 9;
pub const NAL_FILLER: u8 = 12;

const START_CODE: [u8; 4] = [0, 0, 0, 1];

/// Split an Annex-B byte stream into NAL unit payloads (without start codes).
#[must_use]
pub fn split_nal_units(au: &[u8]) -> Vec<&[u8]> {
    let mut units = Vec::new();
    let mut i = 0usize;
    let mut start: Option<usize> = None;
    while i + 3 <= au.len() {
        if au[i] == 0 && au[i + 1] == 0 && au[i + 2] == 1 {
            if let Some(s) = start {
                let mut end = i;
                // Trailing zero belongs to a 4-byte start code of the next unit.
                while end > s && au[end - 1] == 0 {
                    end -= 1;
                }
                if end > s {
                    units.push(&au[s..end]);
                }
            }
            i += 3;
            start = Some(i);
        } else {
            i += 1;
        }
    }
    if let Some(s) = start
        && s < au.len()
    {
        units.push(&au[s..]);
    }
    units
}

#[inline]
#[must_use]
pub fn nal_type(unit: &[u8]) -> u8 {
    unit.first().map_or(0, |b| b & 0x1F)
}

/// True when the access unit contains an IDR slice.
#[must_use]
pub fn contains_idr(au: &[u8]) -> bool {
    split_nal_units(au)
        .iter()
        .any(|unit| nal_type(unit) == NAL_IDR)
}

/// RFC 6381 codec string (`avc1.PPCCLL`) derived from the first SPS in `au`.
#[must_use]
pub fn avc_codec_string(au: &[u8]) -> Option<String> {
    split_nal_units(au)
        .into_iter()
        .find(|unit| nal_type(unit) == NAL_SPS && unit.len() >= 4)
        .map(|sps| format!("avc1.{:02X}{:02X}{:02X}", sps[1], sps[2], sps[3]))
}

/// Remembers the most recent SPS/PPS so keyframes can always be made self-contained.
#[derive(Debug, Default, Clone)]
pub struct ParameterSetCache {
    sps: Option<Vec<u8>>,
    pps: Option<Vec<u8>>,
}

impl ParameterSetCache {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// What the current SPS says.
    #[must_use]
    pub fn sps_info(&self) -> Option<crate::sps::SpsInfo> {
        crate::sps::SpsInfo::parse(self.sps.as_ref()?)
    }

    #[must_use]
    pub fn has_parameter_sets(&self) -> bool {
        self.sps.is_some() && self.pps.is_some()
    }

    /// Normalise an encoder output access unit:
    /// - drops access-unit delimiters (pure overhead on our framed transport) and filler, with
    ///   which constant-rate encoders pad a still picture up to the full rate,
    /// - records SPS/PPS, completing the SPS (see [`crate::sps::complete`]),
    /// - prepends cached SPS/PPS to IDR access units that lack them.
    ///
    /// Returns `(normalised_au, is_idr)`.
    #[must_use]
    pub fn normalise_access_unit(&mut self, au: &[u8]) -> (Vec<u8>, bool) {
        let units = split_nal_units(au);
        let mut has_sps = false;
        let mut has_pps = false;
        let mut is_idr = false;
        for unit in &units {
            match nal_type(unit) {
                NAL_SPS => {
                    has_sps = true;
                    self.sps = Some(crate::sps::complete(unit).unwrap_or_else(|| unit.to_vec()));
                }
                NAL_PPS => {
                    has_pps = true;
                    self.pps = Some(unit.to_vec());
                }
                NAL_IDR => is_idr = true,
                _ => {}
            }
        }

        let mut out = Vec::with_capacity(au.len() + 64);
        if is_idr {
            if !has_sps && let Some(sps) = &self.sps {
                out.extend_from_slice(&START_CODE);
                out.extend_from_slice(sps);
            }
            if !has_pps && let Some(pps) = &self.pps {
                out.extend_from_slice(&START_CODE);
                out.extend_from_slice(pps);
            }
        }
        for unit in units {
            let unit = match nal_type(unit) {
                NAL_AUD | NAL_FILLER => continue,
                NAL_SPS => self.sps.as_deref().unwrap_or(unit),
                _ => unit,
            };
            out.extend_from_slice(&START_CODE);
            out.extend_from_slice(unit);
        }
        (out, is_idr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPS: &[u8] = &[0x67, 0x64, 0x00, 0x28, 0xAC, 0xD9];
    const PPS: &[u8] = &[0x68, 0xEB, 0xE3, 0xCB];
    const IDR: &[u8] = &[0x65, 0x88, 0x84, 0x00, 0x10];
    const SLICE: &[u8] = &[0x41, 0x9A, 0x02, 0x00];
    const AUD: &[u8] = &[0x09, 0xF0];

    fn annexb(units: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        for (i, u) in units.iter().enumerate() {
            if i % 2 == 0 {
                out.extend_from_slice(&[0, 0, 0, 1]);
            } else {
                out.extend_from_slice(&[0, 0, 1]);
            }
            out.extend_from_slice(u);
        }
        out
    }

    #[test]
    fn splits_three_and_four_byte_start_codes() {
        let au = annexb(&[AUD, SPS, PPS, IDR]);
        let units = split_nal_units(&au);
        assert_eq!(units, vec![AUD, SPS, PPS, IDR]);
        assert!(contains_idr(&au));
        assert!(!contains_idr(&annexb(&[SLICE])));
    }

    #[test]
    fn codec_string_from_sps() {
        let au = annexb(&[SPS, PPS, IDR]);
        assert_eq!(avc_codec_string(&au).as_deref(), Some("avc1.640028"));
        assert_eq!(avc_codec_string(&annexb(&[SLICE])), None);
    }

    #[test]
    fn prepends_cached_parameter_sets_to_bare_idr_and_strips_aud() {
        let mut cache = ParameterSetCache::new();
        let (first, idr1) = cache.normalise_access_unit(&annexb(&[AUD, SPS, PPS, IDR]));
        assert!(idr1);
        assert_eq!(split_nal_units(&first), vec![SPS, PPS, IDR]);

        let filler: &[u8] = &[0x0C, 0xFF, 0xFF, 0x80];
        let (delta, idr2) = cache.normalise_access_unit(&annexb(&[AUD, filler, SLICE]));
        assert!(!idr2);
        assert_eq!(split_nal_units(&delta), vec![SLICE]);

        let (bare, idr3) = cache.normalise_access_unit(&annexb(&[IDR]));
        assert!(idr3);
        assert_eq!(split_nal_units(&bare), vec![SPS, PPS, IDR]);
    }
}
