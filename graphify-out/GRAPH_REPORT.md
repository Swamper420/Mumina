# Graph Report - Mumina  (2026-12-18)

## Corpus Check
- 338 files · ~392,277 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 151 file(s) not represented in the graph (top: .opus 74, .slint 59, (none) 4)
- WARNING: 151 of 675 files seen (22%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 7969 nodes · 20958 edges · 360 communities (216 shown, 144 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 1094 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `eda6cd47`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- NetError
- format_cert_fingerprint
- ControlMessage
- App
- panel_publish.rs
- mumina-net/src/lib.rs
- .social_db
- .state
- share_audio/linux.rs
- src/controller.rs
- mumina-client-core/src/draw_game.rs
- screenshot.rs
- music/window.rs
- workers.rs
- mumina-protocol/src/lib.rs
- mumina-protocol/src/bot_panel.rs
- src/controller.rs
- music/window.rs
- media_player/session.rs
- sender.rs
- FilesUi
- BotPanelResponse
- ScreenSource
- ShareAudioCapture
- MusicSource
- server.rs
- ControlMessage
- mumina-net/src/lib.rs
- ServerStore
- bot.rs
- mumina-client-core/src/watch_party.rs
- hotkeys/linux.rs
- pixels.rs
- settings_ui.rs
- App
- instant
- mumina-protocol/src/lib.rs
- models.rs
- media_player/mod.rs
- AtomicBool
- CachedTrack
- mumina-protocol/src/lib.rs
- blobs.rs
- DrawOp
- hotkeys/linux.rs
- PasteMask
- arc
- ffmpeg.rs
- ClientSession
- blobs.rs
- draw/window.rs
- src/view.rs
- YtDlpResolver
- mumina-audio/src/lib.rs
- ServerError
- BotPanelResponse
- draw.rs
- super
- serialize
- .render
- AttachmentMetaDto
- runtime.rs
- stats.rs
- mumina-client-core/src/clipboard.rs
- words.rs
- Origin
- screen_share.rs
- store/draw_word_lists.rs
- MusicSource
- deserialize
- media_player/mod.rs
- CachedTrack
- MusicRequest
- BotEvent
- share_audio/mod.rs
- CameraPreview
- ChatMessageDto
- ClientSnapshot
- PublicKeyBytes
- mumina-client-core/src/bot_panel.rs
- ShareAudioRx
- desktop/src/video.rs
- draw.rs
- PublicKeyBytes
- pine_bay
- mumina-protocol/src/lib.rs
- BotCommand
- thumb.rs
- workers.rs
- racing/render.rs
- StreamKind
- messages.rs
- mixer.rs
- ServerState
- mumina_bot_bridge.rs
- pathbuf
- share.rs
- mentions.rs
- mumina-client-core/src/draw_game.rs
- mumina-racing/src/tests.rs
- music/controller.rs
- cue_player.rs
- StorageKey
- HotkeyBackendStatus
- BotCommand
- youtube_topic.rs
- ClientSession
- mixer.rs
- HotkeyBackend
- desktop/src/music/mod.rs
- Origin
- mumina-crypto/src/lib.rs
- mumina-audio/src/lib.rs
- desktop/src/chat.rs
- BoxFuture
- StereoResampler
- upload.rs
- share_audio/linux.rs
- Thumbs
- src/connect.rs
- DecodedPixelFormat
- VideoSink
- ClientController
- write_cbor_frame
- DrawGameRequest
- VideoSink
- receive_drop
- android/mod.rs
- bot_e2e.rs
- MusicSource
- workers.rs
- IdentityKeypair
- bot_e2e.rs
- cues/mod.rs
- settings_map.rs
- media_player/mod.rs
- mumina-client-core/src/lib.rs
- Draft
- mumina-bot/src/music/mod.rs
- share_audio/mod.rs
- Selection
- src/racing/mod.rs
- collaboration/racing.rs
- .verify_server_cert
- VideoSink
- ServerConfig
- pathbuf
- music/controller.rs
- mumina_music_bot.rs
- ytdlp.rs
- ProtocolError
- duration
- bridge_e2e.rs
- mentions.rs
- CachedTrack
- src/signature.rs
- receive_drop
- pixels.rs
- share_audio.rs
- thumb.rs
- AppCapture
- share_audio/linux.rs
- model_auto_install.rs
- include
- protocol.rs
- fuzzy.rs
- MuminaServer
- GameEffect
- mumina-update/src/state.rs
- files/window.rs
- BridgeCommand
- jvm.rs
- super
- tests/media_playback.rs
- VideoError
- componenthandle
- ClientController
- DrawTurnEndReason
- desktop/src/lib.rs
- UpdateError
- ShareAudioRx
- trails.rs
- ControllerEvent
- cue_player.rs
- media_player/session.rs
- ShareAudioCapture
- bridge/mod.rs
- models.rs
- thumbnails.rs
- fuzzy.rs
- IdentityKeypair
- duration
- VoiceFlags
- ClientController
- duration
- music/download.rs
- tests/signature.rs
- encode_cbor_frame
- desktop/build.rs
- connect_cancel.rs
- emoji.rs
- store/tests.rs
- VideoError
- .bot_panel_request
- message_aead_round_trip_and_aad_binding
- thumbnails.rs
- validate
- thumb_cache.rs
- collaboration/draw_game.rs
- .start
- LinuxHotkeyMode
- .encrypt_draw_words
- draw_mask.rs
- SocketAddr
- camera.rs
- tests/signature.rs
- MediaPlayerOptions
- Receiver
- smooth.rs
- next_event_matching
- Surface
- build-ffmpeg.sh
- build-appimage.sh
- mumina-protocol/src/racing.rs
- attach
- controller/racing/mod.rs
- Target
- ServerError
- course.rs
- .decrypt_media_chunk
- message_aead_round_trip_and_aad_binding

## God Nodes (most connected - your core abstractions)
1. `App` - 399 edges
2. `ClientError` - 260 edges
3. `SessionId` - 238 edges
4. `ChannelId` - 188 edges
5. `BotError` - 151 edges
6. `ServerError` - 126 edges
7. `ClientSession` - 104 edges
8. `ControlMessage` - 96 edges
9. `PublicKeyBytes` - 90 edges
10. `Bot` - 90 edges

## Surprising Connections (you probably didn't know these)
- `patches_only_touch_overlapping_tiles()` --calls--> `harbor_loop()`  [INFERRED]
  apps/desktop/src/racing/course.rs → crates/mumina-racing/src/circuits.rs
- `project()` --calls--> `elevation()`  [INFERRED]
  apps/desktop/src/racing/render.rs → crates/mumina-racing/src/track.rs
- `terrain()` --calls--> `cell()`  [INFERRED]
  apps/desktop/src/racing/render.rs → crates/mumina-racing/src/track.rs
- `terrain()` --calls--> `surface()`  [INFERRED]
  apps/desktop/src/racing/render.rs → crates/mumina-racing/src/track.rs
- `default_circuit_and_blank_editor_are_1500_by_800_pixels()` --calls--> `harbor_loop()`  [INFERRED]
  apps/desktop/src/racing/render.rs → crates/mumina-racing/src/circuits.rs

## Import Cycles
- 1-file cycle: `crates/mumina-server/src/store/video_emoji.rs -> crates/mumina-server/src/store/video_emoji.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/racing/mod.rs -> crates/mumina-client-core/src/controller/racing/sound.rs -> crates/mumina-client-core/src/controller/racing/mod.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session/types.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/video.rs -> crates/mumina-protocol/src/lib.rs`

## Communities (360 total, 144 thin omitted)

### Community 0 - "NetError"
Cohesion: 0.08
Nodes (21): ClientSession, bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), recv_voice_datagram(), send_voice_datagram() (+13 more)

### Community 1 - "format_cert_fingerprint"
Cohesion: 0.14
Nodes (28): admin_moderation_mute_move_and_kick(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads(), streaming_media_player_plays_and_seeks_over_chunked_download() (+20 more)

### Community 2 - "ControlMessage"
Cohesion: 0.04
Nodes (88): ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelCreated, ChannelDeleted, ChannelsReordered, ChannelUpdated (+80 more)

### Community 3 - "App"
Cohesion: 0.05
Nodes (40): on_intent(), App, install(), on_event(), start_event_pump(), on_deleted(), ClipboardUi, on_window_event() (+32 more)

### Community 4 - "panel_publish.rs"
Cohesion: 0.04
Nodes (31): ChatHistoryPageView, SavedMediaInfo, ClientController, ClientController, ClientController, ClientError, Audio, AuthRejected (+23 more)

### Community 5 - "mumina-net/src/lib.rs"
Cohesion: 0.09
Nodes (19): build_server_config(), build_tofu_client_config(), build_tofu_client_config_with_options(), cert_gen_and_quic_configs_build(), client_transport_config(), client_transport_options_build_for_boundaries(), ClientTransportOptions, DEFAULT_KEEPALIVE_SECS (+11 more)

### Community 6 - ".social_db"
Cohesion: 0.18
Nodes (9): ChannelReadState, emoji_hash(), fake_png(), identity_mentions_receipts_and_custom_reaction_permissions(), is_valid_image_frame(), read_state_for_channel(), ServerStore, references_require_live_messages_in_the_same_channel() (+1 more)

### Community 7 - ".state"
Cohesion: 0.12
Nodes (7): ImportRun, MusicWin, MusicWin, MusicWin, looks_like_link(), MusicWin, sync()

### Community 8 - "share_audio/linux.rs"
Cohesion: 0.04
Nodes (61): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+53 more)

### Community 9 - "src/controller.rs"
Cohesion: 0.06
Nodes (35): BotError, Audio, Config, Crypto, FingerprintMismatch, Io, NotInChannel, Rejected (+27 more)

### Community 10 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.05
Nodes (37): configure_portal_output(), extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_x11_regions(), next_token() (+29 more)

### Community 11 - "screenshot.rs"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 12 - "music/window.rs"
Cohesion: 0.08
Nodes (33): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+25 more)

### Community 13 - "workers.rs"
Cohesion: 0.04
Nodes (35): AudioCueHandle, AudioEngineConfig, DenoiserEngineConfig, PlaybackCommand, Clear, PlayCue, PushPacket, RemoveSender (+27 more)

### Community 14 - "mumina-protocol/src/lib.rs"
Cohesion: 0.05
Nodes (30): BotAudioMode, MusicStereo, VoiceMono, ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES (+22 more)

### Community 15 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.10
Nodes (16): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CachedTrack, CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), migrate_tracks_columns(), move_file() (+8 more)

### Community 16 - "src/controller.rs"
Cohesion: 0.03
Nodes (67): LiveAudioParams, audio_config(), ClientController, live_params_from_settings(), ClientController, connect_resolved_addrs(), ConnectAttemptOutcome, Connected (+59 more)

### Community 17 - "music/window.rs"
Cohesion: 0.04
Nodes (54): download(), ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name() (+46 more)

### Community 18 - "media_player/session.rs"
Cohesion: 0.24
Nodes (9): apply_command(), AudioSink, decode_loop(), decode_one(), Decoding, flush_pending_audio(), PlaybackClock, PlayerState (+1 more)

### Community 19 - "sender.rs"
Cohesion: 0.07
Nodes (25): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+17 more)

### Community 20 - "FilesUi"
Cohesion: 0.07
Nodes (59): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+51 more)

### Community 21 - "BotPanelResponse"
Cohesion: 0.16
Nodes (15): MusicBotEngine, done(), failed(), plural(), MusicBotEngine, MusicBotEngine, read_song_chunk(), song_chunks_cover_the_file_exactly() (+7 more)

### Community 22 - "ScreenSource"
Cohesion: 0.07
Nodes (31): Camera, list(), open(), pipeline_delivers_rgb_and_stops(), list_linux_sources(), list_x11_monitors(), list_screen_sources(), open_screen_capturer() (+23 more)

### Community 23 - "ShareAudioCapture"
Cohesion: 0.09
Nodes (7): open_share_audio(), ShareAudioCapture, ActiveLocalShare, ClientController, ClientController, OpenedShareAudio, ShareAudioRequest

### Community 24 - "MusicSource"
Cohesion: 0.14
Nodes (10): After, MusicWin, MusicSource, History, Library, Link, Playlist, PlaylistItem (+2 more)

### Community 25 - "server.rs"
Cohesion: 0.07
Nodes (17): read_video_frame(), deliver(), event(), handle_draw_game_request(), Outbound, ServerState, spawn_draw_game_ticker(), TICK_INTERVAL (+9 more)

### Community 26 - "ControlMessage"
Cohesion: 0.06
Nodes (31): MusicRequest, AddToPlaylist, ChannelReleases, ClearQueue, CreatePlaylist, CreatePlaylistFromLink, DeletePlaylist, Enqueue (+23 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 28 - "ServerStore"
Cohesion: 0.11
Nodes (15): HistoryQuery, After, Around, Before, Pinned, Search, ChunkUploadHeader, handle_word_lists_stream() (+7 more)

### Community 29 - "bot.rs"
Cohesion: 0.04
Nodes (45): cue_for_id(), wire(), SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend (+37 more)

### Community 30 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.10
Nodes (19): PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone() (+11 more)

### Community 31 - "hotkeys/linux.rs"
Cohesion: 0.10
Nodes (14): duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), PlaybackStatus, Loading, Paused, Playing, Stopped (+6 more)

### Community 32 - "pixels.rs"
Cohesion: 0.17
Nodes (12): frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_decoded(), frame(), FULL_IMAGE_H, FULL_IMAGE_W (+4 more)

### Community 33 - "settings_ui.rs"
Cohesion: 0.06
Nodes (48): open_path(), apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels() (+40 more)

### Community 35 - "instant"
Cohesion: 0.09
Nodes (34): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+26 more)

### Community 36 - "mumina-protocol/src/lib.rs"
Cohesion: 0.08
Nodes (38): ChatPost, EMOJI_SIDE, EmojiSummary, MAX_EMOJI_BYTES, MAX_EMOJI_DURATION_MS, MAX_EMOJI_FRAMES, MAX_EMOJI_VIDEO_SOURCE_MS, MessageEdit (+30 more)

### Community 37 - "models.rs"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+13 more)

### Community 38 - "media_player/mod.rs"
Cohesion: 0.07
Nodes (19): ClientController, MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerCommand (+11 more)

### Community 39 - "AtomicBool"
Cohesion: 0.10
Nodes (30): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase() (+22 more)

### Community 40 - "CachedTrack"
Cohesion: 0.16
Nodes (27): SharedFileDto, chat_attachments_are_listed_while_their_message_lives(), check_manage(), duplicate_uploads_with_same_content_are_listed_once(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions(), LIBRARY_EVENT_CAPACITY (+19 more)

### Community 41 - "mumina-protocol/src/lib.rs"
Cohesion: 0.09
Nodes (18): ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownStreamKind, UnknownVideoCodec, UnsupportedVersion (+10 more)

### Community 42 - "blobs.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 43 - "DrawOp"
Cohesion: 0.07
Nodes (36): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, MAX_OP_POINTS, SUB, WHITE (+28 more)

### Community 44 - "hotkeys/linux.rs"
Cohesion: 0.16
Nodes (8): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop()

### Community 45 - "PasteMask"
Cohesion: 0.13
Nodes (15): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+7 more)

### Community 46 - "arc"
Cohesion: 0.13
Nodes (3): library(), Lobby, Snapshot

### Community 47 - "ffmpeg.rs"
Cohesion: 0.08
Nodes (40): attach_path(), attachment_at(), download_decoded(), find_attachment_by_id(), FULL_H, FULL_W, install(), load_thumb() (+32 more)

### Community 48 - "ClientSession"
Cohesion: 0.02
Nodes (51): ClientSession, ConnectParams, PendingEditHistoryMap, PendingHistoryMap, PendingPosts, ReceivedVideoFrame, SessionEvent, AvatarChanged (+43 more)

### Community 49 - "blobs.rs"
Cohesion: 0.08
Nodes (30): chunked_media_frames_round_trip(), ChunkedUploadInit, ChunkedUploadInitResponse, Deduplicated, Err, Ready, ChunkUploadAck, Accepted (+22 more)

### Community 50 - "draw/window.rs"
Cohesion: 0.05
Nodes (30): DrawUi, PALETTE, DrawUi, W, attach(), back(), detach(), invite() (+22 more)

### Community 51 - "src/view.rs"
Cohesion: 0.10
Nodes (30): apply_status(), seek(), seek_relative(), start_pump(), clock(), close_all(), close_player(), control() (+22 more)

### Community 52 - "YtDlpResolver"
Cohesion: 0.19
Nodes (8): find_downloaded_thumbnail(), summarize_stderr(), validate_media_url(), YtDlpConfig, YtDlpResolver, releases_of(), topic_channel_lists_albums_beyond_the_home_shelf(), topic_channel_lists_its_albums()

### Community 53 - "mumina-audio/src/lib.rs"
Cohesion: 0.05
Nodes (30): AudioDeviceInfo, bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), DEFAULT_DPDFNET_MODEL, Denoiser (+22 more)

### Community 54 - "ServerError"
Cohesion: 0.09
Nodes (22): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+14 more)

### Community 55 - "BotPanelResponse"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 56 - "draw.rs"
Cohesion: 0.12
Nodes (27): ensure_unzoomed(), GetCursorPos(), hwnd(), in_ptt_channel(), install(), install_native_events(), is_printable(), is_zoomed() (+19 more)

### Community 57 - "super"
Cohesion: 0.06
Nodes (14): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), connect_one() (+6 more)

### Community 58 - "serialize"
Cohesion: 0.07
Nodes (38): encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, SharePipelineParams, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates() (+30 more)

### Community 59 - ".render"
Cohesion: 0.14
Nodes (5): FilesUi, FilesUi, on_snapshot(), open(), save()

### Community 60 - "AttachmentMetaDto"
Cohesion: 0.18
Nodes (8): AttachmentMetaDto, decode_attachment_meta(), generate_media_id(), load_attachment_meta_in_tx(), sanitize_filename(), sanitize_mime_type(), ServerStore, StoredAttachmentMeta

### Community 61 - "runtime.rs"
Cohesion: 0.07
Nodes (20): AudioDeviceInventory, list_audio_devices(), to_chat_message_view(), peer_join_channel_cue(), ClientController, DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms() (+12 more)

### Community 62 - "stats.rs"
Cohesion: 0.13
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.09
Nodes (37): History, history_groups_typing(), Local, ViewerState, ARCHIVE, AUDIO, CATEGORIES, counts() (+29 more)

### Community 64 - "words.rs"
Cohesion: 0.08
Nodes (31): MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS, MAX_DRAW_OPS_PER_BATCH, MAX_DRAW_WORD_CHARS, MAX_SAVEABLE_WORDS, CHOOSE_TIME, CustomWord, MAX_CUSTOM_WORDS_TOTAL (+23 more)

### Community 65 - "Origin"
Cohesion: 0.27
Nodes (3): MusicBotEngine, Origin, Panel

### Community 66 - "screen_share.rs"
Cohesion: 0.09
Nodes (35): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+27 more)

### Community 67 - "store/draw_word_lists.rs"
Cohesion: 0.13
Nodes (26): label(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save (+18 more)

### Community 68 - "MusicSource"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 69 - "deserialize"
Cohesion: 0.10
Nodes (28): BotPanel, Music, BotPanelEntry, BotPanelFrame, Error, Incoming, Publish, Removed (+20 more)

### Community 70 - "media_player/mod.rs"
Cohesion: 0.08
Nodes (18): HIGHLIGHT, HIGHLIGHT_ALPHA, highlight(), image(), lasso_commands(), lasso_loop_closes_and_highlight_follows_the_mask(), composer_previews_mentions_and_emoji(), Headless (+10 more)

### Community 71 - "CachedTrack"
Cohesion: 0.07
Nodes (46): status_code(), MAX_QUEUE, only_real_changes_and_seeks_republish(), panel(), playlist_links_are_told_apart_from_songs_in_a_playlist(), artist(), cached_track_view(), DRIFT_MS (+38 more)

### Community 72 - "MusicRequest"
Cohesion: 0.13
Nodes (5): DrawGame, Effects, Player, remaining_ms(), WordPick

### Community 73 - "BotEvent"
Cohesion: 0.12
Nodes (17): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+9 more)

### Community 74 - "share_audio/mod.rs"
Cohesion: 0.11
Nodes (17): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+9 more)

### Community 75 - "CameraPreview"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 76 - "ChatMessageDto"
Cohesion: 0.15
Nodes (17): to_view(), ChatMessageDto, Mention, Reaction, ReplyPreview, can_manage_shared_file(), PublicKeyBytes, ServerStore (+9 more)

### Community 78 - "PublicKeyBytes"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 79 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.06
Nodes (28): CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, VoiceChunk, BotPanels, BotPanelsStatus, Failed, Loading, Ready (+20 more)

### Community 80 - "ShareAudioRx"
Cohesion: 0.25
Nodes (4): decodes_packets_and_tracks_levels(), Inner, Level, ShareAudioRx

### Community 81 - "desktop/src/video.rs"
Cohesion: 0.19
Nodes (9): MAX_H, MAX_W, pull_loop(), set_focus(), show_frame(), start_viewer(), sync(), VideoUi (+1 more)

### Community 82 - "draw.rs"
Cohesion: 0.05
Nodes (43): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, MAX_DIAMETER_PX, sanitize_op(), age_phase(), canvas_follows_turns_and_view_ages_timers() (+35 more)

### Community 83 - "PublicKeyBytes"
Cohesion: 0.13
Nodes (34): Client, album_lockup(), ALBUM_PLAYLIST_PREFIX, album_url(), BROWSER_USER_AGENT, collect_albums(), collect_continuation_tokens(), collect_named() (+26 more)

### Community 84 - "pine_bay"
Cohesion: 0.18
Nodes (26): problems(), blank(), clicking_a_road_spans_it_across_the_direction_of_travel(), crowd_brush_spaces_fans_and_fill_floods_one_region(), dragged_gate_is_one_edit_and_can_be_erased_in_the_middle(), move_tool_drags_props_start_and_gate_ends(), problems_list_what_is_missing(), smoothing_levels_a_spike() (+18 more)

### Community 85 - "mumina-protocol/src/lib.rs"
Cohesion: 0.06
Nodes (34): ChatFrame, AvatarChanged, Committed, CreateVideoEmoji, DeleteMessage, EditHistory, EditMessage, Error (+26 more)

### Community 86 - "BotCommand"
Cohesion: 0.10
Nodes (28): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+20 more)

### Community 87 - "thumb.rs"
Cohesion: 0.12
Nodes (8): CUSHION_MS, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player, ShareAudioStats, spawn_player(), MAX_BACKLOG_SAMPLES

### Community 88 - "workers.rs"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 89 - "racing/render.rs"
Cohesion: 0.08
Nodes (31): Layout, Storage, body(), BODY_H, BODY_PPM, BODY_W, Canvas, car() (+23 more)

### Community 90 - "StreamKind"
Cohesion: 0.15
Nodes (12): StreamKind, BotPanel, Chat, Control, DrawWordLists, Files, MediaDownloadChunked, MediaThumbnail (+4 more)

### Community 91 - "messages.rs"
Cohesion: 0.11
Nodes (7): MAX_MESSAGE_ATTACHMENTS, migrate_channel_positions(), RawMessageRow, encrypted_library_survives_restart_and_enforces_identity(), handle(), migrate(), ServerStore

### Community 92 - "mixer.rs"
Cohesion: 0.07
Nodes (26): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+18 more)

### Community 93 - "ServerState"
Cohesion: 0.12
Nodes (13): ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 94 - "mumina_bot_bridge.rs"
Cohesion: 0.14
Nodes (5): DrawingSurface, js_round(), DrawingSurface, Rect, js_rounding_matches_math_round()

### Community 95 - "pathbuf"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 96 - "share.rs"
Cohesion: 0.10
Nodes (18): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+10 more)

### Community 97 - "mentions.rs"
Cohesion: 0.11
Nodes (24): on_snapshot(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+16 more)

### Community 98 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.08
Nodes (18): Dropped, is_would_block(), MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, poll_readable(), READ_TIMEOUT (+10 more)

### Community 99 - "mumina-racing/src/tests.rs"
Cohesion: 0.07
Nodes (39): SPECTATOR_RADIUS, drive(), DT, GRAVITY, handling(), road(), submerge(), traction() (+31 more)

### Community 100 - "music/controller.rs"
Cohesion: 0.15
Nodes (10): MusicBotEngine, Chat, entry_from_saved(), entry_from_cached(), entry_from_resolved(), is_slow(), MAX_CONSECUTIVE_ERRORS, MusicBotEngine (+2 more)

### Community 101 - "cue_player.rs"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 102 - "StorageKey"
Cohesion: 0.16
Nodes (12): attachment_meta_aead_round_trip_and_aad_binding(), CryptoError, DecryptFailed, EncryptFailed, InvalidSignature, Io, dek_wrapping_round_trip_and_aad_binding(), media_thumbnail_aead_round_trip_and_aad_binding() (+4 more)

### Community 103 - "HotkeyBackendStatus"
Cohesion: 0.22
Nodes (9): create_hotkey_backend(), HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind(), ManualHotkeyBackend, normalize_keybind() (+1 more)

### Community 104 - "BotCommand"
Cohesion: 0.12
Nodes (26): ART_PX, bar_request(), install(), Local, MusicUi, on_changed(), on_snapshot(), parse_thumb_id() (+18 more)

### Community 105 - "youtube_topic.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 106 - "ClientSession"
Cohesion: 0.15
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 107 - "mixer.rs"
Cohesion: 0.12
Nodes (13): DecodedFrame, DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED (+5 more)

### Community 108 - "HotkeyBackend"
Cohesion: 0.22
Nodes (5): HotkeyBackend, create_windows_backend(), GetAsyncKeyState(), keybind_to_vk(), Win32HotkeyBackend

### Community 109 - "desktop/src/music/mod.rs"
Cohesion: 0.10
Nodes (31): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+23 more)

### Community 110 - "Origin"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 111 - "mumina-crypto/src/lib.rs"
Cohesion: 0.07
Nodes (13): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, AUTH_DOMAIN_SEPARATOR, cert_fingerprint_parse_round_trip(), PasswordHash, DEK_AAD_PREFIX, MEDIA_AAD_PREFIX (+5 more)

### Community 112 - "mumina-audio/src/lib.rs"
Cohesion: 0.14
Nodes (14): BRIDGE, CameraBridge, compose(), compose_draws_both_feeds(), convert(), DUAL, dual_layout_follows_display_rotation(), install() (+6 more)

### Community 113 - "desktop/src/chat.rs"
Cohesion: 0.05
Nodes (59): cancel_edit(), ChannelLog, ChatState, ensure_typing_expiry_timer(), fetch_page(), GROUP_MS, latest(), newer() (+51 more)

### Community 114 - "BoxFuture"
Cohesion: 0.17
Nodes (8): BoxFuture, ResolvedChannelReleases, DownloadedMedia, MediaResolver, ResolvedPlaylist, ResolvedTrack, MockResolver, synthetic_cover_jpeg()

### Community 115 - "StereoResampler"
Cohesion: 0.12
Nodes (13): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono() (+5 more)

### Community 116 - "upload.rs"
Cohesion: 0.13
Nodes (9): android_system_roots(), DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version() (+1 more)

### Community 117 - "share_audio/linux.rs"
Cohesion: 0.10
Nodes (10): attribute(), capture(), Devices, com, count, items, mf, mum_camera_list() (+2 more)

### Community 118 - "Thumbs"
Cohesion: 0.12
Nodes (14): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), show_status() (+6 more)

### Community 119 - "src/connect.rs"
Cohesion: 0.11
Nodes (27): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, display_fingerprint(), fingerprint_wrapping_preserves_all_digits() (+19 more)

### Community 120 - "DecodedPixelFormat"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 121 - "VideoSink"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 122 - "ClientController"
Cohesion: 0.15
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 123 - "write_cbor_frame"
Cohesion: 0.05
Nodes (33): DownloadedMedia, ClientController, Seek, download_bytes_chunked(), download_to_path_chunked(), read_exact_from_recv(), MAX_RESUME_ATTEMPTS, RateLimiter (+25 more)

### Community 124 - "DrawGameRequest"
Cohesion: 0.12
Nodes (14): ClientController, DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join (+6 more)

### Community 125 - "VideoSink"
Cohesion: 0.33
Nodes (13): mumina-android, mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net (+5 more)

### Community 127 - "android/mod.rs"
Cohesion: 0.11
Nodes (18): call_void(), public_dir(), set_activity(), init(), move_to_background(), notify(), on_back(), on_focus_changed() (+10 more)

### Community 129 - "bot_e2e.rs"
Cohesion: 0.11
Nodes (16): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+8 more)

### Community 130 - "MusicSource"
Cohesion: 0.20
Nodes (6): Bundle, .ALL, Bot, Server, bundle_relative(), extract()

### Community 131 - "workers.rs"
Cohesion: 0.10
Nodes (6): Callback, ended, ready, refs, sample, STDMETHODCALLTYPE

### Community 132 - "IdentityKeypair"
Cohesion: 0.08
Nodes (23): default-days, semver-major-days, semver-minor-days, semver-patch-days, patterns, github-actions, rust-minor-and-patch, slint (+15 more)

### Community 133 - "bot_e2e.rs"
Cohesion: 0.14
Nodes (24): package-server-linux, steps, steps, if, name, runs-on, steps, steps (+16 more)

### Community 134 - "cues/mod.rs"
Cohesion: 0.10
Nodes (29): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+21 more)

### Community 135 - "settings_map.rs"
Cohesion: 0.11
Nodes (35): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+27 more)

### Community 136 - "media_player/mod.rs"
Cohesion: 0.19
Nodes (8): BOT_SAMPLE_RATE_HZ, Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 137 - "mumina-client-core/src/lib.rs"
Cohesion: 0.04
Nodes (60): ChatMessageDeletedEvent, check_media_compatibility(), decode_local_video_preview_rgba(), decode_still_image_rgba(), frame_level(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection (+52 more)

### Community 138 - "Draft"
Cohesion: 0.06
Nodes (37): Area, auto_gate(), Damage, Area, Full, None, Draft, extent() (+29 more)

### Community 139 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.16
Nodes (5): chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub

### Community 140 - "share_audio/mod.rs"
Cohesion: 0.10
Nodes (16): list_share_audio_apps(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, share_audio_support(), ShareAudioDecoder (+8 more)

### Community 141 - "Selection"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 142 - "src/racing/mod.rs"
Cohesion: 0.05
Nodes (20): Game, refresh_library(), server(), wire(), Game, install(), line(), ordinal() (+12 more)

### Community 143 - "collaboration/racing.rs"
Cohesion: 0.09
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 145 - "VideoSink"
Cohesion: 0.23
Nodes (8): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), Decoded, Encoded, VideoSink

### Community 146 - "ServerConfig"
Cohesion: 0.09
Nodes (21): name, runs-on, steps, jobs, cargo-audit, name, on, pull_request (+13 more)

### Community 148 - "music/controller.rs"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 149 - "mumina_music_bot.rs"
Cohesion: 0.18
Nodes (7): Cli, main(), pick_channel(), run_session(), MusicBotCore, MusicEngineConfig, PreviewThumbCache

### Community 150 - "ytdlp.rs"
Cohesion: 0.27
Nodes (12): make_canonical_key(), json_entry_to_track(), parse_playlist_json(), parse_search_results_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json(), pick_thumbnail_url(), ReleaseSource (+4 more)

### Community 151 - "ProtocolError"
Cohesion: 0.22
Nodes (19): builds_channel_search_and_releases_urls(), clean_channel_name(), collect_release_entries(), json_entry_to_channel(), json_entry_to_release(), normalize_youtube_url(), parse_channel_releases_json(), parse_channel_search_json() (+11 more)

### Community 152 - "duration"
Cohesion: 0.11
Nodes (4): BytesVisitor, deserialize(), Item, serialize()

### Community 153 - "bridge_e2e.rs"
Cohesion: 0.16
Nodes (9): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone(), sine_frame(), temp_client_dir() (+1 more)

### Community 154 - "mentions.rs"
Cohesion: 0.12
Nodes (29): UiState, send_with_attachment(), Delivery, install(), Outgoing, prepare(), remember(), submit() (+21 more)

### Community 155 - "CachedTrack"
Cohesion: 0.14
Nodes (5): measure_track_loudness_db(), safe_file_stem(), AsyncMusicCache, DownloadOutcome, TrackDownloader

### Community 156 - "src/signature.rs"
Cohesion: 0.19
Nodes (6): VERSION_FILE, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 157 - "receive_drop"
Cohesion: 0.18
Nodes (18): escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len(), links_become_markdown_links() (+10 more)

### Community 158 - "pixels.rs"
Cohesion: 0.15
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 159 - "share_audio.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 160 - "thumb.rs"
Cohesion: 0.18
Nodes (9): decode_and_scale_to_jpeg(), fetch_preview_thumbnail(), MAX_PASSTHROUGH_BYTES, MAX_PREVIEW_DOWNLOAD_BYTES, MAX_PREVIEW_ENTRIES, MAX_THUMBNAIL_PX, PREVIEW_FETCH_TIMEOUT, scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists() (+1 more)

### Community 161 - "AppCapture"
Cohesion: 0.17
Nodes (11): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+3 more)

### Community 163 - "share_audio/linux.rs"
Cohesion: 0.12
Nodes (28): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+20 more)

### Community 164 - "model_auto_install.rs"
Cohesion: 0.57
Nodes (7): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), changing_models_during_install_checks_the_latest_selection(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 165 - "include"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 167 - "fuzzy.rs"
Cohesion: 0.27
Nodes (7): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size()

### Community 168 - "MuminaServer"
Cohesion: 0.21
Nodes (7): SharedFilesView, find(), shared_files_library_end_to_end(), temp_dir(), wait_for(), ServerConfig, MuminaServer

### Community 169 - "GameEffect"
Cohesion: 0.23
Nodes (3): app_project_dirs(), string_model(), sync_model()

### Community 170 - "mumina-update/src/state.rs"
Cohesion: 0.19
Nodes (6): Result, save_state(), bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE, UpdateState

### Community 171 - "files/window.rs"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 172 - "BridgeCommand"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 173 - "jvm.rs"
Cohesion: 0.20
Nodes (11): call_with_bool_string(), call_with_string(), call_with_strings(), HANDLES, JniResult, native_back(), native_files_picked(), native_focus_changed() (+3 more)

### Community 174 - "super"
Cohesion: 0.08
Nodes (20): choose(), range_toggle_and_reverse(), sync_models(), MediaUi, tab_labels(), apply_quality(), codec_text(), FRAME_RATES (+12 more)

### Community 175 - "tests/media_playback.rs"
Cohesion: 0.27
Nodes (14): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+6 more)

### Community 176 - "VideoError"
Cohesion: 0.08
Nodes (17): DecodedPicture, H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed (+9 more)

### Community 177 - "componenthandle"
Cohesion: 0.24
Nodes (8): CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS, on_chat_message(), preview_formats_text_attachments_and_truncates(), send_dbus_notification(), send_os_notification(), truncate_chars()

### Community 178 - "ClientController"
Cohesion: 0.12
Nodes (16): ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN (+8 more)

### Community 179 - "DrawTurnEndReason"
Cohesion: 0.17
Nodes (12): DrawTurnEndReason, AllGuessed, DrawerLeft, Skipped, TimeUp, DrawTurnScore, Phase, Choosing (+4 more)

### Community 180 - "desktop/src/lib.rs"
Cohesion: 0.43
Nodes (4): resource_dirs(), run(), run_android(), run_client()

### Community 181 - "UpdateError"
Cohesion: 0.15
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 183 - "trails.rs"
Cohesion: 0.17
Nodes (8): ink(), loose_tracks_rubber_and_gaps_in_flight(), SIDE, stained_tires_print_red_even_on_asphalt_and_fade(), sustained_skids_only_publish_changed_tiles(), Tile, tire(), Trails

### Community 185 - "cue_player.rs"
Cohesion: 0.12
Nodes (10): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+2 more)

### Community 186 - "media_player/session.rs"
Cohesion: 0.12
Nodes (16): MediaPlayerOptions, ABANDON_AFTER, AUDIO_LOW_MS, HARD_MAX_BYTES, HARD_MAX_FRAMES, IDLE_WAIT, MAX_QUEUED_FRAMES, open_audio() (+8 more)

### Community 188 - "ShareAudioCapture"
Cohesion: 0.16
Nodes (14): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+6 more)

### Community 189 - "bridge/mod.rs"
Cohesion: 0.05
Nodes (46): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+38 more)

### Community 190 - "models.rs"
Cohesion: 0.12
Nodes (19): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+11 more)

### Community 191 - "thumbnails.rs"
Cohesion: 0.12
Nodes (16): MAX_MEDIA_THUMBNAIL_BYTES, channel_crud_and_persistence(), media_streaming_encryption_tamper_detection_and_quota(), message_crud_pagination_and_encryption_at_rest(), resume_and_dedup_publish_only_on_commit(), temp_dir(), generate(), handle_thumbnail_stream() (+8 more)

### Community 192 - "fuzzy.rs"
Cohesion: 0.27
Nodes (8): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), is_word_boundary(), match_token(), within_one_edit()

### Community 193 - "IdentityKeypair"
Cohesion: 0.21
Nodes (7): auth_challenge_binds_nonce_and_cert(), build_auth_signing_input(), InvalidKey, identity_export_import_and_save_round_trip(), IdentityKeypair, verify_auth_challenge(), write_secret_file()

### Community 194 - "duration"
Cohesion: 0.07
Nodes (11): temp_dir(), wait_for(), identity_export_import_persists_and_rejects_invalid(), temp_dir(), DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, Cli, Command (+3 more)

### Community 195 - "VoiceFlags"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, steps (+4 more)

### Community 196 - "ClientController"
Cohesion: 0.08
Nodes (20): ClientController, VideoPull, Empty, Gone, VideoPullMode, Decoded, Encoded, connect() (+12 more)

### Community 197 - "duration"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 198 - "music/download.rs"
Cohesion: 0.18
Nodes (11): jobs, package-android, package-bot-linux, verify, name, runs-on, if, name (+3 more)

### Community 199 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 200 - "encode_cbor_frame"
Cohesion: 0.14
Nodes (21): a_full_queue_fits_in_one_frame(), a_full_song_chunk_fits_in_one_frame(), Music, frames_cbor_round_trip(), round_trip(), thumbnails_are_cbor_byte_strings(), track(), a_full_listing_page_fits_in_one_frame() (+13 more)

### Community 201 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

### Community 202 - "connect_cancel.rs"
Cohesion: 0.31
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 203 - "emoji.rs"
Cohesion: 0.12
Nodes (23): Catalog, change(), decode_frame(), emoji_cache_dir(), emoji_cache_path(), EmojiEntry, encode_png(), ensure_anim_timer() (+15 more)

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

### Community 209 - "validate"
Cohesion: 0.09
Nodes (27): ClientController, decode_track(), v72_circuit_loads_as_lines_and_unrotated_props(), v73_quarter_turns_convert_once(), Car, normal(), pair(), resolve() (+19 more)

### Community 210 - "thumb_cache.rs"
Cohesion: 0.25
Nodes (6): budget_and_server_isolation(), location(), MAX_BYTES, preview(), server_key(), trim()

### Community 211 - "collaboration/draw_game.rs"
Cohesion: 0.25
Nodes (8): MfmItem, audio, audio_frames, height, pts_ms, video, video_len, width

### Community 213 - "LinuxHotkeyMode"
Cohesion: 0.40
Nodes (5): LinuxHotkeyMode, Auto, Evdev, WaylandPortal, X11

### Community 216 - "draw_mask.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 217 - "SocketAddr"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 218 - "camera.rs"
Cohesion: 0.20
Nodes (5): Bridge, parse_lenses(), call_string(), resources_dir(), resource_dirs()

### Community 219 - "tests/signature.rs"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 222 - "MediaPlayerOptions"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 223 - "Receiver"
Cohesion: 0.50
Nodes (4): ANDROID_NDK, ANDROID_NDK_ROOT, build_opus(), build-apk.sh script

### Community 224 - "smooth.rs"
Cohesion: 0.07
Nodes (25): Paint, Driver, Mode, Local, Online, blend(), Entry, lobby_and_countdown_clear_the_online_timeline() (+17 more)

### Community 225 - "next_event_matching"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 334 - "mumina-protocol/src/racing.rs"
Cohesion: 0.04
Nodes (61): BRAKE, Event, Circuit, Error, Update, GAS, Gate, HEIGHT (+53 more)

### Community 341 - "controller/racing/mod.rs"
Cohesion: 0.20
Nodes (10): View, gear(), impacts_scale_with_speed_and_do_not_retrigger_on_repeat_updates(), Mixer, Output, passing_car_pans_and_doppler_changes_sign(), RaceSound, scene() (+2 more)

### Community 344 - "Target"
Cohesion: 0.43
Nodes (7): install_apk(), apply(), install_target(), Target, Apk, AppImage, Installer

### Community 348 - "ServerError"
Cohesion: 0.08
Nodes (23): init_data_dir(), load_cert_and_key(), ServerError, Crypto, InvalidConfig, Io, Net, Protocol (+15 more)

### Community 355 - "course.rs"
Cohesion: 0.15
Nodes (10): Course, grid(), patches_only_touch_overlapping_tiles(), split(), TILE, Tiles, Layout, Classic (+2 more)

### Community 363 - ".decrypt_media_chunk"
Cohesion: 0.60
Nodes (3): media_chunk_aad(), media_chunk_aead_detects_reordering_and_truncation(), media_chunk_nonce()

## Knowledge Gaps
- **806 isolated node(s):** `Fill`, `Raise`, `Lower`, `Smooth`, `Place` (+801 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2404 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **144 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `.state`, `mumina-client-core/src/lib.rs`, `src/racing/mod.rs`, `music/window.rs`, `FilesUi`, `MusicSource`, `mentions.rs`, `receive_drop`, `pixels.rs`, `bot.rs`, `settings_ui.rs`, `super`, `ffmpeg.rs`, `tests/media_playback.rs`, `componenthandle`, `draw/window.rs`, `src/view.rs`, `draw.rs`, `.render`, `store/draw_word_lists.rs`, `ClientController`, `media_player/mod.rs`, `emoji.rs`, `attach`, `draw.rs`, `desktop/src/video.rs`, `.start`, `mentions.rs`, `BotCommand`, `desktop/src/chat.rs`, `Thumbs`, `src/connect.rs`, `android/mod.rs`?**
  _High betweenness centrality (0.072) - this node is a cross-community bridge._
- **Are the 55 inferred relationships involving `App` (e.g. with `DrawUi` and `MusicUi`) actually correct?**
  _`App` has 55 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Fill`, `Raise`, `Lower` to the rest of the system?**
  _806 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `NetError` be split into smaller, more focused modules?**
  _Cohesion score 0.07926829268292683 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `ControlMessage` to `panel_publish.rs`, `mumina-client-core/src/lib.rs`, `mumina-bot/src/music/mod.rs`, `workers.rs`, `mumina-protocol/src/lib.rs`, `src/controller.rs`, `VideoSink`, `sender.rs`, `ShareAudioCapture`, `server.rs`, `mumina-client-core/src/watch_party.rs`, `mumina-protocol/src/lib.rs`, `DrawOp`, `arc`, `ClientSession`, `DrawTurnEndReason`, `serialize`, `runtime.rs`, `bridge/mod.rs`, `words.rs`, `duration`, `ClientController`, `deserialize`, `CachedTrack`, `MusicRequest`, `BotEvent`, `mumina-protocol/src/racing.rs`, `mumina-client-core/src/bot_panel.rs`, `ShareAudioRx`, `validate`, `draw.rs`, `controller/racing/mod.rs`, `thumb.rs`, `mixer.rs`, `ServerState`, `smooth.rs`, `mumina-racing/src/tests.rs`, `BotCommand`, `mixer.rs`, `Origin`, `write_cbor_frame`?**
  _High betweenness centrality (0.061) - this node is a cross-community bridge._
- **Should `format_cert_fingerprint` be split into smaller, more focused modules?**
  _Cohesion score 0.14439946018893388 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `panel_publish.rs` to `ControlMessage`, `.social_db`, `mumina-client-core/src/lib.rs`, `src/controller.rs`, `sender.rs`, `mumina_music_bot.rs`, `server.rs`, `ServerStore`, `mumina-client-core/src/watch_party.rs`, `App`, `mumina-protocol/src/lib.rs`, `CachedTrack`, `DrawOp`, `ClientSession`, `blobs.rs`, `VideoError`, `mumina-audio/src/lib.rs`, `serialize`, `AttachmentMetaDto`, `runtime.rs`, `bridge/mod.rs`, `mumina-client-core/src/clipboard.rs`, `duration`, `encode_cbor_frame`, `BotEvent`, `share_audio/mod.rs`, `ChatMessageDto`, `mumina-client-core/src/bot_panel.rs`, `draw.rs`, `mumina-protocol/src/lib.rs`, `thumb.rs`, `messages.rs`, `ServerError`, `BotCommand`, `desktop/src/chat.rs`, `write_cbor_frame`, `DrawGameRequest`?**
  _High betweenness centrality (0.048) - this node is a cross-community bridge._