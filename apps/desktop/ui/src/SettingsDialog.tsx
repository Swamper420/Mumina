import { useEffect, useState } from "react";
import { CloseIcon, RefreshIcon } from "./Icons";
import {
  exportDiagnosticBundle,
  exportIdentityKey,
  getLogDir,
  importIdentityKey,
  openLogFolder,
} from "./ipc";
import { ScreenShareSettings } from "./ScreenShareSettings";
import { VadHelper } from "./VadHelper";
import type {
  AudioDeviceInventory,
  ClientSettings,
  ClientSnapshot,
  DenoiserBackend,
  DenoiserStatus,
  DiagnosticBundleInfo,
  HotkeyBackendStatus,
  LinuxHotkeyMode,
  ModelAutoInstallState,
  ModelInstallStatus,
  OpusFrameDurationMs,
  ServerBookmark,
  UpdateCheckResult,
  UpdateDownloadProgress,
  VoiceActivationMode,
  VoiceTelemetry,
} from "./types";

function levelDbToPercent(db: number): number {
  if (!Number.isFinite(db) || db <= -70) return 0;
  return Math.max(0, Math.min(100, Math.round(((db + 70) / 70) * 100)));
}

function formatMb(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export type SettingsTab =
  | "general"
  | "audio_basic"
  | "screen_share"
  | "audio_io"
  | "dpdfnet"
  | "vad_ptt"
  | "opus_jitter"
  | "network"
  | "identity"
  | "diagnostics";

const BASIC_TABS: SettingsTab[] = ["general", "audio_basic", "screen_share"];

interface SettingsDialogProps {
  initialSettings: ClientSettings;
  initialTab?: SettingsTab;
  appVersion: string;
  updateCheck: UpdateCheckResult | null;
  updateChecking: boolean;
  updateInstalling: boolean;
  updateProgress: UpdateDownloadProgress | null;
  updateError: string | null;
  onCheckForUpdate: () => Promise<void>;
  onInstallUpdate: () => Promise<void>;
  devices: AudioDeviceInventory;
  identityFingerprint: string;
  denoiserStatus: DenoiserStatus;
  models: ModelInstallStatus[];
  loopbackActive: boolean;
  loopbackPlayback: boolean;
  /** Voice engine running in a channel (live levels without the mic self-test). */
  voiceActive: boolean;
  modelAutoInstall: ModelAutoInstallState;
  audioError: string | null;
  telemetry: VoiceTelemetry;
  hotkeyStatus: HotkeyBackendStatus;
  onRefreshDevices: () => Promise<void>;
  onDownloadModel: (modelId: string) => Promise<void>;
  onDeleteModel: (modelId: string) => Promise<void>;
  onToggleLoopback: (enabled: boolean) => Promise<void>;
  onSetMicTest: (enabled: boolean, playback: boolean) => Promise<void>;
  onIdentityImported: (snapshot: ClientSnapshot) => void;
  onSave: (next: ClientSettings) => Promise<void>;
  onClose: () => void;
}

export function SettingsDialog({
  initialSettings,
  initialTab = "general",
  appVersion,
  updateCheck,
  updateChecking,
  updateInstalling,
  updateProgress,
  updateError,
  onCheckForUpdate,
  onInstallUpdate,
  devices,
  identityFingerprint,
  denoiserStatus,
  models,
  loopbackActive,
  loopbackPlayback,
  voiceActive,
  modelAutoInstall,
  audioError,
  telemetry,
  hotkeyStatus,
  onRefreshDevices,
  onDownloadModel,
  onDeleteModel,
  onToggleLoopback,
  onSetMicTest,
  onIdentityImported,
  onSave,
  onClose,
}: SettingsDialogProps) {
  const [draft, setDraft] = useState<ClientSettings>(initialSettings);
  const [tab, setTab] = useState<SettingsTab>(() =>
    initialSettings.advanced_mode || BASIC_TABS.includes(initialTab) ? initialTab : "general"
  );
  const [saving, setSaving] = useState(false);
  const [busyModelId, setBusyModelId] = useState<string | null>(null);
  const [modelError, setModelError] = useState<string | null>(null);
  const [capturingKey, setCapturingKey] = useState(false);
  const [newBmLabel, setNewBmLabel] = useState("");
  const [newBmHost, setNewBmHost] = useState("");
  const [newBmPort, setNewBmPort] = useState(7474);
  const [exportedKey, setExportedKey] = useState<string | null>(null);
  const [importKeyInput, setImportKeyInput] = useState("");
  const [identityMsg, setIdentityMsg] = useState<string | null>(null);
  const [identityErr, setIdentityErr] = useState<string | null>(null);
  const [logDir, setLogDir] = useState<string>("Loading...");
  const [diagBundle, setDiagBundle] = useState<DiagnosticBundleInfo | null>(null);
  const [diagErr, setDiagErr] = useState<string | null>(null);
  const [busyDiag, setBusyDiag] = useState(false);

  const selectedModelInfo = models.find((m) => m.id === draft.dpdfnet_model) ?? null;

  const handleDownload = async (modelId: string) => {
    setBusyModelId(modelId);
    setModelError(null);
    try {
      await onDownloadModel(modelId);
    } catch (err) {
      setModelError(String(err));
    } finally {
      setBusyModelId(null);
    }
  };

  const handleDelete = async (modelId: string) => {
    setBusyModelId(modelId);
    setModelError(null);
    try {
      await onDeleteModel(modelId);
    } catch (err) {
      setModelError(String(err));
    } finally {
      setBusyModelId(null);
    }
  };

  const handleLoopbackClick = async () => {
    setModelError(null);
    try {
      await onToggleLoopback(!loopbackActive);
    } catch (err) {
      setModelError(String(err));
    }
  };

  useEffect(() => {
    if (!capturingKey) return;
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === "Escape") {
        setCapturingKey(false);
        return;
      }
      setDraft((prev) => ({ ...prev, ptt_hotkey: e.code }));
      setCapturingKey(false);
    };
    const onMouseDown = (e: MouseEvent) => {
      if (e.button === 3 || e.button === 4) {
        e.preventDefault();
        e.stopPropagation();
        setDraft((prev) => ({
          ...prev,
          ptt_hotkey: e.button === 3 ? "Mouse4" : "Mouse5",
        }));
        setCapturingKey(false);
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("mousedown", onMouseDown, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("mousedown", onMouseDown, true);
    };
  }, [capturingKey]);

  useEffect(() => {
    if (tab === "diagnostics") {
      void getLogDir()
        .then(setLogDir)
        .catch(() => setLogDir("Unavailable"));
    }
  }, [tab]);

  const handleCopyText = async (value: string, label: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setIdentityMsg(`Copied ${label} to clipboard.`);
      setIdentityErr(null);
    } catch {
      setIdentityErr("Clipboard access unavailable.");
    }
  };

  const handleExportIdentity = async () => {
    setIdentityErr(null);
    setIdentityMsg(null);
    try {
      const key = await exportIdentityKey();
      setExportedKey(key);
    } catch (err) {
      setIdentityErr(String(err));
    }
  };

  const handleImportIdentity = async () => {
    const trimmed = importKeyInput.trim();
    if (!trimmed) return;
    setIdentityErr(null);
    setIdentityMsg(null);
    try {
      const next = await importIdentityKey(trimmed);
      onIdentityImported(next);
      setImportKeyInput("");
      setExportedKey(null);
      setIdentityMsg(`Imported identity (${next.identity_fingerprint}).`);
    } catch (err) {
      setIdentityErr(String(err));
    }
  };

  const handleOpenLogFolder = async () => {
    setDiagErr(null);
    try {
      const opened = await openLogFolder();
      setLogDir(opened);
    } catch (err) {
      setDiagErr(String(err));
    }
  };

  const handleExportDiagnostics = async () => {
    setBusyDiag(true);
    setDiagErr(null);
    try {
      const info = await exportDiagnosticBundle();
      setDiagBundle(info);
    } catch (err) {
      setDiagErr(String(err));
    } finally {
      setBusyDiag(false);
    }
  };

  const handleAddBookmark = () => {
    const host = newBmHost.trim();
    if (!host) return;
    const label = newBmLabel.trim() || host;
    const bm: ServerBookmark = {
      id: `bm-${Date.now()}`,
      label,
      host,
      port: Number(newBmPort) || 7474,
      pinned_fingerprint: null,
    };
    setDraft((prev) => ({ ...prev, bookmarks: [...prev.bookmarks, bm] }));
    setNewBmLabel("");
    setNewBmHost("");
    setNewBmPort(7474);
  };

  const handleRemoveBookmark = (id: string) => {
    setDraft((prev) => ({
      ...prev,
      bookmarks: prev.bookmarks.filter((b) => b.id !== id),
    }));
  };

  const handleForgetBookmarkPassword = (id: string) => {
    setDraft((prev) => ({
      ...prev,
      bookmarks: prev.bookmarks.map((b) =>
        b.id === id ? { ...b, saved_password: null } : b
      ),
    }));
  };

  const handleUnpinBookmark = (id: string) => {
    setDraft((prev) => ({
      ...prev,
      bookmarks: prev.bookmarks.map((b) =>
        b.id === id ? { ...b, pinned_fingerprint: null } : b
      ),
    }));
  };

  const setVadThresholds = (openDb: number, closeDb: number) => {
    setDraft((prev) => ({
      ...prev,
      vad_sensitivity_db: openDb,
      vad_open_threshold_db: openDb,
      vad_close_threshold_db: Math.min(openDb, closeDb),
    }));
  };

  const vadHelper = (
    <VadHelper
      openDb={draft.vad_open_threshold_db}
      closeDb={draft.vad_close_threshold_db}
      holdMs={draft.vad_hold_ms}
      telemetry={telemetry}
      levelsLive={loopbackActive || voiceActive}
      micTestActive={loopbackActive}
      micTestPlayback={loopbackPlayback}
      onSetMicTest={onSetMicTest}
      onThresholdsChange={setVadThresholds}
    />
  );

  const autoInstallNote = (() => {
    switch (modelAutoInstall.kind) {
      case "idle":
        return null;
      case "installing":
        return modelAutoInstall.source === "bundled"
          ? `Installing bundled ${modelAutoInstall.model_id} weights (verifying SHA-256)...`
          : `Downloading ${modelAutoInstall.model_id} (${formatMb(
              modelAutoInstall.expected_size_bytes
            )}, SHA-256 verified)...`;
      case "failed":
        return `Automatic install of ${modelAutoInstall.model_id} failed: ${modelAutoInstall.reason}`;
    }
  })();

  const setField = <K extends keyof ClientSettings>(
    key: K,
    value: ClientSettings[K]
  ) => {
    setDraft((prev) => ({ ...prev, [key]: value }));
  };

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !capturingKey && !saving) {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [capturingKey, saving, onClose]);

  const handleToggleAdvanced = (enabled: boolean) => {
    setField("advanced_mode", enabled);
    if (!enabled && !BASIC_TABS.includes(tab)) {
      setTab("general");
    }
  };

  const handleApply = async () => {
    setSaving(true);
    try {
      await onSave(draft);
      onClose();
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Mumina Settings"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !capturingKey && !saving) onClose();
      }}
    >
      <div className="aero-dialog">
        <div className="aero-dialog-titlebar">
          <span>Settings — {draft.advanced_mode ? "Advanced Mode" : "Basic Mode"}</span>
          <button
            type="button"
            className="aero-btn aero-dialog-close"
            aria-label="Close"
            data-tooltip="Close settings without saving (Esc)"
            onClick={onClose}
          >
            <CloseIcon size={10} />
          </button>
        </div>

        <div className="aero-dialog-body">
          <nav className="settings-nav" aria-label="Settings categories">
            <button
              type="button"
              className={`settings-tab ${tab === "general" ? "is-selected" : ""}`}
              data-tooltip="Display nickname, notifications, sound cues, and saved server bookmarks"
              onClick={() => setTab("general")}
            >
              General &amp; Servers
            </button>
            <button
              type="button"
              className={`settings-tab ${tab === "audio_basic" ? "is-selected" : ""}`}
              data-tooltip="Microphone & speaker devices, volume, PTT/VAD, and DPDFNet noise cancellation"
              onClick={() => setTab("audio_basic")}
            >
              Audio &amp; Voice
            </button>
            <button
              type="button"
              className={`settings-tab ${tab === "screen_share" ? "is-selected" : ""}`}
              data-tooltip="Screen sharing quality presets, resolution, FPS, bitrate, and hardware video"
              onClick={() => setTab("screen_share")}
            >
              Screen Share
            </button>

            {draft.advanced_mode && (
              <>
                <div className="settings-tab-divider">Advanced</div>
                <button
                  type="button"
                  className={`settings-tab ${tab === "audio_io" ? "is-selected" : ""}`}
                  data-tooltip="Sample rate, audio buffer target, high-pass filter, WASAPI exclusive, and soft limiter"
                  onClick={() => setTab("audio_io")}
                >
                  Audio I/O &amp; DSP
                </button>
                <button
                  type="button"
                  className={`settings-tab ${tab === "dpdfnet" ? "is-selected" : ""}`}
                  data-tooltip="DPDFNet model variant, attenuation limit, wet/dry mix, and verified ONNX weights"
                  onClick={() => setTab("dpdfnet")}
                >
                  DPDFNet Denoiser
                </button>
                <button
                  type="button"
                  className={`settings-tab ${tab === "vad_ptt" ? "is-selected" : ""}`}
                  data-tooltip="Fine-grained VAD open/close hysteresis, hold/release timing, and Linux global hotkey backend"
                  onClick={() => setTab("vad_ptt")}
                >
                  VAD &amp; PTT Timing
                </button>
                <button
                  type="button"
                  className={`settings-tab ${tab === "opus_jitter" ? "is-selected" : ""}`}
                  data-tooltip="Opus frame size, bitrate, VBR/FEC/DTX, and adaptive jitter buffer bounds"
                  onClick={() => setTab("opus_jitter")}
                >
                  Opus &amp; Jitter Buffer
                </button>
                <button
                  type="button"
                  className={`settings-tab ${tab === "network" ? "is-selected" : ""}`}
                  data-tooltip="QUIC keepalive, datagram MTU, reconnect backoff, and live telemetry overlay"
                  onClick={() => setTab("network")}
                >
                  Network &amp; QUIC
                </button>
                <button
                  type="button"
                  className={`settings-tab ${tab === "identity" ? "is-selected" : ""}`}
                  data-tooltip="Ed25519 client identity backup/restore and pinned TOFU server certificates"
                  onClick={() => setTab("identity")}
                >
                  Identity &amp; TOFU
                </button>
                <button
                  type="button"
                  className={`settings-tab ${tab === "diagnostics" ? "is-selected" : ""}`}
                  data-tooltip="Live log verbosity, log directory, and redacted support bundle export"
                  onClick={() => setTab("diagnostics")}
                >
                  Diagnostics &amp; Logs
                </button>
              </>
            )}
          </nav>

          <section className="settings-content">
            {tab === "general" && (
              <>
                <div className="settings-group">
                  <h3 className="settings-group-title">Profile &amp; Notifications</h3>
                  <div className="field-grid">
                    <label className="field-label" htmlFor="nickname">
                      Display Nickname
                    </label>
                    <input
                      id="nickname"
                      className="aero-input"
                      data-tooltip="Name displayed to peers in voice channels and chat messages (max 32 chars)"
                      value={draft.nickname}
                      maxLength={32}
                      onChange={(e) => setField("nickname", e.target.value)}
                    />
                    <span className="field-label">Desktop Notifications</span>
                    <label
                      className="checkbox-label"
                      data-tooltip="Show OS desktop notifications when new chat messages arrive"
                    >
                      <input
                        type="checkbox"
                        checked={draft.desktop_notifications}
                        onChange={(e) => setField("desktop_notifications", e.target.checked)}
                      />
                      Show desktop notifications for new messages
                    </label>
                    <span className="field-label">Sound Cues</span>
                    <label
                      className="checkbox-label"
                      data-tooltip="Play subtle audio tones for channel join/leave and Push-to-Talk activation"
                    >
                      <input
                        type="checkbox"
                        checked={draft.sound_cues}
                        onChange={(e) => setField("sound_cues", e.target.checked)}
                      />
                      Play join/leave and PTT audio cues
                    </label>
                  </div>
                </div>

                <div className="settings-group">
                  <h3 className="settings-group-title">Client Updates</h3>
                  <div className="field-inline" style={{ marginBottom: 8 }}>
                    <label
                      className="aero-checkbox"
                      data-tooltip="Check GitHub Releases for cryptographically signed Mumina updates on startup"
                    >
                      <input
                        type="checkbox"
                        checked={draft.auto_check_updates}
                        onChange={(e) => setField("auto_check_updates", e.target.checked)}
                      />
                      Automatically check for client updates on startup
                    </label>
                  </div>
                  <div className="field-inline" style={{ justifyContent: "space-between", flexWrap: "wrap", gap: 8 }}>
                    <span className="chat-time">
                      Version <strong className="mono">v{appVersion}</strong>
                      {" · "}
                      {updateInstalling
                        ? updateProgress
                          ? updateProgress.total_bytes
                            ? `Downloading update (${Math.min(
                                100,
                                Math.round(
                                  (updateProgress.downloaded_bytes / updateProgress.total_bytes) * 100
                                )
                              )}%, ${formatMb(updateProgress.downloaded_bytes)} / ${formatMb(
                                updateProgress.total_bytes
                              )})...`
                            : `Downloading update (${formatMb(updateProgress.downloaded_bytes)})...`
                          : "Downloading & verifying signed update..."
                        : updateChecking
                        ? "Checking GitHub Releases..."
                        : updateError
                        ? `Check failed: ${updateError}`
                        : updateCheck?.status === "available"
                        ? `v${updateCheck.version} available`
                        : updateCheck?.status === "up_to_date"
                        ? "Up to date"
                        : updateCheck?.status === "unconfigured"
                        ? updateCheck.reason
                        : "Signed updates via GitHub Releases"}
                    </span>
                    <div className="aero-toolbar-group">
                      {updateCheck?.status === "available" && (
                        <button
                          type="button"
                          className="aero-btn aero-btn-xs aero-btn-primary"
                          disabled={updateInstalling}
                          data-tooltip="Download, verify signature, disconnect cleanly, and restart into the new version"
                          onClick={() => void onInstallUpdate()}
                        >
                          {updateInstalling ? "Installing..." : `Update to v${updateCheck.version}`}
                        </button>
                      )}
                      <button
                        type="button"
                        className="aero-btn aero-btn-xs"
                        disabled={updateChecking || updateInstalling}
                        data-tooltip="Check GitHub Releases for a newer signed client build now"
                        onClick={() => void onCheckForUpdate()}
                      >
                        <RefreshIcon size={11} />
                        <span>{updateChecking ? "Checking..." : "Check Now"}</span>
                      </button>
                    </div>
                  </div>
                </div>

                <div className="settings-group">
                  <h3 className="settings-group-title">Saved Server Bookmarks</h3>
                  {draft.bookmarks.length === 0 && (
                    <div style={{ color: "var(--text-muted)", marginBottom: 6 }}>
                      No saved bookmarks.
                    </div>
                  )}
                  {draft.bookmarks.map((bm) => (
                    <div key={bm.id} className="bookmark-row">
                      <div className="field-inline" style={{ flex: 1 }}>
                        <strong>{bm.label}</strong>
                        <span className="mono">
                          {bm.host}:{bm.port}
                        </span>
                        <span style={{ color: "var(--text-muted)" }}>
                          {bm.pinned_fingerprint ? "TOFU pinned" : "Unpinned"}
                          {bm.saved_password ? " · password saved" : ""}
                        </span>
                      </div>
                      <div className="aero-toolbar-group">
                        {bm.saved_password && (
                          <button
                            type="button"
                            className="aero-btn aero-btn-xs"
                            data-tooltip="Clear the saved server password from this bookmark"
                            onClick={() => handleForgetBookmarkPassword(bm.id)}
                          >
                            Forget Password
                          </button>
                        )}
                        {bm.pinned_fingerprint && (
                          <button
                            type="button"
                            className="aero-btn aero-btn-xs"
                            data-tooltip="Remove the pinned TLS fingerprint so you are prompted again on next connect"
                            onClick={() => handleUnpinBookmark(bm.id)}
                          >
                            Revoke Pin
                          </button>
                        )}
                        <button
                          type="button"
                          className="aero-btn aero-btn-xs"
                          data-tooltip="Delete this server bookmark"
                          onClick={() => handleRemoveBookmark(bm.id)}
                        >
                          Remove
                        </button>
                      </div>
                    </div>
                  ))}
                  <div className="field-inline" style={{ marginTop: 8 }}>
                    <input
                      className="aero-input"
                      style={{ width: 120 }}
                      placeholder="Label"
                      data-tooltip="Friendly bookmark name"
                      value={newBmLabel}
                      onChange={(e) => setNewBmLabel(e.target.value)}
                    />
                    <input
                      className="aero-input mono"
                      style={{ flex: 1 }}
                      placeholder="Host / IP"
                      data-tooltip="Server hostname or IP address"
                      value={newBmHost}
                      onChange={(e) => setNewBmHost(e.target.value)}
                    />
                    <input
                      type="number"
                      className="aero-input mono"
                      style={{ width: 72 }}
                      min={1}
                      max={65535}
                      data-tooltip="Server UDP port (default 7474)"
                      value={newBmPort}
                      onChange={(e) => setNewBmPort(Number(e.target.value))}
                    />
                    <button
                      type="button"
                      className="aero-btn"
                      data-tooltip="Add this server to your saved bookmarks"
                      onClick={handleAddBookmark}
                    >
                      Add
                    </button>
                  </div>
                </div>
              </>
            )}

            {tab === "audio_basic" && (
              <>
                <div className="settings-group">
                  <h3 className="settings-group-title">Audio Devices</h3>
                  <div className="field-grid">
                    <label className="field-label" htmlFor="in-dev">
                      Microphone Input
                    </label>
                    <div className="field-inline">
                      <select
                        id="in-dev"
                        className="aero-select"
                        style={{ flex: 1 }}
                        data-tooltip="Audio capture device used for voice transmission and loopback tests"
                        value={draft.input_device_id ?? ""}
                        onChange={(e) => setField("input_device_id", e.target.value || null)}
                      >
                        <option value="">System Default</option>
                        {devices.inputs.map((d) => (
                          <option key={d.id} value={d.id}>
                            {d.name}
                            {d.is_default ? " (Default)" : ""}
                          </option>
                        ))}
                      </select>
                      <button
                        type="button"
                        className="aero-btn"
                        data-tooltip="Re-enumerate connected OS audio input and output devices"
                        onClick={() => void onRefreshDevices()}
                      >
                        <RefreshIcon size={11} />
                        <span>Refresh</span>
                      </button>
                    </div>

                    <label className="field-label" htmlFor="out-dev">
                      Speaker / Headset Output
                    </label>
                    <select
                      id="out-dev"
                      className="aero-select"
                      data-tooltip="Playback device used for incoming peer voice and loopback self-test"
                      value={draft.output_device_id ?? ""}
                      onChange={(e) => setField("output_device_id", e.target.value || null)}
                    >
                      <option value="">System Default</option>
                      {devices.outputs.map((d) => (
                        <option key={d.id} value={d.id}>
                          {d.name}
                          {d.is_default ? " (Default)" : ""}
                        </option>
                      ))}
                    </select>

                    <label className="field-label" htmlFor="in-vol">
                      Input Gain ({draft.input_volume_pct}%)
                    </label>
                    <input
                      id="in-vol"
                      type="range"
                      min={0}
                      max={200}
                      data-tooltip="Software gain applied to your microphone signal before denoising (0%–200%)"
                      value={draft.input_volume_pct}
                      onChange={(e) => setField("input_volume_pct", Number(e.target.value))}
                    />

                    <label className="field-label" htmlFor="out-vol">
                      Output Volume ({draft.output_volume_pct}%)
                    </label>
                    <input
                      id="out-vol"
                      type="range"
                      min={0}
                      max={200}
                      data-tooltip="Master playback volume for mixed remote voice audio (0%–200%)"
                      value={draft.output_volume_pct}
                      onChange={(e) => setField("output_volume_pct", Number(e.target.value))}
                    />

                    <span className="field-label">Voice Normalization</span>
                    <label
                      className="checkbox-label"
                      data-tooltip="Automatically turn quiet peers up and loud peers down so everyone sounds equally loud; your per-user volume is applied on top"
                    >
                      <input
                        type="checkbox"
                        checked={draft.voice_normalization_enabled}
                        onChange={(e) => setField("voice_normalization_enabled", e.target.checked)}
                      />
                      Even out how loud each person sounds
                    </label>
                  </div>
                </div>

                <div className="settings-group">
                  <h3 className="settings-group-title">Voice Transmission &amp; Denoising</h3>
                  <div className="field-grid">
                    <label className="field-label" htmlFor="voice-mode">
                      Activation Mode
                    </label>
                    <select
                      id="voice-mode"
                      className="aero-select"
                      data-tooltip="Choose Push-to-Talk (hold a key to speak) or Voice Activity Detection (automatic mic gate)"
                      value={draft.voice_mode}
                      onChange={(e) =>
                        setField("voice_mode", e.target.value as VoiceActivationMode)
                      }
                    >
                      <option value="push_to_talk">Push-to-Talk (PTT)</option>
                      <option value="voice_activity">Voice Activity (VAD)</option>
                    </select>

                    {draft.voice_mode === "push_to_talk" ? (
                      <>
                        <label className="field-label" htmlFor="ptt-key">
                          PTT Keybind
                        </label>
                        <div className="field-inline">
                          <input
                            id="ptt-key"
                            className="aero-input mono"
                            style={{ flex: 1 }}
                            data-tooltip="Key code or Mouse4/Mouse5 held to transmit voice"
                            value={draft.ptt_hotkey}
                            onChange={(e) => setField("ptt_hotkey", e.target.value)}
                          />
                          <button
                            type="button"
                            className={`aero-btn ${capturingKey ? "is-active" : ""}`}
                            data-tooltip="Click, then press any keyboard key or Mouse4/Mouse5 to bind (Esc cancels)"
                            onClick={() => setCapturingKey((v) => !v)}
                          >
                            {capturingKey ? "Press Key / Mouse4-5..." : "Capture Key"}
                          </button>
                        </div>
                      </>
                    ) : (
                      <>
                        <label className="field-label" htmlFor="vad-sens">
                          VAD Sensitivity ({draft.vad_sensitivity_db} dBFS)
                        </label>
                        <input
                          id="vad-sens"
                          type="range"
                          min={-65}
                          max={-10}
                          data-tooltip="Microphone volume threshold where Voice Activity opens transmission"
                          value={draft.vad_sensitivity_db}
                          onChange={(e) => {
                            const val = Number(e.target.value);
                            setDraft((prev) => ({
                              ...prev,
                              vad_sensitivity_db: val,
                              vad_open_threshold_db: val,
                              vad_close_threshold_db: Math.max(-80, val - 8),
                            }));
                          }}
                        />
                        <span className="field-label">Threshold Helper</span>
                        {vadHelper}
                      </>
                    )}

                    <span className="field-label">Noise Cancellation</span>
                    <label
                      className="checkbox-label"
                      data-tooltip="Run client-side DPDFNet neural denoising on your microphone before VAD and Opus encoding"
                    >
                      <input
                        type="checkbox"
                        checked={draft.noise_suppression_enabled}
                        onChange={(e) => setField("noise_suppression_enabled", e.target.checked)}
                      />
                      Enable client-side DPDFNet noise suppression
                    </label>

                    <span className="field-label" />
                    <label
                      className="checkbox-label"
                      data-tooltip="Automatically copy bundled weights or download SHA-256 verified weights if missing"
                    >
                      <input
                        type="checkbox"
                        checked={draft.auto_install_models}
                        onChange={(e) => setField("auto_install_models", e.target.checked)}
                      />
                      Automatically download the noise-cancellation model if missing
                    </label>

                    <span className="field-label">Denoiser Status</span>
                    <div className="field-inline">
                      <span className="mono" style={{ flex: 1 }}>
                        {denoiserStatus.kind === "bypassed" && "Bypassed"}
                        {denoiserStatus.kind === "dpdf_net_active" &&
                          `Active (${denoiserStatus.model})`}
                        {denoiserStatus.kind === "model_missing" && "Model weights not installed"}
                        {denoiserStatus.kind === "load_error" &&
                          `Error: ${denoiserStatus.reason}`}
                      </span>
                      {selectedModelInfo &&
                        !selectedModelInfo.verified &&
                        modelAutoInstall.kind !== "installing" && (
                        <button
                          type="button"
                          className="aero-btn aero-btn-primary"
                          disabled={busyModelId !== null}
                          data-tooltip={`Download and SHA-256 verify ${selectedModelInfo.id}`}
                          onClick={() => void handleDownload(selectedModelInfo.id)}
                        >
                          {busyModelId === selectedModelInfo.id
                            ? "Downloading..."
                            : `${modelAutoInstall.kind === "failed" ? "Retry Download" : "Download"} (${formatMb(selectedModelInfo.expected_size_bytes)})`}
                        </button>
                      )}
                    </div>
                    {autoInstallNote && (
                      <>
                        <span className="field-label" />
                        <span
                          className={
                            modelAutoInstall.kind === "failed" ? "voice-audio-warn" : "mono"
                          }
                        >
                          {autoInstallNote}
                        </span>
                      </>
                    )}

                    <span className="field-label">Mic Loopback Self-Test</span>
                    <div className="field-inline">
                      <button
                        type="button"
                        className={`aero-btn ${loopbackActive ? "is-active" : ""}`}
                        data-tooltip="Hear your live microphone routed locally through DPDFNet and Opus without transmitting to the server"
                        onClick={() => void handleLoopbackClick()}
                      >
                        {loopbackActive ? "Stop Mic Test" : "Test Microphone (Loopback)"}
                      </button>
                      {loopbackActive && (
                        <span className="mono">
                          Pre {telemetry.pre_denoise_level_db.toFixed(1)} dB | Post{" "}
                          {telemetry.input_level_db.toFixed(1)} dB
                        </span>
                      )}
                    </div>
                  </div>
                  {(modelError || audioError) && (
                    <div className="voice-audio-warn" style={{ marginTop: 6 }}>
                      {modelError ?? audioError}
                    </div>
                  )}
                  {loopbackActive && (
                    <div style={{ marginTop: 8 }}>
                      <div
                        className="input-meter"
                        data-tooltip={`Post-DPDFNet microphone level: ${telemetry.input_level_db.toFixed(1)} dBFS`}
                      >
                        <div
                          className={`input-meter-fill ${
                            telemetry.local_speaking ? "is-speaking" : ""
                          }`}
                          style={{ width: `${levelDbToPercent(telemetry.input_level_db)}%` }}
                        />
                      </div>
                    </div>
                  )}
                </div>
              </>
            )}

            {tab === "audio_io" && (
              <>
                <div className="settings-group">
                  <h3 className="settings-group-title">Low-Level Audio I/O &amp; Pre-Processing</h3>
                  <div className="field-grid">
                    <label className="field-label" htmlFor="sr">
                      Preferred Sample Rate (Hz)
                    </label>
                    <select
                      id="sr"
                      className="aero-select"
                      data-tooltip="48000 Hz matches Opus and DPDFNet natively with zero resampling overhead"
                      value={draft.preferred_sample_rate_hz}
                      onChange={(e) => setField("preferred_sample_rate_hz", Number(e.target.value))}
                    >
                      <option value={48000}>48000 Hz (Native Opus / DPDFNet)</option>
                      <option value={44100}>44100 Hz (Resampled)</option>
                    </select>

                    <label className="field-label" htmlFor="buf-ms">
                      Device Buffer Target (ms)
                    </label>
                    <input
                      id="buf-ms"
                      type="number"
                      className="aero-input"
                      data-tooltip="Target OS audio callback buffer duration (5–60 ms; lower reduces latency, higher avoids glitches)"
                      min={5}
                      max={60}
                      value={draft.audio_buffer_ms}
                      onChange={(e) => setField("audio_buffer_ms", Number(e.target.value))}
                    />

                    <label className="field-label" htmlFor="hpf">
                      High-Pass Filter Cutoff (Hz)
                    </label>
                    <input
                      id="hpf"
                      type="number"
                      className="aero-input"
                      data-tooltip="Attenuate low-frequency desk rumble and plosives below this cutoff (0 disables)"
                      min={0}
                      max={300}
                      value={draft.high_pass_filter_hz}
                      onChange={(e) => setField("high_pass_filter_hz", Number(e.target.value))}
                    />

                    <span className="field-label">WASAPI Exclusive (Windows)</span>
                    <label
                      className="checkbox-label"
                      data-tooltip="Request exclusive low-latency WASAPI audio device access on Windows"
                    >
                      <input
                        type="checkbox"
                        checked={draft.wasapi_exclusive_mode}
                        onChange={(e) => setField("wasapi_exclusive_mode", e.target.checked)}
                      />
                      Request exclusive low-latency audio stream
                    </label>

                    <span className="field-label">Output Soft Limiter</span>
                    <label
                      className="checkbox-label"
                      data-tooltip="Apply smooth saturation when multiple peers speak loudly at once to avoid harsh digital clipping"
                    >
                      <input
                        type="checkbox"
                        checked={draft.soft_limiter_enabled}
                        onChange={(e) => setField("soft_limiter_enabled", e.target.checked)}
                      />
                      Prevent clipping when multiple peers speak simultaneously
                    </label>

                    <label className="field-label" htmlFor="norm-target">
                      Normalization Target ({draft.voice_normalization_target_dbfs} dBFS)
                    </label>
                    <input
                      id="norm-target"
                      type="range"
                      min={-30}
                      max={-12}
                      step={1}
                      disabled={!draft.voice_normalization_enabled}
                      data-tooltip="Long-term speech level every peer is pulled toward (−30 to −12 dBFS RMS; higher is louder)"
                      value={draft.voice_normalization_target_dbfs}
                      onChange={(e) =>
                        setField("voice_normalization_target_dbfs", Number(e.target.value))
                      }
                    />

                    <label className="field-label" htmlFor="norm-boost">
                      Normalization Max Boost ({draft.voice_normalization_max_boost_db} dB)
                    </label>
                    <input
                      id="norm-boost"
                      type="range"
                      min={0}
                      max={30}
                      step={1}
                      disabled={!draft.voice_normalization_enabled}
                      data-tooltip="Largest automatic boost a quiet peer can receive (0–30 dB); lower values amplify less background noise"
                      value={draft.voice_normalization_max_boost_db}
                      onChange={(e) =>
                        setField("voice_normalization_max_boost_db", Number(e.target.value))
                      }
                    />
                  </div>
                </div>

                <div className="settings-group">
                  <h3 className="settings-group-title">Loopback RMS / Peak Meter</h3>
                  <div className="field-inline" style={{ marginBottom: 8 }}>
                    <button
                      type="button"
                      className={`aero-btn ${loopbackActive ? "is-active" : ""}`}
                      data-tooltip="Run local microphone loopback to inspect live RMS and Peak dBFS meters"
                      onClick={() => void handleLoopbackClick()}
                    >
                      {loopbackActive ? "Stop Loopback Test" : "Start Loopback Test"}
                    </button>
                    <span className="mono" style={{ color: "var(--text-muted)" }}>
                      {loopbackActive
                        ? `RMS ${telemetry.input_level_db.toFixed(1)} dB | Peak ${telemetry.input_peak_db.toFixed(1)} dB`
                        : "Start loopback to inspect live RMS and Peak levels"}
                    </span>
                  </div>
                  <div
                    className="input-meter"
                    data-tooltip={`Post-DPDFNet RMS: ${telemetry.input_level_db.toFixed(1)} dBFS`}
                  >
                    <div
                      className={`input-meter-fill ${telemetry.local_speaking ? "is-speaking" : ""}`}
                      style={{ width: `${levelDbToPercent(telemetry.input_level_db)}%` }}
                    />
                  </div>
                </div>
              </>
            )}

            {tab === "dpdfnet" && (
              <>
                <div className="settings-group">
                  <h3 className="settings-group-title">Client-Side DPDFNet Configuration</h3>
                  <div className="field-grid">
                    <span className="field-label">Runtime Status</span>
                    <span className="mono">
                      {denoiserStatus.kind === "bypassed" && "Bypassed"}
                      {denoiserStatus.kind === "dpdf_net_active" &&
                        `Active (${denoiserStatus.model})`}
                      {denoiserStatus.kind === "model_missing" &&
                        `Model weights not installed (${denoiserStatus.expected_path})`}
                      {denoiserStatus.kind === "load_error" &&
                        `Load error (${denoiserStatus.model}): ${denoiserStatus.reason}`}
                    </span>

                    <span className="field-label">Inference Timing</span>
                    <span
                      className="mono"
                      data-tooltip="Real-Time Factor (RTF) must stay below 1.0 (target < 0.40) for glitch-free real-time voice"
                    >
                      {telemetry.denoiser_inference_ms > 0
                        ? `${telemetry.denoiser_inference_ms.toFixed(2)} ms / 10 ms hop (RTF ${(
                            telemetry.denoiser_inference_ms / 10
                          ).toFixed(3)})`
                        : "Idle (start voice or loopback test to measure)"}
                    </span>

                    <label className="field-label" htmlFor="dn-backend">
                      Denoiser Backend
                    </label>
                    <select
                      id="dn-backend"
                      className="aero-select"
                      data-tooltip="Select ONNX Runtime DPDFNet neural denoising or raw passthrough bypass"
                      value={draft.denoiser_backend}
                      onChange={(e) =>
                        setField("denoiser_backend", e.target.value as DenoiserBackend)
                      }
                    >
                      <option value="dpdf_net">DPDFNet (fast-dpdfnet / ONNX)</option>
                      <option value="bypass">Bypass (Raw Microphone)</option>
                    </select>

                    <label className="field-label" htmlFor="dn-model">
                      Model Variant
                    </label>
                    <select
                      id="dn-model"
                      className="aero-select"
                      data-tooltip="Choose between default 48 kHz balanced, heavy max-quality 48 kHz, or lightweight 16 kHz"
                      value={draft.dpdfnet_model}
                      onChange={(e) => setField("dpdfnet_model", e.target.value)}
                    >
                      <option value="dpdfnet2_48khz_hr">
                        dpdfnet2_48khz_hr (Default 48 kHz, RTF &lt; 0.4)
                      </option>
                      <option value="dpdfnet8_48khz_hr">
                        dpdfnet8_48khz_hr (Heavy 48 kHz, max quality)
                      </option>
                      <option value="dpdfnet_baseline">
                        dpdfnet_baseline (Lightweight 16 kHz)
                      </option>
                    </select>

                    <label className="field-label" htmlFor="dn-atten">
                      Attenuation Limit (dB)
                    </label>
                    <input
                      id="dn-atten"
                      type="number"
                      className="aero-input"
                      data-tooltip="Maximum noise suppression depth in dB (lower values preserve more natural room ambiance)"
                      min={6}
                      max={100}
                      value={draft.dpdfnet_attenuation_limit_db}
                      onChange={(e) =>
                        setField("dpdfnet_attenuation_limit_db", Number(e.target.value))
                      }
                    />

                    <label className="field-label" htmlFor="dn-wet">
                      Wet / Dry Mix ({draft.dpdfnet_wet_mix_pct}%)
                    </label>
                    <input
                      id="dn-wet"
                      type="range"
                      min={0}
                      max={100}
                      data-tooltip="Blend ratio between denoised signal (100% wet) and raw microphone (0% dry)"
                      value={draft.dpdfnet_wet_mix_pct}
                      onChange={(e) => setField("dpdfnet_wet_mix_pct", Number(e.target.value))}
                    />
                  </div>
                </div>

                <div className="settings-group">
                  <h3 className="settings-group-title">Model Weights (SHA-256 Verified)</h3>
                  <label
                    className="checkbox-label"
                    style={{ marginBottom: 6 }}
                    data-tooltip="Automatically install or download verified ONNX weights for the selected model"
                  >
                    <input
                      type="checkbox"
                      checked={draft.auto_install_models}
                      onChange={(e) => setField("auto_install_models", e.target.checked)}
                    />
                    Auto-install the selected model (installer-bundled copy first, then a
                    SHA-256-verified download from the pinned manifest URL)
                  </label>
                  {autoInstallNote && (
                    <div
                      className={
                        modelAutoInstall.kind === "failed" ? "voice-audio-warn" : "mono"
                      }
                      style={{ marginBottom: 6 }}
                    >
                      {autoInstallNote}
                    </div>
                  )}
                  {models.map((m) => (
                    <div key={m.id} className="bookmark-row">
                      <div style={{ flex: 1 }}>
                        <div>
                          <strong className="mono">{m.id}</strong>{" "}
                          <span style={{ color: "var(--text-muted)" }}>
                            ({m.sample_rate_hz / 1000} kHz, {formatMb(m.expected_size_bytes)})
                          </span>
                        </div>
                        <div className="mono" style={{ color: "var(--text-muted)", fontSize: 11 }}>
                          {m.verified
                            ? "Installed & SHA-256 verified"
                            : m.installed
                            ? "Installed (checksum mismatch — re-download recommended)"
                            : "Not installed"}
                        </div>
                      </div>
                      <div className="aero-toolbar-group">
                        {(!m.installed || !m.verified) && (
                          <button
                            type="button"
                            className="aero-btn aero-btn-primary aero-btn-xs"
                            disabled={busyModelId !== null}
                            data-tooltip={`Download and verify ${m.id} (${formatMb(m.expected_size_bytes)})`}
                            onClick={() => void handleDownload(m.id)}
                          >
                            {busyModelId === m.id ? "Downloading..." : "Download"}
                          </button>
                        )}
                        {m.installed && (
                          <button
                            type="button"
                            className="aero-btn aero-btn-xs"
                            disabled={busyModelId !== null}
                            data-tooltip={`Delete local ONNX file for ${m.id}`}
                            onClick={() => void handleDelete(m.id)}
                          >
                            Delete
                          </button>
                        )}
                      </div>
                    </div>
                  ))}
                  {(modelError || audioError) && (
                    <div className="voice-audio-warn" style={{ marginTop: 6 }}>
                      {modelError ?? audioError}
                    </div>
                  )}
                </div>

                <div className="settings-group">
                  <h3 className="settings-group-title">Loopback Self-Test (Pre / Post DPDFNet)</h3>
                  <div className="field-inline" style={{ marginBottom: 8 }}>
                    <button
                      type="button"
                      className={`aero-btn ${loopbackActive ? "is-active" : ""}`}
                      data-tooltip="Compare raw pre-DPDFNet and denoised post-DPDFNet audio levels locally"
                      onClick={() => void handleLoopbackClick()}
                    >
                      {loopbackActive ? "Stop Loopback Test" : "Start Loopback Test"}
                    </button>
                    <span className="mono" style={{ color: "var(--text-muted)" }}>
                      {loopbackActive
                        ? "Listening to denoised mic output"
                        : "Routes Capture → DPDFNet → Opus → Playback locally"}
                    </span>
                  </div>
                  <div className="field-grid">
                    <span className="field-label">
                      Pre-DPDFNet ({telemetry.pre_denoise_level_db.toFixed(1)} dBFS)
                    </span>
                    <div
                      className="input-meter"
                      data-tooltip="Raw microphone level before DPDFNet noise cancellation"
                    >
                      <div
                        className="input-meter-fill"
                        style={{ width: `${levelDbToPercent(telemetry.pre_denoise_level_db)}%` }}
                      />
                    </div>
                    <span className="field-label">
                      Post-DPDFNet ({telemetry.input_level_db.toFixed(1)} dBFS)
                    </span>
                    <div
                      className="input-meter"
                      data-tooltip="Cleaned microphone level after DPDFNet noise cancellation"
                    >
                      <div
                        className={`input-meter-fill ${
                          telemetry.local_speaking ? "is-speaking" : ""
                        }`}
                        style={{ width: `${levelDbToPercent(telemetry.input_level_db)}%` }}
                      />
                    </div>
                  </div>
                </div>
              </>
            )}

            {tab === "vad_ptt" && (
              <>
              <div className="settings-group">
                <h3 className="settings-group-title">Voice Activation Threshold Helper</h3>
                {vadHelper}
              </div>
              <div className="settings-group">
                <h3 className="settings-group-title">VAD Hysteresis &amp; Global Hotkeys</h3>
                <div className="field-grid">
                  <span className="field-label">Hotkey Backend</span>
                  <span className="mono">
                    {hotkeyStatus.kind === "active" && `Active (${hotkeyStatus.backend})`}
                    {hotkeyStatus.kind === "fallback_window_focus" &&
                      `Window-Focus Fallback (${hotkeyStatus.reason})`}
                    {hotkeyStatus.kind === "unavailable" &&
                      `Unavailable (${hotkeyStatus.reason})`}
                  </span>

                  <label className="field-label" htmlFor="vad-open">
                    VAD Open Threshold (dBFS)
                  </label>
                  <input
                    id="vad-open"
                    type="number"
                    className="aero-input"
                    data-tooltip="Level in dBFS required to open the microphone gate and start transmitting"
                    min={-80}
                    max={0}
                    value={draft.vad_open_threshold_db}
                    onChange={(e) => setField("vad_open_threshold_db", Number(e.target.value))}
                  />

                  <label className="field-label" htmlFor="vad-close">
                    VAD Close Threshold (dBFS)
                  </label>
                  <input
                    id="vad-close"
                    type="number"
                    className="aero-input"
                    data-tooltip="Lower level in dBFS below which the gate begins its hold timer (hysteresis prevents choppy endings)"
                    min={-80}
                    max={0}
                    value={draft.vad_close_threshold_db}
                    onChange={(e) => setField("vad_close_threshold_db", Number(e.target.value))}
                  />

                  <label className="field-label" htmlFor="vad-hold">
                    VAD Hold Time (ms)
                  </label>
                  <input
                    id="vad-hold"
                    type="number"
                    className="aero-input"
                    data-tooltip="How long the mic stays open after your voice drops below the close threshold"
                    min={0}
                    max={2000}
                    value={draft.vad_hold_ms}
                    onChange={(e) => setField("vad_hold_ms", Number(e.target.value))}
                  />

                  <label className="field-label" htmlFor="vad-rel">
                    VAD Release Ramp (ms)
                  </label>
                  <input
                    id="vad-rel"
                    type="number"
                    className="aero-input"
                    data-tooltip="Smooth fade-out ramp duration when the VAD gate closes (prevents clicks)"
                    min={0}
                    max={500}
                    value={draft.vad_release_ms}
                    onChange={(e) => setField("vad_release_ms", Number(e.target.value))}
                  />

                  <label className="field-label" htmlFor="ptt-rel">
                    PTT Release Delay (ms)
                  </label>
                  <input
                    id="ptt-rel"
                    type="number"
                    className="aero-input"
                    data-tooltip="Extra tail time kept open after releasing the Push-to-Talk key so final syllables aren't clipped"
                    min={0}
                    max={1000}
                    value={draft.ptt_release_delay_ms}
                    onChange={(e) => setField("ptt_release_delay_ms", Number(e.target.value))}
                  />

                  <label className="field-label" htmlFor="linux-hk">
                    Linux Global Hotkey Backend
                  </label>
                  <select
                    id="linux-hk"
                    className="aero-select"
                    data-tooltip="Backend used on Linux to capture global Push-to-Talk while Mumina is in the background"
                    value={draft.linux_hotkey_mode}
                    onChange={(e) =>
                      setField("linux_hotkey_mode", e.target.value as LinuxHotkeyMode)
                    }
                  >
                    <option value="auto">Auto-detect (Wayland Portal / X11)</option>
                    <option value="wayland_portal">xdg-desktop-portal GlobalShortcuts</option>
                    <option value="x11">X11 (XInput2)</option>
                    <option value="evdev">evdev (requires input group)</option>
                  </select>
                </div>
              </div>
              </>
            )}

            {tab === "opus_jitter" && (
              <div className="settings-group">
                <h3 className="settings-group-title">Opus Codec &amp; Adaptive Jitter Buffer</h3>
                <div className="field-grid">
                  <label className="field-label" htmlFor="opus-frame">
                    Opus Frame Duration
                  </label>
                  <select
                    id="opus-frame"
                    className="aero-select"
                    data-tooltip="Packetization interval per Opus voice datagram (10 ms lowest latency; 20 ms balanced; 40 ms lossy links)"
                    value={draft.opus_frame_duration}
                    onChange={(e) =>
                      setField("opus_frame_duration", e.target.value as OpusFrameDurationMs)
                    }
                  >
                    <option value="ms10">10 ms (Lowest latency)</option>
                    <option value="ms20">20 ms (Default balanced)</option>
                    <option value="ms40">40 ms (Lossy links)</option>
                  </select>

                  <label className="field-label" htmlFor="opus-br">
                    Bitrate ({draft.opus_bitrate_kbps} kbps
                    {draft.opus_bitrate_kbps === 128 ? ", maximum quality" : ""})
                  </label>
                  <input
                    id="opus-br"
                    type="range"
                    min={16}
                    max={128}
                    step={4}
                    data-tooltip="Target Opus voice encoding bitrate (32–64 kbps is transparent for speech; 128 kbps maximum fidelity)"
                    value={draft.opus_bitrate_kbps}
                    onChange={(e) => setField("opus_bitrate_kbps", Number(e.target.value))}
                  />

                  <span className="field-label">Variable Bitrate (VBR)</span>
                  <label
                    className="checkbox-label"
                    data-tooltip="Let Opus dynamically allocate extra bits to complex speech transients"
                  >
                    <input
                      type="checkbox"
                      checked={draft.opus_vbr}
                      onChange={(e) => setField("opus_vbr", e.target.checked)}
                    />
                    Enable Opus VBR
                  </label>

                  <span className="field-label">In-Band FEC</span>
                  <label
                    className="checkbox-label"
                    data-tooltip="Embed low-bitrate redundancy into voice packets so dropped UDP datagrams recover cleanly"
                  >
                    <input
                      type="checkbox"
                      checked={draft.opus_inband_fec}
                      onChange={(e) => setField("opus_inband_fec", e.target.checked)}
                    />
                    Forward Error Correction for packet loss resilience
                  </label>

                  <label className="field-label" htmlFor="opus-loss">
                    Expected Packet Loss (%)
                  </label>
                  <input
                    id="opus-loss"
                    type="number"
                    className="aero-input"
                    data-tooltip="Hint passed to Opus encoder to tune FEC strength (0–50%)"
                    min={0}
                    max={50}
                    value={draft.opus_expected_packet_loss_pct}
                    onChange={(e) =>
                      setField("opus_expected_packet_loss_pct", Number(e.target.value))
                    }
                  />

                  <span className="field-label">Discontinuous Tx (DTX)</span>
                  <label
                    className="checkbox-label"
                    data-tooltip="Stop sending full packets during quiet pauses to reduce bandwidth"
                  >
                    <input
                      type="checkbox"
                      checked={draft.opus_dtx}
                      onChange={(e) => setField("opus_dtx", e.target.checked)}
                    />
                    Suppress silence frames to save bandwidth
                  </label>

                  <label className="field-label" htmlFor="jb-min">
                    Jitter Min / Target / Max (ms)
                  </label>
                  <div className="field-inline">
                    <input
                      id="jb-min"
                      type="number"
                      className="aero-input"
                      style={{ width: 72 }}
                      data-tooltip="Minimum jitter buffer depth (ms)"
                      value={draft.jitter_min_ms}
                      onChange={(e) => setField("jitter_min_ms", Number(e.target.value))}
                    />
                    <input
                      type="number"
                      className="aero-input"
                      style={{ width: 72 }}
                      data-tooltip="Target jitter buffer depth (ms)"
                      value={draft.jitter_target_ms}
                      onChange={(e) => setField("jitter_target_ms", Number(e.target.value))}
                    />
                    <input
                      type="number"
                      className="aero-input"
                      style={{ width: 72 }}
                      data-tooltip="Maximum jitter buffer ceiling (ms) before dropping late frames"
                      value={draft.jitter_max_ms}
                      onChange={(e) => setField("jitter_max_ms", Number(e.target.value))}
                    />
                  </div>
                </div>
              </div>
            )}

            {tab === "network" && (
              <>
                <div className="settings-group">
                  <h3 className="settings-group-title">QUIC Transport &amp; Telemetry</h3>
                  <div className="field-grid">
                    <label className="field-label" htmlFor="q-ka">
                      Keepalive Interval (s)
                    </label>
                    <input
                      id="q-ka"
                      type="number"
                      className="aero-input"
                      data-tooltip="Seconds between QUIC PING keepalives to prevent NAT UDP timeouts"
                      min={2}
                      max={60}
                      value={draft.quic_keepalive_secs}
                      onChange={(e) => setField("quic_keepalive_secs", Number(e.target.value))}
                    />

                    <label className="field-label" htmlFor="q-mtu">
                      Max Datagram Size (bytes)
                    </label>
                    <input
                      id="q-mtu"
                      type="number"
                      className="aero-input"
                      data-tooltip="Maximum QUIC UDP datagram payload size (1200 bytes is safest across PPPoE/VPNs)"
                      min={512}
                      max={1450}
                      value={draft.max_datagram_bytes}
                      onChange={(e) => setField("max_datagram_bytes", Number(e.target.value))}
                    />

                    <label className="field-label" htmlFor="q-backoff">
                      Max Reconnect Backoff (s)
                    </label>
                    <input
                      id="q-backoff"
                      type="number"
                      className="aero-input"
                      data-tooltip="Maximum delay between automatic reconnection attempts after a network drop"
                      min={2}
                      max={120}
                      value={draft.reconnect_max_backoff_secs}
                      onChange={(e) =>
                        setField("reconnect_max_backoff_secs", Number(e.target.value))
                      }
                    />

                    <span className="field-label">Telemetry Overlay</span>
                    <label
                      className="checkbox-label"
                      data-tooltip="Show a compact real-time metrics strip below the toolbar when connected or in loopback"
                    >
                      <input
                        type="checkbox"
                        checked={draft.show_telemetry_overlay}
                        onChange={(e) => setField("show_telemetry_overlay", e.target.checked)}
                      />
                      Display live RTT, jitter, packet loss, and bitrate in toolbar
                    </label>
                  </div>
                </div>

                <div className="settings-group">
                  <h3 className="settings-group-title">Live Connection Metrics</h3>
                  <div className="field-grid">
                    <span className="field-label">Round-Trip Time (RTT)</span>
                    <span className="mono">
                      {telemetry.rtt_ms !== null ? `${telemetry.rtt_ms} ms` : "Disconnected"}
                    </span>
                    <span className="field-label">Jitter Buffer Avg</span>
                    <span className="mono">{telemetry.jitter_ms.toFixed(1)} ms</span>
                    <span className="field-label">Packet Loss</span>
                    <span className="mono">{telemetry.packet_loss_pct.toFixed(2)}%</span>
                    <span className="field-label">Voice Bitrate (TX / RX)</span>
                    <span className="mono">
                      {telemetry.tx_kbps.toFixed(1)} / {telemetry.rx_kbps.toFixed(1)} kbps
                    </span>
                    <span className="field-label">Active Talkers</span>
                    <span className="mono">{telemetry.active_talkers}</span>
                  </div>
                </div>
              </>
            )}

            {tab === "identity" && (
              <>
                <div className="settings-group">
                  <h3 className="settings-group-title">Ed25519 Client Identity</h3>
                  <div className="field-grid">
                    <span className="field-label">Public Key Fingerprint</span>
                    <div className="field-inline">
                      <span className="mono" style={{ flex: 1 }}>
                        {identityFingerprint}
                      </span>
                      <button
                        type="button"
                        className="aero-btn"
                        data-tooltip="Copy your public Ed25519 fingerprint to the clipboard"
                        onClick={() => void handleCopyText(identityFingerprint, "fingerprint")}
                      >
                        Copy
                      </button>
                    </div>

                    <span className="field-label">Key Storage</span>
                    <span>
                      Stored locally in OS config directory (<code className="inline-code">identity.key</code>, 0600)
                    </span>

                    <span className="field-label">Export Identity Key</span>
                    <div className="field-inline">
                      {exportedKey ? (
                        <>
                          <input
                            className="aero-input mono"
                            style={{ flex: 1 }}
                            readOnly
                            value={exportedKey}
                          />
                          <button
                            type="button"
                            className="aero-btn"
                            data-tooltip="Copy your private identity key for backup (keep secret!)"
                            onClick={() => void handleCopyText(exportedKey, "identity key")}
                          >
                            Copy
                          </button>
                          <button
                            type="button"
                            className="aero-btn"
                            data-tooltip="Hide secret key from screen"
                            onClick={() => setExportedKey(null)}
                          >
                            Hide
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          className="aero-btn"
                          data-tooltip="Reveal your Ed25519 private key string so you can back it up or migrate devices"
                          onClick={() => void handleExportIdentity()}
                        >
                          Reveal Secret Key for Backup...
                        </button>
                      )}
                    </div>

                    <label className="field-label" htmlFor="import-id-key">
                      Import Identity Key
                    </label>
                    <div className="field-inline">
                      <input
                        id="import-id-key"
                        className="aero-input mono"
                        style={{ flex: 1 }}
                        placeholder="mumina-id-v1:..."
                        data-tooltip="Paste a previously exported mumina-id-v1 key to restore your identity"
                        value={importKeyInput}
                        onChange={(e) => setImportKeyInput(e.target.value)}
                      />
                      <button
                        type="button"
                        className="aero-btn aero-btn-primary"
                        disabled={!importKeyInput.trim()}
                        data-tooltip={
                          !importKeyInput.trim()
                            ? "Paste an exported mumina-id-v1 key first"
                            : "Replace your local identity with this key (disconnects active session)"
                        }
                        onClick={() => void handleImportIdentity()}
                      >
                        Import Key
                      </button>
                    </div>
                  </div>
                  <div style={{ color: "var(--text-muted)", fontSize: 11, marginTop: 6 }}>
                    Keep exported keys private. Importing a key disconnects any active server session.
                  </div>
                  {identityMsg && <div className="diag-ok">{identityMsg}</div>}
                  {identityErr && (
                    <div className="voice-audio-warn" style={{ marginTop: 6 }}>
                      {identityErr}
                    </div>
                  )}
                </div>

                <div className="settings-group">
                  <h3 className="settings-group-title">Pinned TOFU Server Certificates</h3>
                  {draft.bookmarks.filter((b) => b.pinned_fingerprint !== null).length === 0 ? (
                    <div style={{ color: "var(--text-muted)" }}>
                      No pinned server certificates.
                    </div>
                  ) : (
                    draft.bookmarks
                      .filter((b) => b.pinned_fingerprint !== null)
                      .map((bm) => (
                        <div key={bm.id} className="bookmark-row">
                          <div style={{ flex: 1, minWidth: 0 }}>
                            <div>
                              <strong>{bm.label}</strong>{" "}
                              <span className="mono">
                                ({bm.host}:{bm.port})
                              </span>
                            </div>
                            <div
                              className="mono"
                              style={{
                                color: "var(--text-muted)",
                                fontSize: 11,
                                wordBreak: "break-all",
                              }}
                            >
                              {bm.pinned_fingerprint}
                            </div>
                          </div>
                          <button
                            type="button"
                            className="aero-btn aero-btn-xs"
                            data-tooltip="Forget this server's pinned TLS fingerprint"
                            onClick={() => handleUnpinBookmark(bm.id)}
                          >
                            Revoke Pin
                          </button>
                        </div>
                      ))
                  )}
                </div>
              </>
            )}

            {tab === "screen_share" && (
              <ScreenShareSettings draft={draft} setDraft={setDraft} />
            )}

            {tab === "diagnostics" && (
              <>
                <div className="settings-group">
                  <h3 className="settings-group-title">Logging &amp; Diagnostic Bundle</h3>
                  <div className="field-grid">
                    <label className="field-label" htmlFor="log-lvl">
                      Log Verbosity
                    </label>
                    <select
                      id="log-lvl"
                      className="aero-select"
                      data-tooltip="Live tracing filter applied immediately on Save (debug/trace are verbose)"
                      value={draft.log_level}
                      onChange={(e) => setField("log_level", e.target.value)}
                    >
                      <option value="error">error</option>
                      <option value="warn">warn</option>
                      <option value="info">info</option>
                      <option value="debug">debug</option>
                      <option value="trace">trace</option>
                    </select>

                    <span className="field-label">Log Directory</span>
                    <div className="field-inline">
                      <span className="mono" style={{ flex: 1, wordBreak: "break-all" }}>
                        {logDir}
                      </span>
                      <button
                        type="button"
                        className="aero-btn"
                        data-tooltip="Open Mumina's log folder in your system file manager"
                        onClick={() => void handleOpenLogFolder()}
                      >
                        Open Log Folder
                      </button>
                    </div>

                    <span className="field-label">Support Bundle</span>
                    <div className="field-inline">
                      <button
                        type="button"
                        className="aero-btn aero-btn-primary"
                        disabled={busyDiag}
                        data-tooltip="Export logs, settings, and telemetry to a redacted JSON file (secrets stripped)"
                        onClick={() => void handleExportDiagnostics()}
                      >
                        {busyDiag ? "Exporting..." : "Export Diagnostic Bundle (Redacted)"}
                      </button>
                    </div>
                  </div>
                  {diagBundle && (
                    <div className="diag-ok">
                      Exported {diagBundle.byte_len} bytes to{" "}
                      <span className="mono">{diagBundle.path}</span>
                    </div>
                  )}
                  {diagErr && (
                    <div className="voice-audio-warn" style={{ marginTop: 6 }}>
                      {diagErr}
                    </div>
                  )}
                </div>

                <div className="settings-group">
                  <h3 className="settings-group-title">Live Engine Snapshot</h3>
                  <div className="field-grid">
                    <span className="field-label">RTT / Jitter / Loss</span>
                    <span className="mono">
                      {telemetry.rtt_ms !== null ? `${telemetry.rtt_ms} ms` : "—"} |{" "}
                      {telemetry.jitter_ms.toFixed(1)} ms |{" "}
                      {telemetry.packet_loss_pct.toFixed(2)}%
                    </span>
                    <span className="field-label">Voice Throughput</span>
                    <span className="mono">
                      TX {telemetry.tx_kbps.toFixed(1)} kbps / RX {telemetry.rx_kbps.toFixed(1)} kbps
                    </span>
                    <span className="field-label">Jitter PLC / Late Drops</span>
                    <span className="mono">
                      {telemetry.plc_frames} PLC / {telemetry.late_dropped} late
                    </span>
                    <span className="field-label">DPDFNet Timing</span>
                    <span className="mono">
                      {telemetry.denoiser_inference_ms.toFixed(2)} ms / 10 ms hop
                    </span>
                    <span className="field-label">Hotkey Backend</span>
                    <span className="mono">
                      {hotkeyStatus.kind === "active"
                        ? hotkeyStatus.backend
                        : `${hotkeyStatus.kind}: ${hotkeyStatus.reason}`}
                    </span>
                  </div>
                </div>
              </>
            )}
          </section>
        </div>

        <div className="aero-dialog-footer">
          <label
            className="checkbox-label"
            data-tooltip="Reveal comprehensive DSP, DPDFNet, Opus, QUIC, identity, and diagnostics tabs"
          >
            <input
              type="checkbox"
              checked={draft.advanced_mode}
              onChange={(e) => handleToggleAdvanced(e.target.checked)}
            />
            <strong>Advanced Mode</strong> (show DSP, DPDFNet, Opus, QUIC &amp; diagnostics)
          </label>
          <div className="aero-toolbar-group">
            <button
              type="button"
              className="aero-btn"
              data-tooltip="Discard unsaved changes and close (Esc)"
              onClick={onClose}
            >
              Cancel
            </button>
            <button
              type="button"
              className="aero-btn aero-btn-primary"
              disabled={saving}
              data-tooltip="Save and apply all settings changes"
              onClick={() => void handleApply()}
            >
              {saving ? "Saving..." : "OK"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
