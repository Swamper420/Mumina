import { useEffect, useState } from "react";
import { CloseIcon, RefreshIcon } from "./Icons";
import { getShareAudioOptions, listScreenSources } from "./ipc";
import { applyPreset, matchPreset, SCREEN_SHARE_PRESETS } from "./ScreenShareSettings";
import type { ClientSettings, ScreenSource, ShareAudioOptions, ShareAudioRequest } from "./types";

interface ScreenShareDialogProps {
  settings: ClientSettings;
  onStart: (
    sourceId: string | null,
    updatedSettings: ClientSettings | null,
    audio: ShareAudioRequest
  ) => Promise<void>;
  onClose: () => void;
}

const RESOLUTION_PRESETS: { label: string; width: number; height: number }[] = [
  { label: "720p (1280×720)", width: 1280, height: 720 },
  { label: "1080p (1920×1080)", width: 1920, height: 1080 },
  { label: "1440p (2560×1440)", width: 2560, height: 1440 },
  { label: "4K (3840×2160)", width: 3840, height: 2160 },
];

const FPS_OPTIONS = [15, 30, 60, 120];

export function ScreenShareDialog({
  settings,
  onStart,
  onClose,
}: ScreenShareDialogProps) {
  const [sources, setSources] = useState<ScreenSource[]>([]);
  const [loading, setLoading] = useState(true);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [draft, setDraft] = useState<ClientSettings>(settings);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [audioOptions, setAudioOptions] = useState<ShareAudioOptions | null>(null);
  const [shareAudio, setShareAudio] = useState(settings.screen_share_audio);
  const [audioApp, setAudioApp] = useState(settings.screen_share_audio_app);

  const loadAudioOptions = async () => {
    const opts = await getShareAudioOptions();
    setAudioOptions(opts);
    // Keep the remembered app when it is playing again, else offer the first one.
    setAudioApp((prev) =>
      opts.apps.some((a) => a.id === prev) ? prev : (opts.apps[0]?.id ?? prev)
    );
  };

  const loadSources = async () => {
    setLoading(true);
    setError(null);
    try {
      const list = await listScreenSources();
      setSources(list);
      if (list.length > 0) {
        const primary = list.find((s) => s.is_primary) ?? list[0];
        setSelectedId((prev) =>
          prev && list.some((s) => s.id === prev) ? prev : primary.id
        );
      } else {
        setSelectedId("synthetic:test");
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadSources();
    void loadAudioOptions();
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [busy, onClose]);

  const handleStart = async () => {
    setBusy(true);
    setError(null);
    try {
      const changed =
        draft.screen_share_max_width !== settings.screen_share_max_width ||
        draft.screen_share_max_height !== settings.screen_share_max_height ||
        draft.screen_share_fps !== settings.screen_share_fps ||
        draft.screen_share_bitrate_kbps !== settings.screen_share_bitrate_kbps;
      const nextSettings: ClientSettings | null = changed
        ? {
            ...settings,
            screen_share_max_width: draft.screen_share_max_width,
            screen_share_max_height: draft.screen_share_max_height,
            screen_share_fps: draft.screen_share_fps,
            screen_share_bitrate_kbps: draft.screen_share_bitrate_kbps,
          }
        : null;
      const appMode = audioOptions?.support.mode === "application";
      await onStart(selectedId, nextSettings, {
        enabled: shareAudio && audioAvailable,
        app_id: appMode && audioApp ? audioApp : null,
      });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const selectedSource = sources.find((s) => s.id === selectedId) ?? null;
  const audioAvailable = audioOptions?.support.available ?? false;
  const audioAppMode = audioOptions?.support.mode === "application";
  const audioApps = audioOptions?.apps ?? [];

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Share Screen"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !busy) onClose();
      }}
    >
      <div className="aero-dialog aero-dialog-compact" style={{ width: 520, maxWidth: "94vw" }}>
        <div className="aero-dialog-titlebar">
          <span>Share Screen</span>
          <button
            type="button"
            className="aero-btn aero-dialog-close"
            aria-label="Close"
            data-tooltip="Close dialog (Esc)"
            disabled={busy}
            onClick={onClose}
          >
            <CloseIcon size={10} />
          </button>
        </div>

        <div className="screen-dialog-body">
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <span className="field-label">Capture Source</span>
            <button
              type="button"
              className="aero-btn aero-btn-xs"
              disabled={loading || busy}
              data-tooltip="Re-scan connected displays and capture backends"
              onClick={() => {
                void loadSources();
                void loadAudioOptions();
              }}
            >
              <RefreshIcon size={11} />
              <span>Refresh</span>
            </button>
          </div>

          <div className="screen-source-list" role="radiogroup" aria-label="Screen sources">
            {loading && <div className="sidebar-empty">Detecting displays...</div>}

            {!loading &&
              sources.map((src) => (
                <label
                  key={src.id}
                  className={`screen-source-item ${
                    selectedId === src.id ? "is-selected" : ""
                  }`}
                >
                  <input
                    type="radio"
                    name="screen-source"
                    checked={selectedId === src.id}
                    onChange={() => setSelectedId(src.id)}
                  />
                  <span style={{ flex: 1 }}>
                    <strong>{src.name}</strong>
                    {src.width > 0 && src.height > 0 && (
                      <span className="mono" style={{ marginLeft: 8, color: "var(--text-secondary)" }}>
                        {src.width}×{src.height}
                      </span>
                    )}
                  </span>
                  <span className="aero-context-tag">{src.kind}</span>
                </label>
              ))}

            {!loading && (
              <label
                className={`screen-source-item ${
                  selectedId === "synthetic:test" ? "is-selected" : ""
                }`}
              >
                <input
                  type="radio"
                  name="screen-source"
                  checked={selectedId === "synthetic:test"}
                  onChange={() => setSelectedId("synthetic:test")}
                />
                <span style={{ flex: 1 }}>
                  <strong>Synthetic Test Pattern</strong>
                  <span style={{ marginLeft: 8, color: "var(--text-secondary)" }}>
                    Animated diagnostic pattern
                  </span>
                </span>
                <span className="aero-context-tag">test</span>
              </label>
            )}
          </div>

          {selectedSource?.kind === "portal" && (
            <div className="screen-hint">
              Desktop Portal will open your Wayland compositor&apos;s native monitor or window picker.
            </div>
          )}

          <div className="screen-preset-grid">
            <label
              className="screen-field"
              data-tooltip="Quickly set resolution, frame rate, and target bitrate together"
            >
              <span className="field-label">Preset</span>
              <select
                className="aero-select"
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
            </label>

            <label
              className="screen-field"
              data-tooltip="Downscale capture above this maximum output resolution"
            >
              <span className="field-label">Max Resolution</span>
              <select
                className="aero-select"
                value={`${draft.screen_share_max_width}x${draft.screen_share_max_height}`}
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
                {RESOLUTION_PRESETS.map((p) => (
                  <option key={p.label} value={`${p.width}x${p.height}`}>
                    {p.label}
                  </option>
                ))}
                {!RESOLUTION_PRESETS.some(
                  (p) => p.width === draft.screen_share_max_width && p.height === draft.screen_share_max_height
                ) && (
                  <option value={`${draft.screen_share_max_width}x${draft.screen_share_max_height}`}>
                    Custom ({draft.screen_share_max_width}×{draft.screen_share_max_height})
                  </option>
                )}
              </select>
            </label>

            <label
              className="screen-field"
              data-tooltip="Target capture and encoding frame rate (higher FPS uses more bandwidth)"
            >
              <span className="field-label">Frame Rate</span>
              <select
                className="aero-select"
                value={draft.screen_share_fps}
                onChange={(e) =>
                  setDraft((prev) => ({ ...prev, screen_share_fps: Number(e.target.value) }))
                }
              >
                {FPS_OPTIONS.map((f) => (
                  <option key={f} value={f}>
                    {f} FPS
                  </option>
                ))}
                {!FPS_OPTIONS.includes(draft.screen_share_fps) && (
                  <option value={draft.screen_share_fps}>{draft.screen_share_fps} FPS</option>
                )}
              </select>
            </label>

            <label
              className="screen-field"
              data-tooltip={
                draft.screen_share_codec === "h264"
                  ? "Maximum H.264 target video bitrate (adaptive bitrate will step down if your uplink congests)"
                  : "Bitrate slider applies to H.264 mode (switch codec in Settings → Screen Share)"
              }
            >
              <span className="field-label">
                Bitrate ({(draft.screen_share_bitrate_kbps / 1000).toFixed(1)} Mbps)
              </span>
              <input
                type="range"
                min={1000}
                max={40000}
                step={500}
                disabled={draft.screen_share_codec !== "h264"}
                value={Math.min(40000, draft.screen_share_bitrate_kbps)}
                onChange={(e) =>
                  setDraft((prev) => ({
                    ...prev,
                    screen_share_bitrate_kbps: Number(e.target.value),
                  }))
                }
              />
            </label>
          </div>

          <div className="screen-audio-row">
            <label
              className="checkbox-label"
              data-tooltip={
                audioAppMode
                  ? "Send the chosen application's sound to watchers"
                  : "Send everything you hear to watchers, except Mumina itself (so nobody hears their own voice back)"
              }
            >
              <input
                type="checkbox"
                checked={shareAudio && audioAvailable}
                disabled={!audioAvailable || busy}
                onChange={(e) => setShareAudio(e.target.checked)}
              />
              <span>Share audio</span>
            </label>
            {audioAvailable && !audioAppMode && (
              <span className="screen-audio-note">All system sound except Mumina</span>
            )}
            {audioAvailable && audioAppMode && (
              <select
                className="aero-select screen-audio-app"
                aria-label="Application to share sound from"
                data-tooltip="Application whose sound watchers hear (press Refresh if it is not listed)"
                value={audioApp}
                disabled={!shareAudio || busy || audioApps.length === 0}
                onChange={(e) => setAudioApp(e.target.value)}
              >
                {audioApps.length === 0 && <option value="">No apps are playing sound</option>}
                {audioApps.map((app) => (
                  <option key={app.id} value={app.id}>
                    {app.name}
                  </option>
                ))}
              </select>
            )}
          </div>
          {audioOptions && !audioAvailable && audioOptions.support.reason && (
            <div className="screen-hint">Sound unavailable: {audioOptions.support.reason}</div>
          )}

          {error && <div className="voice-audio-warn">{error}</div>}
        </div>

        <div className="aero-dialog-footer" style={{ justifyContent: "flex-end" }}>
          <div className="aero-toolbar-group">
            <button
              type="button"
              className="aero-btn"
              disabled={busy}
              data-tooltip="Cancel without starting screen share"
              onClick={onClose}
            >
              Cancel
            </button>
            <button
              type="button"
              className="aero-btn aero-btn-primary"
              disabled={busy || loading}
              data-tooltip="Begin broadcasting the selected source to your current voice channel"
              onClick={() => void handleStart()}
            >
              {busy ? "Starting..." : "Start Sharing"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
