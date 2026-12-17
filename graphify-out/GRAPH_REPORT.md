# Graph Report - Mumina  (2026-12-17)

## Corpus Check
- 325 files · ~370,858 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 145 file(s) not represented in the graph (top: .opus 74, .slint 53, (none) 4)
- WARNING: 145 of 649 files seen (22%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 7621 nodes · 19982 edges · 344 communities (211 shown, 133 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 966 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `1e62be55`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientError
- .state
- AudioEngine
- ClientSession
- panel_publish.rs
- mumina-crypto/src/lib.rs
- FilesUi
- ChatMessageDto
- share_audio/linux.rs
- src/controller.rs
- mumina-client-core/src/draw_game.rs
- jvm.rs
- music/window.rs
- mumina-protocol/src/video.rs
- mumina-protocol/src/lib.rs
- mumina-protocol/src/bot_panel.rs
- emoji.rs
- SharedFileView
- desktop/src/media.rs
- share_audio_rx.rs
- attach.rs
- HotkeyBackendStatus
- BotPanelResponse
- AudioEngine
- bridge/mod.rs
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
- CachedTrack
- transfers.rs
- blobs.rs
- StreamKind
- ClientSession
- MusicRequest
- share.rs
- ffmpeg.rs
- share_audio/mod.rs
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
- stats.rs
- mumina-client-core/src/clipboard.rs
- mumina-client-core/src/lib.rs
- BotPanels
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
- workers.rs
- ClientSnapshot
- PublicKeyBytes
- decode_loop
- deserialize
- attach.rs
- match_token
- PublicKeyBytes
- draw.rs
- mumina-protocol/src/lib.rs
- SocialEvent
- thumb.rs
- workers.rs
- VideoError
- mumina_music_bot.rs
- super
- cues/mod.rs
- ServerState
- mumina_bot_bridge.rs
- pathbuf
- share.rs
- mentions.rs
- mumina-client-core/src/draw_game.rs
- deserialize
- SessionEvent
- cue_player.rs
- share.rs
- emoji.rs
- watch
- youtube_topic.rs
- ClientSession
- mixer.rs
- x11.rs
- desktop/src/music/mod.rs
- Origin
- StorageKey
- mumina-audio/src/lib.rs
- App
- android/mod.rs
- settings_map.rs
- upload.rs
- share_audio/linux.rs
- desktop/src/music/mod.rs
- shared_files.rs
- DecodedPixelFormat
- VideoSink
- ClientController
- mumina-net/src/lib.rs
- ShareAudioCapture
- VideoSink
- receive_drop
- duration
- rc
- ModelRc
- MusicSource
- workers.rs
- IdentityKeypair
- bot_e2e.rs
- decode_loop
- share_audio.rs
- media_player/mod.rs
- DrawUi
- HotkeyBackendStatus
- mumina-bot/src/music/mod.rs
- BridgeEvent
- MffEncoderConfig
- mumina-client-core/src/watch_party.rs
- collaboration/racing.rs
- bridge_e2e.rs
- bot_e2e.rs
- ServerConfig
- pathbuf
- music/controller.rs
- settings_ui.rs
- ClientSnapshot
- ProtocolError
- duration
- encode_cbor_frame
- .social_db
- check_pinned_deps.py
- stats.rs
- receive_drop
- pixels.rs
- share_audio.rs
- camera.rs
- AppCapture
- messages.rs
- IdentityKeypair
- include
- protocol.rs
- fuzzy.rs
- Bundle
- GameEffect
- logging.rs
- files/window.rs
- BridgeCommand
- ChannelId
- thumb.rs
- tests/media_playback.rs
- DecodedPixelFormat
- desktop/build.rs
- ClientController
- delivery.rs
- ClientController
- ClipboardAttachment
- ShareAudioRx
- .connect
- ControllerEvent
- mumina-client-core/src/watch_party.rs
- controller/connect.rs
- PasteMask
- ShareAudioCapture
- desktop/src/lib.rs
- sink.rs
- ClientController
- attach
- BridgeEvent
- Reaction
- VoiceFlags
- ReplyPreview
- duration
- music/download.rs
- Target
- mumina-protocol/src/racing.rs
- .generate
- CryptoError
- KnownServers
- super
- VideoError
- .bot_panel_request
- message_aead_round_trip_and_aad_binding
- thumbnails.rs
- NetError
- collaboration/draw_game.rs
- server/video.rs
- WatchPartyAction
- thumb_cache.rs
- music/download.rs
- draw_mask.rs
- SocketAddr
- CameraPreview.java
- tests/signature.rs
- ProtocolError
- MediaPlayerOptions
- mumina-video/build.rs
- next_event_matching
- MusicWindow
- Selection
- HRESULT
- rc
- session/main.rs
- MusicPlaylistRow
- ClientSettings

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
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 1-file cycle: `crates/mumina-server/src/store/video_emoji.rs -> crates/mumina-server/src/store/video_emoji.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/bot_panel.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/share_audio.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/watch_party.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session/types.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_player/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/settings.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/vad_calibration.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/media_transfer/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/session/mod.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/models.rs -> crates/mumina-client-core/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/video.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/voice.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`

## Communities (344 total, 133 thin omitted)

### Community 0 - "ClientError"
Cohesion: 0.04
Nodes (25): SavedMediaInfo, ClientController, ClientError, Audio, AuthRejected, BotPanel, Cancelled, ChannelClosed (+17 more)

### Community 1 - ".state"
Cohesion: 0.03
Nodes (54): ClientController, ClientSession, bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_stream_kind(), read_video_frame(), recv_voice_datagram() (+46 more)

### Community 2 - "AudioEngine"
Cohesion: 0.05
Nodes (23): AudioCueHandle, AudioEngineConfig, DenoiserEngineConfig, LiveAudioParams, PlaybackCommand, Clear, PlayCue, PushPacket (+15 more)

### Community 4 - "panel_publish.rs"
Cohesion: 0.06
Nodes (66): App, install(), on_event(), start_event_pump(), cancel_edit(), prepare(), ensure_typing_expiry_timer(), fetch_page() (+58 more)

### Community 5 - "mumina-crypto/src/lib.rs"
Cohesion: 0.07
Nodes (13): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, AUTH_DOMAIN_SEPARATOR, cert_fingerprint_parse_round_trip(), PasswordHash, DEK_AAD_PREFIX, MEDIA_AAD_PREFIX (+5 more)

### Community 6 - "FilesUi"
Cohesion: 0.08
Nodes (54): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+46 more)

### Community 7 - "ChatMessageDto"
Cohesion: 0.04
Nodes (61): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+53 more)

### Community 8 - "share_audio/linux.rs"
Cohesion: 0.04
Nodes (44): ClientController, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs(), LAST_ADDR_CONNECT_TIMEOUT (+36 more)

### Community 9 - "src/controller.rs"
Cohesion: 0.07
Nodes (23): Seek, download_bytes_chunked(), download_to_path_chunked(), read_exact_from_recv(), MAX_RESUME_ATTEMPTS, RateLimiter, read_exact_throttled(), SpeedMeter (+15 more)

### Community 10 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.08
Nodes (28): age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY, DRAW_CRITICAL_TIME_MS, DrawGameChange, LocalDrawGame, low_time_cue_does_not_repeat_when_state_refreshes(), state() (+20 more)

### Community 11 - "jvm.rs"
Cohesion: 0.18
Nodes (12): call_with_bool_string(), call_with_string(), call_with_strings(), HANDLES, JniResult, native_back(), native_files_picked(), native_focus_changed() (+4 more)

### Community 12 - "music/window.rs"
Cohesion: 0.08
Nodes (14): Denoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing, CaptureFrameOutcome, CaptureProcessor (+6 more)

### Community 13 - "mumina-protocol/src/video.rs"
Cohesion: 0.05
Nodes (39): configure_portal_output(), extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors() (+31 more)

### Community 14 - "mumina-protocol/src/lib.rs"
Cohesion: 0.07
Nodes (29): empty_text(), BotPanels, BotPanelsStatus, Failed, Loading, Ready, IncomingPanelRequest, Inner (+21 more)

### Community 15 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.08
Nodes (48): ARTIST_CHANNEL_LIMIT, ArtistImportState, format_channel_detail(), format_subscribers(), format_track_count(), formats_subscribers_and_playlist_names(), release_playlist_name(), GEN_ARTIST (+40 more)

### Community 16 - "emoji.rs"
Cohesion: 0.06
Nodes (44): attach(), channel_name(), detach(), GEN_HISTORY, GEN_ITEMS, GEN_LIBRARY, GEN_PLAYLISTS, GEN_SEARCH (+36 more)

### Community 17 - "SharedFileView"
Cohesion: 0.06
Nodes (35): BotError, Audio, Config, Crypto, FingerprintMismatch, Io, NotInChannel, Rejected (+27 more)

### Community 18 - "desktop/src/media.rs"
Cohesion: 0.08
Nodes (29): EncoderProbe, VideoCodecStatus, candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto (+21 more)

### Community 19 - "share_audio_rx.rs"
Cohesion: 0.08
Nodes (19): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+11 more)

### Community 20 - "attach.rs"
Cohesion: 0.05
Nodes (30): BotAudioMode, MusicStereo, VoiceMono, ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES (+22 more)

### Community 21 - "HotkeyBackendStatus"
Cohesion: 0.05
Nodes (62): to_view(), to_peer_view(), format_pubkey_fingerprint(), ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelCreated (+54 more)

### Community 22 - "BotPanelResponse"
Cohesion: 0.25
Nodes (8): MusicBotEngine, done(), failed(), plural(), MusicBotEngine, BotPanelResponse, Done, Failed

### Community 23 - "AudioEngine"
Cohesion: 0.07
Nodes (30): SlotState, Camera, list(), open(), pipeline_delivers_rgb_and_stops(), list_screen_sources(), open_screen_capturer(), ScreenCapturer (+22 more)

### Community 24 - "bridge/mod.rs"
Cohesion: 0.18
Nodes (12): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, ready_event() (+4 more)

### Community 25 - "SessionId"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 26 - "ControlMessage"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.06
Nodes (28): abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision, ENCODE_FAILURES_BEFORE_FALLBACK, encode_loop(), frame_slot_keeps_only_newest_and_reports_close(), FrameSlot (+20 more)

### Community 28 - "screen_share.rs"
Cohesion: 0.05
Nodes (36): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DEFAULT_VOICE_MODE, DEFAULT_WATCH_PARTY_VOLUME_PCT, DenoiserBackend, Bypass, DpdfNet (+28 more)

### Community 29 - "bot.rs"
Cohesion: 0.05
Nodes (58): SharedFilesView, DrawGameView, admin_moderation_mute_move_and_kick(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end() (+50 more)

### Community 30 - ".state"
Cohesion: 0.06
Nodes (31): MusicRequest, AddToPlaylist, ChannelReleases, ClearQueue, CreatePlaylist, CreatePlaylistFromLink, DeletePlaylist, Enqueue (+23 more)

### Community 31 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (17): After, MusicWin, ImportRun, MusicWin, MusicWin, MusicWin, looks_like_link(), MusicWin (+9 more)

### Community 32 - "VideoCodec"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_PACKET_SAMPLES, MAX_OPUS_STEREO_PACKET_SAMPLES (+13 more)

### Community 33 - "bot_panels.rs"
Cohesion: 0.10
Nodes (32): SharedFileDto, chat_attachments_are_listed_while_their_message_lives(), check_manage(), duplicate_uploads_with_same_content_are_listed_once(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions(), LIBRARY_EVENT_CAPACITY (+24 more)

### Community 34 - "App"
Cohesion: 0.13
Nodes (26): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+18 more)

### Community 36 - "MusicRequest"
Cohesion: 0.10
Nodes (30): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase() (+22 more)

### Community 37 - "models.rs"
Cohesion: 0.07
Nodes (39): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+31 more)

### Community 38 - "sender.rs"
Cohesion: 0.09
Nodes (23): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+15 more)

### Community 39 - "AtomicBool"
Cohesion: 0.10
Nodes (9): MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, Shared, State, surface_id() (+1 more)

### Community 40 - "CachedTrack"
Cohesion: 0.07
Nodes (20): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CachedTrack, CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), make_canonical_key(), migrate_tracks_columns() (+12 more)

### Community 41 - "transfers.rs"
Cohesion: 0.06
Nodes (19): read_cbor_frame(), write_cbor_frame(), handle_word_lists_stream(), word_list_error(), answer(), handle_files_stream(), broadcast_control(), handle_control_message() (+11 more)

### Community 42 - "blobs.rs"
Cohesion: 0.06
Nodes (30): DownloadChunkHeader, AEAD_BLOCK_CIPHERTEXT_LEN, BlobRecord, commit_new_blob_and_attachment(), find_existing_blob(), has_column(), insert_dedup_attachment_in_tx(), load_blob_access() (+22 more)

### Community 43 - "StreamKind"
Cohesion: 0.06
Nodes (25): ChannelLog, ChatState, GROUP_MS, apply_rows(), attachment_kind(), format_time(), invite_body(), invite_round_trip() (+17 more)

### Community 44 - "ClientSession"
Cohesion: 0.09
Nodes (16): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, PALETTE, MAX_DIAMETER_PX, sanitize_op(), DrawChatEntry (+8 more)

### Community 45 - "MusicRequest"
Cohesion: 0.09
Nodes (37): apply_status(), MAX_VIEWER_IMAGE_BYTES, PLAYER_H, PLAYER_W, seek(), seek_relative(), start_pump(), ViewerState (+29 more)

### Community 46 - "share.rs"
Cohesion: 0.22
Nodes (13): apply_quality(), codec_text(), FRAME_RATES, index(), install(), load_sources(), open_dialog(), portal_sources_explain_the_system_picker() (+5 more)

### Community 47 - "ffmpeg.rs"
Cohesion: 0.07
Nodes (17): list_audio_devices(), peer_join_channel_cue(), ClientController, DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line() (+9 more)

### Community 48 - "share_audio/mod.rs"
Cohesion: 0.14
Nodes (10): SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ, ShareAudioDecoder, ShareAudioEncoder, stereo_opus_round_trip_keeps_the_tone() (+2 more)

### Community 49 - "screenshot.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 50 - "instant"
Cohesion: 0.04
Nodes (43): SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend, ChatSend, Connect (+35 more)

### Community 51 - "src/view.rs"
Cohesion: 0.06
Nodes (36): Catalog, change(), decode_frame(), emoji_cache_dir(), emoji_cache_path(), EmojiEntry, encode_png(), ensure_anim_timer() (+28 more)

### Community 52 - "music/window.rs"
Cohesion: 0.09
Nodes (36): History, history_groups_typing(), Local, ARCHIVE, AUDIO, CATEGORIES, counts(), DOCUMENT (+28 more)

### Community 53 - "store/draw_word_lists.rs"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 54 - "ServerError"
Cohesion: 0.11
Nodes (24): BotPanelFrame, Error, Incoming, Publish, Removed, Reply, Request, Respond (+16 more)

### Community 55 - "BotPanelResponse"
Cohesion: 0.10
Nodes (30): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+22 more)

### Community 56 - "draw.rs"
Cohesion: 0.09
Nodes (33): on_focus_changed(), on_intent(), open_with_address(), drop_files(), ensure_unzoomed(), GetCursorPos(), hwnd(), in_ptt_channel() (+25 more)

### Community 57 - "BotPanelResponse"
Cohesion: 0.07
Nodes (28): ChatFrame, AvatarChanged, Committed, CreateVideoEmoji, DeleteMessage, EditHistory, EditMessage, Error (+20 more)

### Community 58 - "pixels.rs"
Cohesion: 0.19
Nodes (9): build_stream(), Filler, filler(), mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence(), RING_SECONDS, volume_is_clamped_and_sanitised() (+1 more)

### Community 59 - "ControlMessage"
Cohesion: 0.06
Nodes (27): MediaAudioOutput, MediaAudioShared, MediaPlayerCommand, Pause, Play, SetVolume, ABANDON_AFTER, apply_command() (+19 more)

### Community 60 - "share_audio/mod.rs"
Cohesion: 0.09
Nodes (13): LogReload, composer_previews_mentions_and_emoji(), Headless, key(), picture(), camera_and_application_sound_selection(), chat_scroll_and_prepend(), chat_social_actions() (+5 more)

### Community 61 - "path"
Cohesion: 0.13
Nodes (5): DrawGame, Effects, Player, remaining_ms(), WordPick

### Community 62 - "stats.rs"
Cohesion: 0.27
Nodes (14): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+6 more)

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.08
Nodes (32): status_code(), MAX_QUEUE, only_real_changes_and_seeks_republish(), panel(), playlist_links_are_told_apart_from_songs_in_a_playlist(), build_panel(), DRIFT_MS, index() (+24 more)

### Community 64 - "mumina-client-core/src/lib.rs"
Cohesion: 0.06
Nodes (24): BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error, PeerJoined (+16 more)

### Community 65 - "BotPanels"
Cohesion: 0.10
Nodes (30): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+22 more)

### Community 66 - "screen_share.rs"
Cohesion: 0.08
Nodes (19): entry_from_saved(), entry_from_cached(), entry_from_resolved(), MAX_CONSECUTIVE_ERRORS, ResolvedLinkPlaylist, duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track() (+11 more)

### Community 67 - "fuzzy.rs"
Cohesion: 0.27
Nodes (8): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), is_word_boundary(), match_token(), within_one_edit()

### Community 68 - "MusicSource"
Cohesion: 0.20
Nodes (19): ago(), cache_figures_read_naturally(), cache_text(), clock(), duration(), history_rows(), library_rows(), library_summary() (+11 more)

### Community 69 - "deserialize"
Cohesion: 0.05
Nodes (62): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+54 more)

### Community 71 - "CachedTrack"
Cohesion: 0.13
Nodes (23): CF_DIB, CF_HDROP, ClipboardGuard, CloseClipboard(), copy_global_bytes(), DragQueryFileW(), FILE_LIST_MIMES, from_hex() (+15 more)

### Community 72 - "MusicRequest"
Cohesion: 0.10
Nodes (19): CANVAS, clamp_point(), doubled_area(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), lasso_polygon(), LASSO_SPACING (+11 more)

### Community 73 - "updater.rs"
Cohesion: 0.11
Nodes (24): on_snapshot(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+16 more)

### Community 74 - "share_audio/mod.rs"
Cohesion: 0.10
Nodes (21): MusicBotEngine, read_song_chunk(), song_chunks_cover_the_file_exactly(), song_file_name(), song_file_names_read_well_and_are_safe(), SongFileSource, a_full_listing_page_fits_in_one_frame(), can_manage_shared_file() (+13 more)

### Community 75 - "CameraPreview"
Cohesion: 0.09
Nodes (29): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+21 more)

### Community 76 - "workers.rs"
Cohesion: 0.13
Nodes (34): Client, album_lockup(), ALBUM_PLAYLIST_PREFIX, album_url(), BROWSER_USER_AGENT, collect_albums(), collect_continuation_tokens(), collect_named() (+26 more)

### Community 77 - "ClientSnapshot"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 78 - "PublicKeyBytes"
Cohesion: 0.06
Nodes (52): chat_event(), map_event(), ChannelReadState, ChatMessageDto, ChatPost, EmojiSummary, HistoryQuery, After (+44 more)

### Community 79 - "decode_loop"
Cohesion: 0.10
Nodes (19): PartyPlayer, run_party_sync(), SYNC_INTERVAL, WatchPartyPlayerView, clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone() (+11 more)

### Community 80 - "deserialize"
Cohesion: 0.07
Nodes (28): load_cert_and_key(), ServerError, Crypto, InvalidConfig, Io, Net, Protocol, Sqlite (+20 more)

### Community 81 - "attach.rs"
Cohesion: 0.09
Nodes (20): AUDIO_QUEUE_PACKETS, MAX_BACKLOG_SAMPLES, blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame (+12 more)

### Community 82 - "match_token"
Cohesion: 0.10
Nodes (27): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+19 more)

### Community 83 - "PublicKeyBytes"
Cohesion: 0.09
Nodes (39): attach_path(), attachment_at(), find_attachment_by_id(), FULL_H, FULL_W, install(), load_thumb(), open_attachment() (+31 more)

### Community 84 - "draw.rs"
Cohesion: 0.08
Nodes (40): apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), device_labels(), DPDFNET_MODELS (+32 more)

### Community 85 - "mumina-protocol/src/lib.rs"
Cohesion: 0.08
Nodes (35): ALPN_PROTOCOL, AVATAR_BYTES, AVATAR_SIDE, MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES, MAX_FRAME_BYTES, MAX_SCREEN_SOURCE_NAME_CHARS (+27 more)

### Community 86 - "SocialEvent"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 87 - "thumb.rs"
Cohesion: 0.10
Nodes (10): Action, Clear, Fill, Paste, Stroke, DrawingSurface, js_round(), DrawingSurface (+2 more)

### Community 88 - "workers.rs"
Cohesion: 0.12
Nodes (15): alsa_buffer_size_avoids_tiny_periods(), apply_buffer_hint(), build_capture_stream(), build_playback_stream(), compute_alsa_buffer_size(), compute_non_alsa_buffer_size(), non_alsa_buffer_size_enforces_20ms_floor(), pick_f32_config() (+7 more)

### Community 89 - "VideoError"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 90 - "mumina_music_bot.rs"
Cohesion: 0.13
Nodes (11): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main(), Cli (+3 more)

### Community 91 - "super"
Cohesion: 0.07
Nodes (33): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, canvas_refuses_points_past_the_cap(), CanvasReject, Full (+25 more)

### Community 92 - "cues/mod.rs"
Cohesion: 0.06
Nodes (30): W, attach(), back(), detach(), invite(), leave(), mark_invited(), on_snapshot() (+22 more)

### Community 93 - "ServerState"
Cohesion: 0.28
Nodes (16): app_key(), apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, garbage_dump_yields_empty_graph(), Graph, is_foreign_app_stream() (+8 more)

### Community 94 - "mumina_bot_bridge.rs"
Cohesion: 0.08
Nodes (22): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop() (+14 more)

### Community 95 - "pathbuf"
Cohesion: 0.11
Nodes (13): ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS, KeyframeGate (+5 more)

### Community 96 - "share.rs"
Cohesion: 0.10
Nodes (19): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+11 more)

### Community 97 - "mentions.rs"
Cohesion: 0.08
Nodes (30): DrawCustomWord, DrawPlayerInfo, MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS, MAX_DRAW_WORD_CHARS, MAX_SAVEABLE_WORDS, CustomWord, MAX_CUSTOM_WORDS_TOTAL (+22 more)

### Community 98 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 99 - "deserialize"
Cohesion: 0.16
Nodes (17): model_manifest_has_verified_entries_and_sha256_check(), compute_file_sha256(), default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry (+9 more)

### Community 100 - "SessionEvent"
Cohesion: 0.06
Nodes (34): SessionEvent, AvatarChanged, ChannelCreated, ChannelDeleted, ChannelsReordered, ChannelUpdated, ChatError, ChatMessage (+26 more)

### Community 101 - "cue_player.rs"
Cohesion: 0.08
Nodes (15): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+7 more)

### Community 102 - "share.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 103 - "emoji.rs"
Cohesion: 0.15
Nodes (16): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+8 more)

### Community 104 - "watch"
Cohesion: 0.08
Nodes (11): choose(), FilesUi, range_toggle_and_reverse(), sync_models(), FilesUi, detach(), Layout, load() (+3 more)

### Community 105 - "youtube_topic.rs"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 106 - "ClientSession"
Cohesion: 0.14
Nodes (14): BRIDGE, CameraBridge, compose(), compose_draws_both_feeds(), convert(), DUAL, dual_layout_follows_display_rotation(), install() (+6 more)

### Community 107 - "mixer.rs"
Cohesion: 0.13
Nodes (15): encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), push_all() (+7 more)

### Community 108 - "x11.rs"
Cohesion: 0.13
Nodes (9): android_system_roots(), DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version() (+1 more)

### Community 109 - "desktop/src/music/mod.rs"
Cohesion: 0.14
Nodes (23): ART_PX, bar_request(), install(), Local, MusicUi, on_changed(), on_snapshot(), parse_thumb_id() (+15 more)

### Community 110 - "Origin"
Cohesion: 0.11
Nodes (10): MusicBotEngine, MusicBotCore, MusicBotEngine, MusicEngineConfig, Origin, Chat, Panel, MusicBotEngine (+2 more)

### Community 111 - "StorageKey"
Cohesion: 0.17
Nodes (12): attachment_meta_aead_round_trip_and_aad_binding(), CryptoError, DecryptFailed, EncryptFailed, InvalidSignature, Io, dek_wrapping_round_trip_and_aad_binding(), draw_words_aad() (+4 more)

### Community 112 - "mumina-audio/src/lib.rs"
Cohesion: 0.08
Nodes (23): bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), compute_rms_db(), DEFAULT_DPDFNET_MODEL, dpdfnet_real_model_denoises_and_resets_cleanly(), mixer_sums_multiple_senders_with_soft_limiter() (+15 more)

### Community 113 - "App"
Cohesion: 0.10
Nodes (10): attribute(), capture(), Devices, com, count, items, mf, mum_camera_list() (+2 more)

### Community 114 - "android/mod.rs"
Cohesion: 0.12
Nodes (17): call_void(), init(), move_to_background(), notify(), on_back(), on_snapshot(), open_path(), open_url() (+9 more)

### Community 115 - "settings_map.rs"
Cohesion: 0.21
Nodes (9): CHOOSE_TIME, MAX_PLAYERS, deliver(), event(), handle_draw_game_request(), Outbound, ServerState, spawn_draw_game_ticker() (+1 more)

### Community 116 - "upload.rs"
Cohesion: 0.13
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 117 - "share_audio/linux.rs"
Cohesion: 0.13
Nodes (5): DrawUi, DrawUi, DrawUi, models(), wire()

### Community 118 - "desktop/src/music/mod.rs"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 120 - "DecodedPixelFormat"
Cohesion: 0.07
Nodes (19): ClientController, MAX_MEDIA_PLAYERS, MediaFrame, MediaFramePull, Empty, Frame, Gone, MediaPlayerHub (+11 more)

### Community 122 - "ClientController"
Cohesion: 0.10
Nodes (27): label(), WordLists, ClientController, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove (+19 more)

### Community 123 - "mumina-net/src/lib.rs"
Cohesion: 0.14
Nodes (11): bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD, start_server(), temp_dir() (+3 more)

### Community 124 - "ShareAudioCapture"
Cohesion: 0.10
Nodes (6): Callback, ended, ready, refs, sample, STDMETHODCALLTYPE

### Community 125 - "VideoSink"
Cohesion: 0.25
Nodes (6): decoder_thread(), DecoderConfig, DecoderHandle, SinkState, spawn_decoder(), VideoSink

### Community 126 - "receive_drop"
Cohesion: 0.15
Nodes (9): Dropped, is_would_block(), poll_readable(), read_with_timeout(), Reader, receive_drop(), run(), setup() (+1 more)

### Community 127 - "duration"
Cohesion: 0.09
Nodes (23): DecodedFrame, DECODER_QUEUE_FRAMES, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED (+15 more)

### Community 128 - "rc"
Cohesion: 0.08
Nodes (23): default-days, semver-major-days, semver-minor-days, semver-patch-days, patterns, github-actions, rust-minor-and-patch, slint (+15 more)

### Community 129 - "ModelRc"
Cohesion: 0.14
Nodes (24): package-server-linux, steps, steps, if, name, runs-on, steps, steps (+16 more)

### Community 130 - "MusicSource"
Cohesion: 0.19
Nodes (5): color(), COLORS, Game, open(), time()

### Community 131 - "workers.rs"
Cohesion: 0.11
Nodes (19): HIGHLIGHT, HIGHLIGHT_ALPHA, highlight(), image(), lasso_commands(), lasso_loop_closes_and_highlight_follows_the_mask(), body(), Canvas (+11 more)

### Community 132 - "IdentityKeypair"
Cohesion: 0.20
Nodes (7): auth_challenge_binds_nonce_and_cert(), build_auth_signing_input(), InvalidKey, identity_export_import_and_save_round_trip(), IdentityKeypair, verify_auth_challenge(), write_secret_file()

### Community 133 - "bot_e2e.rs"
Cohesion: 0.15
Nodes (11): bundle_relative(), extract(), is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version() (+3 more)

### Community 134 - "decode_loop"
Cohesion: 0.20
Nodes (7): Cli, display_name(), main(), MAX_ECHO_SECONDS, PartyBot, pick_channel(), run_session()

### Community 135 - "share_audio.rs"
Cohesion: 0.20
Nodes (11): list_share_audio_apps(), share_audio_support(), ShareAudioApp, ShareAudioMode, Application, SystemExceptSelf, ShareAudioSupport, ClientController (+3 more)

### Community 136 - "media_player/mod.rs"
Cohesion: 0.11
Nodes (10): ClientController, Draft, Tool, Erase, Gate, Lower, Paint, Place (+2 more)

### Community 137 - "DrawUi"
Cohesion: 0.12
Nodes (3): ActiveLocalShare, ClientController, encoder_config_from_settings()

### Community 138 - "HotkeyBackendStatus"
Cohesion: 0.16
Nodes (5): chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub

### Community 139 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.11
Nodes (4): BytesVisitor, deserialize(), Item, serialize()

### Community 140 - "BridgeEvent"
Cohesion: 0.12
Nodes (15): BridgeChannel, BridgeEvent, Channels, Chat, ConnectFailed, Disconnected, Error, PeerJoined (+7 more)

### Community 141 - "MffEncoderConfig"
Cohesion: 0.15
Nodes (9): MAX_THUMBNAIL_PX, BoxFuture, ResolvedChannelReleases, DownloadedMedia, MediaResolver, ResolvedPlaylist, ResolvedTrack, MockResolver (+1 more)

### Community 142 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.13
Nodes (28): adjacent_bays_work_without_driving_out_of_the_pit_lane(), bumper_contact_transfers_speed_without_passing_through(), different_crews_service_cars_in_parallel_and_one_crew_cannot_double_book(), full_grid_and_host_transfer(), gates_in_order_then_forward_crossing_only(), impacts_and_elevation_affect_the_same_throttle_input(), pine_bay_can_be_finished_with_driver_input_alone(), practice() (+20 more)

### Community 143 - "collaboration/racing.rs"
Cohesion: 0.18
Nodes (6): Driver, Mode, Local, Online, View, wait()

### Community 144 - "bridge_e2e.rs"
Cohesion: 0.22
Nodes (6): bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 145 - "bot_e2e.rs"
Cohesion: 0.09
Nodes (21): name, runs-on, steps, jobs, cargo-audit, name, on, pull_request (+13 more)

### Community 147 - "pathbuf"
Cohesion: 0.14
Nodes (5): init(), open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 148 - "music/controller.rs"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 149 - "settings_ui.rs"
Cohesion: 0.22
Nodes (19): builds_channel_search_and_releases_urls(), clean_channel_name(), collect_release_entries(), json_entry_to_channel(), json_entry_to_release(), normalize_youtube_url(), parse_channel_releases_json(), parse_channel_search_json() (+11 more)

### Community 150 - "ClientSnapshot"
Cohesion: 0.09
Nodes (17): apply_snapshot(), apply_telemetry(), hotkey_warning(), is_connected(), meter_level(), meter_maps_db_range(), on_disconnected(), peer_row() (+9 more)

### Community 151 - "ProtocolError"
Cohesion: 0.06
Nodes (30): MAX_VIDEO_FRAME_BYTES, MAX_VIDEO_TILES, PROTOCOL_VERSION, ProtocolError, CborEncode, DatagramTooShort, FrameTooLarge, InvalidVideoPayload (+22 more)

### Community 152 - "duration"
Cohesion: 0.06
Nodes (15): CONNECT_TIMEOUT, PARTY_CONFIRM_TIMEOUT, order(), ChatHistoryPageRaw, ConnectParams, PendingEditHistoryMap, PendingHistoryMap, PendingPosts (+7 more)

### Community 153 - "encode_cbor_frame"
Cohesion: 0.18
Nodes (11): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+3 more)

### Community 154 - ".social_db"
Cohesion: 0.15
Nodes (4): refresh_library(), app_project_dirs(), string_model(), sync_model()

### Community 155 - "check_pinned_deps.py"
Cohesion: 0.18
Nodes (15): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, display_fingerprint(), fingerprint_wrapping_preserves_all_digits() (+7 more)

### Community 156 - "stats.rs"
Cohesion: 0.21
Nodes (10): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), PasteMask, see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws() (+2 more)

### Community 157 - "receive_drop"
Cohesion: 0.18
Nodes (18): escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len(), links_become_markdown_links() (+10 more)

### Community 158 - "pixels.rs"
Cohesion: 0.06
Nodes (29): download_decoded(), frame_loop(), spawn_rgba_watch(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_decoded(), frame() (+21 more)

### Community 159 - "share_audio.rs"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 160 - "camera.rs"
Cohesion: 0.18
Nodes (6): Bridge, parse_lenses(), call_string(), public_dir(), resources_dir(), resource_dirs()

### Community 161 - "AppCapture"
Cohesion: 0.18
Nodes (7): AppCapture, dump_graph(), link_app(), list_apps(), real_pipewire_app_capture(), support(), tool_on_path()

### Community 162 - "messages.rs"
Cohesion: 0.13
Nodes (13): Car, normal(), pair(), resolve(), scenery(), drive(), handling(), Motion (+5 more)

### Community 164 - "IdentityKeypair"
Cohesion: 0.18
Nodes (18): UiState, an_empty_query_lists_everyone_up_to_the_limit(), cand(), Candidate, gather(), insert(), install(), MAX_QUERY_CHARS (+10 more)

### Community 165 - "include"
Cohesion: 0.27
Nodes (7): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size()

### Community 166 - "protocol.rs"
Cohesion: 0.22
Nodes (7): BRIDGE_PROTOCOL_VERSION, BridgeAttachment, decode_pcm_s16le_b64(), encode_pcm_s16le_b64(), pcm_decode_rejects_bad_input(), pcm_encode_clips_out_of_range_samples(), pcm_roundtrip_is_exact_for_16_bit_values()

### Community 167 - "fuzzy.rs"
Cohesion: 0.16
Nodes (7): STREAM_BLOCK_BYTES, STREAM_CACHE_BLOCKS, open_chunked_download_stream(), read_range_chunks(), RemoteMediaReader, RemoteReaderInit, ChunkedDownloadRequest

### Community 168 - "Bundle"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 169 - "GameEffect"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 171 - "files/window.rs"
Cohesion: 0.11
Nodes (6): close(), wire(), wire_window(), wire(), wire_window(), wire_detached_window()

### Community 172 - "BridgeCommand"
Cohesion: 0.20
Nodes (10): execute(), run_ordered_commands(), BridgeCommand, JoinChannel, Quit, SendFile, SendMessage, SetVoiceState (+2 more)

### Community 173 - "ChannelId"
Cohesion: 0.16
Nodes (7): ChatHistoryPageView, DownloadedMedia, to_chat_message_view(), SharedFilesHandle, ClientSession, ChannelId, AttachmentMetaDto

### Community 174 - "thumb.rs"
Cohesion: 0.21
Nodes (9): decode_and_scale_to_jpeg(), fetch_preview_thumbnail(), MAX_PASSTHROUGH_BYTES, MAX_PREVIEW_DOWNLOAD_BYTES, MAX_PREVIEW_ENTRIES, normalize_thumbnail_512(), PREVIEW_FETCH_TIMEOUT, scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists() (+1 more)

### Community 175 - "tests/media_playback.rs"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 176 - "DecodedPixelFormat"
Cohesion: 0.22
Nodes (8): SHARE_AUDIO_CHANNELS, ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 177 - "desktop/build.rs"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

### Community 179 - "delivery.rs"
Cohesion: 0.42
Nodes (7): Delivery, install(), Outgoing, remember(), submit(), sync(), take_failed()

### Community 180 - "ClientController"
Cohesion: 0.12
Nodes (16): ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN (+8 more)

### Community 181 - "ClipboardAttachment"
Cohesion: 0.22
Nodes (9): reader(), attachment_from_offers(), ClipboardAttachment, FilePath, Image, offers_prefer_existing_files_then_images(), oversized_or_empty_images_are_skipped(), read_with_tool() (+1 more)

### Community 182 - "ShareAudioRx"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 183 - ".connect"
Cohesion: 0.15
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 185 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.21
Nodes (7): find_downloaded_thumbnail(), validate_media_url(), YtDlpConfig, YtDlpResolver, releases_of(), topic_channel_lists_albums_beyond_the_home_shelf(), topic_channel_lists_its_albums()

### Community 186 - "controller/connect.rs"
Cohesion: 0.14
Nodes (20): check_media_compatibility(), decode_local_video_preview_rgba(), decode_still_image_rgba(), frame_level(), guess_mime_from_filename(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES (+12 more)

### Community 188 - "ShareAudioCapture"
Cohesion: 0.25
Nodes (6): open_share_audio(), ShareAudioCapture, ShareAudioSource, Application, Synthetic, SystemExceptSelf

### Community 189 - "desktop/src/lib.rs"
Cohesion: 0.43
Nodes (4): resource_dirs(), run(), run_android(), run_client()

### Community 190 - "sink.rs"
Cohesion: 0.34
Nodes (8): after_model_installed(), ClientController, install_selected(), model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 191 - "ClientController"
Cohesion: 0.21
Nodes (6): VERSION_FILE, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 193 - "BridgeEvent"
Cohesion: 0.16
Nodes (14): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+6 more)

### Community 194 - "Reaction"
Cohesion: 0.14
Nodes (18): Cli, Command, HashPassword, Init, Run, mumina-android, mumina-audio, mumina-bot (+10 more)

### Community 195 - "VoiceFlags"
Cohesion: 0.23
Nodes (12): json_entry_to_track(), parse_playlist_json(), parse_search_results_json(), parse_single_track_json(), parses_youtube_search_and_flat_playlist_json(), pick_thumbnail_url(), ReleaseSource, TopicHomePage (+4 more)

### Community 196 - "ReplyPreview"
Cohesion: 0.15
Nodes (13): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+5 more)

### Community 197 - "duration"
Cohesion: 0.11
Nodes (10): Bundle, .ALL, Bot, Server, Result, save_state(), bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE (+2 more)

### Community 198 - "music/download.rs"
Cohesion: 0.11
Nodes (14): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), show_status() (+6 more)

### Community 199 - "Target"
Cohesion: 0.43
Nodes (7): install_apk(), apply(), install_target(), Target, Apk, AppImage, Installer

### Community 200 - "mumina-protocol/src/racing.rs"
Cohesion: 0.05
Nodes (50): BRAKE, Event, Circuit, Error, Update, GAS, HEIGHT, HZ (+42 more)

### Community 201 - ".generate"
Cohesion: 0.38
Nodes (4): draw_word_list_aead_binds_list_owner_and_revision(), media_chunk_aad(), media_chunk_aead_detects_reordering_and_truncation(), media_chunk_nonce()

### Community 202 - "CryptoError"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, steps (+4 more)

### Community 204 - "super"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 205 - "VideoError"
Cohesion: 0.10
Nodes (14): H264EncoderConfig, H264Decoder, H264Encoder, REASON, VideoError, Cancelled, CaptureFailed, CaptureUnavailable (+6 more)

### Community 208 - "thumbnails.rs"
Cohesion: 0.18
Nodes (11): jobs, package-android, package-bot-linux, verify, name, runs-on, if, name (+3 more)

### Community 211 - "collaboration/draw_game.rs"
Cohesion: 0.44
Nodes (8): playback_available(), plays_raw_video_frames_in_order_with_timestamps(), plays_real_h264_aac_mp4_when_ffmpeg_cli_exists(), rejects_garbage_input(), resamples_audio_to_output_rate(), scales_pictures_into_requested_box(), wav(), y4m()

### Community 212 - "server/video.rs"
Cohesion: 0.43
Nodes (6): cut_rotate_and_resize_are_one_replayable_action(), magic_lasso_picks_only_the_drawing_it_loops_around(), paste_copies_pixels_undoes_and_replays(), replay_reproduces_identical_pixels(), stroke(), transparent_paste_leaves_out_the_white_background()

### Community 213 - "WatchPartyAction"
Cohesion: 0.42
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 214 - "thumb_cache.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 215 - "music/download.rs"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 216 - "draw_mask.rs"
Cohesion: 0.22
Nodes (8): name, on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 217 - "SocketAddr"
Cohesion: 0.39
Nodes (3): embed_one!, embed_two!, SoundCue

### Community 218 - "CameraPreview.java"
Cohesion: 0.60
Nodes (3): controller_tracks_denoiser_status_and_loopback_safely(), model_manager_verifies_checksum_and_deletes_model(), temp_dir()

### Community 219 - "tests/signature.rs"
Cohesion: 0.57
Nodes (7): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), changing_models_during_install_checks_the_latest_selection(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 221 - "ProtocolError"
Cohesion: 0.25
Nodes (8): MfmItem, audio, audio_frames, height, pts_ms, video, video_len, width

### Community 222 - "MediaPlayerOptions"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

### Community 224 - "mumina-video/build.rs"
Cohesion: 0.43
Nodes (3): DelayEstimator, HALF_WINDOW_MS, tracks_queue_growth_and_ignores_constant_clock_offset()

### Community 225 - "next_event_matching"
Cohesion: 0.29
Nodes (7): publish-release, contents, if, name, needs, permissions, runs-on

### Community 231 - "MusicWindow"
Cohesion: 0.33
Nodes (5): Downloads, Fixed, Known limitations, What's new, What to test

### Community 232 - "Selection"
Cohesion: 0.50
Nodes (4): ANDROID_NDK, ANDROID_NDK_ROOT, build_opus(), build-apk.sh script

### Community 235 - "HRESULT"
Cohesion: 0.40
Nodes (4): Downloads, Known limitations, Quick start, What to test

### Community 236 - "rc"
Cohesion: 0.11
Nodes (16): ClipboardUi, on_window_event(), receive_drops(), shutdown(), drop_on_surface(), Calibration, finish(), install() (+8 more)

## Knowledge Gaps
- **787 isolated node(s):** `Local`, `Online`, `ClientController`, `Audio`, `AuthRejected` (+782 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2313 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **133 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SessionId` connect `HotkeyBackendStatus` to `ClientError`, `AudioEngine`, `ClientSession`, `share_audio.rs`, `share_audio/linux.rs`, `DrawUi`, `HotkeyBackendStatus`, `mumina-client-core/src/draw_game.rs`, `BridgeEvent`, `mumina-protocol/src/lib.rs`, `collaboration/racing.rs`, `mumina-protocol/src/bot_panel.rs`, `desktop/src/media.rs`, `share_audio_rx.rs`, `attach.rs`, `ClientSnapshot`, `ProtocolError`, `duration`, `bridge/mod.rs`, `mumina-net/src/lib.rs`, `messages.rs`, `protocol.rs`, `transfers.rs`, `ClientSession`, `ChannelId`, `ServerError`, `BotPanelResponse`, `path`, `mumina-client-core/src/lib.rs`, `mumina-protocol/src/racing.rs`, `PublicKeyBytes`, `.bot_panel_request`, `decode_loop`, `attach.rs`, `mumina-protocol/src/lib.rs`, `SocialEvent`, `super`, `pathbuf`, `mentions.rs`, `SessionEvent`, `youtube_topic.rs`, `mixer.rs`, `desktop/src/music/mod.rs`, `settings_map.rs`, `VideoSink`, `duration`?**
  _High betweenness centrality (0.065) - this node is a cross-community bridge._
- **Are the 55 inferred relationships involving `App` (e.g. with `DrawUi` and `MusicUi`) actually correct?**
  _`App` has 55 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Local`, `Online`, `ClientController` to the rest of the system?**
  _787 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientError` be split into smaller, more focused modules?**
  _Cohesion score 0.04269662921348315 - nodes in this community are weakly interconnected._
- **Why does `App` connect `panel_publish.rs` to `MusicSource`, `workers.rs`, `FilesUi`, `share_audio/linux.rs`, `mumina-protocol/src/lib.rs`, `mumina-protocol/src/bot_panel.rs`, `emoji.rs`, `ClientSnapshot`, `.social_db`, `check_pinned_deps.py`, `receive_drop`, `pixels.rs`, `hotkeys/linux.rs`, `IdentityKeypair`, `files/window.rs`, `StreamKind`, `ClientSession`, `MusicRequest`, `share.rs`, `delivery.rs`, `src/view.rs`, `ClipboardAttachment`, `draw.rs`, `share_audio/mod.rs`, `stats.rs`, `attach`, `music/download.rs`, `updater.rs`, `NetError`, `PublicKeyBytes`, `draw.rs`, `cues/mod.rs`, `watch`, `rc`, `desktop/src/music/mod.rs`, `android/mod.rs`, `share_audio/linux.rs`, `ClientController`?**
  _High betweenness centrality (0.065) - this node is a cross-community bridge._
- **Should `.state` be split into smaller, more focused modules?**
  _Cohesion score 0.0344886170574244 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ChannelId` to `ClientError`, `ClientSession`, `panel_publish.rs`, `share_audio/linux.rs`, `src/controller.rs`, `mumina-client-core/src/draw_game.rs`, `BridgeEvent`, `mumina-protocol/src/lib.rs`, `HotkeyBackendStatus`, `ClientSnapshot`, `ProtocolError`, `duration`, `mumina-net/src/lib.rs`, `bot_panels.rs`, `instant`, `protocol.rs`, `transfers.rs`, `blobs.rs`, `StreamKind`, `BridgeCommand`, `ffmpeg.rs`, `ClientController`, `music/window.rs`, `BotPanelResponse`, `BotPanelResponse`, `controller/connect.rs`, `mumina-client-core/src/lib.rs`, `ReplyPreview`, `share_audio/mod.rs`, `PublicKeyBytes`, `decode_loop`, `deserialize`, `attach.rs`, `mumina-protocol/src/lib.rs`, `mumina_music_bot.rs`, `super`, `SessionEvent`, `desktop/src/music/mod.rs`, `settings_map.rs`, `shared_files.rs`?**
  _High betweenness centrality (0.047) - this node is a cross-community bridge._