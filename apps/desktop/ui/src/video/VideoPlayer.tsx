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
}

/** One live screen-share canvas, driven imperatively by a `StreamEngine`. */
export function VideoPlayer({
  presenterSessionId,
  codecHint,
  renderMode,
  preferHardware,
  fit,
  onStatus,
}: VideoPlayerProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const engineRef = useRef<StreamEngine | null>(null);
  const onStatusRef = useRef(onStatus);
  onStatusRef.current = onStatus;
  const [status, setStatus] = useState<PlayerStatus | null>(null);

  const settingsRef = useRef({ renderMode, preferHardware });
  settingsRef.current = { renderMode, preferHardware };

  useEffect(() => {
    const container = containerRef.current;
    const baseUrl = videoPullBaseUrl();
    if (!container || !baseUrl) return;
    const engine = new StreamEngine({
      baseUrl,
      presenter: presenterSessionId,
      container,
      codecHint,
      renderMode: settingsRef.current.renderMode,
      preferHardware: settingsRef.current.preferHardware,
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
    engineRef.current?.configure(renderMode, preferHardware);
  }, [renderMode, preferHardware]);

  const waiting = !status || status.waitingForKeyframe;
  return (
    <div className={`screen-canvas-viewport ${fit === "native" ? "is-native" : "is-fit"}`}>
      <div ref={containerRef} className="screen-canvas-host" />
      {(waiting || status?.error) && (
        <div className="screen-canvas-placeholder">
          {status?.error
            ? status.error
            : status?.ended
            ? "Stream ended"
            : "Waiting for video keyframe..."}
        </div>
      )}
    </div>
  );
}
