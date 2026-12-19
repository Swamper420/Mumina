# Graph Report - Mumina  (2026-12-19)

## Corpus Check
- 384 files · ~454,387 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 161 file(s) not represented in the graph (top: .opus 74, .slint 69, (none) 4)
- WARNING: 161 of 738 files seen (22%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 9288 nodes · 24477 edges · 398 communities (247 shown, 151 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 1387 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `382fdc41`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- desktop/src/coop/roam.rs
- MediaAudioShared
- ClientError
- settings.rs
- normalizer.rs
- ControllerState
- session.rs
- env
- mumina-client-core/src/draw_game.rs
- bridge/mod.rs
- store.rs
- files/mod.rs
- src/controller.rs
- server.rs
- model_install.rs
- mumina_ffmpeg.cpp
- words.rs
- bot_e2e.rs
- NetError
- path
- style.rs
- media_player/session.rs
- settings.rs
- ServerError
- voice_loopback.rs
- session.rs
- music/cache.rs
- NetError
- encoder.rs
- duration
- framing.rs
- ServerError
- desktop/src/music/mod.rs
- src/controller.rs
- App.tsx
- ProtocolError
- BotError
- build_tofu_client_config_with_options
- mixer.rs
- draw.rs
- MusicSource
- roam_stains.rs
- ControlMessage
- mixer.rs
- media_pump.rs
- VideoError
- hotkeys/linux.rs
- VideoError
- clipboard.rs
- X11ScreenCapturer
- bridge_e2e.rs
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
- ClientEngine
- on
- ClientEngine
- NetError
- mumina-protocol/src/lib.rs
- music/window.rs
- ControllerEvent
- model_install.rs
- W
- SessionId
- pixels.rs
- SessionId
- controller/coop/tests.rs
- draw_game/mod.rs
- VideoFrame
- SessionEvent
- music/controller.rs
- bot.rs
- CueRouter
- panel_publish.rs
- W
- CapturedFrame
- video_protocol.rs
- BotPanels
- .update
- Tool
- MffEncoderConfig
- src/controller.rs
- draw.rs
- notify.rs
- decode_loop
- MfmInfo
- ClientBootstrapState
- mumina-client-core/src/draw_game.rs
- music_bot_e2e.rs
- mumina-video/build.rs
- BypassDenoiser
- .draw_game_request
- ShareAudioRx
- desktop/src/coop/mod.rs
- share_audio_rx.rs
- draw_game/mod.rs
- mumina_bot_bridge.rs
- pathbuf
- VideoSinkHub
- MusicRequest
- x11.rs
- instant
- DrawOp
- ScreenSharePane.tsx
- mumina-protocol/src/draw_game.rs
- music/controller.rs
- tests.rs
- WatchPartyRegistry
- models.rs
- package-desktop
- mumina-bot/src/lib.rs
- mumina-client-core/src/lib.rs
- ServerError
- MusicRequest
- with
- package-bot-linux
- desktop/src/video.rs
- ClientSnapshot
- coop/battle.rs
- screen_sharing.rs
- with
- TransferPhase
- ActivateHandler
- DrawGameApp.tsx
- publish-release
- DelayEstimator
- arc
- Tool
- PlayerShared
- publish-release
- src/coop/tests.rs
- mumina-audio/src/lib.rs
- mumina-crypto/src/lib.rs
- default.json
- join_watch_party
- upload_media
- v0.1.0-alpha.2.md
- model_install.rs
- v0.1.0-alpha.1.md
- mixer.rs
- DrawGamePhase
- controller/racing/mod.rs
- h264.rs
- thumb_cache.rs
- course.rs
- x11.rs
- write_cbor_frame
- env
- PlaybackClock
- dpdfnet_controller.rs
- check_for_update
- tests/media_playback.rs
- handleSplitterMouseDown
- CachedTrack
- ytdlp.rs
- ClientController
- Mumina Self-Hosting & Packaging Guide
- include
- collaboration/coop.rs
- fuzzy.rs
- pathbuf
- mumina-bot/src/music/mod.rs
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
- tests/install.rs
- AttachmentMetaDto
- build-appimage.sh
- ui/build.rs
- AppWindow
- D
- Handle
- AttachmentMetaDto
- Mutex
- recorder.rs
- Event
- Receiver
- VideoPull
- mumina-protocol/src/video.rs
- AtomicBool
- StreamKind
- ChatFrame
- Sender
- ModelRc
- VideoFlags
- File
- tracks.rs
- MfmInfo
- render.py
- SoundCue
- SharedString
- Selection
- ModelRc
- SettingsData
- Bytes
- jvm.rs
- DecodedPixelFormat
- SinkState
- desktop/src/lib.rs
- ExitCode
- .generate
- T
- src/signature.rs
- HistoryQuery
- Notify
- SocketAddr
- ClipboardAttachment
- MediaDecoder
- ServerStore
- Condvar
- VoiceDatagram
- src/sound.rs
- DrawWordListResponse
- Stream
- F
- Receiver
- MffSrcFormat
- realtime/main.rs
- F
- JoinHandle
- Sender
- ServerError
- session/main.rs
- Connection
- AVCodecContext
- AVFrame
- AVPacket
- SwsContext
- Endpoint
- Playlist
- SendStream
- MusicTrack
- Condvar
- Bytes
- scroll.rs
- share_audio.rs
- Item
- AtomicBool
- fuzzy.rs
- Selection
- draw_surface/tests.rs
- FilesWindow
- SharedString
- ChatRow
- super
- draw/selection.rs
- MusicWindow
- Timer
- DrawWindow
- SyncSender
- src/coop/view.rs

## God Nodes (most connected - your core abstractions)
1. `App` - 457 edges
2. `SessionId` - 298 edges
3. `ClientError` - 269 edges
4. `ChannelId` - 188 edges
5. `BotError` - 151 edges
6. `PublicKeyBytes` - 148 edges
7. `ServerError` - 132 edges
8. `ClientSession` - 104 edges
9. `ControlMessage` - 95 edges
10. `Bot` - 90 edges

## Surprising Connections (you probably didn't know these)
- `traction()` --references--> `key`  [INFERRED]
  crates/mumina-racing/src/driving.rs → .github/workflows/release.yml
- `stain_variants_are_24x24_with_transparent_corners()` --calls--> `alpha()`  [INFERRED]
  apps/desktop/src/coop/roam_art.rs → crates/mumina-chicken/src/sprite/tests.rs
- `move_row()` --calls--> `move_info()`  [INFERRED]
  apps/desktop/src/coop/view.rs → crates/mumina-chicken/src/moves.rs
- `hat_rows()` --calls--> `hat_info()`  [INFERRED]
  apps/desktop/src/coop/view.rs → crates/mumina-chicken/src/hats.rs
- `hat_rows()` --calls--> `hat_name()`  [INFERRED]
  apps/desktop/src/coop/view.rs → crates/mumina-chicken/src/hats.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `crates/mumina-server/src/store/video_emoji.rs -> crates/mumina-server/src/store/video_emoji.rs`
- 1-file cycle: `crates/mumina-chicken/src/types.rs -> crates/mumina-chicken/src/types.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/coop/mod.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/coop/mod.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/types.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/types.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/video.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/voice.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/coop/cluck.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/coop/cluck.rs`
- 2-file cycle: `apps/desktop/src/files/actions.rs -> apps/desktop/src/files/transfers.rs -> apps/desktop/src/files/actions.rs`
- 2-file cycle: `crates/mumina-audio/src/engine/mod.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine/mod.rs`
- 2-file cycle: `crates/mumina-audio/src/engine/config.rs -> crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/engine/config.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/model_manifest.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/resampler.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/opus_codec.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/mixer.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/share_audio/mod.rs -> crates/mumina-audio/src/lib.rs`
- 2-file cycle: `crates/mumina-audio/src/lib.rs -> crates/mumina-audio/src/pipeline.rs -> crates/mumina-audio/src/lib.rs`

## Communities (398 total, 151 thin omitted)

### Community 0 - "desktop/src/coop/roam.rs"
Cohesion: 0.10
Nodes (31): ensure(), on_snapshot(), open(), pump(), reset(), alpha_of(), CURSOR_MIN_MOVE, CURSOR_THROTTLE (+23 more)

### Community 1 - "MediaAudioShared"
Cohesion: 0.05
Nodes (72): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+64 more)

### Community 2 - "ClientError"
Cohesion: 0.04
Nodes (72): ClientController, SharedFilesView, ConnectRequest, admin_moderation_mute_move_and_kick(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), server_generates_jpeg_for_an_uploaded_video(), temp_dir() (+64 more)

### Community 3 - "settings.rs"
Cohesion: 0.04
Nodes (28): ChatHistoryPageView, SavedMediaInfo, ClientController, ClientController, ClientError, Audio, AuthRejected, BotPanel (+20 more)

### Community 4 - "normalizer.rs"
Cohesion: 0.03
Nodes (46): ActiveStream, CueCommand, Play, Shutdown, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES, WorkerHandle (+38 more)

### Community 5 - "ControllerState"
Cohesion: 0.09
Nodes (11): AudioDeviceInfo, AudioDeviceInventory, audio_config(), connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt (+3 more)

### Community 6 - "session.rs"
Cohesion: 0.03
Nodes (87): App, install(), on_event(), start_event_pump(), cancel_edit(), ChannelLog, ChatState, Delivery (+79 more)

### Community 7 - "env"
Cohesion: 0.05
Nodes (49): assert_valid(), clip_round_trip_of_one_second_tone(), clip_trims_leading_and_trailing_silence(), CLUCK_BITRATE_KBPS, CLUCK_FRAME_SAMPLES, decode_clip(), decode_clip_rejects_oversized_packets(), encode_clip() (+41 more)

### Community 8 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.03
Nodes (80): CuePlayer, run_cue_player_thread(), ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_mixes_pcm_clip_and_finishes(), cue_mixer_picks_non_repeating_variants_for_multi_take_cues() (+72 more)

### Community 9 - "bridge/mod.rs"
Cohesion: 0.05
Nodes (48): ControllerState, ChannelReadState, ChatMessageDto, ChatPost, EmojiSummary, HistoryQuery, After, Around (+40 more)

### Community 10 - "store.rs"
Cohesion: 0.07
Nodes (22): composer_previews_mentions_and_emoji(), Headless, key(), picture(), chickens_page_offers_yard_and_battle(), click(), fighter(), Headless (+14 more)

### Community 11 - "files/mod.rs"
Cohesion: 0.09
Nodes (12): FilesUi, FilesUi, attach(), back(), detach(), drop_on_page(), install(), on_changed() (+4 more)

### Community 12 - "src/controller.rs"
Cohesion: 0.04
Nodes (3): ClientSession, ReceivedVideoFrame, VideoTrackSender

### Community 13 - "server.rs"
Cohesion: 0.04
Nodes (59): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+51 more)

### Community 14 - "model_install.rs"
Cohesion: 0.05
Nodes (41): SORTS, BotError, Audio, Config, Crypto, FingerprintMismatch, Io, NotInChannel (+33 more)

### Community 15 - "mumina_ffmpeg.cpp"
Cohesion: 0.09
Nodes (9): Coop, CREDIT_EVERY, HELLO_TIMEOUT, Hub, Link, Online, same_look(), Stream (+1 more)

### Community 16 - "words.rs"
Cohesion: 0.05
Nodes (54): Battle, Battle, Combatant, immune(), Outcome, Draw, Winner, Side (+46 more)

### Community 17 - "bot_e2e.rs"
Cohesion: 0.14
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 18 - "NetError"
Cohesion: 0.05
Nodes (54): actions_call_scatter_pet_clear_and_item_eviction(), Actor, Behavior, Called, Curious, Flee, Happy, Idle (+46 more)

### Community 19 - "path"
Cohesion: 0.11
Nodes (19): decode_local_video_preview_rgba(), decode_still_image_rgba(), frame_level(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES, media_compatibility_flags_unsupported_images_and_av(), pick_preview_frame() (+11 more)

### Community 20 - "style.rs"
Cohesion: 0.15
Nodes (21): state(), toast(), cancel_recording(), Draft, edit(), Fields, install(), look() (+13 more)

### Community 21 - "media_player/session.rs"
Cohesion: 0.06
Nodes (40): Area, auto_gate(), Damage, Area, Full, None, Draft, extent() (+32 more)

### Community 22 - "settings.rs"
Cohesion: 0.04
Nodes (52): ControlMessage, AuthErr, AuthOk, ChannelCreated, ChannelDeleted, ChannelsReordered, ChannelUpdated, ClientAuth (+44 more)

### Community 23 - "ServerError"
Cohesion: 0.04
Nodes (70): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, on_draw_game_event(), age_phase(), canvas_follows_turns_and_view_ages_timers() (+62 more)

### Community 24 - "voice_loopback.rs"
Cohesion: 0.06
Nodes (21): ListenerMsg, Forget, Packet, run_listener(), soft_limit_sample(), soft_limit_stereo(), SpeakCmd, Pause (+13 more)

### Community 25 - "session.rs"
Cohesion: 0.06
Nodes (42): SPECTATOR_RADIUS, drive(), DT, GRAVITY, handling(), road(), SLOPE_G, submerge() (+34 more)

### Community 26 - "music/cache.rs"
Cohesion: 0.12
Nodes (13): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns(), move_file(), MusicCache (+5 more)

### Community 27 - "NetError"
Cohesion: 0.05
Nodes (30): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+22 more)

### Community 28 - "encoder.rs"
Cohesion: 0.04
Nodes (59): BattleAction, Forfeit, Move, CHALLENGE_SECS, CLAIM_SECS, CLUCK_FRAME_SAMPLES, Me, Roam (+51 more)

### Community 29 - "duration"
Cohesion: 0.04
Nodes (27): SHARE_AUDIO_CHANNELS, SHARE_AUDIO_RATE_HZ, CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, PANEL_SLOW_REQUEST_TIMEOUT, BotPanelsHandle, link_and_search_requests_wait_longer(), panel_request_timeout() (+19 more)

### Community 30 - "framing.rs"
Cohesion: 0.05
Nodes (26): delta(), Game, install(), line(), ordinal(), summary(), ACCENT_COLORS, BUILT_INS (+18 more)

### Community 31 - "ServerError"
Cohesion: 0.05
Nodes (44): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+36 more)

### Community 32 - "desktop/src/music/mod.rs"
Cohesion: 0.07
Nodes (35): Layout, body(), BODY_H, BODY_PPM, BODY_W, Canvas, car(), contrast_ink() (+27 more)

### Community 33 - "src/controller.rs"
Cohesion: 0.06
Nodes (34): configure_portal_output(), extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors() (+26 more)

### Community 34 - "App.tsx"
Cohesion: 0.06
Nodes (33): MAX_MEDIA_THUMBNAIL_BYTES, MediaDownloadRequest, normalize_chunk_size_clamps_and_aligns(), normalize_transfer_chunk_bytes(), AEAD_BLOCK_CIPHERTEXT_LEN, BlobRecord, commit_new_blob_and_attachment(), find_existing_blob() (+25 more)

### Community 35 - "ProtocolError"
Cohesion: 0.17
Nodes (11): ProtocolError, CborDecode, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec (+3 more)

### Community 36 - "BotError"
Cohesion: 0.07
Nodes (44): Canvas, aura(), BODY, BOX_X, BOX_Y, draw(), DROP, effects() (+36 more)

### Community 37 - "build_tofu_client_config_with_options"
Cohesion: 0.06
Nodes (41): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+33 more)

### Community 38 - "mixer.rs"
Cohesion: 0.06
Nodes (28): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DEFAULT_VOICE_MODE, DEFAULT_WATCH_PARTY_VOLUME_PCT, DenoiserBackend, Bypass, DpdfNet (+20 more)

### Community 39 - "draw.rs"
Cohesion: 0.10
Nodes (40): FilesFrame, AddToLibrary, Done, Error, List, Listing, Remove, Removed (+32 more)

### Community 40 - "MusicSource"
Cohesion: 0.07
Nodes (27): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+19 more)

### Community 41 - "roam_stains.rs"
Cohesion: 0.10
Nodes (23): STAIN_VARIANTS, ChickenDropState, CLEAR_THRESHOLD, DROP_BACK_OFFSET, FIRST_DROP_MIN_SECS, FIRST_DROP_SPAN_SECS, FULL_SCRUB_DIST_PX, leaving_window_resets_swipe_line() (+15 more)

### Community 42 - "ControlMessage"
Cohesion: 0.04
Nodes (19): Bot, BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error (+11 more)

### Community 43 - "mixer.rs"
Cohesion: 0.07
Nodes (17): After, MusicWin, ImportRun, MusicWin, MusicWin, MusicWin, looks_like_link(), MusicWin (+9 more)

### Community 44 - "media_pump.rs"
Cohesion: 0.22
Nodes (8): frame_loop(), spawn_rgba_watch(), decode_image(), decodes_and_fits_images(), download_decoded(), Rgba, rgba_from_bytes(), pull_loop()

### Community 45 - "VideoError"
Cohesion: 0.07
Nodes (40): apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS (+32 more)

### Community 46 - "hotkeys/linux.rs"
Cohesion: 0.08
Nodes (23): ClientController, to_peer_view(), format_pubkey_fingerprint(), ChannelInfo, PeerInfo, DrawGameSummary, SessionId, ScreenShareInfo (+15 more)

### Community 47 - "VideoError"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 48 - "clipboard.rs"
Cohesion: 0.05
Nodes (41): closed_listing_reports_stream_failure(), ClientSession, bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_stream_kind(), read_video_frame(), recv_voice_datagram() (+33 more)

### Community 49 - "X11ScreenCapturer"
Cohesion: 0.10
Nodes (30): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase() (+22 more)

### Community 50 - "bridge_e2e.rs"
Cohesion: 0.12
Nodes (13): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), bridge_relays_chat_voice_and_commands() (+5 more)

### Community 51 - "DrawGamePhase"
Cohesion: 0.03
Nodes (30): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+22 more)

### Community 52 - "VideoError"
Cohesion: 0.06
Nodes (28): burn(), catalog_is_sane(), Category, Physical, Special, Status, Effect, Ailment (+20 more)

### Community 53 - "mumina-client-core"
Cohesion: 0.15
Nodes (5): Game, refresh_library(), server(), wire(), PROPS

### Community 54 - "voice_loopback.rs"
Cohesion: 0.09
Nodes (30): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+22 more)

### Community 55 - "duration"
Cohesion: 0.06
Nodes (37): bypass_denoiser_validates_frame_size(), capture_processor_emits_eos_on_speaking_to_silent(), DEFAULT_DPDFNET_MODEL, dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter(), model_manifest_has_verified_entries_and_sha256_check(), opus_sine_wave_round_trip_preserves_energy(), sine_frame() (+29 more)

### Community 56 - "share_audio/mod.rs"
Cohesion: 0.08
Nodes (45): attach_path(), attachment_at(), download_decoded(), find_attachment_by_id(), FULL_H, FULL_W, install(), load_thumb() (+37 more)

### Community 57 - "ModelAutoInstallState"
Cohesion: 0.06
Nodes (21): ActiveLocalShare, ClientController, encoder_config_from_settings(), OpenedShareAudio, ShareAudioRequest, Camera, list(), open() (+13 more)

### Community 58 - "manifest.json"
Cohesion: 0.12
Nodes (15): MediaPlayerOptions, ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES, OpenReply (+7 more)

### Community 59 - "format_cert_fingerprint"
Cohesion: 0.11
Nodes (26): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+18 more)

### Community 60 - "store.rs"
Cohesion: 0.09
Nodes (13): RateLimiter, read_exact_throttled(), SpeedMeter, STREAM_CACHE_BLOCKS, TransferControl, TransferObserver, TransferPhase, Deduplicated (+5 more)

### Community 61 - "VideoSink"
Cohesion: 0.08
Nodes (38): choose(), History, history_groups_typing(), range_toggle_and_reverse(), sync_models(), ARCHIVE, AUDIO, CATEGORIES (+30 more)

### Community 62 - "ClientEngine"
Cohesion: 0.11
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 63 - "on"
Cohesion: 0.12
Nodes (10): Inner, lock(), on_frame(), Pending, SharedFiles, SharedFilesStatus, Failed, Loading (+2 more)

### Community 64 - "ClientEngine"
Cohesion: 0.10
Nodes (14): entry_from_saved(), entry_from_cached(), entry_from_resolved(), MAX_CONSECUTIVE_ERRORS, ResolvedLinkPlaylist, duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track() (+6 more)

### Community 65 - "NetError"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 66 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (66): ArtistImportState, a_full_queue_fits_in_one_frame(), a_full_song_chunk_fits_in_one_frame(), BotPanelEntry, Publish, Updated, BotPanelRequest, Music (+58 more)

### Community 67 - "music/window.rs"
Cohesion: 0.03
Nodes (60): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), update_timer() (+52 more)

### Community 68 - "ControllerEvent"
Cohesion: 0.08
Nodes (22): peer_join_channel_cue(), ClientController, ControllerEvent, AvatarChanged, BotPanelsChanged, ChatError, ChatMessage, ChatMessageDeleted (+14 more)

### Community 69 - "model_install.rs"
Cohesion: 0.06
Nodes (48): on_focus_changed(), open_context_menu(), mouse_back(), install(), apply_quality(), codec_text(), FRAME_RATES, index() (+40 more)

### Community 71 - "SessionId"
Cohesion: 0.13
Nodes (26): chat_event(), map_event(), DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save (+18 more)

### Community 72 - "pixels.rs"
Cohesion: 0.15
Nodes (11): composites_full_jpeg_then_tiles(), frame(), FULL_IMAGE_H, FULL_IMAGE_W, jpeg(), JpegCompositor, video_frame_and_tiles_round_trip(), decode_jpeg_tiles() (+3 more)

### Community 73 - "SessionId"
Cohesion: 0.13
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 74 - "controller/coop/tests.rs"
Cohesion: 0.22
Nodes (13): battle(), battle_log_appends_per_turn_and_resets_for_a_new_battle(), chicken(), CHOOSE, cluck_cache_asks_once_and_follows_has_cluck(), events_fold_into_the_view_and_bump_the_revision(), fighter(), finished_battles_stay_up_until_dismissed() (+5 more)

### Community 75 - "draw_game/mod.rs"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 76 - "VideoFrame"
Cohesion: 0.15
Nodes (35): problems(), blank(), circuit_built_from_blank_with_the_tools_is_raced_for_a_lap(), clicking_a_road_spans_it_across_the_direction_of_travel(), crowd_brush_spaces_fans_and_fill_floods_one_region(), dragged_gate_is_one_edit_and_can_be_erased_in_the_middle(), move_tool_drags_props_start_and_gate_ends(), problems_list_what_is_missing() (+27 more)

### Community 77 - "SessionEvent"
Cohesion: 0.06
Nodes (37): Catalog, change(), decode_frame(), emoji_cache_dir(), emoji_cache_path(), EmojiEntry, encode_png(), ensure_anim_timer() (+29 more)

### Community 78 - "music/controller.rs"
Cohesion: 0.13
Nodes (6): DrawGame, Effects, Player, remaining_ms(), WordPick, compact()

### Community 79 - "bot.rs"
Cohesion: 0.10
Nodes (32): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+24 more)

### Community 80 - "CueRouter"
Cohesion: 0.10
Nodes (14): Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, receive_drop() (+6 more)

### Community 81 - "panel_publish.rs"
Cohesion: 0.06
Nodes (55): CacheStats, MAX_QUEUE, MusicBotEngine, only_real_changes_and_seeks_republish(), panel(), playlist_links_are_told_apart_from_songs_in_a_playlist(), artist(), build_panel() (+47 more)

### Community 82 - "W"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 83 - "CapturedFrame"
Cohesion: 0.14
Nodes (12): Camera, deliver(), list(), mum_camera_list(), mum_camera_run(), open(), Worker, CapturedFrame (+4 more)

### Community 84 - "video_protocol.rs"
Cohesion: 0.15
Nodes (11): attachment_meta_aead_round_trip_and_aad_binding(), chicken_and_cluck_aead_bind_owner_and_domain(), CryptoError, DecryptFailed, EncryptFailed, InvalidSignature, Io, dek_wrapping_round_trip_and_aad_binding() (+3 more)

### Community 85 - "BotPanels"
Cohesion: 0.05
Nodes (37): BotPanels, Failed, Inner, live(), LivePanel, lock(), on_frame(), PANEL_REQUEST_TIMEOUT (+29 more)

### Community 86 - ".update"
Cohesion: 0.28
Nodes (7): gear(), impacts_scale_with_speed_and_do_not_retrigger_on_repeat_updates(), Mixer, passing_car_pans_and_doppler_changes_sign(), scene(), surfaces_are_distinct_stereo_and_bounded(), Voice

### Community 87 - "Tool"
Cohesion: 0.10
Nodes (12): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+4 more)

### Community 88 - "MffEncoderConfig"
Cohesion: 0.11
Nodes (9): MAX_MEDIA_PLAYERS, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub, PlayerEntry, poisoned() (+1 more)

### Community 90 - "draw.rs"
Cohesion: 0.04
Nodes (46): back(), DrawUi, FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, DrawUi (+38 more)

### Community 91 - "notify.rs"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 92 - "decode_loop"
Cohesion: 0.24
Nodes (9): apply_command(), AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio(), PlaybackClock, PlayerState (+1 more)

### Community 93 - "MfmInfo"
Cohesion: 0.11
Nodes (22): MAX_DRAW_GUESS_CHARS, MAX_DRAW_WORD_CHARS, builtin_list_is_clean_and_unique(), builtin_words(), BUILTIN_WORDS_TXT, clean_custom_word(), clean_saved_word(), custom_words_are_tidied_and_validated() (+14 more)

### Community 94 - "ClientBootstrapState"
Cohesion: 0.05
Nodes (61): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+53 more)

### Community 95 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.08
Nodes (30): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+22 more)

### Community 96 - "music_bot_e2e.rs"
Cohesion: 0.12
Nodes (33): Client, album_lockup(), ALBUM_PLAYLIST_PREFIX, album_url(), BROWSER_USER_AGENT, collect_albums(), collect_continuation_tokens(), collect_named() (+25 more)

### Community 97 - "mumina-video/build.rs"
Cohesion: 0.11
Nodes (28): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardGuard, CloseClipboard(), copy_global_bytes(), DragQueryFileW(), FILE_LIST_MIMES (+20 more)

### Community 98 - "BypassDenoiser"
Cohesion: 0.07
Nodes (28): ChatFrame, AvatarChanged, Committed, CreateVideoEmoji, DeleteMessage, EditHistory, EditMessage, Error (+20 more)

### Community 99 - ".draw_game_request"
Cohesion: 0.10
Nodes (33): catalog_and_names(), drops_follow_weights(), Hat, hat(), HAT_DROP_PERCENT, hat_info(), hat_name(), HATS (+25 more)

### Community 100 - "ShareAudioRx"
Cohesion: 0.25
Nodes (4): decodes_packets_and_tracks_levels(), Inner, Level, ShareAudioRx

### Community 101 - "desktop/src/coop/mod.rs"
Cohesion: 0.16
Nodes (10): CoopUi, install(), Local, on!, play_cluck(), play_session_cluck(), send(), TOAST_FOR (+2 more)

### Community 102 - "share_audio_rx.rs"
Cohesion: 0.15
Nodes (7): CUSHION_MS, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player, ShareAudioStats, spawn_player()

### Community 103 - "draw_game/mod.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 104 - "mumina_bot_bridge.rs"
Cohesion: 0.26
Nodes (33): ball(), beanie(), beret(), bow(), bucket(), cap(), chef(), cowboy() (+25 more)

### Community 105 - "pathbuf"
Cohesion: 0.14
Nodes (18): Car, normal(), pair(), resolve(), scenery(), CELL, Index, KNOCKDOWN (+10 more)

### Community 106 - "VideoSinkHub"
Cohesion: 0.10
Nodes (10): Action, Clear, Fill, Paste, Stroke, DrawingSurface, js_round(), DrawingSurface (+2 more)

### Community 107 - "MusicRequest"
Cohesion: 0.04
Nodes (63): ART_PX, back(), bar_request(), close(), install(), Local, MusicUi, on_changed() (+55 more)

### Community 108 - "x11.rs"
Cohesion: 0.07
Nodes (31): BRAKE, GAS, Gate, HANDBRAKE, HEIGHT, HZ, LEFT, MAX_DRIVERS (+23 more)

### Community 109 - "instant"
Cohesion: 0.12
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 110 - "DrawOp"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 111 - "ScreenSharePane.tsx"
Cohesion: 0.12
Nodes (16): blend4(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig, FULL_FRAME_FALLBACK_RATIO (+8 more)

### Community 112 - "mumina-protocol/src/draw_game.rs"
Cohesion: 0.12
Nodes (25): Art, canvas(), CANVAS, canvas_points_map_to_cells(), CELL, cell_at(), crop(), diff_box() (+17 more)

### Community 113 - "music/controller.rs"
Cohesion: 0.15
Nodes (23): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+15 more)

### Community 114 - "tests.rs"
Cohesion: 0.14
Nodes (20): PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, MediaPlayerCommand, Pause, Play, Seek (+12 more)

### Community 115 - "WatchPartyRegistry"
Cohesion: 0.18
Nodes (5): LiveWatchParty, party(), registry_ignores_stale_revisions_and_backdates_by_half_rtt(), WatchPartyRegistry, WatchPartyView

### Community 116 - "models.rs"
Cohesion: 0.11
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+9 more)

### Community 117 - "package-desktop"
Cohesion: 0.11
Nodes (24): on_snapshot(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+16 more)

### Community 118 - "mumina-bot/src/lib.rs"
Cohesion: 0.07
Nodes (15): Cli, main(), pick_channel(), run_session(), connect_one(), BotAudioMode, MusicStereo, VoiceMono (+7 more)

### Community 119 - "mumina-client-core/src/lib.rs"
Cohesion: 0.17
Nodes (14): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, android_system_roots(), install_from_file_rejects_wrong_bundled_weights() (+6 more)

### Community 120 - "ServerError"
Cohesion: 0.06
Nodes (31): ServerError, Crypto, Io, Net, Protocol, Sqlite, Store, TomlDecode (+23 more)

### Community 121 - "MusicRequest"
Cohesion: 0.07
Nodes (27): SessionEvent, AvatarChanged, ChannelCreated, ChannelDeleted, ChannelsReordered, ChannelUpdated, ChatError, ChatMessage (+19 more)

### Community 122 - "with"
Cohesion: 0.07
Nodes (27): CHART, chart_matches_independent_listing(), chart_spot_checks(), COLORS, colour_buckets(), effectiveness(), Element, Bug (+19 more)

### Community 123 - "package-bot-linux"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 124 - "desktop/src/video.rs"
Cohesion: 0.22
Nodes (8): MAX_H, MAX_W, set_focus(), show_frame(), start_viewer(), sync(), VideoUi, Viewer

### Community 125 - "ClientSnapshot"
Cohesion: 0.06
Nodes (26): apply_snapshot(), apply_telemetry(), hotkey_warning(), is_connected(), meter_level(), meter_maps_db_range(), on_disconnected(), peer_row() (+18 more)

### Community 126 - "coop/battle.rs"
Cohesion: 0.31
Nodes (7): act(), fighter(), Local, moves(), result_detail(), show(), show_log()

### Community 127 - "screen_sharing.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 128 - "with"
Cohesion: 0.14
Nodes (16): ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD, stereo_bot_voice_preserves_left_right_separation_end_to_end() (+8 more)

### Community 129 - "TransferPhase"
Cohesion: 0.10
Nodes (26): random_battles_always_end_cleanly(), deterministic_and_bounded(), Rng, seed_from(), BASE, eggs_have_no_stats_and_stats_grow(), formula_matches_known_values(), IV_SALT (+18 more)

### Community 130 - "ActivateHandler"
Cohesion: 0.10
Nodes (39): DrawGamePhase, Choosing, Drawing, GameOver, Lobby, Reveal, DrawTurnEndReason, AllGuessed (+31 more)

### Community 131 - "DrawGameApp.tsx"
Cohesion: 0.11
Nodes (20): CHOOSE_TIME, GameEffect, Canvas, Chat, Draw, Solved, State, Summary (+12 more)

### Community 132 - "publish-release"
Cohesion: 0.12
Nodes (25): UiState, an_empty_query_lists_everyone_up_to_the_limit(), cand(), Candidate, gather(), MAX_QUERY_CHARS, MAX_SUGGESTIONS, names() (+17 more)

### Community 133 - "DelayEstimator"
Cohesion: 0.08
Nodes (25): color(), colours_round_trip(), countdown(), countdowns_and_labels(), duration(), durations_round_up_to_minutes(), feather_name(), level_label() (+17 more)

### Community 134 - "arc"
Cohesion: 0.16
Nodes (4): library(), Lobby, RacingHub, Snapshot

### Community 135 - "Tool"
Cohesion: 0.15
Nodes (11): Tool, Brush, Ellipse, Eraser, Fill, Lasso, Line, Picker (+3 more)

### Community 136 - "PlayerShared"
Cohesion: 0.09
Nodes (29): ANCHOR_X, ANCHOR_Y, BEAK, blend(), COMB, DETAIL, EMPTY, FEATHER (+21 more)

### Community 137 - "publish-release"
Cohesion: 0.13
Nodes (18): DecodedFrame, DECODER_QUEUE_FRAMES, decoder_thread(), DecoderConfig, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN (+10 more)

### Community 138 - "src/coop/tests.rs"
Cohesion: 0.18
Nodes (30): BattleView, CoopEvent, Battle, BattleClosed, Challenges, Cluck, Error, HatFound (+22 more)

### Community 139 - "mumina-audio/src/lib.rs"
Cohesion: 0.14
Nodes (14): BRIDGE, CameraBridge, compose(), compose_draws_both_feeds(), convert(), DUAL, dual_layout_follows_display_rotation(), install() (+6 more)

### Community 140 - "mumina-crypto/src/lib.rs"
Cohesion: 0.07
Nodes (11): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, AUTH_DOMAIN_SEPARATOR, PasswordHash, DEK_AAD_PREFIX, MEDIA_AAD_PREFIX, MEDIA_CHUNK_PLAINTEXT_LEN (+3 more)

### Community 141 - "default.json"
Cohesion: 0.15
Nodes (14): blend(), Entry, lobby_and_countdown_clear_the_online_timeline(), MAX_EXTRAPOLATION, NETWORK_DELAY, offline_steps_interpolate_headings_the_short_way_and_snap_teleports(), online_snapshots_play_back_evenly_despite_jitter(), Pose (+6 more)

### Community 142 - "join_watch_party"
Cohesion: 0.16
Nodes (6): MusicBotEngine, MusicBotEngine, Origin, Chat, Panel, MusicBotEngine

### Community 143 - "upload_media"
Cohesion: 0.19
Nodes (21): damage_formula_and_burn(), deterministic_for_a_seed(), faint_ends_the_battle_immediately(), fighter(), find_seed(), flinch_only_from_a_faster_foe(), forfeit_ends_at_once(), freeze_and_paralysis() (+13 more)

### Community 144 - "v0.1.0-alpha.2.md"
Cohesion: 0.10
Nodes (24): close(), channels_are_bound_and_controls_independent(), command(), display(), download(), enqueue(), Item, Job (+16 more)

### Community 145 - "model_install.rs"
Cohesion: 0.38
Nodes (8): after_model_installed(), ClientController, install_selected(), model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 146 - "v0.1.0-alpha.1.md"
Cohesion: 0.13
Nodes (9): android_system_roots(), DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version() (+1 more)

### Community 147 - "mixer.rs"
Cohesion: 0.05
Nodes (32): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+24 more)

### Community 148 - "DrawGamePhase"
Cohesion: 0.10
Nodes (10): attribute(), capture(), Devices, com, count, items, mf, mum_camera_list() (+2 more)

### Community 149 - "controller/racing/mod.rs"
Cohesion: 0.08
Nodes (6): Paint, ClientController, Driver, Mode, Local, Online

### Community 150 - "h264.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 151 - "thumb_cache.rs"
Cohesion: 0.25
Nodes (6): budget_and_server_isolation(), location(), MAX_BYTES, preview(), server_key(), trim()

### Community 152 - "course.rs"
Cohesion: 0.16
Nodes (10): Course, grid(), patches_only_touch_overlapping_tiles(), split(), TILE, Tiles, Layout, Classic (+2 more)

### Community 153 - "x11.rs"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 154 - "write_cbor_frame"
Cohesion: 0.07
Nodes (21): DownloadedMedia, ClientController, download_bytes_chunked(), download_to_path_chunked(), read_exact_from_recv(), MAX_RESUME_ATTEMPTS, STREAM_BLOCK_BYTES, open_chunked_download_stream() (+13 more)

### Community 155 - "env"
Cohesion: 0.17
Nodes (13): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+5 more)

### Community 157 - "dpdfnet_controller.rs"
Cohesion: 0.13
Nodes (16): call_with_string(), set_activity(), init(), install_apk(), move_to_background(), notify(), on_back(), on_snapshot() (+8 more)

### Community 158 - "check_for_update"
Cohesion: 0.11
Nodes (34): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+26 more)

### Community 159 - "tests/media_playback.rs"
Cohesion: 0.10
Nodes (6): Callback, ended, ready, refs, sample, STDMETHODCALLTYPE

### Community 160 - "handleSplitterMouseDown"
Cohesion: 0.20
Nodes (7): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 161 - "CachedTrack"
Cohesion: 0.15
Nodes (5): CachedTrack, safe_file_stem(), AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 162 - "ytdlp.rs"
Cohesion: 0.07
Nodes (46): find_downloaded_thumbnail(), fetch_topic_releases(), BoxFuture, builds_channel_search_and_releases_urls(), clean_channel_name(), collect_release_entries(), json_entry_to_channel(), json_entry_to_release() (+38 more)

### Community 164 - "Mumina Self-Hosting & Packaging Guide"
Cohesion: 0.08
Nodes (23): default-days, semver-major-days, semver-minor-days, semver-patch-days, patterns, github-actions, rust-minor-and-patch, slint (+15 more)

### Community 165 - "include"
Cohesion: 0.15
Nodes (11): bundle_relative(), extract(), is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version() (+3 more)

### Community 166 - "collaboration/coop.rs"
Cohesion: 0.08
Nodes (16): Clucks, Coop, run(), CoopView, NO_COOP, chickens_customize_cluck_learn_and_battle_over_loopback(), controller(), hatched() (+8 more)

### Community 167 - "fuzzy.rs"
Cohesion: 0.19
Nodes (18): on_intent(), addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, display_fingerprint() (+10 more)

### Community 168 - "pathbuf"
Cohesion: 0.17
Nodes (8): ink(), loose_tracks_rubber_and_gaps_in_flight(), SIDE, stained_tires_print_red_even_on_asphalt_and_fade(), sustained_skids_only_publish_changed_tiles(), Tile, tire(), Trails

### Community 169 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.08
Nodes (20): MusicBotCore, MusicEngineConfig, is_slow(), PlaybackState, PlaybackStatus, Loading, Paused, Playing (+12 more)

### Community 170 - "blobs.rs"
Cohesion: 0.12
Nodes (12): ClientController, CLUCK_MAX, CluckRecording, lock(), Mic, Failed, Recording, Starting (+4 more)

### Community 171 - "model_auto_install.rs"
Cohesion: 0.11
Nodes (11): Fight, Hub, Pending, Phase, Choose, Claim, Over, secs() (+3 more)

### Community 172 - "publish-release"
Cohesion: 0.09
Nodes (21): name, runs-on, steps, jobs, cargo-audit, name, on, pull_request (+13 more)

### Community 174 - "v0.1.0-alpha.2.md"
Cohesion: 0.18
Nodes (6): Bridge, parse_lenses(), call_string(), public_dir(), resources_dir(), resource_dirs()

### Community 175 - "v0.1.0-alpha.1.md"
Cohesion: 0.14
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 176 - "package-server-linux"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 177 - "MffSrcFormat"
Cohesion: 0.11
Nodes (4): BytesVisitor, deserialize(), Item, serialize()

### Community 178 - "manifest.json"
Cohesion: 0.21
Nodes (10): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+2 more)

### Community 179 - "TofuProbePolicy"
Cohesion: 0.18
Nodes (18): escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len(), links_become_markdown_links() (+10 more)

### Community 180 - "tests/install.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 181 - "AttachmentMetaDto"
Cohesion: 0.25
Nodes (5): AttachmentMetaDto, generate_media_id(), load_attachment_meta_in_tx(), sanitize_mime_type(), ServerStore

### Community 182 - "build-appimage.sh"
Cohesion: 0.10
Nodes (28): Calibration, finish(), install(), NOISE_SECS, SPEECH_SECS, start(), stop(), tick() (+20 more)

### Community 183 - "ui/build.rs"
Cohesion: 0.18
Nodes (3): VideoSink, VideoSinkHub, VideoStreamTelemetry

### Community 184 - "AppWindow"
Cohesion: 0.18
Nodes (9): auth_challenge_binds_nonce_and_cert(), build_auth_signing_input(), cert_fingerprint_parse_round_trip(), InvalidKey, identity_export_import_and_save_round_trip(), IdentityKeypair, parse_cert_fingerprint(), verify_auth_challenge() (+1 more)

### Community 186 - "D"
Cohesion: 0.27
Nodes (7): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size()

### Community 187 - "Handle"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 189 - "Mutex"
Cohesion: 0.21
Nodes (11): Canvas, draw_seeds(), draw_stain(), draw_toy(), draw_treat(), draw_water(), OUTLINE, RoamArt (+3 more)

### Community 190 - "recorder.rs"
Cohesion: 0.07
Nodes (22): CAPTURE_BUFFER_MS, ClipRecorder, DRAIN_CHUNK, DRAIN_INTERVAL, MAX_PREALLOC_SAMPLES, run_recorder(), Shared, SILENCE_DB (+14 more)

### Community 191 - "Event"
Cohesion: 0.32
Nodes (9): Chick, Px, px(), rot_ell(), Tone, Base, Deep, Light (+1 more)

### Community 192 - "Receiver"
Cohesion: 0.24
Nodes (11): car(), Coach, ghost_replays_the_best_lap_from_the_line_and_resets_with_the_circuit(), JUMP, Lap, lap(), Sample, Split (+3 more)

### Community 193 - "VideoPull"
Cohesion: 0.25
Nodes (8): VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode, Decoded, Encoded

### Community 194 - "mumina-protocol/src/video.rs"
Cohesion: 0.27
Nodes (5): MAX_VIDEO_FRAME_BYTES, MAX_VIDEO_TILES, PROTOCOL_VERSION, VIDEO_FRAME_HEADER_LEN, VOICE_DATAGRAM_HEADER_LEN

### Community 195 - "AtomicBool"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 196 - "StreamKind"
Cohesion: 0.09
Nodes (20): Livery, CenterStripe, Checkered, SideFlash, Solid, TwinStripe, TwoTone, Model (+12 more)

### Community 197 - "ChatFrame"
Cohesion: 0.20
Nodes (18): package-bot-linux, verify-tests, steps, if, name, runs-on, steps, steps (+10 more)

### Community 198 - "Sender"
Cohesion: 0.27
Nodes (14): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+6 more)

### Community 199 - "ModelRc"
Cohesion: 0.15
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 200 - "VideoFlags"
Cohesion: 0.22
Nodes (5): VideoFlags, .END_OF_TRACK, .KEYFRAME, .NONE, VideoFrameHeader

### Community 201 - "File"
Cohesion: 0.24
Nodes (7): ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 202 - "tracks.rs"
Cohesion: 0.31
Nodes (4): encrypted_library_survives_restart_and_enforces_identity(), handle(), migrate(), ServerStore

### Community 203 - "MfmInfo"
Cohesion: 0.20
Nodes (10): MfmInfo, audio_codec, duration_ms, has_audio, has_video, height, src_height, src_width (+2 more)

### Community 204 - "render.py"
Cohesion: 0.17
Nodes (11): features(), FEATURES, growth_and_features(), has(), mask_covers_a_chicken_shape(), palette_is_distinct(), pattern_mask(), PATTERN_PALETTE (+3 more)

### Community 205 - "SoundCue"
Cohesion: 0.11
Nodes (8): Bundle, .ALL, Bot, Server, Result, bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE

### Community 206 - "SharedString"
Cohesion: 0.12
Nodes (16): ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN (+8 more)

### Community 207 - "Selection"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 208 - "ModelRc"
Cohesion: 0.18
Nodes (6): MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), Thumbs

### Community 211 - "jvm.rs"
Cohesion: 0.19
Nodes (11): call_void(), call_with_bool_string(), call_with_strings(), HANDLES, JniResult, native_back(), native_files_picked(), native_focus_changed() (+3 more)

### Community 212 - "DecodedPixelFormat"
Cohesion: 0.16
Nodes (6): ClientController, MediaFrame, MediaPlayerInfo, DecodedPixelFormat, I420, Rgba

### Community 214 - "desktop/src/lib.rs"
Cohesion: 0.43
Nodes (4): resource_dirs(), run(), run_android(), run_client()

### Community 215 - "ExitCode"
Cohesion: 0.25
Nodes (4): ClientController, decode_track(), v72_circuit_loads_as_lines_and_unrotated_props(), v73_quarter_turns_convert_once()

### Community 216 - ".generate"
Cohesion: 0.29
Nodes (4): draw_word_list_aead_binds_list_owner_and_revision(), draw_words_aad(), media_thumbnail_aead_round_trip_and_aad_binding(), track_aead_binds_owner_name_and_domain()

### Community 217 - "T"
Cohesion: 0.14
Nodes (13): StreamKind, BotPanel, Chat, Control, Coop, DrawWordLists, Files, MediaDownloadChunked (+5 more)

### Community 218 - "src/signature.rs"
Cohesion: 0.23
Nodes (6): VERSION_FILE, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 219 - "HistoryQuery"
Cohesion: 0.22
Nodes (5): list_x11_regions(), X11Region, X11ScreenCapturer, x_error_name(), XErrorTrap<'a>

### Community 220 - "Notify"
Cohesion: 0.32
Nodes (14): mumina-android, mumina-audio, mumina-bot, mumina-chicken, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui (+6 more)

### Community 221 - "SocketAddr"
Cohesion: 0.20
Nodes (4): poll_readable(), read_with_timeout(), Reader, WaylandClipboard

### Community 222 - "ClipboardAttachment"
Cohesion: 0.40
Nodes (5): reader(), shutdown(), ClipboardAttachment, FilePath, Image

### Community 223 - "MediaDecoder"
Cohesion: 0.12
Nodes (14): ClientController, DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join (+6 more)

### Community 224 - "ServerStore"
Cohesion: 0.15
Nodes (8): ChunkUploadHeader, answer(), handle_files_stream(), handle_media_download_chunked_stream(), handle_media_upload_chunked_stream(), read_exact_chunk(), ServerStore, handle_thumbnail_stream()

### Community 225 - "Condvar"
Cohesion: 0.15
Nodes (12): concurrency, cancel-in-progress, group, jobs, package-android, verify-lint, name, name (+4 more)

### Community 228 - "DrawWordListResponse"
Cohesion: 0.17
Nodes (12): Request, Circuit, CreateLobby, Garage, Input, JoinLobby, Kick, Laps (+4 more)

### Community 229 - "Stream"
Cohesion: 0.17
Nodes (12): Surface, Asphalt, Concrete, Dirt, Grass, Gravel, Mud, Oil (+4 more)

### Community 231 - "Receiver"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, shell (+4 more)

### Community 232 - "MffSrcFormat"
Cohesion: 0.50
Nodes (4): MffSrcFormat, MFF_SRC_BGRA, MFF_SRC_RGB24, MFF_SRC_RGBA

### Community 233 - "realtime/main.rs"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 234 - "F"
Cohesion: 0.18
Nodes (11): Event, Circuit, Error, Lobbies, Update, LobbySummary, Phase, Countdown (+3 more)

### Community 235 - "JoinHandle"
Cohesion: 0.21
Nodes (7): app_project_dirs(), channel_name(), open_path_in_os(), string_model(), sync_model(), sync_model_prop(), sync_model_prop_preserves_vec_model_identity()

### Community 236 - "Sender"
Cohesion: 0.38
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 237 - "ServerError"
Cohesion: 0.28
Nodes (9): package-server-linux, strategy, strategy, if, name, runs-on, strategy, fail-fast (+1 more)

### Community 238 - "session/main.rs"
Cohesion: 0.20
Nodes (10): with, cache-workspace-crates, components, distribution, if-no-files-found, java-version, key, name (+2 more)

### Community 239 - "Connection"
Cohesion: 0.36
Nodes (8): q(), cut_rotate_and_resize_are_one_replayable_action(), magic_lasso_picks_only_the_drawing_it_loops_around(), paste_copies_pixels_undoes_and_replays(), replay_reproduces_identical_pixels(), stroke(), strokes_fill_and_undo_follow_protocol_rules(), transparent_paste_leaves_out_the_white_background()

### Community 240 - "AVCodecContext"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 241 - "AVFrame"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 242 - "AVPacket"
Cohesion: 0.22
Nodes (9): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+1 more)

### Community 243 - "SwsContext"
Cohesion: 0.39
Nodes (3): embed_one!, embed_two!, SoundCue

### Community 244 - "Endpoint"
Cohesion: 0.22
Nodes (14): ModelAutoInstallState, Failed, Idle, Installing, ModelInstallSource, Bundled, Download, auto_install_is_inert_until_host_opts_in() (+6 more)

### Community 245 - "Playlist"
Cohesion: 0.25
Nodes (8): Prop, Barrier, Bridge, House, Pit, Spectator, Stand, Tree

### Community 247 - "SendStream"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

### Community 249 - "Condvar"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 252 - "scroll.rs"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 253 - "share_audio.rs"
Cohesion: 0.43
Nodes (4): chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx()

### Community 255 - "Item"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 256 - "AtomicBool"
Cohesion: 0.29
Nodes (7): on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 257 - "fuzzy.rs"
Cohesion: 0.24
Nodes (9): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), fuzzy_score_song(), is_word_boundary(), match_token() (+1 more)

### Community 258 - "Selection"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 259 - "draw_surface/tests.rs"
Cohesion: 0.50
Nodes (4): ANDROID_NDK, ANDROID_NDK_ROOT, build_opus(), build-apk.sh script

### Community 260 - "FilesWindow"
Cohesion: 0.70
Nodes (5): install_target(), Target, Apk, AppImage, Installer

### Community 262 - "ChatRow"
Cohesion: 0.60
Nodes (3): media_chunk_aad(), media_chunk_aead_detects_reordering_and_truncation(), media_chunk_nonce()

### Community 263 - "super"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 264 - "draw/selection.rs"
Cohesion: 0.67
Nodes (3): pick_files(), pick_file(), pick_files()

### Community 275 - "src/coop/view.rs"
Cohesion: 0.09
Nodes (13): Clock, countdowns(), DeadlineKey, hat_rows(), learn(), left(), move_row(), nickname() (+5 more)

## Knowledge Gaps
- **958 isolated node(s):** `Play`, `Shutdown`, `MusicBotEngine`, `Done`, `Failed` (+953 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2817 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **151 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `hotkeys/linux.rs` to `ClientError`, `settings.rs`, `normalizer.rs`, `SharedString`, `ControllerState`, `env`, `ActivateHandler`, `publish-release`, `src/coop/tests.rs`, `DrawGameApp.tsx`, `src/controller.rs`, `default.json`, `arc`, `mumina_ffmpeg.cpp`, `words.rs`, `NetError`, `mixer.rs`, `path`, `controller/racing/mod.rs`, `settings.rs`, `ServerError`, `voice_loopback.rs`, `session.rs`, `NetError`, `encoder.rs`, `duration`, `framing.rs`, `ServerError`, `collaboration/coop.rs`, `ControlMessage`, `model_auto_install.rs`, `voice_loopback.rs`, `duration`, `ui/build.rs`, `ModelAutoInstallState`, `Receiver`, `VideoPull`, `mumina-protocol/src/lib.rs`, `mumina-protocol/src/video.rs`, `SessionId`, `pixels.rs`, `VideoFlags`, `music/controller.rs`, `panel_publish.rs`, `BotPanels`, `.update`, `SinkState`, `MfmInfo`, `VoiceDatagram`, `ShareAudioRx`, `DrawWordListResponse`, `share_audio_rx.rs`, `F`, `pathbuf`, `MusicRequest`, `x11.rs`, `instant`, `tests.rs`, `WatchPartyRegistry`, `MusicRequest`, `ClientSnapshot`?**
  _High betweenness centrality (0.087) - this node is a cross-community bridge._
- **Are the 59 inferred relationships involving `App` (e.g. with `CoopUi` and `DrawUi`) actually correct?**
  _`App` has 59 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Play`, `Shutdown`, `MusicBotEngine` to the rest of the system?**
  _958 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `desktop/src/coop/roam.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0975609756097561 - nodes in this community are weakly interconnected._
- **Why does `App` connect `session.rs` to `desktop/src/coop/roam.rs`, `MediaAudioShared`, `ClientError`, `publish-release`, `files/mod.rs`, `v0.1.0-alpha.2.md`, `src/coop/view.rs`, `style.rs`, `dpdfnet_controller.rs`, `framing.rs`, `fuzzy.rs`, `mixer.rs`, `media_pump.rs`, `VideoError`, `v0.1.0-alpha.1.md`, `TofuProbePolicy`, `mumina-client-core`, `build-appimage.sh`, `share_audio/mod.rs`, `VideoSink`, `music/window.rs`, `model_install.rs`, `Sender`, `SessionEvent`, `draw.rs`, `ClipboardAttachment`, `src/sound.rs`, `desktop/src/coop/mod.rs`, `MusicRequest`, `package-desktop`, `MusicTrack`, `desktop/src/video.rs`, `ClientSnapshot`, `coop/battle.rs`?**
  _High betweenness centrality (0.083) - this node is a cross-community bridge._
- **Should `MediaAudioShared` be split into smaller, more focused modules?**
  _Cohesion score 0.05318352059925094 - nodes in this community are weakly interconnected._
- **Why does `ClientError` connect `settings.rs` to `ClientError`, `SharedString`, `ControllerState`, `src/controller.rs`, `model_install.rs`, `path`, `controller/racing/mod.rs`, `ServerError`, `write_cbor_frame`, `NetError`, `duration`, `ClientController`, `mixer.rs`, `blobs.rs`, `clipboard.rs`, `build-appimage.sh`, `ModelAutoInstallState`, `manifest.json`, `store.rs`, `ClientEngine`, `on`, `ControllerEvent`, `SessionId`, `DecodedPixelFormat`, `BotPanels`, `MffEncoderConfig`, `MediaDecoder`, `tests.rs`, `mumina-client-core/src/lib.rs`, `Bytes`, `ClientSnapshot`?**
  _High betweenness centrality (0.050) - this node is a cross-community bridge._