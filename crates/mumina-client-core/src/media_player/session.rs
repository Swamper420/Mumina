//! One player: its dedicated decode thread, A/V clock, and paced picture queue.

use std::collections::VecDeque;
use std::io::{Read, Seek};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use mumina_audio::{DeviceChoice, MediaAudioOutput, MediaAudioShared, StereoResampler};
use mumina_video::{
    DecodeTarget, DecodedPixelFormat, GpuSurface, MediaDecoder, MediaDecoderConfig, MediaItem,
};

use super::{
    MediaFrame, MediaFramePull, MediaPlayerCommand, MediaPlayerInfo, MediaPlayerOptions,
    MediaPlayerStatus,
};
use crate::ClientError;

/// Decoded pictures buffered ahead of the playhead in steady state.
const MAX_QUEUED_FRAMES: usize = 8;
/// Containers may interleave a second or more of video before the matching audio. While the
/// audio ring runs low the picture queue may grow up to these hard caps to reach it.
const HARD_MAX_FRAMES: usize = 240;
const HARD_MAX_BYTES: usize = 128 * 1024 * 1024;
/// Below this much queued audio, decoding pushes ahead to find more.
const AUDIO_LOW_MS: u64 = 300;
/// Decode-thread wait when there is nothing to do (woken early by pulls and commands).
const IDLE_WAIT: Duration = Duration::from_millis(5);
/// A player nobody has polled for this long (UI reloaded/crashed) shuts itself down.
const ABANDON_AFTER: Duration = Duration::from_secs(30);
/// Video frames this far before a seek target are decoded but not shown.
/// How long after losing the sound device to look for another one.
const REOPEN_AUDIO_AFTER: Duration = Duration::from_secs(1);
const SEEK_SLACK_MS: i64 = 40;
/// Sound (stereo samples) a paused player reads past on the way to its first picture: 20 s.
const MAX_WAITING_SAMPLES: usize = 48_000 * 2 * 20;

/// Master clock: audio frames actually played when audio drives playback, else a wall clock.
struct PlaybackClock {
    audio: Option<Arc<MediaAudioShared>>,
    audio_rate: u32,
    audio_active: bool,
    audio_base_ms: i64,
    audio_base_frames: u64,
    audio_pushed_frames: u64,
    wall_base_ms: i64,
    /// `Some` while the wall clock runs.
    wall_anchor: Option<Instant>,
    /// Frozen at the start/seek point until the first audio or picture is ready.
    preroll: bool,
}

impl PlaybackClock {
    fn new(audio: Option<Arc<MediaAudioShared>>, audio_rate: u32) -> Self {
        Self {
            audio,
            audio_rate: audio_rate.max(1),
            audio_active: false,
            audio_base_ms: 0,
            audio_base_frames: 0,
            audio_pushed_frames: 0,
            wall_base_ms: 0,
            wall_anchor: None,
            preroll: true,
        }
    }

    fn position_ms(&self) -> i64 {
        if self.audio_active
            && let Some(audio) = &self.audio
        {
            let played = audio.played_frames().saturating_sub(self.audio_base_frames);
            let elapsed = played.saturating_mul(1000) / u64::from(self.audio_rate);
            return self.audio_base_ms + i64::try_from(elapsed).unwrap_or(i64::MAX / 2);
        }
        let running = self
            .wall_anchor
            .map_or(0, |t| i64::try_from(t.elapsed().as_millis()).unwrap_or(0));
        self.wall_base_ms + running
    }

    fn audio_queued_ms(&self) -> u64 {
        self.audio.as_ref().map_or(0, |a| {
            self.audio_pushed_frames.saturating_sub(a.played_frames()) * 1000
                / u64::from(self.audio_rate)
        })
    }

    fn audio_drained(&self) -> bool {
        self.audio
            .as_ref()
            .is_none_or(|a| a.played_frames() >= self.audio_pushed_frames)
    }

    fn switch_to_wall(&mut self, running: bool) {
        let pos = self.position_ms();
        self.audio_active = false;
        self.preroll = false;
        self.wall_base_ms = pos;
        self.wall_anchor = running.then(Instant::now);
    }

    fn pause(&mut self) {
        if !self.audio_active {
            self.wall_base_ms = self.position_ms();
            self.wall_anchor = None;
        }
        if let Some(a) = &self.audio {
            a.set_paused(true);
        }
    }

    fn resume(&mut self) {
        if !self.audio_active && !self.preroll && self.wall_anchor.is_none() {
            self.wall_anchor = Some(Instant::now());
        }
        if let Some(a) = &self.audio {
            a.set_paused(false);
        }
    }

    /// Restart at `ms` (open/seek) with a fresh audio output (or none).
    fn reset(&mut self, ms: i64, audio: Option<Arc<MediaAudioShared>>) {
        let rate = self.audio_rate;
        *self = Self::new(audio, rate);
        self.wall_base_ms = ms;
        self.audio_base_ms = ms;
    }

    /// Account for `frames` stereo frames starting at `pts_ms` entering the output ring.
    fn on_audio_queued(&mut self, pts_ms: i64, frames: u64, running: bool) {
        if self.audio_drained() {
            // Start, seek, or a gap in the audio track: re-anchor the clock on this chunk.
            self.audio_active = true;
            self.preroll = false;
            self.wall_anchor = None;
            self.audio_base_ms = pts_ms;
            self.audio_base_frames = self.audio_pushed_frames;
            if let Some(a) = &self.audio {
                a.set_paused(!running);
            }
        }
        self.audio_pushed_frames += frames;
    }

    /// First picture is ready and there is no audio clock: start the wall clock.
    fn on_first_picture(&mut self, running: bool) {
        if self.preroll && self.audio.is_none() {
            self.preroll = false;
            self.wall_anchor = running.then(Instant::now);
        }
    }
}

struct QueuedFrame {
    format: DecodedPixelFormat,
    surface: Option<GpuSurface>,
    pts_ms: i64,
    width: u16,
    height: u16,
    data: Vec<u8>,
}

pub(super) struct PlayerState {
    frames: VecDeque<QueuedFrame>,
    next_counter: u64,
    /// Show the next picture regardless of the clock (after open/seek, also when paused).
    show_next: bool,
    commands: VecDeque<MediaPlayerCommand>,
    closed: bool,
    playing: bool,
    ended: bool,
    decoder_eof: bool,
    error: Option<String>,
    audio_error: Option<String>,
    clock: PlaybackClock,
    duration_ms: Option<u64>,
    volume: f32,
    last_touch: Instant,
}

pub(super) struct PlayerShared {
    player_id: u32,
    pending_target: Mutex<Option<DecodeTarget>>,
    cancel: Option<Arc<AtomicBool>>,
    state: Mutex<PlayerState>,
    // Independent of the decoder lock, which may be busy seeking a remote file.
    pending_output: Mutex<Option<(Option<DeviceChoice>, u16)>>,
    cond: Condvar,
}

impl PlayerShared {
    fn lock(&self) -> MutexGuard<'_, PlayerState> {
        // A panic on the decode thread must not take the UI down with it.
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn is_closed(&self) -> bool {
        self.lock().closed
    }

    pub(super) fn close(&self) {
        if let Some(cancel) = &self.cancel {
            cancel.store(true, Ordering::Relaxed);
        }
        let mut state = self.lock();
        state.closed = true;
        state.frames.clear();
        self.cond.notify_all();
    }

    pub(super) fn set_target(&self, target: DecodeTarget) {
        *self
            .pending_target
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(target);
        self.cond.notify_all();
    }

    pub(super) fn change_output(&self, device: Option<DeviceChoice>, buffer_ms: u16) {
        *self
            .pending_output
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((device, buffer_ms));
        self.cond.notify_all();
    }

    pub(super) fn command(&self, command: MediaPlayerCommand) {
        let mut st = self.lock();
        st.last_touch = Instant::now();
        // Latest seek/volume wins; keep play/pause order.
        if matches!(command, MediaPlayerCommand::Seek { .. }) {
            st.frames.clear();
            st.commands
                .retain(|c| !matches!(c, MediaPlayerCommand::Seek { .. }));
        }
        st.commands.push_back(command);
        // Reflect the intent immediately so the UI's next status poll is consistent.
        match command {
            MediaPlayerCommand::Play => st.playing = true,
            MediaPlayerCommand::Pause => st.playing = false,
            MediaPlayerCommand::SetVolume { volume } => st.volume = volume.clamp(0.0, 2.0),
            MediaPlayerCommand::Seek { .. } => {}
        }
        drop(st);
        self.cond.notify_all();
    }

    pub(super) fn status(&self) -> MediaPlayerStatus {
        let mut st = self.lock();
        st.last_touch = Instant::now();
        let mut position = u64::try_from(st.clock.position_ms().max(0)).unwrap_or(0);
        if let Some(d) = st.duration_ms {
            position = position.min(d);
        }
        if st.ended {
            position = st.duration_ms.unwrap_or(position);
        }
        MediaPlayerStatus {
            player_id: self.player_id,
            position_ms: position,
            duration_ms: st.duration_ms,
            playing: st.playing && !st.ended,
            ended: st.ended,
            volume: st.volume,
            error: st.error.clone(),
            audio_error: st.audio_error.clone(),
        }
    }

    pub(super) fn pull(&self, after: u64, timeout: Duration) -> MediaFramePull {
        let deadline = Instant::now() + timeout;
        let mut st = self.lock();
        st.last_touch = Instant::now();
        loop {
            if st.closed {
                return MediaFramePull::Gone;
            }
            let pos = st.clock.position_ms();
            if st.playing {
                // Drop pictures whose successor is already due (decoder or UI fell behind).
                while st.frames.len() >= 2 && st.frames[1].pts_ms <= pos {
                    st.frames.pop_front();
                }
            }
            let due = st
                .frames
                .front()
                .map(|f| st.show_next || (st.playing && f.pts_ms <= pos));
            if due == Some(true)
                && st.next_counter > after
                && let Some(f) = st.frames.pop_front()
            {
                st.show_next = false;
                let counter = st.next_counter;
                st.next_counter += 1;
                drop(st);
                self.cond.notify_all();
                return MediaFramePull::Frame(MediaFrame {
                    counter,
                    pts_ms: u64::try_from(f.pts_ms.max(0)).unwrap_or(0),
                    width: f.width,
                    height: f.height,
                    surface: f.surface,
                    format: f.format,
                    data: f.data,
                });
            }
            let now = Instant::now();
            if now >= deadline {
                return MediaFramePull::Empty;
            }
            let mut wait = deadline - now;
            if st.playing
                && let Some(f) = st.frames.front()
            {
                let until_due = u64::try_from((f.pts_ms - pos).max(1)).unwrap_or(1);
                wait = wait.min(Duration::from_millis(until_due));
            }
            st = self
                .cond
                .wait_timeout(st, wait)
                .map(|(g, _)| g)
                .unwrap_or_else(|e| e.into_inner().0);
        }
    }
}

type OpenReply = Result<MediaPlayerInfo, ClientError>;

/// Start the decode thread from an in-memory buffer and wait until the media is probed.
pub(super) fn spawn_bytes(
    player_id: u32,
    bytes: Vec<u8>,
    config: MediaDecoderConfig,
    options: &MediaPlayerOptions,
) -> Result<(Arc<PlayerShared>, MediaPlayerInfo), ClientError> {
    spawn_with(player_id, None, config, options, move |cfg| {
        MediaDecoder::open(bytes, cfg).map_err(|e| ClientError::Video(e.into()))
    })
}

/// Start the decode thread from a seekable reader and wait until the media is probed.
pub(super) fn spawn_reader<R: Read + Seek + Send + 'static>(
    player_id: u32,
    reader: R,
    size: u64,
    cancel: Option<Arc<AtomicBool>>,
    config: MediaDecoderConfig,
    options: &MediaPlayerOptions,
) -> Result<(Arc<PlayerShared>, MediaPlayerInfo), ClientError> {
    spawn_with(player_id, cancel, config, options, move |cfg| {
        MediaDecoder::open_reader(reader, size, cfg).map_err(|e| ClientError::Video(e.into()))
    })
}

fn spawn_with<F>(
    player_id: u32,
    cancel: Option<Arc<AtomicBool>>,
    config: MediaDecoderConfig,
    options: &MediaPlayerOptions,
    open_decoder: F,
) -> Result<(Arc<PlayerShared>, MediaPlayerInfo), ClientError>
where
    F: FnOnce(&MediaDecoderConfig) -> Result<(MediaDecoder, mumina_video::MediaInfo), ClientError>
        + Send
        + 'static,
{
    let shared = Arc::new(PlayerShared {
        player_id,
        pending_target: Mutex::default(),
        cancel,
        pending_output: Mutex::default(),
        state: Mutex::new(PlayerState {
            frames: VecDeque::with_capacity(MAX_QUEUED_FRAMES),
            next_counter: 1,
            show_next: true,
            commands: VecDeque::new(),
            closed: false,
            playing: options.autoplay,
            ended: false,
            decoder_eof: false,
            error: None,
            audio_error: None,
            clock: PlaybackClock::new(None, 48_000),
            duration_ms: None,
            volume: options.volume.clamp(0.0, 2.0),
            last_touch: Instant::now(),
        }),
        cond: Condvar::new(),
    });
    let (reply_tx, reply_rx) = mpsc::sync_channel::<OpenReply>(1);
    let thread_shared = Arc::clone(&shared);
    let options = options.clone();
    thread::Builder::new()
        .name(format!("mumina-media-{player_id}"))
        .spawn(move || run(&thread_shared, open_decoder, config, &options, &reply_tx))
        .map_err(ClientError::Io)?;
    let info = reply_rx
        .recv()
        .map_err(|_| ClientError::MediaError("media player thread exited".into()))??;
    Ok((shared, info))
}

struct AudioSink {
    output: MediaAudioOutput,
    resampler: StereoResampler,
    pending: Vec<f32>,
    pending_pts_ms: i64,
}

struct Decoding {
    decoder: MediaDecoder,
    has_video: bool,
    audio: Option<AudioSink>,
    decoded_rate: Option<u32>,
    device: Option<DeviceChoice>,
    buffer_ms: u16,
    /// Output earlier than these (after a seek) is decoded but discarded.
    drop_video_before_ms: Option<i64>,
    drop_audio_before_ms: Option<i64>,
    /// Audio never arrived within the hard queue caps: stop pushing ahead for it.
    audio_gave_up: bool,
    /// The device was lost: try to open one again then.
    reopen_audio_at: Option<Instant>,
}

fn open_audio(device: Option<&DeviceChoice>, buffer_ms: u16) -> Result<MediaAudioOutput, String> {
    MediaAudioOutput::open(device, buffer_ms).map_err(|e| e.to_string())
}

fn run<F>(
    shared: &Arc<PlayerShared>,
    open_decoder: F,
    mut config: MediaDecoderConfig,
    options: &MediaPlayerOptions,
    reply: &mpsc::SyncSender<OpenReply>,
) where
    F: FnOnce(&MediaDecoderConfig) -> Result<(MediaDecoder, mumina_video::MediaInfo), ClientError>,
{
    let (mut audio_out, mut audio_error) = if options.audio {
        match open_audio(options.output_device.as_ref(), options.audio_buffer_ms) {
            Ok(out) => (Some(out), None),
            Err(e) => (None, Some(e)),
        }
    } else {
        (None, None)
    };
    // The decoder rate is fixed for the lifetime of the media. A replacement
    // output can have a different rate, or become available after an error.
    config.audio_rate = options.audio.then(|| {
        audio_out
            .as_ref()
            .map_or(48_000, MediaAudioOutput::sample_rate)
    });
    let (decoder, media) = match open_decoder(&config) {
        Ok(v) => v,
        Err(e) => {
            shared.close();
            let _ = reply.send(Err(e));
            return;
        }
    };
    if !media.has_audio {
        audio_out = None; // nothing to play; keep the device free
        audio_error = None;
    }
    let audio_rate = audio_out
        .as_ref()
        .map_or(48_000, MediaAudioOutput::sample_rate);
    let audio_device = audio_out.as_ref().map(|o| o.device_name().to_string());
    if let Some(out) = &audio_out {
        out.shared().set_volume(options.volume);
    }
    {
        let mut st = shared.lock();
        st.duration_ms = media.duration_ms;
        st.audio_error.clone_from(&audio_error);
        st.clock = PlaybackClock::new(audio_out.as_ref().map(MediaAudioOutput::shared), audio_rate);
    }
    let info = MediaPlayerInfo {
        player_id: shared.player_id,
        duration_ms: media.duration_ms,
        has_video: media.has_video,
        has_audio: media.has_audio,
        width: media.width,
        height: media.height,
        hardware_decoder: media.hardware_decoder,
        video_codec: media.video_codec,
        audio_codec: media.audio_codec,
        audio_device,
        audio_error,
    };
    if reply.send(Ok(info)).is_err() {
        return;
    }
    let mut dec = Decoding {
        decoder,
        has_video: media.has_video,
        audio: audio_out.map(|output| AudioSink {
            resampler: StereoResampler::new(audio_rate, output.sample_rate()),
            output,
            pending: Vec::new(),
            pending_pts_ms: 0,
        }),
        decoded_rate: config.audio_rate.filter(|_| media.has_audio),
        device: options.output_device.clone(),
        buffer_ms: options.audio_buffer_ms,
        drop_video_before_ms: None,
        drop_audio_before_ms: None,
        audio_gave_up: false,
        reopen_audio_at: None,
    };
    decode_loop(shared, &mut dec);
    shared.close();
}

fn decode_loop(shared: &PlayerShared, dec: &mut Decoding) {
    let mut requested = None;
    let mut applied = None;
    loop {
        let mut st = shared.lock();
        if st.closed || st.last_touch.elapsed() > ABANDON_AFTER {
            st.closed = true;
            return;
        }
        if let Some(target) = shared
            .pending_target
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            requested = Some(target);
        }
        let output = shared
            .pending_output
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some((device, buffer_ms)) = output
            && dec.decoded_rate.is_some()
            && (device != dec.device || buffer_ms != dec.buffer_ms)
        {
            dec.device = device;
            dec.buffer_ms = buffer_ms;
            st.audio_error = None;
            if !st.ended
                && !st
                    .commands
                    .iter()
                    .any(|cmd| matches!(cmd, MediaPlayerCommand::Seek { .. }))
            {
                // Refill from the actual playhead, not the decoder's read-ahead
                // position. Keep pause, volume and the existing player ID.
                let position = st.clock.position_ms().max(0);
                seek(&mut st, dec, position);
            }
        }
        while let Some(cmd) = st.commands.pop_front() {
            apply_command(&mut st, dec, cmd);
        }
        if st.playing && dec.reopen_audio_at.is_some_and(|at| Instant::now() >= at) {
            dec.reopen_audio_at = None;
            // Only disturb the picture when there is a device to go on with.
            if open_audio(dec.device.as_ref(), dec.buffer_ms).is_ok() {
                let position = st.clock.position_ms().max(0);
                seek(&mut st, dec, position);
            }
            if dec.audio.is_none() {
                dec.reopen_audio_at = Some(Instant::now() + REOPEN_AUDIO_AFTER);
            }
        }
        let playing = st.playing;
        if let Some(sink) = &mut dec.audio {
            if sink.output.shared().has_failed() {
                st.audio_error = Some("audio output device stopped".into());
                st.clock.switch_to_wall(playing);
                st.clock.audio = None;
                dec.audio = None;
                dec.reopen_audio_at = Some(Instant::now() + REOPEN_AUDIO_AFTER);
            } else {
                flush_pending_audio(&mut st, sink, playing);
            }
        }
        // Paused, the device takes no sound. There must be a picture all the same.
        let needs_picture = dec.has_video && !playing && st.show_next && st.frames.is_empty();
        let waiting = if needs_picture {
            MAX_WAITING_SAMPLES
        } else {
            0
        };
        let audio_blocked = dec
            .audio
            .as_ref()
            .is_some_and(|s| s.pending.len() > waiting);
        let queued_bytes: usize = st.frames.iter().map(|f| f.data.len()).sum();
        let surfaces_full = st.frames.iter().filter(|f| f.surface.is_some()).count() >= 4;
        let hard_full = st.frames.len() >= HARD_MAX_FRAMES || queued_bytes >= HARD_MAX_BYTES;
        let audio_low =
            dec.audio.is_some() && !dec.audio_gave_up && st.clock.audio_queued_ms() < AUDIO_LOW_MS;
        let video_full = if audio_low {
            hard_full
        } else {
            surfaces_full || hard_full || st.frames.len() >= MAX_QUEUED_FRAMES
        };
        // Audio is missing or ended while pictures wait: let the wall clock take over.
        if audio_low && hard_full && (st.clock.audio_active || st.clock.preroll) {
            dec.audio_gave_up = true;
            st.clock.switch_to_wall(playing);
        }
        if st.clock.audio_active && st.decoder_eof && st.clock.audio_drained() {
            st.clock.switch_to_wall(playing);
        }
        if st.decoder_eof
            && !st.ended
            && st.frames.is_empty()
            && (!st.clock.audio_active || st.clock.audio_drained())
        {
            st.ended = true;
            st.playing = false;
            st.clock.pause();
        }
        if st.decoder_eof || video_full || audio_blocked {
            let _ = shared.cond.wait_timeout(st, IDLE_WAIT);
            continue;
        }
        drop(st);

        // Interleaved files may need more read-ahead to find audio. Download
        // those extra pictures instead of pinning the decoder's entire pool.
        if let Some(mut target) = requested {
            target.allow_gpu &= !surfaces_full;
            if applied != Some(target) {
                dec.decoder.set_target(target);
                applied = Some(target);
            }
        }
        let produced = decode_one(shared, dec);
        if produced {
            shared.cond.notify_all();
        }
    }
}

fn apply_command(st: &mut PlayerState, dec: &mut Decoding, cmd: MediaPlayerCommand) {
    match cmd {
        MediaPlayerCommand::Play => {
            st.playing = true;
            if st.ended {
                seek(st, dec, 0);
            }
            st.clock.resume();
        }
        MediaPlayerCommand::Pause => {
            st.playing = false;
            st.clock.pause();
        }
        MediaPlayerCommand::Seek { position_ms } => {
            let target = st.duration_ms.map_or(position_ms, |d| position_ms.min(d));
            seek(st, dec, i64::try_from(target).unwrap_or(0));
        }
        MediaPlayerCommand::SetVolume { volume } => {
            st.volume = volume.clamp(0.0, 2.0);
            if let Some(sink) = &dec.audio {
                sink.output.shared().set_volume(st.volume);
            }
        }
    }
}

fn seek(st: &mut PlayerState, dec: &mut Decoding, ms: i64) {
    if let Err(e) = dec.decoder.seek(u64::try_from(ms).unwrap_or(0)) {
        st.error = Some(e.to_string());
        return;
    }
    st.frames.clear();
    st.show_next = true;
    st.ended = false;
    st.decoder_eof = false;
    dec.drop_video_before_ms = Some(ms);
    dec.drop_audio_before_ms = Some(ms);
    dec.audio_gave_up = false;
    // The output ring cannot be flushed from the producer side: reopen the stream instead.
    if let Some(rate) = dec.decoded_rate {
        dec.audio = None;
        match open_audio(dec.device.as_ref(), dec.buffer_ms) {
            Ok(output) => {
                output.shared().set_volume(st.volume);
                st.audio_error = None;
                st.clock.audio_rate = output.sample_rate();
                dec.audio = Some(AudioSink {
                    resampler: StereoResampler::new(rate, output.sample_rate()),
                    output,
                    pending: Vec::new(),
                    pending_pts_ms: 0,
                });
            }
            Err(e) => st.audio_error = Some(e),
        }
    }
    let audio = dec.audio.as_ref().map(|s| s.output.shared());
    st.clock.reset(ms, audio);
    if !st.playing {
        st.clock.pause();
    }
}

fn flush_pending_audio(st: &mut PlayerState, sink: &mut AudioSink, playing: bool) {
    if sink.pending.is_empty() {
        return;
    }
    let pushed = sink.output.push(&sink.pending);
    if pushed == 0 {
        return;
    }
    let frames = (pushed / 2) as u64;
    st.clock
        .on_audio_queued(sink.pending_pts_ms, frames, playing);
    let rate = i64::from(sink.output.sample_rate().max(1));
    sink.pending_pts_ms += i64::try_from(frames).unwrap_or(0) * 1000 / rate;
    sink.pending.drain(..pushed);
}

/// Decode one item outside the state lock. Returns true when a picture was queued.
fn decode_one(shared: &PlayerShared, dec: &mut Decoding) -> bool {
    let item = dec.decoder.next_item();
    let mut st = shared.lock();
    match item {
        Ok(MediaItem::Video {
            pts_ms,
            width,
            height,
            format,
            surface,
            data,
        }) => {
            if dec
                .drop_video_before_ms
                .is_some_and(|t| pts_ms + SEEK_SLACK_MS < t)
            {
                return false;
            }
            dec.drop_video_before_ms = None;
            st.frames.push_back(QueuedFrame {
                pts_ms,
                width,
                height,
                surface,
                format,
                data: data.to_vec(),
            });
            let playing = st.playing;
            st.clock.on_first_picture(playing);
            true
        }
        Ok(MediaItem::Audio { pts_ms, samples }) => {
            let Some(sink) = &mut dec.audio else {
                return false;
            };
            let rate = i64::from(dec.decoded_rate.unwrap_or(48_000));
            let mut start = 0usize;
            let mut pts = pts_ms;
            if let Some(t) = dec.drop_audio_before_ms {
                let frames = (samples.len() / 2) as i64;
                if pts_ms + frames * 1000 / rate <= t {
                    return false; // entirely before the seek target
                }
                if pts_ms < t {
                    let skip = usize::try_from((t - pts_ms) * rate / 1000).unwrap_or(0);
                    start = (skip * 2).min(samples.len());
                    pts = t;
                }
            }
            dec.drop_audio_before_ms = None;
            dec.audio_gave_up = false;
            if sink.pending.is_empty() {
                sink.pending_pts_ms = pts;
            }
            sink.resampler.process(&samples[start..], &mut sink.pending);
            let playing = st.playing;
            flush_pending_audio(&mut st, sink, playing);
            false
        }
        Ok(MediaItem::End) => {
            st.decoder_eof = true;
            false
        }
        Err(e) => {
            st.error = Some(e.to_string());
            st.decoder_eof = true;
            false
        }
    }
}
