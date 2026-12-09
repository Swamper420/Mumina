import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AttachmentMetaDto,
  AudioDeviceInventory,
  ChatHistoryPageView,
  ChatMessageDeletedEvent,
  ChatMessageView,
  ClientSettings,
  ClientSnapshot,
  ClipboardAttachment,
  ConnectRequest,
  ConnectResult,
  DiagnosticBundleInfo,
  DownloadedMediaDto,
  LocalFileInspection,
  MediaCompatibility,
  ModelInstallStatus,
  ParsedInviteUri,
  PickFileResult,
  SavedMediaInfo,
  ScreenSource,
  ShareAudioOptions,
  ShareAudioRequest,
  UploadMediaRequest,
  VadCalibrationResult,
  VideoCodecStatus,
  VoiceTelemetry,
  MediaPlaybackSupport,
  MediaPlayerCommand,
  MediaPlayerInfo,
  MediaPlayerStatus,
  UpdateCheckResult,
  UpdateDownloadProgress,
  WatchPartyAction,
  DrawGameEnvelope,
  DrawGameRequest,
  DrawGameView,
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const FALLBACK_SETTINGS: ClientSettings = {
  schema_version: 4,
  nickname: "Guest",
  advanced_mode: false,
  input_device_id: null,
  output_device_id: null,
  input_volume_pct: 100,
  output_volume_pct: 100,
  voice_normalization_enabled: true,
  voice_mode: "push_to_talk",
  ptt_hotkey: "ControlLeft",
  vad_sensitivity_db: -38,
  noise_suppression_enabled: true,
  auto_install_models: true,
  auto_check_updates: true,
  desktop_notifications: true,
  sound_cues: true,
  bookmarks: [
    {
      id: "local-dev",
      label: "Local Test Server",
      host: "127.0.0.1",
      port: 7474,
      pinned_fingerprint: null,
    },
  ],
  peer_preferences: {},
  preferred_sample_rate_hz: 48000,
  audio_buffer_ms: 10,
  wasapi_exclusive_mode: false,
  high_pass_filter_hz: 80,
  soft_limiter_enabled: true,
  voice_normalization_target_dbfs: -20,
  voice_normalization_max_boost_db: 18,
  denoiser_backend: "dpdf_net",
  dpdfnet_model: "dpdfnet2_48khz_hr",
  dpdfnet_attenuation_limit_db: 100,
  dpdfnet_wet_mix_pct: 100,
  vad_open_threshold_db: -36,
  vad_close_threshold_db: -44,
  vad_hold_ms: 250,
  vad_release_ms: 80,
  ptt_release_delay_ms: 120,
  linux_hotkey_mode: "auto",
  opus_frame_duration: "ms20",
  opus_bitrate_kbps: 128,
  opus_vbr: true,
  opus_inband_fec: true,
  opus_expected_packet_loss_pct: 5,
  opus_dtx: true,
  jitter_min_ms: 20,
  jitter_target_ms: 40,
  jitter_max_ms: 160,
  quic_keepalive_secs: 2,
  max_datagram_bytes: 1200,
  reconnect_max_backoff_secs: 15,
  show_telemetry_overlay: false,
  screen_share_max_width: 1920,
  screen_share_max_height: 1080,
  screen_share_fps: 60,
  screen_share_jpeg_quality: 75,
  screen_share_tile_delta: true,
  screen_share_codec: "h264",
  screen_share_encoder: "auto",
  screen_share_forced_encoder: "",
  screen_share_bitrate_kbps: 8000,
  screen_share_adaptive_bitrate: true,
  screen_share_keyframe_interval_secs: 5,
  screen_share_low_latency: true,
  screen_share_audio: true,
  screen_share_audio_app: "",
  video_hardware_decode: true,
  video_render_mode: "auto",
  log_level: "info",
};

let browserPreviewSnapshot: ClientSnapshot = {
  app_version: "0.5.0-preview",
  identity_fingerprint: "preview-no-tauri-runtime",
  connection: { status: "disconnected" },
  session_id: null,
  server_name: null,
  max_upload_bytes: null,
  current_channel_id: null,
  channels: [],
  peers: [],
  self_muted: false,
  self_deafened: false,
  denoiser_status: {
    kind: "model_missing",
    expected_path: "~/.config/mumina/models/dpdfnet2_48khz_hr.onnx",
  },
  models: [
    {
      id: "dpdfnet2_48khz_hr",
      description: "Default streaming 48 kHz high-resolution DPDFNet2 model (~2.58M params, 10 ms hop)",
      filename: "dpdfnet2_48khz_hr.onnx",
      sample_rate_hz: 48000,
      installed: false,
      verified: false,
      file_path: "~/.config/mumina/models/dpdfnet2_48khz_hr.onnx",
      size_bytes: null,
      expected_size_bytes: 10493337,
      sha256: "7f0575a5cec0ba4ffd8f8bd657e06d007e4ccdd955d76faab922b9d3291dc14b",
    },
    {
      id: "dpdfnet8_48khz_hr",
      description: "Higher-capacity streaming 48 kHz DPDFNet8 model (~3.63M params, 10 ms hop)",
      filename: "dpdfnet8_48khz_hr.onnx",
      sample_rate_hz: 48000,
      installed: false,
      verified: false,
      file_path: "~/.config/mumina/models/dpdfnet8_48khz_hr.onnx",
      size_bytes: null,
      expected_size_bytes: 14857107,
      sha256: "7b3afbb260a08fe9af3d16e3bda992971be1e7e951d1dee7c2d235f5c43f5631",
    },
    {
      id: "dpdfnet_baseline",
      description: "Lightweight 16 kHz DPDFNet baseline model (resampled from 48 kHz, fast-dpdfnet compatible)",
      filename: "dpdfnet_baseline.onnx",
      sample_rate_hz: 16000,
      installed: false,
      verified: false,
      file_path: "~/.config/mumina/models/dpdfnet_baseline.onnx",
      size_bytes: null,
      expected_size_bytes: 8722707,
      sha256: "371d26182aff0e1e0d31354e24c81f79cd57458f5a7dd003fc10a7ebf64255e0",
    },
  ],
  loopback_active: false,
  loopback_playback: true,
  model_auto_install: { kind: "idle" },
  hotkey_status: {
    kind: "fallback_window_focus",
    reason: "Browser preview mode",
  },
  settings: { ...FALLBACK_SETTINGS },
  devices: { inputs: [], outputs: [] },
  audio_error: null,
  active_screen_shares: [],
  local_screen_sharing: null,
  watching_session_ids: [],
  local_video_preview: false,
  screen_share_error: null,
  local_share_encoder: null,
  screen_share_notice: null,
  watch_parties: [],
  watch_party_player: null,
  draw_games: [],
  draw_game_channel_id: null,
  server_requires_update: false,
};

export async function getState(): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("get_state");
  }
  return browserPreviewSnapshot;
}

export async function updateSettings(
  settings: ClientSettings
): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("update_settings", { settings });
  }
  browserPreviewSnapshot = { ...browserPreviewSnapshot, settings: { ...settings } };
  return browserPreviewSnapshot;
}

export async function listAudioDevices(): Promise<AudioDeviceInventory> {
  if (isTauriRuntime()) {
    return invoke<AudioDeviceInventory>("list_devices");
  }
  return { inputs: [], outputs: [] };
}

export async function connectServer(
  request: ConnectRequest
): Promise<ConnectResult> {
  if (isTauriRuntime()) {
    return invoke<ConnectResult>("connect_server", { request });
  }
  throw new Error("Tauri runtime required to establish QUIC connections");
}

/** Abort an in-flight `connectServer`, which then rejects with "connection attempt cancelled". */
export async function cancelConnect(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>("cancel_connect");
  }
}

export async function disconnectServer(): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("disconnect_server");
  }
  return browserPreviewSnapshot;
}

export async function joinChannel(
  channelId: number | null
): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("join_channel", { channelId });
  }
  return browserPreviewSnapshot;
}

export async function createChannel(
  name: string,
  description: string
): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>("create_channel", { name, description });
  }
}

export async function updateChannel(
  channelId: number,
  name: string,
  description: string
): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>("update_channel", { channelId, name, description });
  }
}

export async function deleteChannel(channelId: number): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>("delete_channel", { channelId });
  }
}

export async function setMute(muted: boolean): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("set_mute", { muted });
  }
  browserPreviewSnapshot = { ...browserPreviewSnapshot, self_muted: muted };
  return browserPreviewSnapshot;
}

export async function setDeafen(deafened: boolean): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("set_deafen", { deafened });
  }
  browserPreviewSnapshot = {
    ...browserPreviewSnapshot,
    self_deafened: deafened,
    self_muted: deafened ? true : browserPreviewSnapshot.self_muted,
  };
  return browserPreviewSnapshot;
}

export async function setPeerVolume(
  sessionId: number,
  volumePct: number,
  localMuted: boolean
): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("set_peer_volume", {
      sessionId,
      volumePct,
      localMuted,
    });
  }
  return browserPreviewSnapshot;
}

export async function setManualPtt(pressed: boolean): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>("set_manual_ptt", { pressed });
  }
}

export async function listScreenSources(): Promise<ScreenSource[]> {
  if (isTauriRuntime()) {
    return invoke<ScreenSource[]>("list_screen_sources");
  }
  return [
    {
      id: "synthetic:test",
      name: "Synthetic Test Pattern (1280x720)",
      width: 1280,
      height: 720,
      is_primary: true,
      kind: "synthetic",
    },
  ];
}

export async function startScreenShare(
  sourceId: string | null,
  audio: ShareAudioRequest
): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("start_screen_share", { sourceId, audio });
  }
  throw new Error("Tauri runtime required to share screen");
}

/** Whether sound can be shared here and, on Linux, which apps are playing sound. */
export async function getShareAudioOptions(): Promise<ShareAudioOptions> {
  if (isTauriRuntime()) {
    return invoke<ShareAudioOptions>("get_share_audio_options");
  }
  return {
    support: { mode: "system_except_self", available: false, reason: "desktop app only" },
    apps: [],
  };
}

/** Playback volume (0-200 %) and mute for one watched presenter's shared sound. */
export async function setScreenShareVolume(
  presenterSessionId: number,
  volumePct: number,
  muted: boolean
): Promise<ClientSnapshot | void> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("set_screen_share_volume", {
      presenterSessionId,
      volumePct,
      muted,
    });
  }
}

export async function stopScreenShare(): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("stop_screen_share");
  }
  return browserPreviewSnapshot;
}

export async function watchScreenShare(
  presenterSessionId: number,
  watch: boolean
): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("watch_screen_share", {
      presenterSessionId,
      watch,
    });
  }
  return browserPreviewSnapshot;
}

export async function requestVideoKeyframe(
  presenterSessionId: number
): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>("request_video_keyframe", { presenterSessionId });
  }
}

export async function getVideoCodecStatus(): Promise<VideoCodecStatus> {
  if (isTauriRuntime()) {
    return invoke<VideoCodecStatus>("get_video_codec_status");
  }
  return {
    runtime: {
      compiled: false,
      loaded: false,
      ffmpeg_version: null,
      error: "Browser preview mode",
    },
    encoders: [],
  };
}

/** Base URL of the `mumvid://` binary video pull protocol (platform-specific origin). */
export function videoPullBaseUrl(): string | null {
  if (!isTauriRuntime()) return null;
  return convertFileSrc("pull", "mumvid");
}

export async function setLocalVideoPreview(
  enabled: boolean
): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("set_local_video_preview", { enabled });
  }
  browserPreviewSnapshot = {
    ...browserPreviewSnapshot,
    local_video_preview: enabled,
  };
  return browserPreviewSnapshot;
}

export async function parseInviteUri(uri: string): Promise<ParsedInviteUri> {
  if (isTauriRuntime()) {
    return invoke<ParsedInviteUri>("parse_invite_uri", { uri });
  }
  const stripped = uri.trim().replace(/^mumina:\/\//, "");
  const [authority, fragment] = stripped.split("#", 2);
  const [host, portStr] = authority.split(":", 2);
  return {
    host: host || "127.0.0.1",
    port: portStr ? Number(portStr) : 7474,
    fingerprint: fragment || null,
  };
}

export async function listModels(): Promise<ModelInstallStatus[]> {
  if (isTauriRuntime()) {
    return invoke<ModelInstallStatus[]>("list_models");
  }
  return browserPreviewSnapshot.models;
}

export async function downloadModel(modelId: string): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("download_model", { modelId });
  }
  throw new Error("Tauri runtime required to download DPDFNet models");
}

export async function deleteModel(modelId: string): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("delete_model", { modelId });
  }
  return browserPreviewSnapshot;
}

/** Start/stop the mic self-test. `playback = false` meters the mic silently (VAD calibration). */
export async function setLoopbackTest(
  enabled: boolean,
  playback = true
): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("set_loopback_test", { enabled, playback });
  }
  browserPreviewSnapshot = {
    ...browserPreviewSnapshot,
    loopback_active: enabled,
    loopback_playback: playback,
  };
  return browserPreviewSnapshot;
}

export async function suggestVadThresholds(
  noiseLevelsDb: number[],
  speechLevelsDb: number[]
): Promise<VadCalibrationResult> {
  if (isTauriRuntime()) {
    return invoke<VadCalibrationResult>("suggest_vad_thresholds", {
      noiseLevelsDb,
      speechLevelsDb,
    });
  }
  throw new Error("Tauri runtime required for VAD calibration");
}

export async function subscribeState(
  handler: (snapshot: ClientSnapshot) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<ClientSnapshot>("mumina://state", (event) => {
    handler(event.payload);
  });
}

export async function subscribeTelemetry(
  handler: (telemetry: VoiceTelemetry) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<VoiceTelemetry>("mumina://telemetry", (event) => {
    handler(event.payload);
  });
}

export async function fetchChatHistory(
  channelId: number,
  beforeId: number | null,
  limit = 50
): Promise<ChatHistoryPageView> {
  if (isTauriRuntime()) {
    return invoke<ChatHistoryPageView>("fetch_chat_history", {
      channelId,
      beforeId,
      limit,
    });
  }
  return { channel_id: channelId, messages: [], has_more: false };
}

export async function sendChatMessage(
  channelId: number,
  body: string,
  attachmentId: string | null
): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>("send_chat_message", {
      channelId,
      body,
      attachmentId,
    });
  }
}

export async function editChatMessage(
  messageId: number,
  body: string
): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>("edit_chat_message", { messageId, body });
  }
}

export async function deleteChatMessage(messageId: number): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>("delete_chat_message", { messageId });
  }
}

export async function uploadMedia(
  request: UploadMediaRequest
): Promise<AttachmentMetaDto> {
  if (isTauriRuntime()) {
    return invoke<AttachmentMetaDto>("upload_media", { request });
  }
  throw new Error("Tauri runtime required to upload encrypted media");
}

export async function inspectLocalFile(
  path: string
): Promise<LocalFileInspection> {
  if (isTauriRuntime()) {
    return invoke<LocalFileInspection>("inspect_local_file", { path });
  }
  throw new Error("Tauri runtime required to inspect local files");
}

export async function uploadMediaFile(
  channelId: number,
  path: string,
  mimeType: string | null = null
): Promise<AttachmentMetaDto> {
  if (isTauriRuntime()) {
    return invoke<AttachmentMetaDto>("upload_media_file", {
      channelId,
      path,
      mimeType,
    });
  }
  throw new Error("Tauri runtime required to upload local files");
}

export async function checkMediaCompatibility(
  filename: string,
  mimeType: string,
  byteLen: number
): Promise<MediaCompatibility> {
  if (isTauriRuntime()) {
    return invoke<MediaCompatibility>("check_media_compatibility", {
      filename,
      mimeType,
      byteLen,
    });
  }
  return { status: "compatible" };
}

export async function readClipboardAttachment(): Promise<ClipboardAttachment | null> {
  if (isTauriRuntime()) {
    return invoke<ClipboardAttachment | null>("read_clipboard_attachment");
  }
  return null;
}

export async function pickAttachmentFile(): Promise<PickFileResult> {
  if (isTauriRuntime()) {
    return invoke<PickFileResult>("pick_attachment_file");
  }
  return { status: "unavailable" };
}

export async function checkForUpdate(): Promise<UpdateCheckResult> {
  if (isTauriRuntime()) {
    return invoke<UpdateCheckResult>("check_for_update");
  }
  return {
    status: "unconfigured",
    current_version: browserPreviewSnapshot.app_version,
    reason: "Desktop runtime required to check for updates.",
  };
}

export async function installUpdate(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke<void>("install_update");
  }
}

export async function subscribeUpdateProgress(
  handler: (progress: UpdateDownloadProgress) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<UpdateDownloadProgress>("mumina://update-progress", (event) => {
    handler(event.payload);
  });
}

export async function downloadMedia(
  mediaId: string
): Promise<DownloadedMediaDto> {
  if (isTauriRuntime()) {
    return invoke<DownloadedMediaDto>("download_media", { mediaId });
  }
  throw new Error("Tauri runtime required to download encrypted media");
}

let playbackSupport: Promise<MediaPlaybackSupport> | null = null;

/** Native attachment playback support (probed once per app run). */
export function getMediaPlaybackSupport(): Promise<MediaPlaybackSupport> {
  if (!isTauriRuntime()) {
    return Promise.resolve({ available: false, error: "Tauri runtime required" });
  }
  playbackSupport ??= invoke<MediaPlaybackSupport>("get_media_playback_support").catch(
    (err: unknown) => ({ available: false, error: String(err) })
  );
  return playbackSupport;
}

export async function openMediaPlayer(
  mediaId: string,
  maxWidth: number,
  maxHeight: number,
  format: "i420" | "rgba",
  autoplay: boolean
): Promise<MediaPlayerInfo> {
  if (!isTauriRuntime()) throw new Error("Tauri runtime required to play media");
  return invoke<MediaPlayerInfo>("open_media_player", {
    mediaId,
    maxWidth: Math.round(maxWidth),
    maxHeight: Math.round(maxHeight),
    format,
    autoplay,
  });
}

export async function mediaPlayerControl(
  playerId: number,
  command: MediaPlayerCommand
): Promise<MediaPlayerStatus> {
  return invoke<MediaPlayerStatus>("media_player_control", { playerId, command });
}

export async function mediaPlayerStatus(playerId: number): Promise<MediaPlayerStatus> {
  return invoke<MediaPlayerStatus>("media_player_status", { playerId });
}

export async function closeMediaPlayer(playerId: number): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("close_media_player", { playerId });
}

/** Start (or replace) the watch party of the voice channel we are in. */
export async function startWatchParty(mediaId: string): Promise<void> {
  if (!isTauriRuntime()) throw new Error("Tauri runtime required for watch parties");
  await invoke<void>("start_watch_party", { mediaId });
}

/** Play / pause / seek the current channel's watch party for everyone. */
export async function watchPartyControl(action: WatchPartyAction): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("watch_party_control", { action });
}

/** End the current channel's watch party for everyone. */
export async function stopWatchParty(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("stop_watch_party");
}

/** Open (or reuse) the native player that the controller keeps in step with the party. */
export async function joinWatchParty(
  maxWidth: number,
  maxHeight: number,
  format: "i420" | "rgba"
): Promise<MediaPlayerInfo> {
  if (!isTauriRuntime()) throw new Error("Tauri runtime required for watch parties");
  return invoke<MediaPlayerInfo>("join_watch_party", {
    maxWidth: Math.round(maxWidth),
    maxHeight: Math.round(maxHeight),
    format,
  });
}

/** Stop following the party locally (it continues for everyone else). */
export async function leaveWatchParty(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("leave_watch_party");
}

/** `mumvid://` endpoint for paced attachment pictures (see `video_protocol.rs`). */
export function mediaPullBaseUrl(): string | null {
  if (!isTauriRuntime()) return null;
  return convertFileSrc("media", "mumvid");
}

export async function saveMediaToDownloads(
  mediaId: string
): Promise<SavedMediaInfo> {
  if (isTauriRuntime()) {
    return invoke<SavedMediaInfo>("save_media_to_downloads", { mediaId });
  }
  throw new Error("Tauri runtime required to save encrypted media");
}

export async function subscribeChatMessage(
  handler: (message: ChatMessageView) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<ChatMessageView>("mumina://chat-message", (event) => {
    handler(event.payload);
  });
}

export async function subscribeChatUpdated(
  handler: (message: ChatMessageView) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<ChatMessageView>("mumina://chat-updated", (event) => {
    handler(event.payload);
  });
}

export async function subscribeChatDeleted(
  handler: (event: ChatMessageDeletedEvent) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<ChatMessageDeletedEvent>("mumina://chat-deleted", (event) => {
    handler(event.payload);
  });
}

export async function subscribeChatError(
  handler: (message: string) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<string>("mumina://chat-error", (event) => {
    handler(event.payload);
  });
}

export async function exportIdentityKey(): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>("export_identity_key");
  }
  throw new Error("Tauri runtime required to export identity key");
}

export async function importIdentityKey(
  keyMaterial: string
): Promise<ClientSnapshot> {
  if (isTauriRuntime()) {
    return invoke<ClientSnapshot>("import_identity_key", { keyMaterial });
  }
  throw new Error("Tauri runtime required to import identity key");
}

export async function getLogDir(): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>("get_log_dir");
  }
  return "~/.config/mumina/logs";
}

export async function openLogFolder(): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>("open_log_folder");
  }
  throw new Error("Tauri runtime required to open log folder");
}

export async function exportDiagnosticBundle(): Promise<DiagnosticBundleInfo> {
  if (isTauriRuntime()) {
    return invoke<DiagnosticBundleInfo>("export_diagnostic_bundle");
  }
  throw new Error("Tauri runtime required to export diagnostic bundle");
}

// ---- Draw & Guess --------------------------------------------------------------------------

/** Send a Draw & Guess request; results and refusals arrive as game events. */
export async function drawGameRequest(request: DrawGameRequest): Promise<void> {
  if (!isTauriRuntime()) throw new Error("Tauri runtime required for Draw & Guess");
  await invoke<void>("draw_game_request", { request });
}

/** Our game, its canvas and recent game chat. */
export async function drawGameView(): Promise<DrawGameView> {
  if (!isTauriRuntime()) {
    return { state: null, turn_id: 0, canvas_ops: [], chat: [], seq: 0 };
  }
  return invoke<DrawGameView>("draw_game_view");
}

/** Open the Draw & Guess window (or bring it to the front). */
export async function openDrawGameWindow(): Promise<void> {
  if (!isTauriRuntime()) {
    window.open("/draw.html", "draw-game");
    return;
  }
  await invoke<void>("open_draw_game_window");
}

export async function subscribeDrawGame(
  handler: (envelope: DrawGameEnvelope) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<DrawGameEnvelope>("mumina://draw-game", (event) => handler(event.payload));
}

/** The game window missed events and must refetch `drawGameView`. */
export async function subscribeDrawGameResync(handler: () => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<null>("mumina://draw-game-resync", () => handler());
}
