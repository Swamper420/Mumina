import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type DragEvent,
  type KeyboardEvent,
} from "react";
import {
  AttachIcon,
  BrandIcon,
  ChevronDownIcon,
  ChevronUpIcon,
  CloseIcon,
  ConnectIcon,
  DownloadIcon,
  FileIcon,
  ImageIcon,
  LockIcon,
  PlayIcon,
  SearchIcon,
  SendIcon,
  SettingsIcon,
  VideoFileIcon,
  WarnIcon,
} from "./Icons";
import { ChatVideo, CollapseButton, isPlayableMedia } from "./ChatVideo";
import {
  fuzzySearchMessages,
  splitHighlightSegments,
  type FuzzyMessageMatch,
  type TextRange,
} from "./fuzzySearch";
import {
  checkMediaCompatibility,
  deleteChatMessage,
  downloadMedia,
  editChatMessage,
  inspectLocalFile,
  isTauriRuntime,
  pickAttachmentFile,
  readClipboardAttachment,
  saveMediaToDownloads,
  sendChatMessage,
  uploadMedia,
  uploadMediaFile,
} from "./ipc";
import type {
  AttachmentMetaDto,
  ChannelInfo,
  ChatMessageView,
  DrawGameSummary,
  HotkeyBackendStatus,
} from "./types";
import { DrawInviteCard } from "./draw/DrawInviteCard";
import { inviteDisplayText, parseInviteGameId } from "./draw/invite";
import { SketchIcon } from "./draw/toolIcons";

const SAFE_PREVIEW_IMAGE_MIMES = new Set([
  "image/png",
  "image/jpeg",
  "image/gif",
  "image/webp",
  "image/bmp",
]);

const PLAYABLE_MEDIA_MIMES = new Set([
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

const MAX_INLINE_PREVIEW_BYTES = 10 * 1024 * 1024; // 10 MiB

type PreviewEntry =
  | { status: "loading" }
  | { status: "ready"; dataUrl: string }
  | { status: "error"; reason: string };

type StagedAttachment =
  | {
      kind: "file";
      file: File;
      filename: string;
      mimeType: string;
      byteLen: number;
      warning: string | null;
    }
  | {
      kind: "path";
      path: string;
      filename: string;
      mimeType: string;
      byteLen: number;
      warning: string | null;
    }
  | {
      kind: "base64";
      dataBase64: string;
      filename: string;
      mimeType: string;
      byteLen: number;
      warning: string | null;
    };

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
  onLoadAllHistory?: (channelId: number, oldestLoadedId: number | null) => Promise<void>;
  onOpenConnect?: () => void;
  onOpenSettings?: () => void;
  /** Fingerprints of online bots (their messages get a BOT tag). */
  botFingerprints?: ReadonlySet<string>;
  /** Start a watch party with an attachment; absent when not in a voice channel. */
  onWatchTogether?: (mediaId: string) => void;
  /** Open Draw & Guess games (by channel). */
  drawGames?: DrawGameSummary[];
  /** Channel of the Draw & Guess game we play in. */
  myDrawGameChannelId?: number | null;
  /** Open, join or start the Draw & Guess game of a channel (opens the game window). */
  onOpenDrawGame?: (channelId: number) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
}

function base64DecodedLength(b64: string): number {
  const len = b64.length;
  if (len === 0) return 0;
  let pad = 0;
  if (b64.endsWith("==")) pad = 2;
  else if (b64.endsWith("=")) pad = 1;
  return Math.max(0, Math.floor((len * 3) / 4) - pad);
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
  if (lower.endsWith(".bmp")) return "image/bmp";
  if (lower.endsWith(".heic")) return "image/heic";
  if (lower.endsWith(".heif")) return "image/heif";
  if (lower.endsWith(".avif")) return "image/avif";
  if (lower.endsWith(".tif") || lower.endsWith(".tiff")) return "image/tiff";
  if (lower.endsWith(".svg")) return "image/svg+xml";
  if (lower.endsWith(".ico")) return "image/x-icon";
  if (lower.endsWith(".jxl")) return "image/jxl";
  if (lower.endsWith(".psd")) return "image/vnd.adobe.photoshop";
  if (lower.endsWith(".mp4") || lower.endsWith(".m4v")) return "video/mp4";
  if (lower.endsWith(".webm")) return "video/webm";
  if (lower.endsWith(".ogv")) return "video/ogg";
  if (lower.endsWith(".mov")) return "video/quicktime";
  if (lower.endsWith(".mkv")) return "video/x-matroska";
  if (lower.endsWith(".avi")) return "video/x-msvideo";
  if (lower.endsWith(".flv")) return "video/x-flv";
  if (lower.endsWith(".ts") || lower.endsWith(".m2ts") || lower.endsWith(".mts")) return "video/mp2t";
  if (lower.endsWith(".mpg") || lower.endsWith(".mpeg")) return "video/mpeg";
  if (lower.endsWith(".wmv")) return "video/x-ms-wmv";
  if (lower.endsWith(".asf")) return "video/x-ms-asf";
  if (lower.endsWith(".3gp")) return "video/3gpp";
  if (lower.endsWith(".3g2")) return "video/3gpp2";
  if (lower.endsWith(".vob")) return "video/x-ms-vob";
  if (lower.endsWith(".mp3")) return "audio/mpeg";
  if (lower.endsWith(".m4a")) return "audio/mp4";
  if (lower.endsWith(".aac")) return "audio/aac";
  if (lower.endsWith(".aif") || lower.endsWith(".aiff")) return "audio/aiff";
  if (lower.endsWith(".ogg") || lower.endsWith(".oga")) return "audio/ogg";
  if (lower.endsWith(".opus")) return "audio/opus";
  if (lower.endsWith(".wav")) return "audio/wav";
  if (lower.endsWith(".flac")) return "audio/flac";
  if (lower.endsWith(".wma")) return "audio/x-ms-wma";
  if (lower.endsWith(".mid") || lower.endsWith(".midi")) return "audio/midi";
  if (lower.endsWith(".txt") || lower.endsWith(".log")) return "text/plain";
  if (lower.endsWith(".pdf")) return "application/pdf";
  return "application/octet-stream";
}

function localCompatibilityFallback(
  filename: string,
  mimeType: string,
  byteLen: number
): string | null {
  const mime = mimeType.trim().toLowerCase();
  const ext = filename.includes(".")
    ? filename.slice(filename.lastIndexOf(".") + 1).toLowerCase()
    : "";
  const unsupportedImageExts = new Set([
    "heic",
    "heif",
    "avif",
    "tif",
    "tiff",
    "svg",
    "ico",
    "jxl",
    "psd",
    "raw",
    "dng",
    "cr2",
    "nef",
    "arw",
    "tga",
    "exr",
    "hdr",
  ]);
  if (mime.startsWith("image/") || unsupportedImageExts.has(ext)) {
    if (!SAFE_PREVIEW_IMAGE_MIMES.has(mime)) {
      return `Incompatible image file type "${filename}" (${mime || `.${ext}`}): cannot be previewed inline. Supported images: PNG, JPG, GIF, WebP, BMP. You can still send it as a downloadable file.`;
    }
    if (byteLen > MAX_INLINE_PREVIEW_BYTES) {
      return `Image "${filename}" exceeds the 10 MiB inline preview limit and will be sent as a downloadable file.`;
    }
    return null;
  }
  const unsupportedAvExts = new Set([
    "wmv",
    "wma",
    "asf",
    "3gp",
    "3g2",
    "vob",
    "rm",
    "rmvb",
    "mxf",
    "divx",
    "f4v",
    "mid",
    "midi",
    "amr",
    "ac3",
    "dts",
    "ape",
    "caf",
    "m4b",
    "ra",
    "ram",
    "ogm",
  ]);
  if (mime.startsWith("video/") || mime.startsWith("audio/") || unsupportedAvExts.has(ext)) {
    if (!PLAYABLE_MEDIA_MIMES.has(mime)) {
      return `Incompatible media file type "${filename}" (${mime || `.${ext}`}): cannot be played inline or in Watch Together. Supported media: MP4, WebM, MKV, MOV, AVI, FLV, MPEG/TS, OGG, MP3, M4A, AAC, Opus, WAV, FLAC, AIFF. You can still send it as a downloadable file.`;
    }
  }
  return null;
}

function isPreviewableImage(att: AttachmentMetaDto): boolean {
  return (
    SAFE_PREVIEW_IMAGE_MIMES.has(att.mime_type.toLowerCase()) &&
    att.byte_len <= MAX_INLINE_PREVIEW_BYTES
  );
}

function looksLikePathOrFileUri(text: string): boolean {
  const firstLine = text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .find((line) => line.length > 0);
  if (!firstLine) return false;
  return (
    firstLine.startsWith("file://") ||
    firstLine.startsWith("/") ||
    firstLine.startsWith("~/") ||
    firstLine.startsWith("\\\\") ||
    /^[A-Za-z]:[\\/]/.test(firstLine)
  );
}

function HighlightedText({
  text,
  ranges,
}: {
  text: string;
  ranges?: TextRange[];
}) {
  if (!ranges || ranges.length === 0) {
    return <>{text}</>;
  }
  const segments = splitHighlightSegments(text, ranges);
  return (
    <>
      {segments.map((seg, idx) =>
        seg.hit ? (
          <mark key={idx} className="chat-search-hit">
            {seg.text}
          </mark>
        ) : (
          <span key={idx}>{seg.text}</span>
        )
      )}
    </>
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
  onLoadAllHistory,
  onOpenConnect,
  onOpenSettings,
  botFingerprints,
  onWatchTogether,
  drawGames,
  myDrawGameChannelId,
  onOpenDrawGame,
}: ChatPaneProps) {
  const [draft, setDraft] = useState("");
  const [staged, setStaged] = useState<StagedAttachment | null>(null);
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
  const [scrolledUp, setScrolledUp] = useState(false);

  // Fuzzy search state
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchFilterOnly, setSearchFilterOnly] = useState(false);
  const [searchIndex, setSearchIndex] = useState(0);

  const toggleImageCollapsed = (mediaId: string) => {
    if (collapsedImageIds.has(mediaId)) collapsedImageIds.delete(mediaId);
    else collapsedImageIds.add(mediaId);
    setCollapsedImages(new Set(collapsedImageIds));
  };

  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const composerRef = useRef<HTMLTextAreaElement | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const listRef = useRef<HTMLDivElement | null>(null);
  const requestedPreviewsRef = useRef<Set<string>>(new Set());
  const contentRef = useRef<HTMLDivElement | null>(null);
  const msgNodeRefs = useRef<Map<number, HTMLDivElement>>(new Map());
  const prevChannelIdRef = useRef<number | null>(null);
  const prevFirstMsgIdRef = useRef<number | null>(null);
  const prevLastMsgIdRef = useRef<number | null>(null);
  const prevScrollHeightRef = useRef(0);
  const prevClientHeightRef = useRef(0);
  const lastScrollTopRef = useRef(0);
  const lastKeydownPasteTsRef = useRef(0);
  const pickingFileRef = useRef(false);
  // True while the user is viewing the newest messages; new content then keeps them there.
  const stickToBottomRef = useRef(true);

  const isConnectedRef = useRef(isConnected);
  isConnectedRef.current = isConnected;
  const selectedChannelRef = useRef(selectedChannel);
  selectedChannelRef.current = selectedChannel;
  const sendingRef = useRef(sending);
  sendingRef.current = sending;

  const trimmedQuery = searchOpen ? searchQuery.trim() : "";
  const searchMatches = useMemo<FuzzyMessageMatch[]>(() => {
    if (!trimmedQuery) return [];
    return fuzzySearchMessages(messages, trimmedQuery);
  }, [messages, trimmedQuery]);

  const searchMatchMap = useMemo(() => {
    const map = new Map<number, FuzzyMessageMatch>();
    for (const m of searchMatches) {
      map.set(m.messageId, m);
    }
    return map;
  }, [searchMatches]);

  // Clamp active search index when results change (default to newest match).
  useEffect(() => {
    if (searchMatches.length === 0) {
      setSearchIndex(0);
    } else {
      setSearchIndex((prev) =>
        prev >= searchMatches.length ? searchMatches.length - 1 : prev
      );
    }
  }, [searchMatches.length]);

  // Jump to the latest match whenever the search query itself changes.
  useEffect(() => {
    if (trimmedQuery && searchMatches.length > 0) {
      setSearchIndex(searchMatches.length - 1);
    }
  }, [trimmedQuery]);

  const activeSearchMatch =
    searchMatches.length > 0
      ? searchMatches[Math.min(searchIndex, searchMatches.length - 1)]
      : null;

  // Scroll the active fuzzy search result into view immediately (zero animation).
  useEffect(() => {
    if (!activeSearchMatch) return;
    const node = msgNodeRefs.current.get(activeSearchMatch.messageId);
    if (node) {
      node.scrollIntoView({ block: "center" });
    }
  }, [activeSearchMatch?.messageId, searchFilterOnly]);

  const displayedMessages = useMemo(() => {
    if (trimmedQuery && searchFilterOnly) {
      return messages.filter((m) => searchMatchMap.has(m.id));
    }
    return messages;
  }, [messages, trimmedQuery, searchFilterOnly, searchMatchMap]);

  const pinToBottom = useCallback(() => {
    const el = listRef.current;
    if (!el) return;
    el.scrollTop = el.scrollHeight;
    lastScrollTopRef.current = el.scrollTop;
    prevScrollHeightRef.current = el.scrollHeight;
    prevClientHeightRef.current = el.clientHeight;
    stickToBottomRef.current = true;
    setScrolledUp(false);
  }, []);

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
    const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
    const atBottom = distanceFromBottom <= 64;

    // Layout growth (image decoded, new message, window/pane resize) can fire a scroll event
    // while the user was pinned to the bottom. Re-pin instead of detaching auto-scroll.
    const layoutExpanded =
      el.scrollHeight > prevScrollHeightRef.current ||
      el.clientHeight < prevClientHeightRef.current;

    if (stickToBottomRef.current && !atBottom && layoutExpanded && !trimmedQuery) {
      el.scrollTop = el.scrollHeight;
      lastScrollTopRef.current = el.scrollTop;
      prevScrollHeightRef.current = el.scrollHeight;
      prevClientHeightRef.current = el.clientHeight;
      return;
    }

    if (atBottom) {
      stickToBottomRef.current = true;
      setScrolledUp(false);
    } else if (el.scrollTop < lastScrollTopRef.current || !stickToBottomRef.current) {
      stickToBottomRef.current = false;
      setScrolledUp(true);
    }

    lastScrollTopRef.current = el.scrollTop;
    prevScrollHeightRef.current = el.scrollHeight;
    prevClientHeightRef.current = el.clientHeight;
  };

  // Runs before paint so the view never flashes at the wrong position:
  // - channel switch: jump to the newest message;
  // - user at the bottom or own new message: follow new messages;
  // - older history prepended while reading: keep the same messages in view.
  useLayoutEffect(() => {
    const el = listRef.current;
    if (!el) return;
    const chId = selectedChannel?.id ?? null;
    const firstId = messages.length > 0 ? messages[0].id : null;
    const lastMsg = messages.length > 0 ? messages[messages.length - 1] : null;
    const lastId = lastMsg?.id ?? null;

    if (prevChannelIdRef.current !== chId) {
      prevChannelIdRef.current = chId;
      stickToBottomRef.current = true;
      setScrolledUp(false);
    } else if (
      lastId !== null &&
      prevLastMsgIdRef.current !== null &&
      lastId !== prevLastMsgIdRef.current &&
      lastMsg?.is_own
    ) {
      stickToBottomRef.current = true;
      setScrolledUp(false);
    } else if (
      !stickToBottomRef.current &&
      firstId !== null &&
      prevFirstMsgIdRef.current !== null &&
      firstId !== prevFirstMsgIdRef.current
    ) {
      el.scrollTop += el.scrollHeight - prevScrollHeightRef.current;
      lastScrollTopRef.current = el.scrollTop;
    }

    if (stickToBottomRef.current && !trimmedQuery) {
      el.scrollTop = el.scrollHeight;
      lastScrollTopRef.current = el.scrollTop;
    }
    prevFirstMsgIdRef.current = firstId;
    prevLastMsgIdRef.current = lastId;
    prevScrollHeightRef.current = el.scrollHeight;
    prevClientHeightRef.current = el.clientHeight;
  }, [selectedChannel?.id, messages, trimmedQuery]);

  // Content or viewport can resize after render (image previews, videos, screen share pane,
  // staged file bar). Stay pinned to the bottom whenever the user was at the bottom.
  useEffect(() => {
    const el = listRef.current;
    const content = contentRef.current;
    if (!el || !content || typeof ResizeObserver === "undefined") return;
    const sync = () => {
      if (stickToBottomRef.current && !searchInputRef.current?.value.trim()) {
        el.scrollTop = el.scrollHeight;
        lastScrollTopRef.current = el.scrollTop;
      }
      prevScrollHeightRef.current = el.scrollHeight;
      prevClientHeightRef.current = el.clientHeight;
    };
    const observer = new ResizeObserver(sync);
    observer.observe(content);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // Reset per-channel transient edit/confirm/search state when disconnecting.
  useEffect(() => {
    if (!isConnected) {
      setStaged(null);
      setEditingId(null);
      setConfirmDeleteId(null);
      setLightbox(null);
      setSearchOpen(false);
      setSearchQuery("");
      setSearchFilterOnly(false);
      requestedPreviewsRef.current.clear();
      setPreviews({});
      setSavedNotice({});
    }
  }, [isConnected]);

  // Reset search match position when switching channels.
  useEffect(() => {
    setSearchIndex(0);
  }, [selectedChannel?.id]);

  // Ctrl+F toggles and focuses fuzzy chat search while connected.
  useEffect(() => {
    const onKeyDown = (e: globalThis.KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
        if (!isConnectedRef.current || !selectedChannelRef.current) return;
        if (document.querySelector(".modal-backdrop")) return;
        e.preventDefault();
        setSearchOpen(true);
        window.setTimeout(() => {
          searchInputRef.current?.focus();
          searchInputRef.current?.select();
        }, 0);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const stageBrowserFile = useCallback(
    async (file: File | null) => {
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
      const filename = file.name || "pasted-attachment.bin";
      const mimeType = guessMimeType(file);
      let warning = localCompatibilityFallback(filename, mimeType, file.size);
      if (isTauriRuntime()) {
        try {
          const compat = await checkMediaCompatibility(filename, mimeType, file.size);
          warning = compat.status === "incompatible_media" ? compat.reason : null;
        } catch {
          // Keep local fallback result.
        }
      }
      setStaged({
        kind: "file",
        file,
        filename,
        mimeType,
        byteLen: file.size,
        warning,
      });
    },
    [maxUploadBytes, onClearError, onReportError]
  );

  const stageLocalPath = useCallback(
    async (path: string) => {
      onClearError();
      try {
        const info = await inspectLocalFile(path);
        const warning =
          info.compatibility.status === "incompatible_media"
            ? info.compatibility.reason
            : null;
        setStaged({
          kind: "path",
          path: info.path,
          filename: info.filename,
          mimeType: info.mime_type,
          byteLen: info.byte_len,
          warning,
        });
      } catch (err) {
        onReportError(String(err));
      }
    },
    [onClearError, onReportError]
  );

  const stageBase64Image = useCallback(
    async (filename: string, mimeType: string, dataBase64: string) => {
      onClearError();
      const byteLen = base64DecodedLength(dataBase64);
      if (byteLen === 0) {
        onReportError("Cannot attach an empty (0-byte) clipboard image.");
        return;
      }
      if (maxUploadBytes !== null && byteLen > maxUploadBytes) {
        onReportError(
          `Clipboard image "${filename}" (${formatBytes(byteLen)}) exceeds server upload limit (${formatBytes(maxUploadBytes)}).`
        );
        return;
      }
      let warning = localCompatibilityFallback(filename, mimeType, byteLen);
      if (isTauriRuntime()) {
        try {
          const compat = await checkMediaCompatibility(filename, mimeType, byteLen);
          warning = compat.status === "incompatible_media" ? compat.reason : null;
        } catch {
          // Keep local fallback result.
        }
      }
      setStaged({
        kind: "base64",
        dataBase64,
        filename,
        mimeType,
        byteLen,
        warning,
      });
    },
    [maxUploadBytes, onClearError, onReportError]
  );

  const stageLocalPathRef = useRef(stageLocalPath);
  stageLocalPathRef.current = stageLocalPath;
  const stageBrowserFileRef = useRef(stageBrowserFile);
  stageBrowserFileRef.current = stageBrowserFile;
  const stageBase64ImageRef = useRef(stageBase64Image);
  stageBase64ImageRef.current = stageBase64Image;

  // Native Tauri v2 drag-and-drop listener (handles OS file drops from Explorer/Nautilus/Dolphin).
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let active = true;
    let unlisten: (() => void) | undefined;

    void getCurrentWindow()
      .onDragDropEvent((event) => {
        if (!active) return;
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          if (isConnectedRef.current && selectedChannelRef.current) {
            setDragActive(true);
          }
        } else if (payload.type === "leave") {
          setDragActive(false);
        } else if (payload.type === "drop") {
          setDragActive(false);
          if (!isConnectedRef.current || !selectedChannelRef.current) return;
          const droppedPath = payload.paths?.[0];
          if (droppedPath) {
            void stageLocalPathRef.current(droppedPath);
          }
        }
      })
      .then((fn) => {
        if (active) unlisten = fn;
        else fn();
      })
      .catch(() => undefined);

    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  // Window-wide paste handler: handles DOM clipboardData files/items AND native OS clipboard
  // file copies (Windows CF_HDROP, Linux Wayland/X11 text/uri-list) and screenshot images.
  useEffect(() => {
    const insertTextIntoComposer = (text: string) => {
      const el = composerRef.current;
      if (!el) {
        setDraft((prev) => `${prev}${text}`);
        return;
      }
      const start = el.selectionStart ?? el.value.length;
      const end = el.selectionEnd ?? el.value.length;
      setDraft((prev) => {
        const s = Math.min(start, prev.length);
        const en = Math.min(end, prev.length);
        return `${prev.slice(0, s)}${text}${prev.slice(en)}`;
      });
      window.setTimeout(() => {
        const nextPos = start + text.length;
        el.focus();
        el.setSelectionRange(nextPos, nextPos);
      }, 0);
    };

    const onPaste = (e: globalThis.ClipboardEvent) => {
      if (performance.now() - lastKeydownPasteTsRef.current < 200) return;
      if (!isConnectedRef.current || !selectedChannelRef.current || sendingRef.current) return;
      if (document.querySelector(".modal-backdrop")) return;

      const target = e.target;
      if (target instanceof HTMLElement) {
        const isComposer = target === composerRef.current;
        const isOtherEditable =
          !isComposer &&
          (target.tagName === "INPUT" ||
            target.tagName === "TEXTAREA" ||
            target.isContentEditable);
        if (isOtherEditable) return;
      }

      const dt = e.clipboardData;
      // 1. Direct File from clipboardData.files or clipboardData.items
      let domFile: File | null = dt?.files?.[0] ?? null;
      if (!domFile && dt?.items) {
        for (let i = 0; i < dt.items.length; i += 1) {
          const item = dt.items[i];
          if (item.kind === "file") {
            domFile = item.getAsFile();
            if (domFile) break;
          }
        }
      }
      if (domFile) {
        e.preventDefault();
        const named =
          domFile.name && domFile.name.length > 0
            ? domFile
            : new File([domFile], "clipboard-image.png", {
                type: domFile.type || "image/png",
              });
        void stageBrowserFileRef.current(named);
        return;
      }

      if (!isTauriRuntime()) return;

      const types = Array.from(dt?.types ?? []);
      const plainText = dt?.getData("text/plain") ?? "";
      // Linux file managers (Dolphin, Nautilus, Thunar) put the file path or file:// URI
      // into text/plain while WebKitGTK strips text/uri-list from ClipboardEvent.types.
      const looksLikeFilePaste =
        types.includes("Files") ||
        types.includes("text/uri-list") ||
        types.includes("x-special/gnome-copied-files") ||
        types.some((t) => t.startsWith("image/")) ||
        plainText.length === 0 ||
        looksLikePathOrFileUri(plainText);

      if (looksLikeFilePaste) {
        e.preventDefault();
        void readClipboardAttachment().then((att) => {
          if (att?.kind === "file_path") {
            void stageLocalPathRef.current(att.path);
          } else if (att?.kind === "image") {
            void stageBase64ImageRef.current(att.filename, att.mime_type, att.data_base64);
          } else if (plainText.length > 0 && target === composerRef.current) {
            insertTextIntoComposer(plainText);
          }
        });
      }
    };

    // WebKitGTK does not always fire DOM `paste` when focus is outside an editable element;
    // catch Ctrl+V window-wide so copied files and screenshots can be pasted directly into chat.
    const onKeyDown = (e: globalThis.KeyboardEvent) => {
      if (!isTauriRuntime()) return;
      if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey || e.key.toLowerCase() !== "v") {
        return;
      }
      if (!isConnectedRef.current || !selectedChannelRef.current || sendingRef.current) return;
      if (document.querySelector(".modal-backdrop")) return;

      const target = e.target;
      if (
        target instanceof HTMLElement &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.isContentEditable)
      ) {
        return;
      }

      e.preventDefault();
      lastKeydownPasteTsRef.current = performance.now();
      void readClipboardAttachment().then((att) => {
        if (att?.kind === "file_path") {
          void stageLocalPathRef.current(att.path);
          composerRef.current?.focus();
        } else if (att?.kind === "image") {
          void stageBase64ImageRef.current(att.filename, att.mime_type, att.data_base64);
          composerRef.current?.focus();
        }
      });
    };

    window.addEventListener("paste", onPaste);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("paste", onPaste);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, []);

  const handleAttachClick = async () => {
    if (!isConnected || !selectedChannel || sending) return;
    if (!isTauriRuntime()) {
      fileInputRef.current?.click();
      return;
    }
    if (pickingFileRef.current) return;
    pickingFileRef.current = true;
    try {
      const picked = await pickAttachmentFile();
      if (picked.status === "selected") {
        await stageLocalPath(picked.path);
      } else if (picked.status === "unavailable") {
        fileInputRef.current?.click();
      }
    } catch {
      fileInputRef.current?.click();
    } finally {
      pickingFileRef.current = false;
    }
  };

  const handleSend = async () => {
    if (!isConnected || !selectedChannel || sending) return;
    const trimmed = draft.trim();
    if (!trimmed && !staged) return;

    onClearError();
    setSending(true);
    try {
      let attachmentId: string | null = null;
      if (staged) {
        if (staged.kind === "path") {
          const meta = await uploadMediaFile(
            selectedChannel.id,
            staged.path,
            staged.mimeType
          );
          attachmentId = meta.media_id;
        } else if (staged.kind === "base64") {
          const meta = await uploadMedia({
            channel_id: selectedChannel.id,
            filename: staged.filename,
            mime_type: staged.mimeType,
            data_base64: staged.dataBase64,
          });
          attachmentId = meta.media_id;
        } else {
          const dataBase64 = await readFileAsBase64(staged.file);
          const meta = await uploadMedia({
            channel_id: selectedChannel.id,
            filename: staged.filename,
            mime_type: staged.mimeType,
            data_base64: dataBase64,
          });
          attachmentId = meta.media_id;
        }
      }

      await sendChatMessage(selectedChannel.id, draft.trimEnd(), attachmentId);
      setDraft("");
      setStaged(null);
      pinToBottom();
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
    void stageBrowserFile(file);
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

  const stepSearch = (delta: number) => {
    if (searchMatches.length === 0) return;
    setSearchIndex((prev) => (prev + delta + searchMatches.length) % searchMatches.length);
  };

  const closeSearch = () => {
    setSearchOpen(false);
    setSearchQuery("");
    setSearchFilterOnly(false);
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
        <div className="chat-header-right">
          {isConnected && selectedChannel && onOpenDrawGame && (() => {
            const game = drawGames?.find((g) => g.channel_id === selectedChannel.id) ?? null;
            const mine = myDrawGameChannelId === selectedChannel.id;
            const label = mine ? "Open game" : game ? `Join game (${game.player_count})` : "Draw & Guess";
            const tip = mine
              ? "Bring the Draw & Guess window to the front"
              : game
                ? `Join ${game.host_nickname}'s Draw & Guess game in this channel`
                : "Start a Draw & Guess game in this channel and post an invite";
            return (
              <button
                type="button"
                className={`aero-btn aero-btn-xs ${game ? "is-active" : ""}`}
                data-tooltip-title="Draw & Guess"
                data-tooltip={tip}
                onClick={() => onOpenDrawGame(selectedChannel.id)}
              >
                <SketchIcon size={12} />
                <span>{label}</span>
              </button>
            );
          })()}
          {isConnected && selectedChannel && (
            <button
              type="button"
              className={`aero-btn aero-btn-xs ${searchOpen ? "is-active" : ""}`}
              aria-pressed={searchOpen}
              data-tooltip="Fuzzy search chat messages, authors, and attachments (Ctrl+F)"
              onClick={() => {
                if (searchOpen) {
                  closeSearch();
                } else {
                  setSearchOpen(true);
                  window.setTimeout(() => searchInputRef.current?.focus(), 0);
                }
              }}
            >
              <SearchIcon size={11} />
              <span>Search</span>
            </button>
          )}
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
      </div>

      {searchOpen && isConnected && selectedChannel && (
        <div className="chat-search-bar" role="search" aria-label="Fuzzy search chat">
          <SearchIcon size={12} className="chat-search-icon" />
          <input
            ref={searchInputRef}
            type="text"
            className="aero-input chat-search-input"
            placeholder="Fuzzy search messages, authors, filenames..."
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault();
                closeSearch();
              } else if (e.key === "Enter") {
                e.preventDefault();
                stepSearch(e.shiftKey ? -1 : 1);
              }
            }}
          />
          {trimmedQuery && (
            <span className="chat-search-count mono">
              {searchMatches.length > 0
                ? `${Math.min(searchIndex + 1, searchMatches.length)} / ${searchMatches.length}`
                : "No matches"}
            </span>
          )}
          <button
            type="button"
            className="aero-btn aero-btn-xs aero-btn-icon"
            disabled={searchMatches.length === 0}
            aria-label="Previous match"
            data-tooltip="Previous match (Shift+Enter)"
            onClick={() => stepSearch(-1)}
          >
            <ChevronUpIcon size={11} />
          </button>
          <button
            type="button"
            className="aero-btn aero-btn-xs aero-btn-icon"
            disabled={searchMatches.length === 0}
            aria-label="Next match"
            data-tooltip="Next match (Enter)"
            onClick={() => stepSearch(1)}
          >
            <ChevronDownIcon size={11} />
          </button>
          <label
            className="chat-search-filter"
            data-tooltip="Show only matching messages instead of highlighting in full chat"
          >
            <input
              type="checkbox"
              checked={searchFilterOnly}
              onChange={(e) => setSearchFilterOnly(e.target.checked)}
            />
            <span>Filter</span>
          </label>
          {hasMore && onLoadAllHistory && (
            <button
              type="button"
              className="aero-btn aero-btn-xs"
              disabled={loadingHistory}
              data-tooltip="Fetch older encrypted messages from server history to include in search"
              onClick={() =>
                void onLoadAllHistory(
                  selectedChannel.id,
                  messages.length > 0 ? messages[0].id : null
                )
              }
            >
              {loadingHistory ? "Loading..." : "Load older"}
            </button>
          )}
          <button
            type="button"
            className="aero-btn aero-btn-xs aero-btn-icon"
            aria-label="Close search"
            data-tooltip="Close search (Esc)"
            onClick={closeSearch}
          >
            <CloseIcon size={10} />
          </button>
        </div>
      )}

      <div className="chat-messages-wrap">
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
              {hasMore && messages.length > 0 && !searchFilterOnly && (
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
                    file, paste a file/image, or type a message below.
                  </div>
                </div>
              )}

              {trimmedQuery && searchFilterOnly && displayedMessages.length === 0 && (
                <div className="chat-msg">
                  <div className="chat-body-deleted">
                    No messages match &ldquo;{trimmedQuery}&rdquo;.
                    {hasMore ? " Try clicking Load older to search earlier history." : ""}
                  </div>
                </div>
              )}

              {displayedMessages.map((msg) => {
                const deleted = msg.deleted_at_unix_ms !== null;
                const isEditing = editingId === msg.id;
                const att = msg.attachment;
                const preview = att ? previews[att.media_id] : undefined;
                const savedPath = att ? savedNotice[att.media_id] : undefined;
                const isSaving = att ? Boolean(savingIds[att.media_id]) : false;
                const match = trimmedQuery ? searchMatchMap.get(msg.id) : undefined;
                const isActiveMatch = activeSearchMatch?.messageId === msg.id;

                const isBot = Boolean(
                  botFingerprints?.has(msg.sender_pubkey_fingerprint)
                );

                return (
                  <div
                    key={msg.id}
                    ref={(node) => {
                      if (node) msgNodeRefs.current.set(msg.id, node);
                      else msgNodeRefs.current.delete(msg.id);
                    }}
                    className={`chat-msg ${deleted ? "is-deleted" : ""} ${
                      isBot ? "is-bot" : ""
                    } ${match ? "is-search-match" : ""} ${
                      isActiveMatch ? "is-search-active" : ""
                    }`}
                  >
                    <div className="chat-msg-head">
                      <span
                        className={`chat-author ${msg.is_own ? "is-own" : ""}`}
                        data-tooltip-title={msg.sender_nickname}
                        data-tooltip={`Ed25519 Fingerprint:\n${msg.sender_pubkey_fingerprint}`}
                      >
                        <HighlightedText
                          text={msg.sender_nickname}
                          ranges={match?.authorRanges}
                        />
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
                        {msg.body.length > 0 && parseInviteGameId(msg.body) === null && (
                          <div className="chat-body">
                            <HighlightedText text={msg.body} ranges={match?.bodyRanges} />
                          </div>
                        )}
                        {(() => {
                          const inviteId = parseInviteGameId(msg.body);
                          if (inviteId === null) return null;
                          const game =
                            drawGames?.find((g) => g.channel_id === msg.channel_id) ?? null;
                          return (
                            <>
                              {inviteDisplayText(msg.body) && (
                                <div className="chat-body">{inviteDisplayText(msg.body)}</div>
                              )}
                              <DrawInviteCard
                                gameId={inviteId}
                                author={msg.sender_nickname}
                                game={game}
                                joined={myDrawGameChannelId === msg.channel_id}
                                onJoin={
                                  onOpenDrawGame && isConnected
                                    ? () => onOpenDrawGame(msg.channel_id)
                                    : undefined
                                }
                              />
                            </>
                          );
                        })()}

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
                                    data-tooltip={`${att.filename} (${formatBytes(att.byte_len)}) — Click to view full-size image`}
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
                                      onLoad={() => {
                                        if (stickToBottomRef.current && !trimmedQuery) {
                                          pinToBottom();
                                        }
                                      }}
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

                            {(!isPreviewableImage(att) || preview?.status === "error") && (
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
                                    <HighlightedText
                                      text={att.filename}
                                      ranges={match?.attachmentRanges}
                                    />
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
                            )}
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

        {scrolledUp && isConnected && selectedChannel && !trimmedQuery && (
          <button
            type="button"
            className="aero-btn aero-btn-xs chat-jump-bottom"
            data-tooltip="Scroll to the latest messages and re-enable auto-scroll"
            onClick={pinToBottom}
          >
            <ChevronDownIcon size={11} />
            <span>Jump to latest</span>
          </button>
        )}
      </div>

      {dragActive && (
        <div className="chat-drop-overlay">
          <div className="chat-drop-box">
            Drop file to attach (encrypted with XChaCha20-Poly1305)
          </div>
        </div>
      )}

      {staged?.warning && (
        <div className="chat-warning-banner" role="alert">
          <WarnIcon size={14} className="chat-warning-icon" />
          <span className="chat-warning-text">{staged.warning}</span>
        </div>
      )}

      {staged && (
        <div className={`chat-staged-bar ${staged.warning ? "is-warning" : ""}`}>
          {staged.warning ? <WarnIcon size={13} /> : <AttachIcon size={13} />}
          <span className="chat-staged-name" data-tooltip={staged.filename}>
            {staged.filename}
          </span>
          <span className="chat-time">
            ({formatBytes(staged.byteLen)} · {staged.mimeType})
          </span>
          <button
            type="button"
            className="aero-btn aero-btn-xs aero-btn-icon"
            aria-label="Remove staged attachment"
            data-tooltip="Remove staged attachment"
            onClick={() => setStaged(null)}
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
            void stageBrowserFile(file);
            e.target.value = "";
          }}
        />
        <button
          type="button"
          className="aero-btn"
          disabled={!isConnected || !selectedChannel || sending}
          onClick={() => void handleAttachClick()}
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
          ref={composerRef}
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
        />
        <button
          type="submit"
          className="aero-btn aero-btn-primary"
          disabled={
            !isConnected ||
            !selectedChannel ||
            sending ||
            (!draft.trim() && !staged)
          }
          data-tooltip={
            !isConnected
              ? "Connect to a server to send messages"
              : !draft.trim() && !staged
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
                {savedNotice[lightbox.mediaId]
                  ? `Saved: ${savedNotice[lightbox.mediaId]}`
                  : lightbox.mediaId}
              </span>
              <button
                type="button"
                className="aero-btn aero-btn-primary"
                disabled={Boolean(savingIds[lightbox.mediaId])}
                data-tooltip="Decrypt and save this image to your Downloads folder"
                onClick={() => void handleSaveAttachment(lightbox.mediaId)}
              >
                <DownloadIcon size={12} />
                <span>
                  {savingIds[lightbox.mediaId] ? "Saving..." : "Save to Downloads"}
                </span>
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
