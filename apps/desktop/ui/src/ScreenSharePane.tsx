import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { SpeakerIcon } from "./Icons";
import { isTauriRuntime, setScreenShareVolume } from "./ipc";
import type {
  ClientSettings,
  EncoderInfo,
  PeerView,
  ScreenShareInfo,
  VideoStreamTelemetry,
  VoiceTelemetry,
} from "./types";
import type { PlayerStatus } from "./video/StreamEngine";
import { VideoPlayer } from "./video/VideoPlayer";

interface ScreenSharePaneProps {
  localSessionId: number | null;
  peers: PeerView[];
  activeScreenShares: ScreenShareInfo[];
  localScreenSharing: ScreenShareInfo | null;
  localShareEncoder: EncoderInfo | null;
  screenShareNotice: string | null;
  watchingSessionIds: number[];
  localVideoPreview: boolean;
  settings: ClientSettings;
  telemetry: VoiceTelemetry;
  expanded: boolean;
  onToggleExpanded: () => void;
  onWatch: (presenterSessionId: number, watch: boolean) => void;
  onStopSharing: () => void;
  onToggleLocalPreview: (enabled: boolean) => void;
}

interface StageStream {
  key: string;
  presenterSessionId: number;
  local: boolean;
  title: string;
  info: ScreenShareInfo;
  shareVolumePct: number;
  shareMuted: boolean;
}

function codecLabel(info: ScreenShareInfo): string {
  if (info.codec === "h264") return "H.264";
  if (info.codec === "jpeg_tiles") return "JPEG tiles";
  return "JPEG";
}

function encoderLabel(info: ScreenShareInfo): string {
  const parts = [codecLabel(info)];
  if (info.encoder_name) parts.push(info.encoder_name);
  if (info.bitrate_kbps > 0) parts.push(`${(info.bitrate_kbps / 1000).toFixed(1)} Mbps`);
  return parts.join(" · ");
}

/** Mute button + 0–200 % slider for one watched presenter's shared sound. */
function ShareVolume({
  presenterSessionId,
  initialVolumePct,
  initialMuted,
  streamTelemetry,
}: {
  presenterSessionId: number;
  initialVolumePct: number;
  initialMuted: boolean;
  streamTelemetry: VideoStreamTelemetry | undefined;
}) {
  const [level, setLevel] = useState({ pct: initialVolumePct, muted: initialMuted });
  useEffect(() => {
    setLevel({ pct: initialVolumePct, muted: initialMuted });
  }, [presenterSessionId, initialVolumePct, initialMuted]);

  const apply = (next: { pct: number; muted: boolean }) => {
    setLevel(next);
    void setScreenShareVolume(presenterSessionId, next.pct, next.muted);
  };
  const silent = level.muted || level.pct === 0;
  const noDevice =
    streamTelemetry !== undefined &&
    streamTelemetry.audio_packets > 0 &&
    !streamTelemetry.audio_playing;
  return (
    <span className="screen-volume">
      <button
        type="button"
        className="aero-btn aero-btn-xs"
        aria-pressed={silent}
        data-tooltip={
          noDevice
            ? "Shared sound is arriving but no output device could be opened"
            : silent
              ? "Unmute this stream's sound"
              : "Mute this stream's sound"
        }
        onClick={() => apply({ ...level, muted: !level.muted })}
      >
        <SpeakerIcon size={11} muted={silent || noDevice} />
      </button>
      <input
        type="range"
        className="screen-volume-slider"
        min={0}
        max={200}
        step={5}
        value={level.pct}
        aria-label="Stream volume"
        data-tooltip={`Stream volume ${level.pct}%`}
        onChange={(e) => apply({ pct: Number(e.target.value), muted: false })}
      />
    </span>
  );
}

// Serialize native window changes so closing a tile during entry still restores the window.
let fullscreenOperation = Promise.resolve();
let restoreWindowedMode = false;

function setViewerFullscreen(fullscreen: boolean): Promise<void> {
  if (!isTauriRuntime()) return Promise.resolve();
  const operation = fullscreenOperation.then(async () => {
    const appWindow = getCurrentWindow();
    if (fullscreen && !(await appWindow.isFullscreen())) {
      await appWindow.setFullscreen(true);
      restoreWindowedMode = true;
    } else if (!fullscreen && restoreWindowedMode) {
      await appWindow.setFullscreen(false);
      restoreWindowedMode = false;
    }
  });
  fullscreenOperation = operation.catch(() => {});
  return operation;
}

function StageTile({
  stream,
  settings,
  streamTelemetry,
  focused,
  canFocus,
  onFocus,
  onClose,
}: {
  stream: StageStream;
  settings: ClientSettings;
  streamTelemetry: VideoStreamTelemetry | undefined;
  focused: boolean;
  canFocus: boolean;
  onFocus: () => void;
  onClose: () => void;
}) {
  const fullscreenButton = useRef<HTMLButtonElement>(null);
  const [fullscreen, setFullscreen] = useState(false);
  const [fullscreenError, setFullscreenError] = useState(false);
  const [fitMode, setFitMode] = useState<"fit" | "native">("fit");
  const [status, setStatus] = useState<PlayerStatus | null>(null);

  const toggleFullscreen = () => {
    setFullscreenError(false);
    setFullscreen((active) => !active);
  };

  useEffect(() => {
    if (!fullscreen) return;
    let active = true;
    fullscreenButton.current?.focus({ preventScroll: true });
    void setViewerFullscreen(true).catch(() => {
      if (active) setFullscreenError(true);
    });

    const exitOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        setFullscreen(false);
      }
    };
    window.addEventListener("keydown", exitOnEscape, true);
    return () => {
      active = false;
      window.removeEventListener("keydown", exitOnEscape, true);
      void setViewerFullscreen(false).catch(console.error);
    };
  }, [fullscreen]);

  const stats: string[] = [];
  if (status && status.width > 0) {
    stats.push(`${status.width}×${status.height}`);
    stats.push(`${status.fps.toFixed(0)} fps`);
  }
  if (streamTelemetry) {
    if (streamTelemetry.kbps > 0) stats.push(`${(streamTelemetry.kbps / 1000).toFixed(1)} Mbps`);
    if (!stream.local) stats.push(`${streamTelemetry.delay_ms} ms queue`);
    if (streamTelemetry.dropped_frames > 0) stats.push(`${streamTelemetry.dropped_frames} dropped`);
  }

  return (
    <div className={`screen-stage-tile ${fullscreen ? "is-fullscreen" : ""}`}>
      <div className="screen-stage-toolbar">
        <div className="screen-stage-title">
          <span className={`led ${stream.local ? "led-danger" : "led-online"}`} />
          <strong className="screen-stage-name">{stream.title}</strong>
          <span className="mono screen-stage-stats">
            {stats.join(" · ")}
          </span>
        </div>
        <div className="screen-stage-actions">
          <span
            className="screen-decoder-badge mono"
            data-tooltip-title="Video Pipeline"
            data-tooltip={`Encoder: ${encoderLabel(stream.info)}\nDecoder: ${status?.decoder ?? "initializing..."}`}
          >
            {status?.decoder ?? "starting"}
          </span>
          {!stream.local && stream.info.has_audio && (
            <ShareVolume
              presenterSessionId={stream.presenterSessionId}
              initialVolumePct={stream.shareVolumePct}
              initialMuted={stream.shareMuted}
              streamTelemetry={streamTelemetry}
            />
          )}
          {canFocus && !fullscreen && (
            <button
              type="button"
              className="aero-btn aero-btn-xs"
              data-tooltip={focused ? "Return to multi-stream grid view" : "Focus this stream full-width"}
              onClick={onFocus}
            >
              {focused ? "Grid" : "Focus"}
            </button>
          )}
          <button
            type="button"
            className="aero-btn aero-btn-xs"
            data-tooltip={fitMode === "fit" ? "Display video at native 1:1 pixel scale" : "Scale video to fit inside the stage"}
            onClick={() => setFitMode((m) => (m === "fit" ? "native" : "fit"))}
          >
            {fitMode === "fit" ? "1:1" : "Fit"}
          </button>
          <button
            ref={fullscreenButton}
            type="button"
            className="aero-btn aero-btn-xs"
            aria-pressed={fullscreen}
            data-tooltip={fullscreen ? "Exit fullscreen (Esc or double-click)" : "Expand this stream to fullscreen (or double-click video)"}
            onClick={toggleFullscreen}
          >
            {fullscreen ? "Exit Fullscreen" : "Fullscreen"}
          </button>
          <button
            type="button"
            className={`aero-btn aero-btn-xs ${stream.local ? "" : "aero-btn-danger"}`}
            data-tooltip={stream.local ? "Hide local preview (keeps sharing to peers)" : "Stop watching this peer's screen share"}
            onClick={() => {
              setFullscreen(false);
              onClose();
            }}
          >
            {stream.local ? "Hide" : "Close"}
          </button>
        </div>
      </div>
      {fullscreen && fullscreenError && (
        <div className="screen-share-notice" role="status">
          Display fullscreen is unavailable. The player is filling the app window.
        </div>
      )}
      <VideoPlayer
        presenterSessionId={stream.presenterSessionId}
        codecHint={stream.info.codec}
        renderMode={settings.video_render_mode}
        preferHardware={settings.video_hardware_decode}
        fit={fitMode}
        onStatus={setStatus}
        onDoubleClick={toggleFullscreen}
      />
    </div>
  );
}

export function ScreenSharePane({
  localSessionId,
  peers,
  activeScreenShares,
  localScreenSharing,
  localShareEncoder,
  screenShareNotice,
  watchingSessionIds,
  localVideoPreview,
  settings,
  telemetry,
  expanded,
  onToggleExpanded,
  onWatch,
  onStopSharing,
  onToggleLocalPreview,
}: ScreenSharePaneProps) {
  const [focusedKey, setFocusedKey] = useState<string | null>(null);

  const peerName = (sessionId: number): string => {
    const found = peers.find((p) => p.session_id === sessionId);
    return found ? found.nickname : `Peer #${sessionId}`;
  };

  const remoteShares = activeScreenShares.filter((s) => s.session_id !== localSessionId);

  if (remoteShares.length === 0 && !localScreenSharing) {
    return null;
  }

  const streams: StageStream[] = [];
  if (localScreenSharing && localVideoPreview && localSessionId !== null) {
    streams.push({
      key: "local",
      presenterSessionId: localSessionId,
      local: true,
      title: `Local Preview — ${localScreenSharing.source_name}`,
      info: localScreenSharing,
      shareVolumePct: 100,
      shareMuted: false,
    });
  }
  for (const share of remoteShares) {
    if (watchingSessionIds.includes(share.session_id)) {
      const peer = peers.find((p) => p.session_id === share.session_id);
      streams.push({
        key: `remote-${share.session_id}`,
        presenterSessionId: share.session_id,
        local: false,
        title: `${peerName(share.session_id)} — ${share.source_name}`,
        info: share,
        shareVolumePct: peer?.screen_share_volume_pct ?? 100,
        shareMuted: peer?.screen_share_muted ?? false,
      });
    }
  }

  const focused = streams.find((s) => s.key === focusedKey) ?? null;
  const visible = focused ? [focused] : streams;
  const showingStage = streams.length > 0;
  const gridClass =
    visible.length <= 1 ? "is-single" : visible.length <= 4 ? "is-quad" : "is-many";

  const telemetryFor = (stream: StageStream) =>
    telemetry.video_streams.find(
      (t) => t.presenter_session_id === stream.presenterSessionId && t.local_preview === stream.local
    );

  const localEncoderText = (() => {
    if (!localShareEncoder) return null;
    const hw = localShareEncoder.codec === "h264" ? (localShareEncoder.hardware ? "GPU" : "CPU") : null;
    return `${localShareEncoder.encoder_name}${hw ? ` (${hw})` : ""}`;
  })();

  return (
    <section
      className={`screen-share-region ${expanded && showingStage ? "is-expanded" : ""}`}
      aria-label="Screen Sharing"
    >
      <div className="screen-bar">
        {localScreenSharing && (
          <div className="screen-bar-item is-local">
            <span className="led led-danger" />
            <span>
              <strong>Sharing:</strong> {localScreenSharing.source_name}{" "}
              <span className="mono">
                ({localScreenSharing.width}×{localScreenSharing.height} @ {localScreenSharing.fps} fps,{" "}
                {localScreenSharing.has_audio ? "with sound, " : ""}
                {localScreenSharing.watcher_count} watching)
              </span>
            </span>
            {localEncoderText && (
              <span
                className={`screen-encoder-badge mono ${
                  localShareEncoder?.hardware ? "is-hw" : "is-sw"
                }`}
                data-tooltip-title="Active Video Encoder"
                data-tooltip={
                  localShareEncoder?.fallback_reason ??
                  `${localShareEncoder?.hardware ? "Hardware GPU" : "Software CPU"} encoder active`
                }
              >
                {localEncoderText}
                {telemetry.video_target_kbps > 0
                  ? ` · ${(telemetry.video_tx_kbps / 1000).toFixed(1)}/${(
                      telemetry.video_target_kbps / 1000
                    ).toFixed(1)} Mbps`
                  : ""}
              </span>
            )}
            <button
              type="button"
              className="aero-btn aero-btn-xs"
              data-tooltip={
                localVideoPreview
                  ? "Hide the local preview tile (your screen remains shared)"
                  : "Open a local preview tile of your outgoing screen share"
              }
              onClick={() => onToggleLocalPreview(!localVideoPreview)}
            >
              {localVideoPreview ? "Hide Preview" : "Preview"}
            </button>
            <button
              type="button"
              className="aero-btn aero-btn-xs aero-btn-danger is-active"
              data-tooltip="Stop broadcasting your screen to this channel"
              onClick={onStopSharing}
            >
              Stop Sharing
            </button>
          </div>
        )}

        {remoteShares.map((share) => {
          const isWatching = watchingSessionIds.includes(share.session_id);
          return (
            <div key={share.session_id} className="screen-bar-item">
              <span className="led led-online" />
              <span>
                <strong>{peerName(share.session_id)}</strong> is sharing {share.source_name}{" "}
                <span className="mono">
                  ({share.width}×{share.height} @ {share.fps} fps · {encoderLabel(share)}
                  {share.has_audio ? " · with sound" : ""}
                  {share.watcher_count > 0 ? ` · ${share.watcher_count} watching` : ""})
                </span>
              </span>
              <button
                type="button"
                className={`aero-btn aero-btn-xs ${
                  isWatching ? "aero-btn-danger is-active" : "aero-btn-primary"
                }`}
                data-tooltip={
                  isWatching
                    ? `Stop receiving ${peerName(share.session_id)}'s video stream`
                    : `Opt in to watch ${peerName(share.session_id)}'s screen share`
                }
                onClick={() => onWatch(share.session_id, !isWatching)}
              >
                {isWatching ? "Stop Watching" : "Watch Stream"}
              </button>
            </div>
          );
        })}

        {showingStage && (
          <button
            type="button"
            className="aero-btn aero-btn-xs screen-bar-expand"
            data-tooltip={
              expanded
                ? "Restore split layout showing both screen share and chat"
                : "Expand screen share stage over the chat pane"
            }
            onClick={onToggleExpanded}
          >
            {expanded ? "Show Chat" : "Expand"}
          </button>
        )}
      </div>

      {screenShareNotice && <div className="screen-share-notice">{screenShareNotice}</div>}

      {showingStage && (
        <div className={`screen-stage ${gridClass}`}>
          {visible.map((stream) => (
            <StageTile
              key={stream.key}
              stream={stream}
              settings={settings}
              streamTelemetry={telemetryFor(stream)}
              focused={focused?.key === stream.key}
              canFocus={streams.length > 1}
              onFocus={() => setFocusedKey((k) => (k === stream.key ? null : stream.key))}
              onClose={() => {
                if (focusedKey === stream.key) setFocusedKey(null);
                if (stream.local) onToggleLocalPreview(false);
                else onWatch(stream.presenterSessionId, false);
              }}
            />
          ))}
        </div>
      )}
    </section>
  );
}
