# Graph Report - Mumina  (2026-12-13)

## Corpus Check
- 242 files · ~313,077 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 133 file(s) not represented in the graph (top: .opus 70, .slint 46, (none) 4)
- WARNING: 133 of 525 files seen (25%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 6238 nodes · 16722 edges · 284 communities (203 shown, 81 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 697 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `c5e9f4e7`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- App
- FilesUi
- mumina-crypto/src/lib.rs
- super
- capture/linux.rs
- music_bot_e2e.rs
- share_audio/mod.rs
- panel.rs
- mumina-client-core/src/draw_game.rs
- blobs.rs
- mumina-client-core/src/lib.rs
- pixels.rs
- ClientEngine
- dpdfnet.rs
- ClientController
- mixer.rs
- mumina-audio/src/lib.rs
- bot.rs
- VoiceSpeaker
- draw/window.rs
- BotError
- mumina_ffmpeg.cpp
- bridge/mod.rs
- mumina_media.cpp
- sender.rs
- screen_share.rs
- draw_game/engine.rs
- mumina-net/src/lib.rs
- screen_share.rs
- bot_panels.rs
- src/engine.rs
- mumina_ffmpeg.cpp
- NetError
- dpdfnet.rs
- Bot
- hw/mod.rs
- music/rows.rs
- mumina_media.cpp
- mumina-client-core/src/files.rs
- format_cert_fingerprint
- DrawUi
- draw_input.rs
- PublicKeyBytes
- SessionId
- screen_share_audio.rs
- MusicRequest
- SessionId
- ffmpeg.rs
- .render
- Mumina Architecture
- .state
- settings_map.rs
- music/window.rs
- server.rs
- audio_file.rs
- media.rs
- jpeg.rs
- normalizer.rs
- Bundle
- VideoFrame
- draw_game/engine.rs
- media_output.rs
- MusicBotEngine
- mumina-client-core/src/clipboard.rs
- draw_select.rs
- src/view.rs
- bot_e2e.rs
- capture/windows.rs
- desktop/src/media.rs
- ProtocolError
- MusicCommand
- SharedFileView
- jpeg.rs
- updater.rs
- share_audio_rx.rs
- video_relay.rs
- mumina-server/src/config.rs
- MdxCapture
- music_bot_e2e.rs
- DrawingSurface
- cues/mod.rs
- AudioEngine
- transfers.rs
- attach.rs
- music/cache.rs
- bot_e2e.rs
- mumina-client-core/src/bot_panel.rs
- deserialize
- ControlMessage
- draw/window.rs
- clipboard_wayland.rs
- AsyncMusicCache
- store/library.rs
- draw_surface.rs
- draw/view.rs
- mumina_loopback.cpp
- release.rs
- BotPanelResponse
- media_transfer.rs
- engine_tests.rs
- screenshot.rs
- draw_game/mod.rs
- h264.rs
- receive_drop
- ChannelId
- arc
- x11.rs
- logging.rs
- store.rs
- share.rs
- BotConfig
- mumina-protocol/src/lib.rs
- mumina-update/src/state.rs
- with
- src/install.rs
- W
- JitterBuffer
- music/library.rs
- hotkeys/linux.rs
- share_audio/linux.rs
- Path
- dpdfnet_controller.rs
- MffEncoder
- DrawGamePhase
- mumina-update/src/main.rs
- screen_sharing.rs
- tests/install.rs
- model_install.rs
- vad_calibration.rs
- links.rs
- BotCommand
- ServerStore
- cbor_bytes.rs
- resampler.rs
- MediaPlayerInfo
- stats.rs
- env
- tests.rs
- share_audio/windows.rs
- mumina-protocol
- instant
- mumina-protocol/src/bot_panel.rs
- env
- Selection
- hashmap
- bridge_e2e.rs
- ActivateHandler
- connect.rs
- SpeakerWorker
- sink.rs
- UpdateError
- super
- mumina-bot/src/main.rs
- env
- cue_player.rs
- media_player/tests.rs
- src/signature.rs
- tests/media_playback.rs
- mumina-protocol
- TransferObserver
- models.rs
- tests/signature.rs
- Mumina Self-Hosting & Packaging Guide
- include
- connect_cancel.rs
- desktop/build.rs
- mumina-video/build.rs
- DrawUi
- DelayEstimator
- model_auto_install.rs
- publish-release
- on
- v0.1.0-alpha.2.md
- v0.1.0-alpha.1.md
- matrix
- MffSrcFormat
- manifest.json
- draw.rs
- MffOutFormat
- build-appimage.sh
- DecodedPixelFormat
- DrawCanvas
- thumbnails.rs
- bot.rs
- settings_ui.rs
- BotAudioMode
- voice.rs
- ListenerMsg
- ClipboardAttachment
- .render_selection
- draw/selection.rs
- render.py
- SoundCue
- PasteTransform
- MusicSource
- SessionEvent
- share_audio.rs
- DrawChatKind
- fuzzy.rs
- mumina-protocol/src/media.rs
- DrawGameRequest
- TransferControl
- draw_surface/tests.rs
- src/controller.rs
- music/controller.rs
- mumina_bot_bridge.rs
- Tool
- bot_song.rs
- hotkeys/windows.rs
- PartyBot
- AppCapture
- PlayerShared
- WatchPartyQueueRequest

## God Nodes (most connected - your core abstractions)
1. `App` - 328 edges
2. `ClientError` - 210 edges
3. `SessionId` - 200 edges
4. `ChannelId` - 153 edges
5. `BotError` - 149 edges
6. `ClientSession` - 123 edges
7. `ClientController` - 110 edges
8. `ServerError` - 91 edges
9. `Bot` - 91 edges
10. `ClientSnapshot` - 88 edges

## Surprising Connections (you probably didn't know these)
- `channel_name()` --references--> `ClientSnapshot`  [EXTRACTED]
  apps/desktop/src/ui_util.rs → crates/mumina-client-core/src/controller.rs
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `receive_drop()` --calls--> `parse_file_uri_list()`  [INFERRED]
  apps/desktop/src/clipboard_wayland.rs → crates/mumina-client-core/src/clipboard.rs
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `apps/desktop/src/chat.rs -> apps/desktop/src/chat/rows.rs -> apps/desktop/src/chat.rs`
- 2-file cycle: `apps/desktop/src/draw.rs -> apps/desktop/src/draw/window.rs -> apps/desktop/src/draw.rs`
- 2-file cycle: `apps/desktop/src/files/actions.rs -> apps/desktop/src/files/transfers.rs -> apps/desktop/src/files/actions.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/share_audio/mod.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/media_output.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`

## Communities (284 total, 81 thin omitted)

### Community 0 - "App"
Cohesion: 0.06
Nodes (49): App, install(), on_event(), start_event_pump(), install(), on_changed(), LogReload, close_all() (+41 more)

### Community 1 - "FilesUi"
Cohesion: 0.06
Nodes (53): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+45 more)

### Community 2 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (35): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+27 more)

### Community 3 - "super"
Cohesion: 0.07
Nodes (46): send_with_attachment(), cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, latest(), newer() (+38 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.03
Nodes (61): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+53 more)

### Community 5 - "music_bot_e2e.rs"
Cohesion: 0.12
Nodes (18): find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json() (+10 more)

### Community 6 - "share_audio/mod.rs"
Cohesion: 0.16
Nodes (9): SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, ShareAudioDecoder, ShareAudioEncoder, stereo_opus_round_trip_keeps_the_tone(), synthetic_source_is_paced_in_real_time() (+1 more)

### Community 7 - "panel.rs"
Cohesion: 0.07
Nodes (40): status_code(), artist(), build_panel(), cached_track_view(), DRIFT_MS, index(), is_playlist_link(), LIBRARY_COUNT_EVERY (+32 more)

### Community 8 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.12
Nodes (19): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DRAW_CRITICAL_TIME_MS, DrawGameChange, DrawGameEnvelope, DrawGameView, LocalDrawGame (+11 more)

### Community 9 - "blobs.rs"
Cohesion: 0.07
Nodes (40): AttachmentMetaDto, ChunkedUploadInit, ChunkUploadAck, Accepted, Err, DownloadChunkHeader, normalize_transfer_chunk_bytes(), ServerError (+32 more)

### Community 10 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (33): model_settings_changed(), ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DEFAULT_WATCH_PARTY_VOLUME_PCT, DenoiserBackend, Bypass, DpdfNet (+25 more)

### Community 11 - "pixels.rs"
Cohesion: 0.08
Nodes (21): budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), frame_loop(), spawn_rgba_watch(), the_bar_follows_our_voice_channel_first() (+13 more)

### Community 12 - "ClientEngine"
Cohesion: 0.08
Nodes (18): SettingsUi, AudioDeviceInventory, list_audio_devices(), DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line() (+10 more)

### Community 13 - "dpdfnet.rs"
Cohesion: 0.04
Nodes (42): SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend, ChatSend, Connect (+34 more)

### Community 14 - "ClientController"
Cohesion: 0.16
Nodes (5): audio_config_from_settings(), ClientController, ClientSnapshot, StateChanged, run_reconnect_loop()

### Community 15 - "mixer.rs"
Cohesion: 0.12
Nodes (15): encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry (+7 more)

### Community 16 - "mumina-audio/src/lib.rs"
Cohesion: 0.06
Nodes (24): AudioDeviceInfo, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), Denoiser, DenoiserStatus, Bypassed (+16 more)

### Community 17 - "bot.rs"
Cohesion: 0.12
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 18 - "VoiceSpeaker"
Cohesion: 0.10
Nodes (9): SpeakCmd, Pause, PcmMono, PcmStereo, PlayTrack, Resume, Seek, Stop (+1 more)

### Community 19 - "draw/window.rs"
Cohesion: 0.07
Nodes (23): on_window_event(), reader(), receive_drops(), shutdown(), drop_on_surface(), DRAW, FILES, hide() (+15 more)

### Community 20 - "BotError"
Cohesion: 0.07
Nodes (22): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+14 more)

### Community 21 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 22 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (42): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+34 more)

### Community 23 - "mumina_media.cpp"
Cohesion: 0.05
Nodes (26): DownloadedMedia, ClientController, ClientController, ClientController, ClientError, Audio, AuthRejected, BotPanel (+18 more)

### Community 24 - "sender.rs"
Cohesion: 0.08
Nodes (21): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+13 more)

### Community 25 - "screen_share.rs"
Cohesion: 0.17
Nodes (11): set_hotkey(), create_hotkey_backend(), HotkeyBackend, HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind() (+3 more)

### Community 26 - "draw_game/engine.rs"
Cohesion: 0.11
Nodes (21): builtin_list_is_clean_and_unique(), builtin_words(), BUILTIN_WORDS_TXT, clean_custom_word(), clean_saved_word(), compact(), custom_words_are_tidied_and_validated(), edit_distance() (+13 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (21): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+13 more)

### Community 28 - "screen_share.rs"
Cohesion: 0.08
Nodes (33): encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference (+25 more)

### Community 29 - "bot_panels.rs"
Cohesion: 0.11
Nodes (26): BotPanelEntry, BotPanelFrame, Error, Incoming, Publish, Removed, Reply, Request (+18 more)

### Community 30 - "src/engine.rs"
Cohesion: 0.10
Nodes (20): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+12 more)

### Community 31 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (38): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+30 more)

### Community 32 - "NetError"
Cohesion: 0.05
Nodes (33): download_bytes_chunked(), bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram() (+25 more)

### Community 33 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.13
Nodes (22): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+14 more)

### Community 36 - "music/rows.rs"
Cohesion: 0.12
Nodes (30): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+22 more)

### Community 37 - "mumina_media.cpp"
Cohesion: 0.06
Nodes (37): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+29 more)

### Community 38 - "mumina-client-core/src/files.rs"
Cohesion: 0.07
Nodes (30): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+22 more)

### Community 39 - "format_cert_fingerprint"
Cohesion: 0.14
Nodes (27): parse_invite_uri(), parse_invite_uri_variants(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads() (+19 more)

### Community 41 - "draw_input.rs"
Cohesion: 0.12
Nodes (25): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+17 more)

### Community 42 - "PublicKeyBytes"
Cohesion: 0.14
Nodes (26): label(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save (+18 more)

### Community 43 - "SessionId"
Cohesion: 0.13
Nodes (5): DrawGame, Effects, Player, remaining_ms(), WordPick

### Community 44 - "screen_share_audio.rs"
Cohesion: 0.13
Nodes (13): main(), resource_dirs(), find(), shared_files_library_end_to_end(), temp_dir(), temp_dir(), wait_for(), watch_party_queue_end_to_end() (+5 more)

### Community 45 - "MusicRequest"
Cohesion: 0.07
Nodes (27): MusicRequest, AddToPlaylist, ClearQueue, CreatePlaylist, DeletePlaylist, Enqueue, History, Library (+19 more)

### Community 46 - "SessionId"
Cohesion: 0.06
Nodes (31): BridgeChannel, BridgePeer, DrawGameSummary, ChannelInfo, ChatFrame, DeleteMessage, EditMessage, Error (+23 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.08
Nodes (32): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+24 more)

### Community 48 - ".render"
Cohesion: 0.15
Nodes (3): FilesUi, FilesUi, save()

### Community 49 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 50 - ".state"
Cohesion: 0.22
Nodes (4): now_ms(), MusicWin, MusicWin, sync()

### Community 51 - "settings_map.rs"
Cohesion: 0.16
Nodes (13): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), edits_apply(), f(), from_data() (+5 more)

### Community 52 - "music/window.rs"
Cohesion: 0.07
Nodes (28): ART_PX, ROW_PX, attach(), GEN_HISTORY, GEN_ITEMS, GEN_LIBRARY, GEN_PLAYLISTS, links_and_searches_are_told_apart() (+20 more)

### Community 53 - "server.rs"
Cohesion: 0.14
Nodes (13): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_chunked_stream(), handle_media_upload_chunked_stream(), handle_video_track_stream(), is_video_restart() (+5 more)

### Community 54 - "audio_file.rs"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 55 - "media.rs"
Cohesion: 0.10
Nodes (14): PlaybackState, duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), PlaybackStatus, Loading, Paused, Playing (+6 more)

### Community 56 - "jpeg.rs"
Cohesion: 0.10
Nodes (4): ActiveLocalShare, ClientController, ClientController, ShareAudioRequest

### Community 57 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 58 - "Bundle"
Cohesion: 0.12
Nodes (20): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+12 more)

### Community 59 - "VideoFrame"
Cohesion: 0.11
Nodes (19): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind (+11 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.05
Nodes (32): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+24 more)

### Community 61 - "media_output.rs"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 62 - "MusicBotEngine"
Cohesion: 0.18
Nodes (5): is_slow(), MusicBotEngine, Origin, Chat, Panel

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.13
Nodes (23): CF_DIB, CF_HDROP, ClipboardGuard, CloseClipboard(), copy_global_bytes(), DragQueryFileW(), FILE_LIST_MIMES, from_hex() (+15 more)

### Community 64 - "draw_select.rs"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 65 - "src/view.rs"
Cohesion: 0.14
Nodes (21): on_snapshot(), install(), open_channel_dialog(), open_channel_menu(), open_peer_menu(), submit_channel_dialog(), on_telemetry(), check() (+13 more)

### Community 66 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (12): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+4 more)

### Community 67 - "capture/windows.rs"
Cohesion: 0.10
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 68 - "desktop/src/media.rs"
Cohesion: 0.11
Nodes (28): apply_status(), start_pump(), clock(), close_player(), control(), install(), join_party(), leave_party() (+20 more)

### Community 69 - "ProtocolError"
Cohesion: 0.08
Nodes (23): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+15 more)

### Community 70 - "MusicCommand"
Cohesion: 0.08
Nodes (32): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+24 more)

### Community 71 - "SharedFileView"
Cohesion: 0.10
Nodes (36): History, history_groups_typing(), ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension() (+28 more)

### Community 72 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 73 - "updater.rs"
Cohesion: 0.10
Nodes (26): apply(), asset_file_name(), asset_names(), current_version(), download_verified(), fetch_release(), install(), install_target() (+18 more)

### Community 74 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 75 - "video_relay.rs"
Cohesion: 0.11
Nodes (13): ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 76 - "mumina-server/src/config.rs"
Cohesion: 0.08
Nodes (13): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command (+5 more)

### Community 77 - "MdxCapture"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 78 - "music_bot_e2e.rs"
Cohesion: 0.13
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 79 - "DrawingSurface"
Cohesion: 0.15
Nodes (4): DrawingSurface, js_round(), DrawingSurface, js_rounding_matches_math_round()

### Community 80 - "cues/mod.rs"
Cohesion: 0.11
Nodes (28): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+20 more)

### Community 81 - "AudioEngine"
Cohesion: 0.08
Nodes (12): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender, SetNormalizer (+4 more)

### Community 82 - "transfers.rs"
Cohesion: 0.14
Nodes (23): drop_on_page(), channels_are_bound_and_controls_independent(), command(), display(), download(), enqueue(), Item, Job (+15 more)

### Community 83 - "attach.rs"
Cohesion: 0.12
Nodes (23): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+15 more)

### Community 84 - "music/cache.rs"
Cohesion: 0.12
Nodes (14): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns(), move_file() (+6 more)

### Community 87 - "bot_e2e.rs"
Cohesion: 0.17
Nodes (15): drop_files(), install(), is_printable(), key_event(), matches_hotkey(), minimize(), ptt(), ptt_allowed() (+7 more)

### Community 88 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.08
Nodes (22): empty_text(), BotPanels, BotPanelsStatus, Failed, Loading, Ready, IncomingPanelRequest, Inner (+14 more)

### Community 89 - "deserialize"
Cohesion: 0.09
Nodes (19): check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility, Compatible (+11 more)

### Community 90 - "ControlMessage"
Cohesion: 0.06
Nodes (33): bot_and_watch_party_control_messages_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel (+25 more)

### Community 91 - "draw/window.rs"
Cohesion: 0.09
Nodes (18): attach(), back(), detach(), invite(), leave(), mark_invited(), on_snapshot(), open_game() (+10 more)

### Community 92 - "clipboard_wayland.rs"
Cohesion: 0.08
Nodes (16): ClipboardUi, Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT (+8 more)

### Community 93 - "AsyncMusicCache"
Cohesion: 0.15
Nodes (5): CachedTrack, safe_file_stem(), AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 94 - "store/library.rs"
Cohesion: 0.12
Nodes (22): chat_event(), map_event(), PublicKeyBytes, chat_attachments_are_listed_while_their_message_lives(), check_manage(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions() (+14 more)

### Community 95 - "draw_surface.rs"
Cohesion: 0.13
Nodes (15): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+7 more)

### Community 96 - "draw/view.rs"
Cohesion: 0.10
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+9 more)

### Community 97 - "mumina_loopback.cpp"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 98 - "release.rs"
Cohesion: 0.13
Nodes (8): DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version(), ReleaseSource

### Community 99 - "BotPanelResponse"
Cohesion: 0.16
Nodes (15): done(), failed(), is_quick(), MusicBotEngine, plural(), MusicBotEngine, read_song_chunk(), song_chunks_cover_the_file_exactly() (+7 more)

### Community 100 - "media_transfer.rs"
Cohesion: 0.15
Nodes (11): MAX_RESUME_ATTEMPTS, open_chunked_download_stream(), probe_details(), read_exact_from_recv(), read_range_chunks(), RemoteMediaReader, RemoteReaderInit, STREAM_BLOCK_BYTES (+3 more)

### Community 101 - "engine_tests.rs"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 102 - "screenshot.rs"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 103 - "draw_game/mod.rs"
Cohesion: 0.23
Nodes (7): deliver(), event(), handle_draw_game_request(), Outbound, ServerState, spawn_draw_game_ticker(), TICK_INTERVAL

### Community 104 - "h264.rs"
Cohesion: 0.12
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 105 - "receive_drop"
Cohesion: 0.36
Nodes (3): poll_readable(), read_with_timeout(), receive_drop()

### Community 106 - "ChannelId"
Cohesion: 0.05
Nodes (9): ChatHistoryPageRaw, ClientSession, PendingHistoryMap, ChatError, SessionNetworkStats, VideoTrackSender, SharePipelineParams, ChannelId (+1 more)

### Community 107 - "arc"
Cohesion: 0.09
Nodes (17): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerCommand, Pause (+9 more)

### Community 108 - "x11.rs"
Cohesion: 0.14
Nodes (7): write_stereo_frame(), MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 109 - "logging.rs"
Cohesion: 0.13
Nodes (5): init(), open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 110 - "store.rs"
Cohesion: 0.10
Nodes (10): channel_crud_and_persistence(), notify_resync(), RawMessageRow, resume_and_dedup_publish_only_on_commit(), sanitize_channel_description(), sanitize_channel_name(), ServerStoreInner, StoredAttachmentMeta (+2 more)

### Community 111 - "share.rs"
Cohesion: 0.09
Nodes (22): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+14 more)

### Community 112 - "BotConfig"
Cohesion: 0.22
Nodes (4): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites(), ServerTarget

### Community 113 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (44): CanvasReject, Full, NoEffect, DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH, DRAW_LOW_TIME_MS, DRAW_SUBPIXEL, DrawCustomWord (+36 more)

### Community 114 - "mumina-update/src/state.rs"
Cohesion: 0.15
Nodes (7): Bundle, .ALL, Bot, Server, bundle_relative(), extract(), bad_versions_round_trip_and_cap()

### Community 115 - "with"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 116 - "src/install.rs"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 117 - "W"
Cohesion: 0.21
Nodes (3): W, focus(), Host<W>

### Community 118 - "JitterBuffer"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 119 - "music/library.rs"
Cohesion: 0.10
Nodes (20): SORTS, create_library_tables(), LIBRARY_COLUMNS, LIBRARY_FILTER, library_filter_treats_wildcards_literally(), LibraryPage, LibraryRow, like_pattern() (+12 more)

### Community 120 - "hotkeys/linux.rs"
Cohesion: 0.17
Nodes (8): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop()

### Community 121 - "share_audio/linux.rs"
Cohesion: 0.21
Nodes (20): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph(), Graph (+12 more)

### Community 122 - "Path"
Cohesion: 0.16
Nodes (12): Cli, main(), pick_channel(), run_session(), MusicBotCore, MusicEngineConfig, decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES (+4 more)

### Community 123 - "dpdfnet_controller.rs"
Cohesion: 0.47
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 124 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 125 - "DrawGamePhase"
Cohesion: 0.12
Nodes (18): DrawGamePhase, Choosing, Drawing, GameOver, Lobby, Reveal, DrawTurnEndReason, AllGuessed (+10 more)

### Community 126 - "mumina-update/src/main.rs"
Cohesion: 0.15
Nodes (13): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+5 more)

### Community 127 - "screen_sharing.rs"
Cohesion: 0.13
Nodes (17): ConnectResult, Connected, TofuMismatch, TofuPrompt, connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound() (+9 more)

### Community 128 - "tests/install.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 129 - "model_install.rs"
Cohesion: 0.11
Nodes (21): ControllerEvent, BotPanelsChanged, ChatError, ChatMessage, ChatMessageUpdated, DrawGame, SharedFilesChanged, VoiceTelemetry (+13 more)

### Community 130 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 131 - "links.rs"
Cohesion: 0.18
Nodes (17): open_with_address(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 132 - "BotCommand"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 133 - "ServerStore"
Cohesion: 0.11
Nodes (15): ChatMessageDto, HistoryQuery, After, Around, Search, handle_word_lists_stream(), word_list_error(), answer() (+7 more)

### Community 134 - "cbor_bytes.rs"
Cohesion: 0.13
Nodes (3): BytesVisitor, deserialize(), serialize()

### Community 135 - "resampler.rs"
Cohesion: 0.11
Nodes (14): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, INTERNAL_SAMPLE_RATE_HZ, catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact() (+6 more)

### Community 136 - "MediaPlayerInfo"
Cohesion: 0.28
Nodes (5): MediaPlayerInfo, MediaPlayerOptions, spawn_bytes(), spawn_reader(), spawn_with()

### Community 137 - "stats.rs"
Cohesion: 0.24
Nodes (16): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+8 more)

### Community 138 - "env"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 139 - "tests.rs"
Cohesion: 0.30
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 140 - "share_audio/windows.rs"
Cohesion: 0.18
Nodes (9): SHARE_AUDIO_CHANNELS, ShareAudioCapture, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open() (+1 more)

### Community 141 - "mumina-protocol"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 142 - "instant"
Cohesion: 0.10
Nodes (18): PartyPlayer, run_party_sync(), SYNC_INTERVAL, clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty (+10 more)

### Community 143 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.11
Nodes (26): a_full_queue_fits_in_one_frame(), a_full_song_chunk_fits_in_one_frame(), Music, frames_cbor_round_trip(), MAX_PANEL_PAGE, MAX_PANEL_TEXT, round_trip(), thumbnails_are_cbor_byte_strings() (+18 more)

### Community 144 - "env"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 145 - "Selection"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 146 - "hashmap"
Cohesion: 0.11
Nodes (14): CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS, on_chat_message(), preview_formats_text_attachments_and_truncates(), send_dbus_notification(), send_os_notification(), truncate_chars() (+6 more)

### Community 147 - "bridge_e2e.rs"
Cohesion: 0.24
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 149 - "connect.rs"
Cohesion: 0.26
Nodes (14): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+6 more)

### Community 151 - "sink.rs"
Cohesion: 0.07
Nodes (35): ReceivedVideoFrame, WriterEvent, Audio, Restart, Video, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, DECODER_QUEUE_FRAMES (+27 more)

### Community 152 - "UpdateError"
Cohesion: 0.16
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 153 - "super"
Cohesion: 0.10
Nodes (7): choose(), range_toggle_and_reverse(), sync_models(), app_project_dirs(), channel_name(), string_model(), sync_model()

### Community 154 - "mumina-bot/src/main.rs"
Cohesion: 0.10
Nodes (8): BotConfig, BOT_SAMPLE_RATE_HZ, EXIT_SERVER_NEWER, Cli, main(), MAX_ECHO_SECONDS, pick_channel(), run_session()

### Community 155 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 156 - "cue_player.rs"
Cohesion: 0.10
Nodes (10): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+2 more)

### Community 157 - "media_player/tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 158 - "src/signature.rs"
Cohesion: 0.20
Nodes (7): VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 159 - "tests/media_playback.rs"
Cohesion: 0.33
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 160 - "mumina-protocol"
Cohesion: 0.38
Nodes (11): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net, mumina-protocol (+3 more)

### Community 161 - "TransferObserver"
Cohesion: 0.26
Nodes (8): download_to_path_chunked(), hash_file_with_progress(), RateLimiter, read_exact_throttled(), SpeedMeter, TransferObserver, upload_file_chunked(), write_throttled()

### Community 162 - "models.rs"
Cohesion: 0.17
Nodes (16): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+8 more)

### Community 163 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 164 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 165 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 166 - "connect_cancel.rs"
Cohesion: 0.40
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 167 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

### Community 168 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 169 - "DrawUi"
Cohesion: 0.25
Nodes (3): DrawUi, models(), wire()

### Community 170 - "DelayEstimator"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 171 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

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

### Community 176 - "matrix"
Cohesion: 0.60
Nodes (5): strategy, strategy, strategy, fail-fast, matrix

### Community 177 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 178 - "manifest.json"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 179 - "draw.rs"
Cohesion: 0.07
Nodes (12): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, CHECKPOINT_EVERY, FILL_TOLERANCE, MAX_CHECKPOINTS (+4 more)

### Community 180 - "MffOutFormat"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

### Community 185 - "DecodedPixelFormat"
Cohesion: 0.20
Nodes (4): ClientController, DecodedPixelFormat, I420, Rgba

### Community 189 - "DrawCanvas"
Cohesion: 0.16
Nodes (15): canvas_refuses_points_past_the_cap(), DrawCanvas, DrawOp, Clear, Extend, Fill, Paste, Redo (+7 more)

### Community 190 - "thumbnails.rs"
Cohesion: 0.17
Nodes (6): generate(), handle_thumbnail_stream(), MAX_CACHED, MAX_SOURCE_BYTES, REQUEST_TIMEOUT, ServerStore

### Community 192 - "bot.rs"
Cohesion: 0.21
Nodes (6): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, VoiceChunk, AUDIO_QUEUE_PACKETS, MAX_BACKLOG_SAMPLES

### Community 193 - "settings_ui.rs"
Cohesion: 0.19
Nodes (16): device_labels(), DPDFNET_MODELS, add_bookmark(), busy(), codec_text(), edit_bookmarks(), install(), key_name() (+8 more)

### Community 196 - "BotAudioMode"
Cohesion: 0.25
Nodes (6): BotAudioMode, MusicStereo, VoiceMono, SpeakerEncoder, Mono, Stereo

### Community 197 - "voice.rs"
Cohesion: 0.22
Nodes (8): MAX_SPEAK_LAG, RAMP_FRAMES, SEQ_RESTART_WINDOW, soft_limit_sample(), soft_limit_stereo(), SPEAK_FRAME, SPEAK_FRAME_SAMPLES, STREAM_LOOKAHEAD_FRAMES

### Community 198 - "ListenerMsg"
Cohesion: 0.31
Nodes (5): ListenerMsg, Forget, Packet, run_listener(), VoiceListener

### Community 199 - "ClipboardAttachment"
Cohesion: 0.24
Nodes (8): attachment_from_offers(), ClipboardAttachment, FilePath, Image, offers_prefer_existing_files_then_images(), oversized_or_empty_images_are_skipped(), read_with_tool(), run_cmd()

### Community 203 - "draw/selection.rs"
Cohesion: 0.24
Nodes (6): HIGHLIGHT, HIGHLIGHT_ALPHA, highlight(), image(), lasso_commands(), lasso_loop_closes_and_highlight_follows_the_mask()

### Community 204 - "render.py"
Cohesion: 0.27
Nodes (8): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase()

### Community 205 - "SoundCue"
Cohesion: 0.39
Nodes (3): embed_one!, embed_two!, SoundCue

### Community 206 - "PasteTransform"
Cohesion: 0.53
Nodes (3): clockwise_and_reflected(), Mapping, PasteTransform

### Community 207 - "MusicSource"
Cohesion: 0.11
Nodes (11): After, MusicWin, MusicWin, MusicSource, History, Library, Link, Playlist (+3 more)

### Community 208 - "SessionEvent"
Cohesion: 0.12
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, ControlError (+13 more)

### Community 209 - "share_audio.rs"
Cohesion: 0.18
Nodes (16): list_apps(), support(), list_share_audio_apps(), open_share_audio(), share_audio_support(), ShareAudioApp, ShareAudioMode, Application (+8 more)

### Community 229 - "DrawChatKind"
Cohesion: 0.25
Nodes (8): DrawChatKind, Chat, Close, Correct, Error, Guess, Insider, System

### Community 248 - "fuzzy.rs"
Cohesion: 0.24
Nodes (8): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), is_word_boundary(), match_token(), within_one_edit()

### Community 250 - "mumina-protocol/src/media.rs"
Cohesion: 0.12
Nodes (18): chunked_media_frames_round_trip(), ChunkedDownloadRequest, ChunkedDownloadResponse, Err, Ok, ChunkedUploadInitResponse, Deduplicated, Err (+10 more)

### Community 251 - "DrawGameRequest"
Cohesion: 0.12
Nodes (14): ClientController, DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join (+6 more)

### Community 259 - "draw_surface/tests.rs"
Cohesion: 0.39
Nodes (7): cut_rotate_and_resize_are_one_replayable_action(), magic_lasso_picks_only_the_drawing_it_loops_around(), paste_copies_pixels_undoes_and_replays(), replay_reproduces_identical_pixels(), stroke(), strokes_fill_and_undo_follow_protocol_rules(), transparent_paste_leaves_out_the_white_background()

### Community 274 - "src/controller.rs"
Cohesion: 0.06
Nodes (25): LiveAudioParams, ChatHistoryPageView, to_chat_message_view(), connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt (+17 more)

### Community 275 - "music/controller.rs"
Cohesion: 0.24
Nodes (7): entry_from_cached(), entry_from_resolved(), MAX_CONSECUTIVE_ERRORS, entry_from_saved(), QUEUE_PAGE_SIZE, ResolvedLinkPlaylist, TrackEntry

### Community 276 - "mumina_bot_bridge.rs"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 277 - "Tool"
Cohesion: 0.15
Nodes (11): Tool, Brush, Ellipse, Eraser, Fill, Lasso, Line, Picker (+3 more)

### Community 278 - "bot_song.rs"
Cohesion: 0.15
Nodes (10): PANEL_REQUEST_TIMEOUT, BotPanels, SavedBotSong, SONG_DOWNLOAD_CANCELLED, SongFileInfo, TransferPhase, Deduplicated, Downloading (+2 more)

### Community 279 - "hotkeys/windows.rs"
Cohesion: 0.27
Nodes (4): create_windows_backend(), GetAsyncKeyState(), keybind_to_vk(), Win32HotkeyBackend

### Community 283 - "WatchPartyQueueRequest"
Cohesion: 0.25
Nodes (8): WatchPartyQueueRequest, Add, Advance, Clear, Move, PlayNow, Remove, Viewer

## Knowledge Gaps
- **653 isolated node(s):** `Connected`, `Connecting`, `Disconnected`, `Bypass`, `DpdfNet` (+648 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1852 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **81 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `FilesUi`, `super`, `links.rs`, `stats.rs`, `pixels.rs`, `ClientController`, `hashmap`, `draw/window.rs`, `connect.rs`, `super`, `screen_share.rs`, `DrawUi`, `DrawUi`, `PublicKeyBytes`, `.render`, `.state`, `draw.rs`, `music/window.rs`, `src/view.rs`, `settings_ui.rs`, `desktop/src/media.rs`, `updater.rs`, `.render_selection`, `draw/selection.rs`, `MusicSource`, `transfers.rs`, `attach.rs`, `bot_e2e.rs`, `mumina-client-core/src/bot_panel.rs`, `draw/window.rs`, `share.rs`?**
  _High betweenness centrality (0.077) - this node is a cross-community bridge._
- **Are the 30 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 30 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Connected`, `Connecting`, `Disconnected` to the rest of the system?**
  _653 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `App` be split into smaller, more focused modules?**
  _Cohesion score 0.05854341736694678 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `SessionId` to `App`, `mumina-client-core/src/draw_game.rs`, `stats.rs`, `ClientController`, `mixer.rs`, `instant`, `bot.rs`, `src/controller.rs`, `mumina-protocol/src/bot_panel.rs`, `bridge/mod.rs`, `mumina_media.cpp`, `PartyBot`, `bot_song.rs`, `mumina-bot/src/main.rs`, `sink.rs`, `screen_share.rs`, `sender.rs`, `src/engine.rs`, `bot_panels.rs`, `draw_game/engine.rs`, `hw/mod.rs`, `SessionId`, `server.rs`, `jpeg.rs`, `bot.rs`, `voice.rs`, `ListenerMsg`, `share_audio_rx.rs`, `video_relay.rs`, `SessionEvent`, `AudioEngine`, `share_audio.rs`, `mumina-client-core/src/bot_panel.rs`, `ControlMessage`, `store/library.rs`, `engine_tests.rs`, `draw_game/mod.rs`, `ChannelId`, `mumina-protocol/src/lib.rs`, `JitterBuffer`, `DrawGamePhase`?**
  _High betweenness centrality (0.059) - this node is a cross-community bridge._
- **Should `FilesUi` be split into smaller, more focused modules?**
  _Cohesion score 0.06414414414414414 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `mumina_media.cpp` to `model_install.rs`, `vad_calibration.rs`, `MediaPlayerInfo`, `mumina-client-core/src/lib.rs`, `ClientEngine`, `ClientController`, `instant`, `src/controller.rs`, `bot_song.rs`, `sender.rs`, `screen_share.rs`, `NetError`, `TransferObserver`, `models.rs`, `mumina-client-core/src/files.rs`, `format_cert_fingerprint`, `PublicKeyBytes`, `SessionId`, `jpeg.rs`, `DecodedPixelFormat`, `Bundle`, `SessionEvent`, `mumina-client-core/src/bot_panel.rs`, `deserialize`, `media_transfer.rs`, `ChannelId`, `arc`, `DrawGameRequest`?**
  _High betweenness centrality (0.058) - this node is a cross-community bridge._