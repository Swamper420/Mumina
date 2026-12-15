# Graph Report - Mumina  (2026-12-15)

## Corpus Check
- 257 files · ~327,779 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 136 file(s) not represented in the graph (top: .opus 70, .slint 48, (none) 4)
- WARNING: 136 of 557 files seen (24%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 6498 nodes · 17581 edges · 233 communities (189 shown, 44 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 740 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `fd7b3d1b`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- settings_map.rs
- .state
- mumina-crypto/src/lib.rs
- super
- capture/linux.rs
- music_bot_e2e.rs
- format_cert_fingerprint
- panel.rs
- draw.rs
- ScreenCapturer
- mumina-client-core/src/lib.rs
- share.rs
- ClientEngine
- SoundCue
- ClientController
- mixer.rs
- mumina-audio/src/lib.rs
- bot.rs
- voice.rs
- share_audio_rx.rs
- BotError
- mumina_ffmpeg.cpp
- bridge/mod.rs
- ServerError
- sender.rs
- hotkeys/linux.rs
- draw_game/engine.rs
- mumina-net/src/lib.rs
- screen_share.rs
- instant
- src/engine.rs
- mumina_ffmpeg.cpp
- .drop
- dpdfnet.rs
- Bot
- hw/mod.rs
- DrawOp
- MfmInfo
- mumina-client-core/src/files.rs
- JitterBuffer
- NetError
- draw_input.rs
- word_lists.rs
- SessionId
- ControlMessage
- mumina-video/src/lib.rs
- share_audio/mod.rs
- ffmpeg.rs
- FilesUi
- Mumina Architecture
- ScreenCapturer
- share_audio/mod.rs
- music/window.rs
- server.rs
- audio_file.rs
- media.rs
- media_transfer.rs
- normalizer.rs
- MediaPlayerInfo
- VideoFrame
- draw_game/engine.rs
- media_output.rs
- MusicBotEngine
- mumina-client-core/src/clipboard.rs
- draw_select.rs
- ClientError
- bot_e2e.rs
- capture/windows.rs
- rc
- mumina-client-core/src/chat.rs
- MusicCommand
- SharedFileView
- jpeg.rs
- updater.rs
- share_audio/linux.rs
- video_relay.rs
- ServerError
- MdxCapture
- MuminaActivity
- DrawingSurface
- MuminaFileProvider.java
- screenshot.rs
- .drop_party_player_outside
- music/cache.rs
- VideoSinkHub
- VideoSink
- ShareAudioCapture
- controller/bot_panel.rs
- src/controller.rs
- cues/mod.rs
- files/mod.rs
- clipboard_wayland.rs
- DecodedPixelFormat
- SessionEvent
- draw_surface.rs
- draw/view.rs
- mumina_loopback.cpp
- release.rs
- BotPanelResponse
- duration
- engine_tests.rs
- draw.rs
- draw_game/mod.rs
- h264.rs
- receive_drop
- ClientSession
- decode_loop
- x11.rs
- bridge_e2e.rs
- connect.rs
- DelayEstimator
- path
- MffEncoderConfig
- with
- src/install.rs
- App
- AudioEngine
- FilesUi
- music_bot_e2e.rs
- MusicRequest
- src/window.rs
- StereoResampler
- MffEncoder
- .state
- mumina-update/src/main.rs
- DrawGameRequest
- tests/install.rs
- MuminaVoiceService
- vad_calibration.rs
- jvm.rs
- BotCommand
- mumina-protocol/src/draw_game.rs
- cbor_bytes.rs
- artist.rs
- media_player/mod.rs
- ClientSnapshot
- UpdateError
- tests.rs
- X11ScreenCapturer
- mumina-protocol
- mumina-client-core/src/watch_party.rs
- mumina-protocol/src/bot_panel.rs
- env
- Selection
- jobs
- TransferObserver
- ActivateHandler
- notify.rs
- VideoFrame
- sink.rs
- cue_player.rs
- music/controller.rs
- mumina-update/src/state.rs
- env
- TransferControl
- media_player/tests.rs
- src/signature.rs
- tests/media_playback.rs
- mumina-protocol
- share_audio.rs
- deserialize
- connect_cancel.rs
- Mumina Self-Hosting & Packaging Guide
- include
- desktop/src/music/mod.rs
- fuzzy.rs
- mumina-video/build.rs
- AppCapture
- blobs.rs
- model_auto_install.rs
- publish-release
- on
- v0.1.0-alpha.2.md
- v0.1.0-alpha.1.md
- format_cert_fingerprint
- collaboration/draw_game.rs
- MuminaActivity.java
- MfmItem
- shared_files.rs
- build-appimage.sh
- build-apk.sh
- next_event_matching
- MffSrcFormat
- android_main
- MffOutFormat
- build-ffmpeg.sh
- settings_ui.rs
- render.py
- SoundCue
- pixels.rs
- CachedTrack
- pages.rs
- .start_screen_share
- draw_surface/tests.rs
- Bundle
- draw/selection.rs
- duration
- ChatMessageDto
- VideoError
- screen_sharing.rs
- tests/signature.rs
- ControllerEvent

## God Nodes (most connected - your core abstractions)
1. `App` - 347 edges
2. `ClientError` - 211 edges
3. `SessionId` - 203 edges
4. `ChannelId` - 164 edges
5. `BotError` - 149 edges
6. `ClientSession` - 123 edges
7. `ClientController` - 112 edges
8. `Bot` - 92 edges
9. `ClientSnapshot` - 91 edges
10. `ServerError` - 91 edges

## Surprising Connections (you probably didn't know these)
- `set_pending()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/attach.rs → crates/mumina-client-core/src/chat.rs
- `set_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `key_name()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `channel_name()` --references--> `ClientSnapshot`  [EXTRACTED]
  apps/desktop/src/ui_util.rs → crates/mumina-client-core/src/controller.rs
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `apps/desktop/src/chat.rs -> apps/desktop/src/chat/rows.rs -> apps/desktop/src/chat.rs`
- 2-file cycle: `apps/desktop/src/draw.rs -> apps/desktop/src/draw/window.rs -> apps/desktop/src/draw.rs`
- 2-file cycle: `apps/desktop/src/files/actions.rs -> apps/desktop/src/files/transfers.rs -> apps/desktop/src/files/actions.rs`
- 2-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui/autosave.rs -> apps/desktop/src/settings_ui.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/files.rs`
- 2-file cycle: `crates/mumina-client-core/src/bot_panel.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/bot_panel.rs`
- 2-file cycle: `crates/mumina-protocol/src/bot_panel.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/bot_panel.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`

## Communities (233 total, 44 thin omitted)

### Community 0 - "settings_map.rs"
Cohesion: 0.21
Nodes (18): apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), DPDFNET_MODELS, edits_apply() (+10 more)

### Community 1 - ".state"
Cohesion: 0.12
Nodes (7): now_ms(), ImportRun, MusicWin, MusicWin, MusicWin, MusicWin, sync()

### Community 2 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (35): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+27 more)

### Community 3 - "super"
Cohesion: 0.08
Nodes (43): send_with_attachment(), cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, latest(), newer() (+35 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.07
Nodes (24): configure_portal_output(), extract_portal_stream(), next_token(), portal_call_and_wait(), portal_empty_stream_list_is_an_error_not_cancel(), portal_rate_limit_preserves_sparse_frames_and_caps_fast_sources(), portal_stream_parses_node_id_and_size(), portal_stream_without_size_still_yields_node() (+16 more)

### Community 5 - "music_bot_e2e.rs"
Cohesion: 0.08
Nodes (35): MusicEngineConfig, find_downloaded_thumbnail(), BoxFuture, builds_channel_search_and_releases_urls(), json_entry_to_channel(), json_entry_to_release(), normalize_youtube_url(), parse_channel_releases_json() (+27 more)

### Community 6 - "format_cert_fingerprint"
Cohesion: 0.18
Nodes (24): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads() (+16 more)

### Community 7 - "panel.rs"
Cohesion: 0.08
Nodes (34): status_code(), MusicBotCore, build_panel(), DRIFT_MS, entry_from_saved(), index(), is_playlist_link(), is_quick() (+26 more)

### Community 8 - "draw.rs"
Cohesion: 0.11
Nodes (19): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DRAW_CRITICAL_TIME_MS, DrawGameChange, LocalDrawGame, low_time_cue_does_not_repeat_when_state_refreshes(), state() (+11 more)

### Community 9 - "ScreenCapturer"
Cohesion: 0.09
Nodes (23): ShareChoices, GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), open_linux_capturer() (+15 more)

### Community 10 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (39): AudioDeviceInventory, ParsedInviteUri, DiagnosticBundle, ClientBootstrapState, ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DEFAULT_WATCH_PARTY_VOLUME_PCT (+31 more)

### Community 11 - "share.rs"
Cohesion: 0.16
Nodes (16): set_immersive(), apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog() (+8 more)

### Community 12 - "ClientEngine"
Cohesion: 0.14
Nodes (6): ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 13 - "SoundCue"
Cohesion: 0.04
Nodes (47): cue_for_id(), wire(), load_cue_stereo(), SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel (+39 more)

### Community 14 - "ClientController"
Cohesion: 0.11
Nodes (11): list_audio_devices(), to_chat_message_view(), audio_config(), audio_restart_restores_voice_route_without_reviving_old_sender(), ClientController, StateChanged, ControllerState, manual_ptt_edges_and_rebinding_cannot_latch_the_microphone() (+3 more)

### Community 15 - "mixer.rs"
Cohesion: 0.11
Nodes (16): JitterBufferConfig, encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss() (+8 more)

### Community 16 - "mumina-audio/src/lib.rs"
Cohesion: 0.06
Nodes (26): AudioDeviceInfo, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), Denoiser, DenoiserStatus, Bypassed (+18 more)

### Community 17 - "bot.rs"
Cohesion: 0.05
Nodes (30): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+22 more)

### Community 18 - "voice.rs"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 19 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 20 - "BotError"
Cohesion: 0.05
Nodes (36): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+28 more)

### Community 21 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (20): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_STEREO_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES (+12 more)

### Community 22 - "bridge/mod.rs"
Cohesion: 0.05
Nodes (46): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+38 more)

### Community 23 - "ServerError"
Cohesion: 0.05
Nodes (54): to_view(), a_full_listing_page_fits_in_one_frame(), can_manage_shared_file(), FILES_LIST_PAGE, only_the_uploader_or_an_admin_manages_a_file(), sample(), SharedFileDto, PublicKeyBytes (+46 more)

### Community 24 - "sender.rs"
Cohesion: 0.06
Nodes (27): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+19 more)

### Community 25 - "hotkeys/linux.rs"
Cohesion: 0.05
Nodes (27): init(), open_log_file(), reload(), TeeGuard, TeeLogWriter, create_linux_backend(), EV_KEY, EvdevHotkeyBackend (+19 more)

### Community 26 - "draw_game/engine.rs"
Cohesion: 0.08
Nodes (29): MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS, MAX_DRAW_WORD_CHARS, MAX_SAVEABLE_WORDS, CHOOSE_TIME, MAX_CUSTOM_WORDS_TOTAL, MAX_PLAYERS, REVEAL_TIME (+21 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.03
Nodes (59): closed_listing_reports_stream_failure(), download_bytes_chunked(), bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), recv_voice_datagram() (+51 more)

### Community 28 - "screen_share.rs"
Cohesion: 0.09
Nodes (28): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+20 more)

### Community 29 - "instant"
Cohesion: 0.12
Nodes (23): BotPanelFrame, Error, Incoming, Removed, Reply, Request, Respond, Retract (+15 more)

### Community 30 - "src/engine.rs"
Cohesion: 0.09
Nodes (23): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+15 more)

### Community 31 - "mumina_ffmpeg.cpp"
Cohesion: 0.06
Nodes (38): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+30 more)

### Community 32 - ".drop"
Cohesion: 0.10
Nodes (10): choose(), FilesUi, range_toggle_and_reverse(), sync_models(), FilesUi, open(), Layout, load() (+2 more)

### Community 33 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 34 - "Bot"
Cohesion: 0.05
Nodes (4): Bot, BotAudioMode, MusicStereo, VoiceMono

### Community 35 - "hw/mod.rs"
Cohesion: 0.13
Nodes (22): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+14 more)

### Community 36 - "DrawOp"
Cohesion: 0.07
Nodes (34): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, MAX_DIAMETER_PX, canvas_refuses_points_past_the_cap(), CanvasReject (+26 more)

### Community 37 - "MfmInfo"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 38 - "mumina-client-core/src/files.rs"
Cohesion: 0.07
Nodes (23): SharedFilesHandle, Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+15 more)

### Community 39 - "JitterBuffer"
Cohesion: 0.08
Nodes (16): JitterBuffer, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats, PlayoutState (+8 more)

### Community 40 - "NetError"
Cohesion: 0.12
Nodes (10): After, MusicWin, MusicSource, History, Library, Link, Playlist, PlaylistItem (+2 more)

### Community 41 - "draw_input.rs"
Cohesion: 0.08
Nodes (37): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+29 more)

### Community 42 - "word_lists.rs"
Cohesion: 0.15
Nodes (26): label(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save (+18 more)

### Community 43 - "SessionId"
Cohesion: 0.13
Nodes (7): SessionId, CustomWord, DrawGame, Effects, Player, remaining_ms(), WordPick

### Community 44 - "ControlMessage"
Cohesion: 0.05
Nodes (46): bot_and_watch_party_control_messages_round_trip(), ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError (+38 more)

### Community 45 - "mumina-video/src/lib.rs"
Cohesion: 0.07
Nodes (24): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+16 more)

### Community 46 - "share_audio/mod.rs"
Cohesion: 0.10
Nodes (16): open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioCapture, ShareAudioDecoder (+8 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.11
Nodes (29): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+21 more)

### Community 48 - "FilesUi"
Cohesion: 0.10
Nodes (29): apply_status(), start_pump(), clock(), close_all(), close_player(), control(), install(), join_party() (+21 more)

### Community 49 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 50 - "ScreenCapturer"
Cohesion: 0.12
Nodes (3): ActiveLocalShare, ClientController, encoder_config_from_settings()

### Community 51 - "share_audio/mod.rs"
Cohesion: 0.12
Nodes (18): DrawGamePhase, Choosing, Drawing, GameOver, Lobby, Reveal, DrawTurnEndReason, AllGuessed (+10 more)

### Community 52 - "music/window.rs"
Cohesion: 0.05
Nodes (33): ART_PX, ROW_PX, GEN_HISTORY, GEN_ITEMS, GEN_LIBRARY, GEN_PLAYLISTS, GEN_SEARCH, links_and_searches_are_told_apart() (+25 more)

### Community 53 - "server.rs"
Cohesion: 0.09
Nodes (18): read_video_frame(), ChunkedDownloadRequest, answer(), handle_files_stream(), broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection() (+10 more)

### Community 54 - "audio_file.rs"
Cohesion: 0.08
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 55 - "media.rs"
Cohesion: 0.11
Nodes (14): duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), PlaybackStatus, Loading, Paused, Playing, Stopped (+6 more)

### Community 56 - "media_transfer.rs"
Cohesion: 0.09
Nodes (18): MAX_RESUME_ATTEMPTS, open_chunked_download_stream(), probe_details(), read_exact_from_recv(), read_range_chunks(), RemoteMediaReader, RemoteReaderInit, STREAM_BLOCK_BYTES (+10 more)

### Community 57 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 58 - "MediaPlayerInfo"
Cohesion: 0.17
Nodes (8): MediaPlayerInfo, MediaPlayerOptions, poisoned(), OpenReply, run(), spawn_bytes(), spawn_reader(), spawn_with()

### Community 59 - "VideoFrame"
Cohesion: 0.11
Nodes (19): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec (+11 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.05
Nodes (52): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+44 more)

### Community 61 - "media_output.rs"
Cohesion: 0.09
Nodes (12): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+4 more)

### Community 62 - "MusicBotEngine"
Cohesion: 0.18
Nodes (5): is_slow(), MusicBotEngine, Origin, Chat, Panel

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.10
Nodes (31): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+23 more)

### Community 64 - "draw_select.rs"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 65 - "ClientError"
Cohesion: 0.05
Nodes (27): DownloadedMedia, ClientController, ClientController, ClientController, ClientController, ClientError, Audio, AuthRejected (+19 more)

### Community 66 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 67 - "capture/windows.rs"
Cohesion: 0.10
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 68 - "rc"
Cohesion: 0.06
Nodes (34): on_intent(), pick_files(), UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W (+26 more)

### Community 69 - "mumina-client-core/src/chat.rs"
Cohesion: 0.16
Nodes (14): ChatMessageDeletedEvent, check_media_compatibility(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility, Compatible (+6 more)

### Community 70 - "MusicCommand"
Cohesion: 0.08
Nodes (32): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+24 more)

### Community 71 - "SharedFileView"
Cohesion: 0.10
Nodes (35): History, history_groups_typing(), ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension() (+27 more)

### Community 72 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 73 - "updater.rs"
Cohesion: 0.11
Nodes (28): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+20 more)

### Community 74 - "share_audio/linux.rs"
Cohesion: 0.24
Nodes (19): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph(), Graph (+11 more)

### Community 75 - "video_relay.rs"
Cohesion: 0.11
Nodes (13): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 76 - "ServerError"
Cohesion: 0.11
Nodes (12): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, Cli, Command, HashPassword (+4 more)

### Community 77 - "MdxCapture"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 79 - "DrawingSurface"
Cohesion: 0.11
Nodes (8): Action, Clear, Fill, Paste, Stroke, DrawingSurface, DrawingSurface, Rect

### Community 81 - "screenshot.rs"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 84 - "music/cache.rs"
Cohesion: 0.12
Nodes (13): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns(), move_file() (+5 more)

### Community 85 - "VideoSinkHub"
Cohesion: 0.17
Nodes (7): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub, VideoFrame

### Community 87 - "ShareAudioCapture"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 88 - "controller/bot_panel.rs"
Cohesion: 0.07
Nodes (26): PanelRequest, BotPanels, BotPanelsStatus, Failed, Loading, Ready, IncomingPanelRequest, Inner (+18 more)

### Community 89 - "src/controller.rs"
Cohesion: 0.09
Nodes (20): LiveAudioParams, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs(), interleave_addrs_alternates_families() (+12 more)

### Community 90 - "cues/mod.rs"
Cohesion: 0.08
Nodes (31): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank (+23 more)

### Community 91 - "files/mod.rs"
Cohesion: 0.05
Nodes (31): W, attach(), back(), detach(), invite(), leave(), mark_invited(), on_snapshot() (+23 more)

### Community 92 - "clipboard_wayland.rs"
Cohesion: 0.11
Nodes (8): MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, Shared, State, URI_LIST

### Community 93 - "DecodedPixelFormat"
Cohesion: 0.14
Nodes (13): DecodedFrame, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode, Decoded (+5 more)

### Community 94 - "SessionEvent"
Cohesion: 0.11
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, ControlError (+13 more)

### Community 95 - "draw_surface.rs"
Cohesion: 0.21
Nodes (10): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+2 more)

### Community 96 - "draw/view.rs"
Cohesion: 0.10
Nodes (19): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+11 more)

### Community 97 - "mumina_loopback.cpp"
Cohesion: 0.10
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 98 - "release.rs"
Cohesion: 0.12
Nodes (9): android_system_roots(), DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version() (+1 more)

### Community 99 - "BotPanelResponse"
Cohesion: 0.15
Nodes (21): artist(), cached_track_view(), done(), failed(), MusicBotEngine, plural(), saved_track_view(), track_view() (+13 more)

### Community 100 - "duration"
Cohesion: 0.13
Nodes (13): ConnectResult, Connected, TofuMismatch, TofuPrompt, temp_dir(), wait_for(), watch_party_queue_end_to_end(), connect() (+5 more)

### Community 101 - "engine_tests.rs"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 102 - "draw.rs"
Cohesion: 0.09
Nodes (15): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, sanitize_op(), DrawChatEntry, DrawChatKind (+7 more)

### Community 103 - "draw_game/mod.rs"
Cohesion: 0.17
Nodes (9): deliver(), event(), handle_draw_game_request(), handle_word_lists_stream(), Outbound, ServerState, spawn_draw_game_ticker(), TICK_INTERVAL (+1 more)

### Community 104 - "h264.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 105 - "receive_drop"
Cohesion: 0.13
Nodes (10): Dropped, is_would_block(), poll_readable(), read_with_timeout(), Reader, receive_drop(), run(), setup() (+2 more)

### Community 106 - "ClientSession"
Cohesion: 0.04
Nodes (15): ChatHistoryPageView, guess_mime_from_filename(), upload_bytes_chunked(), UploadOutcome, ChatHistoryPageRaw, ClientSession, ConnectParams, PendingHistoryMap (+7 more)

### Community 107 - "decode_loop"
Cohesion: 0.11
Nodes (18): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+10 more)

### Community 108 - "x11.rs"
Cohesion: 0.14
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 110 - "bridge_e2e.rs"
Cohesion: 0.14
Nodes (12): compute_rms_db(), MAX_OPUS_PACKET_SAMPLES, OpusConfig, bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir() (+4 more)

### Community 111 - "connect.rs"
Cohesion: 0.20
Nodes (15): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+7 more)

### Community 112 - "DelayEstimator"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 113 - "path"
Cohesion: 0.18
Nodes (9): Cli, main(), pick_channel(), run_session(), decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists() (+1 more)

### Community 114 - "MffEncoderConfig"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 115 - "with"
Cohesion: 0.16
Nodes (23): verify, steps, steps, steps, steps, steps, id, if (+15 more)

### Community 116 - "src/install.rs"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 117 - "App"
Cohesion: 0.07
Nodes (34): attach(), App, install(), on_event(), start_event_pump(), on_deleted(), on_updated(), shutdown() (+26 more)

### Community 118 - "AudioEngine"
Cohesion: 0.08
Nodes (12): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender, SetNormalizer (+4 more)

### Community 119 - "FilesUi"
Cohesion: 0.07
Nodes (64): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+56 more)

### Community 120 - "music_bot_e2e.rs"
Cohesion: 0.19
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 121 - "MusicRequest"
Cohesion: 0.05
Nodes (37): SORTS, MusicLibrarySort, Added, MostPlayed, Recent, Title, MusicRequest, AddToPlaylist (+29 more)

### Community 122 - "src/window.rs"
Cohesion: 0.07
Nodes (35): install_apk(), move_to_background(), on_back(), on_focus_changed(), PICK, VOICE, mouse_back(), ensure_unzoomed() (+27 more)

### Community 123 - "StereoResampler"
Cohesion: 0.20
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 124 - "MffEncoder"
Cohesion: 0.11
Nodes (17): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+9 more)

### Community 125 - ".state"
Cohesion: 0.12
Nodes (5): DrawUi, DrawUi, DrawUi, models(), wire()

### Community 126 - "mumina-update/src/main.rs"
Cohesion: 0.18
Nodes (12): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+4 more)

### Community 127 - "DrawGameRequest"
Cohesion: 0.15
Nodes (13): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+5 more)

### Community 128 - "tests/install.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 130 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 131 - "jvm.rs"
Cohesion: 0.06
Nodes (41): call_string(), call_void(), call_with_bool_string(), call_with_string(), call_with_strings(), HANDLES, JniResult, native_back() (+33 more)

### Community 132 - "BotCommand"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 133 - "mumina-protocol/src/draw_game.rs"
Cohesion: 0.04
Nodes (64): a_full_queue_fits_in_one_frame(), a_full_song_chunk_fits_in_one_frame(), Publish, Updated, Music, clipping_respects_char_boundaries(), frames_cbor_round_trip(), MAX_ARTIST_RELEASES (+56 more)

### Community 134 - "cbor_bytes.rs"
Cohesion: 0.12
Nodes (3): BytesVisitor, deserialize(), serialize()

### Community 135 - "artist.rs"
Cohesion: 0.11
Nodes (22): ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name(), GEN_ARTIST (+14 more)

### Community 136 - "media_player/mod.rs"
Cohesion: 0.09
Nodes (15): ClientController, MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerCommand (+7 more)

### Community 137 - "ClientSnapshot"
Cohesion: 0.12
Nodes (36): on_snapshot(), on_snapshot(), sync_party(), on_snapshot(), on_telemetry(), BAD, build(), codec_name() (+28 more)

### Community 138 - "UpdateError"
Cohesion: 0.16
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 139 - "tests.rs"
Cohesion: 0.26
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 140 - "X11ScreenCapturer"
Cohesion: 0.22
Nodes (5): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap<'a>

### Community 141 - "mumina-protocol"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, shell (+4 more)

### Community 142 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.08
Nodes (26): PartyPlayer, run_party_sync(), SYNC_INTERVAL, clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty (+18 more)

### Community 143 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.18
Nodes (23): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+15 more)

### Community 144 - "env"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 145 - "Selection"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 146 - "jobs"
Cohesion: 0.14
Nodes (13): jobs, package-android, package-bot-linux, package-server-linux, name, name, runs-on, if (+5 more)

### Community 147 - "TransferObserver"
Cohesion: 0.24
Nodes (10): BotPanels, SongFileInfo, download_to_path_chunked(), hash_file_with_progress(), RateLimiter, read_exact_throttled(), SpeedMeter, TransferObserver (+2 more)

### Community 149 - "notify.rs"
Cohesion: 0.24
Nodes (9): notify(), CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS, on_chat_message(), preview_formats_text_attachments_and_truncates(), send_dbus_notification(), send_os_notification() (+1 more)

### Community 150 - "VideoFrame"
Cohesion: 0.25
Nodes (6): VideoCodec, H264, Jpeg, JpegTiles, Opus, ScreenShareRequest

### Community 151 - "sink.rs"
Cohesion: 0.15
Nodes (17): DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES (+9 more)

### Community 152 - "cue_player.rs"
Cohesion: 0.11
Nodes (10): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+2 more)

### Community 153 - "music/controller.rs"
Cohesion: 0.29
Nodes (6): entry_from_cached(), entry_from_resolved(), MAX_CONSECUTIVE_ERRORS, PlaybackState, QUEUE_PAGE_SIZE, ResolvedLinkPlaylist

### Community 154 - "mumina-update/src/state.rs"
Cohesion: 0.21
Nodes (4): bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE, UpdateState

### Community 155 - "env"
Cohesion: 0.13
Nodes (15): ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN (+7 more)

### Community 157 - "media_player/tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 158 - "src/signature.rs"
Cohesion: 0.20
Nodes (7): VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 159 - "tests/media_playback.rs"
Cohesion: 0.38
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 160 - "mumina-protocol"
Cohesion: 0.35
Nodes (12): mumina-android, mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net (+4 more)

### Community 161 - "share_audio.rs"
Cohesion: 0.28
Nodes (10): list_apps(), support(), list_share_audio_apps(), share_audio_support(), ShareAudioApp, ShareAudioMode, Application, SystemExceptSelf (+2 more)

### Community 162 - "deserialize"
Cohesion: 0.11
Nodes (17): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, android_system_roots(), install_from_file_rejects_wrong_bundled_weights() (+9 more)

### Community 163 - "connect_cancel.rs"
Cohesion: 0.35
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 164 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 165 - "include"
Cohesion: 0.16
Nodes (14): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+6 more)

### Community 166 - "desktop/src/music/mod.rs"
Cohesion: 0.08
Nodes (31): back(), bar_request(), close(), Local, MusicUi, on_changed(), on_snapshot(), parse_thumb_id() (+23 more)

### Community 167 - "fuzzy.rs"
Cohesion: 0.27
Nodes (8): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), is_word_boundary(), match_token(), within_one_edit()

### Community 168 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 170 - "blobs.rs"
Cohesion: 0.10
Nodes (24): ChunkedUploadInit, DownloadChunkHeader, AEAD_BLOCK_CIPHERTEXT_LEN, BlobRecord, cleanup_blob_if_unreferenced(), commit_new_blob_and_attachment(), find_existing_blob(), has_column() (+16 more)

### Community 171 - "model_auto_install.rs"
Cohesion: 0.57
Nodes (7): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), changing_models_during_install_checks_the_latest_selection(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 172 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 173 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 174 - "v0.1.0-alpha.2.md"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 175 - "v0.1.0-alpha.1.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 177 - "collaboration/draw_game.rs"
Cohesion: 0.54
Nodes (6): DrawGameView, controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 178 - "MuminaActivity.java"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 179 - "MfmItem"
Cohesion: 0.25
Nodes (8): MfmItem, audio, audio_frames, height, pts_ms, video, video_len, width

### Community 180 - "shared_files.rs"
Cohesion: 0.67
Nodes (5): SharedFilesView, find(), shared_files_library_end_to_end(), temp_dir(), wait_for()

### Community 184 - "build-apk.sh"
Cohesion: 0.50
Nodes (4): ANDROID_NDK, ANDROID_NDK_ROOT, build_opus(), build-apk.sh script

### Community 186 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 188 - "MffOutFormat"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

### Community 199 - "settings_ui.rs"
Cohesion: 0.07
Nodes (31): open_path(), device_labels(), add_bookmark(), AutoSave, close(), quit(), SAVE_ERROR, schedule() (+23 more)

### Community 204 - "render.py"
Cohesion: 0.27
Nodes (8): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase()

### Community 205 - "SoundCue"
Cohesion: 0.39
Nodes (3): embed_one!, embed_two!, SoundCue

### Community 210 - "pixels.rs"
Cohesion: 0.05
Nodes (30): budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), frame_loop(), spawn_rgba_watch(), composites_full_jpeg_then_tiles() (+22 more)

### Community 250 - "CachedTrack"
Cohesion: 0.13
Nodes (6): CachedTrack, safe_file_stem(), AsyncMusicCache, DownloadOutcome, TrackDownloader, normalize_thumbnail_512()

### Community 252 - "pages.rs"
Cohesion: 0.15
Nodes (3): chat_scroll_and_prepend(), Headless, message()

### Community 253 - ".start_screen_share"
Cohesion: 0.36
Nodes (3): ClientController, OpenedShareAudio, ShareAudioRequest

### Community 259 - "draw_surface/tests.rs"
Cohesion: 0.29
Nodes (10): js_round(), q(), cut_rotate_and_resize_are_one_replayable_action(), js_rounding_matches_math_round(), magic_lasso_picks_only_the_drawing_it_loops_around(), paste_copies_pixels_undoes_and_replays(), replay_reproduces_identical_pixels(), stroke() (+2 more)

### Community 263 - "Bundle"
Cohesion: 0.16
Nodes (6): Bundle, .ALL, Bot, Server, bundle_relative(), extract()

### Community 264 - "draw/selection.rs"
Cohesion: 0.16
Nodes (11): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY, HIGHLIGHT, HIGHLIGHT_ALPHA, highlight() (+3 more)

### Community 276 - "duration"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 280 - "ChatMessageDto"
Cohesion: 0.12
Nodes (19): display_name(), PartyBot, chat_and_media_frames_cbor_round_trip(), ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory (+11 more)

### Community 285 - "VideoError"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 292 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 293 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 296 - "ControllerEvent"
Cohesion: 0.09
Nodes (26): ControllerEvent, BotPanelsChanged, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, DrawGame, SharedFilesChanged (+18 more)

## Knowledge Gaps
- **663 isolated node(s):** `mumina-android`, `ANDROID_NDK_ROOT`, `ANDROID_NDK`, `File`, `Bytes` (+658 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1883 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **44 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `settings_map.rs`, `.state`, `super`, `jvm.rs`, `artist.rs`, `draw/selection.rs`, `ClientSnapshot`, `share.rs`, `SoundCue`, `ClientController`, `notify.rs`, `.drop`, `desktop/src/music/mod.rs`, `NetError`, `word_lists.rs`, `FilesUi`, `music/window.rs`, `rc`, `settings_ui.rs`, `updater.rs`, `pixels.rs`, `files/mod.rs`, `draw.rs`, `connect.rs`, `FilesUi`, `src/window.rs`, `.state`?**
  _High betweenness centrality (0.073) - this node is a cross-community bridge._
- **Are the 31 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 31 INFERRED edges - model-reasoned connections that need verification._
- **What connects `mumina-android`, `ANDROID_NDK_ROOT`, `ANDROID_NDK` to the rest of the system?**
  _663 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `.state` be split into smaller, more focused modules?**
  _Cohesion score 0.11649659863945579 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `SessionId` to `mumina-protocol/src/draw_game.rs`, `draw.rs`, `ClientSnapshot`, `ClientController`, `mixer.rs`, `mumina-client-core/src/watch_party.rs`, `bot.rs`, `voice.rs`, `TransferObserver`, `share_audio_rx.rs`, `bridge/mod.rs`, `sink.rs`, `ChatMessageDto`, `sender.rs`, `draw_game/engine.rs`, `screen_share.rs`, `instant`, `src/engine.rs`, `share_audio.rs`, `hw/mod.rs`, `DrawOp`, `desktop/src/music/mod.rs`, `JitterBuffer`, `ControlMessage`, `ScreenCapturer`, `share_audio/mod.rs`, `server.rs`, `VideoFrame`, `ClientError`, `video_relay.rs`, `VideoSinkHub`, `VideoSink`, `controller/bot_panel.rs`, `src/controller.rs`, `DecodedPixelFormat`, `SessionEvent`, `engine_tests.rs`, `draw.rs`, `draw_game/mod.rs`, `ClientSession`, `AudioEngine`, `music_bot_e2e.rs`, `.start_screen_share`?**
  _High betweenness centrality (0.048) - this node is a cross-community bridge._
- **Should `mumina-crypto/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05578947368421053 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ClientSession` to `super`, `mumina-protocol/src/draw_game.rs`, `draw.rs`, `ClientSnapshot`, `mumina-client-core/src/lib.rs`, `ClientController`, `mumina-client-core/src/watch_party.rs`, `bot.rs`, `TransferObserver`, `bridge/mod.rs`, `ServerError`, `ChatMessageDto`, `music/controller.rs`, `sender.rs`, `Bot`, `hw/mod.rs`, `DrawOp`, `desktop/src/music/mod.rs`, `mumina-client-core/src/files.rs`, `blobs.rs`, `ControlMessage`, `mumina-video/src/lib.rs`, `server.rs`, `media_transfer.rs`, `VideoFrame`, `MusicBotEngine`, `ClientError`, `mumina-client-core/src/chat.rs`, `.drop_party_player_outside`, `VideoSinkHub`, `controller/bot_panel.rs`, `src/controller.rs`, `SessionEvent`, `draw_game/mod.rs`, `path`, `FilesUi`, `DrawGameRequest`?**
  _High betweenness centrality (0.047) - this node is a cross-community bridge._