//! One running MediaCodec decoder: a stream format, a codec and the buffers it renders into.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use ndk::media::media_format::MediaFormat;
use tracing::debug;

use super::catalog::{Acceleration, CodecInfo, MIME};
use super::codec::{Codec, CodecError, Dequeued};
use super::frame::Output;
use super::health::{Heat, Pacer};
use super::thermal;
use crate::VideoError;
use crate::hw::{DecodeTarget, DecodedPicture};
use crate::sps::SpsInfo;

/// Longest wait for the decoder to take more input before it counts as hung.
const INPUT_TIMEOUT: Duration = Duration::from_secs(1);
/// Rendering hands the picture over at once, apart from a thread switch.
const HANDOVER: Duration = Duration::from_millis(8);
/// Pictures a decoder keeps back for good stop counting as pending after this.
const PENDING_FOR: Duration = Duration::from_millis(500);

pub struct Session {
    // The codec goes first: it renders into `output` until it is stopped.
    codec: Codec,
    output: Output,
    pub format: SpsInfo,
    /// SPS and PPS it was configured with.
    pub params: (Vec<u8>, Vec<u8>),
    name: String,
    pub acceleration: Acceleration,
    /// Access units in the decoder: presentation time and when they went in.
    queued: VecDeque<(u64, Instant)>,
    last_queued: Instant,
    /// A picture was rendered but hasn't shown up yet.
    awaiting_picture: bool,
    pacer: Pacer,
    heat: Heat,
}

impl From<CodecError> for VideoError {
    fn from(err: CodecError) -> Self {
        Self::DecodeFailed(err.to_string())
    }
}

fn annexb(unit: &[u8]) -> Vec<u8> {
    let mut out = vec![0, 0, 0, 1];
    out.extend_from_slice(unit);
    out
}

impl Session {
    pub fn open(
        info: Option<&CodecInfo>,
        format: SpsInfo,
        params: (Vec<u8>, Vec<u8>),
        fps: Option<f32>,
        gpu: bool,
    ) -> Result<Self, (VideoError, bool)> {
        let plain = |e: VideoError| (e, false);
        let failed = |e: CodecError| {
            let what = VideoError::CodecUnavailable(format!(
                "{}: {e}",
                info.map_or("H.264 decoder", |i| i.name.as_str())
            ));
            (what, e.is_resource_limit())
        };
        let output = Output::new(&format, gpu).map_err(plain)?;
        let window = output.window().map_err(plain)?;
        let mut codec = Codec::create(info.map(|i| i.name.as_str()), false).map_err(failed)?;
        let mut config = MediaFormat::new();
        config.set_str("mime", MIME);
        config.set_i32("width", format.width.cast_signed());
        config.set_i32("height", format.height.cast_signed());
        config.set_buffer("csd-0", &annexb(&params.0));
        config.set_buffer("csd-1", &annexb(&params.1));
        // Keyframes compress to well below this. The wire allows up to 4 MiB.
        let pixels = format.width.saturating_mul(format.height);
        config.set_i32(
            "max-input-size",
            pixels.clamp(512 << 10, 4 << 20).cast_signed(),
        );
        config.set_i32("priority", 0); // real time
        if let Some(fps) = fps {
            config.set_i32("frame-rate", fps.round() as i32);
        }
        // Android 11 and newer. Unknown keys would be ignored, unsupported ones may fail.
        if info.is_some_and(|i| i.low_latency) {
            config.set_i32("low-latency", 1);
        }
        codec.start(&config, Some(&window), false).map_err(failed)?;
        Ok(Self {
            codec,
            output,
            format,
            params,
            name: info.map_or_else(|| "MediaCodec".into(), |i| i.name.clone()),
            acceleration: info.map_or(Acceleration::Unverified, |i| i.acceleration),
            queued: VecDeque::new(),
            last_queued: Instant::now(),
            awaiting_picture: false,
            pacer: Pacer::default(),
            heat: Heat::Normal,
        })
    }

    /// The real codec, for diagnostics.
    pub fn label(&self) -> String {
        let kind = match self.acceleration {
            Acceleration::Hardware => "",
            Acceleration::Unverified => " (acceleration not verified)",
            Acceleration::Software => " (software)",
        };
        let heat = self.heat.max_fps().map_or_else(String::new, |fps| {
            format!(", phone is hot: at most {fps} fps shown")
        });
        format!("{}{kind}{heat}", self.name)
    }

    /// Render into GPU buffers or CPU pictures from now on.
    pub fn set_gpu(&mut self, gpu: bool) -> Result<(), VideoError> {
        if self.output.gpu == gpu {
            return Ok(());
        }
        let output = Output::new(&self.format, gpu)?;
        self.codec.set_surface(&output.window()?)?;
        self.output = output;
        self.awaiting_picture = false;
        Ok(())
    }

    pub fn has_pending(&self) -> bool {
        (self.awaiting_picture || !self.queued.is_empty())
            && self.last_queued.elapsed() < PENDING_FOR
    }

    /// Whether pictures take much longer than their `interval` to come out.
    pub fn is_behind(&self, interval: Duration) -> bool {
        self.queued
            .front()
            .is_some_and(|(_, since)| since.elapsed() > (interval * 8).max(PENDING_FOR / 2))
            && self.queued.len() > 2
    }

    pub fn flush(&mut self) -> Result<(), VideoError> {
        self.queued.clear();
        self.awaiting_picture = false;
        Ok(self.codec.flush()?)
    }

    /// Put one access unit in. Pictures that have to come out first to make room go to `out`.
    pub fn feed(
        &mut self,
        access_unit: &[u8],
        timestamp_us: u64,
        target: &DecodeTarget,
        out: &mut Vec<DecodedPicture>,
    ) -> Result<(), VideoError> {
        let started = Instant::now();
        let index = loop {
            if let Some(index) = self.codec.dequeue_input(Duration::from_millis(5))? {
                break index;
            }
            self.drain(Duration::ZERO, target, out)?;
            if started.elapsed() > INPUT_TIMEOUT {
                return Err(VideoError::DecodeFailed(format!(
                    "{} stopped taking video",
                    self.name
                )));
            }
        };
        let buffer = self.codec.input(index)?;
        let Some(room) = buffer.get_mut(..access_unit.len()) else {
            let have = buffer.len();
            self.codec.queue(index, 0, timestamp_us)?;
            return Err(VideoError::DecodeFailed(format!(
                "a {} byte frame doesn't fit the decoder's {have} byte buffer",
                access_unit.len()
            )));
        };
        room.copy_from_slice(access_unit);
        self.codec.queue(index, access_unit.len(), timestamp_us)?;
        self.last_queued = Instant::now();
        self.queued.push_back((timestamp_us, self.last_queued));
        Ok(())
    }

    /// Collect finished pictures, waiting up to `wait` for the first. Of several finished at once
    /// only the newest is shown.
    pub fn drain(
        &mut self,
        wait: Duration,
        target: &DecodeTarget,
        out: &mut Vec<DecodedPicture>,
    ) -> Result<(), VideoError> {
        let mut newest = None;
        let mut wait = wait;
        loop {
            match self.codec.dequeue_output(wait)? {
                Dequeued::Output(buffer) => {
                    wait = Duration::ZERO;
                    if let Some(stale) = newest.replace(buffer) {
                        self.codec.release(stale.index, false)?;
                    }
                    while self
                        .queued
                        .front()
                        .is_some_and(|(ts, _)| *ts <= buffer.timestamp_us)
                    {
                        self.queued.pop_front();
                    }
                }
                Dequeued::Changed => {}
                Dequeued::Nothing => break,
            }
        }
        if let Some(buffer) = newest {
            let heat = thermal::heat();
            if heat != self.heat {
                debug!(?heat, codec = %self.name, "thermal state changed");
                self.heat = heat;
            }
            let show = !buffer.is_empty()
                && self.pacer.admit(buffer.timestamp_us, heat.max_fps())
                && self.output.has_room();
            self.codec.release(buffer.index, show)?;
            self.awaiting_picture |= show;
        }
        if !self.awaiting_picture {
            return Ok(());
        }
        let deadline = Instant::now()
            + if newest.is_some() {
                HANDOVER
            } else {
                Duration::ZERO
            };
        loop {
            if let Some(picture) = self.output.take(&self.format, target)? {
                self.awaiting_picture = false;
                out.push(picture);
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Ok(());
            }
            std::thread::sleep(Duration::from_micros(500));
        }
    }
}
