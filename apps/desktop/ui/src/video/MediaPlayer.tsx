import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { PauseIcon, PlayIcon, SpeakerIcon } from "../Icons";
import {
  closeMediaPlayer,
  mediaPlayerControl,
  mediaPlayerStatus,
  mediaPullBaseUrl,
  openMediaPlayer,
} from "../ipc";
import type { MediaPlayerCommand, MediaPlayerInfo, MediaPlayerStatus } from "../types";
import { parsePullBody } from "./pull";
import { I420GlRenderer, drawRgba } from "./yuvRenderer";

/** CSS width of the inline player; pictures are decoded at most this wide (× DPR). */
const INLINE_WIDTH_PX = 480;
const STATUS_POLL_MS = 250;

export function formatTime(ms: number | null | undefined): string {
  if (ms === null || ms === undefined || !Number.isFinite(ms)) return "--:--";
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = String(total % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

interface MediaPlayerProps {
  mediaId: string;
  filename: string;
  /** Called when the media cannot be opened (so the caller can offer another way). */
  onFailed: (reason: string) => void;
}

/**
 * Inline chat video/audio player. Decoding, A/V sync and audio output all happen natively
 * (bundled FFmpeg via `mumina-client-core`); this only draws paced pictures pulled over
 * `mumvid://media` and drives the transport controls. No CSS animation anywhere.
 */
export function MediaPlayer({ mediaId, filename, onFailed }: MediaPlayerProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const seekRef = useRef<HTMLInputElement | null>(null);
  const playerIdRef = useRef<number | null>(null);
  const onFailedRef = useRef(onFailed);
  onFailedRef.current = onFailed;

  const [info, setInfo] = useState<MediaPlayerInfo | null>(null);
  const [status, setStatus] = useState<MediaPlayerStatus | null>(null);
  const [scrubMs, setScrubMs] = useState<number | null>(null);
  const [volumePct, setVolumePct] = useState(100);
  const [mutedFrom, setMutedFrom] = useState<number | null>(null);
  const [hasPicture, setHasPicture] = useState(false);

  // Open the native player, then pull pictures and poll status until unmount.
  useEffect(() => {
    const canvas = canvasRef.current;
    const base = mediaPullBaseUrl();
    if (!canvas || !base) return;
    let stopped = false;
    const gl = I420GlRenderer.create(canvas);
    const format = gl ? "i420" : "rgba";
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const maxWidth = Math.min(1920, Math.ceil(INLINE_WIDTH_PX * dpr));
    let pollTimer: number | undefined;

    const pullLoop = async (playerId: number) => {
      let after = 0;
      while (!stopped) {
        try {
          const res = await fetch(`${base}?player=${playerId}&after=${after}&timeout=500`);
          const result = parsePullBody(await res.arrayBuffer());
          if (stopped) return;
          if (result.kind === "gone") return;
          if (result.kind === "decoded") {
            const picture = result.picture;
            after = picture.counter;
            if (gl && picture.format === "i420") gl.draw(picture);
            else drawRgba(canvas, picture);
            setHasPicture(true);
          }
        } catch {
          // Transient protocol hiccup: back off briefly instead of spinning.
          await new Promise((r) => window.setTimeout(r, 200));
        }
      }
    };

    void (async () => {
      try {
        const opened = await openMediaPlayer(mediaId, maxWidth, 1080, format, true);
        if (stopped) {
          void closeMediaPlayer(opened.player_id);
          return;
        }
        playerIdRef.current = opened.player_id;
        setInfo(opened);
        const first = await mediaPlayerStatus(opened.player_id);
        if (stopped) return;
        setStatus(first);
        setVolumePct(Math.round(Math.min(first.volume, 1) * 100));
        pollTimer = window.setInterval(() => {
          mediaPlayerStatus(opened.player_id)
            .then((s) => {
              if (!stopped) setStatus(s);
            })
            .catch(() => undefined);
        }, STATUS_POLL_MS);
        void pullLoop(opened.player_id);
      } catch (err) {
        if (!stopped) onFailedRef.current(String(err));
      }
    })();

    return () => {
      stopped = true;
      if (pollTimer !== undefined) window.clearInterval(pollTimer);
      const id = playerIdRef.current;
      playerIdRef.current = null;
      if (id !== null) void closeMediaPlayer(id);
    };
  }, [mediaId]);

  const send = (command: MediaPlayerCommand) => {
    const id = playerIdRef.current;
    if (id === null) return;
    mediaPlayerControl(id, command)
      .then(setStatus)
      .catch(() => undefined);
  };

  // Commit seeks on the native `change` event (release), not on every drag step.
  useEffect(() => {
    const el = seekRef.current;
    if (!el) return;
    const commit = () => {
      const position = Number(el.value);
      setScrubMs(null);
      send({ action: "seek", position_ms: Math.max(0, Math.round(position)) });
    };
    el.addEventListener("change", commit);
    return () => el.removeEventListener("change", commit);
  }, [info]);

  const playing = status?.playing ?? false;
  const togglePlay = () => send({ action: playing ? "pause" : "play" });

  const setVolume = (pct: number) => {
    setVolumePct(pct);
    setMutedFrom(null);
    send({ action: "set_volume", volume: pct / 100 });
  };

  const toggleMute = () => {
    if (mutedFrom !== null) {
      setVolume(mutedFrom);
    } else {
      setMutedFrom(volumePct || 100);
      setVolumePct(0);
      send({ action: "set_volume", volume: 0 });
    }
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.target !== e.currentTarget) return;
    if (e.key === " " || e.key === "k") {
      e.preventDefault();
      togglePlay();
    }
  };

  const duration = status?.duration_ms ?? info?.duration_ms ?? null;
  const position = scrubMs ?? status?.position_ms ?? 0;
  const audioOnly = info !== null && !info.has_video;
  const audioNote = info?.has_audio ? status?.audio_error ?? info.audio_error : null;
  const aspect = info && info.width > 0 && info.height > 0 ? `${info.width} / ${info.height}` : "16 / 9";

  return (
    <div
      className="media-player"
      tabIndex={0}
      onKeyDown={onKeyDown}
      aria-label={`Video player: ${filename}`}
    >
      <div
        className={`media-player-screen${audioOnly ? " is-audio-only" : ""}`}
        style={{ aspectRatio: audioOnly ? undefined : aspect }}
        onClick={togglePlay}
      >
        <canvas ref={canvasRef} className="media-player-canvas" />
        {!info && <div className="media-player-overlay">Decrypting video...</div>}
        {info && audioOnly && <div className="media-player-overlay">{filename}</div>}
        {info && !audioOnly && !hasPicture && (
          <div className="media-player-overlay">Loading...</div>
        )}
        {status?.error && <div className="media-player-overlay is-error">{status.error}</div>}
      </div>
      <div className="media-player-controls">
        <button
          type="button"
          className="aero-btn aero-btn-xs media-player-btn"
          disabled={!info}
          data-tooltip={playing ? "Pause (Space)" : status?.ended ? "Replay" : "Play (Space)"}
          onClick={togglePlay}
        >
          {playing ? <PauseIcon size={11} /> : <PlayIcon size={11} />}
        </button>
        <input
          ref={seekRef}
          type="range"
          className="media-player-seek"
          min={0}
          max={Math.max(1, duration ?? 0)}
          step={100}
          value={Math.min(position, duration ?? position)}
          disabled={!info || duration === null}
          aria-label="Seek"
          onChange={(e) => setScrubMs(Number(e.target.value))}
        />
        <span className="media-player-time mono">
          {formatTime(position)} / {formatTime(duration)}
        </span>
        {info?.has_audio && (
          <>
            <button
              type="button"
              className="aero-btn aero-btn-xs media-player-btn"
              disabled={!!audioNote}
              data-tooltip={mutedFrom !== null ? "Unmute" : "Mute"}
              onClick={toggleMute}
            >
              <SpeakerIcon size={11} muted={mutedFrom !== null || volumePct === 0} />
            </button>
            <input
              type="range"
              className="media-player-volume"
              min={0}
              max={100}
              step={5}
              value={volumePct}
              disabled={!!audioNote}
              aria-label="Volume"
              onChange={(e) => setVolume(Number(e.target.value))}
            />
          </>
        )}
      </div>
      {audioNote && <div className="chat-preview-status">No sound: {audioNote}</div>}
    </div>
  );
}
