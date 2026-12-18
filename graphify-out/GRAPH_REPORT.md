# Graph Report - Mumina  (2026-12-18)

## Corpus Check
- 328 files · ~375,029 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 145 file(s) not represented in the graph (top: .opus 74, .slint 53, (none) 4)
- WARNING: 145 of 654 files seen (22%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 7687 nodes · 20165 edges · 347 communities (216 shown, 131 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 998 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `448562c2`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- mumina-net/src/lib.rs
- format_cert_fingerprint
- AudioEngine
- desktop/src/chat.rs
- panel_publish.rs
- arc
- FilesUi
- ChatMessageDto
- share_audio/linux.rs
- src/controller.rs
- mumina-client-core/src/draw_game.rs
- screenshot.rs
- music/window.rs
- workers.rs
- mumina-protocol/src/lib.rs
- mumina-protocol/src/bot_panel.rs
- emoji.rs
- ServerError
- decode_loop
- share_audio_rx.rs
- FilesUi
- HotkeyBackendStatus
- instant
- AudioEngine
- write_cbor_frame
- server.rs
- ControlMessage
- mumina-net/src/lib.rs
- screen_share.rs
- bot.rs
- Origin
- hotkeys/linux.rs
- VideoCodec
- bot_panels.rs
- App
- instant
- MusicRequest
- models.rs
- media_player/mod.rs
- AtomicBool
- CachedTrack
- transfers.rs
- blobs.rs
- StreamKind
- ClientSession
- MusicRequest
- share.rs
- ffmpeg.rs
- ClientSession
- messages.rs
- BotError
- src/view.rs
- ClientController
- mumina-audio/src/lib.rs
- ServerError
- BotPanelResponse
- draw.rs
- BotEvent
- pixels.rs
- .render
- controller/connect.rs
- path
- stats.rs
- mumina-client-core/src/clipboard.rs
- mumina-client-core/src/lib.rs
- music/controller.rs
- screen_share.rs
- fuzzy.rs
- MusicSource
- deserialize
- media_player/mod.rs
- CachedTrack
- MusicRequest
- updater.rs
- share_audio/mod.rs
- CameraPreview
- AttachmentMetaDto
- ClientSnapshot
- PublicKeyBytes
- BotCommand
- AudioEngine
- attach.rs
- draw.rs
- PublicKeyBytes
- draw.rs
- mumina-protocol/src/lib.rs
- BotEvent
- thumb.rs
- workers.rs
- VideoError
- super
- super
- cues/mod.rs
- ServerState
- mumina_bot_bridge.rs
- pathbuf
- share.rs
- mentions.rs
- mumina-client-core/src/draw_game.rs
- mumina-racing/src/tests.rs
- MusicRequest
- cue_player.rs
- mumina-crypto/src/lib.rs
- emoji.rs
- BotCommand
- youtube_topic.rs
- ClientSession
- mixer.rs
- transfers.rs
- desktop/src/music/mod.rs
- Origin
- VideoError
- mumina-audio/src/lib.rs
- screenshot.rs
- android/mod.rs
- StereoResampler
- upload.rs
- share_audio/linux.rs
- desktop/src/music/mod.rs
- media_player/session.rs
- DecodedPixelFormat
- VideoSink
- ClientController
- mumina-net/src/lib.rs
- ShareAudioCapture
- VideoSink
- receive_drop
- android/mod.rs
- ModelRc
- ModelRc
- MusicSource
- workers.rs
- IdentityKeypair
- bot_e2e.rs
- emoji.rs
- settings_map.rs
- media_player/mod.rs
- mumina-client-core/src/lib.rs
- HotkeyBackendStatus
- mumina-bot/src/music/mod.rs
- share_audio/mod.rs
- MffEncoderConfig
- controller/racing/mod.rs
- collaboration/racing.rs
- server/video.rs
- VideoSink
- ServerConfig
- pathbuf
- music/controller.rs
- settings_ui.rs
- ClientSnapshot
- ProtocolError
- duration
- .social_db
- .social_db
- check_pinned_deps.py
- stats.rs
- receive_drop
- pixels.rs
- share_audio.rs
- camera.rs
- AppCapture
- mumina-client-core/src/lib.rs
- DecodedPixelFormat
- include
- protocol.rs
- fuzzy.rs
- SocialEvent
- GameEffect
- bridge/mod.rs
- files/window.rs
- BridgeCommand
- server/video.rs
- src/view.rs
- tests/media_playback.rs
- duration
- desktop/build.rs
- ClientController
- store/draw_word_lists.rs
- ClientController
- ClipboardAttachment
- ShareAudioRx
- trails.rs
- ControllerEvent
- WatchPartyRegistry
- playback.rs
- PasteMask
- ShareAudioCapture
- MediaPlayerInfo
- sink.rs
- thumbnails.rs
- super
- screen_sharing.rs
- thumb.rs
- VoiceFlags
- screen_sharing.rs
- duration
- music/download.rs
- App
- StreamKind
- wire
- CryptoError
- HistoryQuery
- store/tests.rs
- VideoError
- .bot_panel_request
- message_aead_round_trip_and_aad_binding
- thumbnails.rs
- geometry.rs
- PlatformError
- collaboration/draw_game.rs
- server/video.rs
- WatchPartyAction
- collision.rs
- bridge/mod.rs
- draw_mask.rs
- SocketAddr
- VideoPull
- tests/signature.rs
- PlayerShared
- mumina-server/src/main.rs
- MediaPlayerOptions
- Receiver
- video_emoji.rs
- next_event_matching
- Sha256
- Surface
- build-ffmpeg.sh
- build-appimage.sh
- handle_media_upload_chunked_stream
- .drop_party_player_outside

## God Nodes (most connected - your core abstractions)
1. `App` - 397 edges
2. `ClientError` - 260 edges
3. `SessionId` - 232 edges
4. `ChannelId` - 188 edges
5. `BotError` - 151 edges
6. `ServerError` - 123 edges
7. `ClientSession` - 104 edges
8. `ControlMessage` - 96 edges
9. `Bot` - 90 edges
10. `PublicKeyBytes` - 87 edges

## Surprising Connections (you probably didn't know these)
- `open()` --calls--> `north_pass()`  [INFERRED]
  apps/desktop/src/racing/mod.rs → crates/mumina-racing/src/track.rs
- `open()` --calls--> `pine_bay()`  [INFERRED]
  apps/desktop/src/racing/mod.rs → crates/mumina-racing/src/track.rs
- `project()` --calls--> `elevation()`  [INFERRED]
  apps/desktop/src/racing/render.rs → crates/mumina-racing/src/track.rs
- `circuit()` --calls--> `cell()`  [INFERRED]
  apps/desktop/src/racing/render.rs → crates/mumina-racing/src/track.rs
- `circuit()` --calls--> `grid()`  [INFERRED]
  apps/desktop/src/racing/render.rs → crates/mumina-racing/src/track.rs

## Import Cycles
- 1-file cycle: `crates/mumina-server/src/store/video_emoji.rs -> crates/mumina-server/src/store/video_emoji.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session/types.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/video.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/voice.rs -> crates/mumina-protocol/src/lib.rs`

## Communities (347 total, 131 thin omitted)

### Community 0 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (21): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+13 more)

### Community 1 - "format_cert_fingerprint"
Cohesion: 0.07
Nodes (50): OpusConfig, PASSWORD, SharedFilesView, DrawGameView, ConnectParams, admin_moderation_mute_move_and_kick(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching() (+42 more)

### Community 2 - "AudioEngine"
Cohesion: 0.05
Nodes (59): ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelCreated, ChannelDeleted, ChannelsReordered, ChannelUpdated (+51 more)

### Community 3 - "desktop/src/chat.rs"
Cohesion: 0.05
Nodes (54): cancel_edit(), ChannelLog, ChatState, ensure_typing_expiry_timer(), fetch_page(), GROUP_MS, latest(), newer() (+46 more)

### Community 4 - "panel_publish.rs"
Cohesion: 0.04
Nodes (30): ChatHistoryPageView, SavedMediaInfo, ClientController, ClientController, ClientController, ClientError, Audio, AuthRejected (+22 more)

### Community 5 - "arc"
Cohesion: 0.04
Nodes (47): to_chat_message_view(), ClientController, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs() (+39 more)

### Community 6 - "FilesUi"
Cohesion: 0.08
Nodes (35): ChatMessageDto, ChatPost, EMOJI_SIDE, EmojiSummary, HistoryQuery, After, Around, Before (+27 more)

### Community 7 - "ChatMessageDto"
Cohesion: 0.07
Nodes (17): After, MusicWin, ImportRun, MusicWin, MusicWin, MusicWin, looks_like_link(), MusicWin (+9 more)

### Community 8 - "share_audio/linux.rs"
Cohesion: 0.04
Nodes (61): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+53 more)

### Community 9 - "src/controller.rs"
Cohesion: 0.06
Nodes (25): sqlite_err(), AsyncMusicCache, clean_playlist_name(), create_library_tables(), history_is_newest_first_and_bounded(), HistoryRow, LIBRARY_COLUMNS, library_fuzzy_search_includes_uncached_playlist_items() (+17 more)

### Community 10 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.05
Nodes (39): configure_portal_output(), extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors() (+31 more)

### Community 11 - "screenshot.rs"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 12 - "music/window.rs"
Cohesion: 0.09
Nodes (32): MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now, Pause (+24 more)

### Community 13 - "workers.rs"
Cohesion: 0.06
Nodes (35): AudioCueHandle, AudioEngineConfig, DenoiserEngineConfig, PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender (+27 more)

### Community 14 - "mumina-protocol/src/lib.rs"
Cohesion: 0.06
Nodes (26): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), soft_limit_sample(), soft_limit_stereo() (+18 more)

### Community 15 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.09
Nodes (18): measure_track_loudness_db(), cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CachedTrack, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns() (+10 more)

### Community 16 - "emoji.rs"
Cohesion: 0.07
Nodes (39): LiveAudioParams, live_params_from_settings(), after_model_installed(), ClientController, install_selected(), model_settings_changed(), run_model_auto_install(), set_install_state() (+31 more)

### Community 17 - "ServerError"
Cohesion: 0.08
Nodes (21): normalize_chunk_size_clamps_and_aligns(), normalize_transfer_chunk_bytes(), AEAD_BLOCK_CIPHERTEXT_LEN, BlobRecord, cleanup_blob_if_unreferenced(), commit_new_blob_and_attachment(), find_existing_blob(), has_column() (+13 more)

### Community 18 - "decode_loop"
Cohesion: 0.22
Nodes (10): apply_command(), AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio(), PlaybackClock, PlayerState (+2 more)

### Community 19 - "share_audio_rx.rs"
Cohesion: 0.07
Nodes (24): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+16 more)

### Community 20 - "FilesUi"
Cohesion: 0.06
Nodes (53): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+45 more)

### Community 21 - "HotkeyBackendStatus"
Cohesion: 0.10
Nodes (12): RateLimiter, read_exact_throttled(), SpeedMeter, TransferControl, TransferObserver, TransferPhase, Deduplicated, Downloading (+4 more)

### Community 22 - "instant"
Cohesion: 0.06
Nodes (19): ShareAudioCapture, ActiveLocalShare, ClientController, Camera, list(), open(), pipeline_delivers_rgb_and_stops(), list_screen_sources() (+11 more)

### Community 23 - "AudioEngine"
Cohesion: 0.06
Nodes (40): ROW_PX, attach(), channel_name(), detach(), empty_text(), GEN_HISTORY, GEN_ITEMS, GEN_LIBRARY (+32 more)

### Community 24 - "write_cbor_frame"
Cohesion: 0.07
Nodes (22): ClientSession, bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), recv_voice_datagram(), send_voice_datagram() (+14 more)

### Community 25 - "server.rs"
Cohesion: 0.07
Nodes (10): handle_word_lists_stream(), word_list_error(), answer(), handle_files_stream(), Lobby, Snapshot, handle_connection(), reject_auth() (+2 more)

### Community 26 - "ControlMessage"
Cohesion: 0.10
Nodes (15): BotPanels, Failed, IncomingPanelRequest, Inner, live(), LivePanel, lock(), on_frame() (+7 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 28 - "screen_share.rs"
Cohesion: 0.05
Nodes (31): PALETTE, W, attach(), back(), detach(), invite(), leave(), mark_invited() (+23 more)

### Community 29 - "bot.rs"
Cohesion: 0.04
Nodes (45): cue_for_id(), wire(), SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend (+37 more)

### Community 30 - "Origin"
Cohesion: 0.27
Nodes (3): MusicBotEngine, Origin, Panel

### Community 31 - "hotkeys/linux.rs"
Cohesion: 0.12
Nodes (9): duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), titles() (+1 more)

### Community 32 - "VideoCodec"
Cohesion: 0.08
Nodes (22): frame_loop(), spawn_rgba_watch(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_decoded(), frame(), FULL_IMAGE_H (+14 more)

### Community 33 - "bot_panels.rs"
Cohesion: 0.06
Nodes (48): apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS (+40 more)

### Community 35 - "instant"
Cohesion: 0.09
Nodes (34): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+26 more)

### Community 36 - "MusicRequest"
Cohesion: 0.05
Nodes (69): ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name(), GEN_ARTIST (+61 more)

### Community 37 - "models.rs"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+13 more)

### Community 38 - "media_player/mod.rs"
Cohesion: 0.15
Nodes (5): MAX_MEDIA_PLAYERS, MediaPlayerHub, PlayerEntry, poisoned(), unknown()

### Community 39 - "AtomicBool"
Cohesion: 0.10
Nodes (30): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase() (+22 more)

### Community 40 - "CachedTrack"
Cohesion: 0.08
Nodes (47): to_view(), a_full_listing_page_fits_in_one_frame(), can_manage_shared_file(), FILES_LIST_PAGE, FilesFrame, AddToLibrary, Done, Error (+39 more)

### Community 41 - "transfers.rs"
Cohesion: 0.06
Nodes (33): MAX_VIDEO_FRAME_BYTES, MAX_VIDEO_TILES, PROTOCOL_VERSION, ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload (+25 more)

### Community 42 - "blobs.rs"
Cohesion: 0.05
Nodes (15): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+7 more)

### Community 43 - "StreamKind"
Cohesion: 0.07
Nodes (36): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, MAX_OP_POINTS, SUB, WHITE (+28 more)

### Community 44 - "ClientSession"
Cohesion: 0.07
Nodes (25): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+17 more)

### Community 45 - "MusicRequest"
Cohesion: 0.05
Nodes (53): BRAKE, Event, Circuit, Error, Update, GAS, Gate, HEIGHT (+45 more)

### Community 46 - "share.rs"
Cohesion: 0.09
Nodes (30): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+22 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.09
Nodes (40): attach_path(), attachment_at(), download_decoded(), find_attachment_by_id(), FULL_H, FULL_W, install(), load_thumb() (+32 more)

### Community 48 - "ClientSession"
Cohesion: 0.03
Nodes (42): ClientSession, PendingEditHistoryMap, PendingHistoryMap, PendingPosts, ReceivedVideoFrame, SessionEvent, AvatarChanged, ChannelCreated (+34 more)

### Community 49 - "messages.rs"
Cohesion: 0.07
Nodes (20): init_data_dir(), load_cert_and_key(), ServerError, Crypto, InvalidConfig, Io, Net, Protocol (+12 more)

### Community 50 - "BotError"
Cohesion: 0.12
Nodes (11): BotError, Audio, Config, Crypto, FingerprintMismatch, Io, NotInChannel, Rejected (+3 more)

### Community 51 - "src/view.rs"
Cohesion: 0.10
Nodes (28): clock(), close_all(), close_player(), control(), install(), join_party(), leave_party(), MediaUi (+20 more)

### Community 52 - "ClientController"
Cohesion: 0.11
Nodes (9): audio_config(), ClientController, ClientController, ClientSnapshot, ConnectRequest, ConnectResult, Connected, TofuMismatch (+1 more)

### Community 53 - "mumina-audio/src/lib.rs"
Cohesion: 0.07
Nodes (27): AudioDeviceInfo, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), DEFAULT_DPDFNET_MODEL, dpdfnet_real_model_denoises_and_resets_cleanly() (+19 more)

### Community 54 - "ServerError"
Cohesion: 0.13
Nodes (12): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+4 more)

### Community 55 - "BotPanelResponse"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 56 - "draw.rs"
Cohesion: 0.10
Nodes (31): on_intent(), open_with_address(), drop_files(), ensure_unzoomed(), GetCursorPos(), hwnd(), in_ptt_channel(), install() (+23 more)

### Community 57 - "BotEvent"
Cohesion: 0.07
Nodes (14): connect_one(), CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, VoiceChunk, BotAudioMode, MusicStereo, VoiceMono, BotConfig (+6 more)

### Community 58 - "pixels.rs"
Cohesion: 0.07
Nodes (36): encoder_config_from_settings(), SharePipelineParams, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+28 more)

### Community 59 - ".render"
Cohesion: 0.14
Nodes (5): FilesUi, FilesUi, open(), save(), server_key()

### Community 60 - "controller/connect.rs"
Cohesion: 0.09
Nodes (28): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+20 more)

### Community 61 - "path"
Cohesion: 0.09
Nodes (15): AudioDeviceInventory, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing, list_audio_devices(), DiagnosticBundle (+7 more)

### Community 62 - "stats.rs"
Cohesion: 0.13
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.09
Nodes (39): choose(), History, history_groups_typing(), range_toggle_and_reverse(), sync_models(), ARCHIVE, AUDIO, CATEGORIES (+31 more)

### Community 64 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (40): DrawTurnEndReason, AllGuessed, DrawerLeft, Skipped, TimeUp, DrawTurnScore, MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS (+32 more)

### Community 65 - "music/controller.rs"
Cohesion: 0.11
Nodes (13): MUSIC_HELP_TEXT, QUEUE_PAGE_SIZE, MusicBotCore, MusicBotEngine, MusicEngineConfig, Chat, PlaybackState, PlaybackStatus (+5 more)

### Community 66 - "screen_share.rs"
Cohesion: 0.09
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+27 more)

### Community 67 - "fuzzy.rs"
Cohesion: 0.10
Nodes (19): DrawUi, label(), models(), wire(), WordLists, ClientController, DrawWordListDraft, DrawWordListRequest (+11 more)

### Community 68 - "MusicSource"
Cohesion: 0.10
Nodes (32): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+24 more)

### Community 69 - "deserialize"
Cohesion: 0.10
Nodes (25): BotPanelFrame, Error, Incoming, Publish, Removed, Reply, Request, Respond (+17 more)

### Community 70 - "media_player/mod.rs"
Cohesion: 0.08
Nodes (20): CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS, on_chat_message(), preview_formats_text_attachments_and_truncates(), send_dbus_notification(), send_os_notification(), truncate_chars() (+12 more)

### Community 71 - "CachedTrack"
Cohesion: 0.08
Nodes (42): status_code(), CacheStats, MAX_QUEUE, only_real_changes_and_seeks_republish(), panel(), playlist_links_are_told_apart_from_songs_in_a_playlist(), artist(), build_panel() (+34 more)

### Community 72 - "MusicRequest"
Cohesion: 0.13
Nodes (5): DrawGame, Effects, Player, remaining_ms(), WordPick

### Community 73 - "updater.rs"
Cohesion: 0.12
Nodes (8): DrawUi, DrawUi, HIGHLIGHT, HIGHLIGHT_ALPHA, highlight(), image(), lasso_commands(), lasso_loop_closes_and_highlight_follows_the_mask()

### Community 74 - "share_audio/mod.rs"
Cohesion: 0.09
Nodes (19): AUDIO_QUEUE_PACKETS, MAX_BACKLOG_SAMPLES, blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame (+11 more)

### Community 75 - "CameraPreview"
Cohesion: 0.10
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 76 - "AttachmentMetaDto"
Cohesion: 0.07
Nodes (38): DownloadedMedia, Seek, download_bytes_chunked(), download_to_path_chunked(), read_exact_from_recv(), MAX_RESUME_ATTEMPTS, UploadOutcome, hash_file_with_progress() (+30 more)

### Community 78 - "PublicKeyBytes"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 79 - "BotCommand"
Cohesion: 0.10
Nodes (27): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+19 more)

### Community 81 - "attach.rs"
Cohesion: 0.14
Nodes (19): PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, MediaPlayerCommand, Pause, Play, SetVolume (+11 more)

### Community 82 - "draw.rs"
Cohesion: 0.06
Nodes (34): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, MAX_DIAMETER_PX, sanitize_op(), age_phase(), canvas_follows_turns_and_view_ages_timers() (+26 more)

### Community 83 - "PublicKeyBytes"
Cohesion: 0.13
Nodes (34): Client, album_lockup(), ALBUM_PLAYLIST_PREFIX, album_url(), BROWSER_USER_AGENT, collect_albums(), collect_continuation_tokens(), collect_named() (+26 more)

### Community 84 - "draw.rs"
Cohesion: 0.24
Nodes (18): different_crews_service_cars_in_parallel_and_one_crew_cannot_double_book(), full_grid_and_host_transfer(), starting_surfaces_and_clearance_for_both_circuits(), cell(), distance(), elevation(), forest(), gate() (+10 more)

### Community 85 - "mumina-protocol/src/lib.rs"
Cohesion: 0.08
Nodes (24): ChatFrame, AvatarChanged, Committed, CreateVideoEmoji, DeleteMessage, EditHistory, EditMessage, Error (+16 more)

### Community 86 - "BotEvent"
Cohesion: 0.10
Nodes (21): Cli, main(), pick_channel(), run_session(), BotEvent, ChannelsChanged, Chat, ChatDeleted (+13 more)

### Community 87 - "thumb.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 88 - "workers.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 89 - "VideoError"
Cohesion: 0.17
Nodes (15): body(), Canvas, car(), circuit(), PAD, pick(), preview(), project() (+7 more)

### Community 90 - "super"
Cohesion: 0.07
Nodes (17): budget_and_server_isolation(), location(), MAX_BYTES, preview(), trim(), SharedFilesHandle, ClientController, DiagnosticBundleInfo (+9 more)

### Community 91 - "super"
Cohesion: 0.10
Nodes (10): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+2 more)

### Community 92 - "cues/mod.rs"
Cohesion: 0.07
Nodes (26): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+18 more)

### Community 93 - "ServerState"
Cohesion: 0.12
Nodes (13): ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 94 - "mumina_bot_bridge.rs"
Cohesion: 0.10
Nodes (10): Action, Clear, Fill, Paste, Stroke, DrawingSurface, js_round(), DrawingSurface (+2 more)

### Community 95 - "pathbuf"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 96 - "share.rs"
Cohesion: 0.10
Nodes (18): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+10 more)

### Community 97 - "mentions.rs"
Cohesion: 0.10
Nodes (30): on_snapshot(), apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release() (+22 more)

### Community 98 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.10
Nodes (14): Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, receive_drop() (+6 more)

### Community 99 - "mumina-racing/src/tests.rs"
Cohesion: 0.08
Nodes (27): drive(), DT, GRAVITY, handling(), road(), traction(), Motion, new_car() (+19 more)

### Community 100 - "MusicRequest"
Cohesion: 0.06
Nodes (31): MusicRequest, AddToPlaylist, ChannelReleases, ClearQueue, CreatePlaylist, CreatePlaylistFromLink, DeletePlaylist, Enqueue (+23 more)

### Community 101 - "cue_player.rs"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 102 - "mumina-crypto/src/lib.rs"
Cohesion: 0.05
Nodes (38): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+30 more)

### Community 103 - "emoji.rs"
Cohesion: 0.13
Nodes (17): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, android_system_roots(), install_from_file_rejects_wrong_bundled_weights() (+9 more)

### Community 104 - "BotCommand"
Cohesion: 0.14
Nodes (24): ART_PX, back(), bar_request(), close(), install(), Local, MusicUi, on_changed() (+16 more)

### Community 105 - "youtube_topic.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 106 - "ClientSession"
Cohesion: 0.15
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 107 - "mixer.rs"
Cohesion: 0.12
Nodes (14): DecodedFrame, DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED (+6 more)

### Community 108 - "transfers.rs"
Cohesion: 0.16
Nodes (21): channels_are_bound_and_controls_independent(), command(), display(), download(), enqueue(), Item, Job, Download (+13 more)

### Community 109 - "desktop/src/music/mod.rs"
Cohesion: 0.10
Nodes (31): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+23 more)

### Community 110 - "Origin"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 111 - "VideoError"
Cohesion: 0.05
Nodes (28): Camera, deliver(), list(), mum_camera_list(), mum_camera_run(), open(), Worker, H264EncoderConfig (+20 more)

### Community 112 - "mumina-audio/src/lib.rs"
Cohesion: 0.14
Nodes (14): BRIDGE, CameraBridge, compose(), compose_draws_both_feeds(), convert(), DUAL, dual_layout_follows_display_rotation(), install() (+6 more)

### Community 113 - "screenshot.rs"
Cohesion: 0.18
Nodes (6): MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), Thumbs

### Community 114 - "android/mod.rs"
Cohesion: 0.17
Nodes (8): BoxFuture, ResolvedChannel, DownloadedMedia, MediaResolver, ResolvedPlaylist, ResolvedTrack, MockResolver, synthetic_cover_jpeg()

### Community 115 - "StereoResampler"
Cohesion: 0.12
Nodes (13): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono() (+5 more)

### Community 116 - "upload.rs"
Cohesion: 0.12
Nodes (9): android_system_roots(), DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version() (+1 more)

### Community 117 - "share_audio/linux.rs"
Cohesion: 0.10
Nodes (10): attribute(), capture(), Devices, com, count, items, mf, mum_camera_list() (+2 more)

### Community 118 - "desktop/src/music/mod.rs"
Cohesion: 0.16
Nodes (15): MusicBotEngine, done(), failed(), plural(), MusicBotEngine, MusicBotEngine, read_song_chunk(), song_chunks_cover_the_file_exactly() (+7 more)

### Community 119 - "media_player/session.rs"
Cohesion: 0.15
Nodes (15): MediaPlayerInfo, MediaPlayerOptions, ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES (+7 more)

### Community 120 - "DecodedPixelFormat"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 121 - "VideoSink"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 122 - "ClientController"
Cohesion: 0.15
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 123 - "mumina-net/src/lib.rs"
Cohesion: 0.16
Nodes (6): STREAM_BLOCK_BYTES, STREAM_CACHE_BLOCKS, open_chunked_download_stream(), read_range_chunks(), RemoteMediaReader, RemoteReaderInit

### Community 124 - "ShareAudioCapture"
Cohesion: 0.11
Nodes (22): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+14 more)

### Community 125 - "VideoSink"
Cohesion: 0.33
Nodes (13): mumina-android, mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net (+5 more)

### Community 127 - "android/mod.rs"
Cohesion: 0.05
Nodes (39): Bridge, parse_lenses(), call_string(), call_void(), call_with_bool_string(), call_with_string(), call_with_strings(), HANDLES (+31 more)

### Community 128 - "ModelRc"
Cohesion: 0.16
Nodes (7): Catalog, EmojiEntry, ensure_anim_timer(), filter_items(), tick_chat_rows(), tick_emoji_model(), Reaction

### Community 129 - "ModelRc"
Cohesion: 0.14
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 130 - "MusicSource"
Cohesion: 0.15
Nodes (7): Bundle, .ALL, Bot, Server, bundle_relative(), extract(), bad_versions_round_trip_and_cap()

### Community 131 - "workers.rs"
Cohesion: 0.10
Nodes (6): Callback, ended, ready, refs, sample, STDMETHODCALLTYPE

### Community 132 - "IdentityKeypair"
Cohesion: 0.08
Nodes (23): default-days, semver-major-days, semver-minor-days, semver-patch-days, patterns, github-actions, rust-minor-and-patch, slint (+15 more)

### Community 133 - "bot_e2e.rs"
Cohesion: 0.14
Nodes (24): package-server-linux, steps, steps, if, name, runs-on, steps, steps (+16 more)

### Community 134 - "emoji.rs"
Cohesion: 0.19
Nodes (17): change(), decode_frame(), emoji_cache_dir(), emoji_cache_path(), encode_png(), insert_emoji(), install(), load_cached_emoji() (+9 more)

### Community 135 - "settings_map.rs"
Cohesion: 0.18
Nodes (20): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+12 more)

### Community 136 - "media_player/mod.rs"
Cohesion: 0.20
Nodes (7): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 137 - "mumina-client-core/src/lib.rs"
Cohesion: 0.05
Nodes (33): BotPanelsStatus, Loading, Ready, PANEL_REQUEST_TIMEOUT, PANEL_SLOW_REQUEST_TIMEOUT, SavedBotSong, SONG_DOWNLOAD_CANCELLED, SongFileInfo (+25 more)

### Community 138 - "HotkeyBackendStatus"
Cohesion: 0.24
Nodes (5): ClientController, decode_track(), Draft, two_click_gate_is_one_edit_and_can_be_erased_in_the_middle(), v72_circuit_loads_as_lines_and_unrotated_props()

### Community 139 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.16
Nodes (5): chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub

### Community 140 - "share_audio/mod.rs"
Cohesion: 0.08
Nodes (26): list_share_audio_apps(), open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, share_audio_support() (+18 more)

### Community 141 - "MffEncoderConfig"
Cohesion: 0.20
Nodes (4): poll_readable(), read_with_timeout(), Reader, WaylandClipboard

### Community 142 - "controller/racing/mod.rs"
Cohesion: 0.07
Nodes (13): color(), COLORS, Game, open(), time(), at_height(), Driver, Mode (+5 more)

### Community 143 - "collaboration/racing.rs"
Cohesion: 0.10
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 144 - "server/video.rs"
Cohesion: 0.15
Nodes (9): read_video_frame(), deliver(), broadcast_control(), handle_control_message(), handle_video_track_stream(), is_video_restart(), run_watcher_video_writer(), spawn_watcher_stream() (+1 more)

### Community 145 - "VideoSink"
Cohesion: 0.27
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 146 - "ServerConfig"
Cohesion: 0.09
Nodes (21): name, runs-on, steps, jobs, cargo-audit, name, on, pull_request (+13 more)

### Community 148 - "music/controller.rs"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 149 - "settings_ui.rs"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 150 - "ClientSnapshot"
Cohesion: 0.22
Nodes (7): find_downloaded_thumbnail(), validate_media_url(), YtDlpConfig, YtDlpResolver, releases_of(), topic_channel_lists_albums_beyond_the_home_shelf(), topic_channel_lists_its_albums()

### Community 151 - "ProtocolError"
Cohesion: 0.21
Nodes (19): builds_channel_search_and_releases_urls(), clean_channel_name(), collect_release_entries(), json_entry_to_channel(), json_entry_to_release(), normalize_youtube_url(), parse_channel_releases_json(), parse_channel_search_json() (+11 more)

### Community 152 - "duration"
Cohesion: 0.11
Nodes (4): BytesVisitor, deserialize(), Item, serialize()

### Community 153 - ".social_db"
Cohesion: 0.19
Nodes (9): ChannelReadState, emoji_hash(), fake_png(), identity_mentions_receipts_and_custom_reaction_permissions(), is_valid_image_frame(), read_state_for_channel(), ServerStore, references_require_live_messages_in_the_same_channel() (+1 more)

### Community 154 - ".social_db"
Cohesion: 0.18
Nodes (18): UiState, an_empty_query_lists_everyone_up_to_the_limit(), cand(), Candidate, gather(), insert(), install(), MAX_QUERY_CHARS (+10 more)

### Community 155 - "check_pinned_deps.py"
Cohesion: 0.20
Nodes (15): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, display_fingerprint(), fingerprint_wrapping_preserves_all_digits() (+7 more)

### Community 156 - "stats.rs"
Cohesion: 0.21
Nodes (10): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+2 more)

### Community 157 - "receive_drop"
Cohesion: 0.18
Nodes (18): escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len(), links_become_markdown_links() (+10 more)

### Community 158 - "pixels.rs"
Cohesion: 0.13
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 159 - "share_audio.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 160 - "camera.rs"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 161 - "AppCapture"
Cohesion: 0.15
Nodes (13): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+5 more)

### Community 163 - "mumina-client-core/src/lib.rs"
Cohesion: 0.15
Nodes (23): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+15 more)

### Community 164 - "DecodedPixelFormat"
Cohesion: 0.12
Nodes (9): ClientController, MediaFrame, MediaFramePull, Empty, Frame, Gone, DecodedPixelFormat, I420 (+1 more)

### Community 165 - "include"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 167 - "fuzzy.rs"
Cohesion: 0.27
Nodes (7): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size()

### Community 168 - "SocialEvent"
Cohesion: 0.16
Nodes (10): SocialEvent, Emoji, EmojiCatalog, Reactions, ReadState, Typing, broadcast_chat(), handle_chat_stream() (+2 more)

### Community 170 - "bridge/mod.rs"
Cohesion: 0.21
Nodes (10): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, ready_event(), run_bridge(), serve() (+2 more)

### Community 171 - "files/window.rs"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 172 - "BridgeCommand"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 173 - "server/video.rs"
Cohesion: 0.15
Nodes (13): BridgeEvent, Channels, Chat, ConnectFailed, Disconnected, Error, PeerJoined, PeerLeft (+5 more)

### Community 174 - "src/view.rs"
Cohesion: 0.08
Nodes (31): format_time(), install(), label(), open_edit_history(), read_image(), take_reply(), apply_quality(), codec_text() (+23 more)

### Community 175 - "tests/media_playback.rs"
Cohesion: 0.27
Nodes (14): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+6 more)

### Community 176 - "duration"
Cohesion: 0.23
Nodes (5): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, temp_dir(), tone()

### Community 177 - "desktop/build.rs"
Cohesion: 0.26
Nodes (12): json_entry_to_track(), parse_playlist_json(), parse_search_results_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json(), pick_thumbnail_url(), ReleaseSource, TopicHomePage (+4 more)

### Community 178 - "ClientController"
Cohesion: 0.12
Nodes (16): ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN (+8 more)

### Community 179 - "store/draw_word_lists.rs"
Cohesion: 0.26
Nodes (11): catalog(), check_version(), database_unavailable(), editable_list(), label(), MAX_LISTS, migrate(), save() (+3 more)

### Community 180 - "ClientController"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 181 - "ClipboardAttachment"
Cohesion: 0.14
Nodes (13): Result, UpdateError, Bundle, Failed, Http, Io, Manifest, Signature (+5 more)

### Community 183 - "trails.rs"
Cohesion: 0.18
Nodes (7): ink(), loose_tracks_rubber_and_gaps_in_flight(), ROWS, SCALE, STRIDE, tire(), Trails

### Community 185 - "WatchPartyRegistry"
Cohesion: 0.17
Nodes (5): LiveWatchParty, party(), registry_ignores_stale_revisions_and_backdates_by_half_rtt(), WatchPartyRegistry, WatchPartyView

### Community 186 - "playback.rs"
Cohesion: 0.24
Nodes (6): entry_from_cached(), entry_from_resolved(), is_slow(), MAX_CONSECUTIVE_ERRORS, MusicBotEngine, ResolvedLinkPlaylist

### Community 187 - "PasteMask"
Cohesion: 0.21
Nodes (6): VERSION_FILE, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 188 - "ShareAudioCapture"
Cohesion: 0.16
Nodes (14): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+6 more)

### Community 189 - "MediaPlayerInfo"
Cohesion: 0.18
Nodes (8): BRIDGE_PROTOCOL_VERSION, BridgeAttachment, BridgePeer, decode_pcm_s16le_b64(), encode_pcm_s16le_b64(), pcm_decode_rejects_bad_input(), pcm_encode_clips_out_of_range_samples(), pcm_roundtrip_is_exact_for_16_bit_values()

### Community 191 - "thumbnails.rs"
Cohesion: 0.22
Nodes (9): generate(), MAX_CACHED, MAX_SOURCE_BYTES, migrate(), REQUEST_TIMEOUT, ServerStore, ThumbnailCache, thumbnails_survive_restarts_encrypted_and_cascade_with_attachments() (+1 more)

### Community 192 - "super"
Cohesion: 0.24
Nodes (9): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), fuzzy_score_song(), is_word_boundary(), match_token() (+1 more)

### Community 193 - "screen_sharing.rs"
Cohesion: 0.22
Nodes (10): execute(), run_ordered_commands(), BridgeCommand, JoinChannel, Quit, SendFile, SendMessage, SetVoiceState (+2 more)

### Community 194 - "thumb.rs"
Cohesion: 0.20
Nodes (9): decode_and_scale_to_jpeg(), fetch_preview_thumbnail(), MAX_PASSTHROUGH_BYTES, MAX_PREVIEW_DOWNLOAD_BYTES, MAX_PREVIEW_ENTRIES, MAX_THUMBNAIL_PX, PREVIEW_FETCH_TIMEOUT, scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists() (+1 more)

### Community 195 - "VoiceFlags"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, steps (+4 more)

### Community 196 - "screen_sharing.rs"
Cohesion: 0.27
Nodes (9): connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available(), h264_two_presenters_native_decode_and_encoded_watchers(), pull_encoded(), start_server(), temp_dir(), TestServer (+1 more)

### Community 197 - "duration"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 198 - "music/download.rs"
Cohesion: 0.18
Nodes (11): jobs, package-android, package-bot-linux, verify, name, runs-on, if, name (+3 more)

### Community 199 - "App"
Cohesion: 0.06
Nodes (40): App, install(), on_event(), start_event_pump(), Delivery, install(), Outgoing, prepare() (+32 more)

### Community 200 - "StreamKind"
Cohesion: 0.14
Nodes (12): UnknownStreamKind, StreamKind, BotPanel, Chat, Control, DrawWordLists, Files, MediaDownloadChunked (+4 more)

### Community 201 - "wire"
Cohesion: 0.11
Nodes (12): Game, refresh_library(), wire(), Tool, Erase, Gate, Lower, Paint (+4 more)

### Community 202 - "CryptoError"
Cohesion: 0.36
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 203 - "HistoryQuery"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 204 - "store/tests.rs"
Cohesion: 0.38
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 205 - "VideoError"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 206 - ".bot_panel_request"
Cohesion: 0.22
Nodes (8): name, on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 207 - "message_aead_round_trip_and_aad_binding"
Cohesion: 0.39
Nodes (7): cut_rotate_and_resize_are_one_replayable_action(), magic_lasso_picks_only_the_drawing_it_loops_around(), paste_copies_pixels_undoes_and_replays(), replay_reproduces_identical_pixels(), stroke(), strokes_fill_and_undo_follow_protocol_rules(), transparent_paste_leaves_out_the_white_background()

### Community 208 - "thumbnails.rs"
Cohesion: 0.39
Nodes (3): embed_one!, embed_two!, SoundCue

### Community 209 - "geometry.rs"
Cohesion: 0.25
Nodes (10): bridge_axes(), bridge_lift(), crosses(), deck(), fits(), gate_distance(), gates_overlap(), HALF_SPAN (+2 more)

### Community 210 - "PlatformError"
Cohesion: 0.57
Nodes (7): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), changing_models_during_install_checks_the_latest_selection(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 211 - "collaboration/draw_game.rs"
Cohesion: 0.25
Nodes (8): MfmItem, audio, audio_frames, height, pts_ms, video, video_len, width

### Community 212 - "server/video.rs"
Cohesion: 0.43
Nodes (4): resource_dirs(), run(), run_android(), run_client()

### Community 213 - "WatchPartyAction"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

### Community 214 - "collision.rs"
Cohesion: 0.30
Nodes (8): Car, normal(), pair(), resolve(), scenery(), AXLE_OFFSET, axles(), CAR_RADIUS

### Community 215 - "bridge/mod.rs"
Cohesion: 0.22
Nodes (5): chat_event(), COMMAND_QUEUE, EVENT_QUEUE, map_event(), BridgeChannel

### Community 216 - "draw_mask.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 217 - "SocketAddr"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 218 - "VideoPull"
Cohesion: 0.27
Nodes (8): VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode, Decoded, Encoded

### Community 219 - "tests/signature.rs"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 221 - "mumina-server/src/main.rs"
Cohesion: 0.22
Nodes (5): Cli, Command, HashPassword, Init, Run

### Community 222 - "MediaPlayerOptions"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 223 - "Receiver"
Cohesion: 0.50
Nodes (4): ANDROID_NDK, ANDROID_NDK_ROOT, build_opus(), build-apk.sh script

### Community 224 - "video_emoji.rs"
Cohesion: 0.31
Nodes (7): CONVERT_TIMEOUT, MAX_VIDEO_EMOJI_SOURCE_BYTES, probe_duration_secs(), ServerStore, split_mjpeg_frames(), splits_concatenated_mjpeg_frames(), transcode_video_emoji()

### Community 225 - "next_event_matching"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 226 - "Sha256"
Cohesion: 0.39
Nodes (5): channel_crud_and_persistence(), media_streaming_encryption_tamper_detection_and_quota(), message_crud_pagination_and_encryption_at_rest(), resume_and_dedup_publish_only_on_commit(), temp_dir()

### Community 344 - "handle_media_upload_chunked_stream"
Cohesion: 0.38
Nodes (3): handle_media_download_chunked_stream(), handle_media_upload_chunked_stream(), read_exact_chunk()

## Knowledge Gaps
- **788 isolated node(s):** `Raise`, `Lower`, `Place`, `Gate`, `Start` (+783 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2326 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **131 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `AudioEngine` to `panel_publish.rs`, `arc`, `mumina-client-core/src/lib.rs`, `mumina-bot/src/music/mod.rs`, `share_audio/mod.rs`, `workers.rs`, `mumina-protocol/src/lib.rs`, `controller/racing/mod.rs`, `emoji.rs`, `VideoSink`, `server/video.rs`, `share_audio_rx.rs`, `instant`, `server.rs`, `ControlMessage`, `MusicRequest`, `transfers.rs`, `bridge/mod.rs`, `StreamKind`, `server/video.rs`, `MusicRequest`, `share.rs`, `ClientSession`, `ClientController`, `BotEvent`, `pixels.rs`, `WatchPartyRegistry`, `MediaPlayerInfo`, `mumina-client-core/src/lib.rs`, `deserialize`, `MusicRequest`, `share_audio/mod.rs`, `AudioEngine`, `attach.rs`, `draw.rs`, `BotEvent`, `bridge/mod.rs`, `thumb.rs`, `collision.rs`, `VideoPull`, `cues/mod.rs`, `ServerState`, `mumina-racing/src/tests.rs`, `BotCommand`, `mixer.rs`, `Origin`, `ShareAudioCapture`?**
  _High betweenness centrality (0.084) - this node is a cross-community bridge._
- **Are the 55 inferred relationships involving `App` (e.g. with `DrawUi` and `MusicUi`) actually correct?**
  _`App` has 55 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Raise`, `Lower`, `Place` to the rest of the system?**
  _788 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `mumina-net/src/lib.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06262626262626263 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `panel_publish.rs` to `arc`, `mumina-client-core/src/lib.rs`, `share_audio/mod.rs`, `controller/racing/mod.rs`, `emoji.rs`, `share_audio_rx.rs`, `HotkeyBackendStatus`, `instant`, `write_cbor_frame`, `ControlMessage`, `camera.rs`, `DecodedPixelFormat`, `media_player/mod.rs`, `share.rs`, `ClientSession`, `ClientController`, `mumina-audio/src/lib.rs`, `ServerError`, `pixels.rs`, `path`, `sink.rs`, `fuzzy.rs`, `wire`, `AttachmentMetaDto`, `attach.rs`, `super`, `emoji.rs`, `media_player/session.rs`, `mumina-net/src/lib.rs`?**
  _High betweenness centrality (0.057) - this node is a cross-community bridge._
- **Should `format_cert_fingerprint` be split into smaller, more focused modules?**
  _Cohesion score 0.06521739130434782 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `panel_publish.rs` to `AudioEngine`, `desktop/src/chat.rs`, `arc`, `FilesUi`, `mumina-client-core/src/lib.rs`, `server/video.rs`, `ServerError`, `share_audio_rx.rs`, `.social_db`, `App`, `MusicRequest`, `SocialEvent`, `CachedTrack`, `transfers.rs`, `StreamKind`, `server/video.rs`, `share.rs`, `ClientSession`, `messages.rs`, `ClientController`, `mumina-audio/src/lib.rs`, `BotEvent`, `WatchPartyRegistry`, `pixels.rs`, `path`, `MediaPlayerInfo`, `sink.rs`, `mumina-client-core/src/clipboard.rs`, `screen_sharing.rs`, `share_audio/mod.rs`, `AttachmentMetaDto`, `attach.rs`, `draw.rs`, `mumina-protocol/src/lib.rs`, `BotEvent`, `bridge/mod.rs`, `.drop_party_player_outside`, `super`, `BotCommand`, `VideoError`, `ShareAudioCapture`?**
  _High betweenness centrality (0.056) - this node is a cross-community bridge._