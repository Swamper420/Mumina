use super::*;
/// Owns every receive sink and routes incoming frames to them.
pub struct VideoSinkHub {
    sinks: Mutex<HashMap<SessionId, Arc<VideoSink>>>,
    session: RwLock<Option<Arc<ClientSession>>>,
    prefer_hw_decode: AtomicBool,
    /// Set when the local preview decoder needs a keyframe from our own encoder.
    pub(crate) local_keyframe_wanted: AtomicBool,
    last_telemetry: Mutex<Instant>,
    /// Watched presenters' screen-share sound.
    pub audio: ShareAudioRx,
}

impl VideoSinkHub {
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            sinks: Mutex::new(HashMap::new()),
            session: RwLock::new(None),
            prefer_hw_decode: AtomicBool::new(true),
            local_keyframe_wanted: AtomicBool::new(false),
            last_telemetry: Mutex::new(Instant::now()),
            audio: ShareAudioRx::default(),
        })
    }

    fn sinks(&self) -> std::sync::MutexGuard<'_, HashMap<SessionId, Arc<VideoSink>>> {
        self.sinks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn with_session(&self, f: impl FnOnce(&ClientSession)) {
        if let Ok(guard) = self.session.read()
            && let Some(sess) = guard.as_ref()
        {
            f(sess);
        }
    }

    pub fn set_session(&self, session: Option<Arc<ClientSession>>) {
        if let Ok(mut guard) = self.session.write() {
            *guard = session;
        }
    }

    pub fn set_prefer_hardware_decode(&self, enabled: bool) {
        self.prefer_hw_decode.store(enabled, Ordering::Relaxed);
    }

    /// Create (or reset) the sink for a presenter we just subscribed to.
    pub fn open_sink(self: &Arc<Self>, presenter: SessionId, local: bool) {
        let sink = Arc::new(VideoSink::new(presenter, local, Arc::downgrade(self)));
        if let Some(old) = self.sinks().insert(presenter, sink) {
            old.close();
        }
    }

    pub fn close_sink(&self, presenter: SessionId) {
        if let Some(old) = self.sinks().remove(&presenter) {
            old.close();
        }
        self.audio.stop(presenter);
    }

    pub fn close_all(&self) {
        for (_, sink) in self.sinks().drain() {
            sink.close();
        }
        self.audio.stop_all();
    }

    #[must_use]
    pub fn has_sink(&self, presenter: SessionId) -> bool {
        self.sinks().contains_key(&presenter)
    }

    pub(super) fn get(&self, presenter: SessionId) -> Option<Arc<VideoSink>> {
        self.sinks().get(&presenter).cloned()
    }

    /// Route a frame received from the server. Frames for unwatched presenters are ignored.
    pub fn push_remote(&self, received: ReceivedVideoFrame) {
        if let Some(sink) = self.get(received.frame.sender_id)
            && !sink.local
        {
            sink.on_frame(received.stream_id, received.arrived, received.frame);
        }
    }

    /// Route a sound packet of a watched presenter to its player.
    pub fn push_remote_audio(&self, packet: VideoFrame) {
        if self.get(packet.sender_id).is_some_and(|sink| !sink.local) {
            self.audio
                .push(packet.sender_id, packet.timestamp_us, packet.payload);
        }
    }

    /// The UI put picture `counter` of `presenter` on the screen.
    pub fn report_presented(&self, presenter: SessionId, counter: u64) {
        if let Some(sink) = self.get(presenter) {
            let mut st = sink.lock();
            if counter > st.last_presented {
                st.last_presented = counter;
                st.presented += 1;
                let latest = st.latest.as_ref().filter(|shown| shown.counter == counter);
                if let Some(shown) = latest {
                    self.audio.on_picture(presenter, shown.timestamp_us);
                }
            }
        }
    }

    /// Route a locally encoded frame to our own preview sink (if open).
    pub fn push_local(&self, presenter: SessionId, frame: VideoFrame) {
        if let Some(sink) = self.get(presenter)
            && sink.local
        {
            sink.on_frame(0, Instant::now(), frame);
        }
    }

    /// Wait up to `timeout` for new video for `presenter` in the requested `mode`.
    pub async fn pull(
        &self,
        presenter: SessionId,
        mode: VideoPullMode,
        after_counter: u64,
        timeout: Duration,
    ) -> VideoPull {
        let Some(sink) = self.get(presenter) else {
            return VideoPull::Gone;
        };
        let prefer_hw = self.prefer_hw_decode.load(Ordering::Relaxed);
        sink.pull(mode, after_counter, timeout, prefer_hw).await
    }

    /// UI-reported decoder failure (e.g. WebCodecs error): request a fresh keyframe.
    pub fn request_keyframe(&self, presenter: SessionId) {
        if let Some(sink) = self.get(presenter) {
            let mut st = sink.lock();
            st.chain_ok = false;
            st.last_keyframe_request = None;
            st.last_pull = Some(Instant::now());
            sink.want_keyframe(&mut st);
        }
    }

    /// Per-stream statistics since the previous call.
    #[must_use]
    pub fn telemetry(&self) -> Vec<VideoStreamTelemetry> {
        let dt = {
            let mut last = self
                .last_telemetry
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let dt = last.elapsed().as_secs_f32();
            *last = Instant::now();
            dt
        };
        let sinks: Vec<_> = self.sinks().values().cloned().collect();
        let mut out: Vec<_> = sinks
            .iter()
            .map(|s| {
                let mut t = s.telemetry(dt);
                if let Some(stats) = self.audio.stats(s.presenter) {
                    t.audio_packets = stats.packets.load(Ordering::Relaxed);
                    t.audio_decoded = stats.decoded.load(Ordering::Relaxed);
                    t.audio_playing = stats.playing.load(Ordering::Relaxed);
                    t.audio_skew_ms = stats.clock.skew_ms();
                }
                t
            })
            .collect();
        out.sort_by_key(|t| t.presenter_session_id);
        out
    }
}
