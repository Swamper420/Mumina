/** Typed DTOs mirroring `mumina-client-core` & `mumina-audio`. */

export type VoiceActivationMode = "push_to_talk" | "voice_activity";
export type DenoiserBackend = "dpdf_net" | "bypass";
export type OpusFrameDurationMs = "ms10" | "ms20" | "ms40";
export type LinuxHotkeyMode = "auto" | "wayland_portal" | "x11" | "evdev";

export interface ServerBookmark {
  id: string;
  label: string;
  host: string;
  port: number;
  pinned_fingerprint: string | null;
}

export interface ClientSettings {
  // Basic
  nickname: string;
  advanced_mode: boolean;
  input_device_id: string | null;
  output_device_id: string | null;
  input_volume_pct: number;
  output_volume_pct: number;
  voice_mode: VoiceActivationMode;
  ptt_hotkey: string;
  vad_sensitivity_db: number;
  noise_suppression_enabled: boolean;
  desktop_notifications: boolean;
  sound_cues: boolean;
  bookmarks: ServerBookmark[];

  // Advanced: Audio I/O
  preferred_sample_rate_hz: number;
  audio_buffer_ms: number;
  wasapi_exclusive_mode: boolean;
  high_pass_filter_hz: number;
  soft_limiter_enabled: boolean;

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
  | { kind: "model_missing"; expected_path: string };

export interface ClientBootstrapState {
  app_version: string;
  identity_fingerprint: string;
  connection: ConnectionState;
  denoiser_status: DenoiserStatus;
  settings: ClientSettings;
  devices: AudioDeviceInventory;
}
