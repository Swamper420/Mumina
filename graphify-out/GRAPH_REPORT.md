# Graph Report - Mumina  (2026-12-11)

## Corpus Check
- 200 files · ~276,728 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 53 file(s) not represented in the graph (top: .slint 36, (none) 4, .service 4)

## Summary
- 5640 nodes · 15310 edges · 220 communities (173 shown, 47 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 583 edges (avg confidence: 0.82)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `17510c00`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- FilesUi
- BotError
- cache.rs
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
- mumina-protocol/src/lib.rs
- ClientSettings
- bot.rs
- bridge/mod.rs
- store.rs
- draw/window.rs
- music/controller.rs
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
- arc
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
- DrawUi
- connect.rs
- h264.rs
- share_audio.rs
- media_transfer.rs
- draw_game/mod.rs
- mumina-update/src/main.rs
- ChannelId
- sink.rs
- SharedFileView
- mumina_loopback.cpp
- TransferObserver
- VideoSinkHub
- mumina-net/src/lib.rs
- SoundCue
- mumina-client-core/src/draw_game.rs
- with
- bot_e2e.rs
- engine_tests.rs
- mumina-update/src/main.rs
- draw_game/mod.rs
- PublicKeyBytes
- format_cert_fingerprint
- bot_e2e.rs
- SessionEvent
- mumina-bot/src/music/mod.rs
- release.rs
- src/view.rs
- encode_cbor_frame
- ClientEngine
- mumina-server/src/watch_party.rs
- MffEncoder
- MffEncoderConfig
- NetError
- logging.rs
- share.rs
- share_audio/mod.rs
- ConnectRequest
- windows_dxgi.rs
- vad_calibration.rs
- ChatFrame
- MffEncoderConfig
- bot_panels.rs
- MusicRequest
- format_cert_fingerprint
- settings_map.rs
- ClientError
- MediaPlayerInfo
- hotkeys/linux.rs
- UpdateError
- ActivateHandler
- MffEncoderConfig
- jobs
- Input
- HotkeyBackendStatus
- jobs
- AttachmentMetaDto
- env
- bridge_e2e.rs
- ActivateHandler
- PlayerShared
- VideoPull
- screen_sharing.rs
- hashmap
- screen_sharing.rs
- Bundle
- src/signature.rs
- Reader
- env
- tests.rs
- CachedTrack
- mumina-protocol
- fuzzy.rs
- music/mod.rs
- VideoSink
- cbor_bytes.rs
- music/rows.rs
- Mumina Self-Hosting & Packaging Guide
- include
- desktop/src/music/mod.rs
- src/session.rs
- super
- manifest.json
- X11ScreenCapturer
- publish-release
- on
- format_cert_fingerprint
- F
- BotPanelResponse
- music_bot_e2e.rs
- pathbuf
- store.rs
- v0.1.0-alpha.2.md
- matrix
- MffSrcFormat
- matrix
- MffOutFormat
- build-appimage.sh
- mumina-bot/src/main.rs
- thumbnails.rs
- music/controller.rs
- TransferControl
- tests/draw_game.rs
- DrawTurnEndReason
- .start_screen_share
- models.rs
- model_auto_install.rs
- DrawUi
- write_cbor_frame
- dpdfnet_controller.rs

## God Nodes (most connected - your core abstractions)
1. `App` - 262 edges
2. `ClientError` - 199 edges
3. `SessionId` - 196 edges
4. `ChannelId` - 157 edges
5. `BotError` - 149 edges
6. `ClientSession` - 118 edges
7. `ClientController` - 103 edges
8. `Bot` - 92 edges
9. `ServerError` - 88 edges
10. `ClientSnapshot` - 83 edges

## Surprising Connections (you probably didn't know these)
- `resolve_address()` --calls--> `parse_invite_uri()`  [INFERRED]
  apps/desktop/src/connect.rs → crates/mumina-client-core/src/controller.rs
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs
- `message_row()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/chat/rows.rs → crates/mumina-client-core/src/chat.rs
- `key_name()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `apps/desktop/src/chat.rs -> apps/desktop/src/chat/rows.rs -> apps/desktop/src/chat.rs`
- 2-file cycle: `apps/desktop/src/draw.rs -> apps/desktop/src/draw/window.rs -> apps/desktop/src/draw.rs`
- 2-file cycle: `crates/mumina-client-core/src/bot_panel.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/bot_panel.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/bot_panel.rs`
- 2-file cycle: `crates/mumina-protocol/src/bot_panel.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/bot_panel.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`

## Communities (220 total, 47 thin omitted)

### Community 0 - "FilesUi"
Cohesion: 0.06
Nodes (66): format_bytes(), apply_speed_limits(), cancel_transfer(), clear_transfer_if(), error(), format_speed(), fraction(), go_to_message() (+58 more)

### Community 1 - "BotError"
Cohesion: 0.05
Nodes (36): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+28 more)

### Community 2 - "cache.rs"
Cohesion: 0.11
Nodes (14): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns(), move_file() (+6 more)

### Community 3 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (35): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+27 more)

### Community 4 - "sink.rs"
Cohesion: 0.15
Nodes (14): DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN (+6 more)

### Community 5 - "App"
Cohesion: 0.07
Nodes (55): App, load_thumb(), cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, install() (+47 more)

### Community 6 - "capture/linux.rs"
Cohesion: 0.06
Nodes (30): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), next_token(), open_linux_capturer(), parse_ppm_p6() (+22 more)

### Community 7 - "mumina_ffmpeg.cpp"
Cohesion: 0.06
Nodes (27): ShareAudioCapture, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close() (+19 more)

### Community 8 - "ServerState"
Cohesion: 0.05
Nodes (49): DrawGameSummary, ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError (+41 more)

### Community 9 - "ClientController"
Cohesion: 0.07
Nodes (39): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+31 more)

### Community 10 - "VoiceSpeaker"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 11 - "share_audio/linux.rs"
Cohesion: 0.16
Nodes (21): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+13 more)

### Community 12 - "screen_share.rs"
Cohesion: 0.06
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES (+14 more)

### Community 13 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 14 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (60): SORTS, a_full_queue_fits_in_one_frame(), Publish, Updated, Music, frames_cbor_round_trip(), MAX_PANEL_PAGE, MAX_PANEL_QUEUE (+52 more)

### Community 15 - "ClientSettings"
Cohesion: 0.07
Nodes (25): an_older_server_is_reported_as_unsupported(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+17 more)

### Community 16 - "bot.rs"
Cohesion: 0.05
Nodes (31): Cli, main(), pick_channel(), run_session(), BotEvent, ChannelsChanged, Chat, ChatDeleted (+23 more)

### Community 17 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (44): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+36 more)

### Community 18 - "store.rs"
Cohesion: 0.14
Nodes (26): FILES_LIST_PAGE, SharedFileDto, decode_attachment_meta(), is_valid_media_id(), chat_attachments_are_listed_while_their_message_lives(), check_manage(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column() (+18 more)

### Community 19 - "draw/window.rs"
Cohesion: 0.09
Nodes (26): on_window_event(), shutdown(), invite(), leave(), mark_invited(), on_snapshot(), open_game(), show_window() (+18 more)

### Community 20 - "music/controller.rs"
Cohesion: 0.12
Nodes (18): find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json() (+10 more)

### Community 21 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (38): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+30 more)

### Community 22 - "tests/draw_game.rs"
Cohesion: 0.10
Nodes (28): label(), models(), WordLists, ClientController, DrawWordListDraft, DrawWordListRequest, Edit, List (+20 more)

### Community 23 - "mumina_media.cpp"
Cohesion: 0.06
Nodes (37): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+29 more)

### Community 24 - "ServerError"
Cohesion: 0.08
Nodes (32): ChunkedUploadInit, DownloadChunkHeader, ServerError, Crypto, Io, Net, Protocol, Sqlite (+24 more)

### Community 25 - "screen_share.rs"
Cohesion: 0.10
Nodes (21): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+13 more)

### Community 26 - "mumina-bot/src/main.rs"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 27 - "draw_surface.rs"
Cohesion: 0.05
Nodes (26): FLUSH_MS, MAX_CHAT, PAINT_MS, PALETTE, Action, Clear, Fill, Stroke (+18 more)

### Community 28 - "media_output.rs"
Cohesion: 0.07
Nodes (29): bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), DenoiserStatus, Bypassed, DpdfNetActive (+21 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.08
Nodes (23): CHOOSE_TIME, MAX_CUSTOM_WORDS_TOTAL, builtin_list_is_clean_and_unique(), builtin_words(), BUILTIN_WORDS_TXT, clean_custom_word(), clean_saved_word(), compact() (+15 more)

### Community 31 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 32 - "audio_file.rs"
Cohesion: 0.09
Nodes (28): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+20 more)

### Community 33 - "Playlist"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 34 - "DrawOp"
Cohesion: 0.08
Nodes (30): OpQueue, queue_merges_extends(), canvas_refuses_points_past_the_cap(), CanvasReject, Full, NoEffect, DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH (+22 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.11
Nodes (10): mixer_normalizes_loud_sender_toward_target(), SenderOverride, VoiceMixer, SessionId, CustomWord, DrawGame, Effects, Player (+2 more)

### Community 36 - "video.rs"
Cohesion: 0.08
Nodes (18): frame_loop(), frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_video_thumb(), frame(), jpeg() (+10 more)

### Community 37 - "server.rs"
Cohesion: 0.14
Nodes (16): broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection(), handle_media_download_chunked_stream(), handle_media_download_stream(), handle_media_upload_chunked_stream(), handle_media_upload_stream() (+8 more)

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.19
Nodes (4): MusicBotEngine, Origin, Chat, Panel

### Community 39 - "draw_input.rs"
Cohesion: 0.11
Nodes (29): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+21 more)

### Community 40 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 41 - "audio_file.rs"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 42 - "ClientSettings"
Cohesion: 0.08
Nodes (32): to_peer_view(), ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved() (+24 more)

### Community 43 - "draw/window.rs"
Cohesion: 0.05
Nodes (32): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+24 more)

### Community 44 - "mixer.rs"
Cohesion: 0.06
Nodes (21): check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility, Compatible (+13 more)

### Community 45 - "Playlist"
Cohesion: 0.13
Nodes (8): format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), titles(), TrackEntry

### Community 46 - "capture/windows.rs"
Cohesion: 0.07
Nodes (44): list_linux_sources(), list_x11_monitors(), list_screen_sources(), open_screen_capturer(), SyntheticScreenCapturer, BI_RGB, BitBlt(), BitmapInfo (+36 more)

### Community 47 - "arc"
Cohesion: 0.13
Nodes (8): DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN, DecodedPixelFormat, I420, Rgba

### Community 48 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.10
Nodes (31): reader(), attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard (+23 more)

### Community 49 - "ClientController"
Cohesion: 0.14
Nodes (8): audio_config_from_settings(), ClientController, ClientSnapshot, StateChanged, VoiceTelemetry, ControllerState, ReconnectTarget, run_reconnect_loop()

### Community 50 - "server.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 51 - "settings_ui.rs"
Cohesion: 0.19
Nodes (16): DPDFNET_MODELS, RESOLUTIONS, add_bookmark(), busy(), codec_text(), edit_bookmarks(), install(), key_name() (+8 more)

### Community 52 - "media_player/mod.rs"
Cohesion: 0.13
Nodes (10): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, PlayerEntry (+2 more)

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.08
Nodes (12): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender, SetNormalizer (+4 more)

### Community 54 - "MusicCommand"
Cohesion: 0.08
Nodes (33): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+25 more)

### Community 55 - "media.rs"
Cohesion: 0.11
Nodes (13): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 56 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 57 - "media.rs"
Cohesion: 0.06
Nodes (30): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+22 more)

### Community 58 - "Bundle"
Cohesion: 0.15
Nodes (11): bundle_relative(), extract(), is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version() (+3 more)

### Community 59 - "music/window.rs"
Cohesion: 0.08
Nodes (28): ART_PX, ROW_PX, clock(), now_ms(), channel_name(), GEN_HISTORY, GEN_ITEMS, GEN_LIBRARY (+20 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 61 - "desktop/src/media.rs"
Cohesion: 0.09
Nodes (37): clock(), close_all(), close_player(), control(), DEFAULT_PARTY_VOLUME, format_clock(), install(), join_party() (+29 more)

### Community 62 - "attach.rs"
Cohesion: 0.08
Nodes (32): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+24 more)

### Community 63 - "clipboard_wayland.rs"
Cohesion: 0.12
Nodes (8): is_would_block(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, run(), setup(), Shared, State

### Community 64 - "src/controller.rs"
Cohesion: 0.07
Nodes (22): peer_row(), tree_rows(), LiveAudioParams, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt (+14 more)

### Community 65 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.08
Nodes (24): empty_text(), BotPanels, BotPanelsStatus, Failed, Loading, Ready, Unsupported, Inner (+16 more)

### Community 66 - "updater.rs"
Cohesion: 0.09
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_cells(), hint_cells_split_words_and_count_letters(), HINTS, index_of(), model() (+9 more)

### Community 67 - "panel.rs"
Cohesion: 0.07
Nodes (41): status_code(), tab_labels(), MusicBotCore, artist(), build_panel(), cached_track_view(), DRIFT_MS, entry_from_saved() (+33 more)

### Community 68 - "mumina-video/src/lib.rs"
Cohesion: 0.06
Nodes (33): SharePipelineParams, blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged (+25 more)

### Community 69 - "ProtocolError"
Cohesion: 0.10
Nodes (20): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind (+12 more)

### Community 71 - "connect.rs"
Cohesion: 0.22
Nodes (14): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+6 more)

### Community 72 - "h264.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 73 - "share_audio.rs"
Cohesion: 0.11
Nodes (4): ActiveLocalShare, ClientController, encoder_config_from_settings(), ScreenCapturer

### Community 74 - "media_transfer.rs"
Cohesion: 0.10
Nodes (14): MAX_RESUME_ATTEMPTS, read_exact_from_recv(), read_range_chunks(), RemoteMediaReader, RemoteReaderInit, Ready, Unsupported, STREAM_BLOCK_BYTES (+6 more)

### Community 75 - "draw_game/mod.rs"
Cohesion: 0.11
Nodes (22): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+14 more)

### Community 76 - "mumina-update/src/main.rs"
Cohesion: 0.14
Nodes (17): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+9 more)

### Community 77 - "ChannelId"
Cohesion: 0.05
Nodes (10): ChatHistoryPageView, ControllerState, run_party_sync(), ChatHistoryPageRaw, ClientSession, ChatError, LiveWatchParty, WatchPartyRegistry (+2 more)

### Community 78 - "sink.rs"
Cohesion: 0.08
Nodes (13): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command (+5 more)

### Community 79 - "SharedFileView"
Cohesion: 0.15
Nodes (27): file_subtitle(), ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension(), file() (+19 more)

### Community 80 - "mumina_loopback.cpp"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 81 - "TransferObserver"
Cohesion: 0.31
Nodes (10): download_to_path_chunked(), download_to_path_legacy(), hash_file_with_progress(), RateLimiter, read_exact_throttled(), SpeedMeter, TransferObserver, upload_file_chunked() (+2 more)

### Community 82 - "VideoSinkHub"
Cohesion: 0.14
Nodes (7): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub, VideoStreamTelemetry

### Community 83 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (21): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+13 more)

### Community 84 - "SoundCue"
Cohesion: 0.08
Nodes (35): AcousticNote, all_cues_synthesize_clean_click_free_pcm(), apply_room_reverb(), apply_soundboard_body(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueSpec, ModalPartial (+27 more)

### Community 85 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.08
Nodes (29): Local, Pump, age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DrawGameChange, DrawGameEnvelope, LocalDrawGame (+21 more)

### Community 86 - "with"
Cohesion: 0.10
Nodes (29): on_snapshot(), apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release() (+21 more)

### Community 87 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 88 - "engine_tests.rs"
Cohesion: 0.12
Nodes (32): DrawChatKind, Chat, Close, Correct, Error, Guess, Insider, System (+24 more)

### Community 89 - "mumina-update/src/main.rs"
Cohesion: 0.18
Nodes (12): Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run(), save_state() (+4 more)

### Community 90 - "draw_game/mod.rs"
Cohesion: 0.16
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 91 - "PublicKeyBytes"
Cohesion: 0.19
Nodes (12): chat_event(), map_event(), to_chat_message_view(), ChatMessageDto, PublicKeyBytes, handle_word_lists_stream(), word_list_error(), answer() (+4 more)

### Community 92 - "format_cert_fingerprint"
Cohesion: 0.25
Nodes (20): auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), connect(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads() (+12 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.09
Nodes (23): ControllerEvent, BotPanelsChanged, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, DrawGame, SharedFilesChanged (+15 more)

### Community 94 - "SessionEvent"
Cohesion: 0.11
Nodes (21): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, ControlError (+13 more)

### Community 95 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.25
Nodes (7): MusicEngineConfig, decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY

### Community 96 - "release.rs"
Cohesion: 0.10
Nodes (11): host_arch(), VERSION_FILE, DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES (+3 more)

### Community 97 - "src/view.rs"
Cohesion: 0.08
Nodes (19): install(), on_event(), start_event_pump(), install(), open_channel_dialog(), open_channel_menu(), open_peer_menu(), submit_channel_dialog() (+11 more)

### Community 98 - "encode_cbor_frame"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 99 - "ClientEngine"
Cohesion: 0.11
Nodes (10): AudioDeviceInfo, AudioDeviceInventory, list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting (+2 more)

### Community 100 - "mumina-server/src/watch_party.rs"
Cohesion: 0.11
Nodes (15): ClientController, position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play, Seek, WatchPartyState (+7 more)

### Community 101 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 102 - "MffEncoderConfig"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 103 - "NetError"
Cohesion: 0.06
Nodes (31): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram(), write_video_frame() (+23 more)

### Community 104 - "logging.rs"
Cohesion: 0.14
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 105 - "share.rs"
Cohesion: 0.16
Nodes (15): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+7 more)

### Community 106 - "share_audio/mod.rs"
Cohesion: 0.08
Nodes (27): support(), tool_on_path(), list_share_audio_apps(), open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_CHANNELS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES (+19 more)

### Community 107 - "ConnectRequest"
Cohesion: 0.40
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 108 - "windows_dxgi.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 109 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 110 - "ChatFrame"
Cohesion: 0.25
Nodes (8): ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted, SendMessage

### Community 111 - "MffEncoderConfig"
Cohesion: 0.17
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 112 - "bot_panels.rs"
Cohesion: 0.12
Nodes (23): BotPanelFrame, Error, Incoming, Removed, Reply, Request, Respond, Retract (+15 more)

### Community 113 - "MusicRequest"
Cohesion: 0.05
Nodes (37): MusicPlacement, End, Next, Now, MusicRequest, AddToPlaylist, ClearQueue, CreatePlaylist (+29 more)

### Community 114 - "format_cert_fingerprint"
Cohesion: 0.23
Nodes (14): escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len(), links_become_markdown_links() (+6 more)

### Community 115 - "settings_map.rs"
Cohesion: 0.26
Nodes (13): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), edits_apply(), f() (+5 more)

### Community 116 - "ClientError"
Cohesion: 0.06
Nodes (26): BotPanelsView, ClientController, ClientController, ClientController, ClientError, Audio, AuthRejected, BotPanel (+18 more)

### Community 117 - "MediaPlayerInfo"
Cohesion: 0.28
Nodes (5): MediaPlayerInfo, MediaPlayerOptions, spawn_bytes(), spawn_reader(), spawn_with()

### Community 118 - "hotkeys/linux.rs"
Cohesion: 0.19
Nodes (8): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop()

### Community 119 - "UpdateError"
Cohesion: 0.16
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 120 - "ActivateHandler"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 121 - "MffEncoderConfig"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 122 - "jobs"
Cohesion: 0.32
Nodes (7): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size()

### Community 123 - "Input"
Cohesion: 0.24
Nodes (7): ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 124 - "HotkeyBackendStatus"
Cohesion: 0.13
Nodes (14): create_hotkey_backend(), HotkeyBackend, HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind(), ManualHotkeyBackend (+6 more)

### Community 125 - "jobs"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 126 - "AttachmentMetaDto"
Cohesion: 0.08
Nodes (25): UploadOutcome, AttachmentMetaDto, MediaUploadResponse, Err, Ok, chunked_media_frames_round_trip(), ChunkedDownloadRequest, ChunkedDownloadResponse (+17 more)

### Community 127 - "env"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 128 - "bridge_e2e.rs"
Cohesion: 0.22
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 130 - "PlayerShared"
Cohesion: 0.23
Nodes (4): open_audio(), OpenReply, PlayerShared, run()

### Community 131 - "VideoPull"
Cohesion: 0.15
Nodes (12): PULL_KIND_DECODED, PULL_KIND_EMPTY, PULL_KIND_ENCODED, PULL_KIND_GONE, VideoPull, Decoded, Empty, Encoded (+4 more)

### Community 132 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 133 - "hashmap"
Cohesion: 0.18
Nodes (6): MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), Thumbs

### Community 134 - "screen_sharing.rs"
Cohesion: 0.57
Nodes (6): SharedFilesView, connect(), find(), shared_files_library_end_to_end(), temp_dir(), wait_for()

### Community 135 - "Bundle"
Cohesion: 0.11
Nodes (10): main(), resource_dirs(), Bundle, .ALL, Bot, Server, Result, bad_versions_round_trip_and_cap() (+2 more)

### Community 136 - "src/signature.rs"
Cohesion: 0.18
Nodes (12): decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, Verifier, accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name() (+4 more)

### Community 137 - "Reader"
Cohesion: 0.24
Nodes (4): poll_readable(), read_with_timeout(), Reader, WaylandClipboard

### Community 138 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 139 - "tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 140 - "CachedTrack"
Cohesion: 0.16
Nodes (5): CachedTrack, safe_file_stem(), AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 141 - "mumina-protocol"
Cohesion: 0.45
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 142 - "fuzzy.rs"
Cohesion: 0.38
Nodes (8): is_word_boundary(), match_token(), matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), within_one_edit()

### Community 143 - "music/mod.rs"
Cohesion: 0.29
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 145 - "cbor_bytes.rs"
Cohesion: 0.12
Nodes (3): BytesVisitor, deserialize(), serialize()

### Community 146 - "music/rows.rs"
Cohesion: 0.16
Nodes (24): ago(), duration(), history_rows(), library_rows(), playlist_detail(), playlist_item_rows(), playlist_rows(), queue_rows() (+16 more)

### Community 147 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 148 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 149 - "desktop/src/music/mod.rs"
Cohesion: 0.17
Nodes (20): bar_request(), Local, MusicUi, on_changed(), on_snapshot(), pump_thumbs(), reload(), render() (+12 more)

### Community 150 - "src/session.rs"
Cohesion: 0.08
Nodes (4): ConnectParams, PendingHistoryMap, SessionNetworkStats, VideoTrackSender

### Community 151 - "super"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 152 - "manifest.json"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 153 - "X11ScreenCapturer"
Cohesion: 0.23
Nodes (5): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap<'a>

### Community 154 - "publish-release"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 155 - "on"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 156 - "format_cert_fingerprint"
Cohesion: 0.19
Nodes (6): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites(), ServerTarget, parse_invite_uri(), parse_invite_uri_variants()

### Community 157 - "F"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 158 - "BotPanelResponse"
Cohesion: 0.23
Nodes (10): done(), failed(), index(), is_quick(), MusicBotEngine, plural(), IncomingPanelRequest, BotPanelResponse (+2 more)

### Community 159 - "music_bot_e2e.rs"
Cohesion: 0.17
Nodes (15): ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end() (+7 more)

### Community 160 - "pathbuf"
Cohesion: 0.11
Nodes (10): ConnectResult, Connected, TofuMismatch, TofuPrompt, identity_export_import_persists_and_rejects_invalid(), temp_dir(), connect(), temp_dir() (+2 more)

### Community 161 - "store.rs"
Cohesion: 0.12
Nodes (7): channel_crud_and_persistence(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, sanitize_channel_description(), sanitize_channel_name(), StoredAttachmentMeta, temp_dir()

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

### Community 171 - "mumina-bot/src/main.rs"
Cohesion: 0.20
Nodes (9): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session(), is_watch_party_mime() (+1 more)

### Community 173 - "thumbnails.rs"
Cohesion: 0.15
Nodes (7): generate(), handle_thumbnail_stream(), MAX_CACHED, MAX_SOURCE_BYTES, REQUEST_TIMEOUT, ServerStore, ThumbnailCache

### Community 186 - "music/controller.rs"
Cohesion: 0.18
Nodes (11): entry_from_cached(), entry_from_resolved(), MAX_CONSECUTIVE_ERRORS, PlaybackState, QUEUE_PAGE_SIZE, ResolvedLinkPlaylist, PlaybackStatus, Loading (+3 more)

### Community 188 - "tests/draw_game.rs"
Cohesion: 0.26
Nodes (7): DrawGameView, next_event_matching(), connect(), controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), wait_view()

### Community 189 - "DrawTurnEndReason"
Cohesion: 0.17
Nodes (12): DrawTurnEndReason, AllGuessed, DrawerLeft, Skipped, TimeUp, DrawTurnScore, Phase, Choosing (+4 more)

### Community 202 - ".start_screen_share"
Cohesion: 0.31
Nodes (3): ClientController, ShareAudioRequest, format_pubkey_fingerprint()

### Community 204 - "models.rs"
Cohesion: 0.17
Nodes (14): model_manifest_has_verified_entries_and_sha256_check(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights() (+6 more)

### Community 205 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 214 - "write_cbor_frame"
Cohesion: 0.21
Nodes (7): DownloadedMedia, open_chunked_download_stream(), upload_bytes_chunked(), upload_bytes_legacy(), read_cbor_frame(), write_cbor_frame(), write_stream_kind()

### Community 216 - "dpdfnet_controller.rs"
Cohesion: 0.47
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

## Knowledge Gaps
- **611 isolated node(s):** `ChatDeleted`, `PeerLeft`, `ChannelsChanged`, `Voice`, `VoiceEnded` (+606 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1669 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **47 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `FilesUi`, `draw/window.rs`, `desktop/src/music/mod.rs`, `tests/draw_game.rs`, `draw_surface.rs`, `video.rs`, `mumina-client-core/src/clipboard.rs`, `ClientController`, `settings_ui.rs`, `music/window.rs`, `desktop/src/media.rs`, `attach.rs`, `mumina-client-core/src/bot_panel.rs`, `updater.rs`, `DrawUi`, `connect.rs`, `DrawUi`, `with`, `src/view.rs`, `logging.rs`, `share.rs`, `format_cert_fingerprint`, `ActivateHandler`?**
  _High betweenness centrality (0.065) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 3 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ChatDeleted`, `PeerLeft`, `ChannelsChanged` to the rest of the system?**
  _611 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `FilesUi` be split into smaller, more focused modules?**
  _Cohesion score 0.05777491408934708 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ChannelId` to `App`, `mumina_ffmpeg.cpp`, `ServerState`, `mumina-protocol/src/lib.rs`, `bot.rs`, `bridge/mod.rs`, `store.rs`, `desktop/src/music/mod.rs`, `src/session.rs`, `ServerError`, `Bot`, `store.rs`, `DrawOp`, `server.rs`, `share_audio_rx.rs`, `mumina-bot/src/main.rs`, `mixer.rs`, `arc`, `ClientController`, `music/controller.rs`, `desktop/src/media.rs`, `src/controller.rs`, `mumina-client-core/src/bot_panel.rs`, `panel.rs`, `mumina-video/src/lib.rs`, `ProtocolError`, `media_transfer.rs`, `draw_game/mod.rs`, `SharedFileView`, `TransferObserver`, `mumina-client-core/src/draw_game.rs`, `write_cbor_frame`, `PublicKeyBytes`, `SessionEvent`, `mumina-server/src/watch_party.rs`, `ChatFrame`, `ClientError`, `AttachmentMetaDto`?**
  _High betweenness centrality (0.057) - this node is a cross-community bridge._
- **Should `BotError` be split into smaller, more focused modules?**
  _Cohesion score 0.05480277024992472 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `hw/mod.rs` to `VideoPull`, `sink.rs`, `mumina_ffmpeg.cpp`, `ServerState`, `VoiceSpeaker`, `mumina-protocol/src/lib.rs`, `bot.rs`, `bridge/mod.rs`, `VideoSink`, `desktop/src/music/mod.rs`, `src/session.rs`, `screen_share.rs`, `normalizer.rs`, `BotPanelResponse`, `music_bot_e2e.rs`, `audio_file.rs`, `DrawOp`, `server.rs`, `ClientSettings`, `mumina-bot/src/main.rs`, `ClientController`, `server.rs`, `mumina_ffmpeg.cpp`, `media.rs`, `media.rs`, `desktop/src/media.rs`, `DrawTurnEndReason`, `src/controller.rs`, `mumina-client-core/src/bot_panel.rs`, `mumina-video/src/lib.rs`, `ProtocolError`, `share_audio.rs`, `.start_screen_share`, `draw_game/mod.rs`, `ChannelId`, `VideoSinkHub`, `mumina-client-core/src/draw_game.rs`, `engine_tests.rs`, `PublicKeyBytes`, `SessionEvent`, `mumina-server/src/watch_party.rs`, `share_audio/mod.rs`, `bot_panels.rs`, `ClientError`, `ActivateHandler`?**
  _High betweenness centrality (0.056) - this node is a cross-community bridge._