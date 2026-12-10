# Graph Report - Mumina  (2026-12-10)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 4365 nodes · 11419 edges · 171 communities (164 shown, 7 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 398 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `556a57ea`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientError
- mumina-crypto/src/lib.rs
- mumina-audio/src/lib.rs
- store.rs
- capture/linux.rs
- hotkeys/linux.rs
- AudioError
- draw.rs
- sender.rs
- BotError
- desktop/src/chat.rs
- dpdfnet.rs
- src/engine.rs
- bridge/mod.rs
- audio_file.rs
- ClientSettings
- Mumina Architecture
- src/controller.rs
- super
- voice.rs
- mumina_loopback.cpp
- share_audio/linux.rs
- ClientController
- mumina-server/src/state.rs
- ffmpeg.rs
- ytdlp.rs
- Bot
- video.rs
- mumina-protocol/src/lib.rs
- normalizer.rs
- SessionId
- CapturedFrame
- mumina-net/src/lib.rs
- Playlist
- capture/windows.rs
- hw/mod.rs
- mumina_media.cpp
- ChannelId
- share_audio_rx.rs
- MusicCommand
- video_relay.rs
- jpeg.rs
- MfmPlayer
- server.rs
- mixer.rs
- clipboard.rs
- MdxCapture
- App
- JitterBuffer
- deserialize
- AudioEngine
- mumina-client-core/src/lib.rs
- share_audio/mod.rs
- mumina_ffmpeg.cpp
- ProtocolError
- media.rs
- duration
- mumina-client-core/src/draw_game.rs
- engine_tests.rs
- bot.rs
- mumina-video/src/lib.rs
- attach.rs
- BotCommand
- VideoSinkHub
- ControlMessage
- MuminaServer
- updater.rs
- arc
- AsyncMusicCache
- view.rs
- sink.rs
- draw_game/engine.rs
- VideoError
- src/install.rs
- models.rs
- draw_game/mod.rs
- h264.rs
- SessionEvent
- mumina-server/src/watch_party.rs
- DrawingSurface
- framing.rs
- ClientEngine
- VoiceSpeaker
- serialize
- Bundle
- settings_map.rs
- release.rs
- MffDecoder
- ActiveLocalShare
- DrawOp
- draw_surface.rs
- logging.rs
- MffEncoder
- bot_e2e.rs
- advanced_settings_telemetry.rs
- tests/install.rs
- BotEvent
- mumina-bot/src/main.rs
- media_player/session.rs
- vad_calibration.rs
- decode_cbor_payload
- draw_input.rs
- MffEncoderConfig
- screen_share.rs
- NetError
- music_bot_e2e.rs
- resampler.rs
- model_install.rs
- VideoPull
- mumina-update/src/main.rs
- DrawGameRequest
- decode_loop
- windows_dxgi.rs
- music/controller.rs
- with
- share_audio/windows.rs
- src/signature.rs
- env
- connect.rs
- src/session.rs
- bridge_e2e.rs
- protocol.rs
- write_cbor_frame
- .down
- format_cert_fingerprint
- screen_sharing.rs
- build_tofu_client_config_with_options
- UpdateError
- mumina_bot_bridge.rs
- X11ScreenCapturer
- path
- src/window.rs
- connect_cancel.rs
- DrawTurnEndReason
- package-desktop
- env
- mumina-bot/src/config.rs
- diagnostics.rs
- tests.rs
- jobs
- Tool
- pathbuf
- MfmInfo
- tests/media_playback.rs
- package-server-linux
- mumina-client-core
- fuzzy.rs
- tests/draw_game.rs
- MediaPlayerCommand
- tests/signature.rs
- Mumina Self-Hosting & Packaging Guide
- include
- PlayerShared
- ChatFrame
- mumina-video/build.rs
- DelayEstimator
- model_auto_install.rs
- StreamKind
- VideoCodec
- publish-release
- on
- dpdfnet_controller.rs
- v0.1.0-alpha.2.md
- Action
- v0.1.0-alpha.1.md
- MffSrcFormat
- manifest.json
- .drop_party_player_outside
- build-appimage.sh

## God Nodes (most connected - your core abstractions)
1. `SessionId` - 167 edges
2. `ChannelId` - 153 edges
3. `App` - 144 edges
4. `ClientError` - 134 edges
5. `BotError` - 107 edges
6. `ClientSession` - 104 edges
7. `ClientController` - 88 edges
8. `Bot` - 82 edges
9. `ControlMessage` - 81 edges
10. `ClientSnapshot` - 74 edges

## Surprising Connections (you probably didn't know these)
- `detail()` --references--> `ScreenShareInfo`  [EXTRACTED]
  apps/desktop/src/video.rs → crates/mumina-protocol/src/lib.rs
- `message_row()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/chat/rows.rs → crates/mumina-client-core/src/chat.rs
- `resolve_address()` --calls--> `parse_invite_uri()`  [INFERRED]
  apps/desktop/src/connect.rs → crates/mumina-client-core/src/controller.rs
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/video/sender.rs -> crates/mumina-client-core/src/video/share_audio_tx.rs -> crates/mumina-client-core/src/video/sender.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/screen_share.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`

## Communities (171 total, 7 thin omitted)

### Community 0 - "ClientError"
Cohesion: 0.04
Nodes (23): ClientController, ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError, Crypto (+15 more)

### Community 1 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 2 - "mumina-audio/src/lib.rs"
Cohesion: 0.06
Nodes (31): bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), Denoiser, DenoiserStatus, Bypassed (+23 more)

### Community 3 - "store.rs"
Cohesion: 0.07
Nodes (36): to_chat_message_view(), AttachmentMetaDto, ChatMessageDto, MediaDownloadResponse, Err, Ok, MediaUploadResponse, Err (+28 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.06
Nodes (30): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), next_token(), open_linux_capturer(), parse_ppm_p6() (+22 more)

### Community 5 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (27): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+19 more)

### Community 6 - "AudioError"
Cohesion: 0.07
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 7 - "draw.rs"
Cohesion: 0.06
Nodes (15): DrawUi, FLUSH_MS, OpQueue, queue_merges_extends(), Local, MAX_CHAT, PAINT_MS, PALETTE (+7 more)

### Community 8 - "sender.rs"
Cohesion: 0.07
Nodes (26): ShareAudioCapture, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close() (+18 more)

### Community 9 - "BotError"
Cohesion: 0.08
Nodes (25): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+17 more)

### Community 10 - "desktop/src/chat.rs"
Cohesion: 0.09
Nodes (43): on_event(), send_with_attachment(), cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, install() (+35 more)

### Community 11 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 12 - "src/engine.rs"
Cohesion: 0.09
Nodes (19): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+11 more)

### Community 13 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (38): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+30 more)

### Community 14 - "audio_file.rs"
Cohesion: 0.08
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 15 - "ClientSettings"
Cohesion: 0.07
Nodes (33): to_peer_view(), ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved() (+25 more)

### Community 16 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 17 - "src/controller.rs"
Cohesion: 0.08
Nodes (25): LiveAudioParams, audio_config_from_settings(), connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ControllerEvent (+17 more)

### Community 18 - "super"
Cohesion: 0.08
Nodes (12): select_output_device(), build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock() (+4 more)

### Community 19 - "voice.rs"
Cohesion: 0.08
Nodes (21): BotAudioMode, MusicStereo, VoiceMono, ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES (+13 more)

### Community 20 - "mumina_loopback.cpp"
Cohesion: 0.07
Nodes (24): ActivateHandler, refs_, init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams (+16 more)

### Community 21 - "share_audio/linux.rs"
Cohesion: 0.11
Nodes (31): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+23 more)

### Community 22 - "ClientController"
Cohesion: 0.13
Nodes (7): ClientController, ClientSnapshot, StateChanged, ClientController, OpenedShareAudio, ShareAudioRequest, format_pubkey_fingerprint()

### Community 23 - "mumina-server/src/state.rs"
Cohesion: 0.11
Nodes (14): DrawGameSummary, ChannelInfo, PeerInfo, ScreenShareInfo, ActiveSession, ChannelRemoval, JoinChannelUpdate, MAX_ENCODER_NAME_CHARS (+6 more)

### Community 24 - "ffmpeg.rs"
Cohesion: 0.12
Nodes (26): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+18 more)

### Community 25 - "ytdlp.rs"
Cohesion: 0.12
Nodes (18): find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json() (+10 more)

### Community 27 - "video.rs"
Cohesion: 0.08
Nodes (18): frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), frame(), jpeg(), JpegCompositor, Rgba (+10 more)

### Community 28 - "mumina-protocol/src/lib.rs"
Cohesion: 0.07
Nodes (31): CanvasReject, Full, NoEffect, DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH, DRAW_SUBPIXEL, DrawCustomWord, DrawGameSettings (+23 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 30 - "SessionId"
Cohesion: 0.16
Nodes (6): SessionId, CustomWord, DrawGame, Effects, Player, WordPick

### Community 31 - "CapturedFrame"
Cohesion: 0.09
Nodes (23): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+15 more)

### Community 32 - "mumina-net/src/lib.rs"
Cohesion: 0.08
Nodes (10): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, PinnedFingerprintPolicy, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS, tls_crypto_provider(), tofu_probe_policy_captures_observed_fingerprint(), TofuCertVerifier (+2 more)

### Community 33 - "Playlist"
Cohesion: 0.11
Nodes (11): format_progress_bar(), PlaybackStatus, Loading, Paused, Playing, Stopped, Playlist, playlist_navigation_and_repeat_modes() (+3 more)

### Community 34 - "capture/windows.rs"
Cohesion: 0.11
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.10
Nodes (25): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly, ensure_loaded() (+17 more)

### Community 36 - "mumina_media.cpp"
Cohesion: 0.08
Nodes (21): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_close(), mfm_copy_err(), mfm_load() (+13 more)

### Community 37 - "ChannelId"
Cohesion: 0.20
Nodes (5): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChatHistoryPageRaw, ChannelId

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 39 - "MusicCommand"
Cohesion: 0.09
Nodes (32): MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now, Pause (+24 more)

### Community 40 - "video_relay.rs"
Cohesion: 0.11
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 41 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 42 - "MfmPlayer"
Cohesion: 0.06
Nodes (28): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+20 more)

### Community 43 - "server.rs"
Cohesion: 0.10
Nodes (13): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_stream(), handle_media_upload_stream(), handle_video_track_stream(), is_video_restart() (+5 more)

### Community 44 - "mixer.rs"
Cohesion: 0.13
Nodes (15): encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry (+7 more)

### Community 45 - "clipboard.rs"
Cohesion: 0.11
Nodes (29): CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard(), copy_global_bytes() (+21 more)

### Community 46 - "MdxCapture"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 47 - "App"
Cohesion: 0.13
Nodes (11): App, install(), start_event_pump(), install(), load_share_sources(), open_channel_dialog(), open_channel_menu(), open_peer_menu() (+3 more)

### Community 48 - "JitterBuffer"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 49 - "deserialize"
Cohesion: 0.11
Nodes (17): drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player(), plan_watch_party_sync(), registry_ignores_stale_revisions_and_backdates_by_half_rtt() (+9 more)

### Community 50 - "AudioEngine"
Cohesion: 0.08
Nodes (11): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PushPacket, RemoveSender, SetNormalizer, SetSenderGain (+3 more)

### Community 51 - "mumina-client-core/src/lib.rs"
Cohesion: 0.10
Nodes (19): ChatHistoryPageView, check_media_compatibility(), DownloadedMedia, guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av() (+11 more)

### Community 52 - "share_audio/mod.rs"
Cohesion: 0.09
Nodes (16): open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_CHANNELS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioDecoder (+8 more)

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.11
Nodes (22): av_err(), copy_err(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_convert(), mff_decoder_receive() (+14 more)

### Community 54 - "ProtocolError"
Cohesion: 0.11
Nodes (19): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec (+11 more)

### Community 55 - "media.rs"
Cohesion: 0.13
Nodes (24): clock(), close_all(), close_player(), control(), DEFAULT_PARTY_VOLUME, format_clock(), install(), join_party() (+16 more)

### Community 56 - "duration"
Cohesion: 0.13
Nodes (22): device_labels(), add_bookmark(), busy(), finish(), install(), NOISE_SECS, SPEECH_SECS, start() (+14 more)

### Community 57 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.10
Nodes (21): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DrawGameChange, LocalDrawGame, state(), stroke(), DrawChatEntry (+13 more)

### Community 58 - "engine_tests.rs"
Cohesion: 0.12
Nodes (30): DrawChatKind, Chat, Close, Correct, Error, Guess, Insider, System (+22 more)

### Community 59 - "bot.rs"
Cohesion: 0.09
Nodes (8): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, VoiceChunk, BotConfig, ServerTarget, BOT_SAMPLE_RATE_HZ, EXIT_SERVER_NEWER

### Community 60 - "mumina-video/src/lib.rs"
Cohesion: 0.11
Nodes (16): list_linux_sources(), list_x11_monitors(), list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, list_windows_sources(), open_windows_capturer() (+8 more)

### Community 61 - "attach.rs"
Cohesion: 0.12
Nodes (23): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+15 more)

### Community 62 - "BotCommand"
Cohesion: 0.10
Nodes (27): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+19 more)

### Community 63 - "VideoSinkHub"
Cohesion: 0.17
Nodes (4): DecodedFrame, SinkState, VideoSink, VideoSinkHub

### Community 64 - "ControlMessage"
Cohesion: 0.07
Nodes (29): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+21 more)

### Community 65 - "MuminaServer"
Cohesion: 0.11
Nodes (11): init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command, HashPassword, Init (+3 more)

### Community 66 - "updater.rs"
Cohesion: 0.15
Nodes (24): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+16 more)

### Community 67 - "arc"
Cohesion: 0.11
Nodes (13): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, MediaPlayerOptions (+5 more)

### Community 68 - "AsyncMusicCache"
Cohesion: 0.16
Nodes (5): CachedTrack, CacheStats, AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 69 - "view.rs"
Cohesion: 0.13
Nodes (20): on_snapshot(), on_snapshot(), sample(), on_snapshot(), on_telemetry(), apply_snapshot(), apply_telemetry(), hotkey_warning() (+12 more)

### Community 70 - "sink.rs"
Cohesion: 0.12
Nodes (17): DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES (+9 more)

### Community 71 - "draw_game/engine.rs"
Cohesion: 0.12
Nodes (21): MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_WORD_CHARS, MAX_CUSTOM_WORDS_TOTAL, remaining_ms(), builtin_list_is_clean_and_unique(), builtin_words(), BUILTIN_WORDS_TXT, clean_custom_word() (+13 more)

### Community 72 - "VideoError"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 73 - "src/install.rs"
Cohesion: 0.14
Nodes (11): bundle_relative(), extract(), is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version() (+3 more)

### Community 74 - "models.rs"
Cohesion: 0.18
Nodes (13): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy() (+5 more)

### Community 75 - "draw_game/mod.rs"
Cohesion: 0.19
Nodes (10): CHOOSE_TIME, MAX_PLAYERS, REVEAL_TIME, deliver(), event(), handle_draw_game_request(), Outbound, ServerState (+2 more)

### Community 76 - "h264.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 77 - "SessionEvent"
Cohesion: 0.11
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+13 more)

### Community 78 - "mumina-server/src/watch_party.rs"
Cohesion: 0.18
Nodes (11): WatchPartyAction, Pause, Play, Seek, ActiveWatchParty, handle_watch_party_message(), party(), pause_freezes_and_seek_moves_the_clock() (+3 more)

### Community 79 - "DrawingSurface"
Cohesion: 0.18
Nodes (3): clamp_u8(), DrawingSurface, Rect

### Community 80 - "framing.rs"
Cohesion: 0.13
Nodes (8): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), quic_tofu_cbor_and_datagram_round_trip(), quic_video_track_uni_stream_round_trip()

### Community 81 - "ClientEngine"
Cohesion: 0.13
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 82 - "VoiceSpeaker"
Cohesion: 0.10
Nodes (9): SpeakCmd, Pause, PcmMono, PcmStereo, PlayTrack, Resume, Seek, Stop (+1 more)

### Community 83 - "serialize"
Cohesion: 0.12
Nodes (8): ClientController, DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, MediaPlayerInfo, WATCH_PARTY_SEEK_COOLDOWN

### Community 84 - "Bundle"
Cohesion: 0.11
Nodes (9): Bundle, .ALL, Bot, Server, save_state(), bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE (+1 more)

### Community 85 - "settings_map.rs"
Cohesion: 0.16
Nodes (18): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), DPDFNET_MODELS, edits_apply(), f() (+10 more)

### Community 86 - "release.rs"
Cohesion: 0.15
Nodes (7): DEFAULT_REPO, Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version(), ReleaseSource

### Community 87 - "MffDecoder"
Cohesion: 0.11
Nodes (18): decoder_free(), mff_decoder_close(), mff_decoder_flush(), mff_decoder_hw_name(), mff_decoder_open(), MffDecoder, ctx, frame (+10 more)

### Community 89 - "DrawOp"
Cohesion: 0.17
Nodes (13): canvas_refuses_points_past_the_cap(), DrawCanvas, DrawOp, Clear, Extend, Fill, Redo, Stroke (+5 more)

### Community 90 - "draw_surface.rs"
Cohesion: 0.12
Nodes (10): CHECKPOINT_EVERY, FILL_TOLERANCE, js_round(), js_rounding_matches_math_round(), MAX_CHECKPOINTS, MAX_DIAMETER_PX, replay_reproduces_identical_pixels(), sanitize_op() (+2 more)

### Community 91 - "logging.rs"
Cohesion: 0.15
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 92 - "MffEncoder"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 94 - "advanced_settings_telemetry.rs"
Cohesion: 0.12
Nodes (10): ConnectResult, Connected, TofuMismatch, TofuPrompt, interleave_addrs(), interleave_addrs_alternates_families(), identity_export_import_persists_and_rejects_invalid(), temp_dir() (+2 more)

### Community 95 - "tests/install.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 96 - "BotEvent"
Cohesion: 0.13
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 97 - "mumina-bot/src/main.rs"
Cohesion: 0.21
Nodes (7): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 98 - "media_player/session.rs"
Cohesion: 0.13
Nodes (12): ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES, open_audio(), OpenReply (+4 more)

### Community 99 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 100 - "decode_cbor_payload"
Cohesion: 0.13
Nodes (19): bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated, control_message_cbor_round_trip(), ChannelCreated, ChannelUpdated (+11 more)

### Community 101 - "draw_input.rs"
Cohesion: 0.17
Nodes (14): constrain(), Input, LiveStroke, MIN_POINT_SPACING, preview_path(), shape_points(), ShapeDrag, shapes_constrain_and_double_corners() (+6 more)

### Community 102 - "MffEncoderConfig"
Cohesion: 0.13
Nodes (17): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+9 more)

### Community 103 - "screen_share.rs"
Cohesion: 0.16
Nodes (7): encoder_config_from_settings(), SharePipelineParams, EncoderInfo, ScreenEncoder, H264, Jpeg, ScreenEncoderConfig

### Community 104 - "NetError"
Cohesion: 0.12
Nodes (13): recv_voice_datagram(), send_voice_datagram(), NetError, CertGen, Connect, Connection, Io, MissingPeerCert (+5 more)

### Community 105 - "music_bot_e2e.rs"
Cohesion: 0.22
Nodes (11): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), temp_dir() (+3 more)

### Community 106 - "resampler.rs"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 107 - "model_install.rs"
Cohesion: 0.19
Nodes (14): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), ModelAutoInstallState (+6 more)

### Community 108 - "VideoPull"
Cohesion: 0.16
Nodes (13): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoPull, Decoded, Empty (+5 more)

### Community 109 - "mumina-update/src/main.rs"
Cohesion: 0.19
Nodes (11): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+3 more)

### Community 110 - "DrawGameRequest"
Cohesion: 0.12
Nodes (14): ClientController, DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join (+6 more)

### Community 111 - "decode_loop"
Cohesion: 0.24
Nodes (9): apply_command(), AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio(), PlaybackClock, PlayerState (+1 more)

### Community 112 - "windows_dxgi.rs"
Cohesion: 0.30
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 113 - "music/controller.rs"
Cohesion: 0.19
Nodes (10): Cli, main(), pick_channel(), run_session(), MUSIC_HELP_TEXT, MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig (+2 more)

### Community 114 - "with"
Cohesion: 0.24
Nodes (17): steps, steps, steps, steps, if, name, run, uses (+9 more)

### Community 115 - "share_audio/windows.rs"
Cohesion: 0.24
Nodes (7): ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 116 - "src/signature.rs"
Cohesion: 0.18
Nodes (7): VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 117 - "env"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 118 - "connect.rs"
Cohesion: 0.29
Nodes (13): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+5 more)

### Community 119 - "src/session.rs"
Cohesion: 0.14
Nodes (3): ConnectParams, PendingHistoryMap, SessionNetworkStats

### Community 120 - "bridge_e2e.rs"
Cohesion: 0.24
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 121 - "protocol.rs"
Cohesion: 0.18
Nodes (8): BRIDGE_PROTOCOL_VERSION, BridgeAttachment, BridgePeer, decode_pcm_s16le_b64(), encode_pcm_s16le_b64(), pcm_decode_rejects_bad_input(), pcm_encode_clips_out_of_range_samples(), pcm_roundtrip_is_exact_for_16_bit_values()

### Community 122 - "write_cbor_frame"
Cohesion: 0.22
Nodes (4): VideoTrackSender, write_cbor_frame(), write_stream_kind(), write_video_frame()

### Community 123 - ".down"
Cohesion: 0.26
Nodes (11): Action, Emit, None, Pick, Preview, clamp_point(), eraser_fill_and_picker(), stroke_gesture_emits_stroke_extends_and_final_repeat() (+3 more)

### Community 124 - "format_cert_fingerprint"
Cohesion: 0.40
Nodes (13): auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), channel_crud_broadcasts_and_evicts_on_delete(), connect_via_localhost_domain_name_falls_back_across_resolved_addrs(), controller_tofu_lifecycle_channel_roster_and_controls(), peer_audio_preferences_persist_across_restarts_and_reconnects(), reconnecting_with_approved_replacement_certificate_updates_saved_pin() (+5 more)

### Community 125 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 126 - "build_tofu_client_config_with_options"
Cohesion: 0.21
Nodes (10): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, QuicConfig (+2 more)

### Community 127 - "UpdateError"
Cohesion: 0.16
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 128 - "mumina_bot_bridge.rs"
Cohesion: 0.21
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 129 - "X11ScreenCapturer"
Cohesion: 0.23
Nodes (5): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap<'a>

### Community 130 - "path"
Cohesion: 0.20
Nodes (7): main(), resource_dirs(), decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY

### Community 131 - "src/window.rs"
Cohesion: 0.29
Nodes (7): install(), is_printable(), key_event(), matches_hotkey(), ptt(), ptt_allowed(), release_ptt()

### Community 132 - "connect_cancel.rs"
Cohesion: 0.30
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 133 - "DrawTurnEndReason"
Cohesion: 0.17
Nodes (12): DrawTurnEndReason, AllGuessed, DrawerLeft, Skipped, TimeUp, DrawTurnScore, Phase, Choosing (+4 more)

### Community 134 - "package-desktop"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, needs, runs-on (+4 more)

### Community 135 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 136 - "mumina-bot/src/config.rs"
Cohesion: 0.25
Nodes (3): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites()

### Community 137 - "diagnostics.rs"
Cohesion: 0.31
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 138 - "tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 139 - "jobs"
Cohesion: 0.18
Nodes (10): jobs, package-bot-linux, verify, name, if, name, needs, runs-on (+2 more)

### Community 140 - "Tool"
Cohesion: 0.20
Nodes (8): Tool, Brush, Ellipse, Eraser, Fill, Line, Picker, Rect

### Community 141 - "pathbuf"
Cohesion: 0.29
Nodes (4): connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 142 - "MfmInfo"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 143 - "tests/media_playback.rs"
Cohesion: 0.38
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 144 - "package-server-linux"
Cohesion: 0.24
Nodes (10): package-server-linux, strategy, strategy, if, name, needs, runs-on, strategy (+2 more)

### Community 145 - "mumina-client-core"
Cohesion: 0.49
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 146 - "fuzzy.rs"
Cohesion: 0.44
Nodes (8): is_word_boundary(), match_token(), matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), within_one_edit()

### Community 147 - "tests/draw_game.rs"
Cohesion: 0.39
Nodes (6): DrawGameView, connect(), controller(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 148 - "MediaPlayerCommand"
Cohesion: 0.28
Nodes (6): MediaPlayerCommand, Pause, Play, Seek, SetVolume, unknown()

### Community 149 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 150 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 151 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 153 - "ChatFrame"
Cohesion: 0.25
Nodes (8): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage

### Community 154 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 155 - "DelayEstimator"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 156 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 157 - "StreamKind"
Cohesion: 0.29
Nodes (6): StreamKind, Chat, Control, MediaDownload, MediaUpload, VideoTrack

### Community 158 - "VideoCodec"
Cohesion: 0.29
Nodes (5): VideoCodec, H264, Jpeg, JpegTiles, Opus

### Community 159 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 160 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 161 - "dpdfnet_controller.rs"
Cohesion: 0.47
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 162 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 163 - "Action"
Cohesion: 0.40
Nodes (4): Action, Clear, Fill, Stroke

### Community 164 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 165 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 166 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

## Knowledge Gaps
- **475 isolated node(s):** `Audio`, `AuthRejected`, `Cancelled`, `ChannelClosed`, `ChatError` (+470 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1322 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **7 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `SessionId` to `ClientError`, `DrawTurnEndReason`, `sender.rs`, `src/engine.rs`, `bridge/mod.rs`, `ClientSettings`, `src/controller.rs`, `voice.rs`, `share_audio/linux.rs`, `ClientController`, `mumina-server/src/state.rs`, `mumina-protocol/src/lib.rs`, `share_audio_rx.rs`, `video_relay.rs`, `server.rs`, `mixer.rs`, `JitterBuffer`, `deserialize`, `AudioEngine`, `ProtocolError`, `mumina-client-core/src/draw_game.rs`, `engine_tests.rs`, `bot.rs`, `VideoSinkHub`, `ControlMessage`, `view.rs`, `sink.rs`, `draw_game/engine.rs`, `draw_game/mod.rs`, `SessionEvent`, `mumina-server/src/watch_party.rs`, `ActiveLocalShare`, `BotEvent`, `mumina-bot/src/main.rs`, `screen_share.rs`, `NetError`, `VideoPull`, `src/session.rs`, `protocol.rs`?**
  _High betweenness centrality (0.081) - this node is a cross-community bridge._
- **What connects `Audio`, `AuthRejected`, `Cancelled` to the rest of the system?**
  _475 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientError` be split into smaller, more focused modules?**
  _Cohesion score 0.03700097370983447 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ChannelId` to `ClientError`, `store.rs`, `sender.rs`, `diagnostics.rs`, `desktop/src/chat.rs`, `bridge/mod.rs`, `src/controller.rs`, `ClientController`, `mumina-server/src/state.rs`, `ChatFrame`, `Bot`, `mumina-protocol/src/lib.rs`, `CapturedFrame`, `.drop_party_player_outside`, `server.rs`, `deserialize`, `mumina-client-core/src/lib.rs`, `ProtocolError`, `mumina-client-core/src/draw_game.rs`, `bot.rs`, `ControlMessage`, `view.rs`, `draw_game/mod.rs`, `SessionEvent`, `mumina-server/src/watch_party.rs`, `serialize`, `BotEvent`, `mumina-bot/src/main.rs`, `screen_share.rs`, `NetError`, `DrawGameRequest`, `music/controller.rs`, `src/session.rs`, `protocol.rs`, `write_cbor_frame`?**
  _High betweenness centrality (0.059) - this node is a cross-community bridge._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.057511737089201875 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `ClientError` to `sender.rs`, `diagnostics.rs`, `ClientSettings`, `src/controller.rs`, `MediaPlayerCommand`, `ClientController`, `mumina-client-core/src/lib.rs`, `arc`, `models.rs`, `SessionEvent`, `ClientEngine`, `serialize`, `ActiveLocalShare`, `media_player/session.rs`, `vad_calibration.rs`, `screen_share.rs`, `NetError`, `model_install.rs`, `DrawGameRequest`, `src/session.rs`, `write_cbor_frame`?**
  _High betweenness centrality (0.044) - this node is a cross-community bridge._
- **Should `mumina-audio/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.055130784708249496 - nodes in this community are weakly interconnected._