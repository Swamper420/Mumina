# Graph Report - Mumina  (2026-12-12)

## Corpus Check
- 210 files · ~295,495 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 53 file(s) not represented in the graph (top: .slint 36, (none) 4, .service 4)

## Summary
- 5918 nodes · 16131 edges · 244 communities (179 shown, 65 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 614 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `7c4d1f80`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- draw.rs
- BotError
- CachedTrack
- mumina-crypto/src/lib.rs
- VideoPull
- desktop/src/chat.rs
- capture/linux.rs
- mumina_ffmpeg.cpp
- ServerState
- ClientController
- voice.rs
- src/view.rs
- screen_share.rs
- dpdfnet.rs
- W
- ClientSettings
- bridge_e2e.rs
- bridge/mod.rs
- ServerError
- draw/window.rs
- CachedTrack
- mumina_ffmpeg.cpp
- tests/draw_game.rs
- mumina_media.cpp
- SessionEvent
- screen_share.rs
- ControlMessage
- draw_surface.rs
- media_output.rs
- normalizer.rs
- BotEvent
- Mumina Architecture
- audio_file.rs
- Playlist
- DrawOp
- hw/mod.rs
- mumina-client-core/src/lib.rs
- server.rs
- share_audio_rx.rs
- draw_input.rs
- normalizer.rs
- audio_file.rs
- ClientSettings
- draw/window.rs
- desktop/src/music/mod.rs
- Playlist
- capture/windows.rs
- MediaPlayerInfo
- mumina-client-core/src/clipboard.rs
- ClientController
- share_audio_rx.rs
- settings_map.rs
- media_player/mod.rs
- mumina_ffmpeg.cpp
- MusicCommand
- media.rs
- jpeg.rs
- media.rs
- Bundle
- MusicWin
- draw_game/engine.rs
- desktop/src/media.rs
- BotPanels
- clipboard_wayland.rs
- src/controller.rs
- share.rs
- VideoError
- panel.rs
- mumina-video/src/lib.rs
- ProtocolError
- draw/view.rs
- attach.rs
- h264.rs
- ShareAudioCapture
- draw_game/mod.rs
- arc
- ChannelId
- sink.rs
- share_audio/mod.rs
- mumina_loopback.cpp
- VoiceSpeaker
- VideoSinkHub
- mumina-net/src/lib.rs
- SoundCue
- music_bot_e2e.rs
- with
- bot_e2e.rs
- engine_tests.rs
- mumina-update/src/main.rs
- draw_game/mod.rs
- mumina-protocol/src/lib.rs
- format_cert_fingerprint
- bot_e2e.rs
- VideoFrame
- music/library.rs
- release.rs
- sink.rs
- encode_cbor_frame
- ClientEngine
- mumina-server/src/watch_party.rs
- MffEncoder
- FilesUi
- framing.rs
- ShareAudioRx
- rc
- mixer.rs
- ConnectRequest
- windows_dxgi.rs
- vad_calibration.rs
- store/library.rs
- MffEncoderConfig
- bot_panels.rs
- MusicRequest
- format_cert_fingerprint
- build_tofu_client_config_with_options
- ClientError
- controller/bot_panel.rs
- hotkeys/linux.rs
- UpdateError
- ActivateHandler
- MffEncoderConfig
- jobs
- Input
- SharedFileView
- jobs
- StreamKind
- env
- mumina_bot_bridge.rs
- ActivateHandler
- PlayerShared
- logging.rs
- screen_sharing.rs
- media_transfer.rs
- screen_sharing.rs
- Bundle
- Bot
- draw/window.rs
- env
- tests.rs
- settings_ui.rs
- mumina-protocol
- fuzzy.rs
- music/mod.rs
- BotAudioMode
- cbor_bytes.rs
- music/rows.rs
- Mumina Self-Hosting & Packaging Guide
- include
- DrawGameRequest
- DrawUi
- super
- mumina-video/build.rs
- encode_cbor_frame
- publish-release
- on
- F
- BotPanelResponse
- music_bot_e2e.rs
- duration
- v0.1.0-alpha.2.md
- matrix
- MffSrcFormat
- matrix
- MffOutFormat
- desktop/build.rs
- build-appimage.sh
- mumina-bot/src/main.rs
- VideoSink
- receive_drop
- draw.rs
- tests/draw_game.rs
- AttachmentMetaDto
- Selection
- mumina-bot/src/lib.rs
- read_cbor_frame
- Thumbs
- models.rs
- model_auto_install.rs
- duration
- ListenerMsg
- src/signature.rs
- dpdfnet_controller.rs
- music/controller.rs
- .drop_party_player_outside
- format_cert_fingerprint

## God Nodes (most connected - your core abstractions)
1. `App` - 308 edges
2. `ClientError` - 208 edges
3. `SessionId` - 205 edges
4. `BotError` - 149 edges
5. `ChannelId` - 148 edges
6. `ClientSession` - 120 edges
7. `ClientController` - 105 edges
8. `Bot` - 91 edges
9. `ServerError` - 88 edges
10. `ClientSnapshot` - 85 edges

## Surprising Connections (you probably didn't know these)
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs
- `key_name()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `set_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `apps/desktop/src/draw.rs -> apps/desktop/src/draw/window.rs -> apps/desktop/src/draw.rs`
- 2-file cycle: `crates/mumina-protocol/src/draw_game.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/draw_game.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-audio/src/cues.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/cues.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer.rs -> crates/mumina-client-core/src/lib.rs`

## Communities (244 total, 65 thin omitted)

### Community 0 - "draw.rs"
Cohesion: 0.06
Nodes (33): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, MAX_DIAMETER_PX, age_phase(), canvas_follows_turns_and_view_ages_timers() (+25 more)

### Community 1 - "BotError"
Cohesion: 0.08
Nodes (12): entry_from_saved(), AsyncMusicCache, clean_playlist_name(), history_is_newest_first_and_bounded(), HistoryRow, MusicCache, now_ms(), PlaylistItemRow (+4 more)

### Community 2 - "CachedTrack"
Cohesion: 0.11
Nodes (14): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns(), move_file() (+6 more)

### Community 3 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (35): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+27 more)

### Community 4 - "VideoPull"
Cohesion: 0.18
Nodes (11): PULL_KIND_DECODED, PULL_KIND_ENCODED, PULL_KIND_GONE, VideoPull, Decoded, Empty, Encoded, Gone (+3 more)

### Community 5 - "desktop/src/chat.rs"
Cohesion: 0.06
Nodes (60): App, load_thumb(), cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, install() (+52 more)

### Community 6 - "capture/linux.rs"
Cohesion: 0.05
Nodes (37): extract_portal_stream(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions(), next_token(), portal_call_and_wait(), portal_empty_stream_list_is_an_error_not_cancel() (+29 more)

### Community 7 - "mumina_ffmpeg.cpp"
Cohesion: 0.06
Nodes (28): VideoTrackSender, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close() (+20 more)

### Community 8 - "ServerState"
Cohesion: 0.07
Nodes (22): BridgeChannel, DrawGameSummary, ChannelInfo, ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory (+14 more)

### Community 9 - "ClientController"
Cohesion: 0.08
Nodes (34): DecodedFrame, AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load() (+26 more)

### Community 10 - "voice.rs"
Cohesion: 0.13
Nodes (11): MAX_SPEAK_LAG, RAMP_FRAMES, SEQ_RESTART_WINDOW, soft_limit_sample(), soft_limit_stereo(), SPEAK_FRAME, SPEAK_FRAME_SAMPLES, SpeakerDecoder (+3 more)

### Community 11 - "src/view.rs"
Cohesion: 0.09
Nodes (15): install(), on_event(), start_event_pump(), apply_snapshot(), apply_telemetry(), hotkey_warning(), is_connected(), meter_level() (+7 more)

### Community 12 - "screen_share.rs"
Cohesion: 0.07
Nodes (20): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_STEREO_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES (+12 more)

### Community 13 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 14 - "W"
Cohesion: 0.27
Nodes (3): W, focus(), Host<W>

### Community 15 - "ClientSettings"
Cohesion: 0.08
Nodes (25): an_older_server_is_reported_as_unsupported(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+17 more)

### Community 16 - "bridge_e2e.rs"
Cohesion: 0.16
Nodes (11): compute_rms_db(), bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone(), ConnectParams (+3 more)

### Community 17 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (45): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+37 more)

### Community 18 - "ServerError"
Cohesion: 0.05
Nodes (36): ChatMessageDto, ServerError, Crypto, Io, Net, Protocol, Sqlite, Store (+28 more)

### Community 19 - "draw/window.rs"
Cohesion: 0.08
Nodes (27): ClipboardUi, on_window_event(), receive_drops(), shutdown(), drop_on_surface(), CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS (+19 more)

### Community 20 - "CachedTrack"
Cohesion: 0.14
Nodes (6): measure_track_loudness_db(), CachedTrack, safe_file_stem(), AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 21 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (38): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+30 more)

### Community 22 - "tests/draw_game.rs"
Cohesion: 0.14
Nodes (27): label(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save (+19 more)

### Community 23 - "mumina_media.cpp"
Cohesion: 0.06
Nodes (37): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+29 more)

### Community 24 - "SessionEvent"
Cohesion: 0.11
Nodes (22): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+14 more)

### Community 25 - "screen_share.rs"
Cohesion: 0.10
Nodes (19): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), DenoiserEngineConfig (+11 more)

### Community 26 - "ControlMessage"
Cohesion: 0.06
Nodes (33): bot_and_watch_party_control_messages_round_trip(), ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth, ControlError, CreateChannel (+25 more)

### Community 27 - "draw_surface.rs"
Cohesion: 0.07
Nodes (34): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+26 more)

### Community 28 - "media_output.rs"
Cohesion: 0.06
Nodes (27): build_denoiser(), bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), Denoiser, DenoiserStatus, Bypassed (+19 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.11
Nodes (20): builtin_list_is_clean_and_unique(), builtin_words(), BUILTIN_WORDS_TXT, clean_custom_word(), clean_saved_word(), custom_words_are_tidied_and_validated(), edit_distance(), guesses_match_exactly_loosely_or_closely() (+12 more)

### Community 30 - "BotEvent"
Cohesion: 0.12
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 31 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 32 - "audio_file.rs"
Cohesion: 0.08
Nodes (28): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+20 more)

### Community 33 - "Playlist"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 34 - "DrawOp"
Cohesion: 0.10
Nodes (23): OpQueue, queue_merges_extends(), canvas_refuses_points_past_the_cap(), CanvasReject, Full, NoEffect, DrawCanvas, DrawOp (+15 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.12
Nodes (6): DrawGame, Effects, Player, remaining_ms(), WordPick, compact()

### Community 36 - "mumina-client-core/src/lib.rs"
Cohesion: 0.07
Nodes (18): ChatHistoryPageView, check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility (+10 more)

### Community 37 - "server.rs"
Cohesion: 0.09
Nodes (24): write_cbor_frame(), handle_word_lists_stream(), answer(), handle_files_stream(), broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection() (+16 more)

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.17
Nodes (6): entry_from_cached(), entry_from_resolved(), MusicBotEngine, Origin, Chat, Panel

### Community 39 - "draw_input.rs"
Cohesion: 0.09
Nodes (33): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+25 more)

### Community 40 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 41 - "audio_file.rs"
Cohesion: 0.09
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+27 more)

### Community 42 - "ClientSettings"
Cohesion: 0.09
Nodes (27): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+19 more)

### Community 43 - "draw/window.rs"
Cohesion: 0.05
Nodes (32): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+24 more)

### Community 44 - "desktop/src/music/mod.rs"
Cohesion: 0.14
Nodes (24): ART_PX, back(), bar_request(), close(), install(), Local, MusicUi, on_changed() (+16 more)

### Community 45 - "Playlist"
Cohesion: 0.11
Nodes (13): format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), PlaybackStatus, Loading, Paused, Playing, Stopped, Playlist (+5 more)

### Community 46 - "capture/windows.rs"
Cohesion: 0.11
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 47 - "MediaPlayerInfo"
Cohesion: 0.28
Nodes (5): MediaPlayerInfo, MediaPlayerOptions, spawn_bytes(), spawn_reader(), spawn_with()

### Community 48 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.10
Nodes (31): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+23 more)

### Community 49 - "ClientController"
Cohesion: 0.12
Nodes (10): to_chat_message_view(), audio_config_from_settings(), ClientController, ClientSnapshot, StateChanged, VoiceTelemetry, ControllerState, ReconnectTarget (+2 more)

### Community 50 - "share_audio_rx.rs"
Cohesion: 0.14
Nodes (7): CUSHION_MS, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player, ShareAudioStats, spawn_player()

### Community 51 - "settings_map.rs"
Cohesion: 0.19
Nodes (17): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS, edits_apply() (+9 more)

### Community 52 - "media_player/mod.rs"
Cohesion: 0.13
Nodes (11): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, PlayerEntry (+3 more)

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.08
Nodes (12): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender, SetNormalizer (+4 more)

### Community 54 - "MusicCommand"
Cohesion: 0.06
Nodes (43): format_timestamp(), HELP_TEXT, parse_seek(), parse_timestamp(), SeekTarget, Absolute, Backward, Forward (+35 more)

### Community 55 - "media.rs"
Cohesion: 0.11
Nodes (13): ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 56 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 57 - "media.rs"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 58 - "Bundle"
Cohesion: 0.15
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 59 - "MusicWin"
Cohesion: 0.05
Nodes (54): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), After (+46 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 61 - "desktop/src/media.rs"
Cohesion: 0.12
Nodes (27): clock(), close_all(), close_player(), control(), format_clock(), install(), join_party(), leave_party() (+19 more)

### Community 62 - "BotPanels"
Cohesion: 0.11
Nodes (14): BotPanels, Failed, IncomingPanelRequest, Inner, live(), LivePanel, lock(), on_frame() (+6 more)

### Community 63 - "clipboard_wayland.rs"
Cohesion: 0.10
Nodes (9): MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, Shared, State, surface_id() (+1 more)

### Community 64 - "src/controller.rs"
Cohesion: 0.06
Nodes (27): LiveAudioParams, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs(), interleave_addrs_alternates_families() (+19 more)

### Community 65 - "share.rs"
Cohesion: 0.20
Nodes (13): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+5 more)

### Community 66 - "VideoError"
Cohesion: 0.09
Nodes (22): GrimCapturer, has_command(), has_x11_display(), open_linux_capturer(), parse_ppm_p6(), portal_live_capture_produces_frames(), x11_protocol_error_is_reported_not_fatal(), open_screen_capturer() (+14 more)

### Community 67 - "panel.rs"
Cohesion: 0.08
Nodes (39): status_code(), artist(), build_panel(), cached_track_view(), DRIFT_MS, is_playlist_link(), is_quick(), LIBRARY_COUNT_EVERY (+31 more)

### Community 68 - "mumina-video/src/lib.rs"
Cohesion: 0.09
Nodes (25): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+17 more)

### Community 69 - "ProtocolError"
Cohesion: 0.13
Nodes (18): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownVideoCodec, UnsupportedVersion (+10 more)

### Community 70 - "draw/view.rs"
Cohesion: 0.10
Nodes (18): DRAW_TIMES, DrawUi, format_seconds(), hint_cells(), hint_cells_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+10 more)

### Community 71 - "attach.rs"
Cohesion: 0.12
Nodes (24): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+16 more)

### Community 72 - "h264.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 73 - "ShareAudioCapture"
Cohesion: 0.09
Nodes (6): ActiveLocalShare, ClientController, encoder_config_from_settings(), ClientController, OpenedShareAudio, ShareAudioRequest

### Community 75 - "draw_game/mod.rs"
Cohesion: 0.17
Nodes (12): SessionId, CHOOSE_TIME, MAX_PLAYERS, REVEAL_TIME, deliver(), event(), handle_draw_game_request(), Outbound (+4 more)

### Community 76 - "arc"
Cohesion: 0.07
Nodes (19): MANIFEST, MANIFEST_JSON, SharedFilesHandle, to_view(), a_full_listing_page_fits_in_one_frame(), can_manage_shared_file(), files_frames_cbor_round_trip(), FILES_LIST_PAGE (+11 more)

### Community 77 - "ChannelId"
Cohesion: 0.04
Nodes (19): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, VoiceChunk, ChatHistoryPageRaw, ClientSession, PendingHistoryMap, ReceivedVideoFrame (+11 more)

### Community 78 - "sink.rs"
Cohesion: 0.11
Nodes (13): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command (+5 more)

### Community 79 - "share_audio/mod.rs"
Cohesion: 0.06
Nodes (47): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+39 more)

### Community 80 - "mumina_loopback.cpp"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 81 - "VoiceSpeaker"
Cohesion: 0.10
Nodes (9): SpeakCmd, Pause, PcmMono, PcmStereo, PlayTrack, Resume, Seek, Stop (+1 more)

### Community 82 - "VideoSinkHub"
Cohesion: 0.17
Nodes (6): chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub, VideoStreamTelemetry

### Community 83 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (12): client_transport_options_build_for_boundaries(), DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, PinnedFingerprintPolicy, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS, tls_crypto_provider() (+4 more)

### Community 84 - "SoundCue"
Cohesion: 0.08
Nodes (35): AcousticNote, all_cues_synthesize_clean_click_free_pcm(), apply_room_reverb(), apply_soundboard_body(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueSpec, ModalPartial (+27 more)

### Community 85 - "music_bot_e2e.rs"
Cohesion: 0.12
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 86 - "with"
Cohesion: 0.10
Nodes (29): on_snapshot(), apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release() (+21 more)

### Community 87 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 88 - "engine_tests.rs"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 89 - "mumina-update/src/main.rs"
Cohesion: 0.18
Nodes (12): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+4 more)

### Community 90 - "draw_game/mod.rs"
Cohesion: 0.14
Nodes (7): write_stereo_frame(), MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 91 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (54): DrawCustomWord, DrawGamePhase, Choosing, Drawing, GameOver, Lobby, Reveal, DrawGameSettings (+46 more)

### Community 92 - "format_cert_fingerprint"
Cohesion: 0.26
Nodes (19): auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), connect(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads() (+11 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.09
Nodes (23): ControllerEvent, BotPanelsChanged, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, DrawGame, SharedFilesChanged (+15 more)

### Community 94 - "VideoFrame"
Cohesion: 0.13
Nodes (11): AUDIO_QUEUE_PACKETS, AudioTxParams, MAX_BACKLOG_SAMPLES, run(), spawn_share_audio(), VideoCodec, H264, Jpeg (+3 more)

### Community 95 - "music/library.rs"
Cohesion: 0.11
Nodes (20): SORTS, create_library_tables(), LIBRARY_COLUMNS, LIBRARY_FILTER, library_filter_treats_wildcards_literally(), LibraryPage, LibraryRow, like_pattern() (+12 more)

### Community 96 - "release.rs"
Cohesion: 0.13
Nodes (8): DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version(), ReleaseSource

### Community 97 - "sink.rs"
Cohesion: 0.18
Nodes (12): DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES (+4 more)

### Community 98 - "encode_cbor_frame"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 99 - "ClientEngine"
Cohesion: 0.13
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 100 - "mumina-server/src/watch_party.rs"
Cohesion: 0.13
Nodes (21): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+13 more)

### Community 101 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 102 - "FilesUi"
Cohesion: 0.04
Nodes (82): format_bytes(), apply_speed_limits(), cancel_transfer(), clear_transfer_if(), error(), format_speed(), fraction(), go_to_message() (+74 more)

### Community 103 - "framing.rs"
Cohesion: 0.08
Nodes (20): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram(), write_video_frame() (+12 more)

### Community 104 - "ShareAudioRx"
Cohesion: 0.24
Nodes (4): decodes_packets_and_tracks_levels(), Inner, Level, ShareAudioRx

### Community 105 - "rc"
Cohesion: 0.08
Nodes (20): frame_loop(), frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_video_thumb(), frame(), jpeg() (+12 more)

### Community 106 - "mixer.rs"
Cohesion: 0.11
Nodes (17): INTERNAL_SAMPLE_RATE_HZ, encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss() (+9 more)

### Community 107 - "ConnectRequest"
Cohesion: 0.40
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 108 - "windows_dxgi.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 109 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 110 - "store/library.rs"
Cohesion: 0.15
Nodes (25): SharedFileDto, chat_attachments_are_listed_while_their_message_lives(), check_manage(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions(), LIBRARY_EVENT_CAPACITY, LibraryRemoval (+17 more)

### Community 111 - "MffEncoderConfig"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 112 - "bot_panels.rs"
Cohesion: 0.13
Nodes (22): BotPanelFrame, Error, Incoming, Removed, Reply, Request, Respond, Retract (+14 more)

### Community 113 - "MusicRequest"
Cohesion: 0.07
Nodes (30): MusicPlacement, End, Next, Now, MusicRequest, AddToPlaylist, ClearQueue, CreatePlaylist (+22 more)

### Community 114 - "format_cert_fingerprint"
Cohesion: 0.18
Nodes (17): open_with_address(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 115 - "build_tofu_client_config_with_options"
Cohesion: 0.23
Nodes (9): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), ClientTransportOptions, QuicConfig, TlsConfig (+1 more)

### Community 116 - "ClientError"
Cohesion: 0.05
Nodes (29): SavedBotSong, DownloadedMedia, ClientController, ClientController, ClientController, ClientController, ClientController, ClientError (+21 more)

### Community 117 - "controller/bot_panel.rs"
Cohesion: 0.16
Nodes (11): BotPanelsStatus, Loading, Ready, Unsupported, PANEL_SLOW_REQUEST_TIMEOUT, BotPanelsHandle, BotPanelsView, link_and_search_requests_wait_longer() (+3 more)

### Community 118 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (27): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+19 more)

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
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 124 - "SharedFileView"
Cohesion: 0.16
Nodes (26): ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension(), file(), filtering_sorting_and_counts() (+18 more)

### Community 125 - "jobs"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 126 - "StreamKind"
Cohesion: 0.14
Nodes (12): UnknownStreamKind, StreamKind, BotPanel, Control, DrawWordLists, Files, MediaDownload, MediaDownloadChunked (+4 more)

### Community 127 - "env"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 128 - "mumina_bot_bridge.rs"
Cohesion: 0.10
Nodes (12): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), Cli (+4 more)

### Community 130 - "PlayerShared"
Cohesion: 0.10
Nodes (21): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+13 more)

### Community 131 - "logging.rs"
Cohesion: 0.14
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 132 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 133 - "media_transfer.rs"
Cohesion: 0.07
Nodes (34): PANEL_REQUEST_TIMEOUT, BotPanels, SONG_DOWNLOAD_CANCELLED, SongFileInfo, download_to_path_chunked(), download_to_path_legacy(), hash_file_with_progress(), MAX_RESUME_ATTEMPTS (+26 more)

### Community 134 - "screen_sharing.rs"
Cohesion: 0.57
Nodes (6): SharedFilesView, connect(), find(), shared_files_library_end_to_end(), temp_dir(), wait_for()

### Community 135 - "Bundle"
Cohesion: 0.10
Nodes (13): Bundle, .ALL, Bot, Server, bundle_relative(), extract(), VERSION_FILE, Result (+5 more)

### Community 136 - "Bot"
Cohesion: 0.05
Nodes (13): Bot, PanelRequest, BotError, Audio, Client, Config, Crypto, FingerprintMismatch (+5 more)

### Community 137 - "draw/window.rs"
Cohesion: 0.18
Nodes (11): attach(), back(), detach(), invite(), leave(), mark_invited(), on_snapshot(), open_game() (+3 more)

### Community 138 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 139 - "tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 140 - "settings_ui.rs"
Cohesion: 0.11
Nodes (28): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+20 more)

### Community 141 - "mumina-protocol"
Cohesion: 0.45
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 142 - "fuzzy.rs"
Cohesion: 0.38
Nodes (8): is_word_boundary(), match_token(), matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), within_one_edit()

### Community 143 - "music/mod.rs"
Cohesion: 0.33
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 144 - "BotAudioMode"
Cohesion: 0.23
Nodes (7): BotAudioMode, MusicStereo, VoiceMono, run_listener(), SpeakerEncoder, Mono, Stereo

### Community 145 - "cbor_bytes.rs"
Cohesion: 0.12
Nodes (3): BytesVisitor, deserialize(), serialize()

### Community 146 - "music/rows.rs"
Cohesion: 0.08
Nodes (42): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+34 more)

### Community 147 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 148 - "include"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 149 - "DrawGameRequest"
Cohesion: 0.15
Nodes (13): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+5 more)

### Community 150 - "DrawUi"
Cohesion: 0.09
Nodes (13): DrawUi, DrawUi, HIGHLIGHT, HIGHLIGHT_ALPHA, highlight(), image(), lasso_commands(), lasso_loop_closes_and_highlight_follows_the_mask() (+5 more)

### Community 151 - "super"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 152 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 153 - "encode_cbor_frame"
Cohesion: 0.14
Nodes (19): round_trip(), thumbnails_are_cbor_byte_strings(), channel_crud_control_messages_round_trip(), chat_and_media_frames_cbor_round_trip(), MessageBroadcast, MessageUpdated, control_message_cbor_round_trip(), ChannelCreated (+11 more)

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
Nodes (15): done(), failed(), index(), MusicBotEngine, plural(), MusicBotEngine, read_song_chunk(), song_chunks_cover_the_file_exactly() (+7 more)

### Community 159 - "music_bot_e2e.rs"
Cohesion: 0.10
Nodes (23): decode_and_scale_to_jpeg(), find_downloaded_thumbnail(), MAX_PASSTHROUGH_BYTES, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY, BoxFuture, DownloadedMedia (+15 more)

### Community 160 - "duration"
Cohesion: 0.08
Nodes (18): main(), resource_dirs(), ConnectResult, Connected, TofuMismatch, TofuPrompt, DEFAULT_WATCH_PARTY_VOLUME_PCT, identity_export_import_persists_and_rejects_invalid() (+10 more)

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
Cohesion: 0.09
Nodes (25): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+17 more)

### Community 181 - "receive_drop"
Cohesion: 0.16
Nodes (9): Dropped, is_would_block(), poll_readable(), read_with_timeout(), Reader, receive_drop(), run(), setup() (+1 more)

### Community 186 - "draw.rs"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 188 - "tests/draw_game.rs"
Cohesion: 0.35
Nodes (7): next_event_matching(), connect(), controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 189 - "AttachmentMetaDto"
Cohesion: 0.11
Nodes (21): AttachmentMetaDto, chunked_media_frames_round_trip(), ChunkedDownloadRequest, ChunkedDownloadResponse, Err, Ok, ChunkedUploadInit, ChunkedUploadInitResponse (+13 more)

### Community 199 - "Selection"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 203 - "Thumbs"
Cohesion: 0.20
Nodes (6): MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), Thumbs

### Community 204 - "models.rs"
Cohesion: 0.22
Nodes (11): default_model_manifest(), find_model(), ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy(), ModelInstallStatus, ModelManager (+3 more)

### Community 205 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 206 - "duration"
Cohesion: 0.18
Nodes (18): run_party_sync(), MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerStatus, clip_finishes_when_the_party_clock_passes_the_end() (+10 more)

### Community 214 - "ListenerMsg"
Cohesion: 0.40
Nodes (4): ListenerMsg, Forget, Packet, VoiceListener

### Community 216 - "src/signature.rs"
Cohesion: 0.21
Nodes (12): decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, Verifier, accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name() (+4 more)

### Community 217 - "dpdfnet_controller.rs"
Cohesion: 0.47
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 220 - "music/controller.rs"
Cohesion: 0.23
Nodes (6): MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE, ResolvedLinkPlaylist

### Community 227 - "format_cert_fingerprint"
Cohesion: 0.22
Nodes (4): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites(), ServerTarget

## Knowledge Gaps
- **623 isolated node(s):** `Brush`, `Eraser`, `Fill`, `Picker`, `Line` (+618 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1721 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **65 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `desktop/src/chat.rs` to `draw.rs`, `logging.rs`, `draw/window.rs`, `src/view.rs`, `settings_ui.rs`, `draw/window.rs`, `DrawUi`, `tests/draw_game.rs`, `desktop/src/music/mod.rs`, `ClientController`, `MusicWin`, `desktop/src/media.rs`, `share.rs`, `draw/view.rs`, `attach.rs`, `with`, `FilesUi`, `rc`, `format_cert_fingerprint`, `ActivateHandler`?**
  _High betweenness centrality (0.068) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 3 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Brush`, `Eraser`, `Fill` to the rest of the system?**
  _623 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `draw.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.05587808417997097 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `draw_game/mod.rs` to `draw.rs`, `media_transfer.rs`, `mumina_ffmpeg.cpp`, `ServerState`, `voice.rs`, `bridge/mod.rs`, `music/rows.rs`, `SessionEvent`, `screen_share.rs`, `ControlMessage`, `normalizer.rs`, `BotEvent`, `DrawOp`, `hw/mod.rs`, `server.rs`, `mumina-bot/src/main.rs`, `desktop/src/music/mod.rs`, `VideoSink`, `ClientController`, `share_audio_rx.rs`, `mumina_ffmpeg.cpp`, `media.rs`, `media.rs`, `BotPanels`, `src/controller.rs`, `ProtocolError`, `ShareAudioCapture`, `ChannelId`, `duration`, `share_audio/mod.rs`, `VideoSinkHub`, `ListenerMsg`, `engine_tests.rs`, `mumina-protocol/src/lib.rs`, `VideoFrame`, `sink.rs`, `mumina-server/src/watch_party.rs`, `ShareAudioRx`, `mixer.rs`, `bot_panels.rs`, `ClientError`, `controller/bot_panel.rs`, `ActivateHandler`?**
  _High betweenness centrality (0.065) - this node is a cross-community bridge._
- **Should `BotError` be split into smaller, more focused modules?**
  _Cohesion score 0.08484848484848485 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `ClientError` to `PlayerShared`, `media_transfer.rs`, `mumina_ffmpeg.cpp`, `ClientSettings`, `bridge_e2e.rs`, `SessionEvent`, `mumina-client-core/src/lib.rs`, `ClientSettings`, `MediaPlayerInfo`, `ClientController`, `media_player/mod.rs`, `AttachmentMetaDto`, `BotPanels`, `src/controller.rs`, `ShareAudioCapture`, `read_cbor_frame`, `arc`, `models.rs`, `ChannelId`, `bot_e2e.rs`, `ClientEngine`, `framing.rs`, `vad_calibration.rs`, `controller/bot_panel.rs`?**
  _High betweenness centrality (0.048) - this node is a cross-community bridge._