import { useState } from "react";
import { getVideoCodecStatus } from "./ipc";
import type {
  ClientSettings,
  CodecPreference,
  EncoderPreference,
  VideoCodecStatus,
  VideoRenderMode,
} from "./types";

interface ScreenSharePreset {
  id: string;
  label: string;
  width: number;
  height: number;
  fps: number;
  bitrateKbps: number;
}

export const SCREEN_SHARE_PRESETS: ScreenSharePreset[] = [
  { id: "gaming1440", label: "Gaming 1440p60 (16 Mbps)", width: 2560, height: 1440, fps: 60, bitrateKbps: 16000 },
  { id: "gaming1080", label: "Gaming 1080p60 (8 Mbps)", width: 1920, height: 1080, fps: 60, bitrateKbps: 8000 },
  { id: "desktop1080", label: "Desktop 1080p30 (4 Mbps)", width: 1920, height: 1080, fps: 30, bitrateKbps: 4000 },
  { id: "low720", label: "Low Bandwidth 720p30 (2 Mbps)", width: 1280, height: 720, fps: 30, bitrateKbps: 2000 },
];

export function matchPreset(s: ClientSettings): string {
  const found = SCREEN_SHARE_PRESETS.find(
    (p) =>
      p.width === s.screen_share_max_width &&
      p.height === s.screen_share_max_height &&
      p.fps === s.screen_share_fps &&
      p.bitrateKbps === s.screen_share_bitrate_kbps
  );
  return found ? found.id : "custom";
}

export function applyPreset(s: ClientSettings, id: string): ClientSettings {
  const p = SCREEN_SHARE_PRESETS.find((x) => x.id === id);
  if (!p) return s;
  return {
    ...s,
    screen_share_max_width: p.width,
    screen_share_max_height: p.height,
    screen_share_fps: p.fps,
    screen_share_bitrate_kbps: p.bitrateKbps,
  };
}

const RESOLUTIONS: [number, number, string][] = [
  [854, 480, "480p (854×480)"],
  [1280, 720, "720p (1280×720)"],
  [1600, 900, "900p (1600×900)"],
  [1920, 1080, "1080p (1920×1080)"],
  [2560, 1440, "1440p (2560×1440)"],
  [3840, 2160, "4K (3840×2160)"],
];

const FPS_CHOICES = [15, 24, 30, 48, 60, 75, 90, 120];

interface Props {
  draft: ClientSettings;
  setDraft: (update: (prev: ClientSettings) => ClientSettings) => void;
}

export function ScreenShareSettings({ draft, setDraft }: Props) {
  const [probe, setProbe] = useState<VideoCodecStatus | null>(null);
  const [probing, setProbing] = useState(false);
  const [probeError, setProbeError] = useState<string | null>(null);

  const set = <K extends keyof ClientSettings>(key: K, value: ClientSettings[K]) =>
    setDraft((prev) => ({ ...prev, [key]: value }));

  const resValue = `${draft.screen_share_max_width}x${draft.screen_share_max_height}`;
  const knownRes = RESOLUTIONS.some(([w, h]) => `${w}x${h}` === resValue);
  const isH264 = draft.screen_share_codec === "h264";

  const runProbe = async () => {
    setProbing(true);
    setProbeError(null);
    try {
      setProbe(await getVideoCodecStatus());
    } catch (err) {
      setProbeError(String(err));
    } finally {
      setProbing(false);
    }
  };

  return (
    <>
      <div className="settings-group">
        <h3 className="settings-group-title">Screen Sharing Quality</h3>
        <div className="field-grid">
          <span className="field-label">Preset</span>
          <select
            className="aero-select"
            data-tooltip="Choose a balanced resolution, FPS, and bitrate profile"
            value={matchPreset(draft)}
            onChange={(e) => setDraft((prev) => applyPreset(prev, e.target.value))}
          >
            {SCREEN_SHARE_PRESETS.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label}
              </option>
            ))}
            <option value="custom" disabled>
              Custom
            </option>
          </select>

          <span className="field-label">Max Resolution</span>
          <select
            className="aero-select"
            data-tooltip="Cap outgoing screen share dimensions to preserve aspect ratio"
            value={resValue}
            onChange={(e) => {
              const [w, h] = e.target.value.split("x").map(Number);
              if (w && h) {
                setDraft((prev) => ({
                  ...prev,
                  screen_share_max_width: w,
                  screen_share_max_height: h,
                }));
              }
            }}
          >
            {!knownRes && (
              <option value={resValue}>
                Custom ({draft.screen_share_max_width}×{draft.screen_share_max_height})
              </option>
            )}
            {RESOLUTIONS.map(([w, h, label]) => (
              <option key={label} value={`${w}x${h}`}>
                {label}
              </option>
            ))}
          </select>

          <span className="field-label">Frame Rate</span>
          <select
            className="aero-select"
            data-tooltip="Target frames per second when capturing and encoding your screen"
            value={draft.screen_share_fps}
            onChange={(e) => set("screen_share_fps", Number(e.target.value))}
          >
            {!FPS_CHOICES.includes(draft.screen_share_fps) && (
              <option value={draft.screen_share_fps}>{draft.screen_share_fps} FPS</option>
            )}
            {FPS_CHOICES.map((f) => (
              <option key={f} value={f}>
                {f} FPS
              </option>
            ))}
          </select>

          {isH264 && (
            <>
              <span className="field-label">Bitrate</span>
              <div
                className="field-inline"
                data-tooltip="Target H.264 encoding bitrate in Mbps"
              >
                <input
                  type="range"
                  min={1000}
                  max={40000}
                  step={500}
                  value={Math.min(40000, draft.screen_share_bitrate_kbps)}
                  onChange={(e) => set("screen_share_bitrate_kbps", Number(e.target.value))}
                />
                <span className="mono">
                  {(draft.screen_share_bitrate_kbps / 1000).toFixed(1)} Mbps
                </span>
              </div>
            </>
          )}

          <span className="field-label">Hardware Video</span>
          <label
            className="checkbox-label"
            data-tooltip="Prefer GPU-accelerated video decoding (WebCodecs / VA-API / D3D11VA / CUDA) when watching streams"
          >
            <input
              type="checkbox"
              checked={draft.video_hardware_decode}
              onChange={(e) => set("video_hardware_decode", e.target.checked)}
            />
            <span>Use GPU decoding when watching streams</span>
          </label>
        </div>
        <div className="channel-dialog-hint">
          H.264 is encoded on the GPU when available (NVENC, AMF, Quick Sync, VA-API, Media
          Foundation) and falls back to the CPU (x264 / OpenH264), then to JPEG tiles. The active
          encoder is shown next to <strong>Sharing:</strong> while you share.
        </div>
      </div>

      {draft.advanced_mode && (
        <>
          <div className="settings-group">
            <h3 className="settings-group-title">Encoder (Advanced)</h3>
            <div className="field-grid">
              <span className="field-label">Codec</span>
              <select
                className="aero-select"
                data-tooltip="H.264 excels at high-FPS games and motion; JPEG tiles need no FFmpeg"
                value={draft.screen_share_codec}
                onChange={(e) => set("screen_share_codec", e.target.value as CodecPreference)}
              >
                <option value="h264">H.264 (gameplay, motion)</option>
                <option value="jpeg">JPEG tiles (static desktops, no FFmpeg)</option>
              </select>

              {isH264 && (
                <>
                  <span className="field-label">Encoder Preference</span>
                  <select
                    className="aero-select"
                    data-tooltip="Choose whether to prefer hardware GPU encoders or force CPU software encoding"
                    value={draft.screen_share_encoder}
                    onChange={(e) =>
                      set("screen_share_encoder", e.target.value as EncoderPreference)
                    }
                  >
                    <option value="auto">Auto (GPU first, CPU fallback)</option>
                    <option value="hardware_only">GPU only</option>
                    <option value="software_only">CPU only</option>
                  </select>

                  <span className="field-label">Force Encoder</span>
                  <input
                    className="aero-input mono"
                    data-tooltip="Optional exact FFmpeg encoder name (e.g. h264_nvenc, h264_vaapi); leave blank for auto-selection"
                    placeholder="e.g. h264_nvenc (blank = automatic)"
                    value={draft.screen_share_forced_encoder}
                    onChange={(e) => set("screen_share_forced_encoder", e.target.value.trim())}
                  />

                  <span className="field-label">Adaptive Bitrate</span>
                  <label
                    className="checkbox-label"
                    data-tooltip="Automatically throttle video bitrate and FPS when QUIC uplink delay grows"
                  >
                    <input
                      type="checkbox"
                      checked={draft.screen_share_adaptive_bitrate}
                      onChange={(e) => set("screen_share_adaptive_bitrate", e.target.checked)}
                    />
                    <span>Lower bitrate &amp; frame rate when the uplink queues up</span>
                  </label>

                  <span className="field-label">Keyframe Interval</span>
                  <div
                    className="field-inline"
                    data-tooltip="Seconds between periodic IDR keyframes (lower recovers faster from packet loss; higher improves compression)"
                  >
                    <input
                      type="range"
                      min={1}
                      max={30}
                      step={1}
                      value={draft.screen_share_keyframe_interval_secs}
                      onChange={(e) =>
                        set("screen_share_keyframe_interval_secs", Number(e.target.value))
                      }
                    />
                    <span className="mono">{draft.screen_share_keyframe_interval_secs} s</span>
                  </div>

                  <span className="field-label">Low Latency</span>
                  <label
                    className="checkbox-label"
                    data-tooltip="Disable encoder lookahead and B-frames for minimal glass-to-glass latency"
                  >
                    <input
                      type="checkbox"
                      checked={draft.screen_share_low_latency}
                      onChange={(e) => set("screen_share_low_latency", e.target.checked)}
                    />
                    <span>Zero-latency tuning (no lookahead, no B-frames)</span>
                  </label>
                </>
              )}

              {!isH264 && (
                <>
                  <span className="field-label">JPEG Quality</span>
                  <div
                    className="field-inline"
                    data-tooltip="JPEG compression quality for fallback tile streaming"
                  >
                    <input
                      type="range"
                      min={35}
                      max={95}
                      step={5}
                      value={draft.screen_share_jpeg_quality}
                      onChange={(e) => set("screen_share_jpeg_quality", Number(e.target.value))}
                    />
                    <span className="mono">{draft.screen_share_jpeg_quality}%</span>
                  </div>
                </>
              )}

              <span className="field-label">Delta Compression</span>
              <label
                className="checkbox-label"
                data-tooltip="When using JPEG fallback, transmit only changed 64x64 pixel tiles"
              >
                <input
                  type="checkbox"
                  checked={draft.screen_share_tile_delta}
                  onChange={(e) => set("screen_share_tile_delta", e.target.checked)}
                />
                <span>JPEG fallback: send 64×64 dirty tiles &amp; skip static frames</span>
              </label>
            </div>
          </div>

          <div className="settings-group">
            <h3 className="settings-group-title">Playback (Advanced)</h3>
            <div className="field-grid">
              <span className="field-label">Decoder</span>
              <select
                className="aero-select"
                data-tooltip="Select how received H.264 screen shares are decoded and rendered"
                value={draft.video_render_mode}
                onChange={(e) => set("video_render_mode", e.target.value as VideoRenderMode)}
              >
                <option value="auto">Auto (WebCodecs, native FFmpeg fallback)</option>
                <option value="native">Native FFmpeg (VA-API / D3D11VA / CUDA)</option>
                <option value="browser">WebCodecs only</option>
              </select>
            </div>
          </div>

          <div className="settings-group">
            <h3 className="settings-group-title">Codec Diagnostics</h3>
            <div className="field-inline">
              <button
                type="button"
                className="aero-btn"
                disabled={probing}
                data-tooltip="Test which FFmpeg hardware and software H.264 encoders work on this machine"
                onClick={() => void runProbe()}
              >
                {probing ? "Probing encoders..." : "Probe H.264 Encoders"}
              </button>
            </div>
            {probeError && <div className="error-text">{probeError}</div>}
            {probe && (
              <div className="codec-probe">
                <div className="mono">
                  FFmpeg:{" "}
                  {probe.runtime.loaded
                    ? `loaded (${probe.runtime.ffmpeg_version ?? "unknown version"})`
                    : probe.runtime.compiled
                    ? `not loaded — ${probe.runtime.error ?? "unknown error"}`
                    : "not compiled into this build"}
                </div>
                <table className="codec-probe-table mono">
                  <tbody>
                    {probe.encoders.map((e) => (
                      <tr key={e.name}>
                        <td>
                          <span className={`led ${e.available ? "led-online" : "led-danger"}`} />
                        </td>
                        <td>{e.name}</td>
                        <td>{e.hardware ? "GPU" : "CPU"}</td>
                        <td data-tooltip={e.error ?? "Encoder is ready to use"}>
                          {e.available ? "available" : e.error ?? "unavailable"}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                <div className="channel-dialog-hint">
                  WebCodecs in this webview:{" "}
                  {"VideoDecoder" in window ? "present" : "missing (native decoding will be used)"}
                </div>
              </div>
            )}
          </div>
        </>
      )}
    </>
  );
}
