import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ClipboardEvent,
  type DragEvent,
  type KeyboardEvent,
} from "react";
import {
  deleteChatMessage,
  downloadMedia,
  editChatMessage,
  saveMediaToDownloads,
  sendChatMessage,
  uploadMedia,
} from "./ipc";
import type {
  AttachmentMetaDto,
  ChannelInfo,
  ChatMessageView,
  HotkeyBackendStatus,
} from "./types";

const SAFE_PREVIEW_IMAGE_MIMES = new Set([
  "image/png",
  "image/jpeg",
  "image/gif",
  "image/webp",
  "image/bmp",
]);

const MAX_INLINE_PREVIEW_BYTES = 10 * 1024 * 1024; // 10 MiB

/** Containers the WebView may play inline; actual codec support is probed via `canPlayType`. */
const INLINE_VIDEO_MIMES = new Set(["video/mp4", "video/webm", "video/ogg", "video/quicktime"]);

type VideoEntry =
  | { status: "loading" }
  | { status: "ready"; url: string }
  | { status: "error"; reason: string };

type PreviewEntry =
  | { status: "loading" }
  | { status: "ready"; dataUrl: string }
  | { status: "error"; reason: string };

interface LightboxImage {
  filename: string;
  mediaId: string;
  dataUrl: string;
  byteLen: number;
}

interface ChatPaneProps {
  isConnected: boolean;
  serverName: string | null;
  nickname: string;
  maxUploadBytes: number | null;
  hotkeyStatus: HotkeyBackendStatus | null;
  selectedChannel: ChannelInfo | null;
  messages: ChatMessageView[];
  hasMore: boolean;
  loadingHistory: boolean;
  error: string | null;
  onClearError: () => void;
  onReportError: (msg: string) => void;
  onLoadOlder: (channelId: number, beforeId: number) => Promise<void>;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
}

function formatTimestamp(unixMs: number): string {
  const date = new Date(unixMs);
  return date.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

function readFileAsBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result !== "string") {
        reject(new Error("failed to read file data"));
        return;
      }
      const commaIdx = reader.result.indexOf(",");
      if (commaIdx === -1) {
        reject(new Error("unexpected data URL format"));
        return;
      }
      resolve(reader.result.slice(commaIdx + 1));
    };
    reader.onerror = () => {
      reject(reader.error ?? new Error("file read failed"));
    };
    reader.readAsDataURL(file);
  });
}

function guessMimeType(file: File): string {
  if (file.type && file.type.trim().length > 0) {
    return file.type;
  }
  const lower = file.name.toLowerCase();
  if (lower.endsWith(".png")) return "image/png";
  if (lower.endsWith(".jpg") || lower.endsWith(".jpeg")) return "image/jpeg";
  if (lower.endsWith(".gif")) return "image/gif";
  if (lower.endsWith(".webp")) return "image/webp";
  if (lower.endsWith(".mp4") || lower.endsWith(".m4v")) return "video/mp4";
  if (lower.endsWith(".webm")) return "video/webm";
  if (lower.endsWith(".ogv")) return "video/ogg";
  if (lower.endsWith(".mov")) return "video/quicktime";
  if (lower.endsWith(".txt") || lower.endsWith(".log")) return "text/plain";
  if (lower.endsWith(".pdf")) return "application/pdf";
  return "application/octet-stream";
}

function isInlineVideo(att: AttachmentMetaDto): boolean {
  return INLINE_VIDEO_MIMES.has(att.mime_type.toLowerCase());
}

let probeVideoEl: HTMLVideoElement | null = null;
/** Whether this system's WebView media stack (WebView2 / WebKitGTK+GStreamer) can play `mime`. */
function canPlayVideoMime(mime: string): boolean {
  if (typeof document === "undefined") return false;
  probeVideoEl ??= document.createElement("video");
  return probeVideoEl.canPlayType(mime) !== "";
}

function base64ToBlob(dataBase64: string, mime: string): Blob {
  const binary = atob(dataBase64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return new Blob([bytes], { type: mime });
}

function isPreviewableImage(att: AttachmentMetaDto): boolean {
  return (
    SAFE_PREVIEW_IMAGE_MIMES.has(att.mime_type.toLowerCase()) &&
    att.byte_len <= MAX_INLINE_PREVIEW_BYTES
  );
}

export function ChatPane({
  isConnected,
  serverName,
  nickname,
  maxUploadBytes,
  hotkeyStatus,
  selectedChannel,
  messages,
  hasMore,
  loadingHistory,
  error,
  onClearError,
  onReportError,
  onLoadOlder,
}: ChatPaneProps) {
  const [draft, setDraft] = useState("");
  const [pendingFile, setPendingFile] = useState<File | null>(null);
  const [sending, setSending] = useState(false);
  const [dragActive, setDragActive] = useState(false);
  const [editingId, setEditingId] = useState<number | null>(null);
  const [editingBody, setEditingBody] = useState("");
  const [confirmDeleteId, setConfirmDeleteId] = useState<number | null>(null);
  const [previews, setPreviews] = useState<Record<string, PreviewEntry>>({});
  const [savedNotice, setSavedNotice] = useState<Record<string, string>>({});
  const [savingIds, setSavingIds] = useState<Record<string, boolean>>({});
  const [lightbox, setLightbox] = useState<LightboxImage | null>(null);
  const [videos, setVideos] = useState<Record<string, VideoEntry>>({});
  const videoUrlsRef = useRef<Set<string>>(new Set());

  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const listRef = useRef<HTMLDivElement | null>(null);
  const requestedPreviewsRef = useRef<Set<string>>(new Set());
  const contentRef = useRef<HTMLDivElement | null>(null);
  const prevChannelIdRef = useRef<number | null>(null);
  const prevFirstMsgIdRef = useRef<number | null>(null);
  const prevScrollHeightRef = useRef(0);
  // True while the user is viewing the newest messages; new content then keeps them there.
  const stickToBottomRef = useRef(true);

  // Fetch inline encrypted image previews once per media_id.
  useEffect(() => {
    if (!isConnected) return;
    let cancelled = false;

    for (const msg of messages) {
      const att = msg.attachment;
      if (!att || msg.deleted_at_unix_ms !== null || !isPreviewableImage(att)) {
        continue;
      }
      if (requestedPreviewsRef.current.has(att.media_id)) {
        continue;
      }
      requestedPreviewsRef.current.add(att.media_id);
      setPreviews((prev) => ({
        ...prev,
        [att.media_id]: { status: "loading" },
      }));

      void downloadMedia(att.media_id)
        .then((dto) => {
          if (cancelled) return;
          const safeMime = SAFE_PREVIEW_IMAGE_MIMES.has(dto.mime_type.toLowerCase())
            ? dto.mime_type.toLowerCase()
            : "application/octet-stream";
          const dataUrl = `data:${safeMime};base64,${dto.data_base64}`;
          setPreviews((prev) => ({
            ...prev,
            [att.media_id]: { status: "ready", dataUrl },
          }));
        })
        .catch((err: unknown) => {
          if (cancelled) return;
          setPreviews((prev) => ({
            ...prev,
            [att.media_id]: { status: "error", reason: String(err) },
          }));
        });
    }

    return () => {
      cancelled = true;
    };
  }, [isConnected, messages]);

  const handleListScroll = () => {
    const el = listRef.current;
    if (!el) return;
    stickToBottomRef.current = el.scrollHeight - el.scrollTop - el.clientHeight < 48;
  };

  // Runs before paint so the view never flashes at the wrong position:
  // - channel switch: jump to the newest message;
  // - user at the bottom: follow new messages;
  // - older history prepended while reading: keep the same messages in view.
  useLayoutEffect(() => {
    const el = listRef.current;
    if (!el) return;
    const chId = selectedChannel?.id ?? null;
    const firstId = messages.length > 0 ? messages[0].id : null;

    if (prevChannelIdRef.current !== chId) {
      prevChannelIdRef.current = chId;
      stickToBottomRef.current = true;
    } else if (
      !stickToBottomRef.current &&
      firstId !== null &&
      prevFirstMsgIdRef.current !== null &&
      firstId !== prevFirstMsgIdRef.current
    ) {
      el.scrollTop += el.scrollHeight - prevScrollHeightRef.current;
    }

    if (stickToBottomRef.current) {
      el.scrollTop = el.scrollHeight;
    }
    prevFirstMsgIdRef.current = firstId;
    prevScrollHeightRef.current = el.scrollHeight;
  }, [selectedChannel?.id, messages]);

  // Content can grow after render (image previews, videos, banners). Stay pinned to the
  // bottom when the user was there.
  useEffect(() => {
    const el = listRef.current;
    const content = contentRef.current;
    if (!el || !content || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
      if (stickToBottomRef.current) {
        el.scrollTop = el.scrollHeight;
      }
      prevScrollHeightRef.current = el.scrollHeight;
    });
    observer.observe(content);
    return () => observer.disconnect();
  }, []);

  // Reset per-channel transient edit/confirm state when disconnecting.
  useEffect(() => {
    if (!isConnected) {
      setPendingFile(null);
      setEditingId(null);
      setConfirmDeleteId(null);
      setLightbox(null);
      requestedPreviewsRef.current.clear();
      setPreviews({});
      for (const url of videoUrlsRef.current) URL.revokeObjectURL(url);
      videoUrlsRef.current.clear();
      setVideos({});
      setSavedNotice({});
    }
  }, [isConnected]);

  const stageFile = (file: File | null) => {
    if (!file) return;
    onClearError();
    if (file.size === 0) {
      onReportError("Cannot attach an empty (0-byte) file.");
      return;
    }
    if (maxUploadBytes !== null && file.size > maxUploadBytes) {
      onReportError(
        `File "${file.name}" (${formatBytes(file.size)}) exceeds server upload limit (${formatBytes(maxUploadBytes)}).`
      );
      return;
    }
    setPendingFile(file);
  };

  const handleSend = async () => {
    if (!isConnected || !selectedChannel || sending) return;
    const trimmed = draft.trim();
    if (!trimmed && !pendingFile) return;

    onClearError();
    setSending(true);
    try {
      let attachmentId: string | null = null;
      if (pendingFile) {
        const dataBase64 = await readFileAsBase64(pendingFile);
        const filename = pendingFile.name || "pasted-attachment.bin";
        const mimeType = guessMimeType(pendingFile);
        const meta = await uploadMedia({
          channel_id: selectedChannel.id,
          filename,
          mime_type: mimeType,
          data_base64: dataBase64,
        });
        attachmentId = meta.media_id;
      }

      await sendChatMessage(selectedChannel.id, draft.trimEnd(), attachmentId);
      setDraft("");
      setPendingFile(null);
      stickToBottomRef.current = true;
      if (listRef.current) {
        listRef.current.scrollTop = listRef.current.scrollHeight;
      }
    } catch (err) {
      onReportError(String(err));
    } finally {
      setSending(false);
    }
  };

  const handleComposerKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void handleSend();
    }
  };

  const handlePaste = (e: ClipboardEvent<HTMLTextAreaElement>) => {
    if (!isConnected || !selectedChannel) return;
    const files = e.clipboardData?.files;
    if (files && files.length > 0) {
      e.preventDefault();
      const pasted = files[0];
      const named =
        pasted.name && pasted.name.length > 0
          ? pasted
          : new File([pasted], "clipboard-image.png", {
              type: pasted.type || "image/png",
            });
      stageFile(named);
    }
  };

  const handleDragOver = (e: DragEvent<HTMLElement>) => {
    if (!isConnected || !selectedChannel) return;
    e.preventDefault();
    if (!dragActive) setDragActive(true);
  };

  const handleDragLeave = (e: DragEvent<HTMLElement>) => {
    if (e.currentTarget.contains(e.relatedTarget as Node | null)) return;
    setDragActive(false);
  };

  const handleDrop = (e: DragEvent<HTMLElement>) => {
    e.preventDefault();
    setDragActive(false);
    if (!isConnected || !selectedChannel) return;
    const file = e.dataTransfer?.files?.[0] ?? null;
    stageFile(file);
  };

  const handleSaveEdit = async (messageId: number) => {
    const trimmed = editingBody.trim();
    if (!trimmed) {
      onReportError("Edited message cannot be empty.");
      return;
    }
    onClearError();
    try {
      await editChatMessage(messageId, editingBody.trimEnd());
      setEditingId(null);
      setEditingBody("");
    } catch (err) {
      onReportError(String(err));
    }
  };

  const handleConfirmDelete = async (messageId: number) => {
    onClearError();
    try {
      await deleteChatMessage(messageId);
      setConfirmDeleteId(null);
    } catch (err) {
      onReportError(String(err));
    }
  };

  // Release decrypted video blobs when the pane unmounts.
  useEffect(() => {
    const urls = videoUrlsRef.current;
    return () => {
      for (const url of urls) URL.revokeObjectURL(url);
      urls.clear();
    };
  }, []);

  /** Decrypt on demand (videos can be large, so never auto-fetched) and play from a blob URL. */
  const handleLoadVideo = async (att: AttachmentMetaDto) => {
    const current = videos[att.media_id];
    if (current?.status === "loading" || current?.status === "ready") return;
    setVideos((prev) => ({ ...prev, [att.media_id]: { status: "loading" } }));
    try {
      const dto = await downloadMedia(att.media_id);
      const mime = dto.mime_type.toLowerCase();
      if (!INLINE_VIDEO_MIMES.has(mime)) {
        throw new Error(`unsupported video type ${dto.mime_type}`);
      }
      const url = URL.createObjectURL(base64ToBlob(dto.data_base64, mime));
      videoUrlsRef.current.add(url);
      setVideos((prev) => ({ ...prev, [att.media_id]: { status: "ready", url } }));
    } catch (err) {
      setVideos((prev) => ({
        ...prev,
        [att.media_id]: { status: "error", reason: String(err) },
      }));
    }
  };

  const markVideoUnplayable = (mediaId: string) => {
    setVideos((prev) => {
      const entry = prev[mediaId];
      if (entry?.status === "ready") {
        URL.revokeObjectURL(entry.url);
        videoUrlsRef.current.delete(entry.url);
      }
      return {
        ...prev,
        [mediaId]: {
          status: "error",
          reason: "This video's codec cannot be played here. Use Save to open it externally.",
        },
      };
    });
  };

  const handleSaveAttachment = async (mediaId: string) => {
    onClearError();
    setSavingIds((prev) => ({ ...prev, [mediaId]: true }));
    try {
      const info = await saveMediaToDownloads(mediaId);
      setSavedNotice((prev) => ({ ...prev, [mediaId]: info.path }));
    } catch (err) {
      onReportError(String(err));
    } finally {
      setSavingIds((prev) => ({ ...prev, [mediaId]: false }));
    }
  };

  return (
    <section
      className="chat-pane"
      onDragEnter={handleDragOver}
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
    >
      <div className="aero-section-header chat-header">
        <span>
          {selectedChannel
            ? `[Voice & Text] #${selectedChannel.name}`
            : "Mumina Encrypted Chat & Voice"}
        </span>
        {isConnected && maxUploadBytes !== null && (
          <span className="chat-header-meta">
            AEAD at rest | Max upload: {formatBytes(maxUploadBytes)}
          </span>
        )}
      </div>

      <div className="chat-messages" ref={listRef} onScroll={handleListScroll}>
        <div ref={contentRef}>
          {error && (
            <div className="chat-error-banner">
              <span>{error}</span>
              <button
                type="button"
                className="aero-btn aero-btn-xs"
                onClick={onClearError}
              >
                Dismiss
              </button>
            </div>
          )}

          {!isConnected && (
            <>
              <div className="chat-msg">
                <div className="chat-msg-head">
                  <span className="chat-author">System</span>
                  <span className="chat-time">Encrypted Chat & Media Ready</span>
                </div>
                <div className="chat-body">
                  Click <strong>Connect...</strong> to authenticate over QUIC (TLS 1.3 +
                  TOFU pinning), join voice channels, and exchange encrypted messages and
                  files.
                </div>
              </div>
              {hotkeyStatus?.kind === "fallback_window_focus" && (
                <div className="chat-msg">
                  <div className="chat-msg-head">
                    <span className="chat-author">Hotkey Status</span>
                  </div>
                  <div className="chat-body">{hotkeyStatus.reason}</div>
                </div>
              )}
            </>
          )}

          {isConnected && selectedChannel && (
            <>
              {hasMore && messages.length > 0 && (
                <div className="chat-history-bar">
                  <button
                    type="button"
                    className="aero-btn aero-btn-xs"
                    disabled={loadingHistory}
                    onClick={() =>
                      void onLoadOlder(selectedChannel.id, messages[0].id)
                    }
                  >
                    {loadingHistory ? "Loading history..." : "Load older messages"}
                  </button>
                </div>
              )}

              {messages.length === 0 && !loadingHistory && (
                <div className="chat-msg">
                  <div className="chat-msg-head">
                    <span className="chat-author">#{selectedChannel.name}</span>
                    <span className="chat-time">{serverName ?? "Server"}</span>
                  </div>
                  <div className="chat-body">
                    No messages yet. Connected as <strong>{nickname}</strong> — drop a
                    file, paste an image, or type a message below.
                  </div>
                </div>
              )}

              {messages.map((msg) => {
                const deleted = msg.deleted_at_unix_ms !== null;
                const isEditing = editingId === msg.id;
                const att = msg.attachment;
                const preview = att ? previews[att.media_id] : undefined;
                const savedPath = att ? savedNotice[att.media_id] : undefined;
                const isSaving = att ? Boolean(savingIds[att.media_id]) : false;

                return (
                  <div
                    key={msg.id}
                    className={`chat-msg ${deleted ? "is-deleted" : ""}`}
                  >
                    <div className="chat-msg-head">
                      <span
                        className="chat-author"
                        title={`Fingerprint: ${msg.sender_pubkey_fingerprint}`}
                      >
                        {msg.sender_nickname}
                        {msg.is_own ? " (you)" : ""}
                      </span>
                      <span className="chat-time">
                        {formatTimestamp(msg.created_at_unix_ms)}
                        {msg.edited_at_unix_ms !== null && !deleted ? " (edited)" : ""}
                      </span>

                      {msg.is_own && !deleted && !isEditing && (
                        <span className="chat-msg-actions">
                          <button
                            type="button"
                            className="aero-link-btn"
                            onClick={() => {
                              setEditingId(msg.id);
                              setEditingBody(msg.body);
                              setConfirmDeleteId(null);
                            }}
                          >
                            Edit
                          </button>
                          {confirmDeleteId === msg.id ? (
                            <>
                              <span className="chat-confirm-label">Delete?</span>
                              <button
                                type="button"
                                className="aero-link-btn is-danger"
                                onClick={() => void handleConfirmDelete(msg.id)}
                              >
                                Yes
                              </button>
                              <button
                                type="button"
                                className="aero-link-btn"
                                onClick={() => setConfirmDeleteId(null)}
                              >
                                No
                              </button>
                            </>
                          ) : (
                            <button
                              type="button"
                              className="aero-link-btn is-danger"
                              onClick={() => setConfirmDeleteId(msg.id)}
                            >
                              Delete
                            </button>
                          )}
                        </span>
                      )}
                    </div>

                    {deleted ? (
                      <div className="chat-body-deleted">[message deleted]</div>
                    ) : isEditing ? (
                      <div className="chat-edit-box">
                        <textarea
                          className="aero-input chat-edit-input"
                          rows={2}
                          value={editingBody}
                          onChange={(e) => setEditingBody(e.target.value)}
                        />
                        <div className="chat-edit-actions">
                          <button
                            type="button"
                            className="aero-btn aero-btn-xs aero-btn-primary"
                            onClick={() => void handleSaveEdit(msg.id)}
                          >
                            Save
                          </button>
                          <button
                            type="button"
                            className="aero-btn aero-btn-xs"
                            onClick={() => {
                              setEditingId(null);
                              setEditingBody("");
                            }}
                          >
                            Cancel
                          </button>
                        </div>
                      </div>
                    ) : (
                      <>
                        {msg.body.length > 0 && (
                          <div className="chat-body">{msg.body}</div>
                        )}

                        {att && (
                          <div className="chat-attachment">
                            {isPreviewableImage(att) &&
                              preview?.status === "ready" && (
                                <button
                                  type="button"
                                  className="chat-image-btn"
                                  title="Click to enlarge image"
                                  onClick={() =>
                                    setLightbox({
                                      filename: att.filename,
                                      mediaId: att.media_id,
                                      dataUrl: preview.dataUrl,
                                      byteLen: att.byte_len,
                                    })
                                  }
                                >
                                  <img
                                    src={preview.dataUrl}
                                    alt={att.filename}
                                    className="chat-image-thumb"
                                  />
                                </button>
                              )}

                            {isInlineVideo(att) &&
                              canPlayVideoMime(att.mime_type.toLowerCase()) && (() => {
                                const video = videos[att.media_id];
                                if (video?.status === "ready") {
                                  return (
                                    <video
                                      className="chat-video"
                                      src={video.url}
                                      controls
                                      preload="metadata"
                                      onError={() => markVideoUnplayable(att.media_id)}
                                    />
                                  );
                                }
                                if (video?.status === "error") {
                                  return (
                                    <div className="chat-preview-status">{video.reason}</div>
                                  );
                                }
                                return (
                                  <button
                                    type="button"
                                    className="aero-btn chat-video-load"
                                    disabled={video?.status === "loading"}
                                    onClick={() => void handleLoadVideo(att)}
                                  >
                                    {video?.status === "loading"
                                      ? "Decrypting video..."
                                      : `Play Video (${formatBytes(att.byte_len)})`}
                                  </button>
                                );
                              })()}

                            {isInlineVideo(att) &&
                              !canPlayVideoMime(att.mime_type.toLowerCase()) && (
                                <div className="chat-preview-status">
                                  This system has no player for {att.mime_type}. Use Save to open
                                  it externally.
                                </div>
                              )}

                            {isPreviewableImage(att) &&
                              preview?.status === "loading" && (
                                <div className="chat-preview-status">
                                  Decrypting image preview...
                                </div>
                              )}

                            <div className="chat-attachment-card">
                              <span className="chat-attachment-tag mono">
                                {isPreviewableImage(att)
                                  ? "[IMG]"
                                  : isInlineVideo(att)
                                  ? "[VID]"
                                  : "[FILE]"}
                              </span>
                              <div className="chat-attachment-meta">
                                <div className="chat-attachment-name">
                                  {att.filename}
                                </div>
                                <div className="chat-attachment-sub mono">
                                  {formatBytes(att.byte_len)} | {att.mime_type}
                                </div>
                                {savedPath && (
                                  <div className="chat-attachment-saved">
                                    Saved: {savedPath}
                                  </div>
                                )}
                              </div>
                              <button
                                type="button"
                                className="aero-btn aero-btn-xs"
                                disabled={isSaving}
                                onClick={() =>
                                  void handleSaveAttachment(att.media_id)
                                }
                              >
                                {isSaving ? "Saving..." : "Save"}
                              </button>
                            </div>
                          </div>
                        )}
                      </>
                    )}
                  </div>
                );
              })}
            </>
          )}
        </div>
      </div>

      {dragActive && (
        <div className="chat-drop-overlay">
          <div className="chat-drop-box">
            Drop file to attach (encrypted with XChaCha20-Poly1305)
          </div>
        </div>
      )}

      {pendingFile && (
        <div className="chat-staged-bar">
          <span className="mono">[ATTACH]</span>
          <span className="chat-staged-name">{pendingFile.name}</span>
          <span className="chat-time">({formatBytes(pendingFile.size)})</span>
          <button
            type="button"
            className="aero-btn aero-btn-xs"
            onClick={() => setPendingFile(null)}
            disabled={sending}
          >
            X
          </button>
        </div>
      )}

      <form
        className="chat-composer"
        onSubmit={(e) => {
          e.preventDefault();
          void handleSend();
        }}
      >
        <input
          ref={fileInputRef}
          type="file"
          style={{ display: "none" }}
          onChange={(e) => {
            const file = e.target.files?.[0] ?? null;
            stageFile(file);
            e.target.value = "";
          }}
        />
        <button
          type="button"
          className="aero-btn"
          disabled={!isConnected || !selectedChannel || sending}
          onClick={() => fileInputRef.current?.click()}
          title="Attach a file, image, or video (or drag & drop / paste image)"
        >
          Attach...
        </button>
        <textarea
          className="aero-input chat-composer-input"
          rows={2}
          disabled={!isConnected || !selectedChannel || sending}
          placeholder={
            isConnected && selectedChannel
              ? `Message #${selectedChannel.name} (Enter to send, Shift+Enter for newline, paste/drop files)...`
              : "Connect to a server to send encrypted messages and files..."
          }
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={handleComposerKeyDown}
          onPaste={handlePaste}
        />
        <button
          type="submit"
          className="aero-btn aero-btn-primary"
          disabled={
            !isConnected ||
            !selectedChannel ||
            sending ||
            (!draft.trim() && !pendingFile)
          }
        >
          {sending ? "Sending..." : "Send"}
        </button>
      </form>

      {lightbox && (
        <div
          className="modal-backdrop"
          onClick={() => setLightbox(null)}
        >
          <div
            className="aero-dialog aero-dialog-lightbox"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="aero-dialog-titlebar">
              <span>
                {lightbox.filename} ({formatBytes(lightbox.byteLen)})
              </span>
              <button
                type="button"
                className="aero-btn aero-btn-xs"
                onClick={() => setLightbox(null)}
              >
                Close
              </button>
            </div>
            <div className="lightbox-body">
              <img
                src={lightbox.dataUrl}
                alt={lightbox.filename}
                className="lightbox-image"
              />
            </div>
            <div className="aero-dialog-footer">
              <span className="chat-time mono">{lightbox.mediaId}</span>
              <button
                type="button"
                className="aero-btn aero-btn-primary"
                onClick={() => void handleSaveAttachment(lightbox.mediaId)}
              >
                Save to Downloads
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
