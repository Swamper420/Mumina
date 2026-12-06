import { useEffect, useRef, useState } from "react";
import { subscribeVideoFrame } from "./ipc";
import type {
  PeerView,
  ScreenShareInfo,
  VideoFrameView,
  VoiceTelemetry,
} from "./types";

interface ScreenSharePaneProps {
  localSessionId: number | null;
  peers: PeerView[];
  activeScreenShares: ScreenShareInfo[];
  localScreenSharing: ScreenShareInfo | null;
  watchingSessionId: number | null;
  localVideoPreview: boolean;
  telemetry: VoiceTelemetry;
  expanded: boolean;
  onToggleExpanded: () => void;
  onWatch: (presenterSessionId: number | null) => void;
  onStopSharing: () => void;
  onToggleLocalPreview: (enabled: boolean) => void;
}

function base64ToBlob(b64: string): Blob {
  const binary = atob(b64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return new Blob([bytes], { type: "image/jpeg" });
}

export function ScreenSharePane({
  localSessionId,
  peers,
  activeScreenShares,
  localScreenSharing,
  watchingSessionId,
  localVideoPreview,
  telemetry,
  expanded,
  onToggleExpanded,
  onWatch,
  onStopSharing,
  onToggleLocalPreview,
}: ScreenSharePaneProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const stageRef = useRef<HTMLDivElement | null>(null);
  const queueRef = useRef<VideoFrameView[]>([]);
  const drawingRef = useRef(false);

  const [fitMode, setFitMode] = useState<"fit" | "native">("fit");
  const [frameMeta, setFrameMeta] = useState<{
    width: number;
    height: number;
    codec: string;
    seq: number;
  } | null>(null);

  const showingRemote = watchingSessionId !== null;
  const showingLocal =
    !showingRemote && localScreenSharing !== null && localVideoPreview;
  const showingStage = showingRemote || showingLocal;

  const targetSessionId = showingRemote
    ? watchingSessionId
    : showingLocal
    ? localSessionId
    : null;

  const targetRef = useRef<{ sessionId: number | null; localOnly: boolean }>({
    sessionId: null,
    localOnly: false,
  });
  targetRef.current = { sessionId: targetSessionId, localOnly: showingLocal };

  // Reset canvas & metadata whenever the watched presenter changes or stage closes.
  useEffect(() => {
    queueRef.current = [];
    setFrameMeta(null);
    const canvas = canvasRef.current;
    if (canvas) {
      const ctx = canvas.getContext("2d");
      if (ctx) {
        ctx.clearRect(0, 0, canvas.width, canvas.height);
      }
    }
  }, [targetSessionId, showingLocal]);

  useEffect(() => {
    if (!showingStage) return;

    let cancelled = false;
    let unlisten: (() => void) | undefined;

    const drainQueue = async () => {
      if (drawingRef.current) return;
      drawingRef.current = true;
      try {
        while (!cancelled && queueRef.current.length > 0) {
          const frame = queueRef.current.shift()!;
          const canvas = canvasRef.current;
          if (!canvas) continue;
          if (canvas.width !== frame.width || canvas.height !== frame.height) {
            canvas.width = frame.width;
            canvas.height = frame.height;
          }
          const ctx = canvas.getContext("2d");
          if (!ctx) continue;

          if (frame.codec === "jpeg" && frame.data_base64) {
            const bitmap = await createImageBitmap(base64ToBlob(frame.data_base64));
            if (!cancelled) {
              ctx.drawImage(bitmap, 0, 0, frame.width, frame.height);
            }
            bitmap.close();
          } else if (frame.codec === "jpeg_tiles" && frame.tiles.length > 0) {
            const bitmaps = await Promise.all(
              frame.tiles.map(async (tile) => ({
                tile,
                bitmap: await createImageBitmap(base64ToBlob(tile.data_base64)),
              }))
            );
            for (const { tile, bitmap } of bitmaps) {
              if (!cancelled) {
                ctx.drawImage(bitmap, tile.x, tile.y, tile.width, tile.height);
              }
              bitmap.close();
            }
          }

          if (!cancelled) {
            setFrameMeta({
              width: frame.width,
              height: frame.height,
              codec: frame.codec === "jpeg_tiles" ? "Delta-Tiles" : "Keyframe",
              seq: frame.seq,
            });
          }
        }
      } catch {
        // Ignore transient decode errors on malformed/aborted frames.
      } finally {
        drawingRef.current = false;
        if (!cancelled && queueRef.current.length > 0) {
          void drainQueue();
        }
      }
    };

    void subscribeVideoFrame((frame) => {
      if (cancelled) return;
      const cur = targetRef.current;
      if (cur.sessionId === null || frame.sender_session_id !== cur.sessionId) {
        return;
      }
      if (cur.localOnly !== frame.local_preview) {
        return;
      }
      // If a full keyframe arrives, discard older queued frames to keep live latency minimal.
      if (frame.is_keyframe) {
        queueRef.current = [frame];
      } else {
        // Cap delta backlog to avoid unbounded latency; drop oldest if queue overflows.
        if (queueRef.current.length >= 6) {
          queueRef.current.shift();
        }
        queueRef.current.push(frame);
      }
      void drainQueue();
    }).then((fn) => {
      if (cancelled) fn();
      else unlisten = fn;
    });

    return () => {
      cancelled = true;
      queueRef.current = [];
      unlisten?.();
    };
  }, [showingStage]);

  const peerName = (sessionId: number): string => {
    const found = peers.find((p) => p.session_id === sessionId);
    return found ? found.nickname : `Peer #${sessionId}`;
  };

  const remoteShares = activeScreenShares.filter(
    (s) => s.session_id !== localSessionId
  );

  if (remoteShares.length === 0 && !localScreenSharing) {
    return null;
  }

  const activeWatchedInfo =
    watchingSessionId !== null
      ? activeScreenShares.find((s) => s.session_id === watchingSessionId) ?? null
      : null;

  const handleFullscreen = () => {
    const el = stageRef.current;
    if (!el) return;
    if (document.fullscreenElement === el) {
      void document.exitFullscreen();
    } else {
      void el.requestFullscreen?.();
    }
  };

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
                ({localScreenSharing.width}×{localScreenSharing.height} @{" "}
                {localScreenSharing.fps} fps, {localScreenSharing.watcher_count}{" "}
                watching)
              </span>
            </span>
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
          const isWatching = watchingSessionId === share.session_id;
          return (
            <div key={share.session_id} className="screen-bar-item">
              <span className="led led-online" />
              <span>
                <strong>{peerName(share.session_id)}</strong> is sharing{" "}
                {share.source_name}{" "}
                <span className="mono">
                  ({share.width}×{share.height} @ {share.fps} fps
                  {share.watcher_count > 0 ? `, ${share.watcher_count} watching` : ""})
                </span>
              </span>
              {isWatching ? (
                <button
                  type="button"
                  className="aero-btn aero-btn-xs aero-btn-danger is-active"
                  onClick={() => onWatch(null)}
                >
                  Stop Watching
                </button>
              ) : (
                <button
                  type="button"
                  className="aero-btn aero-btn-xs aero-btn-primary"
                  onClick={() => onWatch(share.session_id)}
                >
                  Watch Stream
                </button>
              )}
            </div>
          );
        })}
      </div>

      {showingStage && (
        <div ref={stageRef} className="screen-stage">
          <div className="screen-stage-toolbar">
            <div className="screen-stage-title">
              <span className="led led-online" />
              <strong>
                {showingRemote && watchingSessionId !== null
                  ? `${peerName(watchingSessionId)} — ${
                      activeWatchedInfo?.source_name ?? "Screen Share"
                    }`
                  : `Local Preview — ${localScreenSharing?.source_name ?? "Screen"}`}
              </strong>
              <span className="mono screen-stage-stats">
                {frameMeta
                  ? `${frameMeta.width}×${frameMeta.height} · ${frameMeta.codec}`
                  : "Waiting for keyframe..."}
                {telemetry.video_fps > 0 ? ` · ${telemetry.video_fps.toFixed(1)} fps` : ""}
                {showingRemote && telemetry.video_rx_kbps > 0
                  ? ` · ${telemetry.video_rx_kbps.toFixed(0)} kbps`
                  : ""}
                {showingLocal && telemetry.video_tx_kbps > 0
                  ? ` · ${telemetry.video_tx_kbps.toFixed(0)} kbps`
                  : ""}
              </span>
            </div>

            <div className="screen-stage-actions">
              <button
                type="button"
                className="aero-btn aero-btn-xs"
                onClick={() => setFitMode((m) => (m === "fit" ? "native" : "fit"))}
              >
                {fitMode === "fit" ? "1:1 Zoom" : "Fit Window"}
              </button>
              <button
                type="button"
                className="aero-btn aero-btn-xs"
                onClick={onToggleExpanded}
              >
                {expanded ? "Show Chat" : "Expand"}
              </button>
              <button
                type="button"
                className="aero-btn aero-btn-xs"
                onClick={handleFullscreen}
              >
                Fullscreen
              </button>
              {showingRemote ? (
                <button
                  type="button"
                  className="aero-btn aero-btn-xs aero-btn-danger"
                  onClick={() => onWatch(null)}
                >
                  Close
                </button>
              ) : (
                <button
                  type="button"
                  className="aero-btn aero-btn-xs"
                  onClick={() => onToggleLocalPreview(false)}
                >
                  Hide
                </button>
              )}
            </div>
          </div>

          <div
            className={`screen-canvas-viewport ${
              fitMode === "native" ? "is-native" : "is-fit"
            }`}
          >
            <canvas ref={canvasRef} className="screen-canvas" />
            {!frameMeta && (
              <div className="screen-canvas-placeholder">
                Waiting for video keyframe...
              </div>
            )}
          </div>
        </div>
      )}
    </section>
  );
}
