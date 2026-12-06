import { useCallback, useEffect, useRef, useState } from "react";
import { ChannelDialog, type ChannelDialogMode } from "./ChannelDialog";
import { ChatPane } from "./ChatPane";
import { ConnectDialog } from "./ConnectDialog";
import { ContextMenu, type ContextMenuState } from "./ContextMenu";
import {
  createChannel,
  deleteChannel,
  deleteModel,
  disconnectServer,
  downloadModel,
  fetchChatHistory,
  getState,
  joinChannel,
  listAudioDevices,
  setDeafen,
  setLocalVideoPreview,
  setLoopbackTest,
  setManualPtt,
  setMute,
  setPeerVolume,
  startScreenShare,
  stopScreenShare,
  subscribeChatDeleted,
  subscribeChatError,
  subscribeChatMessage,
  subscribeChatUpdated,
  subscribeState,
  subscribeTelemetry,
  updateChannel,
  updateSettings,
  watchScreenShare,
} from "./ipc";
import { ScreenShareDialog } from "./ScreenShareDialog";
import { ScreenSharePane } from "./ScreenSharePane";
import { SettingsDialog } from "./SettingsDialog";
import type {
  ChatMessageView,
  ClientSettings,
  ClientSnapshot,
  PeerView,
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
  const [screenShareDialogOpen, setScreenShareDialogOpen] = useState(false);
  const [screenStageExpanded, setScreenStageExpanded] = useState(false);
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
  const [channelDialog, setChannelDialog] = useState<ChannelDialogMode | null>(null);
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

  const selectedChannelIdRef = useRef<number | null>(null);
  const loadedChannelsRef = useRef<Set<number>>(new Set());
  const peerVolSeqRef = useRef<number>(0);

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

    return () => {
      mounted = false;
      unlistenState?.();
      unlistenTelemetry?.();
      unlistenChatMsg?.();
      unlistenChatUpd?.();
      unlistenChatDel?.();
      unlistenChatErr?.();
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
      const clamped = Math.max(0, Math.min(200, Math.round(volumePct)));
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
    updatedSettings: ClientSettings | null
  ) => {
    setError(null);
    if (updatedSettings) {
      const saved = await updateSettings(updatedSettings);
      setSnapshot(saved);
    }
    const next = await startScreenShare(sourceId);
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

  const denoiserLabel = () => {
    if (!snapshot) return "Loading...";
    const install = snapshot.model_auto_install;
    if (install.kind === "installing" && snapshot.denoiser_status.kind !== "dpdf_net_active") {
      return install.source === "bundled"
        ? "DPDFNet: Installing bundled model..."
        : `DPDFNet: Downloading model (${(install.expected_size_bytes / (1024 * 1024)).toFixed(1)} MB)...`;
    }
    if (install.kind === "failed" && snapshot.denoiser_status.kind === "model_missing") {
      return "DPDFNet: Model install failed (see Settings)";
    }
    switch (snapshot.denoiser_status.kind) {
      case "bypassed":
        return "Denoiser: Bypass";
      case "dpdf_net_active":
        return `DPDFNet: ${snapshot.denoiser_status.model}`;
      case "model_missing":
        return "DPDFNet: Weights Missing";
      case "load_error":
        return "DPDFNet: Load Error";
    }
  };

  const denoiserLedClass = () => {
    if (!snapshot) return "led-offline";
    switch (snapshot.denoiser_status.kind) {
      case "dpdf_net_active":
        return "led-online";
      case "model_missing":
      case "load_error":
        return "led-warn";
      case "bypassed":
        return "led-offline";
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

  const isPeerSpeaking = (peer: PeerView): boolean => {
    if (peer.session_id === snapshot?.session_id) {
      return telemetry.local_speaking || peer.speaking;
    }
    return telemetry.speaking_session_ids.includes(peer.session_id) || peer.speaking;
  };

  const inputPct = levelDbToPercent(telemetry.input_level_db);

  return (
    <div className="aero-shell">
      <header className="aero-toolbar">
        <div className="aero-toolbar-group">
          <span className="aero-brand">Mumina</span>
          <span className="aero-pill">
            <span
              className={`led ${
                isConnected ? "led-online" : isConnecting ? "led-warn" : "led-offline"
              }`}
            />
            {isConnected
              ? `${snapshot?.server_name ?? "Connected"}${
                  rttDisplay !== null ? ` (${rttDisplay} ms)` : ""
                }`
              : isConnecting && snapshot?.connection.status === "connecting"
              ? `Reconnecting (${snapshot.connection.server})...`
              : "Disconnected"}
          </span>
          <span className="aero-pill">
            <span className={`led ${denoiserLedClass()}`} />
            {denoiserLabel()}
          </span>
          {snapshot?.loopback_active && (
            <span className="aero-pill">
              <span className="led led-warn" />
              Loopback Self-Test
            </span>
          )}
        </div>

        <div className="aero-toolbar-group">
          {isConnected ? (
            <button
              type="button"
              className="aero-btn"
              onClick={() => void handleDisconnect()}
            >
              Disconnect
            </button>
          ) : (
            <button
              type="button"
              className="aero-btn aero-btn-primary"
              onClick={() => setConnectOpen(true)}
              disabled={!snapshot}
            >
              Connect...
            </button>
          )}
          <button
            type="button"
            className="aero-btn"
            onClick={() => setSettingsOpen(true)}
            disabled={!snapshot}
          >
            Settings...
          </button>
        </div>
      </header>

      {snapshot?.settings.show_telemetry_overlay &&
        (isConnected || snapshot.loopback_active) && (
          <div className="telemetry-strip mono" aria-label="Live voice telemetry">
            <span className="telemetry-item">
              RTT: {rttDisplay !== null ? `${rttDisplay} ms` : "—"}
            </span>
            <span className="telemetry-item">
              Jitter: {telemetry.jitter_ms.toFixed(1)} ms
            </span>
            <span className="telemetry-item">
              Loss: {telemetry.packet_loss_pct.toFixed(1)}%
            </span>
            <span className="telemetry-item">
              TX/RX: {telemetry.tx_kbps.toFixed(1)} / {telemetry.rx_kbps.toFixed(1)} kbps
            </span>
            <span className="telemetry-item">
              Talkers: {telemetry.active_talkers}
            </span>
            <span className="telemetry-item">
              DPDFNet: {telemetry.denoiser_inference_ms.toFixed(2)} ms (RTF{" "}
              {(telemetry.denoiser_inference_ms / 10).toFixed(2)})
            </span>
            <span className="telemetry-item">
              Mic: {telemetry.input_level_db.toFixed(1)} / Peak{" "}
              {telemetry.input_peak_db.toFixed(1)} dB
            </span>
            <span className="telemetry-item">
              PLC/Late: {telemetry.plc_frames}/{telemetry.late_dropped}
            </span>
            {(snapshot.local_screen_sharing ||
              snapshot.watching_session_ids.length > 0 ||
              telemetry.video_tx_kbps > 0 ||
              telemetry.video_rx_kbps > 0) && (
              <span className="telemetry-item">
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
        <aside className="aero-sidebar">
          <div
            className="aero-section-header"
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
            {isConnected ? `Channels (${snapshot?.peers.length ?? 0} online)` : "Channels"}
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
                Not connected. Click <strong>Connect...</strong> to join a Mumina server.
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
                      }`}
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
                        title={
                          ch.description
                            ? `${ch.description} — Double-click to join; right-click for options`
                            : "Double-click to join voice; right-click for options"
                        }
                      >
                        <span>{isJoined ? "[*]" : "[V]"}</span>
                        <span style={{ flex: 1 }}>{ch.name}</span>
                        {unread > 0 && (
                          <span className="unread-badge">{unread}</span>
                        )}
                      </button>
                      {!isJoined && (
                        <button
                          type="button"
                          className="aero-btn aero-btn-xs"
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
                              title={
                                isSelf
                                  ? `Right-click for audio options (${peer.pubkey_fingerprint})`
                                  : `Right-click for volume & options (${peer.pubkey_fingerprint})`
                              }
                            >
                              <span
                                className={`led ${
                                  speaking ? "led-online" : "led-offline"
                                }`}
                              />
                              <span style={{ flex: 1 }}>
                                {peer.nickname}
                                {isSelf ? " (you)" : ""}
                              </span>
                              <span className="peer-badges mono">
                                {peer.screen_sharing && !isSelf && (
                                  <button
                                    type="button"
                                    className={`peer-badge-live ${
                                      snapshot.watching_session_ids.includes(peer.session_id)
                                        ? "is-watching"
                                        : ""
                                    }`}
                                    title={
                                      snapshot.watching_session_ids.includes(peer.session_id)
                                        ? "Stop watching screen share"
                                        : "Click to watch screen share"
                                    }
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      void handleWatchScreenShare(
                                        peer.session_id,
                                        !snapshot.watching_session_ids.includes(peer.session_id)
                                      );
                                    }}
                                  >
                                    LIVE
                                  </button>
                                )}
                                {peer.screen_sharing && isSelf && (
                                  <span className="peer-badge-live is-self">LIVE</span>
                                )}
                                {peer.is_admin ? "[A]" : ""}
                                {peer.server_muted ? "[SM]" : ""}
                                {peer.self_muted ? "[M]" : ""}
                                {peer.self_deafened ? "[D]" : ""}
                                {peer.local_muted ? "[LM]" : ""}
                                {!isSelf && peer.local_volume_pct !== 100
                                  ? ` ${peer.local_volume_pct}%`
                                  : ""}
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
                          title={
                            isSelf
                              ? `Right-click for audio options (${peer.pubkey_fingerprint})`
                              : `Right-click for volume & options (${peer.pubkey_fingerprint})`
                          }
                        >
                          <span className="led led-offline" />
                          <span style={{ flex: 1 }}>
                            {peer.nickname}
                            {isSelf ? " (you)" : ""}
                          </span>
                          <span className="peer-badges mono">
                            {peer.is_admin ? "[A]" : ""}
                            {peer.local_muted ? "[LM]" : ""}
                            {!isSelf && peer.local_volume_pct !== 100
                              ? ` ${peer.local_volume_pct}%`
                              : ""}
                          </span>
                        </div>
                      );
                    })}
                </div>
              )}
          </div>

          <div className="voice-dock">
            <div className="voice-meta">
              <span>
                {snapshot?.settings.voice_mode === "voice_activity"
                  ? "Mode: VAD"
                  : "Mode: PTT"}
              </span>
              <span className="mono">
                {snapshot?.settings.voice_mode === "push_to_talk"
                  ? snapshot.settings.ptt_hotkey
                  : `${snapshot?.settings.vad_open_threshold_db ?? -36} dB`}
              </span>
            </div>

            <div className="input-meter" title={`Mic level: ${telemetry.input_level_db.toFixed(1)} dBFS`}>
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
                onClick={() => void handleToggleMute()}
              >
                {snapshot?.self_muted ? "Unmute" : "Mute"}
              </button>
              <button
                type="button"
                className={`aero-btn aero-btn-danger ${
                  snapshot?.self_deafened ? "is-active" : ""
                }`}
                disabled={!isConnected}
                onClick={() => void handleToggleDeafen()}
              >
                {snapshot?.self_deafened ? "Undeafen" : "Deafen"}
              </button>
            </div>

            {isConnected && snapshot?.current_channel_id !== null && (
              <div className="voice-dock-row">
                {snapshot?.local_screen_sharing ? (
                  <button
                    type="button"
                    className="aero-btn aero-btn-danger is-active"
                    onClick={() => void handleStopScreenShare()}
                  >
                    Stop Share
                  </button>
                ) : (
                  <button
                    type="button"
                    className="aero-btn aero-btn-primary"
                    onClick={() => setScreenShareDialogOpen(true)}
                  >
                    Share Screen...
                  </button>
                )}
                <button
                  type="button"
                  className="aero-btn"
                  onClick={() => void handleLeaveVoice()}
                >
                  Leave Voice
                </button>
              </div>
            )}
          </div>
        </aside>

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
            />
          )}
        </div>
      </main>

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
          onOpenSettings={() => setSettingsOpen(true)}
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
    </div>
  );
}
