import { useCallback, useEffect, useRef, useState, type MouseEvent as ReactMouseEvent } from "react";
import { ChannelDialog, type ChannelDialogMode } from "./ChannelDialog";
import { ChatPane } from "./ChatPane";
import { ConnectDialog } from "./ConnectDialog";
import { ContextMenu, type ContextMenuState } from "./ContextMenu";
import {
  ChannelVoiceIcon,
  CloseIcon,
  ConnectIcon,
  DisconnectIcon,
  DownloadIcon,
  HeadphonesIcon,
  HeadphonesOffIcon,
  MicIcon,
  MicOffIcon,
  PhoneOffIcon,
  PlusIcon,
  ScreenIcon,
  SettingsIcon,
  TelemetryIcon,
} from "./Icons";
import {
  checkForUpdate,
  createChannel,
  deleteChannel,
  deleteModel,
  disconnectServer,
  downloadModel,
  fetchChatHistory,
  getState,
  installUpdate,
  joinChannel,
  listAudioDevices,
  setDeafen,
  setLocalVideoPreview,
  setLoopbackTest,
  setManualPtt,
  setMute,
  setPeerVolume,
  startScreenShare,
  startWatchParty,
  stopScreenShare,
  subscribeChatDeleted,
  subscribeChatError,
  subscribeChatMessage,
  subscribeChatUpdated,
  subscribeState,
  subscribeTelemetry,
  subscribeUpdateProgress,
  updateChannel,
  updateSettings,
  watchScreenShare,
  drawGameRequest,
  openDrawGameWindow,
  sendChatMessage,
} from "./ipc";
import { inviteMessageBody } from "./draw/invite";
import { ScreenShareDialog } from "./ScreenShareDialog";
import { clampPeerVolumePct } from "./peerVolume";
import { ScreenSharePane } from "./ScreenSharePane";
import { SettingsDialog, type SettingsTab } from "./SettingsDialog";
import { TitleBar } from "./TitleBar";
import { TooltipLayer } from "./TooltipLayer";
import { WatchPartyWindow } from "./WatchPartyWindow";
import type {
  ChatMessageView,
  ClientSettings,
  ClientSnapshot,
  PeerView,
  ShareAudioRequest,
  UpdateCheckResult,
  UpdateDownloadProgress,
  VoiceTelemetry,
} from "./types";

function matchesPttEvent(code: string, configured: string): boolean {
  const norm = configured.trim().toLowerCase();
  const ev = code.toLowerCase();
  if (ev === norm) return true;
  if (norm === "ctrl" && (ev === "controlleft" || ev === "controlright")) return true;
  if (norm === "alt" && (ev === "altleft" || ev === "altright")) return true;
  if (norm === "shift" && (ev === "shiftleft" || ev === "shiftright")) return true;
  return false;
}

function levelDbToPercent(db: number): number {
  if (!Number.isFinite(db) || db <= -70) return 0;
  return Math.max(0, Math.min(100, Math.round(((db + 70) / 70) * 100)));
}

export function App() {
  const [snapshot, setSnapshot] = useState<ClientSnapshot | null>(null);
  const [telemetry, setTelemetry] = useState<VoiceTelemetry>({
    local_speaking: false,
    input_level_db: -100,
    input_peak_db: -100,
    pre_denoise_level_db: -100,
    denoiser_inference_ms: 0,
    loopback_active: false,
    speaking_session_ids: [],
    rtt_ms: null,
    jitter_ms: 0,
    packet_loss_pct: 0,
    tx_kbps: 0,
    rx_kbps: 0,
    active_talkers: 0,
    plc_frames: 0,
    late_dropped: 0,
    video_tx_kbps: 0,
    video_rx_kbps: 0,
    video_encode_ms: 0,
    video_fps: 0,
    video_target_kbps: 0,
    video_dropped_frames: 0,
    video_streams: [],
  });
  const [selectedChannelId, setSelectedChannelId] = useState<number | null>(null);
  const [connectOpen, setConnectOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsInitialTab, setSettingsInitialTab] = useState<SettingsTab>("general");
  const [screenShareDialogOpen, setScreenShareDialogOpen] = useState(false);
  const [screenStageExpanded, setScreenStageExpanded] = useState(false);
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
  const [channelDialog, setChannelDialog] = useState<ChannelDialogMode | null>(null);
  const [sidebarWidth, setSidebarWidth] = useState<number>(256);
  const [draggingSplitter, setDraggingSplitter] = useState(false);
  const [windowState, setWindowState] = useState<{ maximized: boolean; focused: boolean }>({
    maximized: false,
    focused: true,
  });
  const [messagesByChannel, setMessagesByChannel] = useState<
    Record<number, ChatMessageView[]>
  >({});
  const [hasMoreByChannel, setHasMoreByChannel] = useState<
    Record<number, boolean>
  >({});
  const [unreadByChannel, setUnreadByChannel] = useState<
    Record<number, number>
  >({});
  const [loadingHistory, setLoadingHistory] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [updateCheck, setUpdateCheck] = useState<UpdateCheckResult | null>(null);
  const [updateChecking, setUpdateChecking] = useState(false);
  const [updateInstalling, setUpdateInstalling] = useState(false);
  const [updateProgress, setUpdateProgress] = useState<UpdateDownloadProgress | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [updateBannerDismissed, setUpdateBannerDismissed] = useState(false);

  const selectedChannelIdRef = useRef<number | null>(null);
  const loadedChannelsRef = useRef<Set<number>>(new Set());
  const peerVolSeqRef = useRef<number>(0);
  const autoUpdateCheckedRef = useRef(false);

  useEffect(() => {
    selectedChannelIdRef.current = selectedChannelId;
    if (selectedChannelId !== null) {
      setUnreadByChannel((prev) =>
        prev[selectedChannelId] ? { ...prev, [selectedChannelId]: 0 } : prev
      );
    }
  }, [selectedChannelId]);

  useEffect(() => {
    let mounted = true;
    let unlistenState: (() => void) | undefined;
    let unlistenTelemetry: (() => void) | undefined;
    let unlistenChatMsg: (() => void) | undefined;
    let unlistenChatUpd: (() => void) | undefined;
    let unlistenChatDel: (() => void) | undefined;
    let unlistenChatErr: (() => void) | undefined;
    let unlistenUpdateProg: (() => void) | undefined;

    void getState()
      .then((snap) => {
        if (!mounted) return;
        setSnapshot(snap);
        if (snap.current_channel_id !== null) {
          setSelectedChannelId(snap.current_channel_id);
        } else if (snap.channels.length > 0) {
          setSelectedChannelId(snap.channels[0].id);
        }
      })
      .catch((err: unknown) => {
        if (mounted) setError(String(err));
      });

    void subscribeState((next) => {
      if (!mounted) return;
      setSnapshot(next);
      setSelectedChannelId((prev) => {
        if (prev !== null && next.channels.some((c) => c.id === prev)) {
          return prev;
        }
        if (
          next.current_channel_id !== null &&
          next.channels.some((c) => c.id === next.current_channel_id)
        ) {
          return next.current_channel_id;
        }
        return next.channels.length > 0 ? next.channels[0].id : null;
      });
    }).then((fn) => {
      if (mounted) unlistenState = fn;
      else fn();
    });

    void subscribeTelemetry((next) => {
      if (mounted) setTelemetry(next);
    }).then((fn) => {
      if (mounted) unlistenTelemetry = fn;
      else fn();
    });

    void subscribeChatMessage((msg) => {
      if (!mounted) return;
      setMessagesByChannel((prev) => {
        const list = prev[msg.channel_id] ?? [];
        if (list.some((existing) => existing.id === msg.id)) {
          return prev;
        }
        return { ...prev, [msg.channel_id]: [...list, msg] };
      });
      if (selectedChannelIdRef.current !== msg.channel_id) {
        setUnreadByChannel((prev) => ({
          ...prev,
          [msg.channel_id]: (prev[msg.channel_id] ?? 0) + 1,
        }));
      }
    }).then((fn) => {
      if (mounted) unlistenChatMsg = fn;
      else fn();
    });

    void subscribeChatUpdated((msg) => {
      if (!mounted) return;
      setMessagesByChannel((prev) => {
        const list = prev[msg.channel_id];
        if (!list) return prev;
        return {
          ...prev,
          [msg.channel_id]: list.map((item) =>
            item.id === msg.id ? msg : item
          ),
        };
      });
    }).then((fn) => {
      if (mounted) unlistenChatUpd = fn;
      else fn();
    });

    void subscribeChatDeleted((ev) => {
      if (!mounted) return;
      setMessagesByChannel((prev) => {
        const list = prev[ev.channel_id];
        if (!list) return prev;
        return {
          ...prev,
          [ev.channel_id]: list.map((item) =>
            item.id === ev.message_id
              ? {
                  ...item,
                  deleted_at_unix_ms: ev.deleted_at_unix_ms,
                  body: "",
                  attachment: null,
                }
              : item
          ),
        };
      });
    }).then((fn) => {
      if (mounted) unlistenChatDel = fn;
      else fn();
    });

    void subscribeChatError((msg) => {
      if (mounted) setError(msg);
    }).then((fn) => {
      if (mounted) unlistenChatErr = fn;
      else fn();
    });

    void subscribeUpdateProgress((progress) => {
      if (mounted) setUpdateProgress(progress);
    }).then((fn) => {
      if (mounted) unlistenUpdateProg = fn;
      else fn();
    });

    return () => {
      mounted = false;
      unlistenState?.();
      unlistenTelemetry?.();
      unlistenChatMsg?.();
      unlistenChatUpd?.();
      unlistenChatDel?.();
      unlistenChatErr?.();
      unlistenUpdateProg?.();
    };
  }, []);

  // Window-focus PTT listener (works reliably alongside global evdev/Win32 backend).
  useEffect(() => {
    if (!snapshot) return;
    if (
      snapshot.connection.status !== "connected" ||
      snapshot.current_channel_id === null ||
      snapshot.settings.voice_mode !== "push_to_talk" ||
      connectOpen ||
      settingsOpen ||
      screenShareDialogOpen ||
      channelDialog !== null
    ) {
      return;
    }

    const keybind = snapshot.settings.ptt_hotkey;

    const isEditableTarget = (target: EventTarget | null): boolean => {
      if (!(target instanceof HTMLElement)) return false;
      const tag = target.tagName;
      return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.repeat || isEditableTarget(e.target)) return;
      if (matchesPttEvent(e.code, keybind)) {
        void setManualPtt(true);
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (matchesPttEvent(e.code, keybind)) {
        void setManualPtt(false);
      }
    };
    const onMouseDown = (e: MouseEvent) => {
      if (
        (keybind === "Mouse4" && e.button === 3) ||
        (keybind === "Mouse5" && e.button === 4)
      ) {
        void setManualPtt(true);
      }
    };
    const onMouseUp = (e: MouseEvent) => {
      if (
        (keybind === "Mouse4" && e.button === 3) ||
        (keybind === "Mouse5" && e.button === 4)
      ) {
        void setManualPtt(false);
      }
    };
    const onBlur = () => {
      void setManualPtt(false);
    };

    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("mousedown", onMouseDown);
    window.addEventListener("mouseup", onMouseUp);
    window.addEventListener("blur", onBlur);

    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("mouseup", onMouseUp);
      window.removeEventListener("blur", onBlur);
      void setManualPtt(false);
    };
  }, [
    snapshot?.connection.status,
    snapshot?.current_channel_id,
    snapshot?.settings.voice_mode,
    snapshot?.settings.ptt_hotkey,
    connectOpen,
    settingsOpen,
    screenShareDialogOpen,
    channelDialog,
  ]);

  const handleCheckForUpdate = useCallback(async (quiet = false) => {
    setUpdateChecking(true);
    if (!quiet) {
      setUpdateError(null);
    }
    try {
      const result = await checkForUpdate();
      setUpdateCheck(result);
      if (result.status === "available") {
        setUpdateBannerDismissed(false);
      }
    } catch (err) {
      if (!quiet) {
        setUpdateError(String(err));
      }
    } finally {
      setUpdateChecking(false);
    }
  }, []);

  const handleInstallUpdate = useCallback(async () => {
    setUpdateInstalling(true);
    setUpdateProgress(null);
    setUpdateError(null);
    try {
      await installUpdate();
    } catch (err) {
      setUpdateError(String(err));
      setUpdateInstalling(false);
    }
  }, []);

  // A server on a newer protocol refuses us: look for the update that lets us back in.
  const serverRequiresUpdate = snapshot?.server_requires_update ?? false;
  useEffect(() => {
    if (!serverRequiresUpdate) return;
    setUpdateBannerDismissed(false);
    void handleCheckForUpdate(true);
  }, [serverRequiresUpdate, handleCheckForUpdate]);

  // Run one quiet background update check shortly after launch if enabled.
  useEffect(() => {
    if (!snapshot || autoUpdateCheckedRef.current) return;
    autoUpdateCheckedRef.current = true;
    if (!snapshot.settings.auto_check_updates) return;
    const timer = window.setTimeout(() => {
      void handleCheckForUpdate(true);
    }, 2000);
    return () => window.clearTimeout(timer);
  }, [snapshot, handleCheckForUpdate]);

  const handleSaveSettings = async (next: ClientSettings) => {
    const updated = await updateSettings(next);
    setSnapshot(updated);
  };

  const handleRefreshDevices = async () => {
    const devices = await listAudioDevices();
    setSnapshot((prev) => (prev ? { ...prev, devices } : prev));
  };

  const handleDownloadModel = async (modelId: string) => {
    const next = await downloadModel(modelId);
    setSnapshot(next);
  };

  const handleDeleteModel = async (modelId: string) => {
    const next = await deleteModel(modelId);
    setSnapshot(next);
  };

  const handleToggleLoopback = async (enabled: boolean) => {
    const next = await setLoopbackTest(enabled);
    setSnapshot(next);
  };

  const handleSetMicTest = async (enabled: boolean, playback: boolean) => {
    const next = await setLoopbackTest(enabled, playback);
    setSnapshot(next);
  };

  const handleJoinChannel = async (channelId: number) => {
    setError(null);
    try {
      const next = await joinChannel(channelId);
      setSnapshot(next);
      setSelectedChannelId(channelId);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleLeaveVoice = async () => {
    setError(null);
    try {
      const next = await joinChannel(null);
      setSnapshot(next);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleDisconnect = async () => {
    setError(null);
    const next = await disconnectServer();
    setSnapshot(next);
    setContextMenu(null);
    setChannelDialog(null);
  };

  const handleSetPeerVolume = useCallback(
    (sessionId: number, volumePct: number, localMuted: boolean) => {
      const seq = ++peerVolSeqRef.current;
      const clamped = clampPeerVolumePct(volumePct);
      setSnapshot((prev) =>
        prev
          ? {
              ...prev,
              peers: prev.peers.map((p) =>
                p.session_id === sessionId
                  ? { ...p, local_volume_pct: clamped, local_muted: localMuted }
                  : p
              ),
            }
          : prev
      );
      void setPeerVolume(sessionId, clamped, localMuted)
        .then((next) => {
          if (seq === peerVolSeqRef.current) {
            setSnapshot(next);
          }
        })
        .catch((err: unknown) => setError(String(err)));
    },
    []
  );

  const handleCreateChannel = async (name: string, description: string) => {
    setError(null);
    await createChannel(name, description);
  };

  const handleUpdateChannel = async (
    channelId: number,
    name: string,
    description: string
  ) => {
    setError(null);
    await updateChannel(channelId, name, description);
  };

  const handleDeleteChannel = async (channelId: number) => {
    setError(null);
    await deleteChannel(channelId);
  };

  const handleCopyFingerprint = useCallback((fingerprint: string) => {
    if (navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(fingerprint).catch((err: unknown) => {
        setError(`Failed to copy fingerprint: ${String(err)}`);
      });
    }
  }, []);

  const handleToggleMute = async () => {
    if (!snapshot) return;
    setError(null);
    try {
      const next = await setMute(!snapshot.self_muted);
      setSnapshot(next);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleToggleDeafen = async () => {
    if (!snapshot) return;
    setError(null);
    try {
      const next = await setDeafen(!snapshot.self_deafened);
      setSnapshot(next);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleStartScreenShare = async (
    sourceId: string | null,
    updatedSettings: ClientSettings | null,
    audio: ShareAudioRequest
  ) => {
    setError(null);
    if (updatedSettings) {
      const saved = await updateSettings(updatedSettings);
      setSnapshot(saved);
    }
    const next = await startScreenShare(sourceId, audio);
    setSnapshot(next);
  };

  const handleStopScreenShare = async () => {
    setError(null);
    try {
      const next = await stopScreenShare();
      setSnapshot(next);
      setScreenStageExpanded(false);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleWatchScreenShare = async (presenterSessionId: number, watch: boolean) => {
    setError(null);
    try {
      const next = await watchScreenShare(presenterSessionId, watch);
      setSnapshot(next);
      if (next.watching_session_ids.length === 0 && !next.local_video_preview) {
        setScreenStageExpanded(false);
      }
    } catch (err) {
      setError(String(err));
    }
  };

  const handleToggleLocalPreview = async (enabled: boolean) => {
    setError(null);
    try {
      const next = await setLocalVideoPreview(enabled);
      setSnapshot(next);
      if (!enabled && next.watching_session_ids.length === 0) {
        setScreenStageExpanded(false);
      }
    } catch (err) {
      setError(String(err));
    }
  };

  const isConnected = snapshot?.connection.status === "connected";
  const isConnecting = snapshot?.connection.status === "connecting";
  const rttDisplay =
    telemetry.rtt_ms ??
    (snapshot?.connection.status === "connected" ? snapshot.connection.rtt_ms : null);

  const selectedChannel =
    snapshot?.channels.find((c) => c.id === selectedChannelId) ??
    snapshot?.channels[0] ??
    null;

  const botFingerprints = new Set(
    (snapshot?.peers ?? []).filter((p) => p.is_bot).map((p) => p.pubkey_fingerprint)
  );
  const currentParty =
    isConnected && snapshot?.current_channel_id != null
      ? snapshot.watch_parties.find((p) => p.channel_id === snapshot.current_channel_id) ?? null
      : null;

  // Channel whose freshly created Draw & Guess game still needs its chat invite.
  const pendingDrawInviteRef = useRef<number | null>(null);

  const handleOpenDrawGame = (channelId: number) => {
    if (!snapshot) return;
    setError(null);
    const existing = snapshot.draw_games.find((g) => g.channel_id === channelId);
    const already = snapshot.draw_game_channel_id === channelId;
    if (!already) pendingDrawInviteRef.current = existing ? null : channelId;
    const join = already
      ? Promise.resolve()
      : drawGameRequest(
          existing ? { kind: "join", channel_id: channelId } : { kind: "create", channel_id: channelId }
        );
    join
      .then(() => openDrawGameWindow())
      .catch((err: unknown) => {
        pendingDrawInviteRef.current = null;
        setError(String(err));
      });
  };

  // Post the invite once the server lists the game we just created.
  useEffect(() => {
    const channelId = pendingDrawInviteRef.current;
    if (channelId === null || !snapshot || snapshot.draw_game_channel_id !== channelId) return;
    const game = snapshot.draw_games.find((g) => g.channel_id === channelId);
    if (!game) return;
    pendingDrawInviteRef.current = null;
    if (game.host_nickname !== snapshot.settings.nickname || game.player_count > 1) return;
    sendChatMessage(channelId, inviteMessageBody(game.game_id), null).catch((err: unknown) =>
      setError(String(err))
    );
  }, [snapshot]);

  const handleWatchTogether = (mediaId: string) => {
    setError(null);
    startWatchParty(mediaId).catch((err: unknown) => setError(String(err)));
  };

  useEffect(() => {
    if (!isConnected) {
      loadedChannelsRef.current.clear();
      setMessagesByChannel({});
      setHasMoreByChannel({});
      setUnreadByChannel({});
      setLoadingHistory(false);
      setContextMenu(null);
      setChannelDialog(null);
      setScreenShareDialogOpen(false);
      setScreenStageExpanded(false);
      return;
    }

    if (!selectedChannel || loadedChannelsRef.current.has(selectedChannel.id)) {
      return;
    }

    const chId = selectedChannel.id;
    loadedChannelsRef.current.add(chId);
    let cancelled = false;
    setLoadingHistory(true);

    void fetchChatHistory(chId, null, 50)
      .then((page) => {
        if (cancelled) return;
        setMessagesByChannel((prev) => {
          const existing = prev[chId] ?? [];
          const seen = new Set(page.messages.map((m) => m.id));
          const merged = [
            ...page.messages,
            ...existing.filter((m) => !seen.has(m.id)),
          ];
          return { ...prev, [chId]: merged };
        });
        setHasMoreByChannel((prev) => ({ ...prev, [chId]: page.has_more }));
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          loadedChannelsRef.current.delete(chId);
          setError(String(err));
        }
      })
      .finally(() => {
        if (!cancelled) setLoadingHistory(false);
      });

    return () => {
      cancelled = true;
    };
  }, [isConnected, selectedChannel?.id]);

  const handleLoadOlder = useCallback(
    async (channelId: number, beforeId: number) => {
      setLoadingHistory(true);
      try {
        const page = await fetchChatHistory(channelId, beforeId, 50);
        setMessagesByChannel((prev) => {
          const existing = prev[channelId] ?? [];
          const seen = new Set(existing.map((m) => m.id));
          const older = page.messages.filter((m) => !seen.has(m.id));
          return { ...prev, [channelId]: [...older, ...existing] };
        });
        setHasMoreByChannel((prev) => ({
          ...prev,
          [channelId]: page.has_more,
        }));
      } catch (err) {
        setError(String(err));
      } finally {
        setLoadingHistory(false);
      }
    },
    []
  );

  const handleLoadAllHistory = useCallback(
    async (channelId: number, oldestLoadedId: number | null) => {
      setLoadingHistory(true);
      try {
        let cursor = oldestLoadedId;
        let hasMore = true;
        let pages = 0;
        const MAX_PAGES = 20;
        const collected: ChatMessageView[] = [];
        while (hasMore && pages < MAX_PAGES) {
          const page = await fetchChatHistory(channelId, cursor, 100);
          pages += 1;
          if (page.messages.length === 0) {
            hasMore = false;
            break;
          }
          collected.unshift(...page.messages);
          cursor = page.messages[0].id;
          hasMore = page.has_more;
        }
        if (collected.length > 0) {
          setMessagesByChannel((prev) => {
            const existing = prev[channelId] ?? [];
            const seen = new Set(existing.map((m) => m.id));
            const older = collected.filter((m) => !seen.has(m.id));
            return { ...prev, [channelId]: [...older, ...existing] };
          });
        }
        setHasMoreByChannel((prev) => ({
          ...prev,
          [channelId]: hasMore,
        }));
      } catch (err) {
        setError(String(err));
      } finally {
        setLoadingHistory(false);
      }
    },
    []
  );

  const isPeerSpeaking = (peer: PeerView): boolean => {
    if (peer.session_id === snapshot?.session_id) {
      return telemetry.local_speaking || peer.speaking;
    }
    return telemetry.speaking_session_ids.includes(peer.session_id) || peer.speaking;
  };

  const openSettingsTab = useCallback((tab: SettingsTab = "general") => {
    setSettingsInitialTab(tab);
    setSettingsOpen(true);
  }, []);

  const handleToggleTelemetry = async () => {
    if (!snapshot) return;
    try {
      const updated = await updateSettings({
        ...snapshot.settings,
        show_telemetry_overlay: !snapshot.settings.show_telemetry_overlay,
      });
      setSnapshot(updated);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleSplitterMouseDown = (e: ReactMouseEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    const startX = e.clientX;
    const startWidth = sidebarWidth;
    setDraggingSplitter(true);

    const onMove = (ev: MouseEvent) => {
      const next = Math.max(210, Math.min(380, startWidth + (ev.clientX - startX)));
      setSidebarWidth(next);
    };
    const onUp = () => {
      setDraggingSplitter(false);
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const inputPct = levelDbToPercent(telemetry.input_level_db);
  const currentVoiceChannel =
    snapshot?.channels.find((c) => c.id === snapshot.current_channel_id) ?? null;

  const titlebarSubtitle = isConnected
    ? `${selectedChannel ? `#${selectedChannel.name} · ` : ""}${snapshot?.server_name ?? "Connected"}`
    : isConnecting && snapshot?.connection.status === "connecting"
    ? `Reconnecting to ${snapshot.connection.server}...`
    : null;

  const windowTitle = titlebarSubtitle ? `Mumina — ${titlebarSubtitle}` : "Mumina";

  return (
    <div
      className={`aero-shell ${windowState.maximized ? "is-maximized" : ""} ${
        windowState.focused ? "" : "is-unfocused"
      }`}
    >
      <TitleBar
        subtitle={titlebarSubtitle}
        windowTitle={windowTitle}
        onWindowStateChange={setWindowState}
      />

      {updateCheck?.status === "available" && !updateBannerDismissed && (
        <div className="update-banner" role="status">
          <div className="update-banner-info">
            <DownloadIcon size={13} />
            <span>
              <strong>Mumina v{updateCheck.version}</strong> is available
              <span className="chat-time"> (currently v{updateCheck.current_version})</span>
              {serverRequiresUpdate && !updateInstalling ? " — the server needs it to reconnect" : ""}
              {updateInstalling && updateProgress
                ? updateProgress.total_bytes
                  ? ` — Downloading ${Math.min(
                      100,
                      Math.round(
                        (updateProgress.downloaded_bytes / updateProgress.total_bytes) * 100
                      )
                    )}%`
                  : ` — Downloading ${(updateProgress.downloaded_bytes / (1024 * 1024)).toFixed(1)} MB`
                : updateInstalling
                ? " — Downloading & verifying signature..."
                : updateError
                ? ` — ${updateError}`
                : ""}
            </span>
          </div>
          <div className="aero-toolbar-group">
            <button
              type="button"
              className="aero-btn aero-btn-xs aero-btn-primary"
              disabled={updateInstalling}
              data-tooltip={
                updateCheck.notes
                  ? `Download, verify Minisign signature, disconnect cleanly, and restart.\n\n${updateCheck.notes.slice(0, 320)}`
                  : "Download, verify Minisign signature, disconnect cleanly, and restart Mumina"
              }
              onClick={() => void handleInstallUpdate()}
            >
              {updateInstalling ? "Updating..." : "Update & Restart"}
            </button>
            <button
              type="button"
              className="aero-btn aero-btn-xs aero-btn-icon"
              disabled={updateInstalling}
              aria-label="Dismiss update banner"
              data-tooltip="Dismiss until next launch (you can still update from Settings → General)"
              onClick={() => setUpdateBannerDismissed(true)}
            >
              <CloseIcon size={10} />
            </button>
          </div>
        </div>
      )}

      {serverRequiresUpdate && updateCheck?.status !== "available" && (
        <div className="update-banner" role="status">
          <div className="update-banner-info">
            <DownloadIcon size={13} />
            <span>
              This server runs a newer version of Mumina. Update Mumina to reconnect
              {updateChecking ? " — checking for updates..." : " (Settings → General → Check for updates)."}
            </span>
          </div>
        </div>
      )}

      {snapshot?.settings.show_telemetry_overlay &&
        (isConnected || snapshot.loopback_active) && (
          <div className="telemetry-strip mono" aria-label="Live voice telemetry">
            <span
              className="telemetry-item"
              data-tooltip="Round-trip latency to the server over QUIC"
            >
              RTT: {rttDisplay !== null ? `${rttDisplay} ms` : "—"}
            </span>
            <span
              className="telemetry-item"
              data-tooltip="Average adaptive jitter buffer depth for incoming voice"
            >
              Jitter: {telemetry.jitter_ms.toFixed(1)} ms
            </span>
            <span
              className="telemetry-item"
              data-tooltip="Recent incoming voice datagram packet loss percentage"
            >
              Loss: {telemetry.packet_loss_pct.toFixed(1)}%
            </span>
            <span
              className="telemetry-item"
              data-tooltip="Outgoing / incoming voice throughput in kilobits per second"
            >
              TX/RX: {telemetry.tx_kbps.toFixed(1)} / {telemetry.rx_kbps.toFixed(1)} kbps
            </span>
            <span
              className="telemetry-item"
              data-tooltip="Active remote talkers currently mixed in your voice channel"
            >
              Talkers: {telemetry.active_talkers}
            </span>
            <span
              className="telemetry-item"
              data-tooltip="DPDFNet inference time per 10 ms audio hop (real-time factor target < 0.40)"
            >
              DPDFNet: {telemetry.denoiser_inference_ms.toFixed(2)} ms (RTF{" "}
              {(telemetry.denoiser_inference_ms / 10).toFixed(2)})
            </span>
            <span
              className="telemetry-item"
              data-tooltip="Post-denoiser RMS and peak microphone levels in dBFS"
            >
              Mic: {telemetry.input_level_db.toFixed(1)} / Peak{" "}
              {telemetry.input_peak_db.toFixed(1)} dB
            </span>
            <span
              className="telemetry-item"
              data-tooltip="Opus Packet Loss Concealment frames synthesized / packets dropped for arriving too late"
            >
              PLC/Late: {telemetry.plc_frames}/{telemetry.late_dropped}
            </span>
            {(snapshot.local_screen_sharing ||
              snapshot.watching_session_ids.length > 0 ||
              telemetry.video_tx_kbps > 0 ||
              telemetry.video_rx_kbps > 0) && (
              <span
                className="telemetry-item"
                data-tooltip="Screen-share TX/RX bitrate, frame rate, encode time, and dropped frames"
              >
                Video: {telemetry.video_tx_kbps.toFixed(0)}/{telemetry.video_rx_kbps.toFixed(0)} kbps (
                {telemetry.video_fps.toFixed(1)} fps
                {snapshot.local_screen_sharing
                  ? `, enc ${telemetry.video_encode_ms.toFixed(1)} ms, target ${telemetry.video_target_kbps} kbps`
                  : ""}
                {telemetry.video_dropped_frames > 0
                  ? `, ${telemetry.video_dropped_frames} dropped`
                  : ""}
                )
              </span>
            )}
          </div>
        )}

      <main className="aero-main">
        <aside className="aero-sidebar" style={{ width: sidebarWidth }}>
          <div className="sidebar-controls">
            <div className="sidebar-controls-row">
              <button
                type="button"
                className={`aero-pill sidebar-status-pill ${!isConnected ? "is-clickable" : ""}`}
                onClick={() => {
                  if (!isConnected && snapshot) setConnectOpen(true);
                }}
                data-tooltip-title="Server Connection"
                data-tooltip={
                  isConnected
                    ? `Connected to ${snapshot?.server_name ?? "server"} over QUIC / TLS 1.3${
                        rttDisplay !== null ? ` (${rttDisplay} ms RTT)` : ""
                      }`
                    : isConnecting && snapshot?.connection.status === "connecting"
                    ? `Reconnecting to ${snapshot.connection.server} with exponential backoff...`
                    : "Not connected to any server. Click to open the Connect dialog."
                }
              >
                <span
                  className={`led ${
                    isConnected ? "led-online" : isConnecting ? "led-warn" : "led-offline"
                  }`}
                />
                <span className="aero-pill-text">
                  {isConnected
                    ? `${snapshot?.server_name ?? "Connected"}${
                        rttDisplay !== null ? ` (${rttDisplay} ms)` : ""
                      }`
                    : isConnecting && snapshot?.connection.status === "connecting"
                    ? `Reconnecting (${snapshot.connection.server})...`
                    : "Disconnected"}
                </span>
              </button>

              <button
                type="button"
                className={`aero-btn aero-btn-icon ${
                  snapshot?.settings.show_telemetry_overlay ? "is-active" : ""
                }`}
                disabled={!snapshot}
                aria-label="Toggle telemetry overlay"
                aria-pressed={Boolean(snapshot?.settings.show_telemetry_overlay)}
                data-tooltip-title="Live Telemetry Strip"
                data-tooltip={
                  snapshot?.settings.show_telemetry_overlay
                    ? "Hide live RTT, jitter, packet loss, bitrate, and DPDFNet timing strip"
                    : "Show live RTT, jitter, packet loss, bitrate, and DPDFNet timing strip when connected or in loopback"
                }
                onClick={() => void handleToggleTelemetry()}
              >
                <TelemetryIcon size={13} />
              </button>
            </div>

            <div className="sidebar-controls-row sidebar-controls-actions">
              {isConnected ? (
                <button
                  type="button"
                  className="aero-btn"
                  data-tooltip="Disconnect from the current Mumina server"
                  onClick={() => void handleDisconnect()}
                >
                  <DisconnectIcon size={13} />
                  <span>Disconnect</span>
                </button>
              ) : (
                <button
                  type="button"
                  className="aero-btn aero-btn-primary"
                  data-tooltip="Connect to a Mumina server using bookmarks or an invite URI"
                  onClick={() => setConnectOpen(true)}
                  disabled={!snapshot}
                >
                  <ConnectIcon size={13} />
                  <span>Connect...</span>
                </button>
              )}

              <button
                type="button"
                className="aero-btn"
                data-tooltip="Configure audio devices, PTT/VAD, DPDFNet, screen share, and advanced settings"
                onClick={() => openSettingsTab("general")}
                disabled={!snapshot}
              >
                <SettingsIcon size={13} />
                <span>Settings...</span>
              </button>
            </div>

            {snapshot?.loopback_active && (
              <button
                type="button"
                className="aero-pill sidebar-status-pill is-clickable"
                onClick={() =>
                  openSettingsTab(snapshot.settings.advanced_mode ? "dpdfnet" : "audio_basic")
                }
                data-tooltip-title="Loopback Self-Test Active"
                data-tooltip="Your microphone is routed locally through DPDFNet for testing. Click to open Audio Settings."
              >
                <span className="led led-warn" />
                <span className="aero-pill-text">Loopback Self-Test</span>
              </button>
            )}
          </div>

          <div
            className="aero-section-header"
            data-tooltip={
              isConnected
                ? "Channels on this server · Right-click anywhere here for channel actions"
                : "Connect to a server to view voice & text channels"
            }
            onContextMenu={(e) => {
              if (!isConnected) return;
              e.preventDefault();
              setContextMenu({
                x: e.clientX,
                y: e.clientY,
                target: { kind: "channel-area" },
              });
            }}
          >
            <span className="aero-section-header-title">
              {isConnected ? `Channels (${snapshot?.peers.length ?? 0} online)` : "Channels"}
            </span>
            {isConnected && (
              <button
                type="button"
                className="aero-btn aero-btn-xs aero-btn-icon"
                aria-label="Create channel"
                data-tooltip="Create a new voice & text channel"
                onClick={() => setChannelDialog({ kind: "create" })}
              >
                <PlusIcon size={11} />
              </button>
            )}
          </div>

          <div
            className="channel-tree"
            onScroll={() => setContextMenu(null)}
            onContextMenu={(e) => {
              if (!isConnected) return;
              e.preventDefault();
              setContextMenu({
                x: e.clientX,
                y: e.clientY,
                target: { kind: "channel-area" },
              });
            }}
          >
            {!isConnected && (
              <div className="sidebar-empty">
                Not connected. Click <strong>Connect...</strong> above to join a Mumina server.
              </div>
            )}

            {isConnected &&
              snapshot?.channels.map((ch) => {
                const peersInChannel = snapshot.peers.filter(
                  (p) => p.channel_id === ch.id
                );
                const isJoined = snapshot.current_channel_id === ch.id;
                const unread = unreadByChannel[ch.id] ?? 0;
                return (
                  <div key={ch.id}>
                    <div
                      className={`channel-row ${
                        selectedChannelId === ch.id ? "is-selected" : ""
                      } ${isJoined ? "is-joined" : ""}`}
                      onContextMenu={(e) => {
                        e.preventDefault();
                        e.stopPropagation();
                        setContextMenu({
                          x: e.clientX,
                          y: e.clientY,
                          target: { kind: "channel", channelId: ch.id },
                        });
                      }}
                    >
                      <button
                        type="button"
                        className="channel-item"
                        onClick={() => setSelectedChannelId(ch.id)}
                        onDoubleClick={() => void handleJoinChannel(ch.id)}
                        data-tooltip-title={`#${ch.name}${isJoined ? " (In Voice)" : ""}`}
                        data-tooltip={
                          ch.description
                            ? `${ch.description}\nClick for chat · Double-click to join voice · Right-click for options`
                            : "Click to view chat · Double-click to join voice · Right-click for options"
                        }
                      >
                        <ChannelVoiceIcon size={13} className="channel-icon" />
                        <span className="channel-name">{ch.name}</span>
                        {peersInChannel.length > 0 && (
                          <span
                            className="channel-count mono"
                            data-tooltip={`${peersInChannel.length} user${
                              peersInChannel.length === 1 ? "" : "s"
                            } in voice`}
                          >
                            {peersInChannel.length}
                          </span>
                        )}
                        {snapshot.watch_parties.some((p) => p.channel_id === ch.id) && (
                          <span
                            className="channel-party-badge mono"
                            data-tooltip={`Watch party: ${
                              snapshot.watch_parties.find((p) => p.channel_id === ch.id)?.media
                                .filename ?? ""
                            }\nJoin the channel to watch along`}
                          >
                            PARTY
                          </span>
                        )}
                        {unread > 0 && (
                          <span
                            className="unread-badge"
                            data-tooltip={`${unread} unread message${unread === 1 ? "" : "s"}`}
                          >
                            {unread}
                          </span>
                        )}
                      </button>
                      {!isJoined && (
                        <button
                          type="button"
                          className="aero-btn aero-btn-xs"
                          data-tooltip={`Join voice in #${ch.name}`}
                          onClick={() => void handleJoinChannel(ch.id)}
                        >
                          Join
                        </button>
                      )}
                    </div>

                    {peersInChannel.length > 0 && (
                      <div className="channel-peers">
                        {peersInChannel.map((peer) => {
                          const isSelf = peer.session_id === snapshot.session_id;
                          const speaking = isPeerSpeaking(peer);
                          const isWatching = snapshot.watching_session_ids.includes(
                            peer.session_id
                          );
                          return (
                            <div
                              key={peer.session_id}
                              className={`peer-row is-clickable ${speaking ? "is-speaking" : ""}`}
                              onContextMenu={(e) => {
                                e.preventDefault();
                                e.stopPropagation();
                                setContextMenu({
                                  x: e.clientX,
                                  y: e.clientY,
                                  target: { kind: "peer", sessionId: peer.session_id },
                                });
                              }}
                              data-tooltip-title={`${peer.nickname}${isSelf ? " (you)" : ""}`}
                              data-tooltip={`${
                                isSelf
                                  ? "Right-click for audio & voice options"
                                  : "Right-click for per-user volume, local mute & options"
                              }\nFingerprint: ${peer.pubkey_fingerprint}`}
                            >
                              <span
                                className={`led ${speaking ? "led-online" : "led-offline"}`}
                              />
                              <span className="peer-name">
                                {peer.nickname}
                                {isSelf ? " (you)" : ""}
                              </span>
                              <span className="peer-badges mono">
                                {peer.screen_sharing && !isSelf && (
                                  <button
                                    type="button"
                                    className={`peer-badge-live ${
                                      isWatching ? "is-watching" : ""
                                    }`}
                                    data-tooltip={
                                      isWatching
                                        ? `Click to stop watching ${peer.nickname}'s screen share`
                                        : `Click to watch ${peer.nickname}'s screen share`
                                    }
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      void handleWatchScreenShare(peer.session_id, !isWatching);
                                    }}
                                  >
                                    LIVE
                                  </button>
                                )}
                                {peer.screen_sharing && isSelf && (
                                  <span
                                    className="peer-badge-live is-self"
                                    data-tooltip="You are broadcasting your screen to this channel"
                                  >
                                    LIVE
                                  </span>
                                )}
                                {peer.is_bot && (
                                  <span
                                    className="peer-tag is-bot"
                                    data-tooltip="Automated bot (mumina-bot)"
                                  >
                                    BOT
                                  </span>
                                )}
                                {peer.is_admin && (
                                  <span
                                    className="peer-tag is-admin"
                                    data-tooltip="Server Administrator"
                                  >
                                    A
                                  </span>
                                )}
                                {peer.server_muted && (
                                  <span
                                    className="peer-tag is-muted"
                                    data-tooltip="Server-muted by an administrator"
                                  >
                                    SM
                                  </span>
                                )}
                                {peer.self_muted && (
                                  <span
                                    className="peer-tag is-muted"
                                    data-tooltip="Microphone muted"
                                  >
                                    M
                                  </span>
                                )}
                                {peer.self_deafened && (
                                  <span
                                    className="peer-tag is-muted"
                                    data-tooltip="Deafened (voice input and output muted)"
                                  >
                                    D
                                  </span>
                                )}
                                {peer.local_muted && (
                                  <span
                                    className="peer-tag is-muted"
                                    data-tooltip="Muted locally by you"
                                  >
                                    LM
                                  </span>
                                )}
                                {!isSelf && peer.local_volume_pct !== 100 && (
                                  <span
                                    className="peer-tag"
                                    data-tooltip={`Local playback volume: ${peer.local_volume_pct}%`}
                                  >
                                    {peer.local_volume_pct}%
                                  </span>
                                )}
                              </span>
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>
                );
              })}

            {isConnected &&
              snapshot &&
              snapshot.peers.some((p) => p.channel_id === null) && (
                <div className="lobby-unassigned">
                  <div className="lobby-unassigned-title">In Lobby (No Voice)</div>
                  {snapshot.peers
                    .filter((p) => p.channel_id === null)
                    .map((peer) => {
                      const isSelf = peer.session_id === snapshot.session_id;
                      return (
                        <div
                          key={peer.session_id}
                          className="peer-row is-clickable"
                          onContextMenu={(e) => {
                            e.preventDefault();
                            e.stopPropagation();
                            setContextMenu({
                              x: e.clientX,
                              y: e.clientY,
                              target: { kind: "peer", sessionId: peer.session_id },
                            });
                          }}
                          data-tooltip-title={`${peer.nickname}${isSelf ? " (you)" : ""}`}
                          data-tooltip={`${
                            isSelf
                              ? "Right-click for audio options"
                              : "Right-click for per-user volume & options"
                          }\nFingerprint: ${peer.pubkey_fingerprint}`}
                        >
                          <span className="led led-offline" />
                          <span className="peer-name">
                            {peer.nickname}
                            {isSelf ? " (you)" : ""}
                          </span>
                          <span className="peer-badges mono">
                            {peer.is_bot && (
                              <span
                                className="peer-tag is-bot"
                                data-tooltip="Automated bot (mumina-bot)"
                              >
                                BOT
                              </span>
                            )}
                            {peer.is_admin && (
                              <span
                                className="peer-tag is-admin"
                                data-tooltip="Server Administrator"
                              >
                                A
                              </span>
                            )}
                            {peer.local_muted && (
                              <span
                                className="peer-tag is-muted"
                                data-tooltip="Muted locally by you"
                              >
                                LM
                              </span>
                            )}
                            {!isSelf && peer.local_volume_pct !== 100 && (
                              <span
                                className="peer-tag"
                                data-tooltip={`Local playback volume: ${peer.local_volume_pct}%`}
                              >
                                {peer.local_volume_pct}%
                              </span>
                            )}
                          </span>
                        </div>
                      );
                    })}
                </div>
              )}
          </div>

          <div className="voice-dock">
            <div className="voice-dock-status">
              <span
                className="voice-dock-channel"
                data-tooltip={
                  currentVoiceChannel
                    ? `Connected to voice channel #${currentVoiceChannel.name}`
                    : isConnected
                    ? "Connected to server text chat; double-click a channel to join voice"
                    : "Voice idle (not connected)"
                }
              >
                <span
                  className={`led ${
                    currentVoiceChannel
                      ? telemetry.local_speaking
                        ? "led-online"
                        : "led-warn"
                      : "led-offline"
                  }`}
                />
                <span>
                  {currentVoiceChannel
                    ? `Voice: #${currentVoiceChannel.name}`
                    : isConnected
                    ? "Voice: Lobby"
                    : "Voice: Idle"}
                </span>
              </span>
              <button
                type="button"
                className="voice-mode-chip mono"
                disabled={!snapshot}
                onClick={() =>
                  openSettingsTab(snapshot?.settings.advanced_mode ? "vad_ptt" : "audio_basic")
                }
                data-tooltip-title={
                  snapshot?.settings.voice_mode === "voice_activity"
                    ? "Voice Activity Detection (VAD)"
                    : "Push-to-Talk (PTT)"
                }
                data-tooltip={
                  snapshot?.settings.voice_mode === "voice_activity"
                    ? `Transmits automatically above ${
                        snapshot?.settings.vad_open_threshold_db ?? -36
                      } dBFS. Click to adjust threshold.`
                    : `Hold ${
                        snapshot?.settings.ptt_hotkey ?? "ControlLeft"
                      } to transmit. Click to change keybind or switch to VAD.`
                }
              >
                {snapshot?.settings.voice_mode === "voice_activity"
                  ? `VAD ${snapshot?.settings.vad_open_threshold_db ?? -36} dB`
                  : `PTT ${snapshot?.settings.ptt_hotkey ?? "Ctrl"}`}
              </button>
            </div>

            <div
              className="input-meter"
              data-tooltip={`Live microphone level: ${telemetry.input_level_db.toFixed(
                1
              )} dBFS (Peak ${telemetry.input_peak_db.toFixed(1)} dBFS) — green when transmitting`}
            >
              <div
                className={`input-meter-fill ${
                  telemetry.local_speaking ? "is-speaking" : ""
                }`}
                style={{ width: `${inputPct}%` }}
              />
            </div>

            {snapshot?.audio_error && (
              <div className="voice-audio-warn">{snapshot.audio_error}</div>
            )}

            <div className="voice-dock-row">
              <button
                type="button"
                className={`aero-btn aero-btn-danger ${
                  snapshot?.self_muted ? "is-active" : ""
                }`}
                disabled={!isConnected}
                data-tooltip={
                  !isConnected
                    ? "Connect to a server to mute or unmute your microphone"
                    : snapshot?.self_muted
                    ? "Unmute your microphone"
                    : "Mute your microphone"
                }
                onClick={() => void handleToggleMute()}
              >
                {snapshot?.self_muted ? <MicOffIcon size={13} /> : <MicIcon size={13} />}
                <span>{snapshot?.self_muted ? "Unmute" : "Mute"}</span>
              </button>
              <button
                type="button"
                className={`aero-btn aero-btn-danger ${
                  snapshot?.self_deafened ? "is-active" : ""
                }`}
                disabled={!isConnected}
                data-tooltip={
                  !isConnected
                    ? "Connect to a server to deafen audio"
                    : snapshot?.self_deafened
                    ? "Undeafen and restore incoming voice audio"
                    : "Deafen (silence all incoming voice and mute your microphone)"
                }
                onClick={() => void handleToggleDeafen()}
              >
                {snapshot?.self_deafened ? (
                  <HeadphonesOffIcon size={13} />
                ) : (
                  <HeadphonesIcon size={13} />
                )}
                <span>{snapshot?.self_deafened ? "Undeafen" : "Deafen"}</span>
              </button>
            </div>

            {isConnected && snapshot?.current_channel_id !== null && (
              <div className="voice-dock-row">
                {snapshot?.local_screen_sharing ? (
                  <button
                    type="button"
                    className="aero-btn aero-btn-danger is-active"
                    data-tooltip="Stop broadcasting your screen to this channel"
                    onClick={() => void handleStopScreenShare()}
                  >
                    <ScreenIcon size={13} />
                    <span>Stop Share</span>
                  </button>
                ) : (
                  <button
                    type="button"
                    className="aero-btn aero-btn-primary"
                    data-tooltip="Share a display or window with peers in this voice channel"
                    onClick={() => setScreenShareDialogOpen(true)}
                  >
                    <ScreenIcon size={13} />
                    <span>Share Screen...</span>
                  </button>
                )}
                <button
                  type="button"
                  className="aero-btn"
                  data-tooltip="Leave the voice channel while staying connected to text chat"
                  onClick={() => void handleLeaveVoice()}
                >
                  <PhoneOffIcon size={13} />
                  <span>Leave Voice</span>
                </button>
              </div>
            )}
          </div>
        </aside>

        <div
          className={`aero-splitter ${draggingSplitter ? "is-dragging" : ""}`}
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize channel sidebar"
          data-tooltip="Drag to resize sidebar · Double-click to reset width"
          onMouseDown={handleSplitterMouseDown}
          onDoubleClick={() => setSidebarWidth(256)}
        />

        <div className="aero-workspace">
          {isConnected && snapshot && (
            <ScreenSharePane
              localSessionId={snapshot.session_id}
              peers={snapshot.peers}
              activeScreenShares={snapshot.active_screen_shares}
              localScreenSharing={snapshot.local_screen_sharing}
              localShareEncoder={snapshot.local_share_encoder}
              screenShareNotice={snapshot.screen_share_notice}
              watchingSessionIds={snapshot.watching_session_ids}
              localVideoPreview={snapshot.local_video_preview}
              settings={snapshot.settings}
              telemetry={telemetry}
              expanded={screenStageExpanded}
              onToggleExpanded={() => setScreenStageExpanded((prev) => !prev)}
              onWatch={(pid, watch) => void handleWatchScreenShare(pid, watch)}
              onStopSharing={() => void handleStopScreenShare()}
              onToggleLocalPreview={(en) => void handleToggleLocalPreview(en)}
            />
          )}

          {!(
            screenStageExpanded &&
            ((snapshot?.watching_session_ids.length ?? 0) > 0 ||
              (snapshot?.local_screen_sharing !== null && snapshot?.local_video_preview))
          ) && (
            <ChatPane
              isConnected={isConnected}
              serverName={snapshot?.server_name ?? null}
              nickname={snapshot?.settings.nickname ?? "Guest"}
              maxUploadBytes={snapshot?.max_upload_bytes ?? null}
              hotkeyStatus={snapshot?.hotkey_status ?? null}
              selectedChannel={selectedChannel}
              messages={
                selectedChannel ? messagesByChannel[selectedChannel.id] ?? [] : []
              }
              hasMore={
                selectedChannel ? Boolean(hasMoreByChannel[selectedChannel.id]) : false
              }
              loadingHistory={loadingHistory}
              error={error}
              onClearError={() => setError(null)}
              onReportError={(msg) => setError(msg)}
              onLoadOlder={handleLoadOlder}
              onLoadAllHistory={handleLoadAllHistory}
              onOpenConnect={snapshot ? () => setConnectOpen(true) : undefined}
              onOpenSettings={snapshot ? () => openSettingsTab("audio_basic") : undefined}
              botFingerprints={botFingerprints}
              onWatchTogether={
                isConnected && snapshot?.current_channel_id != null
                  ? handleWatchTogether
                  : undefined
              }
              drawGames={snapshot?.draw_games}
              myDrawGameChannelId={snapshot?.draw_game_channel_id ?? null}
              onOpenDrawGame={isConnected ? handleOpenDrawGame : undefined}
            />
          )}
        </div>
      </main>

      {currentParty && snapshot && (
        <WatchPartyWindow
          party={currentParty}
          peers={snapshot.peers}
          localSessionId={snapshot.session_id}
          onError={(msg) => setError(msg)}
        />
      )}

      {contextMenu && snapshot && isConnected && (
        <ContextMenu
          menu={contextMenu}
          snapshot={snapshot}
          onClose={() => setContextMenu(null)}
          onJoinChannel={(channelId) => void handleJoinChannel(channelId)}
          onLeaveVoice={() => void handleLeaveVoice()}
          onSelectChannel={(channelId) => setSelectedChannelId(channelId)}
          onCreateChannel={() => setChannelDialog({ kind: "create" })}
          onEditChannel={(channel) => setChannelDialog({ kind: "edit", channel })}
          onDeleteChannel={(channel) => setChannelDialog({ kind: "delete", channel })}
          onSetPeerVolume={handleSetPeerVolume}
          onToggleMute={() => void handleToggleMute()}
          onToggleDeafen={() => void handleToggleDeafen()}
          onOpenScreenShare={() => setScreenShareDialogOpen(true)}
          onStopScreenShare={() => void handleStopScreenShare()}
          onWatchScreenShare={(pid, watch) => void handleWatchScreenShare(pid, watch)}
          onOpenSettings={() => openSettingsTab("audio_basic")}
          onCopyFingerprint={handleCopyFingerprint}
        />
      )}

      {screenShareDialogOpen && snapshot && isConnected && (
        <ScreenShareDialog
          settings={snapshot.settings}
          onStart={handleStartScreenShare}
          onClose={() => setScreenShareDialogOpen(false)}
        />
      )}

      {channelDialog && snapshot && isConnected && (
        <ChannelDialog
          mode={channelDialog}
          onCreate={handleCreateChannel}
          onUpdate={handleUpdateChannel}
          onDelete={handleDeleteChannel}
          onClose={() => setChannelDialog(null)}
        />
      )}

      {connectOpen && snapshot && (
        <ConnectDialog
          bookmarks={snapshot.settings.bookmarks}
          onConnected={(next) => setSnapshot(next)}
          onClose={() => setConnectOpen(false)}
        />
      )}

      {settingsOpen && snapshot && (
        <SettingsDialog
          initialSettings={snapshot.settings}
          initialTab={settingsInitialTab}
          appVersion={snapshot.app_version}
          updateCheck={updateCheck}
          updateChecking={updateChecking}
          updateInstalling={updateInstalling}
          updateProgress={updateProgress}
          updateError={updateError}
          onCheckForUpdate={() => handleCheckForUpdate(false)}
          onInstallUpdate={handleInstallUpdate}
          devices={snapshot.devices}
          identityFingerprint={snapshot.identity_fingerprint}
          denoiserStatus={snapshot.denoiser_status}
          models={snapshot.models}
          loopbackActive={snapshot.loopback_active}
          loopbackPlayback={snapshot.loopback_playback}
          voiceActive={snapshot.current_channel_id !== null}
          modelAutoInstall={snapshot.model_auto_install}
          audioError={snapshot.audio_error}
          telemetry={telemetry}
          hotkeyStatus={snapshot.hotkey_status}
          onRefreshDevices={handleRefreshDevices}
          onDownloadModel={handleDownloadModel}
          onDeleteModel={handleDeleteModel}
          onToggleLoopback={handleToggleLoopback}
          onSetMicTest={handleSetMicTest}
          onIdentityImported={(next) => setSnapshot(next)}
          onSave={handleSaveSettings}
          onClose={() => setSettingsOpen(false)}
        />
      )}

      <TooltipLayer />
    </div>
  );
}
