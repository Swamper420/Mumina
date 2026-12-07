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
  AttachIcon,
  BrandIcon,
  CloseIcon,
  ConnectIcon,
  DownloadIcon,
  FileIcon,
  ImageIcon,
  LockIcon,
  PlayIcon,
  SendIcon,
  SettingsIcon,
  VideoFileIcon,
} from "./Icons";
import { ChatVideo, CollapseButton, isPlayableMedia } from "./ChatVideo";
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
  onOpenConnect?: () => void;
  onOpenSettings?: () => void;
  /** Fingerprints of online bots (their messages get a BOT tag). */
  botFingerprints?: ReadonlySet<string>;
  /** Start a watch party with an attachment; absent when not in a voice channel. */
  onWatchTogether?: (mediaId: string) => void;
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
  if (lower.endsWith(".mkv")) return "video/x-matroska";
  if (lower.endsWith(".avi")) return "video/x-msvideo";
  if (lower.endsWith(".ts")) return "video/mp2t";
  if (lower.endsWith(".mp3")) return "audio/mpeg";
  if (lower.endsWith(".m4a")) return "audio/mp4";
  if (lower.endsWith(".ogg") || lower.endsWith(".oga")) return "audio/ogg";
  if (lower.endsWith(".opus")) return "audio/opus";
  if (lower.endsWith(".wav")) return "audio/wav";
  if (lower.endsWith(".flac")) return "audio/flac";
  if (lower.endsWith(".txt") || lower.endsWith(".log")) return "text/plain";
  if (lower.endsWith(".pdf")) return "application/pdf";
  return "application/octet-stream";
}

function isPreviewableImage(att: AttachmentMetaDto): boolean {
  return (
    SAFE_PREVIEW_IMAGE_MIMES.has(att.mime_type.toLowerCase()) &&
    att.byte_len <= MAX_INLINE_PREVIEW_BYTES
  );
}

/** Images the user collapsed, kept for the app session (survives channel switches). */
const collapsedImageIds = new Set<string>();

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
  onOpenConnect,
  onOpenSettings,
  botFingerprints,
  onWatchTogether,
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
  const [collapsedImages, setCollapsedImages] = useState<ReadonlySet<string>>(
    () => new Set(collapsedImageIds)
  );
  const toggleImageCollapsed = (mediaId: string) => {
    if (collapsedImageIds.has(mediaId)) collapsedImageIds.delete(mediaId);
    else collapsedImageIds.add(mediaId);
    setCollapsedImages(new Set(collapsedImageIds));
  };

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

  // Close lightbox with Escape.
  useEffect(() => {
    if (!lightbox) return;
    const onKeyDown = (e: globalThis.KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        setLightbox(null);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [lightbox]);

  return (
    <section
      className="chat-pane"
      onDragEnter={handleDragOver}
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
    >
      <div className="aero-section-header chat-header">
        <span className="aero-section-header-title">
          <span>
            {selectedChannel
              ? `#${selectedChannel.name}`
              : "Mumina Encrypted Chat & Voice"}
          </span>
          {selectedChannel?.description && (
            <span
              className="chat-header-desc"
              data-tooltip={selectedChannel.description}
            >
              — {selectedChannel.description}
            </span>
          )}
        </span>
        {isConnected && maxUploadBytes !== null && (
          <span
            className="chat-header-meta"
            data-tooltip-title="Server-Side Encryption at Rest"
            data-tooltip={`Messages and media chunks are encrypted with XChaCha20-Poly1305 AEAD in transit (TLS 1.3) and at rest.\nMaximum attachment size: ${formatBytes(maxUploadBytes)}`}
          >
            <LockIcon size={11} />
            <span>AEAD · Max {formatBytes(maxUploadBytes)}</span>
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
                data-tooltip="Dismiss error banner"
                onClick={onClearError}
              >
                Dismiss
              </button>
            </div>
          )}

          {!isConnected && (
            <div className="chat-welcome-card">
              <BrandIcon size={40} />
              <div className="chat-welcome-title">Mumina</div>
              <div className="chat-welcome-tagline">Rustingly fast voicecoms.</div>
              <div className="chat-welcome-sub">
                Voice, chat and screen sharing for you and your friends.
              </div>
              <div className="chat-welcome-actions">
                {onOpenConnect && (
                  <button
                    type="button"
                    className="aero-btn aero-btn-primary"
                    onClick={onOpenConnect}
                  >
                    <ConnectIcon size={13} />
                    <span>Connect</span>
                  </button>
                )}
                {onOpenSettings && (
                  <button
                    type="button"
                    className="aero-btn"
                    data-tooltip="Microphone, speakers and push-to-talk"
                    onClick={onOpenSettings}
                  >
                    <SettingsIcon size={13} />
                    <span>Settings</span>
                  </button>
                )}
              </div>
              {hotkeyStatus?.kind === "fallback_window_focus" && (
                <div className="vad-helper-note" style={{ marginTop: 10 }}>
                  <strong>Hotkey Status:</strong> {hotkeyStatus.reason}
                </div>
              )}
            </div>
          )}

          {isConnected && selectedChannel && (
            <>
              {hasMore && messages.length > 0 && (
                <div className="chat-history-bar">
                  <button
                    type="button"
                    className="aero-btn aero-btn-xs"
                    disabled={loadingHistory}
                    data-tooltip="Fetch older encrypted messages from channel history"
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

                const isBot = Boolean(
                  botFingerprints?.has(msg.sender_pubkey_fingerprint)
                );

                return (
                  <div
                    key={msg.id}
                    className={`chat-msg ${deleted ? "is-deleted" : ""} ${
                      isBot ? "is-bot" : ""
                    }`}
                  >
                    <div className="chat-msg-head">
                      <span
                        className={`chat-author ${msg.is_own ? "is-own" : ""}`}
                        data-tooltip-title={msg.sender_nickname}
                        data-tooltip={`Ed25519 Fingerprint:\n${msg.sender_pubkey_fingerprint}`}
                      >
                        {msg.sender_nickname}
                        {msg.is_own ? " (you)" : ""}
                      </span>
                      {isBot && (
                        <span className="peer-tag is-bot mono" data-tooltip="Sent by a bot">
                          BOT
                        </span>
                      )}
                      <span
                        className="chat-time"
                        data-tooltip={
                          msg.edited_at_unix_ms !== null && !deleted
                            ? `Sent: ${new Date(msg.created_at_unix_ms).toLocaleString()}\nEdited: ${new Date(
                                msg.edited_at_unix_ms
                              ).toLocaleString()}`
                            : `Sent: ${new Date(msg.created_at_unix_ms).toLocaleString()}`
                        }
                      >
                        {formatTimestamp(msg.created_at_unix_ms)}
                        {msg.edited_at_unix_ms !== null && !deleted ? " (edited)" : ""}
                      </span>

                      {msg.is_own && !deleted && !isEditing && (
                        <span className="chat-msg-actions">
                          <button
                            type="button"
                            className="aero-link-btn"
                            data-tooltip="Edit this message"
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
                                data-tooltip="Permanently delete this message"
                                onClick={() => void handleConfirmDelete(msg.id)}
                              >
                                Yes
                              </button>
                              <button
                                type="button"
                                className="aero-link-btn"
                                data-tooltip="Cancel deletion"
                                onClick={() => setConfirmDeleteId(null)}
                              >
                                No
                              </button>
                            </>
                          ) : (
                            <button
                              type="button"
                              className="aero-link-btn is-danger"
                              data-tooltip="Delete this message"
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
                          onKeyDown={(e) => {
                            if (e.key === "Escape") {
                              e.preventDefault();
                              setEditingId(null);
                              setEditingBody("");
                            } else if (e.key === "Enter" && !e.shiftKey) {
                              e.preventDefault();
                              void handleSaveEdit(msg.id);
                            }
                          }}
                        />
                        <div className="chat-edit-actions">
                          <button
                            type="button"
                            className="aero-btn aero-btn-xs aero-btn-primary"
                            data-tooltip="Save edited message (Enter)"
                            onClick={() => void handleSaveEdit(msg.id)}
                          >
                            Save
                          </button>
                          <button
                            type="button"
                            className="aero-btn aero-btn-xs"
                            data-tooltip="Discard edits (Esc)"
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
                              preview?.status === "ready" &&
                              (collapsedImages.has(att.media_id) ? (
                                <button
                                  type="button"
                                  className="aero-btn chat-video-load"
                                  data-tooltip="Show the image preview again"
                                  onClick={() => toggleImageCollapsed(att.media_id)}
                                >
                                  <ImageIcon size={11} />
                                  {`Show image (${formatBytes(att.byte_len)})`}
                                </button>
                              ) : (
                                <div className="chat-media-frame">
                                  <button
                                    type="button"
                                    className="chat-image-btn"
                                    data-tooltip="Click to view full-size image in lightbox"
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
                                  <CollapseButton
                                    what="image"
                                    onClick={() => toggleImageCollapsed(att.media_id)}
                                  />
                                </div>
                              ))}

                            {isPlayableMedia(att) && <ChatVideo att={att} />}

                            {isPreviewableImage(att) &&
                              preview?.status === "loading" && (
                                <div className="chat-preview-status">
                                  Decrypting image preview...
                                </div>
                              )}

                            <div className="chat-attachment-card">
                              <span
                                className="chat-attachment-tag"
                                data-tooltip={att.mime_type}
                              >
                                {isPreviewableImage(att) ? (
                                  <ImageIcon size={13} />
                                ) : isPlayableMedia(att) ? (
                                  <VideoFileIcon size={13} />
                                ) : (
                                  <FileIcon size={13} />
                                )}
                              </span>
                              <div className="chat-attachment-meta">
                                <div
                                  className="chat-attachment-name"
                                  data-tooltip={att.filename}
                                >
                                  {att.filename}
                                </div>
                                <div className="chat-attachment-sub mono">
                                  {formatBytes(att.byte_len)} · {att.mime_type}
                                </div>
                                {savedPath && (
                                  <div className="chat-attachment-saved">
                                    Saved: {savedPath}
                                  </div>
                                )}
                              </div>
                              {onWatchTogether && isPlayableMedia(att) && (
                                <button
                                  type="button"
                                  className="aero-btn aero-btn-xs"
                                  data-tooltip="Start a watch party: everyone in your voice channel plays this at the same time"
                                  onClick={() => onWatchTogether(att.media_id)}
                                >
                                  <PlayIcon size={11} />
                                  <span>Watch together</span>
                                </button>
                              )}
                              <button
                                type="button"
                                className="aero-btn aero-btn-xs"
                                disabled={isSaving}
                                data-tooltip="Decrypt and save attachment to your Downloads folder"
                                onClick={() =>
                                  void handleSaveAttachment(att.media_id)
                                }
                              >
                                <DownloadIcon size={11} />
                                <span>{isSaving ? "Saving..." : "Save"}</span>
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
          <AttachIcon size={13} />
          <span className="chat-staged-name" data-tooltip={pendingFile.name}>
            {pendingFile.name}
          </span>
          <span className="chat-time">({formatBytes(pendingFile.size)})</span>
          <button
            type="button"
            className="aero-btn aero-btn-xs aero-btn-icon"
            aria-label="Remove staged attachment"
            data-tooltip="Remove staged attachment"
            onClick={() => setPendingFile(null)}
            disabled={sending}
          >
            <CloseIcon size={10} />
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
          data-tooltip={
            !isConnected
              ? "Connect to a server to attach encrypted files"
              : "Attach a file, image, or video (or drag & drop / paste into chat)"
          }
        >
          <AttachIcon size={13} />
          <span>Attach...</span>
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
          data-tooltip={
            !isConnected
              ? "Connect to a server to send messages"
              : !draft.trim() && !pendingFile
              ? "Type a message or attach a file first"
              : "Send encrypted message (Enter)"
          }
        >
          <SendIcon size={13} />
          <span>{sending ? "Sending..." : "Send"}</span>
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
                className="aero-btn aero-dialog-close"
                aria-label="Close"
                data-tooltip="Close image preview (Esc)"
                onClick={() => setLightbox(null)}
              >
                <CloseIcon size={10} />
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
              <span className="chat-time mono" data-tooltip="Encrypted media ID">
                {lightbox.mediaId}
              </span>
              <button
                type="button"
                className="aero-btn aero-btn-primary"
                data-tooltip="Decrypt and save this image to your Downloads folder"
                onClick={() => void handleSaveAttachment(lightbox.mediaId)}
              >
                <DownloadIcon size={12} />
                <span>Save to Downloads</span>
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
