# Graph Report - Mumina  (2026-12-10)

## Corpus Check
- 187 files · ~251,851 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 48 file(s) not represented in the graph (top: .slint 31, (none) 4, .service 4)

## Summary
- 5053 nodes · 13495 edges · 211 communities (167 shown, 44 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 527 edges (avg confidence: 0.82)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `7732a51a`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- DrawOp
- ClientError
- media_transfer.rs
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
- controller/files.rs
- src/controller.rs
- mumina-protocol/src/lib.rs
- Image
- SessionId
- BotError
- server.rs
- screen_share.rs
- NetError
- src/window.rs
- media_output.rs
- normalizer.rs
- SessionId
- draw/window.rs
- audio_file.rs
- Playlist
- capture/windows.rs
- hw/mod.rs
- mumina_music_bot.rs
- ChannelId
- share_audio_rx.rs
- VideoError
- Input
- jpeg.rs
- mumina-client-core/src/lib.rs
- draw/window.rs
- mixer.rs
- clipboard.rs
- attach.rs
- jpeg.rs
- ServerError
- windows_dxgi.rs
- server.rs
- server.rs
- MusicCommand
- mumina_ffmpeg.cpp
- src/controller.rs
- media.rs
- BotError
- media.rs
- Playlist
- mumina_loopback.cpp
- draw_game/engine.rs
- media_player/mod.rs
- ClientSession
- media_player/mod.rs
- media.rs
- mumina-protocol/src/lib.rs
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
- TransferObserver
- store.rs
- h264.rs
- bridge_e2e.rs
- music_bot_e2e.rs
- mumina-client-core/src/watch_party.rs
- with
- ScreenCapturer
- MediaPlayerInfo
- SessionEvent
- draw_game/mod.rs
- release.rs
- mumina-client-core/src/watch_party.rs
- bot_e2e.rs
- DrawGamePhase
- mumina-bot/src/main.rs
- mumina_music_bot.rs
- mumina-bot/src/main.rs
- encode_cbor_frame
- TransferObserver
- controller/watch_party.rs
- duration
- MffEncoderConfig
- MffEncoderConfig
- VideoSinkHub
- FilesFrame
- T
- vad_calibration.rs
- windows_dxgi.rs
- x11.rs
- MffEncoder
- MffEncoderConfig
- src/window.rs
- src/signature.rs
- format_cert_fingerprint
- path
- draw_input.rs
- mumina-client-core/src/draw_game.rs
- connect.rs
- env
- ActivateHandler
- build_tofu_client_config_with_options
- jobs
- Input
- chat_and_media.rs
- connect_cancel.rs
- thumb.rs
- VideoFrame
- settings_map.rs
- mumina-protocol/src/draw_game.rs
- media_transfer.rs
- VideoSink
- framing.rs
- App
- screen_sharing.rs
- .down
- share_audio.rs
- env
- systemd.rs
- write_cbor_frame
- instant
- mumina-video/build.rs
- sink.rs
- duration
- X11ScreenCapturer
- mumina-client-core
- fuzzy.rs
- DrawChatKind
- thumbs.rs
- notify.rs
- Mumina Self-Hosting & Packaging Guide
- tests/signature.rs
- manifest.json
- DecodedPixelFormat
- mumina-video/build.rs
- shared_files.rs
- TransferControl
- F
- Handle
- super
- on
- on
- v0.1.0-alpha.2.md
- UpdateError
- Tool
- matrix
- format_cert_fingerprint
- .join_watch_party
- Reader
- desktop/build.rs
- manifest.json
- .drop_party_player_outside
- ClipboardAttachment
- AppRun
- Image
- Action

## God Nodes (most connected - your core abstractions)
1. `App` - 205 edges
2. `ClientError` - 181 edges
3. `ChannelId` - 173 edges
4. `SessionId` - 167 edges
5. `ClientSession` - 113 edges
6. `BotError` - 107 edges
7. `ClientController` - 101 edges
8. `Bot` - 82 edges
9. `ClientSnapshot` - 81 edges
10. `ControlMessage` - 81 edges

## Surprising Connections (you probably didn't know these)
- `resolve_address()` --calls--> `parse_invite_uri()`  [INFERRED]
  apps/desktop/src/connect.rs → crates/mumina-client-core/src/controller.rs
- `key_name()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `set_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs
- `message_row()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/chat/rows.rs → crates/mumina-client-core/src/chat.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `apps/desktop/src/chat.rs -> apps/desktop/src/chat/rows.rs -> apps/desktop/src/chat.rs`
- 2-file cycle: `apps/desktop/src/draw.rs -> apps/desktop/src/draw/window.rs -> apps/desktop/src/draw.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/media_player/session.rs -> crates/mumina-client-core/src/media_player/mod.rs`
- 2-file cycle: `crates/mumina-audio/src/cues.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/cues.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/media_output.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`

## Communities (211 total, 44 thin omitted)

### Community 0 - "DrawOp"
Cohesion: 0.08
Nodes (29): OpQueue, queue_merges_extends(), canvas_refuses_points_past_the_cap(), CanvasReject, Full, NoEffect, DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH (+21 more)

### Community 1 - "ClientError"
Cohesion: 0.06
Nodes (25): BridgeAttachment, DownloadedMedia, ClientController, ClientError, Audio, AuthRejected, Cancelled, ChannelClosed (+17 more)

### Community 2 - "media_transfer.rs"
Cohesion: 0.10
Nodes (16): MAX_RESUME_ATTEMPTS, open_chunked_download_stream(), read_exact_from_recv(), read_range_chunks(), RemoteMediaReader, RemoteReaderInit, Ready, Unsupported (+8 more)

### Community 3 - "blobs.rs"
Cohesion: 0.06
Nodes (46): BridgePeer, DrawGameSummary, ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth (+38 more)

### Community 4 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (32): PendingHistoryMap, ChatFrame, DeleteMessage, EditMessage, Error, FetchHistory, HistoryPage, MessageDeleted (+24 more)

### Community 5 - "capture/linux.rs"
Cohesion: 0.07
Nodes (30): ChunkedUploadInit, DownloadChunkHeader, normalize_chunk_size_clamps_and_aligns(), normalize_transfer_chunk_bytes(), AEAD_BLOCK_CIPHERTEXT_LEN, BlobRecord, cleanup_blob_if_unreferenced(), commit_new_blob_and_attachment() (+22 more)

### Community 6 - "dpdfnet.rs"
Cohesion: 0.06
Nodes (33): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+25 more)

### Community 7 - "mumina_ffmpeg.cpp"
Cohesion: 0.06
Nodes (66): format_bytes(), apply_speed_limits(), cancel_transfer(), clear_transfer_if(), error(), format_speed(), fraction(), go_to_message() (+58 more)

### Community 8 - "voice.rs"
Cohesion: 0.05
Nodes (28): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+20 more)

### Community 9 - "ClientController"
Cohesion: 0.09
Nodes (43): on_event(), cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, install(), jump_to_hit() (+35 more)

### Community 10 - "encoder.rs"
Cohesion: 0.05
Nodes (38): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+30 more)

### Community 11 - "share_audio/linux.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 12 - "screen_share.rs"
Cohesion: 0.10
Nodes (24): CacheStats, decode_and_scale_to_jpeg(), find_downloaded_thumbnail(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY (+16 more)

### Community 13 - "src/view.rs"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 14 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (42): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+34 more)

### Community 15 - "ClientSettings"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+13 more)

### Community 16 - "App"
Cohesion: 0.06
Nodes (27): ShareAudioCapture, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close() (+19 more)

### Community 18 - "controller/files.rs"
Cohesion: 0.32
Nodes (3): SharedFilesHandle, to_view(), can_manage_shared_file()

### Community 19 - "src/controller.rs"
Cohesion: 0.11
Nodes (16): LiveAudioParams, interleave_addrs(), interleave_addrs_alternates_families(), LAST_ADDR_CONNECT_TIMEOUT, live_params_from_settings(), NEXT_ADDR_CONNECT_TIMEOUT, PeerView, to_peer_view() (+8 more)

### Community 20 - "mumina-protocol/src/lib.rs"
Cohesion: 0.09
Nodes (28): codec_text(), EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference (+20 more)

### Community 21 - "Image"
Cohesion: 0.07
Nodes (38): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+30 more)

### Community 22 - "SessionId"
Cohesion: 0.05
Nodes (28): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+20 more)

### Community 23 - "BotError"
Cohesion: 0.09
Nodes (20): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_denoiser(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size() (+12 more)

### Community 24 - "server.rs"
Cohesion: 0.06
Nodes (37): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+29 more)

### Community 25 - "screen_share.rs"
Cohesion: 0.07
Nodes (25): an_older_server_is_reported_as_unsupported(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+17 more)

### Community 26 - "NetError"
Cohesion: 0.05
Nodes (34): bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DenoiserStatus, Bypassed, DpdfNetActive, LoadError (+26 more)

### Community 27 - "src/window.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 28 - "media_output.rs"
Cohesion: 0.08
Nodes (12): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+4 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.11
Nodes (9): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings() (+1 more)

### Community 30 - "SessionId"
Cohesion: 0.07
Nodes (41): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+33 more)

### Community 31 - "draw/window.rs"
Cohesion: 0.11
Nodes (9): DrawUi, PALETTE, invite(), leave(), mark_invited(), on_snapshot(), open_game(), show_window() (+1 more)

### Community 32 - "audio_file.rs"
Cohesion: 0.10
Nodes (28): MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now, Pause (+20 more)

### Community 33 - "Playlist"
Cohesion: 0.09
Nodes (25): DrawPlayerInfo, MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_WORD_CHARS, CHOOSE_TIME, CustomWord, MAX_CUSTOM_WORDS_TOTAL, MAX_PLAYERS, remaining_ms() (+17 more)

### Community 34 - "capture/windows.rs"
Cohesion: 0.08
Nodes (18): frame_loop(), frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_video_thumb(), frame(), jpeg() (+10 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.08
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+27 more)

### Community 36 - "mumina_music_bot.rs"
Cohesion: 0.27
Nodes (6): Cli, main(), pick_channel(), run_session(), MusicBotCore, MusicEngineConfig

### Community 37 - "ChannelId"
Cohesion: 0.09
Nodes (26): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, legacy_file_with_custom_bitrate_is_preserved(), legacy_file_with_old_default_bitrate_is_migrated() (+18 more)

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.07
Nodes (20): ChatHistoryPageView, check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility (+12 more)

### Community 39 - "VideoError"
Cohesion: 0.15
Nodes (5): DrawGame, Effects, Player, WordPick, compact()

### Community 40 - "Input"
Cohesion: 0.23
Nodes (11): Action, Emit, None, Pick, Preview, clamp_point(), eraser_fill_and_picker(), Input (+3 more)

### Community 41 - "jpeg.rs"
Cohesion: 0.06
Nodes (33): encoder_config_from_settings(), SharePipelineParams, blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame (+25 more)

### Community 42 - "mumina-client-core/src/lib.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 43 - "draw/window.rs"
Cohesion: 0.05
Nodes (32): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+24 more)

### Community 44 - "mixer.rs"
Cohesion: 0.11
Nodes (27): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardGuard, CloseClipboard(), copy_global_bytes(), DragQueryFileW(), FILE_LIST_MIMES (+19 more)

### Community 45 - "clipboard.rs"
Cohesion: 0.12
Nodes (12): ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+4 more)

### Community 46 - "attach.rs"
Cohesion: 0.18
Nodes (6): entry_from_cached(), entry_from_resolved(), MusicBotEngine, ControllerState, ChatHistoryPageRaw, ChannelId

### Community 47 - "jpeg.rs"
Cohesion: 0.11
Nodes (8): is_would_block(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, run(), setup(), Shared, State

### Community 48 - "ServerError"
Cohesion: 0.08
Nodes (45): chat_event(), map_event(), SharedFileDto, ChatMessageDto, PublicKeyBytes, ServerError, Crypto, Io (+37 more)

### Community 49 - "windows_dxgi.rs"
Cohesion: 0.12
Nodes (15): encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry (+7 more)

### Community 50 - "server.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 51 - "server.rs"
Cohesion: 0.11
Nodes (12): audio_config_from_settings(), ClientController, ClientSnapshot, ChatMessageDeleted, ChatMessageUpdated, StateChanged, VoiceTelemetry, ControllerState (+4 more)

### Community 52 - "MusicCommand"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.08
Nodes (12): AudioEngine, handle_playback_cmd(), PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender, SetNormalizer (+4 more)

### Community 54 - "src/controller.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 55 - "media.rs"
Cohesion: 0.11
Nodes (6): DEFAULT_KEEPALIVE_SECS, DEFAULT_PORT, GeneratedServerCert, SERVER_KEEPALIVE_SECS, SERVER_MAX_IDLE_TIMEOUT_SECS, TofuCertVerifier

### Community 56 - "BotError"
Cohesion: 0.07
Nodes (29): probe_file_duration_ms(), BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io (+21 more)

### Community 57 - "media.rs"
Cohesion: 0.09
Nodes (19): MUSIC_HELP_TEXT, RepeatMode, All, Off, One, MAX_CONSECUTIVE_ERRORS, PlaybackState, QUEUE_PAGE_SIZE (+11 more)

### Community 58 - "Playlist"
Cohesion: 0.11
Nodes (20): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, decode_loop(), decode_one(), Decoding, flush_pending_audio(), HARD_MAX_BYTES (+12 more)

### Community 59 - "mumina_loopback.cpp"
Cohesion: 0.10
Nodes (33): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+25 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.11
Nodes (14): create_hotkey_backend(), HotkeyBackend, HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind(), ManualHotkeyBackend (+6 more)

### Community 61 - "media_player/mod.rs"
Cohesion: 0.23
Nodes (4): MAX_MEDIA_PLAYERS, MediaPlayerHub, PlayerEntry, unknown()

### Community 63 - "media_player/mod.rs"
Cohesion: 0.11
Nodes (27): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+19 more)

### Community 64 - "media.rs"
Cohesion: 0.16
Nodes (26): ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension(), file(), filtering_sorting_and_counts() (+18 more)

### Community 65 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (66): a_full_listing_page_fits_in_one_frame(), files_frames_cbor_round_trip(), FILES_LIST_PAGE, only_the_uploader_or_an_admin_manages_a_file(), sample(), ALPN_PROTOCOL, bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip() (+58 more)

### Community 66 - "updater.rs"
Cohesion: 0.11
Nodes (19): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec (+11 more)

### Community 67 - "ServerStore"
Cohesion: 0.12
Nodes (23): clock(), close_all(), close_player(), control(), DEFAULT_PARTY_VOLUME, format_clock(), install(), join_party() (+15 more)

### Community 68 - "mumina-update/src/main.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 69 - "MfmPlayer"
Cohesion: 0.18
Nodes (3): clamp_u8(), DrawingSurface, Rect

### Community 70 - "draw.rs"
Cohesion: 0.11
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_cells(), hint_cells_split_words_and_count_letters(), HINTS, index_of(), LOW_TIME_MS (+9 more)

### Community 71 - "draw/view.rs"
Cohesion: 0.16
Nodes (24): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+16 more)

### Community 72 - "draw_game/engine.rs"
Cohesion: 0.22
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 73 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.16
Nodes (6): bind_client_endpoint_for(), bind_server_endpoint(), read_stream_kind(), read_video_frame(), write_video_frame(), quic_video_track_uni_stream_round_trip()

### Community 74 - "BotCommand"
Cohesion: 0.17
Nodes (5): LiveWatchParty, party(), registry_ignores_stale_revisions_and_backdates_by_half_rtt(), WatchPartyRegistry, WatchPartyView

### Community 75 - "x11.rs"
Cohesion: 0.11
Nodes (13): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+5 more)

### Community 76 - "mumina-update/src/main.rs"
Cohesion: 0.09
Nodes (13): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command (+5 more)

### Community 77 - "SessionEvent"
Cohesion: 0.17
Nodes (22): parses_plain_hosts_and_invites(), parse_invite_uri(), parse_invite_uri_variants(), auto_reconnect_recovers_session_and_rejoins_channel(), identity_export_import_persists_and_rejects_invalid(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), temp_dir(), server_generates_jpeg_for_an_uploaded_video() (+14 more)

### Community 78 - "sink.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 79 - "next_event_matching"
Cohesion: 0.14
Nodes (7): write_stereo_frame(), MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 80 - "TransferObserver"
Cohesion: 0.32
Nodes (10): download_to_path_chunked(), download_to_path_legacy(), hash_file_with_progress(), RateLimiter, read_exact_throttled(), SpeedMeter, TransferObserver, upload_file_chunked() (+2 more)

### Community 81 - "store.rs"
Cohesion: 0.25
Nodes (7): deliver(), event(), handle_draw_game_request(), Outbound, ServerState, spawn_draw_game_ticker(), TICK_INTERVAL

### Community 82 - "h264.rs"
Cohesion: 0.10
Nodes (11): Bundle, .ALL, Bot, Server, bundle_relative(), extract(), save_state(), bad_versions_round_trip_and_cap() (+3 more)

### Community 83 - "bridge_e2e.rs"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 84 - "music_bot_e2e.rs"
Cohesion: 0.18
Nodes (12): opus_packet_channels(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), music_bot_commands_caching_and_stereo_playback_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end(), stereo_tone_wav(), synthetic_cover_jpeg() (+4 more)

### Community 85 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.16
Nodes (12): WatchPartyAction, Pause, Play, Seek, WatchPartyState, ActiveWatchParty, handle_watch_party_message(), party() (+4 more)

### Community 86 - "with"
Cohesion: 0.12
Nodes (18): all_cues_synthesize_clean_click_free_pcm(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, notes_for(), SoundCue, .ALL, .COUNT, Deafen (+10 more)

### Community 87 - "ScreenCapturer"
Cohesion: 0.08
Nodes (12): ActiveLocalShare, ClientController, list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, list_windows_sources(), ScreenSource (+4 more)

### Community 88 - "MediaPlayerInfo"
Cohesion: 0.19
Nodes (6): MediaPlayerInfo, MediaPlayerOptions, poisoned(), spawn_bytes(), spawn_reader(), spawn_with()

### Community 89 - "SessionEvent"
Cohesion: 0.10
Nodes (22): SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+14 more)

### Community 90 - "draw_game/mod.rs"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 91 - "release.rs"
Cohesion: 0.12
Nodes (30): DrawChatKind, Chat, Close, Correct, Error, Guess, Insider, System (+22 more)

### Community 92 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.16
Nodes (14): ClientController, MediaPlayerCommand, Pause, Play, Seek, SetVolume, MediaPlayerStatus, drifted_or_stopped_player_is_seeked_and_started() (+6 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.10
Nodes (16): open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_CHANNELS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioDecoder (+8 more)

### Community 94 - "DrawGamePhase"
Cohesion: 0.12
Nodes (18): DrawGamePhase, Choosing, Drawing, GameOver, Lobby, Reveal, DrawTurnEndReason, AllGuessed (+10 more)

### Community 95 - "mumina-bot/src/main.rs"
Cohesion: 0.07
Nodes (34): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+26 more)

### Community 96 - "mumina_music_bot.rs"
Cohesion: 0.12
Nodes (19): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+11 more)

### Community 97 - "mumina-bot/src/main.rs"
Cohesion: 0.11
Nodes (27): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+19 more)

### Community 98 - "encode_cbor_frame"
Cohesion: 0.13
Nodes (11): host_arch(), VERSION_FILE, Result, DEFAULT_REPO, Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES (+3 more)

### Community 99 - "TransferObserver"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 100 - "controller/watch_party.rs"
Cohesion: 0.28
Nodes (5): DEFAULT_WATCH_PARTY_VOLUME, PartyPlayer, SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN

### Community 101 - "duration"
Cohesion: 0.13
Nodes (16): DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES (+8 more)

### Community 103 - "MffEncoderConfig"
Cohesion: 0.16
Nodes (9): CHECKPOINT_EVERY, FILL_TOLERANCE, js_round(), js_rounding_matches_math_round(), MAX_CHECKPOINTS, q(), replay_reproduces_identical_pixels(), stroke() (+1 more)

### Community 104 - "VideoSinkHub"
Cohesion: 0.14
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 105 - "FilesFrame"
Cohesion: 0.21
Nodes (15): device_labels(), add_bookmark(), busy(), edit_bookmarks(), install(), key_name(), on_snapshot(), open() (+7 more)

### Community 106 - "T"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 107 - "vad_calibration.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 108 - "windows_dxgi.rs"
Cohesion: 0.24
Nodes (7): ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 109 - "x11.rs"
Cohesion: 0.10
Nodes (21): ControllerEvent, ChatError, ChatMessage, DrawGame, SharedFilesChanged, on_draw_game_event(), after_model_installed(), ClientController (+13 more)

### Community 110 - "MffEncoder"
Cohesion: 0.14
Nodes (13): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+5 more)

### Community 111 - "MffEncoderConfig"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 112 - "src/window.rs"
Cohesion: 0.24
Nodes (11): on_window_event(), install(), is_printable(), key_event(), matches_hotkey(), ptt(), ptt_allowed(), release_grab() (+3 more)

### Community 113 - "src/signature.rs"
Cohesion: 0.18
Nodes (17): open_with_address(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 114 - "format_cert_fingerprint"
Cohesion: 0.20
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 115 - "path"
Cohesion: 0.38
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 116 - "draw_input.rs"
Cohesion: 0.21
Nodes (13): constrain(), LiveStroke, MIN_POINT_SPACING, preview_path(), shape_points(), ShapeDrag, shapes_constrain_and_double_corners(), SMOOTHING_FOLLOW (+5 more)

### Community 117 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.10
Nodes (20): Local, age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DrawGameChange, DrawGameView, LocalDrawGame, state() (+12 more)

### Community 118 - "connect.rs"
Cohesion: 0.26
Nodes (14): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+6 more)

### Community 119 - "env"
Cohesion: 0.12
Nodes (14): ClientController, DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join (+6 more)

### Community 120 - "ActivateHandler"
Cohesion: 0.16
Nodes (18): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), DPDFNET_MODELS, edits_apply(), f() (+10 more)

### Community 121 - "build_tofu_client_config_with_options"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 122 - "jobs"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 123 - "Input"
Cohesion: 0.30
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 124 - "chat_and_media.rs"
Cohesion: 0.16
Nodes (8): connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), temp_dir()

### Community 125 - "connect_cancel.rs"
Cohesion: 0.40
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 126 - "thumb.rs"
Cohesion: 0.12
Nodes (16): peer_cert_fingerprint(), read_cbor_frame(), recv_voice_datagram(), send_voice_datagram(), NetError, CertGen, Connect, Connection (+8 more)

### Community 127 - "VideoFrame"
Cohesion: 0.18
Nodes (12): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoPull, Decoded (+4 more)

### Community 128 - "settings_map.rs"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 129 - "mumina-protocol/src/draw_game.rs"
Cohesion: 0.28
Nodes (5): SinkState, VideoPullMode, Decoded, Encoded, VideoSink

### Community 130 - "media_transfer.rs"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 133 - "App"
Cohesion: 0.09
Nodes (17): App, install(), start_event_pump(), install(), open_channel_dialog(), open_channel_menu(), open_peer_menu(), submit_channel_dialog() (+9 more)

### Community 134 - "screen_sharing.rs"
Cohesion: 0.20
Nodes (6): MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), Thumbs

### Community 135 - ".down"
Cohesion: 0.25
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 136 - "share_audio.rs"
Cohesion: 0.15
Nodes (13): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, QuicConfig (+5 more)

### Community 137 - "env"
Cohesion: 0.22
Nodes (4): decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, Verifier

### Community 138 - "systemd.rs"
Cohesion: 0.60
Nodes (3): is_active(), restart_count(), unhealthy()

### Community 139 - "write_cbor_frame"
Cohesion: 0.22
Nodes (5): upload_bytes_chunked(), upload_bytes_legacy(), VideoTrackSender, write_cbor_frame(), write_stream_kind()

### Community 140 - "instant"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 141 - "mumina-video/build.rs"
Cohesion: 0.15
Nodes (6): FLUSH_MS, MAX_CHAT, PAINT_MS, MAX_DIAMETER_PX, sanitize_op(), W

### Community 142 - "sink.rs"
Cohesion: 0.24
Nodes (4): poll_readable(), read_with_timeout(), Reader, WaylandClipboard

### Community 143 - "duration"
Cohesion: 0.11
Nodes (13): main(), resource_dirs(), compute_rms_db(), Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY (+5 more)

### Community 144 - "X11ScreenCapturer"
Cohesion: 0.23
Nodes (8): find_model(), install_from_file_rejects_wrong_bundled_weights(), install_verified_copy(), ModelInstallStatus, ModelManager, temp_dir(), verified_copy_installs_matching_file(), verified_copy_rejects_checksum_mismatch_without_leaving_files()

### Community 145 - "mumina-client-core"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 146 - "fuzzy.rs"
Cohesion: 0.29
Nodes (5): VideoCodec, H264, Jpeg, JpegTiles, Opus

### Community 147 - "DrawChatKind"
Cohesion: 0.45
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 148 - "thumbs.rs"
Cohesion: 0.38
Nodes (8): is_word_boundary(), match_token(), matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), within_one_edit()

### Community 149 - "notify.rs"
Cohesion: 0.27
Nodes (8): CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS, on_chat_message(), preview_formats_text_attachments_and_truncates(), send_dbus_notification(), send_os_notification(), truncate_chars()

### Community 150 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.20
Nodes (12): ConnectResult, Connected, TofuMismatch, TofuPrompt, connect(), controller(), temp_dir(), two_players_draw_and_guess_over_loopback() (+4 more)

### Community 151 - "tests/signature.rs"
Cohesion: 0.20
Nodes (9): StreamKind, Control, Files, MediaDownload, MediaDownloadChunked, MediaThumbnail, MediaUpload, MediaUploadChunked (+1 more)

### Community 153 - "DecodedPixelFormat"
Cohesion: 0.20
Nodes (8): MediaFrame, MediaFramePull, Empty, Frame, Gone, DecodedPixelFormat, I420, Rgba

### Community 154 - "mumina-video/build.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 155 - "shared_files.rs"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 156 - "TransferControl"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 157 - "F"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 158 - "Handle"
Cohesion: 0.57
Nodes (6): SharedFilesView, connect(), find(), shared_files_library_end_to_end(), temp_dir(), wait_for()

### Community 159 - "super"
Cohesion: 0.20
Nodes (7): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset(), is_watch_party_mime(), mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state()

### Community 160 - "on"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 162 - "v0.1.0-alpha.2.md"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 163 - "UpdateError"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 164 - "Tool"
Cohesion: 0.20
Nodes (8): Tool, Brush, Ellipse, Eraser, Fill, Line, Picker, Rect

### Community 165 - "matrix"
Cohesion: 0.47
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 166 - "format_cert_fingerprint"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 168 - "Reader"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 169 - "desktop/build.rs"
Cohesion: 0.60
Nodes (5): strategy, strategy, strategy, fail-fast, matrix

### Community 170 - "manifest.json"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 171 - ".drop_party_player_outside"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 172 - "ClipboardAttachment"
Cohesion: 0.40
Nodes (5): reader(), shutdown(), ClipboardAttachment, FilePath, Image

### Community 173 - "AppRun"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

### Community 182 - "Action"
Cohesion: 0.40
Nodes (4): Action, Clear, Fill, Stroke

## Knowledge Gaps
- **520 isolated node(s):** `Loading`, `Ready`, `Failed`, `JoinChannel`, `LeaveChannel` (+515 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1502 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **44 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `blobs.rs` to `DrawOp`, `mumina-protocol/src/draw_game.rs`, `mumina-protocol/src/lib.rs`, `voice.rs`, `mumina-net/src/lib.rs`, `App`, `src/controller.rs`, `mumina-protocol/src/lib.rs`, `SessionId`, `BotError`, `super`, `Playlist`, `VideoError`, `jpeg.rs`, `clipboard.rs`, `ServerError`, `windows_dxgi.rs`, `server.rs`, `mumina_ffmpeg.cpp`, `src/controller.rs`, `mumina_loopback.cpp`, `ClientSession`, `mumina-protocol/src/lib.rs`, `updater.rs`, `BotCommand`, `x11.rs`, `store.rs`, `mumina-client-core/src/watch_party.rs`, `ScreenCapturer`, `SessionEvent`, `release.rs`, `mumina-client-core/src/watch_party.rs`, `DrawGamePhase`, `mumina-bot/src/main.rs`, `duration`, `MffEncoderConfig`, `mumina-client-core/src/draw_game.rs`, `build_tofu_client_config_with_options`, `thumb.rs`, `VideoFrame`?**
  _High betweenness centrality (0.069) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Loading`, `Ready`, `Failed` to the rest of the system?**
  _520 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `DrawOp` be split into smaller, more focused modules?**
  _Cohesion score 0.07751937984496124 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `attach.rs` to `DrawOp`, `ClientError`, `media_transfer.rs`, `blobs.rs`, `mumina-protocol/src/lib.rs`, `capture/linux.rs`, `ClientController`, `write_cbor_frame`, `mumina-net/src/lib.rs`, `App`, `mumina-audio/src/lib.rs`, `controller/files.rs`, `src/controller.rs`, `SessionId`, `NetError`, `super`, `mumina_music_bot.rs`, `share_audio_rx.rs`, `.join_watch_party`, `jpeg.rs`, `ServerError`, `server.rs`, `media.rs`, `ClientSession`, `media.rs`, `mumina-protocol/src/lib.rs`, `updater.rs`, `BotCommand`, `TransferObserver`, `store.rs`, `mumina-client-core/src/watch_party.rs`, `SessionEvent`, `mumina-client-core/src/watch_party.rs`, `mumina-bot/src/main.rs`, `controller/watch_party.rs`, `mumina-client-core/src/draw_game.rs`, `env`, `thumb.rs`, `VideoFrame`?**
  _High betweenness centrality (0.066) - this node is a cross-community bridge._
- **Should `ClientError` be split into smaller, more focused modules?**
  _Cohesion score 0.06253652834599649 - nodes in this community are weakly interconnected._
- **Why does `App` connect `App` to `mumina_ffmpeg.cpp`, `ClientController`, `mumina-video/build.rs`, `notify.rs`, `draw/window.rs`, `capture/windows.rs`, `ClipboardAttachment`, `server.rs`, `media_player/mod.rs`, `ServerStore`, `draw/view.rs`, `mumina-bot/src/main.rs`, `VideoSinkHub`, `FilesFrame`, `src/window.rs`, `src/signature.rs`, `connect.rs`, `env`, `build_tofu_client_config_with_options`?**
  _High betweenness centrality (0.042) - this node is a cross-community bridge._