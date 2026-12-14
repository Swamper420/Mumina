# Graph Report - Mumina  (2026-12-14)

## Corpus Check
- 246 files · ~318,567 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 134 file(s) not represented in the graph (top: .opus 70, .slint 47, (none) 4)
- WARNING: 134 of 537 files seen (25%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 6407 nodes · 17135 edges · 285 communities (180 shown, 105 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 717 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `c4c8540d`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- settings_ui.rs
- MediaAudioShared
- ClientError
- settings.rs
- normalizer.rs
- mumina-crypto/src/lib.rs
- session.rs
- env
- mumina-client-core/src/draw_game.rs
- bridge/mod.rs
- store.rs
- mumina-client-core/src/lib.rs
- src/controller.rs
- server.rs
- model_install.rs
- mumina_ffmpeg.cpp
- words.rs
- package.json
- NetError
- engine.rs
- controller.rs
- media_player/session.rs
- settings.rs
- ServerError
- voice_loopback.rs
- session.rs
- capture/linux.rs
- NetError
- encoder.rs
- mumina-bot/src/main.rs
- framing.rs
- ServerError
- desktop/src/music/mod.rs
- src/controller.rs
- App.tsx
- AudioError
- BotError
- build_tofu_client_config_with_options
- mixer.rs
- draw.rs
- MusicSource
- NetError
- ControlMessage
- mixer.rs
- VoiceDatagram
- VideoError
- hotkeys/linux.rs
- Mumina Self-Hosting & Packaging Guide
- clipboard.rs
- X11ScreenCapturer
- DrawingBoard.tsx
- DrawGamePhase
- VideoError
- mumina-client-core
- voice_loopback.rs
- duration
- share_audio/mod.rs
- ModelAutoInstallState
- manifest.json
- format_cert_fingerprint
- store.rs
- VideoSink
- tests/draw_game.rs
- on
- ClientEngine
- NetError
- chat.rs
- voice.rs
- DecodedPixelFormat
- model_install.rs
- sink.rs
- SessionId
- hotkeys/linux.rs
- SessionId
- vad_calibration.rs
- draw_game/mod.rs
- VideoFrame
- SessionEvent
- music/controller.rs
- bot.rs
- CueRouter
- .encode
- W
- ChatFrame
- video_protocol.rs
- Tool
- MffEncoderConfig
- src/controller.rs
- mumina_music_bot.rs
- notify.rs
- mumina-net/src/lib.rs
- MfmInfo
- ClientBootstrapState
- mumina-client-core/src/draw_game.rs
- music_bot_e2e.rs
- mumina-video/build.rs
- BypassDenoiser
- .draw_game_request
- collaboration/draw_game.rs
- ControlMessage
- DrawChatKind
- draw_game/mod.rs
- mumina_bot_bridge.rs
- pathbuf
- VideoSinkHub
- TeeGuard
- x11.rs
- instant
- DrawOp
- ScreenSharePane.tsx
- mumina-protocol/src/draw_game.rs
- music/controller.rs
- tests.rs
- engine_tests.rs
- models.rs
- package-desktop
- bridge_e2e.rs
- mumina-client-core/src/lib.rs
- MediaPlayerCommand
- MusicRequest
- with
- package-bot-linux
- MediaPlayerOptions
- DrawUi
- mumina-update/src/main.rs
- screen_sharing.rs
- with
- TransferPhase
- ActivateHandler
- DrawGameApp.tsx
- publish-release
- DelayEstimator
- arc
- artist.rs
- PlayerShared
- publish-release
- mumina-audio/src/lib.rs
- default.json
- join_watch_party
- upload_media
- v0.1.0-alpha.2.md
- include
- v0.1.0-alpha.1.md
- DrawGamePhase
- sink.rs
- env
- PlaybackClock
- dpdfnet_controller.rs
- check_for_update
- tests/media_playback.rs
- handleSplitterMouseDown
- models.rs
- Mumina Self-Hosting & Packaging Guide
- include
- browser.rs
- fuzzy.rs
- pathbuf
- blobs.rs
- model_auto_install.rs
- publish-release
- jobs
- v0.1.0-alpha.2.md
- v0.1.0-alpha.1.md
- package-server-linux
- MffSrcFormat
- manifest.json
- TofuProbePolicy
- build-appimage.sh
- ClipboardAttachment
- StreamKind
- ChatFrame
- duration
- dpdfnet_controller.rs
- render.py
- SoundCue
- CachedTrack
- scroll.rs
- share_audio.rs
- draw_surface/tests.rs
- super
- draw/selection.rs
- mumina_bot_bridge.rs
- mumina-bot/src/main.rs
- PlayerShared
- connect_cancel.rs
- tests/signature.rs
- next_event_matching

## God Nodes (most connected - your core abstractions)
1. `App` - 344 edges
2. `ClientError` - 212 edges
3. `SessionId` - 200 edges
4. `ChannelId` - 153 edges
5. `BotError` - 149 edges
6. `ClientSession` - 123 edges
7. `ClientController` - 113 edges
8. `Bot` - 92 edges
9. `ServerError` - 91 edges
10. `ClientSnapshot` - 89 edges

## Surprising Connections (you probably didn't know these)
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `channel_name()` --references--> `ClientSnapshot`  [EXTRACTED]
  apps/desktop/src/ui_util.rs → crates/mumina-client-core/src/controller.rs
- `where_text()` --references--> `SharedFileView`  [EXTRACTED]
  apps/desktop/src/files/view.rs → crates/mumina-client-core/src/controller/files.rs
- `flush()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui/autosave.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `key_name()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-protocol/src/bot_panel.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/bot_panel.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/bot_panel.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`

## Communities (285 total, 105 thin omitted)

### Community 0 - "settings_ui.rs"
Cohesion: 0.06
Nodes (54): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+46 more)

### Community 1 - "MediaAudioShared"
Cohesion: 0.11
Nodes (10): status_code(), ImportRun, MusicWin, MusicWin, links_and_searches_are_told_apart(), MusicWin, looks_like_link(), placement_of() (+2 more)

### Community 2 - "ClientError"
Cohesion: 0.05
Nodes (35): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+27 more)

### Community 3 - "settings.rs"
Cohesion: 0.08
Nodes (43): cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, latest(), newer(), search_all() (+35 more)

### Community 4 - "normalizer.rs"
Cohesion: 0.05
Nodes (41): configure_portal_output(), extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors() (+33 more)

### Community 5 - "mumina-crypto/src/lib.rs"
Cohesion: 0.08
Nodes (34): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, builds_channel_search_and_releases_urls(), json_entry_to_channel(), json_entry_to_release(), normalize_youtube_url(), parse_channel_releases_json() (+26 more)

### Community 6 - "session.rs"
Cohesion: 0.24
Nodes (19): encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads(), streaming_media_player_plays_and_seeks_over_chunked_download(), temp_dir(), connect() (+11 more)

### Community 7 - "env"
Cohesion: 0.06
Nodes (56): artist(), build_panel(), cached_track_view(), DRIFT_MS, entry_from_saved(), index(), is_playlist_link(), is_quick() (+48 more)

### Community 8 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.13
Nodes (13): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DRAW_CRITICAL_TIME_MS, DrawGameChange, LocalDrawGame, low_time_cue_does_not_repeat_when_state_refreshes(), state() (+5 more)

### Community 9 - "bridge/mod.rs"
Cohesion: 0.16
Nodes (24): SharedFileDto, decode_attachment_meta(), is_valid_media_id(), chat_attachments_are_listed_while_their_message_lives(), check_manage(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions() (+16 more)

### Community 10 - "store.rs"
Cohesion: 0.05
Nodes (47): after_model_installed(), ClientController, install_selected(), model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet() (+39 more)

### Community 11 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (28): budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), frame_loop(), spawn_rgba_watch(), composites_full_jpeg_then_tiles() (+20 more)

### Community 12 - "src/controller.rs"
Cohesion: 0.10
Nodes (16): AudioDeviceInventory, list_audio_devices(), DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex() (+8 more)

### Community 13 - "server.rs"
Cohesion: 0.04
Nodes (67): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+59 more)

### Community 14 - "model_install.rs"
Cohesion: 0.07
Nodes (18): apply_snapshot(), apply_telemetry(), hotkey_warning(), is_connected(), meter_level(), meter_maps_db_range(), on_disconnected(), peer_row() (+10 more)

### Community 15 - "mumina_ffmpeg.cpp"
Cohesion: 0.05
Nodes (33): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+25 more)

### Community 16 - "words.rs"
Cohesion: 0.06
Nodes (27): AudioDeviceInfo, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), Denoiser, DenoiserStatus, Bypassed (+19 more)

### Community 17 - "package.json"
Cohesion: 0.06
Nodes (28): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+20 more)

### Community 18 - "NetError"
Cohesion: 0.05
Nodes (26): BotAudioMode, MusicStereo, VoiceMono, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+18 more)

### Community 19 - "engine.rs"
Cohesion: 0.10
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 20 - "controller.rs"
Cohesion: 0.07
Nodes (22): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+14 more)

### Community 21 - "media_player/session.rs"
Cohesion: 0.04
Nodes (38): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, AudioError, Capture, Codec, Denoiser (+30 more)

### Community 22 - "settings.rs"
Cohesion: 0.06
Nodes (45): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+37 more)

### Community 23 - "ServerError"
Cohesion: 0.08
Nodes (25): ChatMessageDto, HistoryQuery, After, Around, Search, ServerError, Crypto, Io (+17 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.04
Nodes (38): ShareAudioCapture, ActiveLocalShare, ClientController, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay() (+30 more)

### Community 25 - "session.rs"
Cohesion: 0.12
Nodes (15): set_hotkey(), create_hotkey_backend(), HotkeyBackend, HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind() (+7 more)

### Community 26 - "capture/linux.rs"
Cohesion: 0.09
Nodes (25): MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS, CustomWord, MAX_CUSTOM_WORDS_TOTAL, builtin_list_is_clean_and_unique(), builtin_words(), BUILTIN_WORDS_TXT, clean_custom_word() (+17 more)

### Community 27 - "NetError"
Cohesion: 0.07
Nodes (24): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram(), write_video_frame() (+16 more)

### Community 28 - "encoder.rs"
Cohesion: 0.10
Nodes (23): candidate_ordering_respects_preference_and_forced_name(), encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly, fit_dimensions(), fit_dimensions_is_even_and_never_upscales() (+15 more)

### Community 29 - "mumina-bot/src/main.rs"
Cohesion: 0.12
Nodes (24): BotPanelEntry, BotPanelFrame, Error, Incoming, Removed, Reply, Request, Respond (+16 more)

### Community 30 - "framing.rs"
Cohesion: 0.06
Nodes (27): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+19 more)

### Community 31 - "ServerError"
Cohesion: 0.06
Nodes (43): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+35 more)

### Community 32 - "desktop/src/music/mod.rs"
Cohesion: 0.10
Nodes (29): ART_PX, bar_request(), install(), Local, MusicUi, on_changed(), on_snapshot(), parse_thumb_id() (+21 more)

### Community 33 - "src/controller.rs"
Cohesion: 0.06
Nodes (13): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+5 more)

### Community 35 - "AudioError"
Cohesion: 0.12
Nodes (23): AttachmentMetaDto, is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause (+15 more)

### Community 36 - "BotError"
Cohesion: 0.07
Nodes (33): clockwise_and_reflected(), Mapping, canvas_refuses_points_past_the_cap(), CanvasReject, Full, NoEffect, DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH (+25 more)

### Community 37 - "build_tofu_client_config_with_options"
Cohesion: 0.08
Nodes (27): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+19 more)

### Community 38 - "mixer.rs"
Cohesion: 0.08
Nodes (23): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+15 more)

### Community 39 - "draw.rs"
Cohesion: 0.07
Nodes (13): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, CHECKPOINT_EVERY, FILL_TOLERANCE, MAX_CHECKPOINTS, MAX_DIAMETER_PX (+5 more)

### Community 40 - "MusicSource"
Cohesion: 0.14
Nodes (10): After, MusicWin, MusicSource, History, Library, Link, Playlist, PlaylistItem (+2 more)

### Community 41 - "NetError"
Cohesion: 0.13
Nodes (24): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+16 more)

### Community 42 - "ControlMessage"
Cohesion: 0.12
Nodes (28): label(), models(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove (+20 more)

### Community 43 - "mixer.rs"
Cohesion: 0.13
Nodes (5): DrawGame, Effects, Player, remaining_ms(), WordPick

### Community 44 - "VoiceDatagram"
Cohesion: 0.06
Nodes (46): BridgePeer, ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError (+38 more)

### Community 45 - "VideoError"
Cohesion: 0.05
Nodes (48): parse_ppm_p6(), open_screen_capturer(), SyntheticScreenCapturer, open_windows_capturer(), blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly() (+40 more)

### Community 46 - "hotkeys/linux.rs"
Cohesion: 0.14
Nodes (13): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+5 more)

### Community 47 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.07
Nodes (34): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+26 more)

### Community 48 - "clipboard.rs"
Cohesion: 0.11
Nodes (28): apply_status(), clock(), close_all(), close_player(), control(), install(), join_party(), leave_party() (+20 more)

### Community 49 - "X11ScreenCapturer"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 50 - "DrawingBoard.tsx"
Cohesion: 0.16
Nodes (21): channels_are_bound_and_controls_independent(), command(), display(), download(), enqueue(), Item, Job, Download (+13 more)

### Community 51 - "DrawGamePhase"
Cohesion: 0.12
Nodes (18): DrawGamePhase, Choosing, Drawing, GameOver, Lobby, Reveal, DrawTurnEndReason, AllGuessed (+10 more)

### Community 52 - "VideoError"
Cohesion: 0.05
Nodes (42): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), attach() (+34 more)

### Community 53 - "mumina-client-core"
Cohesion: 0.07
Nodes (23): read_cbor_frame(), write_cbor_frame(), handle_word_lists_stream(), answer(), handle_files_stream(), broadcast_chat(), broadcast_control(), handle_chat_stream() (+15 more)

### Community 54 - "voice_loopback.rs"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 55 - "duration"
Cohesion: 0.10
Nodes (12): entry_from_cached(), entry_from_resolved(), ResolvedLinkPlaylist, duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), Playlist, playlist_navigation_and_repeat_modes() (+4 more)

### Community 56 - "share_audio/mod.rs"
Cohesion: 0.15
Nodes (12): download_bytes_chunked(), MAX_RESUME_ATTEMPTS, open_chunked_download_stream(), probe_details(), read_exact_from_recv(), read_range_chunks(), RemoteMediaReader, RemoteReaderInit (+4 more)

### Community 57 - "ModelAutoInstallState"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 58 - "manifest.json"
Cohesion: 0.16
Nodes (7): MediaPlayerOptions, poisoned(), OpenReply, run(), spawn_bytes(), spawn_reader(), spawn_with()

### Community 59 - "format_cert_fingerprint"
Cohesion: 0.12
Nodes (18): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownVideoCodec (+10 more)

### Community 60 - "store.rs"
Cohesion: 0.05
Nodes (32): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+24 more)

### Community 61 - "VideoSink"
Cohesion: 0.09
Nodes (12): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+4 more)

### Community 62 - "tests/draw_game.rs"
Cohesion: 0.20
Nodes (4): MusicBotEngine, Origin, Chat, Panel

### Community 63 - "on"
Cohesion: 0.11
Nodes (28): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardGuard, CloseClipboard(), copy_global_bytes(), DragQueryFileW(), FILE_LIST_MIMES (+20 more)

### Community 64 - "ClientEngine"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 65 - "NetError"
Cohesion: 0.05
Nodes (31): DownloadedMedia, audio_config(), ClientController, ClientController, ClientController, ClientController, ClientController, WatchPartyPlayerView (+23 more)

### Community 66 - "chat.rs"
Cohesion: 0.18
Nodes (12): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+4 more)

### Community 67 - "voice.rs"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 68 - "DecodedPixelFormat"
Cohesion: 0.11
Nodes (26): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+18 more)

### Community 69 - "model_install.rs"
Cohesion: 0.18
Nodes (14): check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility, Compatible (+6 more)

### Community 70 - "sink.rs"
Cohesion: 0.08
Nodes (33): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+25 more)

### Community 71 - "SessionId"
Cohesion: 0.10
Nodes (35): History, history_groups_typing(), ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension() (+27 more)

### Community 72 - "hotkeys/linux.rs"
Cohesion: 0.10
Nodes (26): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+18 more)

### Community 73 - "SessionId"
Cohesion: 0.11
Nodes (28): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+20 more)

### Community 74 - "vad_calibration.rs"
Cohesion: 0.07
Nodes (39): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+31 more)

### Community 75 - "draw_game/mod.rs"
Cohesion: 0.12
Nodes (12): DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate, UPLINK_REPORT_INTERVAL_MS (+4 more)

### Community 76 - "VideoFrame"
Cohesion: 0.09
Nodes (13): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command (+5 more)

### Community 77 - "SessionEvent"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 78 - "music/controller.rs"
Cohesion: 0.10
Nodes (17): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+9 more)

### Community 79 - "bot.rs"
Cohesion: 0.10
Nodes (10): Action, Clear, Fill, Paste, Stroke, DrawingSurface, js_round(), DrawingSurface (+2 more)

### Community 80 - "CueRouter"
Cohesion: 0.20
Nodes (3): AudioCueHandle, CueRouter, router_syncs_sound_cues_flag_and_ignores_when_disabled()

### Community 81 - ".encode"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 82 - "W"
Cohesion: 0.21
Nodes (3): W, focus(), Host<W>

### Community 83 - "ChatFrame"
Cohesion: 0.22
Nodes (9): download_to_path_chunked(), hash_file_with_progress(), RateLimiter, read_exact_throttled(), SpeedMeter, TransferObserver, upload_file_chunked(), UploadOutcome (+1 more)

### Community 84 - "video_protocol.rs"
Cohesion: 0.06
Nodes (31): SORTS, cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), migrate_tracks_columns(), move_file() (+23 more)

### Community 87 - "Tool"
Cohesion: 0.15
Nodes (11): Tool, Brush, Ellipse, Eraser, Fill, Lasso, Line, Picker (+3 more)

### Community 88 - "MffEncoderConfig"
Cohesion: 0.10
Nodes (11): BotPanels, Failed, IncomingPanelRequest, Inner, live(), LivePanel, lock(), on_frame() (+3 more)

### Community 89 - "src/controller.rs"
Cohesion: 0.07
Nodes (30): LiveAudioParams, to_chat_message_view(), connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ControllerEvent (+22 more)

### Community 90 - "mumina_music_bot.rs"
Cohesion: 0.23
Nodes (5): Cli, main(), pick_channel(), run_session(), BotConfig

### Community 91 - "notify.rs"
Cohesion: 0.27
Nodes (8): CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS, on_chat_message(), preview_formats_text_attachments_and_truncates(), send_dbus_notification(), send_os_notification(), truncate_chars()

### Community 92 - "mumina-net/src/lib.rs"
Cohesion: 0.09
Nodes (13): Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, run() (+5 more)

### Community 93 - "MfmInfo"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 94 - "ClientBootstrapState"
Cohesion: 0.11
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, ControlError (+13 more)

### Community 95 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.21
Nodes (10): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+2 more)

### Community 96 - "music_bot_e2e.rs"
Cohesion: 0.11
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+9 more)

### Community 97 - "mumina-video/build.rs"
Cohesion: 0.10
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 98 - "BypassDenoiser"
Cohesion: 0.13
Nodes (8): DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version(), ReleaseSource

### Community 99 - ".draw_game_request"
Cohesion: 0.18
Nodes (14): done(), failed(), MusicBotEngine, plural(), MusicBotEngine, read_song_chunk(), song_chunks_cover_the_file_exactly(), song_file_name() (+6 more)

### Community 100 - "collaboration/draw_game.rs"
Cohesion: 0.44
Nodes (6): DrawGameView, controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 101 - "ControlMessage"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 102 - "DrawChatKind"
Cohesion: 0.25
Nodes (8): DrawChatKind, Chat, Close, Correct, Error, Guess, Insider, System

### Community 103 - "draw_game/mod.rs"
Cohesion: 0.08
Nodes (32): DrawGameEnvelope, DrawGameEvent, Canvas, Chat, Closed, Draw, Listed, State (+24 more)

### Community 104 - "mumina_bot_bridge.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 105 - "pathbuf"
Cohesion: 0.38
Nodes (3): poll_readable(), read_with_timeout(), receive_drop()

### Community 106 - "VideoSinkHub"
Cohesion: 0.03
Nodes (18): ChatHistoryPageRaw, ClientSession, ConnectParams, PendingHistoryMap, ChatError, SessionNetworkStats, VideoTrackSender, DrawGameSummary (+10 more)

### Community 107 - "TeeGuard"
Cohesion: 0.14
Nodes (17): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+9 more)

### Community 108 - "x11.rs"
Cohesion: 0.14
Nodes (7): write_stereo_frame(), MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 109 - "instant"
Cohesion: 0.14
Nodes (5): init(), open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 110 - "DrawOp"
Cohesion: 0.22
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 111 - "ScreenSharePane.tsx"
Cohesion: 0.16
Nodes (15): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+7 more)

### Community 112 - "mumina-protocol/src/draw_game.rs"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 113 - "music/controller.rs"
Cohesion: 0.17
Nodes (10): MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE, PlaybackStatus, Loading, Paused (+2 more)

### Community 114 - "tests.rs"
Cohesion: 0.16
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 115 - "engine_tests.rs"
Cohesion: 0.18
Nodes (19): verify, steps, steps, steps, if, name, run, uses (+11 more)

### Community 116 - "models.rs"
Cohesion: 0.14
Nodes (11): bundle_relative(), extract(), is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version() (+3 more)

### Community 117 - "package-desktop"
Cohesion: 0.04
Nodes (57): App, install(), on_event(), start_event_pump(), on_updated(), on_window_event(), receive_drops(), open_with_address() (+49 more)

### Community 118 - "bridge_e2e.rs"
Cohesion: 0.06
Nodes (18): AudioEngine, AudioEngineConfig, build_denoiser(), DenoiserEngineConfig, handle_playback_cmd(), OnePoleHpf, PlaybackCommand, Clear (+10 more)

### Community 119 - "mumina-client-core/src/lib.rs"
Cohesion: 0.05
Nodes (57): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+49 more)

### Community 120 - "MediaPlayerCommand"
Cohesion: 0.40
Nodes (5): MediaPlayerCommand, Pause, Play, Seek, SetVolume

### Community 121 - "MusicRequest"
Cohesion: 0.04
Nodes (45): PANEL_REQUEST_TIMEOUT, PANEL_SLOW_REQUEST_TIMEOUT, BotPanels, SavedBotSong, SongFileInfo, BotPanelsHandle, link_and_search_requests_wait_longer(), panel_request_timeout() (+37 more)

### Community 122 - "with"
Cohesion: 0.11
Nodes (27): drop_files(), ensure_unzoomed(), GetCursorPos(), hwnd(), install(), is_printable(), is_zoomed(), IsZoomed() (+19 more)

### Community 123 - "package-bot-linux"
Cohesion: 0.19
Nodes (8): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change()

### Community 124 - "MediaPlayerOptions"
Cohesion: 0.06
Nodes (32): encoder_free(), mff_decoder_flush(), mff_decoder_hw_name(), mff_encoder_close(), MffDecoder, ctx, frame, hw_device (+24 more)

### Community 125 - "DrawUi"
Cohesion: 0.14
Nodes (4): DrawUi, DrawUi, DrawUi, wire()

### Community 126 - "mumina-update/src/main.rs"
Cohesion: 0.09
Nodes (18): Bundle, .ALL, Bot, Server, host_arch(), Cli, Context, download_and_stage() (+10 more)

### Community 127 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 128 - "with"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 129 - "TransferPhase"
Cohesion: 0.40
Nodes (5): TransferPhase, Deduplicated, Downloading, Hashing, Uploading

### Community 130 - "ActivateHandler"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 131 - "DrawGameApp.tsx"
Cohesion: 0.23
Nodes (14): escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len(), links_become_markdown_links() (+6 more)

### Community 132 - "publish-release"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 133 - "DelayEstimator"
Cohesion: 0.04
Nodes (58): SharedFilesHandle, to_view(), a_full_listing_page_fits_in_one_frame(), can_manage_shared_file(), files_frames_cbor_round_trip(), FILES_LIST_PAGE, only_the_uploader_or_an_admin_manages_a_file(), sample() (+50 more)

### Community 134 - "arc"
Cohesion: 0.12
Nodes (3): BytesVisitor, deserialize(), serialize()

### Community 135 - "artist.rs"
Cohesion: 0.11
Nodes (23): ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name(), GEN_ARTIST (+15 more)

### Community 136 - "PlayerShared"
Cohesion: 0.14
Nodes (9): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, PlayerEntry (+1 more)

### Community 137 - "publish-release"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 139 - "mumina-audio/src/lib.rs"
Cohesion: 0.27
Nodes (7): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size()

### Community 141 - "default.json"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, steps (+4 more)

### Community 142 - "join_watch_party"
Cohesion: 0.10
Nodes (17): PartyPlayer, run_party_sync(), SYNC_INTERVAL, clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty (+9 more)

### Community 143 - "upload_media"
Cohesion: 0.18
Nodes (24): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+16 more)

### Community 144 - "v0.1.0-alpha.2.md"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 145 - "include"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 146 - "v0.1.0-alpha.1.md"
Cohesion: 0.08
Nodes (15): build_tofu_client_config(), build_tofu_client_config_with_options(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert (+7 more)

### Community 151 - "sink.rs"
Cohesion: 0.06
Nodes (41): ReceivedVideoFrame, AbrDecision, recv_audio(), chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig (+33 more)

### Community 155 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 157 - "dpdfnet_controller.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 158 - "check_for_update"
Cohesion: 0.20
Nodes (7): VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 159 - "tests/media_playback.rs"
Cohesion: 0.38
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 160 - "handleSplitterMouseDown"
Cohesion: 0.38
Nodes (11): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net, mumina-protocol (+3 more)

### Community 162 - "models.rs"
Cohesion: 0.17
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 164 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 165 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 166 - "browser.rs"
Cohesion: 0.07
Nodes (14): choose(), range_toggle_and_reverse(), sync_models(), MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded() (+6 more)

### Community 167 - "fuzzy.rs"
Cohesion: 0.24
Nodes (8): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), is_word_boundary(), match_token(), within_one_edit()

### Community 168 - "pathbuf"
Cohesion: 0.17
Nodes (7): connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound(), build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 170 - "blobs.rs"
Cohesion: 0.06
Nodes (34): chunked_media_frames_round_trip(), ChunkedUploadInit, ChunkedUploadInitResponse, Deduplicated, Err, Ready, ChunkUploadAck, Accepted (+26 more)

### Community 171 - "model_auto_install.rs"
Cohesion: 0.57
Nodes (7): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), changing_models_during_install_checks_the_latest_selection(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 172 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 173 - "jobs"
Cohesion: 0.14
Nodes (13): jobs, package-bot-linux, name, on, pull_request, push, workflow_dispatch, if (+5 more)

### Community 174 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 175 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 176 - "package-server-linux"
Cohesion: 0.28
Nodes (9): package-server-linux, strategy, strategy, if, name, runs-on, strategy, fail-fast (+1 more)

### Community 177 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 178 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 193 - "ClipboardAttachment"
Cohesion: 0.19
Nodes (8): ClipboardUi, reader(), shutdown(), Reader, WaylandClipboard, ClipboardAttachment, FilePath, Image

### Community 196 - "StreamKind"
Cohesion: 0.17
Nodes (10): UnknownStreamKind, StreamKind, BotPanel, Control, DrawWordLists, Files, MediaDownloadChunked, MediaThumbnail (+2 more)

### Community 197 - "ChatFrame"
Cohesion: 0.18
Nodes (12): chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageBroadcast (+4 more)

### Community 202 - "duration"
Cohesion: 0.12
Nodes (15): main(), resource_dirs(), SharedFilesView, find(), shared_files_library_end_to_end(), temp_dir(), wait_for(), temp_dir() (+7 more)

### Community 203 - "dpdfnet_controller.rs"
Cohesion: 0.47
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 204 - "render.py"
Cohesion: 0.27
Nodes (8): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase()

### Community 205 - "SoundCue"
Cohesion: 0.39
Nodes (3): embed_one!, embed_two!, SoundCue

### Community 250 - "CachedTrack"
Cohesion: 0.15
Nodes (5): CachedTrack, safe_file_stem(), AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 252 - "scroll.rs"
Cohesion: 0.16
Nodes (3): chat_scroll_and_prepend(), Headless, message()

### Community 253 - "share_audio.rs"
Cohesion: 0.16
Nodes (3): ClientController, OpenedShareAudio, ShareAudioRequest

### Community 259 - "draw_surface/tests.rs"
Cohesion: 0.39
Nodes (7): cut_rotate_and_resize_are_one_replayable_action(), magic_lasso_picks_only_the_drawing_it_loops_around(), paste_copies_pixels_undoes_and_replays(), replay_reproduces_identical_pixels(), stroke(), strokes_fill_and_undo_follow_protocol_rules(), transparent_paste_leaves_out_the_white_background()

### Community 263 - "super"
Cohesion: 0.09
Nodes (11): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites(), decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists() (+3 more)

### Community 264 - "draw/selection.rs"
Cohesion: 0.15
Nodes (11): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY, HIGHLIGHT, HIGHLIGHT_ALPHA, highlight() (+3 more)

### Community 276 - "mumina_bot_bridge.rs"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 280 - "mumina-bot/src/main.rs"
Cohesion: 0.21
Nodes (7): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 292 - "connect_cancel.rs"
Cohesion: 0.22
Nodes (11): ConnectRequest, ConnectResult, Connected, TofuMismatch, TofuPrompt, black_hole(), open_controller(), request() (+3 more)

### Community 293 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

## Knowledge Gaps
- **660 isolated node(s):** `History`, `Library`, `Link`, `Playlist`, `PlaylistItem` (+655 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1906 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **105 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `package-desktop` to `settings_ui.rs`, `MediaAudioShared`, `settings.rs`, `DrawGameApp.tsx`, `artist.rs`, `draw/selection.rs`, `publish-release`, `mumina-client-core/src/lib.rs`, `model_install.rs`, `session.rs`, `desktop/src/music/mod.rs`, `browser.rs`, `draw.rs`, `MusicSource`, `ControlMessage`, `clipboard.rs`, `DrawingBoard.tsx`, `VideoError`, `ClipboardAttachment`, `DecodedPixelFormat`, `SessionId`, `notify.rs`, `ScreenSharePane.tsx`, `mumina-client-core/src/lib.rs`, `with`, `DrawUi`?**
  _High betweenness centrality (0.082) - this node is a cross-community bridge._
- **Are the 31 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 31 INFERRED edges - model-reasoned connections that need verification._
- **What connects `History`, `Library`, `Link` to the rest of the system?**
  _660 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `settings_ui.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.056140350877192984 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `VoiceDatagram` to `DelayEstimator`, `env`, `mumina-client-core/src/draw_game.rs`, `publish-release`, `store.rs`, `model_install.rs`, `mumina_ffmpeg.cpp`, `join_watch_party`, `package.json`, `NetError`, `engine.rs`, `settings.rs`, `sink.rs`, `voice_loopback.rs`, `mumina-bot/src/main.rs`, `capture/linux.rs`, `mumina-bot/src/main.rs`, `framing.rs`, `desktop/src/music/mod.rs`, `AudioError`, `BotError`, `draw.rs`, `mixer.rs`, `DrawGamePhase`, `mumina-client-core`, `NetError`, `draw_game/mod.rs`, `MffEncoderConfig`, `src/controller.rs`, `ClientBootstrapState`, `ControlMessage`, `draw_game/mod.rs`, `VideoSinkHub`, `bridge_e2e.rs`, `MusicRequest`, `share_audio.rs`?**
  _High betweenness centrality (0.076) - this node is a cross-community bridge._
- **Should `MediaAudioShared` be split into smaller, more focused modules?**
  _Cohesion score 0.10552061495457722 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `VideoSinkHub` to `settings.rs`, `DelayEstimator`, `mumina-client-core/src/draw_game.rs`, `bridge/mod.rs`, `src/controller.rs`, `model_install.rs`, `join_watch_party`, `package.json`, `settings.rs`, `ServerError`, `mumina-bot/src/main.rs`, `voice_loopback.rs`, `sink.rs`, `NetError`, `desktop/src/music/mod.rs`, `App.tsx`, `AudioError`, `BotError`, `blobs.rs`, `VoiceDatagram`, `VideoError`, `mumina-client-core`, `share_audio/mod.rs`, `NetError`, `model_install.rs`, `ChatFrame`, `ChatFrame`, `src/controller.rs`, `mumina_music_bot.rs`, `ClientBootstrapState`, `draw_game/mod.rs`, `mumina-client-core/src/lib.rs`, `MusicRequest`?**
  _High betweenness centrality (0.045) - this node is a cross-community bridge._