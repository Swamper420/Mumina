# Graph Report - Mumina  (2026-12-10)

## Corpus Check
- 185 files · ~247,929 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 48 file(s) not represented in the graph (top: .slint 31, (none) 4, .service 4)

## Summary
- 5018 nodes · 13407 edges · 217 communities (173 shown, 44 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 523 edges (avg confidence: 0.82)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `100a620b`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientError
- MfmPlayer
- MfmPlayer
- blobs.rs
- mumina-protocol/src/lib.rs
- capture/linux.rs
- dpdfnet.rs
- mumina_ffmpeg.cpp
- voice.rs
- ClientController
- encoder.rs
- share_audio/linux.rs
- screen_share.rs
- src/view.rs
- mumina-net/src/lib.rs
- ClientSettings
- App
- mumina-audio/src/lib.rs
- src/engine.rs
- dpdfnet.rs
- mumina-protocol/src/lib.rs
- SessionId
- BotError
- server.rs
- screen_share.rs
- NetError
- src/window.rs
- media_output.rs
- normalizer.rs
- SessionId
- PlayerShared
- audio_file.rs
- Playlist
- capture/windows.rs
- hw/mod.rs
- ytdlp.rs
- ChannelId
- share_audio_rx.rs
- VideoError
- settings_ui.rs
- jpeg.rs
- mumina-client-core/src/lib.rs
- draw/window.rs
- mixer.rs
- clipboard.rs
- attach.rs
- jpeg.rs
- JitterBuffer
- windows_dxgi.rs
- server.rs
- server.rs
- MusicCommand
- mumina_ffmpeg.cpp
- src/controller.rs
- media.rs
- WatchPartyState
- media.rs
- Playlist
- mumina_loopback.cpp
- draw_game/engine.rs
- FilesUi
- BotCommand
- media_player/mod.rs
- media.rs
- pathbuf
- updater.rs
- ServerStore
- mumina-update/src/main.rs
- MfmPlayer
- draw.rs
- draw/view.rs
- draw_game/engine.rs
- mumina-client-core/src/clipboard.rs
- BotCommand
- x11.rs
- mumina-update/src/main.rs
- SessionEvent
- sink.rs
- next_event_matching
- with
- store.rs
- h264.rs
- bridge_e2e.rs
- ControlMessage
- mumina-client-core/src/watch_party.rs
- with
- mumina_music_bot.rs
- media_player/session.rs
- SessionEvent
- draw_game/mod.rs
- release.rs
- ScreenCapturer
- bot_e2e.rs
- deserialize
- release.rs
- mumina_music_bot.rs
- mumina-bot/src/main.rs
- encode_cbor_frame
- TransferObserver
- sink.rs
- duration
- MffEncoderConfig
- MffEncoderConfig
- VideoSinkHub
- FilesFrame
- vad_calibration.rs
- windows_dxgi.rs
- x11.rs
- MffEncoder
- MffEncoderConfig
- windows_dxgi.rs
- src/signature.rs
- format_cert_fingerprint
- path
- draw.rs
- DrawGamePhase
- connect.rs
- env
- ActivateHandler
- build_tofu_client_config_with_options
- jobs
- Input
- connect_cancel.rs
- thumb.rs
- ActivateHandler
- settings_map.rs
- mumina-protocol/src/draw_game.rs
- media_transfer.rs
- VideoSink
- framing.rs
- mumina-client-core
- screen_sharing.rs
- .down
- share_audio.rs
- env
- ConnectRequest
- bridge_e2e.rs
- instant
- mumina-video/build.rs
- sink.rs
- mumina-protocol
- X11ScreenCapturer
- mumina-client-core
- fuzzy.rs
- DrawChatKind
- thumbs.rs
- tests/signature.rs
- Mumina Self-Hosting & Packaging Guide
- tests/signature.rs
- manifest.json
- StreamKind
- mumina-video/build.rs
- shared_files.rs
- TransferControl
- F
- Handle
- VideoCodec
- on
- on
- v0.1.0-alpha.2.md
- UpdateError
- v0.1.0-alpha.1.md
- matrix
- format_cert_fingerprint
- matrix
- Reader
- .drop_party_player_outside
- AppCapture
- write_cbor_frame
- FilesFrame
- TofuProbePolicy
- dpdfnet_controller.rs
- screen_share_audio.rs
- MffSrcFormat
- MffOutFormat
- share_audio_tx.rs
- ChatFrame
- .start_screen_share
- .party_session
- WriterEvent
- Action
- .drop_party_player_outside

## God Nodes (most connected - your core abstractions)
1. `App` - 203 edges
2. `ClientError` - 181 edges
3. `ChannelId` - 173 edges
4. `SessionId` - 167 edges
5. `ClientSession` - 113 edges
6. `BotError` - 107 edges
7. `ClientController` - 102 edges
8. `Bot` - 82 edges
9. `ClientSnapshot` - 81 edges
10. `ControlMessage` - 81 edges

## Surprising Connections (you probably didn't know these)
- `set_pending()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/attach.rs → crates/mumina-client-core/src/chat.rs
- `message_row()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/chat/rows.rs → crates/mumina-client-core/src/chat.rs
- `resolve_address()` --calls--> `parse_invite_uri()`  [INFERRED]
  apps/desktop/src/connect.rs → crates/mumina-client-core/src/controller.rs
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs

## Import Cycles
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 2-file cycle: `apps/desktop/src/chat.rs -> apps/desktop/src/chat/rows.rs -> apps/desktop/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/files.rs`
- 2-file cycle: `crates/mumina-client-core/src/files.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/files.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/media_player/session.rs -> crates/mumina-client-core/src/media_player/mod.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/share_audio/mod.rs -> crates/mumina-audio/src/lib.rs`

## Communities (217 total, 44 thin omitted)

### Community 0 - "ClientError"
Cohesion: 0.06
Nodes (37): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+29 more)

### Community 1 - "MfmPlayer"
Cohesion: 0.06
Nodes (23): open_log_file(), TeeGuard, TeeLogWriter, create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev() (+15 more)

### Community 2 - "MfmPlayer"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 3 - "blobs.rs"
Cohesion: 0.07
Nodes (39): AttachmentMetaDto, ChunkedUploadInit, ChunkUploadAck, Accepted, Err, DownloadChunkHeader, ServerError, Crypto (+31 more)

### Community 4 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 5 - "capture/linux.rs"
Cohesion: 0.06
Nodes (29): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), next_token(), open_linux_capturer(), parse_ppm_p6() (+21 more)

### Community 6 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 7 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (38): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+30 more)

### Community 8 - "voice.rs"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_STEREO_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES (+13 more)

### Community 9 - "ClientController"
Cohesion: 0.05
Nodes (45): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+37 more)

### Community 10 - "encoder.rs"
Cohesion: 0.07
Nodes (31): encoder_config_from_settings(), SharePipelineParams, blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame (+23 more)

### Community 11 - "share_audio/linux.rs"
Cohesion: 0.27
Nodes (17): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph(), Graph (+9 more)

### Community 12 - "screen_share.rs"
Cohesion: 0.11
Nodes (6): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS, TofuCertVerifier

### Community 13 - "src/view.rs"
Cohesion: 0.17
Nodes (18): install(), open_channel_dialog(), open_channel_menu(), open_peer_menu(), submit_channel_dialog(), apply_snapshot(), apply_telemetry(), hotkey_warning() (+10 more)

### Community 14 - "mumina-net/src/lib.rs"
Cohesion: 0.10
Nodes (13): an_older_server_is_reported_as_unsupported(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+5 more)

### Community 15 - "ClientSettings"
Cohesion: 0.08
Nodes (21): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+13 more)

### Community 16 - "App"
Cohesion: 0.08
Nodes (36): App, install(), on_event(), start_event_pump(), cancel_edit(), ChannelLog, ChatState, fetch_page() (+28 more)

### Community 17 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (21): bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter(), opus_sine_wave_round_trip_preserves_energy(), sine_frame() (+13 more)

### Community 18 - "src/engine.rs"
Cohesion: 0.10
Nodes (16): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+8 more)

### Community 19 - "dpdfnet.rs"
Cohesion: 0.14
Nodes (7): ClientController, ClientSnapshot, StateChanged, VoiceTelemetry, ControllerState, ReconnectTarget, run_reconnect_loop()

### Community 20 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (65): a_full_listing_page_fits_in_one_frame(), files_frames_cbor_round_trip(), FILES_LIST_PAGE, only_the_uploader_or_an_admin_manages_a_file(), sample(), ALPN_PROTOCOL, bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip() (+57 more)

### Community 22 - "SessionId"
Cohesion: 0.12
Nodes (16): BridgePeer, to_peer_view(), format_pubkey_fingerprint(), ChannelInfo, PeerInfo, ScreenShareInfo, SessionId, VoiceDatagram (+8 more)

### Community 23 - "BotError"
Cohesion: 0.07
Nodes (29): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+21 more)

### Community 24 - "server.rs"
Cohesion: 0.12
Nodes (15): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_chunked_stream(), handle_media_download_stream(), handle_media_upload_chunked_stream(), handle_media_upload_stream() (+7 more)

### Community 25 - "screen_share.rs"
Cohesion: 0.09
Nodes (28): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+20 more)

### Community 26 - "NetError"
Cohesion: 0.12
Nodes (15): peer_cert_fingerprint(), read_cbor_frame(), recv_voice_datagram(), send_voice_datagram(), NetError, CertGen, Connect, Connection (+7 more)

### Community 27 - "src/window.rs"
Cohesion: 0.16
Nodes (16): on_window_event(), reader(), shutdown(), install(), is_printable(), key_event(), matches_hotkey(), ptt() (+8 more)

### Community 28 - "media_output.rs"
Cohesion: 0.07
Nodes (23): DownloadedMedia, ClientController, ClientError, Audio, AuthRejected, Cancelled, ChannelClosed, ChatError (+15 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 30 - "SessionId"
Cohesion: 0.09
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo(), encode_wav_pcm16() (+27 more)

### Community 31 - "PlayerShared"
Cohesion: 0.15
Nodes (10): apply_command(), AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio(), PlaybackClock, PlayerState (+2 more)

### Community 32 - "audio_file.rs"
Cohesion: 0.12
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 33 - "Playlist"
Cohesion: 0.08
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 34 - "capture/windows.rs"
Cohesion: 0.08
Nodes (18): frame_loop(), frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_video_thumb(), frame(), jpeg() (+10 more)

### Community 36 - "ytdlp.rs"
Cohesion: 0.14
Nodes (17): find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json() (+9 more)

### Community 37 - "ChannelId"
Cohesion: 0.04
Nodes (5): ClientSession, ConnectParams, PendingHistoryMap, SessionNetworkStats, VideoTrackSender

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.10
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 39 - "VideoError"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 40 - "settings_ui.rs"
Cohesion: 0.07
Nodes (43): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+35 more)

### Community 41 - "jpeg.rs"
Cohesion: 0.19
Nodes (6): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ChatHistoryPageView, ChatHistoryPageRaw, ChannelId

### Community 42 - "mumina-client-core/src/lib.rs"
Cohesion: 0.15
Nodes (4): DrawGame, Effects, Player, WordPick

### Community 43 - "draw/window.rs"
Cohesion: 0.05
Nodes (27): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+19 more)

### Community 44 - "mixer.rs"
Cohesion: 0.07
Nodes (36): ClientBootstrapState, ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated(), legacy_jpeg_era_screen_share_defaults_upgrade_to_1080p60(), legacy_keepalive_migrates_to_fast_dead_peer_detection() (+28 more)

### Community 45 - "clipboard.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 46 - "attach.rs"
Cohesion: 0.08
Nodes (40): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+32 more)

### Community 47 - "jpeg.rs"
Cohesion: 0.11
Nodes (8): is_would_block(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, run(), setup(), Shared, State

### Community 48 - "JitterBuffer"
Cohesion: 0.11
Nodes (15): MAX_ENCODER_NAME_CHARS, ScreenShareRequest, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget (+7 more)

### Community 49 - "windows_dxgi.rs"
Cohesion: 0.30
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 50 - "server.rs"
Cohesion: 0.08
Nodes (11): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PushPacket, RemoveSender, SetNormalizer, SetSenderGain (+3 more)

### Community 51 - "server.rs"
Cohesion: 0.12
Nodes (15): encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry (+7 more)

### Community 52 - "MusicCommand"
Cohesion: 0.07
Nodes (35): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+27 more)

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.13
Nodes (16): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DrawGameChange, DrawGameView, LocalDrawGame, state(), stroke() (+8 more)

### Community 54 - "src/controller.rs"
Cohesion: 0.06
Nodes (26): LiveAudioParams, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing, connect_resolved_addrs(), ConnectAttemptOutcome (+18 more)

### Community 55 - "media.rs"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 56 - "WatchPartyState"
Cohesion: 0.12
Nodes (25): clock(), close_all(), close_player(), control(), DEFAULT_PARTY_VOLUME, format_clock(), install(), join_party() (+17 more)

### Community 57 - "media.rs"
Cohesion: 0.11
Nodes (13): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+5 more)

### Community 58 - "Playlist"
Cohesion: 0.11
Nodes (11): format_progress_bar(), PlaybackStatus, Loading, Paused, Playing, Stopped, Playlist, playlist_navigation_and_repeat_modes() (+3 more)

### Community 59 - "mumina_loopback.cpp"
Cohesion: 0.11
Nodes (25): to_chat_message_view(), SharedFilesHandle, to_view(), unsupported(), can_manage_shared_file(), SharedFileDto, ChatMessageDto, PublicKeyBytes (+17 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.10
Nodes (14): check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility, Compatible (+6 more)

### Community 61 - "FilesUi"
Cohesion: 0.06
Nodes (64): apply_speed_limits(), cancel_transfer(), clear_transfer_if(), error(), format_speed(), fraction(), go_to_message(), next_upload() (+56 more)

### Community 62 - "BotCommand"
Cohesion: 0.09
Nodes (23): ControllerEvent, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, DrawGame, SharedFilesChanged, on_draw_game_event() (+15 more)

### Community 63 - "media_player/mod.rs"
Cohesion: 0.11
Nodes (19): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec (+11 more)

### Community 64 - "media.rs"
Cohesion: 0.09
Nodes (27): DrawCustomWord, DrawGameSettings, DrawGameState, DrawPlayerInfo, MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS, MAX_DRAW_WORD_CHARS, CustomWord (+19 more)

### Community 65 - "pathbuf"
Cohesion: 0.11
Nodes (10): Bundle, .ALL, Bot, Server, VERSION_FILE, Result, bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE (+2 more)

### Community 66 - "updater.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 67 - "ServerStore"
Cohesion: 0.09
Nodes (13): answer(), handle_files_stream(), channel_crud_and_persistence(), sanitize_channel_description(), sanitize_channel_name(), ServerStore, generate(), handle_thumbnail_stream() (+5 more)

### Community 68 - "mumina-update/src/main.rs"
Cohesion: 0.17
Nodes (12): WatchPartyAction, Pause, Play, Seek, WatchPartyState, ActiveWatchParty, handle_watch_party_message(), party() (+4 more)

### Community 69 - "MfmPlayer"
Cohesion: 0.05
Nodes (32): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+24 more)

### Community 70 - "draw.rs"
Cohesion: 0.05
Nodes (30): DrawUi, FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, DRAW_TIMES, DrawUi (+22 more)

### Community 71 - "draw/view.rs"
Cohesion: 0.16
Nodes (26): ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension(), file(), filtering_sorting_and_counts() (+18 more)

### Community 72 - "draw_game/engine.rs"
Cohesion: 0.15
Nodes (25): on_snapshot(), apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release() (+17 more)

### Community 73 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.11
Nodes (27): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardGuard, CloseClipboard(), copy_global_bytes(), DragQueryFileW(), FILE_LIST_MIMES (+19 more)

### Community 74 - "BotCommand"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 75 - "x11.rs"
Cohesion: 0.08
Nodes (18): compute_rms_db(), INTERNAL_SAMPLE_RATE_HZ, sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback(), DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir() (+10 more)

### Community 76 - "mumina-update/src/main.rs"
Cohesion: 0.18
Nodes (12): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+4 more)

### Community 77 - "SessionEvent"
Cohesion: 0.15
Nodes (10): OpQueue, queue_merges_extends(), sanitize_op(), DrawOp, Clear, Extend, Fill, Redo (+2 more)

### Community 78 - "sink.rs"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 80 - "with"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 81 - "store.rs"
Cohesion: 0.09
Nodes (11): LIBRARY_EVENT_CAPACITY, LibraryRemoval, Deleted, KeptInChat, LISTED_FILE_SELECT, notify_resync(), read_listed_row(), load_attachment_meta_in_tx() (+3 more)

### Community 82 - "h264.rs"
Cohesion: 0.12
Nodes (10): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, PlayerEntry (+2 more)

### Community 83 - "bridge_e2e.rs"
Cohesion: 0.15
Nodes (11): bundle_relative(), extract(), is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version() (+3 more)

### Community 84 - "ControlMessage"
Cohesion: 0.07
Nodes (29): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+21 more)

### Community 85 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.17
Nodes (5): LiveWatchParty, party(), registry_ignores_stale_revisions_and_backdates_by_half_rtt(), WatchPartyRegistry, WatchPartyView

### Community 86 - "with"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 87 - "mumina_music_bot.rs"
Cohesion: 0.13
Nodes (9): SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, ShareAudioDecoder, ShareAudioEncoder, stereo_opus_round_trip_keeps_the_tone(), synthetic_source_is_paced_in_real_time() (+1 more)

### Community 88 - "media_player/session.rs"
Cohesion: 0.16
Nodes (16): MediaPlayerInfo, MediaPlayerOptions, ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES (+8 more)

### Community 89 - "SessionEvent"
Cohesion: 0.10
Nodes (22): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+14 more)

### Community 90 - "draw_game/mod.rs"
Cohesion: 0.16
Nodes (11): DrawGameSummary, CHOOSE_TIME, MAX_PLAYERS, REVEAL_TIME, deliver(), event(), handle_draw_game_request(), Outbound (+3 more)

### Community 91 - "release.rs"
Cohesion: 0.19
Nodes (3): clamp_u8(), DrawingSurface, Rect

### Community 92 - "ScreenCapturer"
Cohesion: 0.07
Nodes (16): ActiveLocalShare, ClientController, list_linux_sources(), list_x11_monitors(), list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer (+8 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.13
Nodes (7): list_audio_devices(), ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 94 - "deserialize"
Cohesion: 0.16
Nodes (10): BOT_SAMPLE_RATE_HZ, Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session() (+2 more)

### Community 95 - "release.rs"
Cohesion: 0.19
Nodes (22): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+14 more)

### Community 96 - "mumina_music_bot.rs"
Cohesion: 0.17
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 97 - "mumina-bot/src/main.rs"
Cohesion: 0.16
Nodes (7): DEFAULT_REPO, Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version(), ReleaseSource

### Community 98 - "encode_cbor_frame"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 99 - "TransferObserver"
Cohesion: 0.30
Nodes (10): download_to_path_chunked(), download_to_path_legacy(), hash_file_with_progress(), RateLimiter, read_exact_throttled(), SpeedMeter, TransferObserver, upload_file_chunked() (+2 more)

### Community 100 - "sink.rs"
Cohesion: 0.18
Nodes (9): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoPullMode, Decoded, Encoded (+1 more)

### Community 101 - "duration"
Cohesion: 0.13
Nodes (16): main(), resource_dirs(), ClientController, MediaPlayerCommand, Pause, Play, Seek, SetVolume (+8 more)

### Community 102 - "MffEncoderConfig"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 103 - "MffEncoderConfig"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 105 - "FilesFrame"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 107 - "vad_calibration.rs"
Cohesion: 0.24
Nodes (5): decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 108 - "windows_dxgi.rs"
Cohesion: 0.18
Nodes (17): open_with_address(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 109 - "x11.rs"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 110 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 111 - "MffEncoderConfig"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 112 - "windows_dxgi.rs"
Cohesion: 0.18
Nodes (12): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), synthetic_cover_jpeg() (+4 more)

### Community 113 - "src/signature.rs"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 114 - "format_cert_fingerprint"
Cohesion: 0.26
Nodes (19): auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), connect(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads() (+11 more)

### Community 115 - "path"
Cohesion: 0.14
Nodes (12): Cli, main(), pick_channel(), run_session(), MusicBotCore, MusicEngineConfig, decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES (+4 more)

### Community 116 - "draw.rs"
Cohesion: 0.13
Nodes (9): CHECKPOINT_EVERY, FILL_TOLERANCE, js_round(), js_rounding_matches_math_round(), MAX_CHECKPOINTS, MAX_DIAMETER_PX, replay_reproduces_identical_pixels(), stroke() (+1 more)

### Community 117 - "DrawGamePhase"
Cohesion: 0.12
Nodes (18): DrawGamePhase, Choosing, Drawing, GameOver, Lobby, Reveal, DrawTurnEndReason, AllGuessed (+10 more)

### Community 118 - "connect.rs"
Cohesion: 0.16
Nodes (15): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+7 more)

### Community 119 - "env"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 120 - "ActivateHandler"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 121 - "build_tofu_client_config_with_options"
Cohesion: 0.15
Nodes (13): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, QuicConfig (+5 more)

### Community 122 - "jobs"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 123 - "Input"
Cohesion: 0.17
Nodes (15): constrain(), Input, LiveStroke, MIN_POINT_SPACING, preview_path(), shape_points(), ShapeDrag, shapes_constrain_and_double_corners() (+7 more)

### Community 125 - "connect_cancel.rs"
Cohesion: 0.17
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 126 - "thumb.rs"
Cohesion: 0.33
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 127 - "ActivateHandler"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 128 - "settings_map.rs"
Cohesion: 0.22
Nodes (15): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), DPDFNET_MODELS, edits_apply(), f() (+7 more)

### Community 129 - "mumina-protocol/src/draw_game.rs"
Cohesion: 0.14
Nodes (18): canvas_refuses_points_past_the_cap(), CanvasReject, Full, NoEffect, DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH, DRAW_SUBPIXEL, DrawCanvas (+10 more)

### Community 130 - "media_transfer.rs"
Cohesion: 0.10
Nodes (15): MAX_RESUME_ATTEMPTS, open_chunked_download_stream(), read_exact_from_recv(), read_range_chunks(), RemoteMediaReader, RemoteReaderInit, Ready, Unsupported (+7 more)

### Community 132 - "framing.rs"
Cohesion: 0.13
Nodes (6): bind_client_endpoint_for(), bind_server_endpoint(), read_stream_kind(), read_video_frame(), write_video_frame(), quic_video_track_uni_stream_round_trip()

### Community 133 - "mumina-client-core"
Cohesion: 0.12
Nodes (14): ClientController, DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join (+6 more)

### Community 134 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 135 - ".down"
Cohesion: 0.26
Nodes (11): Action, Emit, None, Pick, Preview, clamp_point(), eraser_fill_and_picker(), stroke_gesture_emits_stroke_extends_and_final_repeat() (+3 more)

### Community 136 - "share_audio.rs"
Cohesion: 0.15
Nodes (17): list_apps(), support(), tool_on_path(), list_share_audio_apps(), open_share_audio(), share_audio_support(), ShareAudioApp, ShareAudioCapture (+9 more)

### Community 137 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 138 - "ConnectRequest"
Cohesion: 0.40
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 139 - "bridge_e2e.rs"
Cohesion: 0.23
Nodes (7): MAX_OPUS_PACKET_SAMPLES, bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 140 - "instant"
Cohesion: 0.11
Nodes (11): DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN, position_extrapolates_only_while_playing_and_clamps_to_duration(), state() (+3 more)

### Community 141 - "mumina-video/build.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 142 - "sink.rs"
Cohesion: 0.09
Nodes (25): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, DECODER_QUEUE_FRAMES, frame(), HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN (+17 more)

### Community 143 - "mumina-protocol"
Cohesion: 0.45
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 144 - "X11ScreenCapturer"
Cohesion: 0.17
Nodes (6): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap, XErrorTrap<'a>

### Community 145 - "mumina-client-core"
Cohesion: 0.20
Nodes (8): Tool, Brush, Ellipse, Eraser, Fill, Line, Picker, Rect

### Community 146 - "fuzzy.rs"
Cohesion: 0.38
Nodes (8): is_word_boundary(), match_token(), matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), within_one_edit()

### Community 147 - "DrawChatKind"
Cohesion: 0.25
Nodes (8): DrawChatKind, Chat, Close, Correct, Error, Guess, Insider, System

### Community 148 - "thumbs.rs"
Cohesion: 0.20
Nodes (6): MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), Thumbs

### Community 149 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 150 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 151 - "tests/signature.rs"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 152 - "manifest.json"
Cohesion: 0.52
Nodes (5): connect(), controller(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 153 - "StreamKind"
Cohesion: 0.20
Nodes (9): StreamKind, Control, Files, MediaDownload, MediaDownloadChunked, MediaThumbnail, MediaUpload, MediaUploadChunked (+1 more)

### Community 154 - "mumina-video/build.rs"
Cohesion: 0.24
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 155 - "shared_files.rs"
Cohesion: 0.57
Nodes (6): SharedFilesView, connect(), find(), shared_files_library_end_to_end(), temp_dir(), wait_for()

### Community 157 - "F"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 158 - "Handle"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 159 - "VideoCodec"
Cohesion: 0.29
Nodes (5): VideoCodec, H264, Jpeg, JpegTiles, Opus

### Community 160 - "on"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 161 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 162 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 163 - "UpdateError"
Cohesion: 0.16
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 164 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 165 - "matrix"
Cohesion: 0.60
Nodes (5): strategy, strategy, strategy, fail-fast, matrix

### Community 166 - "format_cert_fingerprint"
Cohesion: 0.25
Nodes (3): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites()

### Community 167 - "matrix"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 168 - "Reader"
Cohesion: 0.22
Nodes (4): poll_readable(), read_with_timeout(), Reader, WaylandClipboard

### Community 179 - "AppCapture"
Cohesion: 0.22
Nodes (3): AppCapture, link_app(), real_pipewire_app_capture()

### Community 181 - "write_cbor_frame"
Cohesion: 0.29
Nodes (4): upload_bytes_chunked(), upload_bytes_legacy(), write_cbor_frame(), write_stream_kind()

### Community 183 - "FilesFrame"
Cohesion: 0.18
Nodes (11): FilesFrame, AddToLibrary, Done, Error, List, Listing, Remove, Removed (+3 more)

### Community 186 - "dpdfnet_controller.rs"
Cohesion: 0.28
Nodes (6): DenoiserBackend, Bypass, DpdfNet, controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 187 - "screen_share_audio.rs"
Cohesion: 0.16
Nodes (10): ConnectResult, Connected, TofuMismatch, TofuPrompt, identity_export_import_persists_and_rejects_invalid(), temp_dir(), connect(), temp_dir() (+2 more)

### Community 188 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 189 - "MffOutFormat"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

### Community 191 - "share_audio_tx.rs"
Cohesion: 0.31
Nodes (6): SHARE_AUDIO_RATE_HZ, AUDIO_QUEUE_PACKETS, AudioTxParams, MAX_BACKLOG_SAMPLES, run(), spawn_share_audio()

### Community 202 - "ChatFrame"
Cohesion: 0.25
Nodes (8): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage

### Community 203 - ".start_screen_share"
Cohesion: 0.43
Nodes (3): ClientController, OpenedShareAudio, ShareAudioRequest

### Community 205 - "WriterEvent"
Cohesion: 0.50
Nodes (4): WriterEvent, Audio, Restart, Video

### Community 213 - "Action"
Cohesion: 0.33
Nodes (4): Action, Clear, Fill, Stroke

## Knowledge Gaps
- **512 isolated node(s):** `File`, `Bytes`, `Loading`, `Ready`, `Failed` (+507 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1492 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **44 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `SessionId` to `mumina-protocol/src/draw_game.rs`, `mumina-protocol/src/lib.rs`, `share_audio.rs`, `ClientController`, `encoder.rs`, `instant`, `src/view.rs`, `sink.rs`, `ClientSettings`, `src/engine.rs`, `dpdfnet.rs`, `mumina-protocol/src/lib.rs`, `server.rs`, `screen_share.rs`, `ChannelId`, `mumina-client-core/src/lib.rs`, `draw/window.rs`, `JitterBuffer`, `server.rs`, `server.rs`, `mumina_ffmpeg.cpp`, `src/controller.rs`, `media.rs`, `share_audio_tx.rs`, `media.rs`, `media_player/mod.rs`, `mumina-update/src/main.rs`, `.start_screen_share`, `ControlMessage`, `mumina-client-core/src/watch_party.rs`, `SessionEvent`, `draw_game/mod.rs`, `ScreenCapturer`, `deserialize`, `release.rs`, `encode_cbor_frame`, `sink.rs`, `duration`, `VideoSinkHub`, `DrawGamePhase`, `env`?**
  _High betweenness centrality (0.058) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `File`, `Bytes`, `Loading` to the rest of the system?**
  _512 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientError` be split into smaller, more focused modules?**
  _Cohesion score 0.06196078431372549 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `jpeg.rs` to `mumina-protocol/src/draw_game.rs`, `media_transfer.rs`, `blobs.rs`, `mumina-client-core`, `ClientController`, `encoder.rs`, `instant`, `src/view.rs`, `sink.rs`, `App`, `mumina-audio/src/lib.rs`, `src/engine.rs`, `dpdfnet.rs`, `mumina-protocol/src/lib.rs`, `SessionId`, `server.rs`, `media_output.rs`, `hw/mod.rs`, `ChannelId`, `draw/window.rs`, `JitterBuffer`, `MusicCommand`, `mumina_ffmpeg.cpp`, `src/controller.rs`, `write_cbor_frame`, `mumina_loopback.cpp`, `draw_game/engine.rs`, `share_audio_tx.rs`, `media.rs`, `media_player/mod.rs`, `ServerStore`, `mumina-update/src/main.rs`, `draw/view.rs`, `ChatFrame`, `.party_session`, `store.rs`, `ControlMessage`, `mumina-client-core/src/watch_party.rs`, `.drop_party_player_outside`, `SessionEvent`, `draw_game/mod.rs`, `deserialize`, `TransferObserver`, `duration`, `path`?**
  _High betweenness centrality (0.054) - this node is a cross-community bridge._
- **Should `MfmPlayer` be split into smaller, more focused modules?**
  _Cohesion score 0.05547785547785548 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `media_output.rs` to `media_transfer.rs`, `framing.rs`, `mumina-client-core`, `instant`, `mumina-net/src/lib.rs`, `mumina-audio/src/lib.rs`, `src/engine.rs`, `dpdfnet.rs`, `screen_share.rs`, `ChannelId`, `jpeg.rs`, `mixer.rs`, `write_cbor_frame`, `src/controller.rs`, `mumina_loopback.cpp`, `draw_game/engine.rs`, `BotCommand`, `.start_screen_share`, `.party_session`, `h264.rs`, `media_player/session.rs`, `SessionEvent`, `ScreenCapturer`, `bot_e2e.rs`, `TransferObserver`, `duration`, `FilesFrame`, `connect_cancel.rs`?**
  _High betweenness centrality (0.038) - this node is a cross-community bridge._