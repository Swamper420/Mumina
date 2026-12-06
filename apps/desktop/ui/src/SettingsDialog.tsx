import { useEffect, useState } from "react";
import {
  exportDiagnosticBundle,
  exportIdentityKey,
  getLogDir,
  importIdentityKey,
  openLogFolder,
} from "./ipc";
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

type SettingsTab =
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

interface SettingsDialogProps {
  initialSettings: ClientSettings;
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
  const [tab, setTab] = useState<SettingsTab>("general");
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

  const handleToggleAdvanced = (enabled: boolean) => {
    setField("advanced_mode", enabled);
    if (!enabled && tab !== "general" && tab !== "audio_basic") {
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
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Mumina Settings">
      <div className="aero-dialog">
        <div className="aero-dialog-titlebar">
          <span>Settings — {draft.advanced_mode ? "Advanced Mode" : "Basic Mode"}</span>
          <button type="button" className="aero-btn" onClick={onClose}>
            X
          </button>
        </div>

        <div className="aero-dialog-body">
          <nav className="settings-nav" aria-label="Settings categories">
            <button
              type="button"
              className={`settings-tab ${tab === "general" ? "is-selected" : ""}`}
              onClick={() => setTab("general")}
            >
              General &amp; Servers
            </button>
            <button
              type="button"
              className={`settings-tab ${tab === "audio_basic" ? "is-selected" : ""}`}
              onClick={() => setTab("audio_basic")}
            >
              Audio &amp; Voice
            </button>
            <button
              type="button"
              className={`settings-tab ${tab === "screen_share" ? "is-selected" : ""}`}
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
                  onClick={() => setTab("audio_io")}
                >
                  Audio I/O &amp; DSP
                </button>
                <button
                  type="button"
                  className={`settings-tab ${tab === "dpdfnet" ? "is-selected" : ""}`}
                  onClick={() => setTab("dpdfnet")}
                >
                  DPDFNet Denoiser
                </button>
                <button
                  type="button"
                  className={`settings-tab ${tab === "vad_ptt" ? "is-selected" : ""}`}
                  onClick={() => setTab("vad_ptt")}
                >
                  VAD &amp; PTT Timing
                </button>
                <button
                  type="button"
                  className={`settings-tab ${tab === "opus_jitter" ? "is-selected" : ""}`}
                  onClick={() => setTab("opus_jitter")}
                >
                  Opus &amp; Jitter Buffer
                </button>
                <button
                  type="button"
                  className={`settings-tab ${tab === "network" ? "is-selected" : ""}`}
                  onClick={() => setTab("network")}
                >
                  Network &amp; QUIC
                </button>
                <button
                  type="button"
                  className={`settings-tab ${tab === "identity" ? "is-selected" : ""}`}
                  onClick={() => setTab("identity")}
                >
                  Identity &amp; TOFU
                </button>
                <button
                  type="button"
                  className={`settings-tab ${tab === "diagnostics" ? "is-selected" : ""}`}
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
                      value={draft.nickname}
                      maxLength={32}
                      onChange={(e) => setField("nickname", e.target.value)}
                    />
                    <span className="field-label">Desktop Notifications</span>
                    <label className="checkbox-label">
                      <input
                        type="checkbox"
                        checked={draft.desktop_notifications}
                        onChange={(e) => setField("desktop_notifications", e.target.checked)}
                      />
                      Show desktop notifications for new messages
                    </label>
                    <span className="field-label">Sound Cues</span>
                    <label className="checkbox-label">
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
                        </span>
                      </div>
                      <div className="aero-toolbar-group">
                        {bm.pinned_fingerprint && (
                          <button
                            type="button"
                            className="aero-btn"
                            onClick={() => handleUnpinBookmark(bm.id)}
                          >
                            Revoke Pin
                          </button>
                        )}
                        <button
                          type="button"
                          className="aero-btn"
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
                      value={newBmLabel}
                      onChange={(e) => setNewBmLabel(e.target.value)}
                    />
                    <input
                      className="aero-input mono"
                      style={{ flex: 1 }}
                      placeholder="Host / IP"
                      value={newBmHost}
                      onChange={(e) => setNewBmHost(e.target.value)}
                    />
                    <input
                      type="number"
                      className="aero-input mono"
                      style={{ width: 72 }}
                      min={1}
                      max={65535}
                      value={newBmPort}
                      onChange={(e) => setNewBmPort(Number(e.target.value))}
                    />
                    <button type="button" className="aero-btn" onClick={handleAddBookmark}>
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
                      <button type="button" className="aero-btn" onClick={() => void onRefreshDevices()}>
                        Refresh
                      </button>
                    </div>

                    <label className="field-label" htmlFor="out-dev">
                      Speaker / Headset Output
                    </label>
                    <select
                      id="out-dev"
                      className="aero-select"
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
                      value={draft.output_volume_pct}
                      onChange={(e) => setField("output_volume_pct", Number(e.target.value))}
                    />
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
                            value={draft.ptt_hotkey}
                            onChange={(e) => setField("ptt_hotkey", e.target.value)}
                          />
                          <button
                            type="button"
                            className={`aero-btn ${capturingKey ? "is-active" : ""}`}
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
                    <label className="checkbox-label">
                      <input
                        type="checkbox"
                        checked={draft.noise_suppression_enabled}
                        onChange={(e) => setField("noise_suppression_enabled", e.target.checked)}
                      />
                      Enable client-side DPDFNet noise suppression
                    </label>

                    <span className="field-label" />
                    <label className="checkbox-label">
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
                      <div className="input-meter" title="Post-DPDFNet Mic Level">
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
                      min={0}
                      max={300}
                      value={draft.high_pass_filter_hz}
                      onChange={(e) => setField("high_pass_filter_hz", Number(e.target.value))}
                    />

                    <span className="field-label">WASAPI Exclusive (Windows)</span>
                    <label className="checkbox-label">
                      <input
                        type="checkbox"
                        checked={draft.wasapi_exclusive_mode}
                        onChange={(e) => setField("wasapi_exclusive_mode", e.target.checked)}
                      />
                      Request exclusive low-latency audio stream
                    </label>

                    <span className="field-label">Output Soft Limiter</span>
                    <label className="checkbox-label">
                      <input
                        type="checkbox"
                        checked={draft.soft_limiter_enabled}
                        onChange={(e) => setField("soft_limiter_enabled", e.target.checked)}
                      />
                      Prevent clipping when multiple peers speak simultaneously
                    </label>
                  </div>
                </div>

                <div className="settings-group">
                  <h3 className="settings-group-title">Loopback RMS / Peak Meter</h3>
                  <div className="field-inline" style={{ marginBottom: 8 }}>
                    <button
                      type="button"
                      className={`aero-btn ${loopbackActive ? "is-active" : ""}`}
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
                  <div className="input-meter" title="Post-DPDFNet RMS">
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
                    <span className="mono">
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
                      value={draft.dpdfnet_wet_mix_pct}
                      onChange={(e) => setField("dpdfnet_wet_mix_pct", Number(e.target.value))}
                    />
                  </div>
                </div>

                <div className="settings-group">
                  <h3 className="settings-group-title">Model Weights (SHA-256 Verified)</h3>
                  <label className="checkbox-label" style={{ marginBottom: 6 }}>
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
                            className="aero-btn aero-btn-primary"
                            disabled={busyModelId !== null}
                            onClick={() => void handleDownload(m.id)}
                          >
                            {busyModelId === m.id ? "Downloading..." : "Download"}
                          </button>
                        )}
                        {m.installed && (
                          <button
                            type="button"
                            className="aero-btn"
                            disabled={busyModelId !== null}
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
                      onClick={() => void handleLoopbackClick()}
                    >
                      {loopbackActive ? "Stop Loopback Test" : "Start Loopback Test"}
                    </button>
                    <span className="mono" style={{ color: "var(--text-muted)" }}>
                      {loopbackActive
                        ? "Listening to denoised mic output"
                        : "Routes Capture -> DPDFNet -> Opus -> Playback locally"}
                    </span>
                  </div>
                  <div className="field-grid">
                    <span className="field-label">
                      Pre-DPDFNet ({telemetry.pre_denoise_level_db.toFixed(1)} dBFS)
                    </span>
                    <div className="input-meter">
                      <div
                        className="input-meter-fill"
                        style={{ width: `${levelDbToPercent(telemetry.pre_denoise_level_db)}%` }}
                      />
                    </div>
                    <span className="field-label">
                      Post-DPDFNet ({telemetry.input_level_db.toFixed(1)} dBFS)
                    </span>
                    <div className="input-meter">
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
                    value={draft.opus_bitrate_kbps}
                    onChange={(e) => setField("opus_bitrate_kbps", Number(e.target.value))}
                  />

                  <span className="field-label">Variable Bitrate (VBR)</span>
                  <label className="checkbox-label">
                    <input
                      type="checkbox"
                      checked={draft.opus_vbr}
                      onChange={(e) => setField("opus_vbr", e.target.checked)}
                    />
                    Enable Opus VBR
                  </label>

                  <span className="field-label">In-Band FEC</span>
                  <label className="checkbox-label">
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
                    min={0}
                    max={50}
                    value={draft.opus_expected_packet_loss_pct}
                    onChange={(e) =>
                      setField("opus_expected_packet_loss_pct", Number(e.target.value))
                    }
                  />

                  <span className="field-label">Discontinuous Tx (DTX)</span>
                  <label className="checkbox-label">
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
                      value={draft.jitter_min_ms}
                      onChange={(e) => setField("jitter_min_ms", Number(e.target.value))}
                    />
                    <input
                      type="number"
                      className="aero-input"
                      style={{ width: 72 }}
                      value={draft.jitter_target_ms}
                      onChange={(e) => setField("jitter_target_ms", Number(e.target.value))}
                    />
                    <input
                      type="number"
                      className="aero-input"
                      style={{ width: 72 }}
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
                      min={2}
                      max={120}
                      value={draft.reconnect_max_backoff_secs}
                      onChange={(e) =>
                        setField("reconnect_max_backoff_secs", Number(e.target.value))
                      }
                    />

                    <span className="field-label">Telemetry Overlay</span>
                    <label className="checkbox-label">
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
                        onClick={() => void handleCopyText(identityFingerprint, "fingerprint")}
                      >
                        Copy
                      </button>
                    </div>

                    <span className="field-label">Key Storage</span>
                    <span>Stored locally in OS config directory (`identity.key`, 0600)</span>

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
                            onClick={() => void handleCopyText(exportedKey, "identity key")}
                          >
                            Copy
                          </button>
                          <button
                            type="button"
                            className="aero-btn"
                            onClick={() => setExportedKey(null)}
                          >
                            Hide
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          className="aero-btn"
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
                        value={importKeyInput}
                        onChange={(e) => setImportKeyInput(e.target.value)}
                      />
                      <button
                        type="button"
                        className="aero-btn aero-btn-primary"
                        disabled={!importKeyInput.trim()}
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
                            className="aero-btn"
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
              <>
                <div className="settings-group">
                  <h3 className="settings-group-title">Screen Sharing Quality &amp; Encoding</h3>
                  <div className="field-grid">
                    <span className="field-label">Max Resolution</span>
                    <select
                      className="aero-select"
                      value={`${draft.screen_share_max_width}x${draft.screen_share_max_height}`}
                      onChange={(e) => {
                        const [w, h] = e.target.value.split("x").map(Number);
                        if (w && h) {
                          setDraft((prev) => ({
                            ...prev,
                            screen_share_max_width: w,
                            screen_share_max_height: h,
                          }));
                        }
                      }}
                    >
                      <option value="854x480">480p (854×480) — Low Bandwidth</option>
                      <option value="1280x720">720p (1280×720) — Recommended Default</option>
                      <option value="1600x900">900p (1600×900) — Balanced</option>
                      <option value="1920x1080">1080p (1920×1080) — Crisp Text</option>
                    </select>

                    <span className="field-label">Target Frame Rate</span>
                    <div className="field-inline">
                      <input
                        type="range"
                        min={5}
                        max={30}
                        step={1}
                        value={draft.screen_share_fps}
                        onChange={(e) =>
                          setDraft((prev) => ({
                            ...prev,
                            screen_share_fps: Number(e.target.value),
                          }))
                        }
                      />
                      <span className="mono">{draft.screen_share_fps} FPS</span>
                    </div>

                    <span className="field-label">JPEG Quality</span>
                    <div className="field-inline">
                      <input
                        type="range"
                        min={35}
                        max={95}
                        step={5}
                        value={draft.screen_share_jpeg_quality}
                        onChange={(e) =>
                          setDraft((prev) => ({
                            ...prev,
                            screen_share_jpeg_quality: Number(e.target.value),
                          }))
                        }
                      />
                      <span className="mono">{draft.screen_share_jpeg_quality}%</span>
                    </div>

                    <span className="field-label">Delta Compression</span>
                    <label className="checkbox-label">
                      <input
                        type="checkbox"
                        checked={draft.screen_share_tile_delta}
                        onChange={(e) =>
                          setDraft((prev) => ({
                            ...prev,
                            screen_share_tile_delta: e.target.checked,
                          }))
                        }
                      />
                      <span>Send 64×64 dirty JPEG tiles &amp; skip static frames</span>
                    </label>
                  </div>
                </div>

                <div className="settings-group">
                  <h3 className="settings-group-title">Capture Transport Notes</h3>
                  <div className="channel-dialog-hint">
                    Video travels over QUIC <span className="mono">StreamKind::VideoTrack (0x10)</span>{" "}
                    through the video-blind SFU server. Only peers who click <strong>Watch Stream</strong>{" "}
                    receive frames; idle screens send 0 kbps when dirty-tile delta compression is enabled.
                  </div>
                </div>
              </>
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
          <label className="checkbox-label">
            <input
              type="checkbox"
              checked={draft.advanced_mode}
              onChange={(e) => handleToggleAdvanced(e.target.checked)}
            />
            <strong>Advanced Mode</strong> (show DSP, DPDFNet, Opus, QUIC &amp; diagnostics)
          </label>
          <div className="aero-toolbar-group">
            <button type="button" className="aero-btn" onClick={onClose}>
              Cancel
            </button>
            <button
              type="button"
              className="aero-btn aero-btn-primary"
              disabled={saving}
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
