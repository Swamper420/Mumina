import { invoke } from "@tauri-apps/api/core";
import type {
  AudioDeviceInventory,
  ClientBootstrapState,
  ClientSettings,
} from "./types";

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const FALLBACK_SETTINGS: ClientSettings = {
  nickname: "Guest",
  advanced_mode: false,
  input_device_id: null,
  output_device_id: null,
  input_volume_pct: 100,
  output_volume_pct: 100,
  voice_mode: "push_to_talk",
  ptt_hotkey: "ControlLeft",
  vad_sensitivity_db: -38,
  noise_suppression_enabled: true,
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
  preferred_sample_rate_hz: 48000,
  audio_buffer_ms: 10,
  wasapi_exclusive_mode: false,
  high_pass_filter_hz: 80,
  soft_limiter_enabled: true,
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
  opus_bitrate_kbps: 48,
  opus_vbr: true,
  opus_inband_fec: true,
  opus_expected_packet_loss_pct: 5,
  opus_dtx: true,
  jitter_min_ms: 20,
  jitter_target_ms: 40,
  jitter_max_ms: 160,
  quic_keepalive_secs: 10,
  max_datagram_bytes: 1200,
  reconnect_max_backoff_secs: 15,
  show_telemetry_overlay: false,
  log_level: "info",
};

let browserPreviewSettings: ClientSettings = { ...FALLBACK_SETTINGS };

export async function getBootstrapState(): Promise<ClientBootstrapState> {
  if (isTauriRuntime()) {
    return invoke<ClientBootstrapState>("get_bootstrap_state");
  }
  return {
    app_version: "0.1.0-preview",
    identity_fingerprint: "preview-no-tauri-runtime",
    connection: { status: "disconnected" },
    denoiser_status: {
      kind: "model_missing",
      expected_path: "~/.config/mumina/models/dpdfnet2_48khz_hr.onnx",
    },
    settings: browserPreviewSettings,
    devices: { inputs: [], outputs: [] },
  };
}

export async function updateSettings(
  settings: ClientSettings
): Promise<ClientSettings> {
  if (isTauriRuntime()) {
    return invoke<ClientSettings>("update_settings", { settings });
  }
  browserPreviewSettings = { ...settings };
  return browserPreviewSettings;
}

export async function listAudioDevices(): Promise<AudioDeviceInventory> {
  if (isTauriRuntime()) {
    return invoke<AudioDeviceInventory>("list_devices");
  }
  return { inputs: [], outputs: [] };
}
