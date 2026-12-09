/** Typed DTOs mirroring `mumina-client-core`, `mumina-protocol`, & `mumina-audio`. */

export type VoiceActivationMode = "push_to_talk" | "voice_activity";
export type DenoiserBackend = "dpdf_net" | "bypass";
export type OpusFrameDurationMs = "ms10" | "ms20" | "ms40";
export type LinuxHotkeyMode = "auto" | "wayland_portal" | "x11" | "evdev";
export type VideoCodec = "jpeg" | "jpeg_tiles" | "h264";
export type CodecPreference = "h264" | "jpeg";
export type EncoderPreference = "auto" | "hardware_only" | "software_only";
export type VideoRenderMode = "auto" | "native" | "browser";
export type ScreenSourceKind = "monitor" | "portal" | "synthetic";

export interface ServerBookmark {
  id: string;
  label: string;
  host: string;
  port: number;
  pinned_fingerprint: string | null;
  /** Remembered server password (absent when not saved). */
  saved_password?: string | null;
}

export interface PeerPreference {
  volume_pct: number;
  muted: boolean;
  screen_share_volume_pct: number;
  screen_share_muted: boolean;
}

export interface ClientSettings {
  schema_version: number;
  // Basic
  nickname: string;
  advanced_mode: boolean;
  input_device_id: string | null;
  output_device_id: string | null;
  input_volume_pct: number;
  output_volume_pct: number;
  voice_normalization_enabled: boolean;
  voice_mode: VoiceActivationMode;
  ptt_hotkey: string;
  vad_sensitivity_db: number;
  noise_suppression_enabled: boolean;
  auto_install_models: boolean;
  auto_check_updates: boolean;
  desktop_notifications: boolean;
  sound_cues: boolean;
  bookmarks: ServerBookmark[];
  peer_preferences: Record<string, PeerPreference>;

  // Advanced: Audio I/O
  preferred_sample_rate_hz: number;
  audio_buffer_ms: number;
  wasapi_exclusive_mode: boolean;
  high_pass_filter_hz: number;
  soft_limiter_enabled: boolean;
  voice_normalization_target_dbfs: number;
  voice_normalization_max_boost_db: number;

  // Advanced: DPDFNet
  denoiser_backend: DenoiserBackend;
  dpdfnet_model: string;
  dpdfnet_attenuation_limit_db: number;
  dpdfnet_wet_mix_pct: number;

  // Advanced: VAD & PTT
  vad_open_threshold_db: number;
  vad_close_threshold_db: number;
  vad_hold_ms: number;
  vad_release_ms: number;
  ptt_release_delay_ms: number;
  linux_hotkey_mode: LinuxHotkeyMode;

  // Advanced: Opus & Jitter
  opus_frame_duration: OpusFrameDurationMs;
  opus_bitrate_kbps: number;
  opus_vbr: boolean;
  opus_inband_fec: boolean;
  opus_expected_packet_loss_pct: number;
  opus_dtx: boolean;
  jitter_min_ms: number;
  jitter_target_ms: number;
  jitter_max_ms: number;

  // Advanced: Network & Telemetry
  quic_keepalive_secs: number;
  max_datagram_bytes: number;
  reconnect_max_backoff_secs: number;
  show_telemetry_overlay: boolean;

  // Screen Sharing
  screen_share_max_width: number;
  screen_share_max_height: number;
  screen_share_fps: number;
  screen_share_jpeg_quality: number;
  screen_share_tile_delta: boolean;
  screen_share_codec: CodecPreference;
  screen_share_encoder: EncoderPreference;
  screen_share_forced_encoder: string;
  screen_share_bitrate_kbps: number;
  screen_share_adaptive_bitrate: boolean;
  screen_share_keyframe_interval_secs: number;
  screen_share_low_latency: boolean;
  screen_share_audio: boolean;
  screen_share_audio_app: string;
  video_hardware_decode: boolean;
  video_render_mode: VideoRenderMode;

  // Advanced: Diagnostics
  log_level: string;
}

export interface AudioDeviceInfo {
  id: string;
  name: string;
  is_default: boolean;
}

export interface AudioDeviceInventory {
  inputs: AudioDeviceInfo[];
  outputs: AudioDeviceInfo[];
}

export type ConnectionState =
  | { status: "disconnected" }
  | { status: "connecting"; server: string }
  | { status: "connected"; server: string; rtt_ms: number };

export type DenoiserStatus =
  | { kind: "bypassed" }
  | { kind: "dpdf_net_active"; model: string }
  | { kind: "model_missing"; expected_path: string }
  | { kind: "load_error"; model: string; reason: string };

export interface ModelInstallStatus {
  id: string;
  description: string;
  filename: string;
  sample_rate_hz: number;
  installed: boolean;
  verified: boolean;
  file_path: string;
  size_bytes: number | null;
  expected_size_bytes: number;
  sha256: string | null;
}

export type ModelInstallSource = "bundled" | "download";

export type ModelAutoInstallState =
  | { kind: "idle" }
  | {
      kind: "installing";
      model_id: string;
      source: ModelInstallSource;
      expected_size_bytes: number;
    }
  | { kind: "failed"; model_id: string; reason: string };

export type VadCalibrationQuality = "good" | "low_separation" | "no_speech_detected";

export interface VadCalibrationResult {
  noise_floor_db: number;
  speech_level_db: number;
  open_threshold_db: number;
  close_threshold_db: number;
  quality: VadCalibrationQuality;
}

export type HotkeyBackendStatus =
  | { kind: "active"; backend: string }
  | { kind: "fallback_window_focus"; reason: string }
  | { kind: "unavailable"; reason: string };

export interface ChannelInfo {
  id: number;
  name: string;
  description: string;
  is_default: boolean;
}

export interface PeerView {
  session_id: number;
  pubkey_fingerprint: string;
  nickname: string;
  channel_id: number | null;
  self_muted: boolean;
  self_deafened: boolean;
  server_muted: boolean;
  is_admin: boolean;
  speaking: boolean;
  local_volume_pct: number;
  local_muted: boolean;
  screen_share_volume_pct: number;
  screen_share_muted: boolean;
  screen_sharing: boolean;
  /** Automated client (mumina-bot); shown with a BOT badge. */
  is_bot: boolean;
}

export interface ScreenSource {
  id: string;
  name: string;
  width: number;
  height: number;
  is_primary: boolean;
  kind: ScreenSourceKind;
}

export interface ScreenShareInfo {
  session_id: number;
  channel_id: number;
  codec: VideoCodec;
  width: number;
  height: number;
  fps: number;
  source_name: string;
  watcher_count: number;
  encoder_name: string;
  bitrate_kbps: number;
  /** The presenter also shares sound. */
  has_audio: boolean;
}

/** How this machine captures screen-share sound. */
export type ShareAudioMode = "system_except_self" | "application";

export interface ShareAudioOptions {
  support: { mode: ShareAudioMode; available: boolean; reason: string | null };
  /** Linux: applications currently playing sound. */
  apps: { id: string; name: string }[];
}

export interface ShareAudioRequest {
  enabled: boolean;
  app_id: string | null;
}

export interface EncoderInfo {
  codec: VideoCodec;
  encoder_name: string;
  hardware: boolean;
  fallback_reason: string | null;
}

export interface CodecRuntimeStatus {
  compiled: boolean;
  loaded: boolean;
  ffmpeg_version: string | null;
  error: string | null;
}

export interface EncoderProbe {
  name: string;
  hardware: boolean;
  available: boolean;
  error: string | null;
}

export interface VideoCodecStatus {
  runtime: CodecRuntimeStatus;
  encoders: EncoderProbe[];
}

export interface VideoStreamTelemetry {
  presenter_session_id: number;
  local_preview: boolean;
  codec: VideoCodec | null;
  width: number;
  height: number;
  fps: number;
  kbps: number;
  decoder: string;
  delay_ms: number;
  dropped_frames: number;
  keyframe_requests: number;
  resyncs: number;
  audio_packets: number;
  audio_decoded: number;
  audio_playing: boolean;
}

export interface ClientSnapshot {
  app_version: string;
  identity_fingerprint: string;
  connection: ConnectionState;
  session_id: number | null;
  server_name: string | null;
  max_upload_bytes: number | null;
  current_channel_id: number | null;
  channels: ChannelInfo[];
  peers: PeerView[];
  self_muted: boolean;
  self_deafened: boolean;
  denoiser_status: DenoiserStatus;
  models: ModelInstallStatus[];
  loopback_active: boolean;
  loopback_playback: boolean;
  model_auto_install: ModelAutoInstallState;
  hotkey_status: HotkeyBackendStatus;
  settings: ClientSettings;
  devices: AudioDeviceInventory;
  audio_error: string | null;
  active_screen_shares: ScreenShareInfo[];
  local_screen_sharing: ScreenShareInfo | null;
  watching_session_ids: number[];
  local_video_preview: boolean;
  screen_share_error: string | null;
  local_share_encoder: EncoderInfo | null;
  screen_share_notice: string | null;
  /** Running watch parties in every channel. */
  watch_parties: WatchPartyView[];
  /** Our local player following the current channel's party, when joined. */
  watch_party_player: WatchPartyPlayerView | null;
  /** Open Draw & Guess games in every channel. */
  draw_games: DrawGameSummary[];
  /** Channel of the Draw & Guess game we play in. */
  draw_game_channel_id: number | null;
  /** The last connection attempt found a server on a newer protocol: update Mumina. */
  server_requires_update: boolean;
}

/** One channel's synchronized attachment playback (position valid at snapshot time). */
export interface WatchPartyView {
  channel_id: number;
  host_session_id: number;
  host_nickname: string;
  media: AttachmentMetaDto;
  duration_ms: number | null;
  playing: boolean;
  position_ms: number;
  revision: number;
  changed_by: number;
}

export interface WatchPartyPlayerView {
  channel_id: number;
  media_id: string;
  player: MediaPlayerInfo;
}

export type WatchPartyAction =
  | { action: "play" }
  | { action: "pause" }
  | { action: "seek"; position_ms: number };

export interface ConnectRequest {
  host: string;
  port: number;
  password: string | null;
  expected_fingerprint: string | null;
  save_bookmark: boolean;
  bookmark_label: string | null;
  remember_password: boolean;
}

export type ConnectResult =
  | { outcome: "connected"; snapshot: ClientSnapshot }
  | { outcome: "tofu_prompt"; host: string; port: number; fingerprint: string }
  | {
      outcome: "tofu_mismatch";
      host: string;
      port: number;
      expected_fingerprint: string;
      actual_fingerprint: string;
    };

export interface VoiceTelemetry {
  local_speaking: boolean;
  input_level_db: number;
  input_peak_db: number;
  pre_denoise_level_db: number;
  denoiser_inference_ms: number;
  loopback_active: boolean;
  speaking_session_ids: number[];
  rtt_ms: number | null;
  jitter_ms: number;
  packet_loss_pct: number;
  tx_kbps: number;
  rx_kbps: number;
  active_talkers: number;
  plc_frames: number;
  late_dropped: number;
  video_tx_kbps: number;
  video_rx_kbps: number;
  video_encode_ms: number;
  video_fps: number;
  video_target_kbps: number;
  video_dropped_frames: number;
  video_streams: VideoStreamTelemetry[];
}

export interface DiagnosticBundleInfo {
  path: string;
  byte_len: number;
  created_at_unix_ms: number;
}

export interface ParsedInviteUri {
  host: string;
  port: number;
  fingerprint: string | null;
}

export interface AttachmentMetaDto {
  media_id: string;
  filename: string;
  mime_type: string;
  byte_len: number;
}

export interface ChatMessageView {
  id: number;
  channel_id: number;
  sender_pubkey_fingerprint: string;
  sender_nickname: string;
  is_own: boolean;
  created_at_unix_ms: number;
  edited_at_unix_ms: number | null;
  deleted_at_unix_ms: number | null;
  body: string;
  attachment: AttachmentMetaDto | null;
}

export interface ChatHistoryPageView {
  channel_id: number;
  messages: ChatMessageView[];
  has_more: boolean;
}

export interface ChatMessageDeletedEvent {
  channel_id: number;
  message_id: number;
  deleted_at_unix_ms: number;
}

export interface UploadMediaRequest {
  channel_id: number;
  filename: string;
  mime_type: string;
  data_base64: string;
}

export interface DownloadedMediaDto {
  media_id: string;
  filename: string;
  mime_type: string;
  byte_len: number;
  data_base64: string;
}

export interface SavedMediaInfo {
  media_id: string;
  filename: string;
  path: string;
  byte_len: number;
}

/** Whether chat attachments can be played by the native (bundled FFmpeg) player. */
export interface MediaPlaybackSupport {
  available: boolean;
  error: string | null;
}

export interface MediaPlayerInfo {
  player_id: number;
  duration_ms: number | null;
  has_video: boolean;
  has_audio: boolean;
  width: number;
  height: number;
  video_codec: string | null;
  audio_codec: string | null;
  audio_device: string | null;
  audio_error: string | null;
}

export interface MediaPlayerStatus {
  player_id: number;
  position_ms: number;
  duration_ms: number | null;
  playing: boolean;
  ended: boolean;
  volume: number;
  error: string | null;
  audio_error: string | null;
}

export type MediaPlayerCommand =
  | { action: "play" }
  | { action: "pause" }
  | { action: "seek"; position_ms: number }
  | { action: "set_volume"; volume: number };

export type MediaCompatibility =
  | { status: "compatible" }
  | { status: "incompatible_media"; reason: string };

export interface LocalFileInspection {
  path: string;
  filename: string;
  mime_type: string;
  byte_len: number;
  compatibility: MediaCompatibility;
}

export type ClipboardAttachment =
  | { kind: "file_path"; path: string }
  | { kind: "image"; filename: string; mime_type: string; data_base64: string };

export type PickFileResult =
  | { status: "selected"; path: string }
  | { status: "cancelled" }
  | { status: "unavailable" };

export type UpdateCheckResult =
  | { status: "up_to_date"; current_version: string }
  | {
      status: "available";
      current_version: string;
      version: string;
      notes: string | null;
      published_at: string | null;
    }
  | { status: "unconfigured"; current_version: string; reason: string };

export interface UpdateDownloadProgress {
  downloaded_bytes: number;
  total_bytes: number | null;
}

// ---- Draw & Guess (mirrors `mumina_protocol::draw_game`) ----------------------------------

export interface DrawGameSettings {
  rounds: number;
  draw_time_secs: number;
  word_choices: number;
  max_hints: number;
  custom_words_only: boolean;
}

/** Points are flat `[x, y, diameter]` triples in 1/4 canvas pixels. */
export type DrawOp =
  | { op: "stroke"; color: number; points: number[] }
  | { op: "extend"; points: number[] }
  | { op: "fill"; x: number; y: number; color: number }
  | { op: "clear" }
  | { op: "undo" }
  | { op: "redo" };

export interface DrawPlayerInfo {
  session_id: number;
  nickname: string;
  score: number;
  guessed: boolean;
  words_submitted: number;
}

export interface DrawTurnScore {
  session_id: number;
  points: number;
}

export type DrawTurnEndReason = "all_guessed" | "time_up" | "drawer_left" | "skipped";

export type DrawGamePhase =
  | { phase: "lobby" }
  | { phase: "choosing"; drawer: number; remaining_ms: number; choices: string[] }
  | {
      phase: "drawing";
      drawer: number;
      remaining_ms: number;
      total_ms: number;
      hint: string;
      word: string | null;
    }
  | {
      phase: "reveal";
      drawer: number;
      word: string;
      remaining_ms: number;
      reason: DrawTurnEndReason;
      scores: DrawTurnScore[];
    }
  | { phase: "game_over" };

export interface DrawCustomWord {
  text: string;
  used: boolean;
}

export interface DrawGameState {
  game_id: number;
  channel_id: number;
  host_session_id: number;
  settings: DrawGameSettings;
  players: DrawPlayerInfo[];
  phase: DrawGamePhase;
  round: number;
  turn_id: number;
  my_words: DrawCustomWord[];
  custom_words_left: number;
}

export interface DrawGameSummary {
  game_id: number;
  channel_id: number;
  host_nickname: string;
  player_count: number;
  in_progress: boolean;
  round: number;
  rounds: number;
}

export type DrawChatKind = "chat" | "guess" | "close" | "correct" | "insider" | "system" | "error";

export interface DrawChatEntry {
  kind: DrawChatKind;
  session_id: number | null;
  nickname: string;
  text: string;
}

export type DrawGameRequest =
  | { kind: "create"; channel_id: number }
  | { kind: "join"; channel_id: number }
  | { kind: "leave" }
  | { kind: "configure"; settings: DrawGameSettings }
  | { kind: "start" }
  | { kind: "return_to_lobby" }
  | { kind: "choose_word"; index: number }
  | { kind: "draw"; ops: DrawOp[] }
  | { kind: "guess"; text: string }
  | { kind: "submit_words"; words: string[] }
  | { kind: "remove_word"; word: string }
  | { kind: "skip_turn" };

export type DrawGameEvent =
  | ({ event: "listed" } & DrawGameSummary)
  | { event: "closed"; channel_id: number; game_id: number }
  | ({ event: "state" } & DrawGameState)
  | { event: "draw"; turn_id: number; ops: DrawOp[] }
  | { event: "canvas"; turn_id: number; ops: DrawOp[] }
  | ({ event: "chat" } & DrawChatEntry);

export interface DrawGameView {
  state: DrawGameState | null;
  turn_id: number;
  canvas_ops: DrawOp[];
  chat: DrawChatEntry[];
  /** Last event sequence number included in this view. */
  seq: number;
}

/** A forwarded game event; `seq` increases by one per event. */
export interface DrawGameEnvelope {
  seq: number;
  event: DrawGameEvent;
}
