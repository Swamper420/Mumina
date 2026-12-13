# Graph Report - Mumina  (2026-12-13)

## Corpus Check
- 220 files · ~304,366 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 54 file(s) not represented in the graph (top: .slint 37, (none) 4, .service 4)

## Summary
- 6059 nodes · 16474 edges · 222 communities (168 shown, 54 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 634 edges (avg confidence: 0.82)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `991eb3d3`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- App
- BotError
- ChannelId
- DrawOp
- hotkeys/linux.rs
- desktop/src/chat.rs
- capture/linux.rs
- mumina_ffmpeg.cpp
- ServerState
- ClientController
- format_cert_fingerprint
- App
- ClientSession
- dpdfnet.rs
- player.rs
- ClientSettings
- bridge/mod.rs
- bridge/mod.rs
- VideoError
- music/cache.rs
- CachedTrack
- mumina_ffmpeg.cpp
- tests/draw_game.rs
- mumina_media.cpp
- SessionEvent
- screen_share.rs
- mumina-video/src/lib.rs
- draw_surface.rs
- media_output.rs
- normalizer.rs
- BotEvent
- mumina-protocol/src/bot_panel.rs
- SessionId
- server.rs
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
- settings_ui.rs
- PlayerShared
- mumina-client-core/src/clipboard.rs
- FilesUi
- share_audio_rx.rs
- mumina-client-core/src/watch_party.rs
- media_player/mod.rs
- mumina_ffmpeg.cpp
- MusicCommand
- media.rs
- jpeg.rs
- media.rs
- Bundle
- draw.rs
- draw_game/engine.rs
- media_transfer.rs
- BotPanels
- clipboard_wayland.rs
- src/controller.rs
- mumina-video/src/lib.rs
- VideoError
- mumina-protocol/src/bot_panel.rs
- mumina-video/src/lib.rs
- ProtocolError
- draw/view.rs
- blobs.rs
- h264.rs
- ShareAudioCapture
- music/window.rs
- draw_game/mod.rs
- player.rs
- ChannelId
- share_audio/linux.rs
- share_audio/mod.rs
- mumina_loopback.cpp
- mumina-protocol/src/lib.rs
- music_bot_e2e.rs
- mumina-net/src/lib.rs
- SoundCue
- music_bot_e2e.rs
- bot_e2e.rs
- engine_tests.rs
- bot_e2e.rs
- draw_game/mod.rs
- draw_game/engine.rs
- SharedFileView
- bot_e2e.rs
- BotCommand
- CachedTrack
- sink.rs
- share.rs
- chat_and_media.rs
- media_player/session.rs
- mumina-server/src/watch_party.rs
- MffEncoder
- FilesUi
- store.rs
- draw_mask.rs
- rc
- mixer.rs
- WatchPartyAction
- AudioEngine
- vad_calibration.rs
- store/library.rs
- notify.rs
- bot_panels.rs
- super
- connect.rs
- .state
- ClientError
- TransferControl
- hotkeys/linux.rs
- src/window.rs
- ActivateHandler
- MediaPlayerInfo
- .start_screen_share
- Input
- mumina-bot/src/main.rs
- model_install.rs
- env
- mumina_bot_bridge.rs
- BotEvent
- resampler.rs
- screen_sharing.rs
- download.rs
- ClientSnapshot
- Bot
- X11ScreenCapturer
- env
- tests.rs
- connect.rs
- mumina-protocol
- DrawGameEvent
- WatchPartyRegistry
- cbor_bytes.rs
- Mumina Self-Hosting & Packaging Guide
- include
- DrawUi
- on
- Event
- BotPanelResponse
- music_bot_e2e.rs
- advanced_settings_telemetry.rs
- tests/media_playback.rs
- bridge_e2e.rs
- matrix
- MffSrcFormat
- matrix
- draw/selection.rs
- Reader
- ChatRow
- screen_share_audio.rs
- Handle
- model_auto_install.rs
- build-appimage.sh
- VideoSink
- Image
- music/controller.rs
- Window
- Image
- receive_drop
- AtomicU32
- SyncSender
- T
- F
- MusicPlaylistRow

## God Nodes (most connected - your core abstractions)
1. `App` - 324 edges
2. `ClientError` - 210 edges
3. `SessionId` - 200 edges
4. `ChannelId` - 153 edges
5. `BotError` - 149 edges
6. `ClientSession` - 123 edges
7. `ClientController` - 109 edges
8. `ServerError` - 91 edges
9. `Bot` - 91 edges
10. `ClientSnapshot` - 85 edges

## Surprising Connections (you probably didn't know these)
- `finish()` --calls--> `suggest_vad_thresholds()`  [INFERRED]
  apps/desktop/src/settings_ui/calibration.rs → crates/mumina-client-core/src/vad_calibration.rs
- `set_pending()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/attach.rs → crates/mumina-client-core/src/chat.rs
- `message_row()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/chat/rows.rs → crates/mumina-client-core/src/chat.rs
- `resolve_address()` --calls--> `parse_invite_uri()`  [INFERRED]
  apps/desktop/src/connect.rs → crates/mumina-client-core/src/controller.rs
- `matches_hotkey()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/window.rs → crates/mumina-client-core/src/hotkeys/mod.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/media.rs -> apps/desktop/src/media.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `apps/desktop/src/files/actions.rs -> apps/desktop/src/files/transfers.rs -> apps/desktop/src/files/actions.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/files.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/diagnostics.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/media_player/session.rs -> crates/mumina-client-core/src/media_player/mod.rs`
- 2-file cycle: `apps/desktop/src/chat.rs -> apps/desktop/src/chat/rows.rs -> apps/desktop/src/chat.rs`
- 2-file cycle: `apps/desktop/src/draw.rs -> apps/desktop/src/draw/window.rs -> apps/desktop/src/draw.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session.rs -> crates/mumina-client-core/src/lib.rs`

## Communities (222 total, 54 thin omitted)

### Community 0 - "App"
Cohesion: 0.05
Nodes (52): App, install(), on_event(), start_event_pump(), UiState, attach_path(), attachment_at(), download_decoded() (+44 more)

### Community 1 - "BotError"
Cohesion: 0.05
Nodes (27): DownloadedMedia, ClientController, ClientController, ClientController, ClientController, ClientError, Audio, AuthRejected (+19 more)

### Community 2 - "ChannelId"
Cohesion: 0.08
Nodes (20): display_name(), PartyBot, ChatHistoryPageRaw, ChatError, AttachmentMetaDto, ChannelId, ChatFrame, DeleteMessage (+12 more)

### Community 3 - "DrawOp"
Cohesion: 0.05
Nodes (55): clockwise_and_reflected(), Mapping, canvas_refuses_points_past_the_cap(), CanvasReject, Full, NoEffect, DRAW_CANVAS_HEIGHT, DRAW_SUBPIXEL (+47 more)

### Community 4 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (28): set_hotkey(), create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices() (+20 more)

### Community 5 - "desktop/src/chat.rs"
Cohesion: 0.06
Nodes (51): cancel_edit(), ChannelLog, ChatState, fetch_page(), GROUP_MS, latest(), newer(), search_all() (+43 more)

### Community 6 - "capture/linux.rs"
Cohesion: 0.07
Nodes (19): DrawUi, PALETTE, DrawUi, sanitize_op(), attach(), back(), detach(), invite() (+11 more)

### Community 7 - "mumina_ffmpeg.cpp"
Cohesion: 0.05
Nodes (35): resource_dirs(), BotPanels, SongFileInfo, model_settings_changed(), to_peer_view(), ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate() (+27 more)

### Community 8 - "ServerState"
Cohesion: 0.05
Nodes (35): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+27 more)

### Community 9 - "ClientController"
Cohesion: 0.06
Nodes (36): BotError, Audio, Client, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+28 more)

### Community 10 - "format_cert_fingerprint"
Cohesion: 0.23
Nodes (3): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites()

### Community 11 - "App"
Cohesion: 0.07
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 12 - "ClientSession"
Cohesion: 0.04
Nodes (27): ClientSession, ConnectParams, PendingHistoryMap, SessionEvent, ChannelCreated, ChannelDeleted, ChannelUpdated, ChatMessage (+19 more)

### Community 13 - "dpdfnet.rs"
Cohesion: 0.07
Nodes (19): audio_config_from_settings(), ClientController, ControllerEvent, BotPanelsChanged, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated (+11 more)

### Community 14 - "player.rs"
Cohesion: 0.12
Nodes (27): apply_status(), close_all(), close_image(), close_media(), control(), file_subtitle(), FilesPump, FULL_IMAGE_H (+19 more)

### Community 15 - "ClientSettings"
Cohesion: 0.05
Nodes (37): extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors(), list_x11_regions() (+29 more)

### Community 16 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (45): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+37 more)

### Community 17 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 18 - "VideoError"
Cohesion: 0.05
Nodes (32): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+24 more)

### Community 19 - "music/cache.rs"
Cohesion: 0.11
Nodes (12): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), migrate_tracks_columns(), move_file(), MusicCache, normalize_url() (+4 more)

### Community 20 - "CachedTrack"
Cohesion: 0.07
Nodes (38): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+30 more)

### Community 22 - "tests/draw_game.rs"
Cohesion: 0.06
Nodes (37): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+29 more)

### Community 23 - "mumina_media.cpp"
Cohesion: 0.06
Nodes (28): SHARE_AUDIO_RATE_HZ, ShareAudioCapture, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop() (+20 more)

### Community 24 - "SessionEvent"
Cohesion: 0.08
Nodes (23): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+15 more)

### Community 25 - "screen_share.rs"
Cohesion: 0.06
Nodes (26): BotAudioMode, MusicStereo, VoiceMono, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), SEQ_RESTART_WINDOW, soft_limit_sample() (+18 more)

### Community 26 - "mumina-video/src/lib.rs"
Cohesion: 0.05
Nodes (32): build_denoiser(), bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), Denoiser, DenoiserStatus (+24 more)

### Community 27 - "draw_surface.rs"
Cohesion: 0.10
Nodes (19): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), AudioEngineConfig, build_capture_stream(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), DenoiserEngineConfig (+11 more)

### Community 28 - "media_output.rs"
Cohesion: 0.07
Nodes (33): encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, SharePipelineParams, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates() (+25 more)

### Community 29 - "normalizer.rs"
Cohesion: 0.09
Nodes (19): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+11 more)

### Community 30 - "BotEvent"
Cohesion: 0.10
Nodes (14): Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, receive_drop() (+6 more)

### Community 31 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.13
Nodes (19): SORTS, a_full_queue_fits_in_one_frame(), a_full_song_chunk_fits_in_one_frame(), Publish, Updated, Music, clipping_respects_char_boundaries(), frames_cbor_round_trip() (+11 more)

### Community 32 - "SessionId"
Cohesion: 0.05
Nodes (46): BridgePeer, DrawGameSummary, ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelDeleted, ClientAuth (+38 more)

### Community 33 - "server.rs"
Cohesion: 0.07
Nodes (26): write_cbor_frame(), handle_word_lists_stream(), answer(), handle_files_stream(), broadcast_chat(), broadcast_control(), handle_chat_stream(), handle_connection() (+18 more)

### Community 34 - "DrawOp"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 35 - "hw/mod.rs"
Cohesion: 0.08
Nodes (35): AcousticNote, all_cues_synthesize_clean_click_free_pcm(), apply_room_reverb(), apply_soundboard_body(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueSpec, ModalPartial (+27 more)

### Community 36 - "mumina-client-core/src/lib.rs"
Cohesion: 0.12
Nodes (19): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json(), parse_single_track_json() (+11 more)

### Community 37 - "server.rs"
Cohesion: 0.08
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 38 - "share_audio_rx.rs"
Cohesion: 0.09
Nodes (34): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+26 more)

### Community 39 - "draw_input.rs"
Cohesion: 0.11
Nodes (29): SharedFilesHandle, to_view(), can_manage_shared_file(), SharedFileDto, PublicKeyBytes, decode_attachment_meta(), is_valid_media_id(), chat_attachments_are_listed_while_their_message_lives() (+21 more)

### Community 40 - "normalizer.rs"
Cohesion: 0.07
Nodes (25): BotPanels, BotPanelsStatus, Failed, Loading, Ready, Inner, live(), LivePanel (+17 more)

### Community 41 - "audio_file.rs"
Cohesion: 0.13
Nodes (6): DrawGame, Effects, Player, remaining_ms(), WordPick, compact()

### Community 42 - "ClientSettings"
Cohesion: 0.11
Nodes (30): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+22 more)

### Community 43 - "draw/window.rs"
Cohesion: 0.09
Nodes (23): connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, ConnectResult, Connected, TofuMismatch (+15 more)

### Community 44 - "desktop/src/music/mod.rs"
Cohesion: 0.08
Nodes (21): bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+13 more)

### Community 45 - "Playlist"
Cohesion: 0.10
Nodes (15): format_timestamp(), duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), PlaybackStatus, Loading, Paused, Playing (+7 more)

### Community 46 - "settings_ui.rs"
Cohesion: 0.10
Nodes (33): clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS, edits_apply() (+25 more)

### Community 47 - "PlayerShared"
Cohesion: 0.07
Nodes (25): budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), frame_loop(), frame_loop(), composites_full_jpeg_then_tiles() (+17 more)

### Community 48 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.14
Nodes (26): label(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save (+18 more)

### Community 49 - "FilesUi"
Cohesion: 0.05
Nodes (56): apply_speed_limits(), error(), go_to_message(), notice(), play_for_everyone(), post(), publish(), refresh() (+48 more)

### Community 50 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 51 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.10
Nodes (19): PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone() (+11 more)

### Community 52 - "media_player/mod.rs"
Cohesion: 0.05
Nodes (32): MfmPlayer, actx, aidx, audio_done, avio, data, eof_sent, fmt (+24 more)

### Community 53 - "mumina_ffmpeg.cpp"
Cohesion: 0.12
Nodes (23): BotPanelFrame, Error, Incoming, Removed, Reply, Request, Respond, Retract (+15 more)

### Community 54 - "MusicCommand"
Cohesion: 0.10
Nodes (31): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+23 more)

### Community 55 - "media.rs"
Cohesion: 0.09
Nodes (31): MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now, Pause (+23 more)

### Community 56 - "jpeg.rs"
Cohesion: 0.10
Nodes (24): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+16 more)

### Community 57 - "media.rs"
Cohesion: 0.10
Nodes (30): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+22 more)

### Community 58 - "Bundle"
Cohesion: 0.10
Nodes (30): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+22 more)

### Community 59 - "draw.rs"
Cohesion: 0.06
Nodes (32): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, MAX_DIAMETER_PX, age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY (+24 more)

### Community 60 - "draw_game/engine.rs"
Cohesion: 0.15
Nodes (22): back(), bar_request(), install(), Local, MusicUi, on_changed(), on_snapshot(), pump_thumbs() (+14 more)

### Community 61 - "media_transfer.rs"
Cohesion: 0.07
Nodes (27): download_bytes_chunked(), download_to_path_chunked(), hash_file_with_progress(), MAX_RESUME_ATTEMPTS, open_chunked_download_stream(), probe_details(), RateLimiter, read_exact_from_recv() (+19 more)

### Community 62 - "BotPanels"
Cohesion: 0.09
Nodes (22): list_share_audio_apps(), open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, share_audio_support(), ShareAudioApp (+14 more)

### Community 63 - "clipboard_wayland.rs"
Cohesion: 0.18
Nodes (5): is_slow(), MusicBotEngine, Origin, Chat, Panel

### Community 64 - "src/controller.rs"
Cohesion: 0.08
Nodes (38): CacheStats, artist(), build_panel(), cached_track_view(), DRIFT_MS, entry_from_saved(), index(), is_playlist_link() (+30 more)

### Community 65 - "mumina-video/src/lib.rs"
Cohesion: 0.06
Nodes (20): ActiveLocalShare, ClientController, list_screen_sources(), open_screen_capturer(), ScreenCapturer, SyntheticScreenCapturer, list_windows_sources(), open_windows_capturer() (+12 more)

### Community 66 - "VideoError"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 67 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.12
Nodes (31): ago(), cache_figures_read_naturally(), cache_text(), duration(), history_rows(), library_rows(), library_summary(), now_ms() (+23 more)

### Community 68 - "mumina-video/src/lib.rs"
Cohesion: 0.11
Nodes (28): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+20 more)

### Community 69 - "ProtocolError"
Cohesion: 0.12
Nodes (15): encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), MixerTelemetry (+7 more)

### Community 70 - "draw/view.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 71 - "blobs.rs"
Cohesion: 0.08
Nodes (35): ChunkedUploadInit, ChunkUploadAck, Accepted, Err, DownloadChunkHeader, ServerError, Crypto, Io (+27 more)

### Community 72 - "h264.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 73 - "ShareAudioCapture"
Cohesion: 0.11
Nodes (28): clock(), close_all(), close_player(), control(), format_clock(), install(), join_party(), leave_party() (+20 more)

### Community 74 - "music/window.rs"
Cohesion: 0.05
Nodes (50): ART_PX, ROW_PX, clock(), After, MusicWin, attach(), channel_name(), detach() (+42 more)

### Community 75 - "draw_game/mod.rs"
Cohesion: 0.11
Nodes (12): ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate, UPLINK_REPORT_INTERVAL_MS (+4 more)

### Community 76 - "player.rs"
Cohesion: 0.09
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 77 - "ChannelId"
Cohesion: 0.08
Nodes (17): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+9 more)

### Community 78 - "share_audio/linux.rs"
Cohesion: 0.15
Nodes (23): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+15 more)

### Community 79 - "share_audio/mod.rs"
Cohesion: 0.11
Nodes (18): decode_jpeg_tiles(), encode_jpeg_tiles(), ProtocolError, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec (+10 more)

### Community 80 - "mumina_loopback.cpp"
Cohesion: 0.06
Nodes (31): MusicPlacement, End, Next, Now, MusicRequest, AddToPlaylist, ClearQueue, CreatePlaylist (+23 more)

### Community 81 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (63): a_full_listing_page_fits_in_one_frame(), files_frames_cbor_round_trip(), FILES_LIST_PAGE, only_the_uploader_or_an_admin_manages_a_file(), sample(), ALPN_PROTOCOL, bot_and_watch_party_control_messages_round_trip(), channel_crud_control_messages_round_trip() (+55 more)

### Community 82 - "music_bot_e2e.rs"
Cohesion: 0.12
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 83 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (35): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+27 more)

### Community 84 - "SoundCue"
Cohesion: 0.10
Nodes (27): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+19 more)

### Community 85 - "music_bot_e2e.rs"
Cohesion: 0.21
Nodes (10): done(), failed(), is_quick(), MusicBotEngine, plural(), MusicBotEngine, IncomingPanelRequest, BotPanelResponse (+2 more)

### Community 87 - "bot_e2e.rs"
Cohesion: 0.09
Nodes (34): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+26 more)

### Community 88 - "engine_tests.rs"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 89 - "bot_e2e.rs"
Cohesion: 0.18
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 90 - "draw_game/mod.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 91 - "draw_game/engine.rs"
Cohesion: 0.11
Nodes (20): builtin_list_is_clean_and_unique(), builtin_words(), BUILTIN_WORDS_TXT, clean_custom_word(), clean_saved_word(), custom_words_are_tidied_and_validated(), edit_distance(), guesses_match_exactly_loosely_or_closely() (+12 more)

### Community 92 - "SharedFileView"
Cohesion: 0.08
Nodes (40): open(), choose(), History, history_groups_typing(), range_toggle_and_reverse(), sync_models(), ARCHIVE, AUDIO (+32 more)

### Community 93 - "bot_e2e.rs"
Cohesion: 0.09
Nodes (14): identity_export_import_persists_and_rejects_invalid(), temp_dir(), DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir(), load_cert_and_key(), ServerConfig, InvalidConfig (+6 more)

### Community 94 - "BotCommand"
Cohesion: 0.12
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+9 more)

### Community 95 - "CachedTrack"
Cohesion: 0.14
Nodes (7): measure_track_loudness_db(), probe_file_duration_ms(), CachedTrack, NewCachedTrack, AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 96 - "sink.rs"
Cohesion: 0.06
Nodes (39): ReceivedVideoFrame, chain_validation_drops_until_keyframe_and_ignores_stale_streams(), DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, frame() (+31 more)

### Community 97 - "share.rs"
Cohesion: 0.18
Nodes (13): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+5 more)

### Community 98 - "chat_and_media.rs"
Cohesion: 0.16
Nodes (10): SharedFilesView, connect(), find(), shared_files_library_end_to_end(), temp_dir(), wait_for(), connect(), temp_dir() (+2 more)

### Community 99 - "media_player/session.rs"
Cohesion: 0.23
Nodes (4): open_audio(), OpenReply, PlayerShared, run()

### Community 100 - "mumina-server/src/watch_party.rs"
Cohesion: 0.13
Nodes (8): DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version(), ReleaseSource

### Community 101 - "MffEncoder"
Cohesion: 0.14
Nodes (7): write_stereo_frame(), MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 102 - "FilesUi"
Cohesion: 0.18
Nodes (13): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, install_from_file_rejects_wrong_bundled_weights(), install_verified_copy() (+5 more)

### Community 103 - "store.rs"
Cohesion: 0.09
Nodes (11): channel_crud_and_persistence(), notify_resync(), load_attachment_meta_in_tx(), media_streaming_encryption_tamper_detection_and_quota(), RawMessageRow, resume_and_dedup_publish_only_on_commit(), sanitize_channel_description(), sanitize_channel_name() (+3 more)

### Community 104 - "draw_mask.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 105 - "rc"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 106 - "mixer.rs"
Cohesion: 0.14
Nodes (25): package-bot-linux, package-server-linux, if, name, runs-on, steps, steps, if (+17 more)

### Community 107 - "WatchPartyAction"
Cohesion: 0.10
Nodes (16): MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerCommand, Pause (+8 more)

### Community 108 - "AudioEngine"
Cohesion: 0.08
Nodes (13): AudioEngine, handle_playback_cmd(), LiveAudioParams, PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender (+5 more)

### Community 109 - "vad_calibration.rs"
Cohesion: 0.14
Nodes (5): init(), open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 110 - "store/library.rs"
Cohesion: 0.14
Nodes (7): ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 111 - "notify.rs"
Cohesion: 0.31
Nodes (8): CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS, on_chat_message(), preview_formats_text_attachments_and_truncates(), send_dbus_notification(), send_os_notification(), truncate_chars()

### Community 112 - "bot_panels.rs"
Cohesion: 0.11
Nodes (18): on_deleted(), ChatHistoryPageView, ChatMessageDeletedEvent, check_media_compatibility(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES (+10 more)

### Community 113 - "super"
Cohesion: 0.32
Nodes (5): read_song_chunk(), song_chunks_cover_the_file_exactly(), song_file_name(), song_file_names_read_well_and_are_safe(), SongFileSource

### Community 114 - "connect.rs"
Cohesion: 0.24
Nodes (14): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, format_address(), install() (+6 more)

### Community 115 - ".state"
Cohesion: 0.10
Nodes (11): Bundle, .ALL, Bot, Server, bundle_relative(), extract(), save_state(), bad_versions_round_trip_and_cap() (+3 more)

### Community 116 - "ClientError"
Cohesion: 0.26
Nodes (19): auto_reconnect_recovers_session_and_rejoins_channel(), telemetry_and_redacted_diagnostics_bundle_work_end_to_end(), encrypted_chat_media_streaming_and_server_restart_persistence(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), connect(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads() (+11 more)

### Community 117 - "TransferControl"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 118 - "hotkeys/linux.rs"
Cohesion: 0.12
Nodes (19): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+11 more)

### Community 119 - "src/window.rs"
Cohesion: 0.06
Nodes (28): W, back(), DRAW, FILES, focus(), hide(), Host, Host<W> (+20 more)

### Community 120 - "ActivateHandler"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 121 - "MediaPlayerInfo"
Cohesion: 0.30
Nodes (5): MediaPlayerInfo, MediaPlayerOptions, spawn_bytes(), spawn_reader(), spawn_with()

### Community 122 - ".start_screen_share"
Cohesion: 0.36
Nodes (3): ClientController, OpenedShareAudio, ShareAudioRequest

### Community 123 - "Input"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 124 - "mumina-bot/src/main.rs"
Cohesion: 0.08
Nodes (12): Cli, main(), pick_channel(), run_session(), BotConfig, BOT_SAMPLE_RATE_HZ, EXIT_SERVER_NEWER, Cli (+4 more)

### Community 126 - "model_install.rs"
Cohesion: 0.19
Nodes (13): after_model_installed(), ClientController, run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet(), ModelAutoInstallState, Failed (+5 more)

### Community 127 - "env"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 128 - "mumina_bot_bridge.rs"
Cohesion: 0.18
Nodes (17): open_with_address(), escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len() (+9 more)

### Community 129 - "BotEvent"
Cohesion: 0.07
Nodes (26): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+18 more)

### Community 131 - "resampler.rs"
Cohesion: 0.18
Nodes (9): catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono(), LinearCubicResampler, mono_to_interleaved(), round_trip_44100_to_48000_to_44100_preserves_sine_energy(), stereo_resampler_preserves_channels_across_rate_change() (+1 more)

### Community 132 - "screen_sharing.rs"
Cohesion: 0.12
Nodes (3): BytesVisitor, deserialize(), serialize()

### Community 133 - "download.rs"
Cohesion: 0.11
Nodes (15): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), show_status() (+7 more)

### Community 135 - "ClientSnapshot"
Cohesion: 0.13
Nodes (30): on_snapshot(), BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice() (+22 more)

### Community 136 - "Bot"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 137 - "X11ScreenCapturer"
Cohesion: 0.27
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 138 - "env"
Cohesion: 0.14
Nodes (17): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio() (+9 more)

### Community 139 - "tests.rs"
Cohesion: 0.12
Nodes (16): run, jobs, package-desktop, verify, verify-windows, name, defaults, if (+8 more)

### Community 140 - "connect.rs"
Cohesion: 0.35
Nodes (7): ConnectRequest, black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 141 - "mumina-protocol"
Cohesion: 0.24
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 142 - "DrawGameEvent"
Cohesion: 0.12
Nodes (16): env, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, FFMPEG_LINUX_ARM64_ASSET, FFMPEG_LINUX_ARM64_SHA256 (+8 more)

### Community 144 - "WatchPartyRegistry"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 147 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.14
Nodes (11): host_arch(), VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier (+3 more)

### Community 148 - "include"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 150 - "DrawUi"
Cohesion: 0.25
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 155 - "on"
Cohesion: 0.17
Nodes (12): AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN, MUMINA_UPDATE_PUBKEY, REPO (+4 more)

### Community 156 - "Event"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 158 - "BotPanelResponse"
Cohesion: 0.20
Nodes (9): ClientController, DrawGameView, next_event_matching(), connect(), controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback() (+1 more)

### Community 159 - "music_bot_e2e.rs"
Cohesion: 0.45
Nodes (10): mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-net, mumina-protocol, mumina-server (+2 more)

### Community 160 - "advanced_settings_telemetry.rs"
Cohesion: 0.20
Nodes (9): StreamKind, BotPanel, Control, DrawWordLists, Files, MediaDownloadChunked, MediaThumbnail, MediaUploadChunked (+1 more)

### Community 161 - "tests/media_playback.rs"
Cohesion: 0.29
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 162 - "bridge_e2e.rs"
Cohesion: 0.24
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 163 - "matrix"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 164 - "MffSrcFormat"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 165 - "matrix"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 168 - "draw/selection.rs"
Cohesion: 0.16
Nodes (11): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY, HIGHLIGHT, HIGHLIGHT_ALPHA, highlight() (+3 more)

### Community 169 - "Reader"
Cohesion: 0.16
Nodes (7): ClipboardUi, poll_readable(), read_with_timeout(), Reader, WaylandClipboard, install_panic_hook(), main()

### Community 170 - "ChatRow"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 171 - "screen_share_audio.rs"
Cohesion: 0.19
Nodes (5): connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound(), MuminaServer

### Community 172 - "Handle"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 173 - "model_auto_install.rs"
Cohesion: 0.62
Nodes (6): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 175 - "VideoSink"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 176 - "Image"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 177 - "music/controller.rs"
Cohesion: 0.14
Nodes (15): MUSIC_HELP_TEXT, entry_from_cached(), entry_from_resolved(), MAX_CONSECUTIVE_ERRORS, MusicBotCore, MusicEngineConfig, PlaybackState, QUEUE_PAGE_SIZE (+7 more)

### Community 178 - "Window"
Cohesion: 0.47
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 180 - "Image"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 181 - "receive_drop"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 182 - "AtomicU32"
Cohesion: 0.60
Nodes (5): strategy, strategy, strategy, fail-fast, matrix

### Community 183 - "SyncSender"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 184 - "T"
Cohesion: 0.50
Nodes (3): models, note, schema_version

### Community 185 - "F"
Cohesion: 0.67
Nodes (3): MffOutFormat, MFF_OUT_I420, MFF_OUT_RGBA

## Knowledge Gaps
- **630 isolated node(s):** `Waiting`, `Failed`, `Cancelled`, `From`, `Date` (+625 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1765 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **54 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `SessionId` to `BotEvent`, `ChannelId`, `BotError`, `DrawOp`, `mumina_ffmpeg.cpp`, `ClientSnapshot`, `ClientSession`, `dpdfnet.rs`, `bridge/mod.rs`, `mumina_media.cpp`, `screen_share.rs`, `draw_surface.rs`, `media_output.rs`, `mumina-protocol/src/bot_panel.rs`, `server.rs`, `normalizer.rs`, `audio_file.rs`, `draw/window.rs`, `mumina-client-core/src/watch_party.rs`, `mumina_ffmpeg.cpp`, `jpeg.rs`, `media.rs`, `draw.rs`, `draw_game/engine.rs`, `BotPanels`, `mumina-video/src/lib.rs`, `ProtocolError`, `draw/view.rs`, `draw_game/mod.rs`, `ChannelId`, `mumina-protocol/src/lib.rs`, `music_bot_e2e.rs`, `draw_game/engine.rs`, `sink.rs`, `AudioEngine`, `TransferControl`, `.start_screen_share`, `mumina-bot/src/main.rs`?**
  _High betweenness centrality (0.057) - this node is a cross-community bridge._
- **Are the 6 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 6 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Waiting`, `Failed`, `Cancelled` to the rest of the system?**
  _630 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `App` be split into smaller, more focused modules?**
  _Cohesion score 0.05170998632010944 - nodes in this community are weakly interconnected._
- **Why does `App` connect `App` to `mumina_bot_bridge.rs`, `hotkeys/linux.rs`, `desktop/src/chat.rs`, `capture/linux.rs`, `download.rs`, `ClientSnapshot`, `dpdfnet.rs`, `player.rs`, `draw/selection.rs`, `settings_ui.rs`, `PlayerShared`, `mumina-client-core/src/clipboard.rs`, `FilesUi`, `draw.rs`, `draw_game/engine.rs`, `mumina-video/src/lib.rs`, `ShareAudioCapture`, `music/window.rs`, `SharedFileView`, `share.rs`, `notify.rs`, `bot_panels.rs`, `connect.rs`, `src/window.rs`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._
- **Should `BotError` be split into smaller, more focused modules?**
  _Cohesion score 0.0546583850931677 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ChannelId` to `BotEvent`, `BotError`, `DrawOp`, `desktop/src/chat.rs`, `ClientSnapshot`, `ClientSession`, `dpdfnet.rs`, `bridge/mod.rs`, `VideoError`, `mumina_ffmpeg.cpp`, `mumina_media.cpp`, `mumina-video/src/lib.rs`, `media_output.rs`, `SessionId`, `server.rs`, `draw_input.rs`, `normalizer.rs`, `draw/window.rs`, `mumina-client-core/src/watch_party.rs`, `jpeg.rs`, `media.rs`, `draw.rs`, `draw_game/engine.rs`, `media_transfer.rs`, `blobs.rs`, `mumina-protocol/src/lib.rs`, `SharedFileView`, `sink.rs`, `store.rs`, `bot_panels.rs`, `mumina-bot/src/main.rs`?**
  _High betweenness centrality (0.047) - this node is a cross-community bridge._