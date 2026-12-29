//! H.264 decoding on Android: the phone's hardware decoder where it can do the stream, software
//! while that keeps up, and a clear refusal otherwise.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tracing::{info, warn};

use super::catalog::{self, Acceleration, CodecInfo};
use super::health::KeepUp;
use super::session::Session;
use super::slots::Slots;
use crate::VideoError;
use crate::h264::{NAL_IDR, NAL_PPS, NAL_SPS, nal_type, split_nal_units};
use crate::hw::{DecodeTarget, DecodedPicture, imp};
use crate::sps::SpsInfo;

static SLOTS: Mutex<Slots> = Mutex::new(Slots::new());
/// Sessions this device turned out to run at once, when that is less than its codec claims.
static KNOWN_LIMIT: AtomicUsize = AtomicUsize::new(usize::MAX);
static SUSPENDED: AtomicBool = AtomicBool::new(false);

/// Longest wait for the picture of the access unit just passed in. Low-latency decoders make it,
/// others deliver through `poll`.
const PICTURE_WAIT: Duration = Duration::from_millis(4);

fn slots() -> MutexGuard<'static, Slots> {
    SLOTS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Release all decoders while the app is in the background, and let them start again at the next
/// keyframe afterwards.
pub fn set_suspended(suspended: bool) {
    SUSPENDED.store(suspended, Ordering::Release);
}

enum Backend {
    MediaCodec(Box<Session>),
    /// Software decoding with the bundled FFmpeg.
    Ffmpeg(Box<imp::H264Decoder>, SpsInfo),
}

/// Why no decoder is open for the stream described by an SPS.
struct Refusal {
    sps: Vec<u8>,
    reason: String,
    /// The hardware wasn't tried, because other shares use all of its sessions.
    hardware_busy: bool,
}

pub struct H264Decoder {
    prefer_hardware: bool,
    slot: u64,
    backend: Option<Backend>,
    /// Software stands in until another share gives its hardware session back.
    hardware_busy: bool,
    /// References are gone. Only a keyframe can continue.
    need_keyframe: bool,
    refusal: Option<Refusal>,
    /// Decoders that failed on this stream.
    broken: Vec<String>,
    last_timestamp_us: Option<u64>,
    interval: Duration,
    /// `interval` was measured, not assumed.
    interval_known: bool,
    /// Hardware sessions there are for all shares together.
    limit: usize,
    /// SPS of the stream being decoded.
    sps: Vec<u8>,
    keep_up: KeepUp,
}

impl Drop for H264Decoder {
    fn drop(&mut self) {
        self.backend = None;
        slots().leave(self.slot);
    }
}

impl H264Decoder {
    /// The codec itself is opened with the first keyframe, which tells what it has to do.
    pub fn open(prefer_hardware: bool) -> Result<Self, VideoError> {
        Ok(Self {
            prefer_hardware,
            slot: slots().join(0),
            backend: None,
            hardware_busy: false,
            need_keyframe: true,
            refusal: None,
            broken: Vec::new(),
            last_timestamp_us: None,
            interval: Duration::from_millis(33),
            interval_known: false,
            limit: usize::MAX,
            sps: Vec::new(),
            keep_up: KeepUp::default(),
        })
    }

    /// Name of the decoder in use, whatever it is.
    #[must_use]
    pub fn hardware_name(&self) -> Option<String> {
        let name = match self.backend.as_ref()? {
            Backend::MediaCodec(session) => session.label(),
            Backend::Ffmpeg(..) => "FFmpeg (software)".into(),
        };
        Some(if self.hardware_busy {
            format!("{name}, hardware is busy with a larger share")
        } else {
            name
        })
    }

    pub fn flush(&mut self) {
        self.need_keyframe = true;
        match &mut self.backend {
            Some(Backend::MediaCodec(session)) => {
                if session.flush().is_err() {
                    self.close();
                }
            }
            Some(Backend::Ffmpeg(decoder, _)) => decoder.flush(),
            None => {}
        }
    }

    /// Take back the buffer of a shown CPU picture.
    pub fn recycle(&mut self, data: Vec<u8>) {
        if let Some(Backend::Ffmpeg(decoder, _)) = &mut self.backend {
            decoder.recycle(data);
        }
    }

    #[must_use]
    pub fn has_pending(&self) -> bool {
        matches!(&self.backend, Some(Backend::MediaCodec(s)) if s.has_pending())
    }

    pub fn decode(
        &mut self,
        access_unit: &[u8],
        target: &DecodeTarget,
    ) -> Result<Vec<DecodedPicture>, VideoError> {
        let next = self
            .last_timestamp_us
            .map_or(0, |ts| ts + self.interval.as_micros() as u64);
        self.decode_at(access_unit, next, target)
    }

    /// Decode one Annex-B access unit. Its picture may come out of a later call or [`Self::poll`].
    pub fn decode_at(
        &mut self,
        access_unit: &[u8],
        timestamp_us: u64,
        target: &DecodeTarget,
    ) -> Result<Vec<DecodedPicture>, VideoError> {
        if access_unit.is_empty() {
            return Err(VideoError::InvalidFrame("empty access unit".into()));
        }
        if SUSPENDED.load(Ordering::Acquire) {
            self.close();
            return Ok(Vec::new());
        }
        self.track_time(timestamp_us);
        self.give_way(target);
        let units = split_nal_units(access_unit);
        let find = |kind| {
            units
                .iter()
                .find(|u| nal_type(u) == kind)
                .map(|u| u.to_vec())
        };
        let keyframe = units.iter().any(|u| nal_type(u) == NAL_IDR);
        if keyframe && let (Some(sps), Some(pps)) = (find(NAL_SPS), find(NAL_PPS)) {
            self.prepare(sps, pps, target)?;
        }
        if let Some(refusal) = &self.refusal {
            return Err(VideoError::Unsupported(refusal.reason.clone()));
        }
        if self.backend.is_none() || (self.need_keyframe && !keyframe) {
            return Err(VideoError::DecodeFailed("waiting for a keyframe".into()));
        }
        let result = self.run(access_unit, timestamp_us, target);
        match &result {
            Ok(_) => self.need_keyframe = false,
            Err(err) => self.on_failure(err),
        }
        result
    }

    /// Pictures finished since the last call, without waiting.
    pub fn poll(&mut self, target: &DecodeTarget) -> Result<Vec<DecodedPicture>, VideoError> {
        let mut out = Vec::new();
        if SUSPENDED.load(Ordering::Acquire) {
            self.close();
        }
        if let Some(Backend::MediaCodec(session)) = &mut self.backend
            && let Err(err) = session.drain(Duration::ZERO, target, &mut out)
        {
            self.on_failure(&err);
            return Err(err);
        }
        Ok(out)
    }

    fn run(
        &mut self,
        access_unit: &[u8],
        timestamp_us: u64,
        target: &DecodeTarget,
    ) -> Result<Vec<DecodedPicture>, VideoError> {
        let mut out = Vec::new();
        let (behind, format) = match &mut self.backend {
            Some(Backend::MediaCodec(session)) => {
                session.set_gpu(target.allow_gpu)?;
                session.feed(access_unit, timestamp_us, target, &mut out)?;
                session.drain(PICTURE_WAIT.min(self.interval / 2), target, &mut out)?;
                (session.is_behind(self.interval), session.format)
            }
            Some(Backend::Ffmpeg(decoder, format)) => {
                let started = Instant::now();
                out = decoder.decode(access_unit, target)?;
                (started.elapsed() > self.interval, *format)
            }
            None => return Ok(out),
        };
        // Of several pictures only the newest is worth showing.
        if out.len() > 1 {
            out.drain(..out.len() - 1);
        }
        if !self.keep_up.observe(behind, self.interval) {
            let fps = 1.0 / self.interval.as_secs_f32();
            let reason = format!(
                "This device can't decode {} × {} at {fps:.0} fps fast enough.",
                format.width, format.height
            );
            warn!(decoder = ?self.hardware_name(), %reason, "decoder too slow");
            return Err(VideoError::Unsupported(reason));
        }
        Ok(out)
    }

    fn on_failure(&mut self, err: &VideoError) {
        self.need_keyframe = true;
        if let VideoError::Unsupported(reason) = err {
            self.refusal = Some(Refusal {
                sps: self.sps.clone(),
                reason: reason.clone(),
                hardware_busy: self.hardware_busy,
            });
        }
        // MediaCodec can't be trusted after an error. FFmpeg recovers with a flush.
        if !matches!(&self.backend, Some(Backend::Ffmpeg(..)))
            || matches!(err, VideoError::Unsupported(_))
        {
            self.close();
        }
    }

    fn close(&mut self) {
        self.backend = None;
        self.need_keyframe = true;
        self.keep_up = KeepUp::default();
        slots().release(self.slot);
    }

    fn track_time(&mut self, timestamp_us: u64) {
        if let Some(gap) = self
            .last_timestamp_us
            .and_then(|last| timestamp_us.checked_sub(last))
            .filter(|gap| (2_000..=200_000).contains(gap))
        {
            let gap = Duration::from_micros(gap);
            self.interval = if self.interval_known {
                (self.interval * 7 + gap) / 8
            } else {
                gap
            };
            self.interval_known = true;
        }
        self.last_timestamp_us = Some(timestamp_us);
    }

    fn limit(&self) -> usize {
        self.limit.min(KNOWN_LIMIT.load(Ordering::Relaxed))
    }

    /// Let go of the hardware when a share the user looks at more closely needs it.
    fn give_way(&mut self, target: &DecodeTarget) {
        let on_hardware = matches!(&self.backend, Some(Backend::MediaCodec(s))
            if s.acceleration != Acceleration::Software);
        // Decoders without hardware report their size too, or nobody would make room for them.
        let entitled = slots().entitled(self.slot, shown_area(target), self.limit());
        if on_hardware && !entitled {
            info!("giving the hardware decoder to a larger share");
            self.close();
        }
    }

    /// Make sure a decoder for these parameter sets is open.
    fn prepare(
        &mut self,
        sps: Vec<u8>,
        pps: Vec<u8>,
        target: &DecodeTarget,
    ) -> Result<(), VideoError> {
        let same_stream = |known: &[u8]| known == sps.as_slice();
        let could_use_hardware = |busy: bool| {
            let mut slots = slots();
            busy && slots.held() < self.limit()
                && slots.entitled(self.slot, shown_area(target), self.limit())
        };
        if let Some(refusal) = &self.refusal
            && same_stream(&refusal.sps)
            && !could_use_hardware(refusal.hardware_busy)
        {
            return Ok(());
        }
        let keep = match &self.backend {
            Some(Backend::MediaCodec(s)) => same_stream(&s.params.0) && s.params.1 == pps,
            Some(Backend::Ffmpeg(_, format)) => SpsInfo::parse(&sps).as_ref() == Some(format),
            None => false,
        };
        if keep && !could_use_hardware(self.hardware_busy) {
            return Ok(());
        }
        self.refusal = None;
        self.close();
        self.sps.clone_from(&sps);
        let format = SpsInfo::parse(&sps)
            .ok_or_else(|| VideoError::DecodeFailed("damaged stream parameters".into()))?;
        match self.open_backend(format, (sps.clone(), pps), target) {
            Ok(backend) => {
                self.backend = Some(backend);
                info!(
                    decoder = ?self.hardware_name(),
                    width = format.width,
                    height = format.height,
                    "opened H.264 decoder"
                );
                Ok(())
            }
            Err(VideoError::Unsupported(reason)) => {
                self.refusal = Some(Refusal {
                    sps,
                    reason,
                    hardware_busy: self.hardware_busy,
                });
                Ok(())
            }
            Err(err) => Err(err),
        }
    }

    fn open_backend(
        &mut self,
        format: SpsInfo,
        params: (Vec<u8>, Vec<u8>),
        target: &DecodeTarget,
    ) -> Result<Backend, VideoError> {
        let fps = self
            .interval_known
            .then(|| 1.0 / self.interval.as_secs_f32());
        let mut unsupported = None;
        let candidates: Vec<Option<CodecInfo>> =
            match catalog::query(false, format.width, format.height) {
                None => vec![None],
                Some(list) => match catalog::choose_decoders(list, &format, fps) {
                    Ok(list) => list.into_iter().map(Some).collect(),
                    Err(reason) => {
                        unsupported = Some(reason);
                        Vec::new()
                    }
                },
            };
        self.hardware_busy = false;
        let mut last_error = None;
        for info in &candidates {
            if info.as_ref().is_some_and(|i| self.broken.contains(&i.name)) {
                continue;
            }
            let software = info
                .as_ref()
                .is_some_and(|i| i.acceleration == Acceleration::Software);
            if !software {
                if !self.prefer_hardware {
                    continue;
                }
                self.limit = info.as_ref().map_or(usize::MAX, |i| i.max_instances.max(1));
                if !slots().take(self.slot, shown_area(target), self.limit()) {
                    self.hardware_busy = true;
                    continue;
                }
            }
            match Session::open(info.as_ref(), format, params.clone(), fps, target.allow_gpu) {
                Ok(session) => {
                    if software {
                        slots().release(self.slot);
                    }
                    self.hardware_busy &= software;
                    return Ok(Backend::MediaCodec(Box::new(session)));
                }
                Err((err, no_session_left)) => {
                    warn!(error = %err, "cannot open H.264 decoder");
                    if no_session_left && !software {
                        let others = slots().held().saturating_sub(1).max(1);
                        KNOWN_LIMIT.fetch_min(others, Ordering::Relaxed);
                        self.hardware_busy = true;
                    } else if let Some(info) = info {
                        self.broken.push(info.name.clone());
                    }
                    last_error = Some(err);
                }
            }
        }
        slots().release(self.slot);
        match imp::H264Decoder::open(false) {
            Ok(decoder) => Ok(Backend::Ffmpeg(Box::new(decoder), format)),
            Err(err) => Err(match unsupported {
                Some(reason) => VideoError::Unsupported(reason),
                None => last_error.unwrap_or(err),
            }),
        }
    }
}

/// Larger pictures come first when decoders are scarce.
fn shown_area(target: &DecodeTarget) -> u32 {
    u32::from(target.max_width) * u32::from(target.max_height)
}
