import { useRef, useState } from "react";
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
  const tileRef = useRef<HTMLDivElement | null>(null);
  const [fitMode, setFitMode] = useState<"fit" | "native">("fit");
  const [status, setStatus] = useState<PlayerStatus | null>(null);

  const handleFullscreen = () => {
    const el = tileRef.current;
    if (!el) return;
    if (document.fullscreenElement === el) {
      void document.exitFullscreen();
    } else {
      void el.requestFullscreen?.();
    }
  };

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
    <div ref={tileRef} className={`screen-stage-tile ${focused ? "is-focused" : ""}`}>
      <div className="screen-stage-toolbar">
        <div className="screen-stage-title">
          <span className={`led ${stream.local ? "led-danger" : "led-online"}`} />
          <strong className="screen-stage-name">{stream.title}</strong>
          <span className="mono screen-stage-stats">
            {stats.length > 0 ? stats.join(" · ") : "Waiting for keyframe..."}
          </span>
        </div>
        <div className="screen-stage-actions">
          <span
            className="screen-decoder-badge mono"
            title={`${encoderLabel(stream.info)} — decoded by ${status?.decoder ?? "…"}`}
          >
            {status?.decoder ?? "starting"}
          </span>
          {canFocus && (
            <button type="button" className="aero-btn aero-btn-xs" onClick={onFocus}>
              {focused ? "Grid" : "Focus"}
            </button>
          )}
          <button
            type="button"
            className="aero-btn aero-btn-xs"
            onClick={() => setFitMode((m) => (m === "fit" ? "native" : "fit"))}
          >
            {fitMode === "fit" ? "1:1" : "Fit"}
          </button>
          <button type="button" className="aero-btn aero-btn-xs" onClick={handleFullscreen}>
            Fullscreen
          </button>
          <button
            type="button"
            className={`aero-btn aero-btn-xs ${stream.local ? "" : "aero-btn-danger"}`}
            onClick={onClose}
          >
            {stream.local ? "Hide" : "Close"}
          </button>
        </div>
      </div>
      <VideoPlayer
        presenterSessionId={stream.presenterSessionId}
        codecHint={stream.info.codec}
        renderMode={settings.video_render_mode}
        preferHardware={settings.video_hardware_decode}
        fit={fitMode}
        onStatus={setStatus}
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
    });
  }
  for (const share of remoteShares) {
    if (watchingSessionIds.includes(share.session_id)) {
      streams.push({
        key: `remote-${share.session_id}`,
        presenterSessionId: share.session_id,
        local: false,
        title: `${peerName(share.session_id)} — ${share.source_name}`,
        info: share,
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
                {localScreenSharing.watcher_count} watching)
              </span>
            </span>
            {localEncoderText && (
              <span
                className={`screen-encoder-badge mono ${
                  localShareEncoder?.hardware ? "is-hw" : "is-sw"
                }`}
                title={localShareEncoder?.fallback_reason ?? "Active video encoder"}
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
              onClick={() => onToggleLocalPreview(!localVideoPreview)}
            >
              {localVideoPreview ? "Hide Preview" : "Preview"}
            </button>
            <button
              type="button"
              className="aero-btn aero-btn-xs aero-btn-danger is-active"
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
                  {share.watcher_count > 0 ? ` · ${share.watcher_count} watching` : ""})
                </span>
              </span>
              <button
                type="button"
                className={`aero-btn aero-btn-xs ${
                  isWatching ? "aero-btn-danger is-active" : "aero-btn-primary"
                }`}
                onClick={() => onWatch(share.session_id, !isWatching)}
              >
                {isWatching ? "Stop Watching" : "Watch Stream"}
              </button>
            </div>
          );
        })}

        {showingStage && (
          <button type="button" className="aero-btn aero-btn-xs screen-bar-expand" onClick={onToggleExpanded}>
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
