import { useEffect, useState } from "react";
import { PlayIcon } from "./Icons";
import { downloadMedia, getMediaPlaybackSupport } from "./ipc";
import type { AttachmentMetaDto, MediaPlaybackSupport } from "./types";
import { MediaPlayer } from "./video/MediaPlayer";

/** Attachment types offered inline playback. Natively played via bundled FFmpeg. */
const PLAYABLE_MIMES = new Set([
  "video/mp4",
  "video/webm",
  "video/ogg",
  "video/quicktime",
  "video/x-matroska",
  "video/x-msvideo",
  "video/avi",
  "video/mp2t",
  "video/mpeg",
  "video/x-flv",
  "audio/mpeg",
  "audio/mp4",
  "audio/aac",
  "audio/ogg",
  "audio/opus",
  "audio/webm",
  "audio/wav",
  "audio/x-wav",
  "audio/flac",
  "audio/x-flac",
  "audio/aiff",
  "audio/x-aiff",
]);

export function isPlayableMedia(att: AttachmentMetaDto): boolean {
  return PLAYABLE_MIMES.has(att.mime_type.toLowerCase());
}

let probeVideoEl: HTMLVideoElement | null = null;
/** Whether the WebView's own media stack (GStreamer / Media Foundation) claims support. */
function webviewCanPlay(mime: string): boolean {
  if (typeof document === "undefined") return false;
  probeVideoEl ??= document.createElement("video");
  return probeVideoEl.canPlayType(mime) !== "";
}

function base64ToBlob(dataBase64: string, mime: string): Blob {
  const binary = atob(dataBase64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
  return new Blob([bytes], { type: mime });
}

function formatBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}

type Mode =
  | { kind: "idle" }
  | { kind: "native" }
  | { kind: "webview-loading" }
  | { kind: "webview"; url: string }
  | { kind: "error"; reason: string };

/** Small corner button that folds an open image or player back into one line. */
export function CollapseButton({ what, onClick }: { what: string; onClick: () => void }) {
  return (
    <button
      type="button"
      className="aero-btn aero-btn-xs chat-media-collapse"
      data-tooltip={`Collapse this ${what}`}
      aria-label={`Collapse ${what}`}
      onClick={onClick}
    >
      Collapse
    </button>
  );
}

/**
 * Inline playback for a chat video/audio attachment. Videos are large, so nothing is fetched
 * until the user presses Play. The native player (bundled FFmpeg) is preferred because it does
 * not depend on OS codecs; the WebView `<video>` element is only a fallback for builds where
 * FFmpeg could not be loaded.
 */
export function ChatVideo({ att }: { att: AttachmentMetaDto }) {
  const [support, setSupport] = useState<MediaPlaybackSupport | null>(null);
  const [mode, setMode] = useState<Mode>({ kind: "idle" });
  const mime = att.mime_type.toLowerCase();
  const isAudio = mime.startsWith("audio/");

  useEffect(() => {
    let cancelled = false;
    void getMediaPlaybackSupport().then((s) => {
      if (!cancelled) setSupport(s);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  // Release a decrypted WebView blob when it is replaced or the message unmounts.
  useEffect(() => {
    if (mode.kind !== "webview") return;
    const url = mode.url;
    return () => URL.revokeObjectURL(url);
  }, [mode]);

  const canWebview = webviewCanPlay(mime);

  const playInWebview = async () => {
    setMode({ kind: "webview-loading" });
    try {
      const dto = await downloadMedia(att.media_id);
      setMode({ kind: "webview", url: URL.createObjectURL(base64ToBlob(dto.data_base64, mime)) });
    } catch (err) {
      setMode({ kind: "error", reason: String(err) });
    }
  };

  const start = () => {
    if (support?.available) setMode({ kind: "native" });
    else if (canWebview) void playInWebview();
    else
      setMode({
        kind: "error",
        reason: `No video player available (${support?.error ?? "FFmpeg not loaded"}).`,
      });
  };

  /** Stop playback and fold the player back into its Play button. */
  const collapse = () => setMode({ kind: "idle" });

  switch (mode.kind) {
    case "native":
      return (
        <div className="chat-media-frame is-wide">
          <MediaPlayer
            mediaId={att.media_id}
            filename={att.filename}
            onFailed={(reason) => setMode({ kind: "error", reason })}
          />
          <CollapseButton what={isAudio ? "player" : "video"} onClick={collapse} />
        </div>
      );
    case "webview":
      return (
        <div className="chat-media-frame is-wide">
          {isAudio ? (
            <audio className="chat-audio" src={mode.url} controls autoPlay />
          ) : (
            <video
              className="chat-video"
              src={mode.url}
              controls
              autoPlay
              preload="metadata"
              onError={() =>
                setMode({
                  kind: "error",
                  reason: "This system cannot decode this video.",
                })
              }
            />
          )}
          <CollapseButton what={isAudio ? "player" : "video"} onClick={collapse} />
        </div>
      );
    case "error":
      return (
        <div className="chat-preview-status">
          {mode.reason} Use Save to open it in another player.
        </div>
      );
    default:
      return (
        <button
          type="button"
          className="aero-btn chat-video-load"
          disabled={support === null || mode.kind === "webview-loading"}
          data-tooltip="Decrypt in memory and play here"
          onClick={start}
        >
          <PlayIcon size={11} />
          {mode.kind === "webview-loading"
            ? "Decrypting..."
            : `Play ${isAudio ? "audio" : "video"} (${formatBytes(att.byte_len)})`}
        </button>
      );
  }
}
