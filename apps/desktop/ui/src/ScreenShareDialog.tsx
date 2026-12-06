import { useEffect, useState } from "react";
import { listScreenSources } from "./ipc";
import type { ClientSettings, ScreenSource } from "./types";

interface ScreenShareDialogProps {
  settings: ClientSettings;
  onStart: (sourceId: string | null, updatedSettings: ClientSettings | null) => Promise<void>;
  onClose: () => void;
}

interface ResolutionPreset {
  label: string;
  width: number;
  height: number;
}

const RESOLUTION_PRESETS: ResolutionPreset[] = [
  { label: "480p (854×480)", width: 854, height: 480 },
  { label: "720p (1280×720)", width: 1280, height: 720 },
  { label: "900p (1600×900)", width: 1600, height: 900 },
  { label: "1080p (1920×1080)", width: 1920, height: 1080 },
];

const FPS_OPTIONS = [5, 10, 15, 24, 30];

export function ScreenShareDialog({
  settings,
  onStart,
  onClose,
}: ScreenShareDialogProps) {
  const [sources, setSources] = useState<ScreenSource[]>([]);
  const [loading, setLoading] = useState(true);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [maxWidth, setMaxWidth] = useState(settings.screen_share_max_width);
  const [maxHeight, setMaxHeight] = useState(settings.screen_share_max_height);
  const [fps, setFps] = useState(settings.screen_share_fps);
  const [quality, setQuality] = useState(settings.screen_share_jpeg_quality);
  const [tileDelta, setTileDelta] = useState(settings.screen_share_tile_delta);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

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
        maxWidth !== settings.screen_share_max_width ||
        maxHeight !== settings.screen_share_max_height ||
        fps !== settings.screen_share_fps ||
        quality !== settings.screen_share_jpeg_quality ||
        tileDelta !== settings.screen_share_tile_delta;
      const nextSettings: ClientSettings | null = changed
        ? {
            ...settings,
            screen_share_max_width: maxWidth,
            screen_share_max_height: maxHeight,
            screen_share_fps: fps,
            screen_share_jpeg_quality: quality,
            screen_share_tile_delta: tileDelta,
          }
        : null;
      await onStart(selectedId, nextSettings);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const selectedSource = sources.find((s) => s.id === selectedId) ?? null;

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
            className="aero-btn aero-btn-xs"
            disabled={busy}
            onClick={onClose}
          >
            X
          </button>
        </div>

        <div className="screen-dialog-body">
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <span className="field-label">Capture Source</span>
            <button
              type="button"
              className="aero-btn aero-btn-xs"
              disabled={loading || busy}
              onClick={() => void loadSources()}
            >
              Refresh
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
            <label className="screen-field">
              <span className="field-label">Max Resolution</span>
              <select
                className="aero-select"
                value={`${maxWidth}x${maxHeight}`}
                onChange={(e) => {
                  const [w, h] = e.target.value.split("x").map(Number);
                  if (w && h) {
                    setMaxWidth(w);
                    setMaxHeight(h);
                  }
                }}
              >
                {RESOLUTION_PRESETS.map((p) => (
                  <option key={p.label} value={`${p.width}x${p.height}`}>
                    {p.label}
                  </option>
                ))}
                {!RESOLUTION_PRESETS.some(
                  (p) => p.width === maxWidth && p.height === maxHeight
                ) && (
                  <option value={`${maxWidth}x${maxHeight}`}>
                    Custom ({maxWidth}×{maxHeight})
                  </option>
                )}
              </select>
            </label>

            <label className="screen-field">
              <span className="field-label">Frame Rate</span>
              <select
                className="aero-select"
                value={fps}
                onChange={(e) => setFps(Number(e.target.value))}
              >
                {FPS_OPTIONS.map((f) => (
                  <option key={f} value={f}>
                    {f} FPS
                  </option>
                ))}
                {!FPS_OPTIONS.includes(fps) && <option value={fps}>{fps} FPS</option>}
              </select>
            </label>

            <label className="screen-field">
              <span className="field-label">JPEG Quality ({quality}%)</span>
              <input
                type="range"
                min={35}
                max={95}
                step={5}
                value={quality}
                onChange={(e) => setQuality(Number(e.target.value))}
              />
            </label>

            <label className="checkbox-label" style={{ alignSelf: "end", paddingBottom: 4 }}>
              <input
                type="checkbox"
                checked={tileDelta}
                onChange={(e) => setTileDelta(e.target.checked)}
              />
              <span>Dirty-tile delta compression</span>
            </label>
          </div>

          {error && <div className="voice-audio-warn">{error}</div>}
        </div>

        <div className="aero-dialog-footer" style={{ justifyContent: "flex-end" }}>
          <div className="aero-toolbar-group">
            <button
              type="button"
              className="aero-btn"
              disabled={busy}
              onClick={onClose}
            >
              Cancel
            </button>
            <button
              type="button"
              className="aero-btn aero-btn-primary"
              disabled={busy || loading}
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
