use super::*;

impl Bot {
    // ---- voice & stereo music ---------------------------------------------------------------

    /// Configured audio transmission mode (`VoiceMono` or `MusicStereo`).
    #[must_use]
    pub const fn audio_mode(&self) -> BotAudioMode {
        self.audio_mode
    }

    /// Queue 48 kHz mono PCM to be spoken in the current voice channel, in real time, after
    /// anything already queued. Returns immediately.
    pub fn speak(&self, samples: Vec<f32>) {
        self.speaker.speak(samples);
    }

    /// Queue 48 kHz interleaved stereo PCM (`[L0, R0, L1, R1, ...]`) to be played in the current
    /// voice channel in real time. Returns immediately.
    ///
    /// When the bot was connected in [`BotAudioMode::MusicStereo`], full stereo separation is
    /// transmitted over Opus; in [`BotAudioMode::VoiceMono`], samples are downmixed to mono.
    pub fn speak_stereo(&self, interleaved_samples: Vec<f32>) {
        self.speaker.speak_stereo(interleaved_samples);
    }

    /// Decode an audio (or video) file and queue its sound. Returns the queued duration.
    /// Preserves stereo when connected in [`BotAudioMode::MusicStereo`].
    /// WAV always works; other formats need the bundled FFmpeg libraries.
    pub async fn play_audio_file(&self, path: &Path) -> Result<Duration, BotError> {
        let path = path.to_path_buf();
        match self.audio_mode {
            BotAudioMode::VoiceMono => {
                let samples =
                    tokio::task::spawn_blocking(move || audio_file::decode_audio_file(&path))
                        .await
                        .map_err(|e| BotError::Task(e.to_string()))??;
                let duration =
                    Duration::from_secs_f64(samples.len() as f64 / f64::from(BOT_SAMPLE_RATE_HZ));
                self.speak(samples);
                Ok(duration)
            }
            BotAudioMode::MusicStereo => {
                let samples = tokio::task::spawn_blocking(move || {
                    audio_file::decode_audio_file_stereo(&path)
                })
                .await
                .map_err(|e| BotError::Task(e.to_string()))??;
                let frames = samples.len() / 2;
                let duration =
                    Duration::from_secs_f64(frames as f64 / f64::from(BOT_SAMPLE_RATE_HZ));
                self.speak_stereo(samples);
                Ok(duration)
            }
        }
    }

    /// Start streaming a local audio (or video) file incrementally on the dedicated speaker thread.
    ///
    /// Replaces any currently playing track or queued speech. Emits [`BotEvent::TrackFinished`]
    /// when the file finishes naturally, or [`BotEvent::TrackError`] if opening/decoding fails.
    pub fn start_track(&self, track_id: u64, path: std::path::PathBuf) {
        self.speaker.play_track(track_id, path, 0.0);
    }

    /// Like [`Self::start_track`], applying a per-track loudness normalization offset in dB.
    pub fn start_track_with_gain(
        &self,
        track_id: u64,
        path: std::path::PathBuf,
        track_gain_db: f32,
    ) {
        self.speaker.play_track(track_id, path, track_gain_db);
    }

    /// Pause streaming/queued audio playback while keeping exact position for [`Self::resume_playback`].
    pub fn pause_playback(&self) {
        self.speaker.pause();
    }

    /// Resume paused playback smoothly.
    pub fn resume_playback(&self) {
        self.speaker.resume();
    }

    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.speaker.is_paused()
    }

    /// Seek the currently streaming track to `position_ms`.
    pub fn seek_playback(&self, position_ms: u64) {
        self.speaker.seek(position_ms);
    }

    /// Change the bitrate of what is sent, also in the middle of a song.
    pub fn set_voice_bitrate(&self, kbps: u16) {
        self.speaker.set_bitrate_kbps(kbps);
    }

    /// Set output volume percentage (`0..=100`). Takes effect immediately with click-free ramping.
    pub fn set_volume_pct(&self, volume_pct: u8) {
        self.speaker.set_volume_pct(volume_pct);
    }

    #[must_use]
    pub fn volume_pct(&self) -> u8 {
        self.speaker.volume_pct()
    }

    /// Current playback elapsed time for the active streaming track.
    #[must_use]
    pub fn playback_position(&self) -> Duration {
        Duration::from_millis(self.speaker.playback_position_ms())
    }

    /// Identifier of the currently streaming track, if any.
    #[must_use]
    pub fn active_track_id(&self) -> Option<u64> {
        self.speaker.active_track_id()
    }

    /// Drop everything still queued / stop any streaming track and end the talkspurt.
    pub fn stop_speaking(&self) {
        self.speaker.stop();
    }

    #[must_use]
    pub fn is_speaking(&self) -> bool {
        self.speaker.is_speaking()
    }

    /// Audio still waiting to be spoken.
    #[must_use]
    pub fn queued_speech(&self) -> Duration {
        Duration::from_millis(self.speaker.queued_ms())
    }

    /// Wait until everything queued has been spoken.
    pub async fn finish_speaking(&self) {
        while self.is_speaking() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Mute/deafen flags shown to everyone (a deafened bot receives no voice).
    pub async fn set_voice_state(&self, muted: bool, deafened: bool) -> Result<(), BotError> {
        Ok(self.session.set_voice_state(muted, deafened).await?)
    }

    // ---- watch parties ----------------------------------------------------------------------

    /// The party in the bot's current channel, with its position now.
    pub async fn watch_party(&self) -> Option<WatchPartyView> {
        let channel_id = self.current_channel().await?;
        self.session
            .watch_party(channel_id)
            .await
            .map(|p| p.to_view())
    }

    /// Upload a local video/audio file, post it in the current channel and start a watch party
    /// with it: everyone in the channel plays it at the same time.
    pub async fn host_watch_party(
        &self,
        path: &Path,
        caption: impl Into<String>,
    ) -> Result<AttachmentMetaDto, BotError> {
        let channel_id = self.require_channel().await?;
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        if !is_watch_party_mime(&guess_mime_from_filename(&filename)) {
            return Err(BotError::Config(format!(
                "{filename} is not a video or audio file"
            )));
        }
        let probe_path = path.to_path_buf();
        let duration_ms = tokio::task::spawn_blocking(move || {
            std::fs::read(&probe_path)
                .ok()
                .and_then(audio_file::probe_duration_ms)
        })
        .await
        .map_err(|e| BotError::Task(e.to_string()))?;
        let meta = self.send_file(channel_id, path, caption).await?;
        self.session
            .start_watch_party(meta.media_id.clone(), duration_ms)
            .await?;
        self.await_party_confirmed(channel_id, &meta.media_id)
            .await?;
        Ok(meta)
    }

    /// Wait until the server's `WatchPartyUpdated` for `media_id` has reached this bot, so
    /// [`Self::watch_party`] reflects the party once a start call returns. Polls the session's
    /// registry instead of consuming events, which belong to the caller's `next_event` loop.
    async fn await_party_confirmed(
        &self,
        channel_id: ChannelId,
        media_id: &str,
    ) -> Result<(), BotError> {
        let deadline = tokio::time::Instant::now() + PARTY_CONFIRM_TIMEOUT;
        loop {
            if self
                .session
                .watch_party(channel_id)
                .await
                .is_some_and(|p| p.state.media.media_id == media_id)
            {
                return Ok(());
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(BotError::Task(
                    "the server did not confirm the watch party within 5 s".into(),
                ));
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Start a party with an attachment already on the server. When `probe` is set, the bot
    /// downloads it once to learn its duration (needs FFmpeg).
    pub async fn start_watch_party(&self, media_id: &str, probe: bool) -> Result<(), BotError> {
        let channel_id = self.require_channel().await?;
        let duration_ms = if probe {
            let bytes = self.download(media_id).await?;
            tokio::task::spawn_blocking(move || audio_file::probe_duration_ms(bytes))
                .await
                .map_err(|e| BotError::Task(e.to_string()))?
        } else {
            None
        };
        self.session
            .start_watch_party(media_id.to_string(), duration_ms)
            .await?;
        self.await_party_confirmed(channel_id, media_id).await
    }

    pub async fn control_watch_party(&self, action: WatchPartyAction) -> Result<(), BotError> {
        self.require_channel().await?;
        Ok(self.session.control_watch_party(action).await?)
    }

    pub async fn stop_watch_party(&self) -> Result<(), BotError> {
        self.require_channel().await?;
        Ok(self.session.stop_watch_party().await?)
    }

    // ---- panels -----------------------------------------------------------------------------

    /// Publish (or replace) the bot's panel: structured UI that clients draw (a music player
    /// ...). Requests people send to it arrive as [`BotEvent::PanelRequest`].
    pub async fn publish_panel(&self, panel: BotPanel) -> Result<(), BotError> {
        Ok(self.panel_stream().await?.publish(panel).await?)
    }

    /// Take the bot's panel down.
    pub async fn retract_panel(&self) -> Result<(), BotError> {
        let panels = self.panels.lock().await.clone();
        match panels {
            Some(panels) => Ok(panels.retract().await?),
            None => Ok(()),
        }
    }

    /// Answer a [`BotEvent::PanelRequest`].
    pub async fn respond_panel(
        &self,
        request: &IncomingPanelRequest,
        response: BotPanelResponse,
    ) -> Result<(), BotError> {
        Ok(self
            .panel_stream()
            .await?
            .respond(request.from_session_id, request.request_id, response)
            .await?)
    }

    async fn panel_stream(&self) -> Result<Arc<BotPanels>, BotError> {
        let mut guard = self.panels.lock().await;
        if let Some(panels) = guard.as_ref() {
            match panels.status() {
                BotPanelsStatus::Loading | BotPanelsStatus::Ready => return Ok(Arc::clone(panels)),

                BotPanelsStatus::Failed(_) => {}
            }
        }
        let panels = Arc::new(self.session.open_bot_panels().await?);
        let forward = Arc::clone(&panels);
        let events = self.events_tx.clone();
        let task = tokio::spawn(async move {
            while let Some(request) = forward.next_incoming().await {
                let Some(tx) = events.upgrade() else {
                    break;
                };
                if tx.send(BotEvent::PanelRequest(request)).await.is_err() {
                    break;
                }
            }
        });
        let old = self
            .panel_task
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .replace(task);
        if let Some(old) = old {
            old.abort();
        }
        *guard = Some(Arc::clone(&panels));
        Ok(panels)
    }
}
