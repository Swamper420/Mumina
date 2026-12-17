# Graph Report - Mumina  (2026-12-17)

## Corpus Check
- 310 files · ~357,322 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 144 file(s) not represented in the graph (top: .opus 74, .slint 52, (none) 4)
- WARNING: 144 of 628 files seen (23%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 7335 nodes · 19272 edges · 336 communities (199 shown, 137 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 894 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `26ee571a`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ClientError
- .state
- ClientError
- super
- capture/linux.rs
- FilesUi
- format_cert_fingerprint
- StorageKey
- share_audio/linux.rs
- src/controller.rs
- ClientController
- mixer.rs
- mumina-client-core/src/bot_panel.rs
- arc
- mumina-protocol/src/lib.rs
- jvm.rs
- screenshot.rs
- SharedFileView
- bridge/mod.rs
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
- mumina-bot/src/lib.rs
- .state
- hotkeys/linux.rs
- video_relay.rs
- bot_panels.rs
- App
- instant
- MusicRequest
- models.rs
- sender.rs
- AtomicBool
- FilesUi
- mumina-audio/src/lib.rs
- ServerError
- StreamKind
- SessionId
- DrawUi
- ClientController
- ffmpeg.rs
- ClientController
- screenshot.rs
- instant
- src/view.rs
- music/window.rs
- PublicKeyBytes
- ServerError
- BotPanelResponse
- music/controller.rs
- BotPanelResponse
- mumina-bot/src/main.rs
- ControlMessage
- share_audio/mod.rs
- media_output.rs
- StreamKind
- mumina-client-core/src/clipboard.rs
- mumina-client-core/src/lib.rs
- ClientError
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
- ChatMessageDto
- duration
- attach.rs
- decode_loop
- deserialize
- attach.rs
- mumina-protocol/src/lib.rs
- PublicKeyBytes
- draw.rs
- share_audio_rx.rs
- SocialEvent
- mumina-protocol/src/bot_panel.rs
- mumina_camera.cpp
- JitterBuffer
- bridge_e2e.rs
- ModelRc
- clipboard_wayland.rs
- ServerState
- mumina_bot_bridge.rs
- pathbuf
- share.rs
- mentions.rs
- mumina-client-core/src/draw_game.rs
- deserialize
- emoji.rs
- deserialize
- word_lists.rs
- emoji.rs
- mumina-crypto/src/lib.rs
- desktop/src/media.rs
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
- bridge_e2e.rs
- ordering
- mumina-client-core/src/lib.rs
- mumina-server/src/watch_party.rs
- VideoSink
- ClientController
- mumina-net/src/lib.rs
- ShareAudioCapture
- draw_select.rs
- settings_ui.rs
- duration
- rc
- ModelRc
- ClientEngine
- workers.rs
- BotCommand
- mumina-audio/src/lib.rs
- decode_loop
- artist.rs
- media_player/mod.rs
- .state
- HotkeyBackendStatus
- mumina-bot/src/music/mod.rs
- mumina_bot_bridge.rs
- MffEncoderConfig
- mumina-client-core/src/watch_party.rs
- draw_mask.rs
- env
- bot_e2e.rs
- ServerConfig
- pathbuf
- VideoSink
- mumina-client-core/src/chat.rs
- sink.rs
- mumina_bot_bridge.rs
- super
- .social_db
- check_pinned_deps.py
- stats.rs
- .render_selection
- bridge/mod.rs
- share_audio.rs
- IdentityKeypair
- music/download.rs
- ClientController
- advanced_settings_telemetry.rs
- video_emoji.rs
- include
- emoji.rs
- fuzzy.rs
- PasteMask
- draw_game/mod.rs
- logging.rs
- super
- desktop/src/music/mod.rs
- CueRouter
- TrackEntry
- Tool
- DecodedPixelFormat
- runtime.rs
- draw/selection.rs
- camera.rs
- ServerStore
- AppRun
- ShareAudioRx
- PlayerShared
- Action
- controller/watch_party.rs
- desktop/src/lib.rs
- PasteMask
- mumina_music_bot.rs
- .decrypt_media_chunk
- ClientController
- BridgeEvent
- VoiceFlags
- duration
- pathbuf
- thumbnails.rs
- ProtocolError
- ClientSnapshot
- pathbuf
- match_token
- systemd.rs
- bot_song.rs
- thumbnails.rs
- DynamicImage
- c_int
- ui/lib.rs
- WatchPartyAction
- MusicState
- D
- draw_mask.rs
- SocketAddr
- CameraPreview.java
- tests/signature.rs
- PlayerShared
- MediaPlayerOptions
- tests/signature.rs
- next_event_matching

## God Nodes (most connected - your core abstractions)
1. `App` - 390 edges
2. `ClientError` - 258 edges
3. `SessionId` - 221 edges
4. `ChannelId` - 188 edges
5. `BotError` - 151 edges
6. `ServerError` - 123 edges
7. `ClientSession` - 101 edges
8. `ControlMessage` - 96 edges
9. `Bot` - 90 edges
10. `PublicKeyBytes` - 87 edges

## Surprising Connections (you probably didn't know these)
- `composites_full_jpeg_then_tiles()` --calls--> `encode_jpeg_tiles()`  [INFERRED]
  apps/desktop/src/pixels.rs → crates/mumina-protocol/src/video.rs
- `change()` --calls--> `guess_mime_from_filename()`  [INFERRED]
  apps/desktop/src/chat/emoji.rs → crates/mumina-client-core/src/chat.rs
- `message_row()` --calls--> `check_media_compatibility()`  [INFERRED]
  apps/desktop/src/chat/rows.rs → crates/mumina-client-core/src/chat.rs
- `release_playlist_name()` --calls--> `clip_chars()`  [INFERRED]
  apps/desktop/src/music/window/artist.rs → crates/mumina-protocol/src/bot_panel.rs
- `receive_drop()` --calls--> `parse_file_uri_list()`  [INFERRED]
  apps/desktop/src/clipboard_wayland.rs → crates/mumina-client-core/src/clipboard.rs

## Import Cycles
- 1-file cycle: `crates/mumina-client-core/src/clipboard.rs -> crates/mumina-client-core/src/clipboard.rs`
- 1-file cycle: `apps/desktop/src/view.rs -> apps/desktop/src/view.rs`
- 1-file cycle: `crates/mumina-server/src/store/video_emoji.rs -> crates/mumina-server/src/store/video_emoji.rs`
- 1-file cycle: `apps/desktop/src/settings_ui.rs -> apps/desktop/src/settings_ui.rs`
- 2-file cycle: `apps/desktop/src/chat.rs -> apps/desktop/src/chat/rows.rs -> apps/desktop/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_transfer/mod.rs -> crates/mumina-client-core/src/media_transfer/remote_reader.rs -> crates/mumina-client-core/src/media_transfer/mod.rs`
- 2-file cycle: `crates/mumina-client-core/src/media_transfer/mod.rs -> crates/mumina-client-core/src/media_transfer/upload.rs -> crates/mumina-client-core/src/media_transfer/mod.rs`
- 2-file cycle: `crates/mumina-client-core/src/chat.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/chat.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/types.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/types.rs`
- 2-file cycle: `crates/mumina-protocol/src/chat.rs -> crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/chat.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/voice.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/video.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/media.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-protocol/src/lib.rs -> crates/mumina-protocol/src/watch_party.rs -> crates/mumina-protocol/src/lib.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller/files.rs`
- 2-file cycle: `crates/mumina-client-core/src/files.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/files.rs`
- 2-file cycle: `apps/desktop/src/files/actions.rs -> apps/desktop/src/files/transfers.rs -> apps/desktop/src/files/actions.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/lib.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/screen_share.rs -> crates/mumina-client-core/src/controller.rs`
- 2-file cycle: `crates/mumina-client-core/src/controller.rs -> crates/mumina-client-core/src/controller/files.rs -> crates/mumina-client-core/src/controller.rs`

## Communities (336 total, 137 thin omitted)

### Community 0 - "ClientError"
Cohesion: 0.04
Nodes (30): VoiceChunk, ChatHistoryPageView, ClientController, ClientController, ClientError, Audio, AuthRejected, BotPanel (+22 more)

### Community 1 - ".state"
Cohesion: 0.04
Nodes (81): App, install(), on_event(), start_event_pump(), cancel_edit(), ChannelLog, Delivery, install() (+73 more)

### Community 2 - "ClientError"
Cohesion: 0.05
Nodes (38): AEAD_TAG_LEN, argon2_password_hash_and_verify(), ATTACHMENT_META_AAD_PREFIX, attachment_meta_aead_round_trip_and_aad_binding(), auth_challenge_binds_nonce_and_cert(), AUTH_DOMAIN_SEPARATOR, build_auth_signing_input(), cert_fingerprint_parse_round_trip() (+30 more)

### Community 3 - "super"
Cohesion: 0.05
Nodes (29): PALETTE, W, attach(), back(), detach(), invite(), leave(), mark_invited() (+21 more)

### Community 4 - "capture/linux.rs"
Cohesion: 0.07
Nodes (51): status_code(), MAX_QUEUE, only_real_changes_and_seeks_republish(), panel(), playlist_links_are_told_apart_from_songs_in_a_playlist(), artist(), build_panel(), cached_track_view() (+43 more)

### Community 5 - "FilesUi"
Cohesion: 0.04
Nodes (61): emit_audio(), emit_video(), fit_even(), frame_ms(), mfm_av_err(), mfm_avio_seek(), mfm_close(), mfm_copy_err() (+53 more)

### Community 6 - "format_cert_fingerprint"
Cohesion: 0.08
Nodes (14): Denoiser, DenoiserStatus, Bypassed, DpdfNetActive, LoadError, ModelMissing, CaptureFrameOutcome, CaptureProcessor (+6 more)

### Community 7 - "StorageKey"
Cohesion: 0.08
Nodes (34): ChannelReadState, ChatPost, EMOJI_SIDE, EmojiSummary, MAX_EMOJI_BYTES, MAX_EMOJI_DURATION_MS, MAX_EMOJI_FRAMES, MAX_EMOJI_VIDEO_SOURCE_MS (+26 more)

### Community 8 - "share_audio/linux.rs"
Cohesion: 0.08
Nodes (41): make_canonical_key(), find_downloaded_thumbnail(), BoxFuture, builds_channel_search_and_releases_urls(), clean_channel_name(), collect_release_entries(), json_entry_to_channel(), json_entry_to_release() (+33 more)

### Community 9 - "src/controller.rs"
Cohesion: 0.04
Nodes (44): ClientController, connect_resolved_addrs(), ConnectAttemptOutcome, Connected, TofuMismatch, TofuPrompt, interleave_addrs(), LAST_ADDR_CONNECT_TIMEOUT (+36 more)

### Community 10 - "ClientController"
Cohesion: 0.05
Nodes (38): configure_portal_output(), extract_portal_stream(), GrimCapturer, has_command(), has_x11_display(), is_wayland_session(), list_linux_sources(), list_x11_monitors() (+30 more)

### Community 11 - "mixer.rs"
Cohesion: 0.13
Nodes (14): encode_packets(), MAX_SENDER_GAIN, mixer_decodes_senders_with_different_frame_durations(), mixer_normalizes_loud_sender_toward_target(), mixer_preserves_stereo_separation_and_centers_mono(), mixer_resyncs_when_sender_sequence_restarts(), mixer_telemetry_reports_jitter_and_loss(), push_all() (+6 more)

### Community 12 - "mumina-client-core/src/bot_panel.rs"
Cohesion: 0.04
Nodes (78): ART_PX, back(), bar_request(), close(), install(), Local, MusicUi, on_changed() (+70 more)

### Community 13 - "arc"
Cohesion: 0.13
Nodes (11): ConnectParams, PendingEditHistoryMap, PendingHistoryMap, PendingPosts, ReceivedVideoFrame, SessionNetworkStats, VideoTrackSender, VIDEO_FRAME_HEADER_LEN (+3 more)

### Community 14 - "mumina-protocol/src/lib.rs"
Cohesion: 0.04
Nodes (40): AudioCueHandle, AudioEngineConfig, DenoiserEngineConfig, LiveAudioParams, PlaybackCommand, Clear, PlayCue, PushPacket (+32 more)

### Community 15 - "jvm.rs"
Cohesion: 0.05
Nodes (35): ShareAudioCapture, encoder_config_from_settings(), EncoderProbe, VideoCodecStatus, abr_backs_off_on_delay_and_recovers_slowly(), abr_disabled_only_restarts_on_extreme_delay(), AbrController, AbrDecision (+27 more)

### Community 16 - "screenshot.rs"
Cohesion: 0.12
Nodes (12): BANNER_H, blend_px(), compose_round_image(), compose_round_image_places_banner_above_canvas(), draw_text(), measure_text(), output_dir(), save_round_png() (+4 more)

### Community 17 - "SharedFileView"
Cohesion: 0.07
Nodes (19): cache_stores_hits_across_urls_self_heals_and_evicts_lru(), CachedTrack, CacheStats, canonicalizes_youtube_url_variants_offline(), extract_canonical_key_from_url(), is_valid_youtube_id(), migrate_tracks_columns(), move_file() (+11 more)

### Community 18 - "bridge/mod.rs"
Cohesion: 0.08
Nodes (35): ALPN_PROTOCOL, AVATAR_BYTES, AVATAR_SIDE, MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES, MAX_FRAME_BYTES, MAX_SCREEN_SOURCE_NAME_CHARS (+27 more)

### Community 19 - "share_audio_rx.rs"
Cohesion: 0.07
Nodes (23): BotError, Audio, Config, Crypto, FingerprintMismatch, Io, NotInChannel, Rejected (+15 more)

### Community 20 - "attach.rs"
Cohesion: 0.05
Nodes (33): ClientSettings, current_schema_file_keeps_explicit_48_kbps(), default_uses_highest_opus_bitrate(), DEFAULT_VOICE_MODE, DEFAULT_WATCH_PARTY_VOLUME_PCT, DenoiserBackend, Bypass, DpdfNet (+25 more)

### Community 21 - "HotkeyBackendStatus"
Cohesion: 0.07
Nodes (19): read_video_frame(), write_cbor_frame(), handle_word_lists_stream(), answer(), handle_files_stream(), broadcast_control(), handle_control_message(), handle_connection() (+11 more)

### Community 22 - "bridge/mod.rs"
Cohesion: 0.06
Nodes (45): av_err(), copy_err(), decoder_free(), lib_file_name(), lib_sym(), LibHandle, load_one(), mff_decoder_close() (+37 more)

### Community 23 - "AudioEngine"
Cohesion: 0.12
Nodes (31): SharedFileDto, chat_attachments_are_listed_while_their_message_lives(), check_manage(), duplicate_uploads_with_same_content_are_listed_once(), files_of_deleted_channels_are_hidden_and_the_schema_migrates_once(), has_column(), library_add_rename_remove_and_permissions(), LIBRARY_EVENT_CAPACITY (+23 more)

### Community 24 - "ProtocolError"
Cohesion: 0.04
Nodes (45): cue_for_id(), wire(), SoundCue, .ALL, AppClose, AppStartup, BotJoinedChannel, ChatImageSend (+37 more)

### Community 25 - "SessionId"
Cohesion: 0.06
Nodes (38): Camera, list(), open(), pipeline_delivers_rgb_and_stops(), open_linux_capturer(), list_screen_sources(), open_screen_capturer(), ScreenCapturer (+30 more)

### Community 26 - "ControlMessage"
Cohesion: 0.04
Nodes (58): format_pubkey_fingerprint(), ChannelInfo, ControlMessage, AuthErr, AuthOk, ChannelCreated, ChannelDeleted, ChannelsReordered (+50 more)

### Community 27 - "mumina-net/src/lib.rs"
Cohesion: 0.07
Nodes (21): AudioError, Capture, Codec, Denoiser, DeviceError, InvalidFrameLength, MAX_OPUS_STEREO_PACKET_SAMPLES, OPUS_MIN_FRAME_SAMPLES (+13 more)

### Community 28 - "screen_share.rs"
Cohesion: 0.11
Nodes (34): ago(), cache_figures_read_naturally(), cache_text(), duration(), history_rows(), library_rows(), library_summary(), now_ms() (+26 more)

### Community 29 - "mumina-bot/src/lib.rs"
Cohesion: 0.10
Nodes (9): BotAudioMode, MusicStereo, VoiceMono, known_servers_round_trip(), KnownServers, parses_plain_hosts_and_invites(), ServerTarget, BOT_SAMPLE_RATE_HZ (+1 more)

### Community 30 - ".state"
Cohesion: 0.09
Nodes (20): normalize_transfer_chunk_bytes(), AEAD_BLOCK_CIPHERTEXT_LEN, BlobRecord, commit_new_blob_and_attachment(), find_existing_blob(), has_column(), insert_dedup_attachment_in_tx(), load_blob_access() (+12 more)

### Community 31 - "hotkeys/linux.rs"
Cohesion: 0.07
Nodes (45): Action, Emit, None, Pick, Preview, clamp_point(), constrain(), eraser_fill_and_picker() (+37 more)

### Community 32 - "video_relay.rs"
Cohesion: 0.06
Nodes (38): round_trip(), thumbnails_are_cbor_byte_strings(), decode_cbor_payload(), encode_cbor_frame(), MAX_VIDEO_FRAME_BYTES, MAX_VIDEO_TILES, PROTOCOL_VERSION, ProtocolError (+30 more)

### Community 33 - "bot_panels.rs"
Cohesion: 0.06
Nodes (26): ListenerMsg, Forget, Packet, MAX_SPEAK_LAG, RAMP_FRAMES, run_listener(), soft_limit_sample(), soft_limit_stereo() (+18 more)

### Community 34 - "App"
Cohesion: 0.04
Nodes (42): ClientSession, bind_client_endpoint_for(), bind_server_endpoint(), peer_cert_fingerprint(), read_cbor_frame(), read_stream_kind(), recv_voice_datagram(), send_voice_datagram() (+34 more)

### Community 35 - "instant"
Cohesion: 0.10
Nodes (30): brush(), chord(), grain(), layer(), main(), render(), strike(), timebase() (+22 more)

### Community 36 - "MusicRequest"
Cohesion: 0.04
Nodes (48): After, MusicWin, ImportRun, MusicWin, MusicWin, MusicWin, looks_like_link(), MusicWin (+40 more)

### Community 37 - "models.rs"
Cohesion: 0.06
Nodes (14): main(), catmull_rom(), DECIM_48K_TO_16K_TAPS, DEFAULT_LATENCY_MS, DpdfNetConfig, DpdfNetDenoiser, ensure_ort_initialized(), Fixed3xRateAdapter (+6 more)

### Community 38 - "sender.rs"
Cohesion: 0.04
Nodes (23): Bot, BotEvent, ChannelsChanged, Chat, ChatDeleted, ChatEdited, Disconnected, Error (+15 more)

### Community 39 - "AtomicBool"
Cohesion: 0.07
Nodes (37): CHECKPOINT_EVERY, FILL_TOLERANCE, clockwise_and_reflected(), Mapping, MAX_CHECKPOINTS, MAX_DIAMETER_PX, MAX_OP_POINTS, sanitize_op() (+29 more)

### Community 40 - "FilesUi"
Cohesion: 0.05
Nodes (74): apply_speed_limits(), error(), go_to_message(), notice(), open(), play_for_everyone(), post(), publish() (+66 more)

### Community 41 - "mumina-audio/src/lib.rs"
Cohesion: 0.11
Nodes (19): load_cue_stereo(), synthesize_cue(), synthesize_cue_stereo(), bypass_denoiser_validates_frame_size(), BypassDenoiser, capture_processor_emits_eos_on_speaking_to_silent(), compute_peak_db(), DEFAULT_DPDFNET_MODEL (+11 more)

### Community 42 - "ServerError"
Cohesion: 0.09
Nodes (30): is_watch_party_mime(), MAX_WATCH_PARTY_QUEUE, mime_filter_accepts_only_audio_and_video(), position_extrapolates_only_while_playing_and_clamps_to_duration(), state(), WatchPartyAction, Pause, Play (+22 more)

### Community 43 - "StreamKind"
Cohesion: 0.15
Nodes (11): UnknownStreamKind, StreamKind, BotPanel, Chat, Control, DrawWordLists, Files, MediaDownloadChunked (+3 more)

### Community 44 - "SessionId"
Cohesion: 0.05
Nodes (3): ClientSession, ScreenShareInfo, SessionRemoval

### Community 47 - "ffmpeg.rs"
Cohesion: 0.08
Nodes (27): list_share_audio_apps(), open_share_audio(), SHARE_AUDIO_BITRATE_KBPS, SHARE_AUDIO_CHANNELS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_FRAME_SAMPLES, SHARE_AUDIO_MAX_DECODE_LEN, SHARE_AUDIO_RATE_HZ (+19 more)

### Community 48 - "ClientController"
Cohesion: 0.12
Nodes (9): duplicate_tracks_keep_their_ids_beyond_the_panel_preview(), format_progress_bar(), insert_and_move_keep_the_cursor_on_the_same_track(), Playlist, playlist_navigation_and_repeat_modes(), remove_updates_cursor_and_formats_display(), sample(), titles() (+1 more)

### Community 49 - "screenshot.rs"
Cohesion: 0.04
Nodes (43): 1. Prime Directive & Scope Discipline, 2. Codebase Intelligence: Graphify-First Workflow, 3. Repository Map & Strict Crate Boundaries, 4.1 Real-Time Audio Safety (`mumina-audio`), 4.2 Async Runtime Hygiene (`tokio`), 4.3 DPDFNet Noise Cancellation Contract, 4.4 Security & Cryptography (`mumina-crypto`), 4.5 Cross-Platform Client Discipline (Linux + Windows) (+35 more)

### Community 50 - "instant"
Cohesion: 0.09
Nodes (23): closed_listing_reports_stream_failure(), Inner, lock(), on_frame(), Pending, REQUEST_TIMEOUT, SharedFiles, SharedFilesStatus (+15 more)

### Community 51 - "src/view.rs"
Cohesion: 0.07
Nodes (23): Seek, download_bytes_chunked(), download_to_path_chunked(), read_exact_from_recv(), MAX_RESUME_ATTEMPTS, RateLimiter, read_exact_throttled(), SpeedMeter (+15 more)

### Community 52 - "music/window.rs"
Cohesion: 0.06
Nodes (47): on_focus_changed(), on_intent(), open_with_address(), mouse_back(), apply_quality(), codec_text(), FRAME_RATES, index() (+39 more)

### Community 53 - "PublicKeyBytes"
Cohesion: 0.24
Nodes (14): chat_event(), map_event(), PublicKeyBytes, catalog(), check_version(), database_unavailable(), editable_list(), label() (+6 more)

### Community 54 - "ServerError"
Cohesion: 0.09
Nodes (15): ServerError, Crypto, Io, Net, Protocol, Sqlite, Store, TomlDecode (+7 more)

### Community 55 - "BotPanelResponse"
Cohesion: 0.21
Nodes (10): MusicBotEngine, done(), failed(), is_quick(), plural(), MusicBotEngine, IncomingPanelRequest, BotPanelResponse (+2 more)

### Community 56 - "music/controller.rs"
Cohesion: 0.05
Nodes (43): FLUSH_MS, Local, MAX_CHAT, PAINT_MS, on_draw_game_event(), age_phase(), canvas_follows_turns_and_view_ages_timers(), CHAT_HISTORY (+35 more)

### Community 57 - "BotPanelResponse"
Cohesion: 0.09
Nodes (37): History, history_groups_typing(), Local, ViewerState, ARCHIVE, AUDIO, CATEGORIES, counts() (+29 more)

### Community 58 - "mumina-bot/src/main.rs"
Cohesion: 0.06
Nodes (29): pump_video_thumbs(), frame_loop(), spawn_rgba_watch(), composites_full_jpeg_then_tiles(), decode_image(), decodes_and_fits_images(), download_decoded(), frame() (+21 more)

### Community 59 - "ControlMessage"
Cohesion: 0.07
Nodes (37): DrawTurnEndReason, AllGuessed, DrawerLeft, Skipped, TimeUp, DrawTurnScore, MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS (+29 more)

### Community 60 - "share_audio/mod.rs"
Cohesion: 0.09
Nodes (36): AudioTrackStream, decode_audio_bytes(), decode_audio_bytes_stereo(), decode_audio_file(), decode_audio_file_stereo(), decode_wav_frames_stereo(), decode_with_ffmpeg_mono(), decode_with_ffmpeg_stereo() (+28 more)

### Community 61 - "media_output.rs"
Cohesion: 0.15
Nodes (8): STREAM_BLOCK_BYTES, STREAM_CACHE_BLOCKS, open_chunked_download_stream(), read_range_chunks(), RemoteMediaReader, RemoteReaderInit, ChunkedDownloadRequest, DownloadChunkHeader

### Community 62 - "StreamKind"
Cohesion: 0.11
Nodes (25): ActiveVoice, all_bundled_opus_cues_decode_cleanly_to_click_free_stereo_pcm(), changing_pack_keeps_active_voices_on_their_original_clips(), ClipBank, cue_mixer_picks_non_repeating_variants_for_multi_take_cues(), cue_mixer_plays_polyphonically_and_finishes(), CueMixer, CueRequest (+17 more)

### Community 63 - "mumina-client-core/src/clipboard.rs"
Cohesion: 0.09
Nodes (29): candidate_ordering_respects_preference_and_forced_name(), codec_runtime_status(), CodecRuntimeStatus, encoder_candidates(), EncoderPreference, Auto, HardwareOnly, SoftwareOnly (+21 more)

### Community 64 - "mumina-client-core/src/lib.rs"
Cohesion: 0.08
Nodes (30): AV_LOG_QUIET, AV_LOG_WARNING, ERR_LEN, ErrBuf, H264Decoder, H264Encoder, load(), mff_decoder_close() (+22 more)

### Community 65 - "ClientError"
Cohesion: 0.06
Nodes (22): BotPanels, BotPanelsStatus, Failed, Loading, Ready, Inner, live(), LivePanel (+14 more)

### Community 66 - "screen_share.rs"
Cohesion: 0.13
Nodes (18): ABANDON_AFTER, apply_command(), AUDIO_LOW_MS, decode_loop(), decode_one(), Decoding, flush_pending_audio(), HARD_MAX_BYTES (+10 more)

### Community 67 - "capture/windows.rs"
Cohesion: 0.10
Nodes (28): BotPanel, Music, BotPanelEntry, BotPanelFrame, Error, Incoming, Publish, Removed (+20 more)

### Community 68 - "MusicSource"
Cohesion: 0.14
Nodes (8): SessionId, CustomWord, DrawGame, Effects, Player, remaining_ms(), WordPick, builtin_words()

### Community 69 - "deserialize"
Cohesion: 0.10
Nodes (11): build_stream(), Filler, filler(), MediaAudioOutput, MediaAudioShared, mono_devices_get_downmix(), paused_output_is_silent_and_does_not_advance_clock(), plays_with_gain_counts_frames_and_fills_underrun_with_silence() (+3 more)

### Community 70 - "media_player/mod.rs"
Cohesion: 0.11
Nodes (31): boost_is_capped_by_max_boost(), boost_never_pushes_peaks_past_ceiling(), BOOST_RATE_DB_PER_S, CUT_RATE_DB_PER_S, db_to_gain(), DEFAULT_MAX_BOOST_DB, DEFAULT_TARGET_DBFS, disabled_glides_back_to_unity() (+23 more)

### Community 72 - "MusicRequest"
Cohesion: 0.11
Nodes (29): apply(), asset_file_name(), asset_names(), check(), current_version(), download_verified(), fetch_release(), install() (+21 more)

### Community 73 - "updater.rs"
Cohesion: 0.06
Nodes (49): format_timestamp(), HELP_TEXT, parse_seek(), parse_timestamp(), parses_commands_and_ignores_chatter(), SeekTarget, Absolute, Backward (+41 more)

### Community 74 - "share_audio/mod.rs"
Cohesion: 0.10
Nodes (31): attachment_from_offers(), CF_DIB, CF_HDROP, ClipboardAttachment, FilePath, Image, ClipboardGuard, CloseClipboard() (+23 more)

### Community 75 - "CameraPreview"
Cohesion: 0.10
Nodes (31): BI_RGB, BitBlt(), BitmapInfo, BitmapInfoHeader, CAPTUREBLT, CreateCompatibleBitmap(), CreateCompatibleDC(), DeleteDC() (+23 more)

### Community 76 - "ChatMessageDto"
Cohesion: 0.12
Nodes (14): ChatMessageDto, HistoryQuery, After, Around, Before, Pinned, Search, ReplyPreview (+6 more)

### Community 77 - "duration"
Cohesion: 0.07
Nodes (42): apply_status(), clock(), close_all(), close_player(), control(), install(), join_party(), leave_party() (+34 more)

### Community 78 - "attach.rs"
Cohesion: 0.08
Nodes (12): choose(), FilesUi, range_toggle_and_reverse(), sync_models(), FilesUi, Layout, load(), save() (+4 more)

### Community 79 - "decode_loop"
Cohesion: 0.19
Nodes (6): clamp_point(), drag_selects_copy_paste_move_and_drop(), Floating, lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon(), SelectTool, tiny_drags_clear_and_copies_stay_on_canvas()

### Community 80 - "deserialize"
Cohesion: 0.14
Nodes (15): run_party_sync(), clip_finishes_when_the_party_clock_passes_the_end(), drifted_or_stopped_player_is_seeked_and_started(), finished_party_does_not_restart_a_finished_player(), in_sync_playing_player_is_left_alone(), LiveWatchParty, party(), paused_party_pauses_and_parks_the_player() (+7 more)

### Community 81 - "attach.rs"
Cohesion: 0.08
Nodes (40): attach_path(), attachment_at(), download_decoded(), find_attachment_by_id(), FULL_H, FULL_W, install(), load_thumb() (+32 more)

### Community 82 - "mumina-protocol/src/lib.rs"
Cohesion: 0.07
Nodes (27): matches_substrings_subsequences_and_typos(), msg(), one_edit_bounds(), search_messages(), skips_deleted_messages(), SORTS, create_library_tables(), fuzzy_score_song() (+19 more)

### Community 83 - "PublicKeyBytes"
Cohesion: 0.07
Nodes (28): ChatFrame, AvatarChanged, Committed, CreateVideoEmoji, DeleteMessage, EditHistory, EditMessage, Error (+20 more)

### Community 84 - "draw.rs"
Cohesion: 0.18
Nodes (25): admin_moderation_mute_move_and_kick(), encrypted_chat_media_streaming_and_server_restart_persistence(), next_event_matching(), server_generates_jpeg_for_an_uploaded_video(), temp_dir(), chunked_upload_download_and_sha256_deduplication_end_to_end(), pause_resume_and_speed_limiters_work_on_uploads_and_downloads(), streaming_media_player_plays_and_seeks_over_chunked_download() (+17 more)

### Community 85 - "share_audio_rx.rs"
Cohesion: 0.11
Nodes (11): CUSHION_MS, decodes_packets_and_tracks_levels(), Inner, Level, MAX_QUEUED_MS, OUTPUT_BUFFER_MS, PACKET_QUEUE, Player (+3 more)

### Community 86 - "SocialEvent"
Cohesion: 0.10
Nodes (26): AAN_SCALE, BitWriter, BitWriter<'a>, build_huff_table(), category_and_bits(), encode_block(), encodes_non_multiple_of_16_dimensions_and_subregions(), encodes_valid_jpeg_markers_and_quality_scales_size() (+18 more)

### Community 87 - "mumina-protocol/src/bot_panel.rs"
Cohesion: 0.16
Nodes (6): MusicBotCore, MusicBotEngine, MusicEngineConfig, Chat, PlaybackState, PreviewThumbCache

### Community 88 - "mumina_camera.cpp"
Cohesion: 0.10
Nodes (20): mdx_close(), mdx_create_duplication(), mdx_next(), mdx_open(), mdx_read(), mdx_release_duplication(), mdx_size(), MdxCapture (+12 more)

### Community 89 - "JitterBuffer"
Cohesion: 0.11
Nodes (12): JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, Packet, Plc, Silence, JitterStats (+4 more)

### Community 90 - "bridge_e2e.rs"
Cohesion: 0.16
Nodes (3): DrawingSurface, DrawingSurface, Rect

### Community 91 - "ModelRc"
Cohesion: 0.17
Nodes (6): Catalog, EmojiEntry, ensure_anim_timer(), filter_items(), tick_chat_rows(), tick_emoji_model()

### Community 92 - "clipboard_wayland.rs"
Cohesion: 0.15
Nodes (23): app_key(), AppCapture, apps_in(), capture_channels(), CHUNK_QUEUE, DUMP, dump_graph(), garbage_dump_yields_empty_graph() (+15 more)

### Community 93 - "ServerState"
Cohesion: 0.11
Nodes (14): VIDEO_STREAM_RESTART_CODE, ActiveScreenShare, DELAY_BASELINE_WINDOW_MS, delay_tracker_measures_growth_against_baseline(), fan_out(), fan_out_gates_on_keyframes_and_flags_lagging_watchers(), ForwardTarget, KEYFRAME_REQUEST_INTERVAL_MS (+6 more)

### Community 94 - "mumina_bot_bridge.rs"
Cohesion: 0.09
Nodes (23): blend4(), compute_scaled_dimensions(), convert_and_scale_to_rgb24(), downscales_bgra_frame_cleanly(), EncodeOutcome, Frame, Unchanged, EncoderConfig (+15 more)

### Community 95 - "pathbuf"
Cohesion: 0.10
Nodes (9): MAX_URI_LIST_BYTES, offers_files(), OfferTypes, POLL_INTERVAL, READ_TIMEOUT, Shared, State, surface_id() (+1 more)

### Community 96 - "share.rs"
Cohesion: 0.11
Nodes (17): DRAW_TIMES, DrawUi, format_seconds(), hint_word_groups(), hint_word_groups_split_words_and_count_letters(), HINTS, index_of(), letter_count() (+9 more)

### Community 97 - "mentions.rs"
Cohesion: 0.18
Nodes (18): UiState, an_empty_query_lists_everyone_up_to_the_limit(), cand(), Candidate, gather(), insert(), install(), MAX_QUERY_CHARS (+10 more)

### Community 98 - "mumina-client-core/src/draw_game.rs"
Cohesion: 0.08
Nodes (3): models, note, schema_version

### Community 99 - "deserialize"
Cohesion: 0.09
Nodes (20): default_model_manifest(), find_model(), MANIFEST, MANIFEST_JSON, ModelManifest, ModelManifestEntry, SONG_DOWNLOAD_CANCELLED, SongFileInfo (+12 more)

### Community 100 - "emoji.rs"
Cohesion: 0.20
Nodes (17): change(), decode_frame(), emoji_cache_dir(), emoji_cache_path(), encode_png(), insert_emoji(), install(), load_cached_emoji() (+9 more)

### Community 101 - "deserialize"
Cohesion: 0.06
Nodes (21): ChatState, GROUP_MS, apply_rows(), attachment_kind(), format_time(), invite_body(), invite_round_trip(), kinds_and_sizes() (+13 more)

### Community 102 - "word_lists.rs"
Cohesion: 0.18
Nodes (15): label(), WordLists, DrawWordListDraft, DrawWordListRequest, Edit, List, Remove, Save (+7 more)

### Community 103 - "emoji.rs"
Cohesion: 0.11
Nodes (22): init_client(), mlb_close(), mlb_free(), mlb_open(), mlb_read(), MlbActivationParams, ActivationType, ProcessLoopbackParams (+14 more)

### Community 104 - "mumina-crypto/src/lib.rs"
Cohesion: 0.14
Nodes (17): opus_packet_channels(), ask(), audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists(), connect_human(), done_text(), music_bot_commands_caching_and_stereo_playback_e2e(), music_player_panel_controls_queue_playlists_and_history_e2e(), PASSWORD (+9 more)

### Community 105 - "desktop/src/media.rs"
Cohesion: 0.07
Nodes (27): SessionEvent, AvatarChanged, ChannelCreated, ChannelDeleted, ChannelsReordered, ChannelUpdated, ChatError, ChatMessage (+19 more)

### Community 106 - "ClientSession"
Cohesion: 0.15
Nodes (9): MusicBotEngine, Origin, Panel, entry_from_cached(), entry_from_resolved(), is_slow(), MAX_CONSECUTIVE_ERRORS, MusicBotEngine (+1 more)

### Community 107 - "BotCommand"
Cohesion: 0.17
Nodes (27): GameEffect, Canvas, Chat, Draw, State, Summary, ANN, BO (+19 more)

### Community 108 - "x11.rs"
Cohesion: 0.14
Nodes (14): BRIDGE, CameraBridge, compose(), compose_draws_both_feeds(), convert(), DUAL, dual_layout_follows_display_rotation(), install() (+6 more)

### Community 109 - "runtime.rs"
Cohesion: 0.21
Nodes (10): to_chat_message_view(), peer_join_channel_cue(), ClientController, DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms(), read_log_tail(), redact_sensitive_line() (+2 more)

### Community 110 - "format_cert_fingerprint"
Cohesion: 0.12
Nodes (14): apply_click_guard(), decode_ogg_opus_stereo(), decode_wav_stereo(), MAX_OPUS_FRAME_SAMPLES, catmull_rom(), channel_downmix_and_upmix(), identity_resampler_is_bit_exact(), interleaved_to_mono() (+6 more)

### Community 111 - "android/mod.rs"
Cohesion: 0.05
Nodes (36): Bridge, parse_lenses(), call_string(), call_void(), call_with_bool_string(), call_with_string(), call_with_strings(), HANDLES (+28 more)

### Community 112 - "MusicSource"
Cohesion: 0.13
Nodes (9): android_system_roots(), DEFAULT_REPO, download_reports_bytes_before_the_response_finishes(), Http, manifest_version_and_urls(), MAX_BUNDLE_BYTES, MAX_MANIFEST_BYTES, parse_manifest_version() (+1 more)

### Community 113 - "App"
Cohesion: 0.10
Nodes (10): attribute(), capture(), Devices, com, count, items, mf, mum_camera_list() (+2 more)

### Community 114 - "PasteMask"
Cohesion: 0.12
Nodes (10): MAX_MEDIA_PLAYERS, MediaPlayerCommand, Pause, Play, SetVolume, MediaPlayerHub, PlayerEntry, poisoned() (+2 more)

### Community 115 - "settings_map.rs"
Cohesion: 0.12
Nodes (21): annexb(), AUD, avc_codec_string(), codec_string_from_sps(), contains_idr(), IDR, NAL_AUD, NAL_IDR (+13 more)

### Community 116 - "upload.rs"
Cohesion: 0.15
Nodes (6): MAX_CLIPBOARD_IMAGE_BYTES, intern(), lists_live_clipboard_formats(), read_clipboard_attachment(), Reader, STEP_TIMEOUT

### Community 117 - "bridge_e2e.rs"
Cohesion: 0.11
Nodes (10): ActiveStream, CueCommand, Play, Shutdown, CuePlayer, IDLE_CLOSE_GRACE, MIX_FRAME_MS, MIX_FRAME_SAMPLES (+2 more)

### Community 118 - "ordering"
Cohesion: 0.19
Nodes (3): MAX_MESSAGE_ATTACHMENTS, migrate_channel_positions(), RawMessageRow

### Community 119 - "mumina-client-core/src/lib.rs"
Cohesion: 0.17
Nodes (11): SharedFilesView, find(), shared_files_library_end_to_end(), temp_dir(), wait_for(), init_data_dir(), load_cert_and_key(), ServerConfig (+3 more)

### Community 121 - "VideoSink"
Cohesion: 0.10
Nodes (6): Callback, ended, ready, refs, sample, STDMETHODCALLTYPE

### Community 122 - "ClientController"
Cohesion: 0.11
Nodes (8): list_audio_devices(), ClientBootstrapState, ClientEngine, ConnectionState, Connected, Connecting, Disconnected, engine_persists_identity_and_sanitized_settings()

### Community 123 - "mumina-net/src/lib.rs"
Cohesion: 0.08
Nodes (23): default-days, semver-major-days, semver-minor-days, semver-patch-days, patterns, github-actions, rust-minor-and-patch, slint (+15 more)

### Community 124 - "ShareAudioCapture"
Cohesion: 0.14
Nodes (24): package-server-linux, steps, steps, if, name, runs-on, steps, steps (+16 more)

### Community 125 - "draw_select.rs"
Cohesion: 0.14
Nodes (13): CANVAS, doubled_area(), lasso_polygon(), LASSO_SPACING, LASSO_TOLERANCE, long_loops_are_simplified_to_the_vertex_cap(), MIN_SELECTION, PASTE_OFFSET (+5 more)

### Community 126 - "settings_ui.rs"
Cohesion: 0.15
Nodes (9): Dropped, is_would_block(), poll_readable(), read_with_timeout(), Reader, receive_drop(), run(), setup() (+1 more)

### Community 127 - "duration"
Cohesion: 0.20
Nodes (18): apply_edits(), clamp_u16(), clamp_u32(), clamp_u8(), device_id(), device_index(), edits_apply(), f() (+10 more)

### Community 128 - "rc"
Cohesion: 0.07
Nodes (19): CHANNEL_COOLDOWN, format_preview(), MAX_BODY_CHARS, preview_formats_text_attachments_and_truncates(), send_dbus_notification(), send_os_notification(), truncate_chars(), composer_previews_mentions_and_emoji() (+11 more)

### Community 129 - "ModelRc"
Cohesion: 0.14
Nodes (11): bundle_relative(), extract(), is_executable_file(), Layout, make_symlink(), MAX_ENTRIES, MAX_UNPACKED_BYTES, read_version() (+3 more)

### Community 130 - "ClientEngine"
Cohesion: 0.10
Nodes (24): BotCommand, Echo, Help, Hush, Pause, Ping, Resume, Say (+16 more)

### Community 131 - "workers.rs"
Cohesion: 0.17
Nodes (5): chain_validation_drops_until_keyframe_and_ignores_stale_streams(), frame(), pull_wakes_when_a_frame_arrives(), rx(), VideoSinkHub

### Community 132 - "BotCommand"
Cohesion: 0.22
Nodes (16): addresses(), Approval, bookmark_row(), connect(), ConnectUi, DEFAULT_PORT, display_fingerprint(), fingerprint_wrapping_preserves_all_digits() (+8 more)

### Community 133 - "mumina-audio/src/lib.rs"
Cohesion: 0.14
Nodes (13): compute_rms_db(), BotConfig, bot_config(), bot_hears_speaks_chats_and_hosts_synced_watch_party(), bot_tofu_pinning_and_server_bot_policy(), next_bot_event(), next_session_event(), PASSWORD (+5 more)

### Community 134 - "decode_loop"
Cohesion: 0.09
Nodes (21): name, runs-on, steps, jobs, cargo-audit, name, on, pull_request (+13 more)

### Community 136 - "media_player/mod.rs"
Cohesion: 0.10
Nodes (18): encoder_free(), mff_encoder_close(), MffEncoder, ctx, hw_device, hw_frame, hw_frames, next_pts (+10 more)

### Community 137 - ".state"
Cohesion: 0.30
Nodes (3): DrawUi, models(), wire()

### Community 138 - "HotkeyBackendStatus"
Cohesion: 0.12
Nodes (15): set_hotkey(), create_hotkey_backend(), HotkeyBackend, HotkeyBackendStatus, Active, FallbackWindowFocus, Unavailable, manual_backend_tracks_pressed_and_validates_keybind() (+7 more)

### Community 139 - "mumina-bot/src/music/mod.rs"
Cohesion: 0.31
Nodes (5): decoder_thread(), DecoderConfig, SinkState, spawn_decoder(), VideoSink

### Community 140 - "mumina_bot_bridge.rs"
Cohesion: 0.19
Nodes (7): Cli, CLOSE_GRACE, connect(), EXIT_FATAL, EXIT_RETRY, is_retryable(), main()

### Community 141 - "MffEncoderConfig"
Cohesion: 0.17
Nodes (11): host_arch(), Cli, Context, download_and_stage(), main(), MIN_CHECK_INTERVAL_SECS, restart_and_check(), run() (+3 more)

### Community 142 - "mumina-client-core/src/watch_party.rs"
Cohesion: 0.11
Nodes (4): BytesVisitor, deserialize(), Item, serialize()

### Community 143 - "draw_mask.rs"
Cohesion: 0.38
Nodes (8): grey(), lasso_inside(), lasso_keeps_pixel_centres_inside_the_polygon(), over(), see_through_marks_border_white_edges_and_keeps_the_rest(), unblend(), unblend_previews_what_over_draws(), white_cut_off_by_the_lasso_is_background_too()

### Community 144 - "env"
Cohesion: 0.18
Nodes (18): escaped_lines_render_exactly_as_typed(), find_links(), finds_links_and_trims_trailing_punctuation(), hostile_text_still_parses(), hrefs(), Link, link_len(), links_become_markdown_links() (+10 more)

### Community 145 - "bot_e2e.rs"
Cohesion: 0.15
Nodes (6): init(), LogReload, open_log_file(), reload(), TeeGuard, TeeLogWriter

### Community 146 - "ServerConfig"
Cohesion: 0.21
Nodes (14): fresh_install_creates_the_symlink(), Item, Dir, File, RawName, Symlink, migrates_a_manual_install_then_updates_and_rolls_back(), refuses_a_bundle_with_another_version() (+6 more)

### Community 147 - "pathbuf"
Cohesion: 0.17
Nodes (19): clean_levels(), clear_speech_places_thresholds_between_noise_and_speech(), GOOD_SEPARATION_DB, low_separation_is_flagged(), MAX_DB, MIN_CALIBRATION_SAMPLES, MIN_DB, NO_SPEECH_SEPARATION_DB (+11 more)

### Community 149 - "VideoSink"
Cohesion: 0.16
Nodes (17): open_path(), device_labels(), DPDFNET_MODELS, add_bookmark(), busy(), codec_text(), edit_bookmarks(), install() (+9 more)

### Community 150 - "mumina-client-core/src/chat.rs"
Cohesion: 0.09
Nodes (29): check_media_compatibility(), decode_local_video_preview_rgba(), decode_still_image_rgba(), DownloadedMedia, frame_level(), inspect_local_file(), LocalFileInspection, MAX_INLINE_IMAGE_PREVIEW_BYTES (+21 more)

### Community 151 - "sink.rs"
Cohesion: 0.23
Nodes (6): MediaPlayerInfo, MediaPlayerOptions, run(), spawn_bytes(), spawn_reader(), spawn_with()

### Community 152 - "mumina_bot_bridge.rs"
Cohesion: 0.17
Nodes (8): create_linux_backend(), EV_KEY, EvdevHotkeyBackend, INPUT_EVENT_SIZE, keybind_to_linux_evdev(), O_NONBLOCK_LINUX, open_readable_input_devices(), run_evdev_loop()

### Community 153 - "super"
Cohesion: 0.13
Nodes (12): to_view(), a_full_listing_page_fits_in_one_frame(), can_manage_shared_file(), files_frames_cbor_round_trip(), FILES_LIST_PAGE, only_the_uploader_or_an_admin_manages_a_file(), sample(), channel_crud_and_persistence() (+4 more)

### Community 154 - ".social_db"
Cohesion: 0.11
Nodes (19): env, ANDROID_BUILD_TOOLS, ANDROID_NDK_VERSION, APPIMAGE_RUNTIME_SHA256, APPIMAGE_RUNTIME_VERSION, APPIMAGETOOL_SHA256, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR (+11 more)

### Community 156 - "stats.rs"
Cohesion: 0.27
Nodes (7): DxgiScreenCapturer, err_string(), mdx_close(), mdx_next(), mdx_open(), mdx_read(), mdx_size()

### Community 158 - "bridge/mod.rs"
Cohesion: 0.05
Nodes (44): BridgeExit, Disconnected, InputClosed, OutputClosed, Quit, COMMAND_QUEUE, EVENT_QUEUE, execute() (+36 more)

### Community 159 - "share_audio.rs"
Cohesion: 0.15
Nodes (16): mff_encoder_open(), MffEncoderConfig, bitrate_kbps, encoder, fps, gop, height, low_latency (+8 more)

### Community 160 - "IdentityKeypair"
Cohesion: 0.24
Nodes (7): ERR_LEN, err_string(), LoopbackCapture, MAX_READ_FRAMES, mlb_close(), mlb_open(), mlb_read()

### Community 161 - "music/download.rs"
Cohesion: 0.35
Nodes (8): cancel(), Downloads, enqueue(), finish(), Job, next(), show(), show_status()

### Community 163 - "advanced_settings_telemetry.rs"
Cohesion: 0.13
Nodes (12): DECODER_QUEUE_FRAMES, DecoderHandle, HW_DECODE_FAILURES_BEFORE_SW, IDLE_AFTER, KEYFRAME_REQUEST_COOLDOWN, MAX_QUEUED_BYTES, MAX_QUEUED_FRAMES, PULL_KIND_DECODED (+4 more)

### Community 164 - "video_emoji.rs"
Cohesion: 0.27
Nodes (7): CONVERT_TIMEOUT, MAX_VIDEO_EMOJI_SOURCE_BYTES, probe_duration_secs(), ServerStore, split_mjpeg_frames(), splits_concatenated_mjpeg_frames(), transcode_video_emoji()

### Community 165 - "include"
Cohesion: 0.27
Nodes (14): BAD, build(), codec_name(), GOOD, heavy_loss_is_flagged(), idle_voice_only_lists_connection_and_voice(), link_and_voice(), NORMAL (+6 more)

### Community 166 - "emoji.rs"
Cohesion: 0.23
Nodes (7): MAX_OPUS_PACKET_SAMPLES, bridge_relays_chat_voice_and_commands(), next_session_event(), Parent, PASSWORD, temp_dir(), tone()

### Community 169 - "draw_game/mod.rs"
Cohesion: 0.10
Nodes (24): DrawGameRequest, ChooseWord, Configure, Create, Draw, Guess, Join, Leave (+16 more)

### Community 170 - "logging.rs"
Cohesion: 0.12
Nodes (16): ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, AR_aarch64_unknown_linux_gnu, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CC_aarch64_unknown_linux_gnu, FFMPEG_ASSET, FFMPEG_SHA256, GH_TOKEN (+8 more)

### Community 171 - "super"
Cohesion: 0.30
Nodes (6): another_list_starts_over_and_stale_rows_drop_out(), click_picks_one_and_ctrl_click_toggles(), RowRef, rows(), Selection, shift_click_picks_a_range_from_the_anchor()

### Community 172 - "desktop/src/music/mod.rs"
Cohesion: 0.18
Nodes (8): AutoSave, close(), flush(), quit(), SAVE_ERROR, schedule(), Calibration, SettingsUi

### Community 173 - "CueRouter"
Cohesion: 0.15
Nodes (12): UpdateError, Bundle, Failed, Http, Io, Manifest, Signature, Systemd (+4 more)

### Community 175 - "Tool"
Cohesion: 0.18
Nodes (10): Client, decode_and_scale_to_jpeg(), fetch_preview_thumbnail(), MAX_PASSTHROUGH_BYTES, MAX_PREVIEW_DOWNLOAD_BYTES, MAX_PREVIEW_ENTRIES, MAX_THUMBNAIL_PX, PREVIEW_FETCH_TIMEOUT (+2 more)

### Community 176 - "DecodedPixelFormat"
Cohesion: 0.20
Nodes (8): MediaFrame, MediaFramePull, Empty, Frame, Gone, DecodedPixelFormat, I420, Rgba

### Community 178 - "draw/selection.rs"
Cohesion: 0.24
Nodes (6): HIGHLIGHT, HIGHLIGHT_ALPHA, highlight(), image(), lasso_commands(), lasso_loop_closes_and_highlight_follows_the_mask()

### Community 179 - "camera.rs"
Cohesion: 0.34
Nodes (8): after_model_installed(), ClientController, install_selected(), model_settings_changed(), run_model_auto_install(), set_install_state(), SharedState, wants_dpdfnet()

### Community 180 - "ServerStore"
Cohesion: 0.16
Nodes (14): ClientController, connect(), temp_dir(), wait_for(), watcher_receives_and_decodes_shared_sound(), connect_client(), end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup(), ffmpeg_available() (+6 more)

### Community 181 - "AppRun"
Cohesion: 0.20
Nodes (7): VERSION_FILE, Result, decode_base64_text(), embedded_release_key_parses(), MAX_SIGNATURE_BYTES, RELEASE_PUBKEY, Verifier

### Community 182 - "ShareAudioRx"
Cohesion: 0.16
Nodes (14): arch, ffmpeg_asset_var, ffmpeg_sha_var, ort_native, ort_target, os, runner, target (+6 more)

### Community 184 - "Action"
Cohesion: 0.25
Nodes (5): Action, Clear, Fill, Paste, Stroke

### Community 185 - "controller/watch_party.rs"
Cohesion: 0.32
Nodes (4): PartyPlayer, SYNC_INTERVAL, WatchPartyPlayerView, WATCH_PARTY_SEEK_COOLDOWN

### Community 186 - "desktop/src/lib.rs"
Cohesion: 0.11
Nodes (9): Bundle, .ALL, Bot, Server, save_state(), bad_versions_round_trip_and_cap(), MAX_BAD_PER_BUNDLE, STATE_FILE (+1 more)

### Community 187 - "PasteMask"
Cohesion: 0.33
Nodes (12): mumina-android, mumina-audio, mumina-bot, mumina-client-core, mumina-crypto, mumina-desktop, mumina-desktop-ui, mumina-net (+4 more)

### Community 188 - "mumina_music_bot.rs"
Cohesion: 0.60
Nodes (4): Cli, main(), pick_channel(), run_session()

### Community 190 - ".decrypt_media_chunk"
Cohesion: 0.18
Nodes (9): DecodedFrame, VideoPull, Decoded, Empty, Encoded, Gone, VideoPullMode, Decoded (+1 more)

### Community 193 - "BridgeEvent"
Cohesion: 0.17
Nodes (12): run, package-desktop, verify-windows, defaults, if, name, runs-on, steps (+4 more)

### Community 195 - "VoiceFlags"
Cohesion: 0.23
Nodes (5): VoiceDatagram, VoiceFlags, .DTX, .END_OF_STREAM, .NONE

### Community 197 - "duration"
Cohesion: 0.45
Nodes (9): audio_clock_drives_real_mp4_playback(), caps_open_players_and_closes_on_request(), paused_player_shows_first_picture_then_seeks(), playback_available(), plays_video_paced_to_the_clock_until_the_end(), pull_frame(), rejects_unplayable_data_and_unknown_players(), video_only() (+1 more)

### Community 198 - "pathbuf"
Cohesion: 0.07
Nodes (11): wait_for(), sine_frame(), temp_client_dir(), two_client_quic_sfu_voice_loopback(), DEFAULT_MAX_MEDIA_STORAGE_BYTES, DEFAULT_MAX_UPLOAD_BYTES, Cli, Command (+3 more)

### Community 199 - "thumbnails.rs"
Cohesion: 0.15
Nodes (5): MAX_CACHED, MAX_SOURCE_BYTES, migrate(), REQUEST_TIMEOUT, ThumbnailCache

### Community 201 - "ProtocolError"
Cohesion: 0.18
Nodes (11): jobs, package-android, package-bot-linux, verify, name, runs-on, if, name (+3 more)

### Community 203 - "ClientSnapshot"
Cohesion: 0.38
Nodes (6): black_hole(), open_controller(), request(), temp_dir(), unanswered_connect_can_be_cancelled_and_disconnected(), unanswered_connect_times_out_well_before_quic_idle_timeout()

### Community 204 - "pathbuf"
Cohesion: 0.31
Nodes (7): MusicBotEngine, read_song_chunk(), song_chunks_cover_the_file_exactly(), song_file_name(), song_file_names_read_well_and_are_safe(), SongFileSource, MAX_SONG_CHUNK

### Community 205 - "match_token"
Cohesion: 0.36
Nodes (4): resource_dirs(), run(), run_android(), run_client()

### Community 206 - "systemd.rs"
Cohesion: 0.61
Nodes (8): accepts_a_tauri_signature(), fixture(), read(), rejects_a_signature_for_another_file_name(), rejects_a_signature_from_another_key(), rejects_garbage(), rejects_tampered_data(), test_verifier()

### Community 207 - "bot_song.rs"
Cohesion: 0.22
Nodes (8): 1. Building `mumina-server` (Linux `x86_64` / `aarch64`), 2. First-Run Initialization & Invite URI, 3. Firewall Configuration (Single Port: `7474/udp`), 4. Running with systemd, 5. Backups & Restores, 6. Optional Docker Deployment, 7. Building Desktop Client Installers, Mumina Self-Hosting & Packaging Guide

### Community 208 - "thumbnails.rs"
Cohesion: 0.22
Nodes (8): name, on, pull_request, push, workflow_dispatch, branches, branches, tags

### Community 210 - "DynamicImage"
Cohesion: 0.39
Nodes (3): embed_one!, embed_two!, SoundCue

### Community 211 - "c_int"
Cohesion: 0.62
Nodes (5): controller(), saved_word_list_survives_restart_and_supplies_the_game(), temp_dir(), two_players_draw_and_guess_over_loopback(), wait_view()

### Community 212 - "ui/lib.rs"
Cohesion: 0.57
Nodes (7): auto_install_is_inert_until_host_opts_in(), auto_install_without_bundle_or_downloads_stays_idle(), changing_models_during_install_checks_the_latest_selection(), controller_without_downloads(), real_bundled_weights_install_when_available(), tampered_bundled_weights_are_rejected_and_reported(), temp_dir()

### Community 213 - "WatchPartyAction"
Cohesion: 0.25
Nodes (8): MfmItem, audio, audio_frames, height, pts_ms, video, video_len, width

### Community 214 - "MusicState"
Cohesion: 0.38
Nodes (5): generate_state_copies(), global_properties(), main(), MOVABLE_STATES, WINDOW_ONLY

### Community 215 - "D"
Cohesion: 0.38
Nodes (3): build_dxgi_capture(), find_ffmpeg_includes(), main()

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

## Knowledge Gaps
- **747 isolated node(s):** `Loading`, `Ready`, `Failed`, `File`, `Compatible` (+742 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2220 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **137 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `.state` to `rc`, `super`, `BotCommand`, `.state`, `HotkeyBackendStatus`, `mumina-client-core/src/bot_panel.rs`, `env`, `bot_e2e.rs`, `VideoSink`, `ProtocolError`, `.render_selection`, `music/download.rs`, `MusicRequest`, `include`, `FilesUi`, `desktop/src/music/mod.rs`, `DrawUi`, `draw/selection.rs`, `ServerStore`, `music/window.rs`, `music/controller.rs`, `mumina-bot/src/main.rs`, `MusicRequest`, `duration`, `attach.rs`, `attach.rs`, `ModelRc`, `mentions.rs`, `emoji.rs`, `deserialize`, `word_lists.rs`, `android/mod.rs`?**
  _High betweenness centrality (0.072) - this node is a cross-community bridge._
- **Are the 55 inferred relationships involving `App` (e.g. with `DrawUi` and `FilesUi`) actually correct?**
  _`App` has 55 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Loading`, `Ready`, `Failed` to the rest of the system?**
  _747 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `ClientError` be split into smaller, more focused modules?**
  _Cohesion score 0.0395118230358505 - nodes in this community are weakly interconnected._
- **Why does `ChannelId` connect `ClientError` to `.state`, `StorageKey`, `src/controller.rs`, `mumina-client-core/src/bot_panel.rs`, `arc`, `jvm.rs`, `bridge/mod.rs`, `HotkeyBackendStatus`, `mumina-client-core/src/chat.rs`, `AudioEngine`, `super`, `ControlMessage`, `SessionId`, `bridge/mod.rs`, `.state`, `video_relay.rs`, `sender.rs`, `AtomicBool`, `draw_game/mod.rs`, `ServerError`, `SessionId`, `src/view.rs`, `ServerError`, `music/controller.rs`, `controller/watch_party.rs`, `BotPanelResponse`, `mumina_music_bot.rs`, `ClientController`, `ClientError`, `VoiceFlags`, `ChatMessageDto`, `duration`, `deserialize`, `PublicKeyBytes`, `mumina_bot_bridge.rs`, `deserialize`, `desktop/src/media.rs`, `runtime.rs`, `ordering`?**
  _High betweenness centrality (0.062) - this node is a cross-community bridge._
- **Should `.state` be split into smaller, more focused modules?**
  _Cohesion score 0.042717086834733894 - nodes in this community are weakly interconnected._
- **Why does `SessionId` connect `MusicSource` to `ClientError`, `workers.rs`, `capture/linux.rs`, `src/controller.rs`, `mixer.rs`, `mumina-client-core/src/bot_panel.rs`, `arc`, `mumina-protocol/src/lib.rs`, `jvm.rs`, `mumina-bot/src/music/mod.rs`, `bridge/mod.rs`, `HotkeyBackendStatus`, `mumina-client-core/src/chat.rs`, `ControlMessage`, `bridge/mod.rs`, `video_relay.rs`, `bot_panels.rs`, `advanced_settings_telemetry.rs`, `sender.rs`, `fuzzy.rs`, `AtomicBool`, `draw_game/mod.rs`, `ServerError`, `SessionId`, `ClientController`, `ffmpeg.rs`, `PublicKeyBytes`, `BotPanelResponse`, `music/controller.rs`, `ControlMessage`, `.decrypt_media_chunk`, `ClientError`, `capture/windows.rs`, `VoiceFlags`, `duration`, `deserialize`, `share_audio_rx.rs`, `JitterBuffer`, `ServerState`, `deserialize`, `desktop/src/media.rs`, `BotCommand`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._