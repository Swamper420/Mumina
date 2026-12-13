# Graph Report - Mumina  (2026-12-13)

## Corpus Check
- 240 files · ~311,499 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 93 file(s) not represented in the graph (top: .slint 46, .opus 30, (none) 4)

## Summary
- 6201 nodes · 16636 edges · 268 communities (190 shown, 78 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 703 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `256c2aba`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- files/mod.rs
- FilesUi
- mumina-crypto/src/lib.rs
- super
- capture/linux.rs
- music_bot_e2e.rs
- share_audio/mod.rs
- panel.rs
- mumina-protocol/src/lib.rs
- blobs.rs
- mumina-client-core/src/lib.rs
- pixels.rs
- VideoError
- dpdfnet.rs
- ClientController
- ClientSettings
- mumina-audio/src/lib.rs
- bot.rs
- voice.rs
- deserialize
- BotError
- mumina_ffmpeg.cpp
- bridge/mod.rs
- mumina_media.cpp
- sender.rs
- screen_share.rs
- draw_game/engine.rs
- mumina-net/src/lib.rs
- screen_share.rs
- normalizer.rs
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
- arc
- SessionId
- voice_loopback.rs
- music/window.rs
- ControlMessage
- ffmpeg.rs
- mumina-client-core/src/clipboard.rs
- Mumina Architecture
- thumb.rs
- connect.rs
- .state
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
- share.rs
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
- media_transfer.rs
- AudioEngine
- transfers.rs
- attach.rs
- store.rs
- draw.rs
- bot_e2e.rs
- engine_tests.rs
- src/controller.rs
- SessionEvent
- MusicRequest
- clipboard_wayland.rs
- bot_e2e.rs
- store/library.rs
- draw_surface.rs
- draw/view.rs
- mumina_loopback.cpp
- release.rs
- BotPanelResponse
- TransferObserver
- engine_tests.rs
- screenshot.rs
- draw_game/mod.rs
- h264.rs
- receive_drop
- src/session.rs
- arc
- x11.rs
- logging.rs
- instant
- sink.rs
- mumina-client-core/src/chat.rs
- ChannelId
- mumina-update/src/state.rs
- with
- src/install.rs
- music/library.rs
- VideoSinkHub
- ClientEngine
- share_audio/linux.rs
- music/controller.rs
- settings_ui.rs
- MffEncoder
- mumina_bot_bridge.rs
- mumina-update/src/main.rs
- screen_sharing.rs
- tests/install.rs
- model_install.rs
- vad_calibration.rs
- links.rs
- screen_sharing.rs
- DrawOp
- cbor_bytes.rs
- resampler.rs
- MediaPlayerInfo
- stats.rs
- env
- tests.rs
- share_audio/windows.rs
- mumina-protocol
- WatchPartyView
- ChatFrame
- env
- Selection
- hashmap
- bridge_e2e.rs
- ActivateHandler
- CueRouter
- W
- VideoSink
- UpdateError
- DecodedPixelFormat
- ClientController
- env
- download.rs
- media_player/tests.rs
- src/signature.rs
- tests/media_playback.rs
- mumina-protocol
- StreamKind
- models.rs
- tests/signature.rs
- Mumina Self-Hosting & Packaging Guide
- include
- connect_cancel.rs
- super
- pathbuf
- word_lists.rs
- DelayEstimator
- model_auto_install.rs
- publish-release
- on
- v0.1.0-alpha.2.md
- v0.1.0-alpha.1.md
- matrix
- MffSrcFormat
- manifest.json
- BotEvent
- MffOutFormat
- build-appimage.sh
- src/view.rs
- settings_map.rs
- fuzzy.rs
- files/window.rs
- DrawGameRequest
- TransferControl
- Tool
- screen_share_audio.rs
- Bundle
- collaboration/draw_game.rs
- DrawingSurface
- notify.rs
- diagnostics.rs
- draw_surface/tests.rs
- entry_from_cached

## God Nodes (most connected - your core abstractions)
1. `App` - 328 edges
2. `ClientError` - 212 edges
3. `SessionId` - 200 edges
4. `ChannelId` - 153 edges
5. `BotError` - 149 edges
6. `ClientSession` - 123 edges
7. `ClientController` - 110 edges
8. `Bot` - 91 edges
9. `ServerError` - 91 edges
10. `ClientSnapshot` - 88 edges

## Surprising Connections (you probably didn't know these)
- `channel_name()` --references--> `ClientSnapshot`  [EXTRACTED]
  apps/desktop/src/ui_util.rs → crates/mumina-client-core/src/controller.rs
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs
- `receive_drop()` --calls--> `parse_file_uri_list()`  [INFERRED]
  apps/desktop/src/clipboard_wayland.rs → crates/mumina-client-core/src/clipboard.rs
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/lib.rs
- `set_pending()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/attach.rs → crates/mumina-client-core/src/chat.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `apps/desktop/src/files/actions.rs -> apps/desktop/src/files/transfers.rs -> apps/desktop/src/files/actions.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/voice.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-bot/src/bot.rs -> crates/mumina-bot/src/lib.rs -> crates/mumina-bot/src/bot.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/screen_share.rs`
- 2-file cycle: `crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/diagnostics.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`

## Communities (268 total, 78 thin omitted)

### Community 0 - "files/mod.rs"
Cohesion: 0.04
Nodes (43): App, install(), start_event_pump(), ClipboardUi, on_window_event(), reader(), shutdown(), attach() (+35 more)

### Community 1 - "FilesUi"
Cohesion: 0.11
Nodes (45): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+37 more)

### Community 2 - "mumina-crypto/src/lib.rs"
Cohesion: 0.06
Nodes (35): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+27 more)

### Community 3 - "super"
Cohesion: 0.08
Nodes (43): on_event(), cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, latest(), newer() (+35 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.05
Nodes (38): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+30 more)

### Community 5 - "music_bot_e2e.rs"
Cohesion: 0.20
Nodes (11): find_downloaded_thumbnail(), json_entry_to_track(), parse_playlist_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json(), str_field(), summarize_stderr(), validate_media_url() (+3 more)

### Community 6 - "share_audio/mod.rs"
Cohesion: 0.08
Nodes (18): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, INTERNAL_SAMPLE_RATE_HZ, SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES (+10 more)

### Community 7 - "panel.rs"
Cohesion: 0.06
Nodes (54): status_code(), artist(), build_panel(), cached_track_view(), DRIFT_MS, entry_from_saved(), is_playlist_link(), LIBRARY_COUNT_EVERY (+46 more)

### Community 8 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (65): CHECKPOINT_EVERY, FILL_TOLERANCE, MAX_CHECKPOINTS, MAX_DIAMETER_PX, Rect, sanitize_op(), SUB, WHITE (+57 more)

### Community 9 - "blobs.rs"
Cohesion: 0.08
Nodes (34): ChunkUploadAck, Accepted, Err, DownloadChunkHeader, ServerError, Crypto, Io, Net (+26 more)

### Community 10 - "mumina-client-core/src/lib.rs"
Cohesion: 0.08
Nodes (27): to_peer_view(), ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DenoiserBackend, Bypass, DpdfNet, MAX_OPUS_BITRATE_KBPS (+19 more)

### Community 11 - "pixels.rs"
Cohesion: 0.05
Nodes (32): budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), frame_loop(), spawn_rgba_watch(), composites_full_jpeg_then_tiles() (+24 more)

### Community 12 - "VideoError"
Cohesion: 0.07
Nodes (19): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+11 more)

### Community 13 - "dpdfnet.rs"
Cohesion: 0.04
Nodes (62): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CUSTOM_SOUND_DIR, load_cue_random_stereo() (+54 more)

### Community 14 - "ClientController"
Cohesion: 0.12
Nodes (8): to_chat_message_view(), ClientController, ClientSnapshot, StateChanged, ClientController, OpenedShareAudio, ShareAudioRequest, format_pubkey_fingerprint()

### Community 15 - "ClientSettings"
Cohesion: 0.06
Nodes (30): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+22 more)

### Community 16 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (25): set_custom_sound_dir(), bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DenoiserStatus, Bypassed, DpdfNetActive (+17 more)

### Community 17 - "bot.rs"
Cohesion: 0.07
Nodes (13): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, VoiceChunk, BotAudioMode, MusicStereo, VoiceMono, BotConfig (+5 more)

### Community 18 - "voice.rs"
Cohesion: 0.05
Nodes (27): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+19 more)

### Community 19 - "deserialize"
Cohesion: 0.07
Nodes (28): empty_text(), BotPanels, BotPanelsStatus, Failed, Loading, Ready, IncomingPanelRequest, Inner (+20 more)

### Community 20 - "BotError"
Cohesion: 0.07
Nodes (23): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+15 more)

### Community 21 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_STEREO_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES (+13 more)

### Community 22 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (43): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+35 more)

### Community 23 - "mumina_media.cpp"
Cohesion: 0.04
Nodes (26): ChatHistoryPageView, ClientController, ClientController, ClientError, Audio, AuthRejected, BotPanel, Cancelled (+18 more)

### Community 24 - "sender.rs"
Cohesion: 0.06
Nodes (31): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+23 more)

### Community 25 - "screen_share.rs"
Cohesion: 0.07
Nodes (27): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+19 more)

### Community 26 - "draw_game/engine.rs"
Cohesion: 0.12
Nodes (20): builtin_list_is_clean_and_unique(), BUILTIN_WORDS_TXT, clean_custom_word(), clean_saved_word(), compact(), custom_words_are_tidied_and_validated(), edit_distance(), guesses_match_exactly_loosely_or_closely() (+12 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (21): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+13 more)

### Community 28 - "screen_share.rs"
Cohesion: 0.08
Nodes (32): EncoderProbe, VideoCodecStatus, SharePipelineParams, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference (+24 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.12
Nodes (23): BotPanelFrame, Error, Incoming, Removed, Reply, Request, Respond, Retract (+15 more)

### Community 30 - "src/engine.rs"
Cohesion: 0.08
Nodes (20): ActiveStream, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES, WorkerHandle, alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), build_capture_stream() (+12 more)

### Community 31 - "mumina_ffmpeg.cpp"
Cohesion: 0.07
Nodes (38): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+30 more)

### Community 32 - "NetError"
Cohesion: 0.07
Nodes (23): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+15 more)

### Community 33 - "dpdfnet.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.09
Nodes (32): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+24 more)

### Community 36 - "music/rows.rs"
Cohesion: 0.12
Nodes (29): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+21 more)

### Community 37 - "mumina_media.cpp"
Cohesion: 0.06
Nodes (37): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+29 more)

### Community 38 - "mumina-client-core/src/files.rs"
Cohesion: 0.08
Nodes (23): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+15 more)

### Community 39 - "format_cert_fingerprint"
Cohesion: 0.23
Nodes (21): parse_invite_uri(), parse_invite_uri_variants(), encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads(), streaming_media_player_plays_and_seeks_over_chunked_download() (+13 more)

### Community 40 - "DrawUi"
Cohesion: 0.13
Nodes (5): DrawUi, DrawUi, DrawUi, models(), wire()

### Community 41 - "draw_input.rs"
Cohesion: 0.11
Nodes (26): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+18 more)

### Community 42 - "arc"
Cohesion: 0.19
Nodes (15): SharedFilesHandle, to_view(), can_manage_shared_file(), PublicKeyBytes, catalog(), check_version(), database_unavailable(), editable_list() (+7 more)

### Community 43 - "SessionId"
Cohesion: 0.10
Nodes (11): mixer_normalizes_loud_sender_toward_target(), SenderOverride, VoiceMixer, SessionId, CustomWord, DrawGame, Effects, Player (+3 more)

### Community 44 - "voice_loopback.rs"
Cohesion: 0.09
Nodes (17): SharedFilesView, interleave_addrs(), interleave_addrs_alternates_families(), DEFAULT_WATCH_PARTY_VOLUME_PCT, next_event_matching(), find(), shared_files_library_end_to_end(), temp_dir() (+9 more)

### Community 45 - "music/window.rs"
Cohesion: 0.06
Nodes (37): update_timer(), attach(), channel_name(), detach(), GEN_HISTORY, GEN_ITEMS, GEN_LIBRARY, GEN_PLAYLISTS (+29 more)

### Community 46 - "ControlMessage"
Cohesion: 0.05
Nodes (45): BridgeChannel, BridgePeer, DrawGameSummary, ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelDeleted (+37 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.13
Nodes (27): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+19 more)

### Community 48 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.12
Nodes (6): choose(), FilesUi, range_toggle_and_reverse(), sync_models(), FilesUi, open()

### Community 49 - "Mumina Architecture"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 50 - "thumb.rs"
Cohesion: 0.32
Nodes (6): decode_and_scale_to_jpeg(), MAX_PASSTHROUGH_BYTES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists(), THUMB_JPEG_QUALITY

### Community 51 - "connect.rs"
Cohesion: 0.24
Nodes (14): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+6 more)

### Community 52 - ".state"
Cohesion: 0.08
Nodes (15): now_ms(), After, MusicWin, MusicWin, MusicWin, MusicWin, sync(), MusicSource (+7 more)

### Community 53 - "server.rs"
Cohesion: 0.07
Nodes (22): handle_word_lists_stream(), word_list_error(), answer(), handle_files_stream(), broadcast_chat(), handle_chat_stream(), handle_connection(), handle_media_download_chunked_stream() (+14 more)

### Community 54 - "audio_file.rs"
Cohesion: 0.09
Nodes (34): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+26 more)

### Community 55 - "media.rs"
Cohesion: 0.13
Nodes (9): duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), titles() (+1 more)

### Community 56 - "jpeg.rs"
Cohesion: 0.12
Nodes (4): ShareAudioCapture, ActiveLocalShare, ClientController, encoder_config_from_settings()

### Community 57 - "normalizer.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 58 - "Bundle"
Cohesion: 0.11
Nodes (19): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+11 more)

### Community 59 - "VideoFrame"
Cohesion: 0.08
Nodes (25): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind (+17 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.05
Nodes (32): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+24 more)

### Community 61 - "media_output.rs"
Cohesion: 0.10
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 62 - "MusicBotEngine"
Cohesion: 0.18
Nodes (5): is_slow(), MusicBotEngine, Origin, Chat, Panel

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.10
Nodes (31): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+23 more)

### Community 64 - "draw_select.rs"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 65 - "share.rs"
Cohesion: 0.20
Nodes (13): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+5 more)

### Community 66 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (12): compute_rms_db(), bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server() (+4 more)

### Community 67 - "capture/windows.rs"
Cohesion: 0.07
Nodes (41): list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader (+33 more)

### Community 68 - "desktop/src/media.rs"
Cohesion: 0.10
Nodes (26): clock(), close_all(), close_player(), control(), install(), join_party(), leave_party(), MediaUi (+18 more)

### Community 69 - "ProtocolError"
Cohesion: 0.10
Nodes (19): open_share_audio(), blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged (+11 more)

### Community 70 - "MusicCommand"
Cohesion: 0.08
Nodes (31): MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now, Pause (+23 more)

### Community 71 - "SharedFileView"
Cohesion: 0.09
Nodes (38): History, history_groups_typing(), Local, ViewerState, ARCHIVE, AUDIO, CATEGORIES, counts() (+30 more)

### Community 72 - "jpeg.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 73 - "updater.rs"
Cohesion: 0.11
Nodes (26): apply(), asset_file_name(), asset_names(), current_version(), download_verified(), fetch_release(), install(), install_target() (+18 more)

### Community 74 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (12): SHARE_AUDIO_RATE_HZ, CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE (+4 more)

### Community 75 - "video_relay.rs"
Cohesion: 0.11
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 76 - "mumina-server/src/config.rs"
Cohesion: 0.08
Nodes (13): DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig, Cli, Command (+5 more)

### Community 77 - "MdxCapture"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 78 - "music_bot_e2e.rs"
Cohesion: 0.13
Nodes (15): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+7 more)

### Community 79 - "DrawingSurface"
Cohesion: 0.13
Nodes (6): Action, Clear, Fill, Paste, Stroke, DrawingSurface

### Community 80 - "media_transfer.rs"
Cohesion: 0.12
Nodes (13): DownloadedMedia, download_bytes_chunked(), MAX_RESUME_ATTEMPTS, open_chunked_download_stream(), probe_details(), read_exact_from_recv(), read_range_chunks(), RemoteMediaReader (+5 more)

### Community 81 - "AudioEngine"
Cohesion: 0.06
Nodes (20): AudioEngine, AudioEngineConfig, build_denoiser(), DenoiserEngineConfig, handle_playback_cmd(), LiveAudioParams, OnePoleHpf, PlaybackCommand (+12 more)

### Community 82 - "transfers.rs"
Cohesion: 0.15
Nodes (22): channels_are_bound_and_controls_independent(), command(), display(), download(), enqueue(), Item, Job, Download (+14 more)

### Community 83 - "attach.rs"
Cohesion: 0.12
Nodes (26): UiState, attach_path(), attachment_at(), download_decoded(), FULL_H, FULL_W, has_pending(), install() (+18 more)

### Community 84 - "store.rs"
Cohesion: 0.07
Nodes (17): MANIFEST, MANIFEST_JSON, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), normalize_url(), channel_crud_and_persistence() (+9 more)

### Community 86 - "draw.rs"
Cohesion: 0.09
Nodes (17): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, attach(), back(), detach() (+9 more)

### Community 87 - "bot_e2e.rs"
Cohesion: 0.15
Nodes (16): drop_on_page(), set_hotkey(), drop_files(), install(), is_printable(), key_event(), minimize(), ptt() (+8 more)

### Community 88 - "engine_tests.rs"
Cohesion: 0.08
Nodes (14): measure_track_loudness_db(), probe_file_duration_ms(), cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CachedTrack, CacheStats, move_file(), MusicCache, NewCachedTrack (+6 more)

### Community 89 - "src/controller.rs"
Cohesion: 0.08
Nodes (25): audio_config_from_settings(), connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ControllerEvent, BotPanelsChanged (+17 more)

### Community 90 - "SessionEvent"
Cohesion: 0.09
Nodes (23): ChatHistoryPageRaw, SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatError, ChatMessage, ChatMessageDeleted (+15 more)

### Community 91 - "MusicRequest"
Cohesion: 0.06
Nodes (50): ART_PX, bar_request(), install(), Local, MusicUi, on_changed(), on_snapshot(), parse_thumb_id() (+42 more)

### Community 92 - "clipboard_wayland.rs"
Cohesion: 0.08
Nodes (15): receive_drops(), Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, poll_readable() (+7 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 94 - "store/library.rs"
Cohesion: 0.16
Nodes (24): SharedFileDto, decode_attachment_meta(), is_valid_media_id(), chat_attachments_are_listed_while_their_message_lives(), check_manage(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions() (+16 more)

### Community 95 - "draw_surface.rs"
Cohesion: 0.21
Nodes (10): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+2 more)

### Community 96 - "draw/view.rs"
Cohesion: 0.10
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+9 more)

### Community 97 - "mumina_loopback.cpp"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 98 - "release.rs"
Cohesion: 0.12
Nodes (8): DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version(), ReleaseSource

### Community 99 - "BotPanelResponse"
Cohesion: 0.16
Nodes (16): done(), failed(), index(), is_quick(), MusicBotEngine, plural(), MusicBotEngine, read_song_chunk() (+8 more)

### Community 100 - "TransferObserver"
Cohesion: 0.17
Nodes (15): download_to_path_chunked(), hash_file_with_progress(), RateLimiter, read_exact_throttled(), SpeedMeter, TransferObserver, TransferPhase, Deduplicated (+7 more)

### Community 101 - "engine_tests.rs"
Cohesion: 0.12
Nodes (35): DrawChatKind, Chat, Close, Correct, Error, Guess, Insider, System (+27 more)

### Community 102 - "screenshot.rs"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 103 - "draw_game/mod.rs"
Cohesion: 0.25
Nodes (7): deliver(), event(), handle_draw_game_request(), Outbound, ServerState, spawn_draw_game_ticker(), TICK_INTERVAL

### Community 104 - "h264.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 105 - "receive_drop"
Cohesion: 0.26
Nodes (5): read_with_timeout(), Reader, receive_drop(), Shared, WaylandClipboard

### Community 106 - "src/session.rs"
Cohesion: 0.08
Nodes (4): ConnectParams, PendingHistoryMap, SessionNetworkStats, VideoTrackSender

### Community 107 - "arc"
Cohesion: 0.11
Nodes (15): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerCommand, Pause (+7 more)

### Community 108 - "x11.rs"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 109 - "logging.rs"
Cohesion: 0.13
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 110 - "instant"
Cohesion: 0.19
Nodes (15): PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, MediaPlayerStatus, clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player() (+7 more)

### Community 111 - "sink.rs"
Cohesion: 0.10
Nodes (22): DecodedFrame, DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED (+14 more)

### Community 112 - "mumina-client-core/src/chat.rs"
Cohesion: 0.09
Nodes (15): ChatMessageDeletedEvent, check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), MediaCompatibility (+7 more)

### Community 113 - "ChannelId"
Cohesion: 0.09
Nodes (28): BridgeAttachment, AttachmentMetaDto, ChannelId, ChatMessageDto, chunked_media_frames_round_trip(), ChunkedDownloadRequest, ChunkedDownloadResponse, Err (+20 more)

### Community 114 - "mumina-update/src/state.rs"
Cohesion: 0.19
Nodes (6): Result, save_state(), bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE, UpdateState

### Community 115 - "with"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 116 - "src/install.rs"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 117 - "music/library.rs"
Cohesion: 0.11
Nodes (20): SORTS, sqlite_err(), create_library_tables(), LIBRARY_COLUMNS, LIBRARY_FILTER, library_filter_treats_wildcards_literally(), LibraryPage, LibraryRow (+12 more)

### Community 118 - "VideoSinkHub"
Cohesion: 0.15
Nodes (6): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub

### Community 120 - "ClientEngine"
Cohesion: 0.13
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 121 - "share_audio/linux.rs"
Cohesion: 0.11
Nodes (31): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+23 more)

### Community 122 - "music/controller.rs"
Cohesion: 0.12
Nodes (18): MUSIC_HELP_TEXT, MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE, PlaybackStatus, Loading (+10 more)

### Community 123 - "settings_ui.rs"
Cohesion: 0.13
Nodes (18): add_bookmark(), busy(), codec_text(), edit_bookmarks(), install(), key_name(), on_snapshot(), open() (+10 more)

### Community 124 - "MffEncoder"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 125 - "mumina_bot_bridge.rs"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 126 - "mumina-update/src/main.rs"
Cohesion: 0.17
Nodes (11): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+3 more)

### Community 127 - "screen_sharing.rs"
Cohesion: 0.25
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 128 - "tests/install.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 129 - "model_install.rs"
Cohesion: 0.17
Nodes (14): after_model_installed(), ClientController, model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), ModelAutoInstallState (+6 more)

### Community 130 - "vad_calibration.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 131 - "links.rs"
Cohesion: 0.18
Nodes (17): open_with_address(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 132 - "screen_sharing.rs"
Cohesion: 0.19
Nodes (8): BOT_SAMPLE_RATE_HZ, Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 133 - "DrawOp"
Cohesion: 0.06
Nodes (38): clockwise_and_reflected(), Mapping, age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DRAW_CRITICAL_TIME_MS, DrawGameChange, DrawGameView (+30 more)

### Community 134 - "cbor_bytes.rs"
Cohesion: 0.12
Nodes (3): BytesVisitor, deserialize(), serialize()

### Community 135 - "resampler.rs"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 136 - "MediaPlayerInfo"
Cohesion: 0.21
Nodes (7): MediaPlayerInfo, MediaPlayerOptions, OpenReply, run(), spawn_bytes(), spawn_reader(), spawn_with()

### Community 137 - "stats.rs"
Cohesion: 0.26
Nodes (15): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+7 more)

### Community 138 - "env"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 139 - "tests.rs"
Cohesion: 0.30
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 140 - "share_audio/windows.rs"
Cohesion: 0.20
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 141 - "mumina-protocol"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 142 - "WatchPartyView"
Cohesion: 0.18
Nodes (5): LiveWatchParty, party(), registry_ignores_stale_revisions_and_backdates_by_half_rtt(), WatchPartyRegistry, WatchPartyView

### Community 143 - "ChatFrame"
Cohesion: 0.07
Nodes (38): a_full_listing_page_fits_in_one_frame(), files_frames_cbor_round_trip(), FILES_LIST_PAGE, only_the_uploader_or_an_admin_manages_a_file(), sample(), bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip(), chat_and_media_frames_cbor_round_trip() (+30 more)

### Community 144 - "env"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 145 - "Selection"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 146 - "hashmap"
Cohesion: 0.17
Nodes (6): MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), Thumbs

### Community 147 - "bridge_e2e.rs"
Cohesion: 0.23
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 149 - "CueRouter"
Cohesion: 0.11
Nodes (8): CueCommand, Play, Shutdown, CuePlayer, run_cue_player_thread(), AudioCueHandle, CueRouter, router_syncs_sound_cues_flag_and_ignores_when_disabled()

### Community 150 - "W"
Cohesion: 0.21
Nodes (3): W, focus(), Host<W>

### Community 151 - "VideoSink"
Cohesion: 0.22
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 152 - "UpdateError"
Cohesion: 0.16
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 153 - "DecodedPixelFormat"
Cohesion: 0.18
Nodes (4): ClientController, DecodedPixelFormat, I420, Rgba

### Community 155 - "env"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 156 - "download.rs"
Cohesion: 0.27
Nodes (9): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), show_download() (+1 more)

### Community 157 - "media_player/tests.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 158 - "src/signature.rs"
Cohesion: 0.21
Nodes (6): VERSION_FILE, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 159 - "tests/media_playback.rs"
Cohesion: 0.38
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 160 - "mumina-protocol"
Cohesion: 0.38
Nodes (11): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net, mumina-protocol (+3 more)

### Community 161 - "StreamKind"
Cohesion: 0.20
Nodes (9): StreamKind, BotPanel, Control, DrawWordLists, Files, MediaDownloadChunked, MediaThumbnail, MediaUploadChunked (+1 more)

### Community 162 - "models.rs"
Cohesion: 0.21
Nodes (12): model_manifest_has_verified_entries_and_sha256_check(), default_model_manifest(), find_model(), ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy(), ModelInstallStatus (+4 more)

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

### Community 167 - "super"
Cohesion: 0.11
Nodes (11): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY, HIGHLIGHT, HIGHLIGHT_ALPHA, highlight() (+3 more)

### Community 168 - "pathbuf"
Cohesion: 0.16
Nodes (9): main(), resource_dirs(), Cli, main(), pick_channel(), run_session(), build_dxgi_capture(), find_ffmpeg_includes() (+1 more)

### Community 169 - "word_lists.rs"
Cohesion: 0.17
Nodes (15): label(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save (+7 more)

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

### Community 179 - "BotEvent"
Cohesion: 0.12
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 180 - "MffOutFormat"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

### Community 192 - "src/view.rs"
Cohesion: 0.18
Nodes (17): on_snapshot(), on_telemetry(), check(), on_first_snapshot(), apply_snapshot(), apply_telemetry(), hotkey_warning(), is_connected() (+9 more)

### Community 193 - "settings_map.rs"
Cohesion: 0.19
Nodes (17): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS, edits_apply() (+9 more)

### Community 248 - "fuzzy.rs"
Cohesion: 0.24
Nodes (8): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), is_word_boundary(), match_token(), within_one_edit()

### Community 249 - "files/window.rs"
Cohesion: 0.13
Nodes (5): close(), wire(), wire_window(), wire_window(), wire_detached_window()

### Community 250 - "DrawGameRequest"
Cohesion: 0.12
Nodes (14): ClientController, DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join (+6 more)

### Community 252 - "Tool"
Cohesion: 0.17
Nodes (11): Tool, Brush, Ellipse, Eraser, Fill, Lasso, Line, Picker (+3 more)

### Community 253 - "screen_share_audio.rs"
Cohesion: 0.23
Nodes (8): ConnectResult, Connected, TofuMismatch, TofuPrompt, connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound()

### Community 254 - "Bundle"
Cohesion: 0.20
Nodes (6): Bundle, .ALL, Bot, Server, bundle_relative(), extract()

### Community 255 - "collaboration/draw_game.rs"
Cohesion: 0.24
Nodes (5): controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 256 - "DrawingSurface"
Cohesion: 0.43
Nodes (3): js_round(), DrawingSurface, js_rounding_matches_math_round()

### Community 257 - "notify.rs"
Cohesion: 0.27
Nodes (8): CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS, on_chat_message(), preview_formats_text_attachments_and_truncates(), send_dbus_notification(), send_os_notification(), truncate_chars()

### Community 258 - "diagnostics.rs"
Cohesion: 0.42
Nodes (7): DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex(), write_diagnostic_bundle()

### Community 259 - "draw_surface/tests.rs"
Cohesion: 0.43
Nodes (6): cut_rotate_and_resize_are_one_replayable_action(), magic_lasso_picks_only_the_drawing_it_loops_around(), paste_copies_pixels_undoes_and_replays(), replay_reproduces_identical_pixels(), stroke(), transparent_paste_leaves_out_the_white_background()

### Community 260 - "entry_from_cached"
Cohesion: 0.47
Nodes (3): entry_from_cached(), entry_from_resolved(), ResolvedLinkPlaylist

## Knowledge Gaps
- **652 isolated node(s):** `Bypass`, `DpdfNet`, `Ms10`, `Ms20`, `Ms40` (+647 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1841 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **78 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `files/mod.rs` to `FilesUi`, `notify.rs`, `super`, `links.rs`, `stats.rs`, `pixels.rs`, `ClientController`, `deserialize`, `download.rs`, `super`, `DrawUi`, `word_lists.rs`, `music/window.rs`, `mumina-client-core/src/clipboard.rs`, `connect.rs`, `.state`, `src/view.rs`, `share.rs`, `desktop/src/media.rs`, `updater.rs`, `transfers.rs`, `attach.rs`, `draw.rs`, `bot_e2e.rs`, `MusicRequest`, `clipboard_wayland.rs`, `logging.rs`, `files/window.rs`, `settings_ui.rs`?**
  _High betweenness centrality (0.071) - this node is a cross-community bridge._
- **Are the 30 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 30 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Bypass`, `DpdfNet`, `Ms10` to the rest of the system?**
  _652 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `files/mod.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.04362591431556949 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `mumina_media.cpp` to `model_install.rs`, `diagnostics.rs`, `vad_calibration.rs`, `MediaPlayerInfo`, `mumina-client-core/src/lib.rs`, `ClientController`, `deserialize`, `sender.rs`, `DecodedPixelFormat`, `ClientController`, `screen_share.rs`, `NetError`, `models.rs`, `mumina-client-core/src/files.rs`, `format_cert_fingerprint`, `connect_cancel.rs`, `word_lists.rs`, `arc`, `voice_loopback.rs`, `jpeg.rs`, `Bundle`, `media_transfer.rs`, `src/controller.rs`, `SessionEvent`, `TransferObserver`, `src/session.rs`, `arc`, `instant`, `mumina-client-core/src/chat.rs`, `ChannelId`, `ClientEngine`, `DrawGameRequest`?**
  _High betweenness centrality (0.059) - this node is a cross-community bridge._
- **Should `FilesUi` be split into smaller, more focused modules?**
  _Cohesion score 0.10558069381598793 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `SessionId` to `screen_sharing.rs`, `DrawOp`, `panel.rs`, `mumina-protocol/src/lib.rs`, `stats.rs`, `mumina-client-core/src/lib.rs`, `ClientController`, `ClientSettings`, `WatchPartyView`, `bot.rs`, `voice.rs`, `deserialize`, `bridge/mod.rs`, `mumina_media.cpp`, `sender.rs`, `VideoSink`, `screen_share.rs`, `normalizer.rs`, `src/engine.rs`, `NetError`, `hw/mod.rs`, `ControlMessage`, `BotEvent`, `server.rs`, `jpeg.rs`, `VideoFrame`, `src/view.rs`, `ProtocolError`, `share_audio_rx.rs`, `video_relay.rs`, `AudioEngine`, `src/controller.rs`, `SessionEvent`, `MusicRequest`, `engine_tests.rs`, `draw_game/mod.rs`, `src/session.rs`, `instant`, `sink.rs`, `VideoSinkHub`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._