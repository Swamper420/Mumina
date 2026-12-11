# Graph Report - Mumina  (2026-12-11)

## Corpus Check
- 206 files · ~283,668 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 53 file(s) not represented in the graph (top: .slint 36, (none) 4, .service 4)

## Summary
- 5792 nodes · 15707 edges · 230 communities (178 shown, 52 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 588 edges (avg confidence: 0.82)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `d0ffdd26`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- files/mod.rs
- BotError
- CachedTrack
- mumina-crypto/src/lib.rs
- sink.rs
- App
- capture/linux.rs
- mumina_ffmpeg.cpp
- ServerState
- ClientController
- VoiceSpeaker
- share_audio/linux.rs
- screen_share.rs
- dpdfnet.rs
- draw/window.rs
- ClientSettings
- bot.rs
- bridge/mod.rs
- store.rs
- draw/window.rs
- CachedTrack
- mumina_ffmpeg.cpp
- tests/draw_game.rs
- mumina_media.cpp
- ServerError
- screen_share.rs
- mumina-bot/src/main.rs
- draw_surface.rs
- media_output.rs
- normalizer.rs
- Bot
- Mumina Architecture
- audio_file.rs
- Playlist
- DrawOp
- hw/mod.rs
- video.rs
- server.rs
- share_audio_rx.rs
- draw_input.rs
- normalizer.rs
- audio_file.rs
- ClientSettings
- draw/window.rs
- mixer.rs
- Playlist
- capture/windows.rs
- DecodedPixelFormat
- mumina-client-core/src/clipboard.rs
- ClientController
- server.rs
- settings_ui.rs
- media_player/mod.rs
- mumina_ffmpeg.cpp
- MusicCommand
- media.rs
- jpeg.rs
- media.rs
- Bundle
- music/window.rs
- draw_game/engine.rs
- desktop/src/media.rs
- attach.rs
- clipboard_wayland.rs
- src/controller.rs
- mumina-client-core/src/bot_panel.rs
- updater.rs
- panel.rs
- mumina-video/src/lib.rs
- ProtocolError
- draw.rs
- draw_game/engine.rs
- h264.rs
- share_audio.rs
- draw_game/mod.rs
- mumina-update/src/main.rs
- ChannelId
- sink.rs
- share_audio/mod.rs
- mumina_loopback.cpp
- media_transfer.rs
- VideoSinkHub
- mumina-net/src/lib.rs
- SoundCue
- mumina-client-core/src/draw_game.rs
- with
- bot_e2e.rs
- engine_tests.rs
- mumina-update/src/main.rs
- draw_game/mod.rs
- super
- format_cert_fingerprint
- bot_e2e.rs
- SessionEvent
- music/library.rs
- release.rs
- src/view.rs
- encode_cbor_frame
- ClientEngine
- mumina-server/src/watch_party.rs
- MffEncoder
- player.rs
- framing.rs
- VideoSink
- rc
- mixer.rs
- ConnectRequest
- windows_dxgi.rs
- vad_calibration.rs
- build_tofu_client_config_with_options
- MffEncoderConfig
- bot_panels.rs
- MusicRequest
- format_cert_fingerprint
- settings_map.rs
- ClientError
- NetError
- hotkeys/linux.rs
- UpdateError
- ActivateHandler
- MffEncoderConfig
- jobs
- Input
- controller/bot_panel.rs
- jobs
- StreamKind
- env
- mumina_bot_bridge.rs
- ActivateHandler
- PlayerShared
- VideoPull
- screen_sharing.rs
- hashmap
- screen_sharing.rs
- Bundle
- BotPanelFrame
- Reader
- env
- tests.rs
- mumina-client-core/src/watch_party.rs
- mumina-protocol
- fuzzy.rs
- music/mod.rs
- ControlMessage
- cbor_bytes.rs
- music/rows.rs
- Mumina Self-Hosting & Packaging Guide
- include
- advanced_settings_telemetry.rs
- VideoError
- super
- manifest.json
- publish-release
- on
- KnownServers
- F
- BotPanelResponse
- music_bot_e2e.rs
- screen_share_audio.rs
- ServerError
- v0.1.0-alpha.2.md
- matrix
- MffSrcFormat
- matrix
- MffOutFormat
- desktop/build.rs
- build-appimage.sh
- mumina-bot/src/main.rs
- TofuProbePolicy
- BotPanelsStatus
- DrawGameRequest
- GameEffect
- TransferControl
- tests/draw_game.rs
- mumina-protocol/src/lib.rs
- Selection
- share_audio.rs
- path
- ModelManager
- model_auto_install.rs
- MediaPlayerCommand
- tests/signature.rs
- mumina-bot/src/music/mod.rs

## God Nodes (most connected - your core abstractions)
1. `App` - 299 edges
2. `ClientError` - 202 edges
3. `SessionId` - 196 edges
4. `BotError` - 149 edges
5. `ChannelId` - 147 edges
6. `ClientSession` - 118 edges
7. `ClientController` - 102 edges
8. `Bot` - 91 edges
9. `ServerError` - 88 edges
10. `ClientSnapshot` - 83 edges

## Surprising Connections (you probably didn't know these)
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs
- `key_name()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `set_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `apps/desktop/src/draw.rs -> apps/desktop/src/draw/window.rs -> apps/desktop/src/draw.rs`
- 2-file cycle: `crates/mumina-protocol/src/draw_game.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/draw_game.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/files.rs`
- 2-file cycle: `crates/mumina-client-core/src/bot_panel.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/bot_panel.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/bot_panel.rs`
- 2-file cycle: `crates/mumina-protocol/src/bot_panel.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/bot_panel.rs`
- 2-file cycle: `crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/lib.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/bot.rs`

## Communities (230 total, 52 thin omitted)

### Community 0 - "files/mod.rs"
Cohesion: 0.07
Nodes (37): close(), detach(), install(), on_changed(), on_snapshot(), open(), replace_if_changed(), THUMB_H (+29 more)

### Community 1 - "BotError"
Cohesion: 0.07
Nodes (24): parses_plain_hosts_and_invites(), BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io (+16 more)

### Community 2 - "CachedTrack"
Cohesion: 0.10
Nodes (15): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns(), move_file() (+7 more)

### Community 3 - "mumina-crypto/src/lib.rs"
Cohesion: 0.05
Nodes (35): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+27 more)

### Community 4 - "sink.rs"
Cohesion: 0.16
Nodes (12): DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_EMPTY, PULL_KIND_ENCODED (+4 more)

### Community 5 - "App"
Cohesion: 0.07
Nodes (60): App, cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, install(), jump_to_hit() (+52 more)

### Community 6 - "capture/linux.rs"
Cohesion: 0.04
Nodes (49): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+41 more)

### Community 7 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (25): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+17 more)

### Community 8 - "ServerState"
Cohesion: 0.06
Nodes (35): BridgeChannel, BridgePeer, ClientController, to_peer_view(), format_pubkey_fingerprint(), ChannelId, ChannelInfo, ChatFrame (+27 more)

### Community 9 - "ClientController"
Cohesion: 0.12
Nodes (26): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+18 more)

### Community 10 - "VoiceSpeaker"
Cohesion: 0.05
Nodes (30): BotAudioMode, MusicStereo, VoiceMono, ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES (+22 more)

### Community 11 - "share_audio/linux.rs"
Cohesion: 0.15
Nodes (21): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+13 more)

### Community 12 - "screen_share.rs"
Cohesion: 0.06
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 13 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 14 - "draw/window.rs"
Cohesion: 0.08
Nodes (20): W, back(), detach(), invite(), leave(), mark_invited(), on_snapshot(), open_game() (+12 more)

### Community 15 - "ClientSettings"
Cohesion: 0.07
Nodes (25): an_older_server_is_reported_as_unsupported(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+17 more)

### Community 16 - "bot.rs"
Cohesion: 0.07
Nodes (25): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+17 more)

### Community 17 - "bridge/mod.rs"
Cohesion: 0.05
Nodes (48): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+40 more)

### Community 18 - "store.rs"
Cohesion: 0.15
Nodes (26): SharedFileDto, decode_attachment_meta(), is_valid_media_id(), chat_attachments_are_listed_while_their_message_lives(), check_manage(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions() (+18 more)

### Community 19 - "draw/window.rs"
Cohesion: 0.16
Nodes (12): drop_on_page(), mouse_back(), install(), is_printable(), key_event(), matches_hotkey(), ptt(), ptt_allowed() (+4 more)

### Community 20 - "CachedTrack"
Cohesion: 0.16
Nodes (4): CachedTrack, AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 21 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (38): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+30 more)

### Community 22 - "tests/draw_game.rs"
Cohesion: 0.13
Nodes (26): chat_event(), map_event(), ClientController, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove (+18 more)

### Community 23 - "mumina_media.cpp"
Cohesion: 0.06
Nodes (37): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+29 more)

### Community 24 - "ServerError"
Cohesion: 0.07
Nodes (42): AttachmentMetaDto, chunked_media_frames_round_trip(), ChunkedDownloadRequest, ChunkedDownloadResponse, Err, Ok, ChunkedUploadInit, ChunkedUploadInitResponse (+34 more)

### Community 25 - "screen_share.rs"
Cohesion: 0.10
Nodes (20): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+12 more)

### Community 26 - "mumina-bot/src/main.rs"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 27 - "draw_surface.rs"
Cohesion: 0.08
Nodes (17): Action, Clear, Fill, Stroke, CHECKPOINT_EVERY, clamp_u8(), DrawingSurface, FILL_TOLERANCE (+9 more)

### Community 28 - "media_output.rs"
Cohesion: 0.06
Nodes (36): bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), DenoiserStatus, Bypassed, DpdfNetActive (+28 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.11
Nodes (21): builtin_list_is_clean_and_unique(), builtin_words(), BUILTIN_WORDS_TXT, clean_custom_word(), clean_saved_word(), compact(), custom_words_are_tidied_and_validated(), edit_distance() (+13 more)

### Community 31 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 32 - "audio_file.rs"
Cohesion: 0.06
Nodes (39): EncoderProbe, VideoCodecStatus, SharePipelineParams, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference (+31 more)

### Community 33 - "Playlist"
Cohesion: 0.08
Nodes (12): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+4 more)

### Community 34 - "DrawOp"
Cohesion: 0.13
Nodes (15): OpQueue, queue_merges_extends(), canvas_refuses_points_past_the_cap(), DrawCanvas, DrawOp, Clear, Extend, Fill (+7 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.15
Nodes (4): DrawGame, Effects, Player, WordPick

### Community 36 - "video.rs"
Cohesion: 0.12
Nodes (11): frame_loop(), frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_video_thumb(), frame(), jpeg() (+3 more)

### Community 37 - "server.rs"
Cohesion: 0.06
Nodes (27): deliver(), handle_word_lists_stream(), spawn_draw_game_ticker(), TICK_INTERVAL, word_list_error(), answer(), handle_files_stream(), broadcast_chat() (+19 more)

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.16
Nodes (6): entry_from_cached(), entry_from_resolved(), MusicBotEngine, Origin, Chat, Panel

### Community 39 - "draw_input.rs"
Cohesion: 0.09
Nodes (32): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+24 more)

### Community 40 - "normalizer.rs"
Cohesion: 0.10
Nodes (30): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+22 more)

### Community 41 - "audio_file.rs"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 42 - "ClientSettings"
Cohesion: 0.08
Nodes (31): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+23 more)

### Community 43 - "draw/window.rs"
Cohesion: 0.05
Nodes (32): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+24 more)

### Community 44 - "mixer.rs"
Cohesion: 0.08
Nodes (14): check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility, Compatible, IncompatibleMedia (+6 more)

### Community 45 - "Playlist"
Cohesion: 0.10
Nodes (15): status_view(), PlaybackState, format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), PlaybackStatus, Loading, Paused, Playing (+7 more)

### Community 46 - "capture/windows.rs"
Cohesion: 0.11
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 47 - "DecodedPixelFormat"
Cohesion: 0.16
Nodes (10): DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, MediaPlayerInfo, WATCH_PARTY_SEEK_COOLDOWN, DecodedPixelFormat (+2 more)

### Community 48 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.10
Nodes (31): reader(), attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard (+23 more)

### Community 49 - "ClientController"
Cohesion: 0.08
Nodes (21): status_text(), voice_mode_text(), list_audio_devices(), ClientController, ClientSnapshot, ControllerEvent, BotPanelsChanged, ChatError (+13 more)

### Community 50 - "server.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 51 - "settings_ui.rs"
Cohesion: 0.06
Nodes (42): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+34 more)

### Community 52 - "media_player/mod.rs"
Cohesion: 0.11
Nodes (11): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, PlayerEntry (+3 more)

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.08
Nodes (13): AudioEngine, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender (+5 more)

### Community 54 - "MusicCommand"
Cohesion: 0.08
Nodes (36): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+28 more)

### Community 55 - "media.rs"
Cohesion: 0.12
Nodes (13): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 56 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 57 - "media.rs"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 58 - "Bundle"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 59 - "music/window.rs"
Cohesion: 0.05
Nodes (50): After, MusicWin, channel_name(), detach(), empty_text(), GEN_HISTORY, GEN_ITEMS, GEN_LIBRARY (+42 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 61 - "desktop/src/media.rs"
Cohesion: 0.12
Nodes (23): clock(), close_all(), close_player(), control(), DEFAULT_PARTY_VOLUME, format_clock(), install(), join_party() (+15 more)

### Community 62 - "attach.rs"
Cohesion: 0.11
Nodes (26): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+18 more)

### Community 63 - "clipboard_wayland.rs"
Cohesion: 0.11
Nodes (8): is_would_block(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, run(), setup(), Shared, State

### Community 64 - "src/controller.rs"
Cohesion: 0.08
Nodes (17): connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs(), interleave_addrs_alternates_families(), LAST_ADDR_CONNECT_TIMEOUT (+9 more)

### Community 65 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.12
Nodes (12): BotPanels, Failed, Inner, live(), LivePanel, lock(), on_frame(), Pending (+4 more)

### Community 66 - "updater.rs"
Cohesion: 0.09
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_cells(), hint_cells_split_words_and_count_letters(), HINTS, index_of(), model() (+9 more)

### Community 67 - "panel.rs"
Cohesion: 0.10
Nodes (30): artist(), build_panel(), cached_track_view(), DRIFT_MS, entry_from_saved(), is_playlist_link(), LIBRARY_COUNT_EVERY, MAX_QUEUE (+22 more)

### Community 68 - "mumina-video/src/lib.rs"
Cohesion: 0.10
Nodes (22): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+14 more)

### Community 69 - "ProtocolError"
Cohesion: 0.06
Nodes (39): files_frames_cbor_round_trip(), bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated, control_message_cbor_round_trip(), ChannelCreated (+31 more)

### Community 70 - "draw.rs"
Cohesion: 0.07
Nodes (13): DrawUi, FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, sanitize_op(), DrawUi (+5 more)

### Community 71 - "draw_game/engine.rs"
Cohesion: 0.08
Nodes (18): DrawTurnEndReason, AllGuessed, DrawerLeft, Skipped, TimeUp, DrawTurnScore, CHOOSE_TIME, CustomWord (+10 more)

### Community 72 - "h264.rs"
Cohesion: 0.12
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 73 - "share_audio.rs"
Cohesion: 0.13
Nodes (3): ActiveLocalShare, ClientController, encoder_config_from_settings()

### Community 75 - "draw_game/mod.rs"
Cohesion: 0.35
Nodes (4): event(), handle_draw_game_request(), Outbound, ServerState

### Community 76 - "mumina-update/src/main.rs"
Cohesion: 0.14
Nodes (17): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+9 more)

### Community 77 - "ChannelId"
Cohesion: 0.05
Nodes (9): ChatHistoryPageRaw, ClientSession, ConnectParams, PendingHistoryMap, ReceivedVideoFrame, SessionNetworkStats, VideoTrackSender, DrawGameSummary (+1 more)

### Community 78 - "sink.rs"
Cohesion: 0.10
Nodes (13): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command (+5 more)

### Community 79 - "share_audio/mod.rs"
Cohesion: 0.13
Nodes (11): SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioCapture, ShareAudioDecoder, ShareAudioEncoder (+3 more)

### Community 80 - "mumina_loopback.cpp"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 81 - "media_transfer.rs"
Cohesion: 0.10
Nodes (29): download_to_path_chunked(), download_to_path_legacy(), hash_file_with_progress(), MAX_RESUME_ATTEMPTS, open_chunked_download_stream(), RateLimiter, read_exact_from_recv(), read_exact_throttled() (+21 more)

### Community 82 - "VideoSinkHub"
Cohesion: 0.17
Nodes (5): chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub

### Community 83 - "mumina-net/src/lib.rs"
Cohesion: 0.11
Nodes (6): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS, TofuCertVerifier

### Community 84 - "SoundCue"
Cohesion: 0.08
Nodes (35): AcousticNote, all_cues_synthesize_clean_click_free_pcm(), apply_room_reverb(), apply_soundboard_body(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueSpec, ModalPartial (+27 more)

### Community 85 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.08
Nodes (32): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DrawGameChange, DrawGameEnvelope, LocalDrawGame, low_time_cue_does_not_repeat_when_state_refreshes(), state() (+24 more)

### Community 86 - "with"
Cohesion: 0.10
Nodes (29): on_snapshot(), apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release() (+21 more)

### Community 87 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 88 - "engine_tests.rs"
Cohesion: 0.29
Nodes (18): ANN, BO, chats(), close_guesses_get_a_private_hint(), custom_words_go_to_other_players_only(), CY, faster_guesser_wins_a_duel(), game_with() (+10 more)

### Community 89 - "mumina-update/src/main.rs"
Cohesion: 0.16
Nodes (12): Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run(), save_state() (+4 more)

### Community 90 - "draw_game/mod.rs"
Cohesion: 0.14
Nodes (7): write_stereo_frame(), MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 91 - "super"
Cohesion: 0.06
Nodes (21): MAX_INLINE_IMAGE_PREVIEW_BYTES, PLAYABLE_MEDIA_MIMES, SAFE_IMAGE_PREVIEW_MIMES, SharedFilesHandle, to_view(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex() (+13 more)

### Community 92 - "format_cert_fingerprint"
Cohesion: 0.25
Nodes (19): auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), connect(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads() (+11 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.17
Nodes (14): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), ModelAutoInstallState (+6 more)

### Community 94 - "SessionEvent"
Cohesion: 0.11
Nodes (22): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+14 more)

### Community 95 - "music/library.rs"
Cohesion: 0.11
Nodes (19): SORTS, create_library_tables(), LIBRARY_COLUMNS, LIBRARY_FILTER, library_filter_treats_wildcards_literally(), LibraryPage, LibraryRow, like_pattern() (+11 more)

### Community 96 - "release.rs"
Cohesion: 0.11
Nodes (11): host_arch(), VERSION_FILE, DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES (+3 more)

### Community 97 - "src/view.rs"
Cohesion: 0.11
Nodes (14): install(), on_event(), start_event_pump(), apply_snapshot(), apply_telemetry(), hotkey_warning(), is_connected(), meter_level() (+6 more)

### Community 98 - "encode_cbor_frame"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 99 - "ClientEngine"
Cohesion: 0.13
Nodes (7): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 100 - "mumina-server/src/watch_party.rs"
Cohesion: 0.20
Nodes (11): WatchPartyAction, Pause, Play, Seek, ActiveWatchParty, handle_watch_party_message(), party(), pause_freezes_and_seek_moves_the_clock() (+3 more)

### Community 101 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 102 - "player.rs"
Cohesion: 0.09
Nodes (57): format_bytes(), apply_speed_limits(), cancel_transfer(), clear_transfer_if(), error(), format_speed(), fraction(), go_to_message() (+49 more)

### Community 103 - "framing.rs"
Cohesion: 0.13
Nodes (6): bind_client_endpoint_for(), bind_server_endpoint(), read_stream_kind(), read_video_frame(), write_video_frame(), quic_video_track_uni_stream_round_trip()

### Community 104 - "VideoSink"
Cohesion: 0.23
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 105 - "rc"
Cohesion: 0.07
Nodes (25): ClipboardUi, on_window_event(), shutdown(), apply_quality(), codec_text(), FRAME_RATES, index(), install() (+17 more)

### Community 106 - "mixer.rs"
Cohesion: 0.14
Nodes (16): encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry (+8 more)

### Community 107 - "ConnectRequest"
Cohesion: 0.35
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 108 - "windows_dxgi.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 109 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 110 - "build_tofu_client_config_with_options"
Cohesion: 0.14
Nodes (13): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, QuicConfig (+5 more)

### Community 111 - "MffEncoderConfig"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 112 - "bot_panels.rs"
Cohesion: 0.16
Nodes (14): BotPanelHub, failed_reply(), handle_bot_panel_stream(), Hub, music(), new_streams_get_a_snapshot_and_a_bot_stream_owns_its_panel(), on_frame(), PanelPeer (+6 more)

### Community 113 - "MusicRequest"
Cohesion: 0.05
Nodes (46): ART_PX, bar_request(), install(), Local, MusicUi, on_changed(), on_snapshot(), pump_thumbs() (+38 more)

### Community 114 - "format_cert_fingerprint"
Cohesion: 0.18
Nodes (17): open_with_address(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 115 - "settings_map.rs"
Cohesion: 0.22
Nodes (15): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), DPDFNET_MODELS, edits_apply(), f() (+7 more)

### Community 116 - "ClientError"
Cohesion: 0.04
Nodes (27): ChatHistoryPageView, DownloadedMedia, ClientController, ClientController, ClientController, ClientError, Audio, AuthRejected (+19 more)

### Community 117 - "NetError"
Cohesion: 0.13
Nodes (14): peer_cert_fingerprint(), recv_voice_datagram(), send_voice_datagram(), NetError, CertGen, Connect, Connection, Io (+6 more)

### Community 118 - "hotkeys/linux.rs"
Cohesion: 0.05
Nodes (27): init(), open_log_file(), reload(), TeeGuard, TeeLogWriter, create_linux_backend(), EV_KEY, EvdevHotkeyBackend (+19 more)

### Community 119 - "UpdateError"
Cohesion: 0.15
Nodes (13): Result, UpdateError, Bundle, Failed, Http, Io, Manifest, Signature (+5 more)

### Community 120 - "ActivateHandler"
Cohesion: 0.22
Nodes (16): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+8 more)

### Community 121 - "MffEncoderConfig"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 122 - "jobs"
Cohesion: 0.30
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 123 - "Input"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 124 - "controller/bot_panel.rs"
Cohesion: 0.14
Nodes (12): PANEL_REQUEST_TIMEOUT, PANEL_SLOW_REQUEST_TIMEOUT, BotPanels, SavedBotSong, SONG_DOWNLOAD_CANCELLED, SongFileInfo, BotPanelsHandle, link_and_search_requests_wait_longer() (+4 more)

### Community 125 - "jobs"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 126 - "StreamKind"
Cohesion: 0.17
Nodes (11): StreamKind, BotPanel, Control, DrawWordLists, Files, MediaDownload, MediaDownloadChunked, MediaThumbnail (+3 more)

### Community 127 - "env"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 128 - "mumina_bot_bridge.rs"
Cohesion: 0.16
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 130 - "PlayerShared"
Cohesion: 0.21
Nodes (7): MediaPlayerOptions, OpenReply, PlayerShared, run(), spawn_bytes(), spawn_reader(), spawn_with()

### Community 131 - "VideoPull"
Cohesion: 0.21
Nodes (9): DecodedFrame, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode, Decoded (+1 more)

### Community 132 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 133 - "hashmap"
Cohesion: 0.11
Nodes (14): CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS, on_chat_message(), preview_formats_text_attachments_and_truncates(), send_dbus_notification(), send_os_notification(), truncate_chars() (+6 more)

### Community 134 - "screen_sharing.rs"
Cohesion: 0.57
Nodes (6): SharedFilesView, connect(), find(), shared_files_library_end_to_end(), temp_dir(), wait_for()

### Community 135 - "Bundle"
Cohesion: 0.20
Nodes (6): Bundle, .ALL, Bot, Server, bundle_relative(), extract()

### Community 136 - "BotPanelFrame"
Cohesion: 0.18
Nodes (11): BotPanelFrame, Error, Incoming, Publish, Removed, Reply, Request, Respond (+3 more)

### Community 137 - "Reader"
Cohesion: 0.15
Nodes (7): poll_readable(), read_with_timeout(), Reader, WaylandClipboard, RemoteReaderInit, Ready, Unsupported

### Community 138 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 139 - "tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 140 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.16
Nodes (6): LiveWatchParty, party(), registry_ignores_stale_revisions_and_backdates_by_half_rtt(), WatchPartyRegistry, WatchPartyView, WatchPartyState

### Community 141 - "mumina-protocol"
Cohesion: 0.45
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 142 - "fuzzy.rs"
Cohesion: 0.38
Nodes (8): is_word_boundary(), match_token(), matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), within_one_edit()

### Community 143 - "music/mod.rs"
Cohesion: 0.33
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 144 - "ControlMessage"
Cohesion: 0.07
Nodes (29): ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel, DeleteChannel (+21 more)

### Community 145 - "cbor_bytes.rs"
Cohesion: 0.12
Nodes (3): BytesVisitor, deserialize(), serialize()

### Community 146 - "music/rows.rs"
Cohesion: 0.07
Nodes (49): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+41 more)

### Community 147 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 148 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 149 - "advanced_settings_telemetry.rs"
Cohesion: 0.25
Nodes (6): ConnectResult, Connected, TofuMismatch, TofuPrompt, identity_export_import_persists_and_rejects_invalid(), temp_dir()

### Community 150 - "VideoError"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 151 - "super"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 152 - "manifest.json"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 154 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 155 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 157 - "F"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 158 - "BotPanelResponse"
Cohesion: 0.16
Nodes (16): done(), failed(), index(), is_quick(), MusicBotEngine, plural(), MusicBotEngine, read_song_chunk() (+8 more)

### Community 159 - "music_bot_e2e.rs"
Cohesion: 0.06
Nodes (34): opus_packet_channels(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json() (+26 more)

### Community 160 - "screen_share_audio.rs"
Cohesion: 0.24
Nodes (4): connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 161 - "ServerError"
Cohesion: 0.09
Nodes (21): to_chat_message_view(), ChatMessageDto, ServerError, Crypto, Io, Net, Protocol, Sqlite (+13 more)

### Community 162 - "v0.1.0-alpha.2.md"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 163 - "matrix"
Cohesion: 0.60
Nodes (5): strategy, strategy, strategy, fail-fast, matrix

### Community 164 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 165 - "matrix"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 166 - "MffOutFormat"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

### Community 167 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

### Community 171 - "mumina-bot/src/main.rs"
Cohesion: 0.16
Nodes (11): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session(), is_watch_party_mime() (+3 more)

### Community 175 - "BotPanelsStatus"
Cohesion: 0.33
Nodes (5): BotPanelsStatus, Loading, Ready, Unsupported, BotPanelsView

### Community 181 - "DrawGameRequest"
Cohesion: 0.15
Nodes (13): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+5 more)

### Community 186 - "GameEffect"
Cohesion: 0.33
Nodes (6): GameEffect, Canvas, Chat, Draw, State, Summary

### Community 187 - "TransferControl"
Cohesion: 0.13
Nodes (9): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), show_status() (+1 more)

### Community 188 - "tests/draw_game.rs"
Cohesion: 0.32
Nodes (8): DrawGameView, next_event_matching(), connect(), controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 189 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (44): CanvasReject, Full, NoEffect, DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH, DRAW_LOW_TIME_MS, DRAW_SUBPIXEL, DrawCustomWord (+36 more)

### Community 199 - "Selection"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 202 - "share_audio.rs"
Cohesion: 0.18
Nodes (16): list_apps(), support(), list_share_audio_apps(), open_share_audio(), share_audio_support(), ShareAudioApp, ShareAudioMode, Application (+8 more)

### Community 203 - "path"
Cohesion: 0.16
Nodes (5): main(), resource_dirs(), bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE

### Community 204 - "ModelManager"
Cohesion: 0.35
Nodes (3): audio_config_from_settings(), ModelInstallStatus, ModelManager

### Community 205 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 206 - "MediaPlayerCommand"
Cohesion: 0.16
Nodes (14): ClientController, MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerStatus, drifted_or_stopped_player_is_seeked_and_started() (+6 more)

### Community 214 - "tests/signature.rs"
Cohesion: 0.27
Nodes (11): decode_base64_text(), embedded_release_key_parses(), Verifier, accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key() (+3 more)

### Community 220 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.18
Nodes (12): Cli, main(), pick_channel(), run_session(), MusicBotCore, MusicEngineConfig, decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES (+4 more)

## Knowledge Gaps
- **615 isolated node(s):** `Audio`, `Client`, `Config`, `Crypto`, `FingerprintMismatch` (+610 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1703 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **52 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `ServerState` to `VideoPull`, `sink.rs`, `mumina_ffmpeg.cpp`, `BotPanelFrame`, `VoiceSpeaker`, `mumina-client-core/src/watch_party.rs`, `bot.rs`, `bridge/mod.rs`, `music/rows.rs`, `ControlMessage`, `tests/draw_game.rs`, `screen_share.rs`, `normalizer.rs`, `BotPanelResponse`, `audio_file.rs`, `hw/mod.rs`, `server.rs`, `mumina-bot/src/main.rs`, `ClientController`, `server.rs`, `mumina_ffmpeg.cpp`, `media.rs`, `media.rs`, `GameEffect`, `mumina-protocol/src/lib.rs`, `src/controller.rs`, `mumina-client-core/src/bot_panel.rs`, `draw_game/engine.rs`, `share_audio.rs`, `share_audio.rs`, `draw_game/mod.rs`, `ChannelId`, `MediaPlayerCommand`, `VideoSinkHub`, `mumina-client-core/src/draw_game.rs`, `SessionEvent`, `src/view.rs`, `mumina-server/src/watch_party.rs`, `VideoSink`, `mixer.rs`, `bot_panels.rs`, `MusicRequest`, `ClientError`, `ActivateHandler`, `controller/bot_panel.rs`?**
  _High betweenness centrality (0.071) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 3 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Audio`, `Client`, `Config` to the rest of the system?**
  _615 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `files/mod.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06656426011264721 - nodes in this community are weakly interconnected._
- **Why does `App` connect `App` to `files/mod.rs`, `hashmap`, `draw/window.rs`, `draw/window.rs`, `mumina-client-core/src/clipboard.rs`, `ClientController`, `settings_ui.rs`, `music/window.rs`, `TransferControl`, `desktop/src/media.rs`, `attach.rs`, `updater.rs`, `draw.rs`, `with`, `src/view.rs`, `player.rs`, `rc`, `MusicRequest`, `format_cert_fingerprint`, `ActivateHandler`?**
  _High betweenness centrality (0.063) - this node is a cross-community bridge._
- **Should `BotError` be split into smaller, more focused modules?**
  _Cohesion score 0.06927551560021153 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ServerState` to `files/mod.rs`, `App`, `mumina_ffmpeg.cpp`, `mumina-client-core/src/watch_party.rs`, `bot.rs`, `bridge/mod.rs`, `store.rs`, `ControlMessage`, `ServerError`, `Bot`, `audio_file.rs`, `ServerError`, `server.rs`, `mumina-bot/src/main.rs`, `DecodedPixelFormat`, `ClientController`, `DrawGameRequest`, `mumina-protocol/src/lib.rs`, `src/controller.rs`, `mumina-video/src/lib.rs`, `draw_game/mod.rs`, `ChannelId`, `MediaPlayerCommand`, `media_transfer.rs`, `mumina-client-core/src/draw_game.rs`, `super`, `mumina-bot/src/music/mod.rs`, `SessionEvent`, `src/view.rs`, `mumina-server/src/watch_party.rs`, `MusicRequest`, `ClientError`, `NetError`, `ActivateHandler`, `controller/bot_panel.rs`?**
  _High betweenness centrality (0.042) - this node is a cross-community bridge._