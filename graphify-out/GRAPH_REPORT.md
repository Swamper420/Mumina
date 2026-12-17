# Graph Report - Mumina  (2026-12-17)

## Corpus Check
- 312 files · ~359,785 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 144 file(s) not represented in the graph (top: .opus 74, .slint 52, (none) 4)
- WARNING: 144 of 631 files seen (23%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 7391 nodes · 19394 edges · 349 communities (211 shown, 138 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 905 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `95e759a2`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientError
- .state
- mumina-crypto/src/lib.rs
- draw/window.rs
- panel_publish.rs
- FilesUi
- format_cert_fingerprint
- ChatMessageDto
- share_audio/linux.rs
- src/controller.rs
- ClientController
- mixer.rs
- music/window.rs
- mumina-protocol/src/video.rs
- mumina-protocol/src/lib.rs
- jvm.rs
- emoji.rs
- SharedFileView
- desktop/src/media.rs
- share_audio_rx.rs
- attach.rs
- HotkeyBackendStatus
- bridge/mod.rs
- AudioEngine
- ProtocolError
- SessionId
- ControlMessage
- mumina-net/src/lib.rs
- screen_share.rs
- bot.rs
- .state
- hotkeys/linux.rs
- VideoCodec
- bot_panels.rs
- App
- instant
- MusicRequest
- models.rs
- sender.rs
- AtomicBool
- FilesUi
- transfers.rs
- ServerError
- StreamKind
- ClientSession
- MusicRequest
- ClientController
- ffmpeg.rs
- ClientController
- screenshot.rs
- instant
- src/view.rs
- music/window.rs
- store/draw_word_lists.rs
- ServerError
- BotPanelResponse
- draw.rs
- BotPanelResponse
- pixels.rs
- ControlMessage
- share_audio/mod.rs
- path
- BotCommand
- mumina-client-core/src/clipboard.rs
- mumina-client-core/src/lib.rs
- BotPanels
- screen_share.rs
- capture/windows.rs
- MusicSource
- deserialize
- media_player/mod.rs
- CachedTrack
- MusicRequest
- updater.rs
- share_audio/mod.rs
- CameraPreview
- workers.rs
- ClientSnapshot
- rc
- decode_loop
- deserialize
- attach.rs
- match_token
- PublicKeyBytes
- draw.rs
- share_audio_rx.rs
- SocialEvent
- thumb.rs
- mumina_camera.cpp
- VideoError
- bridge_e2e.rs
- super
- cues/mod.rs
- ServerState
- mumina_bot_bridge.rs
- pathbuf
- share.rs
- mentions.rs
- mumina-client-core/src/draw_game.rs
- deserialize
- interactions.rs
- Thumbs
- share.rs
- emoji.rs
- mumina-crypto/src/lib.rs
- youtube_topic.rs
- ClientSession
- BotCommand
- x11.rs
- runtime.rs
- format_cert_fingerprint
- android/mod.rs
- MusicSource
- App
- PasteMask
- settings_map.rs
- upload.rs
- share_audio/linux.rs
- desktop/src/music/mod.rs
- shared_files.rs
- mumina-server/src/watch_party.rs
- VideoSink
- ClientController
- mumina-net/src/lib.rs
- ShareAudioCapture
- StorageKey
- ClipboardAttachment
- duration
- rc
- ModelRc
- MusicSource
- workers.rs
- BotCommand
- bot_e2e.rs
- decode_loop
- artist.rs
- media_player/mod.rs
- DrawUi
- HotkeyBackendStatus
- mumina-bot/src/music/mod.rs
- controller/bot_panel.rs
- MffEncoderConfig
- mumina-client-core/src/watch_party.rs
- PasteMask
- env
- bot_e2e.rs
- ServerConfig
- pathbuf
- settings_ui.rs
- mumina-client-core/src/chat.rs
- MediaPlayerInfo
- mumina_bot_bridge.rs
- encode_cbor_frame
- .social_db
- check_pinned_deps.py
- stats.rs
- receive_drop
- bridge/mod.rs
- share_audio.rs
- IdentityKeypair
- ytdlp_channels.rs
- messages.rs
- IdentityKeypair
- include
- bridge_e2e.rs
- fuzzy.rs
- Bundle
- GameEffect
- logging.rs
- super
- mumina-client-core/src/bot_panel.rs
- CueRouter
- TrackEntry
- tests/media_playback.rs
- DecodedPixelFormat
- runtime.rs
- desktop/build.rs
- camera.rs
- ClientController
- AppRun
- ShareAudioRx
- .connect
- ControllerEvent
- mumina-client-core/src/watch_party.rs
- controller/connect.rs
- PasteMask
- mumina_music_bot.rs
- sink.rs
- ClientController
- BridgeEvent
- VoiceFlags
- duration
- pathbuf
- thumbnails.rs
- ProtocolError
- ClientSnapshot
- super
- pathbuf
- store/tests.rs
- bot_song.rs
- thumbnails.rs
- DynamicImage
- collaboration/draw_game.rs
- server/video.rs
- WatchPartyAction
- thumb_cache.rs
- music/download.rs
- draw_mask.rs
- SocketAddr
- CameraPreview.java
- tests/signature.rs
- PlayerShared
- MediaPlayerOptions
- tests/signature.rs
- next_event_matching
- delivery.rs
- BotPanelFrame
- format_cert_fingerprint
- ProtocolError
- tests/signature.rs
- mumina-video/build.rs
- .generate
- MusicLibrarySort
- .start
- message_aead_round_trip_and_aad_binding

## God Nodes (most connected - your core abstractions)
1. `App` - 390 edges
2. `ClientError` - 258 edges
3. `SessionId` - 221 edges
4. `ChannelId` - 188 edges
5. `BotError` - 151 edges
6. `ServerError` - 123 edges
7. `ClientSession` - 103 edges
8. `ControlMessage` - 96 edges
9. `Bot` - 90 edges
10. `PublicKeyBytes` - 87 edges

## Surprising Connections (you probably didn't know these)
- `message_row()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/chat/rows.rs → crates/mumina-client-core/src/chat.rs
- `search_messages()` --calls--> `match_token()`  [INFERRED]
  apps/desktop/src/fuzzy.rs → crates/mumina-protocol/src/search.rs
- `change()` --calls--> `guess_mime_from_filename()`  [INFERRED]
  apps/desktop/src/chat/emoji.rs → crates/mumina-client-core/src/chat.rs
- `flush()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui/autosave.rs → crates/mumina-client-core/src/hotkeys/mod.rs
- `key_name()` --calls--> `normalize_keybind()`  [INFERRED]
  apps/desktop/src/settings_ui.rs → crates/mumina-client-core/src/hotkeys/mod.rs

## Import Cycles
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `crates/mumina-server/src/store/video_emoji.rs -> crates/mumina-server/src/store/video_emoji.rs`
- 2-file cycle: `crates/mumina-bot/src/music/controller.rs -> crates/mumina-bot/src/music/controller/playback.rs -> crates/mumina-bot/src/music/controller.rs`
- 2-file cycle: `crates/mumina-bot/src/music/thumb.rs -> crates/mumina-bot/src/music/ytdlp.rs -> crates/mumina-bot/src/music/thumb.rs`
- 2-file cycle: `crates/mumina-bot/src/music/ytdlp.rs -> crates/mumina-bot/src/music/ytdlp_channels.rs -> crates/mumina-bot/src/music/ytdlp.rs`
- 2-file cycle: `crates/mumina-bot/src/music/youtube_topic.rs -> crates/mumina-bot/src/music/ytdlp.rs -> crates/mumina-bot/src/music/youtube_topic.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session/types.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/bot_panel.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/bot_panel.rs`
- 2-file cycle: `crates/mumina-client-core/src/bot_song.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/bot_song.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`

## Communities (349 total, 138 thin omitted)

### Community 0 - "ClientError"
Cohesion: 0.04
Nodes (31): DownloadedMedia, ClientController, ClientController, ClientError, Audio, AuthRejected, BotPanel, Cancelled (+23 more)

### Community 1 - ".state"
Cohesion: 0.07
Nodes (57): App, install(), on_event(), start_event_pump(), cancel_edit(), ensure_typing_expiry_timer(), fetch_page(), latest() (+49 more)

### Community 2 - "mumina-crypto/src/lib.rs"
Cohesion: 0.07
Nodes (13): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, AUTH_DOMAIN_SEPARATOR, cert_fingerprint_parse_round_trip(), PasswordHash, DEK_AAD_PREFIX, MEDIA_AAD_PREFIX (+5 more)

### Community 3 - "draw/window.rs"
Cohesion: 0.05
Nodes (29): PALETTE, W, attach(), back(), detach(), invite(), leave(), mark_invited() (+21 more)

### Community 4 - "panel_publish.rs"
Cohesion: 0.07
Nodes (37): status_code(), CacheStats, MAX_QUEUE, only_real_changes_and_seeks_republish(), panel(), playlist_links_are_told_apart_from_songs_in_a_playlist(), build_panel(), DRIFT_MS (+29 more)

### Community 5 - "FilesUi"
Cohesion: 0.04
Nodes (61): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+53 more)

### Community 6 - "format_cert_fingerprint"
Cohesion: 0.05
Nodes (33): build_denoiser(), bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), DEFAULT_DPDFNET_MODEL, Denoiser (+25 more)

### Community 7 - "ChatMessageDto"
Cohesion: 0.11
Nodes (19): remember(), ChatMessageDto, HistoryQuery, After, Around, Before, Pinned, Search (+11 more)

### Community 8 - "share_audio/linux.rs"
Cohesion: 0.08
Nodes (28): MusicBotCore, MusicEngineConfig, find_downloaded_thumbnail(), BoxFuture, DownloadedMedia, json_entry_to_track(), MediaResolver, parse_playlist_json() (+20 more)

### Community 9 - "src/controller.rs"
Cohesion: 0.07
Nodes (17): ControllerState, parse_invite_uri_variants(), to_peer_view(), ConnectRequest, ModelAutoInstallState, Failed, Idle, Installing (+9 more)

### Community 10 - "ClientController"
Cohesion: 0.05
Nodes (38): configure_portal_output(), extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors() (+30 more)

### Community 11 - "mixer.rs"
Cohesion: 0.08
Nodes (27): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+19 more)

### Community 12 - "music/window.rs"
Cohesion: 0.06
Nodes (38): install(), attach(), channel_name(), detach(), empty_text(), GEN_HISTORY, GEN_ITEMS, GEN_LIBRARY (+30 more)

### Community 13 - "mumina-protocol/src/video.rs"
Cohesion: 0.19
Nodes (9): JpegCompositor, MAX_VIDEO_FRAME_BYTES, MAX_VIDEO_TILES, PROTOCOL_VERSION, VOICE_DATAGRAM_HEADER_LEN, video_frame_and_tiles_round_trip(), decode_jpeg_tiles(), encode_jpeg_tiles() (+1 more)

### Community 14 - "mumina-protocol/src/lib.rs"
Cohesion: 0.06
Nodes (9): AudioCueHandle, AudioEngineConfig, DenoiserEngineConfig, LiveAudioParams, SharedAudioState, AudioEngine, MixerTelemetry, audio_config() (+1 more)

### Community 15 - "jvm.rs"
Cohesion: 0.06
Nodes (30): ShareAudioCapture, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close() (+22 more)

### Community 16 - "emoji.rs"
Cohesion: 0.05
Nodes (36): Catalog, change(), decode_frame(), emoji_cache_dir(), emoji_cache_path(), EmojiEntry, encode_png(), ensure_anim_timer() (+28 more)

### Community 17 - "SharedFileView"
Cohesion: 0.07
Nodes (18): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CachedTrack, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns(), move_file() (+10 more)

### Community 18 - "desktop/src/media.rs"
Cohesion: 0.07
Nodes (49): open(), apply_status(), close_all(), close_image(), close_media(), control(), file_subtitle(), MAX_VIEWER_IMAGE_BYTES (+41 more)

### Community 19 - "share_audio_rx.rs"
Cohesion: 0.06
Nodes (36): BotError, Audio, Config, Crypto, FingerprintMismatch, Io, NotInChannel, Rejected (+28 more)

### Community 20 - "attach.rs"
Cohesion: 0.08
Nodes (28): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DEFAULT_VOICE_MODE, DEFAULT_WATCH_PARTY_VOLUME_PCT, DenoiserBackend, Bypass, DpdfNet (+20 more)

### Community 21 - "HotkeyBackendStatus"
Cohesion: 0.08
Nodes (19): MAX_BACKLOG_SAMPLES, read_stream_kind(), deliver(), handle_word_lists_stream(), spawn_draw_game_ticker(), TICK_INTERVAL, word_list_error(), answer() (+11 more)

### Community 22 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 23 - "AudioEngine"
Cohesion: 0.11
Nodes (32): to_chat_message_view(), SharedFilesHandle, to_view(), format_pubkey_fingerprint(), can_manage_shared_file(), SharedFileDto, PublicKeyBytes, chat_attachments_are_listed_while_their_message_lives() (+24 more)

### Community 24 - "ProtocolError"
Cohesion: 0.04
Nodes (43): SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend, ChatSend, Connect (+35 more)

### Community 25 - "SessionId"
Cohesion: 0.07
Nodes (29): Camera, list(), open(), pipeline_delivers_rgb_and_stops(), open_linux_capturer(), list_screen_sources(), open_screen_capturer(), ScreenCapturer (+21 more)

### Community 26 - "ControlMessage"
Cohesion: 0.04
Nodes (58): ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelCreated, ChannelDeleted, ChannelsReordered, ChannelUpdated (+50 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (22): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+14 more)

### Community 28 - "screen_share.rs"
Cohesion: 0.19
Nodes (23): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+15 more)

### Community 29 - "bot.rs"
Cohesion: 0.06
Nodes (27): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+19 more)

### Community 30 - ".state"
Cohesion: 0.08
Nodes (17): AEAD_BLOCK_CIPHERTEXT_LEN, cleanup_blob_if_unreferenced(), has_column(), load_blob_access(), MAX_STAGED_UPLOADS, migrate_blobs(), OpenedMediaBlob, RangeChunkRx (+9 more)

### Community 31 - "hotkeys/linux.rs"
Cohesion: 0.06
Nodes (47): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+39 more)

### Community 32 - "VideoCodec"
Cohesion: 0.12
Nodes (11): VideoCodec, H264, Jpeg, JpegTiles, Opus, VideoFlags, .END_OF_TRACK, .KEYFRAME (+3 more)

### Community 33 - "bot_panels.rs"
Cohesion: 0.06
Nodes (26): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), soft_limit_sample(), soft_limit_stereo() (+18 more)

### Community 34 - "App"
Cohesion: 0.04
Nodes (42): closed_listing_reports_stream_failure(), ClientSession, bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_video_frame(), recv_voice_datagram(), send_voice_datagram() (+34 more)

### Community 35 - "instant"
Cohesion: 0.10
Nodes (30): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase() (+22 more)

### Community 36 - "MusicRequest"
Cohesion: 0.11
Nodes (9): now_ms(), After, ImportRun, MusicWin, MusicWin, MusicWin, looks_like_link(), MusicWin (+1 more)

### Community 37 - "models.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 39 - "AtomicBool"
Cohesion: 0.05
Nodes (46): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, MAX_DIAMETER_PX, MAX_ARTIST_RELEASES, MAX_PANEL_TEXT (+38 more)

### Community 40 - "FilesUi"
Cohesion: 0.07
Nodes (35): apply_speed_limits(), error(), go_to_message(), notice(), play_for_everyone(), post(), publish(), refresh() (+27 more)

### Community 41 - "transfers.rs"
Cohesion: 0.11
Nodes (24): close(), channels_are_bound_and_controls_independent(), command(), display(), download(), enqueue(), Item, Job (+16 more)

### Community 42 - "ServerError"
Cohesion: 0.09
Nodes (30): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+22 more)

### Community 43 - "StreamKind"
Cohesion: 0.15
Nodes (11): UnknownStreamKind, StreamKind, BotPanel, Chat, Control, DrawWordLists, Files, MediaDownloadChunked (+3 more)

### Community 44 - "ClientSession"
Cohesion: 0.03
Nodes (36): ClientSession, ConnectParams, PendingEditHistoryMap, PendingHistoryMap, PendingPosts, ReceivedVideoFrame, SessionEvent, AvatarChanged (+28 more)

### Community 45 - "MusicRequest"
Cohesion: 0.06
Nodes (31): MusicRequest, AddToPlaylist, ChannelReleases, ClearQueue, CreatePlaylist, CreatePlaylistFromLink, DeletePlaylist, Enqueue (+23 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.08
Nodes (26): list_share_audio_apps(), open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, share_audio_support() (+18 more)

### Community 48 - "ClientController"
Cohesion: 0.09
Nodes (15): entry_from_resolved(), duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), PlaybackStatus, Loading, Paused, Playing (+7 more)

### Community 49 - "screenshot.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 50 - "instant"
Cohesion: 0.08
Nodes (22): Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus, Failed (+14 more)

### Community 51 - "src/view.rs"
Cohesion: 0.09
Nodes (15): download_bytes_chunked(), download_to_path_chunked(), MAX_RESUME_ATTEMPTS, RateLimiter, read_exact_throttled(), SpeedMeter, TransferControl, TransferObserver (+7 more)

### Community 52 - "music/window.rs"
Cohesion: 0.10
Nodes (31): drop_files(), ensure_unzoomed(), focus_native(), GetCursorPos(), hwnd(), in_ptt_channel(), install(), install_native_events() (+23 more)

### Community 53 - "store/draw_word_lists.rs"
Cohesion: 0.10
Nodes (28): label(), models(), WordLists, ClientController, DrawWordListDraft, DrawWordListRequest, Edit, List (+20 more)

### Community 54 - "ServerError"
Cohesion: 0.08
Nodes (21): ServerError, Crypto, Io, Net, Protocol, Sqlite, Store, TomlDecode (+13 more)

### Community 55 - "BotPanelResponse"
Cohesion: 0.21
Nodes (14): MusicBotEngine, artist(), cached_track_view(), done(), failed(), plural(), saved_track_view(), track_view() (+6 more)

### Community 56 - "draw.rs"
Cohesion: 0.04
Nodes (55): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, on_draw_game_event(), age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY (+47 more)

### Community 57 - "BotPanelResponse"
Cohesion: 0.10
Nodes (35): History, history_groups_typing(), ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT, extension() (+27 more)

### Community 58 - "pixels.rs"
Cohesion: 0.15
Nodes (12): frame_loop(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_decoded(), frame(), FULL_IMAGE_H, FULL_IMAGE_W (+4 more)

### Community 59 - "ControlMessage"
Cohesion: 0.06
Nodes (39): DrawTurnEndReason, AllGuessed, DrawerLeft, Skipped, TimeUp, DrawTurnScore, MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS (+31 more)

### Community 60 - "share_audio/mod.rs"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 61 - "path"
Cohesion: 0.05
Nodes (44): Seek, read_exact_from_recv(), STREAM_BLOCK_BYTES, STREAM_CACHE_BLOCKS, open_chunked_download_stream(), read_range_chunks(), RemoteMediaReader, RemoteReaderInit (+36 more)

### Community 62 - "BotCommand"
Cohesion: 0.07
Nodes (35): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+27 more)

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.09
Nodes (30): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+22 more)

### Community 64 - "mumina-client-core/src/lib.rs"
Cohesion: 0.13
Nodes (25): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+17 more)

### Community 65 - "BotPanels"
Cohesion: 0.11
Nodes (8): PanelRequest, BotPanels, Failed, IncomingPanelRequest, BotPanels, SongFileInfo, BotPanel, Music

### Community 66 - "screen_share.rs"
Cohesion: 0.11
Nodes (20): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, decode_loop(), decode_one(), Decoding, flush_pending_audio(), HARD_MAX_BYTES (+12 more)

### Community 67 - "capture/windows.rs"
Cohesion: 0.15
Nodes (14): BotPanelHub, failed_reply(), handle_bot_panel_stream(), Hub, music(), new_streams_get_a_snapshot_and_a_bot_stream_owns_its_panel(), on_frame(), PanelPeer (+6 more)

### Community 68 - "MusicSource"
Cohesion: 0.12
Nodes (9): SessionId, CustomWord, DrawGame, Effects, Player, remaining_ms(), WordPick, builtin_words() (+1 more)

### Community 69 - "deserialize"
Cohesion: 0.11
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 70 - "media_player/mod.rs"
Cohesion: 0.10
Nodes (30): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+22 more)

### Community 72 - "MusicRequest"
Cohesion: 0.10
Nodes (30): on_snapshot(), apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release() (+22 more)

### Community 73 - "updater.rs"
Cohesion: 0.08
Nodes (33): MUSIC_HELP_TEXT, MusicCommand, AddLocal, AddPlaylist, AddUrl, Clear, Help, Now (+25 more)

### Community 74 - "share_audio/mod.rs"
Cohesion: 0.11
Nodes (28): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardGuard, CloseClipboard(), copy_global_bytes(), DragQueryFileW(), FILE_LIST_MIMES (+20 more)

### Community 75 - "CameraPreview"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 76 - "workers.rs"
Cohesion: 0.05
Nodes (37): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+29 more)

### Community 77 - "ClientSnapshot"
Cohesion: 0.26
Nodes (15): sync_party(), apply_snapshot(), apply_telemetry(), hotkey_warning(), is_connected(), meter_level(), meter_maps_db_range(), on_disconnected() (+7 more)

### Community 78 - "rc"
Cohesion: 0.06
Nodes (17): choose(), range_toggle_and_reverse(), sync_models(), cue_for_id(), wire(), app_project_dirs(), string_model(), sync_model() (+9 more)

### Community 79 - "decode_loop"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 80 - "deserialize"
Cohesion: 0.21
Nodes (4): LiveWatchParty, party(), registry_ignores_stale_revisions_and_backdates_by_half_rtt(), WatchPartyRegistry

### Community 81 - "attach.rs"
Cohesion: 0.08
Nodes (39): attach_path(), attachment_at(), download_decoded(), find_attachment_by_id(), FULL_H, FULL_W, install(), load_thumb() (+31 more)

### Community 82 - "match_token"
Cohesion: 0.60
Nodes (4): one_edit_bounds(), is_word_boundary(), match_token(), within_one_edit()

### Community 83 - "PublicKeyBytes"
Cohesion: 0.06
Nodes (28): ChatFrame, AvatarChanged, Committed, CreateVideoEmoji, DeleteMessage, EditHistory, EditMessage, Error (+20 more)

### Community 84 - "draw.rs"
Cohesion: 0.20
Nodes (21): admin_moderation_mute_move_and_kick(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads(), streaming_media_player_plays_and_seeks_over_chunked_download() (+13 more)

### Community 85 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 86 - "SocialEvent"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 87 - "thumb.rs"
Cohesion: 0.14
Nodes (11): decode_and_scale_to_jpeg(), fetch_preview_thumbnail(), MAX_PASSTHROUGH_BYTES, MAX_PREVIEW_DOWNLOAD_BYTES, MAX_PREVIEW_ENTRIES, MAX_THUMBNAIL_PX, normalize_thumbnail_512(), PREVIEW_FETCH_TIMEOUT (+3 more)

### Community 88 - "mumina_camera.cpp"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 89 - "VideoError"
Cohesion: 0.08
Nodes (16): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+8 more)

### Community 90 - "bridge_e2e.rs"
Cohesion: 0.11
Nodes (8): Action, Clear, Fill, Paste, Stroke, DrawingSurface, DrawingSurface, Rect

### Community 91 - "super"
Cohesion: 0.05
Nodes (29): ChannelLog, ChatState, GROUP_MS, attachment_kind(), format_time(), invite_body(), invite_round_trip(), kinds_and_sizes() (+21 more)

### Community 92 - "cues/mod.rs"
Cohesion: 0.11
Nodes (29): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+21 more)

### Community 93 - "ServerState"
Cohesion: 0.11
Nodes (13): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 94 - "mumina_bot_bridge.rs"
Cohesion: 0.12
Nodes (17): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+9 more)

### Community 95 - "pathbuf"
Cohesion: 0.11
Nodes (9): MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, Shared, State, surface_id() (+1 more)

### Community 96 - "share.rs"
Cohesion: 0.10
Nodes (18): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+10 more)

### Community 97 - "mentions.rs"
Cohesion: 0.20
Nodes (18): UiState, an_empty_query_lists_everyone_up_to_the_limit(), cand(), Candidate, gather(), insert(), install(), MAX_QUERY_CHARS (+10 more)

### Community 98 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 99 - "deserialize"
Cohesion: 0.17
Nodes (14): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, android_system_roots(), install_from_file_rejects_wrong_bundled_weights() (+6 more)

### Community 100 - "interactions.rs"
Cohesion: 0.11
Nodes (26): ChannelReadState, EmojiSummary, MAX_EMOJI_BYTES, MAX_EMOJI_DURATION_MS, MAX_EMOJI_FRAMES, MAX_EMOJI_VIDEO_SOURCE_MS, MessageEdit, MIN_EMOJI_FRAME_DELAY_MS (+18 more)

### Community 101 - "Thumbs"
Cohesion: 0.18
Nodes (6): MAX_IN_FLIGHT, MAX_QUEUED, MAX_READY, queue_limits_and_failures(), the_queue_is_bounded(), Thumbs

### Community 102 - "share.rs"
Cohesion: 0.22
Nodes (13): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+5 more)

### Community 103 - "emoji.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 104 - "mumina-crypto/src/lib.rs"
Cohesion: 0.15
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 105 - "youtube_topic.rs"
Cohesion: 0.13
Nodes (34): Client, album_lockup(), ALBUM_PLAYLIST_PREFIX, album_url(), BROWSER_USER_AGENT, collect_albums(), collect_continuation_tokens(), collect_named() (+26 more)

### Community 106 - "ClientSession"
Cohesion: 0.13
Nodes (10): MusicBotEngine, MusicBotEngine, Origin, Chat, Panel, is_slow(), MAX_CONSECUTIVE_ERRORS, MusicBotEngine (+2 more)

### Community 107 - "BotCommand"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 108 - "x11.rs"
Cohesion: 0.14
Nodes (14): BRIDGE, CameraBridge, compose(), compose_draws_both_feeds(), convert(), DUAL, dual_layout_follows_display_rotation(), install() (+6 more)

### Community 109 - "runtime.rs"
Cohesion: 0.13
Nodes (13): peer_join_channel_cue(), ClientController, DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line(), redact_sensitive_line_strips_identity_hex() (+5 more)

### Community 110 - "format_cert_fingerprint"
Cohesion: 0.11
Nodes (15): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, INTERNAL_SAMPLE_RATE_HZ, catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact() (+7 more)

### Community 111 - "android/mod.rs"
Cohesion: 0.05
Nodes (39): Bridge, parse_lenses(), call_string(), call_void(), call_with_bool_string(), call_with_string(), call_with_strings(), HANDLES (+31 more)

### Community 112 - "MusicSource"
Cohesion: 0.12
Nodes (9): android_system_roots(), DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version() (+1 more)

### Community 113 - "App"
Cohesion: 0.10
Nodes (10): attribute(), capture(), Devices, com, count, items, mf, mum_camera_list() (+2 more)

### Community 114 - "PasteMask"
Cohesion: 0.16
Nodes (5): MAX_MEDIA_PLAYERS, MediaPlayerHub, PlayerEntry, poisoned(), unknown()

### Community 115 - "settings_map.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 116 - "upload.rs"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 117 - "share_audio/linux.rs"
Cohesion: 0.15
Nodes (23): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+15 more)

### Community 118 - "desktop/src/music/mod.rs"
Cohesion: 0.14
Nodes (24): ART_PX, back(), bar_request(), Local, MusicUi, on_changed(), on_snapshot(), parse_thumb_id() (+16 more)

### Community 119 - "shared_files.rs"
Cohesion: 0.11
Nodes (13): SharedFilesView, find(), shared_files_library_end_to_end(), temp_dir(), wait_for(), DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, init_data_dir() (+5 more)

### Community 121 - "VideoSink"
Cohesion: 0.10
Nodes (6): Callback, ended, ready, refs, sample, STDMETHODCALLTYPE

### Community 122 - "ClientController"
Cohesion: 0.17
Nodes (4): list_audio_devices(), ClientBootstrapState, ClientEngine, engine_persists_identity_and_sanitized_settings()

### Community 123 - "mumina-net/src/lib.rs"
Cohesion: 0.08
Nodes (23): default-days, semver-major-days, semver-minor-days, semver-patch-days, patterns, github-actions, rust-minor-and-patch, slint (+15 more)

### Community 124 - "ShareAudioCapture"
Cohesion: 0.14
Nodes (24): package-server-linux, steps, steps, if, name, runs-on, steps, steps (+16 more)

### Community 125 - "StorageKey"
Cohesion: 0.17
Nodes (12): attachment_meta_aead_round_trip_and_aad_binding(), CryptoError, DecryptFailed, EncryptFailed, InvalidSignature, Io, dek_wrapping_round_trip_and_aad_binding(), draw_words_aad() (+4 more)

### Community 126 - "ClipboardAttachment"
Cohesion: 0.22
Nodes (8): on_window_event(), reader(), receive_drops(), shutdown(), drop_on_surface(), ClipboardAttachment, FilePath, Image

### Community 127 - "duration"
Cohesion: 0.19
Nodes (19): apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), DPDFNET_MODELS, edits_apply() (+11 more)

### Community 128 - "rc"
Cohesion: 0.09
Nodes (13): LogReload, composer_previews_mentions_and_emoji(), Headless, key(), picture(), camera_and_application_sound_selection(), chat_scroll_and_prepend(), chat_social_actions() (+5 more)

### Community 129 - "ModelRc"
Cohesion: 0.16
Nodes (9): is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version(), remove_any(), unique_path() (+1 more)

### Community 130 - "MusicSource"
Cohesion: 0.14
Nodes (9): MusicWin, MusicSource, History, Library, Link, Playlist, PlaylistItem, Queue (+1 more)

### Community 131 - "workers.rs"
Cohesion: 0.16
Nodes (5): chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub

### Community 132 - "BotCommand"
Cohesion: 0.17
Nodes (17): on_intent(), addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, display_fingerprint() (+9 more)

### Community 133 - "bot_e2e.rs"
Cohesion: 0.10
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 134 - "decode_loop"
Cohesion: 0.09
Nodes (21): name, runs-on, steps, jobs, cargo-audit, name, on, pull_request (+13 more)

### Community 136 - "media_player/mod.rs"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 137 - "DrawUi"
Cohesion: 0.10
Nodes (11): DrawUi, DrawUi, HIGHLIGHT, HIGHLIGHT_ALPHA, highlight(), image(), lasso_commands(), lasso_loop_closes_and_highlight_follows_the_mask() (+3 more)

### Community 138 - "HotkeyBackendStatus"
Cohesion: 0.13
Nodes (14): create_hotkey_backend(), HotkeyBackend, HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind(), ManualHotkeyBackend (+6 more)

### Community 139 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.25
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 140 - "controller/bot_panel.rs"
Cohesion: 0.13
Nodes (14): BotPanelsStatus, Loading, Ready, PANEL_REQUEST_TIMEOUT, PANEL_SLOW_REQUEST_TIMEOUT, SavedBotSong, SONG_DOWNLOAD_CANCELLED, BotPanelsHandle (+6 more)

### Community 141 - "MffEncoderConfig"
Cohesion: 0.17
Nodes (11): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+3 more)

### Community 142 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.10
Nodes (4): BytesVisitor, deserialize(), Item, serialize()

### Community 143 - "PasteMask"
Cohesion: 0.21
Nodes (10): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+2 more)

### Community 144 - "env"
Cohesion: 0.18
Nodes (18): escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len(), links_become_markdown_links() (+10 more)

### Community 145 - "bot_e2e.rs"
Cohesion: 0.14
Nodes (5): init(), open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 146 - "ServerConfig"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 147 - "pathbuf"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 149 - "settings_ui.rs"
Cohesion: 0.08
Nodes (32): device_labels(), add_bookmark(), AutoSave, close(), flush(), quit(), SAVE_ERROR, schedule() (+24 more)

### Community 150 - "mumina-client-core/src/chat.rs"
Cohesion: 0.12
Nodes (22): ChatHistoryPageView, check_media_compatibility(), decode_local_video_preview_rgba(), decode_still_image_rgba(), frame_level(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection (+14 more)

### Community 151 - "MediaPlayerInfo"
Cohesion: 0.28
Nodes (5): MediaPlayerInfo, MediaPlayerOptions, spawn_bytes(), spawn_reader(), spawn_with()

### Community 152 - "mumina_bot_bridge.rs"
Cohesion: 0.14
Nodes (13): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+5 more)

### Community 153 - "encode_cbor_frame"
Cohesion: 0.14
Nodes (22): a_full_queue_fits_in_one_frame(), a_full_song_chunk_fits_in_one_frame(), Music, frames_cbor_round_trip(), MAX_CHANNEL_RESULTS, round_trip(), thumbnails_are_cbor_byte_strings(), track() (+14 more)

### Community 154 - ".social_db"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 156 - "stats.rs"
Cohesion: 0.26
Nodes (8): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size(), WinMonitor

### Community 157 - "receive_drop"
Cohesion: 0.14
Nodes (10): ClipboardUi, Dropped, is_would_block(), poll_readable(), read_with_timeout(), Reader, receive_drop(), run() (+2 more)

### Community 158 - "bridge/mod.rs"
Cohesion: 0.05
Nodes (46): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, chat_event(), COMMAND_QUEUE, EVENT_QUEUE (+38 more)

### Community 159 - "share_audio.rs"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 160 - "IdentityKeypair"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 161 - "ytdlp_channels.rs"
Cohesion: 0.21
Nodes (20): builds_channel_search_and_releases_urls(), clean_channel_name(), collect_release_entries(), json_entry_to_channel(), json_entry_to_release(), normalize_youtube_url(), parse_channel_releases_json(), parse_channel_search_json() (+12 more)

### Community 162 - "messages.rs"
Cohesion: 0.12
Nodes (13): MAX_MESSAGE_ATTACHMENTS, decode_attachment_meta(), is_valid_media_id(), load_attachment_meta_in_tx(), ServerStore, RawMessageRow, CONVERT_TIMEOUT, MAX_VIDEO_EMOJI_SOURCE_BYTES (+5 more)

### Community 164 - "IdentityKeypair"
Cohesion: 0.20
Nodes (7): auth_challenge_binds_nonce_and_cert(), build_auth_signing_input(), InvalidKey, identity_export_import_and_save_round_trip(), IdentityKeypair, verify_auth_challenge(), write_secret_file()

### Community 165 - "include"
Cohesion: 0.27
Nodes (14): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+6 more)

### Community 166 - "bridge_e2e.rs"
Cohesion: 0.09
Nodes (14): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), BotConfig (+6 more)

### Community 167 - "fuzzy.rs"
Cohesion: 0.12
Nodes (3): ActiveLocalShare, ClientController, encoder_config_from_settings()

### Community 168 - "Bundle"
Cohesion: 0.10
Nodes (11): Bundle, .ALL, Bot, Server, bundle_relative(), extract(), save_state(), bad_versions_round_trip_and_cap() (+3 more)

### Community 169 - "GameEffect"
Cohesion: 0.34
Nodes (4): event(), handle_draw_game_request(), Outbound, ServerState

### Community 170 - "logging.rs"
Cohesion: 0.12
Nodes (16): ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN (+8 more)

### Community 171 - "super"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 172 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.20
Nodes (7): Inner, live(), LivePanel, lock(), on_frame(), Pending, BotPanelEntry

### Community 173 - "CueRouter"
Cohesion: 0.15
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 175 - "tests/media_playback.rs"
Cohesion: 0.33
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 176 - "DecodedPixelFormat"
Cohesion: 0.13
Nodes (9): ClientController, MediaFrame, MediaFramePull, Empty, Frame, Gone, DecodedPixelFormat, I420 (+1 more)

### Community 178 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

### Community 179 - "camera.rs"
Cohesion: 0.38
Nodes (8): after_model_installed(), ClientController, install_selected(), model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 180 - "ClientController"
Cohesion: 0.12
Nodes (17): ClientController, connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound(), connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available() (+9 more)

### Community 181 - "AppRun"
Cohesion: 0.20
Nodes (7): VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 182 - "ShareAudioRx"
Cohesion: 0.16
Nodes (14): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+6 more)

### Community 183 - ".connect"
Cohesion: 0.17
Nodes (7): ClientController, interleave_addrs(), interleave_addrs_alternates_families(), ConnectResult, Connected, TofuMismatch, TofuPrompt

### Community 184 - "ControllerEvent"
Cohesion: 0.12
Nodes (13): ControllerEvent, AvatarChanged, BotPanelsChanged, ChatError, ChatMessage, ChatMessageDeleted, ChatMessageUpdated, DrawGame (+5 more)

### Community 185 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.19
Nodes (16): run_party_sync(), SYNC_INTERVAL, MediaPlayerCommand, Pause, Play, SetVolume, clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started() (+8 more)

### Community 186 - "controller/connect.rs"
Cohesion: 0.20
Nodes (9): connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, LAST_ADDR_CONNECT_TIMEOUT, NEXT_ADDR_CONNECT_TIMEOUT, run_reconnect_loop() (+1 more)

### Community 187 - "PasteMask"
Cohesion: 0.33
Nodes (12): mumina-android, mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net (+4 more)

### Community 188 - "mumina_music_bot.rs"
Cohesion: 0.60
Nodes (4): Cli, main(), pick_channel(), run_session()

### Community 190 - "sink.rs"
Cohesion: 0.09
Nodes (23): DecodedFrame, DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED (+15 more)

### Community 193 - "BridgeEvent"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, steps (+4 more)

### Community 195 - "VoiceFlags"
Cohesion: 0.21
Nodes (5): VoiceDatagram, VoiceFlags, .DTX, .END_OF_STREAM, .NONE

### Community 197 - "duration"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 198 - "pathbuf"
Cohesion: 0.09
Nodes (13): temp_dir(), wait_for(), watch_party_queue_end_to_end(), sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback(), identity_export_import_persists_and_rejects_invalid(), temp_dir() (+5 more)

### Community 199 - "thumbnails.rs"
Cohesion: 0.16
Nodes (8): generate(), MAX_CACHED, MAX_SOURCE_BYTES, migrate(), REQUEST_TIMEOUT, ServerStore, thumbnails_survive_restarts_encrypted_and_cascade_with_attachments(), upload_video()

### Community 201 - "ProtocolError"
Cohesion: 0.18
Nodes (11): jobs, package-android, package-bot-linux, verify, name, runs-on, if, name (+3 more)

### Community 203 - "ClientSnapshot"
Cohesion: 0.33
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 204 - "super"
Cohesion: 0.08
Nodes (30): ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name(), GEN_ARTIST (+22 more)

### Community 205 - "pathbuf"
Cohesion: 0.16
Nodes (14): resource_dirs(), run(), run_android(), run_client(), controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir(), auto_install_is_inert_until_host_opts_in() (+6 more)

### Community 206 - "store/tests.rs"
Cohesion: 0.48
Nodes (5): channel_crud_and_persistence(), media_streaming_encryption_tamper_detection_and_quota(), message_crud_pagination_and_encryption_at_rest(), resume_and_dedup_publish_only_on_commit(), temp_dir()

### Community 207 - "bot_song.rs"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 208 - "thumbnails.rs"
Cohesion: 0.22
Nodes (8): name, on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 210 - "DynamicImage"
Cohesion: 0.39
Nodes (3): embed_one!, embed_two!, SoundCue

### Community 211 - "collaboration/draw_game.rs"
Cohesion: 0.54
Nodes (6): DrawGameView, controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 212 - "server/video.rs"
Cohesion: 0.21
Nodes (5): handle_video_track_stream(), is_video_restart(), run_watcher_video_writer(), spawn_watcher_stream(), fan_out()

### Community 213 - "WatchPartyAction"
Cohesion: 0.25
Nodes (8): MfmItem, audio, audio_frames, height, pts_ms, video, video_len, width

### Community 214 - "thumb_cache.rs"
Cohesion: 0.23
Nodes (7): pump_video_thumbs(), budget_and_server_isolation(), location(), MAX_BYTES, preview(), server_key(), trim()

### Community 215 - "music/download.rs"
Cohesion: 0.30
Nodes (9): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), show_download() (+1 more)

### Community 216 - "draw_mask.rs"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 217 - "SocketAddr"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 218 - "CameraPreview.java"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 219 - "tests/signature.rs"
Cohesion: 0.50
Nodes (4): ANDROID_NDK, ANDROID_NDK_ROOT, build_opus(), build-apk.sh script

### Community 220 - "PlayerShared"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 339 - "delivery.rs"
Cohesion: 0.38
Nodes (8): Delivery, install(), Outgoing, prepare(), submit(), sync(), take_failed(), ChatPost

### Community 340 - "BotPanelFrame"
Cohesion: 0.18
Nodes (11): BotPanelFrame, Error, Incoming, Publish, Removed, Reply, Request, Respond (+3 more)

### Community 341 - "format_cert_fingerprint"
Cohesion: 0.33
Nodes (3): known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites()

### Community 342 - "ProtocolError"
Cohesion: 0.22
Nodes (9): ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload, UnknownVideoCodec, UnsupportedVersion, VideoFrameTooLarge (+1 more)

### Community 343 - "tests/signature.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 344 - "mumina-video/build.rs"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 345 - ".generate"
Cohesion: 0.38
Nodes (4): draw_word_list_aead_binds_list_owner_and_revision(), media_chunk_aad(), media_chunk_aead_detects_reordering_and_truncation(), media_chunk_nonce()

### Community 346 - "MusicLibrarySort"
Cohesion: 0.33
Nodes (6): SORTS, MusicLibrarySort, Added, MostPlayed, Recent, Title

## Knowledge Gaps
- **748 isolated node(s):** `TopicHomePage`, `Audio`, `AuthRejected`, `BotPanel`, `Cancelled` (+743 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2243 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **138 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `.state` to `rc`, `MusicSource`, `draw/window.rs`, `BotCommand`, `ChatMessageDto`, `DrawUi`, `music/window.rs`, `emoji.rs`, `env`, `desktop/src/media.rs`, `settings_ui.rs`, `MusicRequest`, `include`, `FilesUi`, `transfers.rs`, `ClientController`, `store/draw_word_lists.rs`, `music/window.rs`, `draw.rs`, `MusicRequest`, `super`, `ClientSnapshot`, `rc`, `attach.rs`, `delivery.rs`, `thumb_cache.rs`, `music/download.rs`, `super`, `.start`, `mentions.rs`, `share.rs`, `android/mod.rs`, `desktop/src/music/mod.rs`, `ClipboardAttachment`?**
  _High betweenness centrality (0.061) - this node is a cross-community bridge._
- **Are the 55 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 55 INFERRED edges - model-reasoned connections that need verification._
- **What connects `TopicHomePage`, `Audio`, `AuthRejected` to the rest of the system?**
  _748 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientError` be split into smaller, more focused modules?**
  _Cohesion score 0.03988035892323031 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ClientError` to `.state`, `ChatMessageDto`, `src/controller.rs`, `controller/bot_panel.rs`, `mumina-protocol/src/video.rs`, `jvm.rs`, `HotkeyBackendStatus`, `mumina-client-core/src/chat.rs`, `AudioEngine`, `encode_cbor_frame`, `ControlMessage`, `bot.rs`, `bridge/mod.rs`, `.state`, `VideoCodec`, `messages.rs`, `sender.rs`, `AtomicBool`, `GameEffect`, `ServerError`, `ClientSession`, `ServerError`, `draw.rs`, `mumina-client-core/src/watch_party.rs`, `ControllerEvent`, `BotPanelResponse`, `controller/connect.rs`, `mumina_music_bot.rs`, `path`, `ClientController`, `VoiceFlags`, `ClientSnapshot`, `deserialize`, `PublicKeyBytes`, `delivery.rs`, `VideoError`, `super`, `mumina_bot_bridge.rs`, `interactions.rs`, `runtime.rs`, `desktop/src/music/mod.rs`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._
- **Should `.state` be split into smaller, more focused modules?**
  _Cohesion score 0.06759259259259259 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `MusicSource` to `ClientError`, `workers.rs`, `src/controller.rs`, `mixer.rs`, `controller/bot_panel.rs`, `mumina-bot/src/music/mod.rs`, `mumina-protocol/src/lib.rs`, `jvm.rs`, `mumina-protocol/src/video.rs`, `HotkeyBackendStatus`, `mumina-client-core/src/chat.rs`, `encode_cbor_frame`, `ControlMessage`, `bot.rs`, `bridge/mod.rs`, `VideoCodec`, `bot_panels.rs`, `sender.rs`, `fuzzy.rs`, `AtomicBool`, `GameEffect`, `ServerError`, `mumina-client-core/src/bot_panel.rs`, `ClientSession`, `ClientController`, `ffmpeg.rs`, `draw.rs`, `mumina-client-core/src/watch_party.rs`, `ControlMessage`, `sink.rs`, `BotPanels`, `VoiceFlags`, `capture/windows.rs`, `workers.rs`, `ClientSnapshot`, `PublicKeyBytes`, `BotPanelFrame`, `share_audio_rx.rs`, `server/video.rs`, `ServerState`, `BotCommand`, `desktop/src/music/mod.rs`?**
  _High betweenness centrality (0.040) - this node is a cross-community bridge._