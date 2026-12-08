import { useEffect, useRef, useState, type MouseEvent as ReactMouseEvent } from "react";
import { CloseIcon, PauseIcon, PlayIcon, SpeakerIcon } from "./Icons";
import {
  joinWatchParty,
  leaveWatchParty,
  mediaPlayerControl,
  mediaPlayerStatus,
  mediaPullBaseUrl,
  stopWatchParty,
  watchPartyControl,
} from "./ipc";
import type { MediaPlayerInfo, MediaPlayerStatus, PeerView, WatchPartyView } from "./types";
import { formatTime } from "./video/MediaPlayer";
import { parsePullBody } from "./video/pull";
import { I420GlRenderer, drawRgba } from "./video/yuvRenderer";

const STATUS_POLL_MS = 250;
const DEFAULT_WATCH_PARTY_VOLUME_PCT = 20;
const WIDTHS = { small: 340, large: 620 } as const;
type WindowSize = keyof typeof WIDTHS;

interface WatchPartyWindowProps {
  party: WatchPartyView;
  peers: PeerView[];
  localSessionId: number | null;
  onError: (message: string) => void;
}

/**
 * Small floating window for the current voice channel's watch party. The native player is
 * opened and kept in step with the party clock by `mumina-client-core` (`join_watch_party`);
 * this only draws its pictures and sends party actions. Play / pause / seek apply to everyone
 * in the channel; volume and "Leave" are local. Zero animations.
 */
export function WatchPartyWindow({ party, peers, localSessionId, onError }: WatchPartyWindowProps) {
  const [joined, setJoined] = useState(true);
  const [size, setSize] = useState<WindowSize>("small");
  const [volumePct, setVolumePct] = useState(DEFAULT_WATCH_PARTY_VOLUME_PCT);
  // Offset from the bottom-right corner of the viewport, moved by dragging the title bar.
  const [offset, setOffset] = useState({ right: 16, bottom: 44 });
  const dragRef = useRef<{ x: number; y: number; right: number; bottom: number } | null>(null);

  // A new party (different media) asks to be watched again even after "Leave".
  const mediaId = party.media.media_id;
  useEffect(() => setJoined(true), [mediaId]);

  const startDrag = (e: ReactMouseEvent<HTMLDivElement>) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    e.preventDefault();
    dragRef.current = { x: e.clientX, y: e.clientY, ...offset };
    const move = (ev: MouseEvent) => {
      const d = dragRef.current;
      if (!d) return;
      const maxRight = Math.max(0, window.innerWidth - 160);
      const maxBottom = Math.max(0, window.innerHeight - 60);
      setOffset({
        right: Math.min(maxRight, Math.max(0, d.right - (ev.clientX - d.x))),
        bottom: Math.min(maxBottom, Math.max(0, d.bottom - (ev.clientY - d.y))),
      });
    };
    const up = () => {
      dragRef.current = null;
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  const nickname = (sessionId: number) =>
    sessionId === localSessionId
      ? "you"
      : peers.find((p) => p.session_id === sessionId)?.nickname ?? "someone";

  const leave = () => {
    setJoined(false);
    void leaveWatchParty();
  };

  const endForEveryone = () => {
    stopWatchParty().catch((err: unknown) => onError(String(err)));
  };

  if (!joined) {
    return (
      <div className="watch-party-pill" style={{ right: offset.right, bottom: offset.bottom }}>
        <span className="watch-party-live mono">PARTY</span>
        <span className="watch-party-pill-name" data-tooltip={party.media.filename}>
          {party.media.filename}
        </span>
        <button
          type="button"
          className="aero-btn aero-btn-xs"
          data-tooltip="Watch along with the channel"
          onClick={() => setJoined(true)}
        >
          Join
        </button>
      </div>
    );
  }

  return (
    <div
      className="watch-party-window"
      style={{ right: offset.right, bottom: offset.bottom, width: WIDTHS[size] }}
      role="dialog"
      aria-label={`Watch party: ${party.media.filename}`}
    >
      <div className="watch-party-titlebar" onMouseDown={startDrag}>
        <span className="watch-party-live mono">PARTY</span>
        <span
          className="watch-party-title"
          data-tooltip-title={party.media.filename}
          data-tooltip={`Started by ${party.host_nickname}. Plays in step for everyone in this channel.\nDrag to move.`}
        >
          {party.media.filename}
        </span>
        <button
          type="button"
          className="aero-btn aero-btn-xs"
          data-tooltip={size === "small" ? "Larger window" : "Smaller window"}
          onClick={() => setSize(size === "small" ? "large" : "small")}
        >
          {size === "small" ? "+" : "−"}
        </button>
        <button
          type="button"
          className="aero-btn aero-btn-xs aero-dialog-close"
          data-tooltip="Leave the watch party (it keeps playing for the others)"
          onClick={leave}
        >
          <CloseIcon size={10} />
        </button>
      </div>
      <PartyPlayer
        key={`${mediaId}:${size}`}
        party={party}
        maxCssWidth={WIDTHS[size]}
        volumePct={volumePct}
        onVolumeChange={setVolumePct}
        onError={onError}
      />
      <div className="watch-party-footer">
        <span className="watch-party-note">
          {party.playing ? "Playing" : "Paused"} · by {nickname(party.changed_by)}
        </span>
        <button
          type="button"
          className="aero-btn aero-btn-xs"
          data-tooltip="Stop the watch party for everyone in the channel"
          onClick={endForEveryone}
        >
          End for everyone
        </button>
      </div>
    </div>
  );
}

function PartyPlayer({
  party,
  maxCssWidth,
  volumePct,
  onVolumeChange,
  onError,
}: {
  party: WatchPartyView;
  maxCssWidth: number;
  volumePct: number;
  onVolumeChange: (pct: number) => void;
  onError: (message: string) => void;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const seekRef = useRef<HTMLInputElement | null>(null);
  const playerIdRef = useRef<number | null>(null);
  const volumePctRef = useRef(volumePct);
  volumePctRef.current = volumePct;
  const [info, setInfo] = useState<MediaPlayerInfo | null>(null);
  const [status, setStatus] = useState<MediaPlayerStatus | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [hasPicture, setHasPicture] = useState(false);
  const [scrubMs, setScrubMs] = useState<number | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    const base = mediaPullBaseUrl();
    if (!canvas || !base) return;
    let stopped = false;
    let pollTimer: number | undefined;
    const gl = I420GlRenderer.create(canvas);
    const format = gl ? "i420" : "rgba";
    const dpr = Math.min(window.devicePixelRatio || 1, 2);

    const pullLoop = async (playerId: number) => {
      let after = 0;
      while (!stopped) {
        try {
          const res = await fetch(`${base}?player=${playerId}&after=${after}&timeout=500`);
          const result = parsePullBody(await res.arrayBuffer());
          if (stopped || result.kind === "gone") return;
          if (result.kind === "decoded") {
            after = result.picture.counter;
            if (gl && result.picture.format === "i420") gl.draw(result.picture);
            else drawRgba(canvas, result.picture);
            setHasPicture(true);
          }
        } catch {
          await new Promise((r) => window.setTimeout(r, 200));
        }
      }
    };

    void (async () => {
      try {
        const opened = await joinWatchParty(Math.min(1920, maxCssWidth * dpr), 1080, format);
        if (stopped) return;
        playerIdRef.current = opened.player_id;
        setInfo(opened);
        // Ensure the player uses the current UI volume (20% by default, or user's chosen level).
        mediaPlayerControl(opened.player_id, {
          action: "set_volume",
          volume: volumePctRef.current / 100,
        }).catch(() => undefined);
        pollTimer = window.setInterval(() => {
          mediaPlayerStatus(opened.player_id)
            .then((s) => {
              if (!stopped) setStatus(s);
            })
            .catch(() => undefined);
        }, STATUS_POLL_MS);
        void pullLoop(opened.player_id);
      } catch (err) {
        if (!stopped) setFailure(String(err));
      }
    })();

    return () => {
      stopped = true;
      playerIdRef.current = null;
      if (pollTimer !== undefined) window.clearInterval(pollTimer);
    };
  }, [party.media.media_id, maxCssWidth]);

  // Seeks are party actions, committed on release.
  useEffect(() => {
    const el = seekRef.current;
    if (!el) return;
    const commit = () => {
      setScrubMs(null);
      watchPartyControl({ action: "seek", position_ms: Math.max(0, Math.round(Number(el.value))) })
        .catch((err: unknown) => onError(String(err)));
    };
    el.addEventListener("change", commit);
    return () => el.removeEventListener("change", commit);
  }, [info, onError]);

  const togglePlay = () => {
    watchPartyControl({ action: party.playing ? "pause" : "play" }).catch((err: unknown) =>
      onError(String(err))
    );
  };

  const setVolume = (pct: number) => {
    onVolumeChange(pct);
    const id = playerIdRef.current;
    if (id !== null) {
      mediaPlayerControl(id, { action: "set_volume", volume: pct / 100 }).catch(() => undefined);
    }
  };

  const duration = status?.duration_ms ?? info?.duration_ms ?? party.duration_ms;
  const position = scrubMs ?? status?.position_ms ?? party.position_ms;
  const audioOnly = info !== null && !info.has_video;
  const aspect = info && info.width > 0 && info.height > 0 ? `${info.width} / ${info.height}` : "16 / 9";
  const audioNote = info?.has_audio ? status?.audio_error ?? info.audio_error : null;

  return (
    <div className="watch-party-player">
      <div
        className={`media-player-screen watch-party-screen${audioOnly ? " is-audio-only" : ""}`}
        style={{ aspectRatio: audioOnly ? undefined : aspect }}
        onClick={togglePlay}
      >
        <canvas ref={canvasRef} className="media-player-canvas" />
        {failure && <div className="media-player-overlay is-error">Cannot play here: {failure}</div>}
        {!failure && !info && <div className="media-player-overlay">Downloading & decrypting...</div>}
        {!failure && info && audioOnly && (
          <div className="media-player-overlay">{party.media.filename}</div>
        )}
        {!failure && info && !audioOnly && !hasPicture && (
          <div className="media-player-overlay">Loading...</div>
        )}
        {status?.error && <div className="media-player-overlay is-error">{status.error}</div>}
      </div>
      <div className="media-player-controls">
        <button
          type="button"
          className="aero-btn aero-btn-xs media-player-btn"
          data-tooltip={party.playing ? "Pause for everyone" : "Play for everyone"}
          onClick={togglePlay}
        >
          {party.playing ? <PauseIcon size={11} /> : <PlayIcon size={11} />}
        </button>
        <input
          ref={seekRef}
          type="range"
          className="media-player-seek"
          min={0}
          max={Math.max(1, duration ?? 0)}
          step={500}
          value={Math.min(position, duration ?? position)}
          disabled={!info || duration === null}
          aria-label="Seek for everyone"
          data-tooltip="Seek for everyone"
          onChange={(e) => setScrubMs(Number(e.target.value))}
        />
        <span className="media-player-time mono">
          {formatTime(position)} / {formatTime(duration)}
        </span>
        {info?.has_audio && (
          <>
            <span className="watch-party-volume-icon" data-tooltip="Your volume (only for you)">
              <SpeakerIcon size={11} muted={volumePct === 0} />
            </span>
            <input
              type="range"
              className="media-player-volume"
              min={0}
              max={100}
              step={5}
              value={volumePct}
              disabled={!!audioNote}
              aria-label="Your volume"
              data-tooltip={`Volume: ${volumePct}% (only for you)`}
              onChange={(e) => setVolume(Number(e.target.value))}
            />
          </>
        )}
      </div>
      {audioNote && <div className="chat-preview-status">No sound: {audioNote}</div>}
    </div>
  );
}
