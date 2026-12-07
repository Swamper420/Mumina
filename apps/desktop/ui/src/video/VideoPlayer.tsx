import { useEffect, useRef, useState } from "react";
import { videoPullBaseUrl } from "../ipc";
import type { VideoCodec, VideoRenderMode } from "../types";
import { StreamEngine, type PlayerStatus } from "./StreamEngine";

interface VideoPlayerProps {
  presenterSessionId: number;
  codecHint: VideoCodec;
  renderMode: VideoRenderMode;
  preferHardware: boolean;
  fit: "fit" | "native";
  onStatus?: (status: PlayerStatus) => void;
  onDoubleClick?: () => void;
}

/** One live screen-share canvas, driven imperatively by a `StreamEngine`. */
export function VideoPlayer({
  presenterSessionId,
  codecHint,
  renderMode,
  preferHardware,
  fit,
  onStatus,
  onDoubleClick,
}: VideoPlayerProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const engineRef = useRef<StreamEngine | null>(null);
  const onStatusRef = useRef(onStatus);
  onStatusRef.current = onStatus;
  const [status, setStatus] = useState<PlayerStatus | null>(null);

  const settingsRef = useRef({ renderMode, preferHardware, fit });
  settingsRef.current = { renderMode, preferHardware, fit };

  useEffect(() => {
    const container = containerRef.current;
    const baseUrl = videoPullBaseUrl();
    if (!container || !baseUrl) return;
    const engine = new StreamEngine({
      baseUrl,
      presenter: presenterSessionId,
      container,
      codecHint,
      ...settingsRef.current,
      onStatus: (s) => {
        setStatus(s);
        onStatusRef.current?.(s);
      },
    });
    engineRef.current = engine;
    engine.start();
    return () => {
      engine.stop();
      engineRef.current = null;
    };
    // codecHint intentionally excluded: the engine follows codec changes frame by frame.
  }, [presenterSessionId]);

  useEffect(() => {
    engineRef.current?.configure(renderMode, preferHardware, fit);
  }, [renderMode, preferHardware, fit]);

  const message = status?.ended
    ? "Stream ended"
    : status?.error ?? (!status || status.waitingForKeyframe ? "Waiting for video keyframe..." : null);
  return (
    <div
      className={`screen-canvas-viewport ${fit === "native" ? "is-native" : "is-fit"}`}
      onDoubleClick={onDoubleClick}
      tabIndex={fit === "native" ? 0 : undefined}
      aria-label="Screen-share video"
    >
      <div ref={containerRef} className="screen-canvas-host" />
      {message && <div className="screen-canvas-placeholder" role="status">{message}</div>}
    </div>
  );
}
