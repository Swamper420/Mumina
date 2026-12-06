import { useEffect, useState } from "react";
import { getBootstrapState, listAudioDevices, updateSettings } from "./ipc";
import { SettingsDialog } from "./SettingsDialog";
import type { ClientBootstrapState, ClientSettings } from "./types";

const SAMPLE_CHANNELS = [
  { id: 1, name: "Lobby", kind: "voice" as const },
  { id: 2, name: "Gaming", kind: "voice" as const },
  { id: 3, name: "general-chat", kind: "text" as const },
];

export function App() {
  const [bootstrap, setBootstrap] = useState<ClientBootstrapState | null>(null);
  const [selectedChannelId, setSelectedChannelId] = useState<number>(1);
  const [muted, setMuted] = useState(false);
  const [deafened, setDeafened] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [draftMessage, setDraftMessage] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void getBootstrapState()
      .then(setBootstrap)
      .catch((err: unknown) => setError(String(err)));
  }, []);

  const handleSaveSettings = async (next: ClientSettings) => {
    const saved = await updateSettings(next);
    const refreshed = await getBootstrapState();
    setBootstrap({ ...refreshed, settings: saved });
  };

  const handleRefreshDevices = async () => {
    const devices = await listAudioDevices();
    setBootstrap((prev) => (prev ? { ...prev, devices } : prev));
  };

  const denoiserLabel = () => {
    if (!bootstrap) return "Loading...";
    switch (bootstrap.denoiser_status.kind) {
      case "bypassed":
        return "Denoiser: Bypass";
      case "dpdf_net_active":
        return `DPDFNet: ${bootstrap.denoiser_status.model}`;
      case "model_missing":
        return "DPDFNet: Weights Not Installed";
    }
  };

  const denoiserLedClass = () => {
    if (!bootstrap) return "led-offline";
    switch (bootstrap.denoiser_status.kind) {
      case "dpdf_net_active":
        return "led-online";
      case "model_missing":
        return "led-warn";
      case "bypassed":
        return "led-offline";
    }
  };

  const selectedChannel =
    SAMPLE_CHANNELS.find((c) => c.id === selectedChannelId) ?? SAMPLE_CHANNELS[0];

  return (
    <div className="aero-shell">
      <header className="aero-toolbar">
        <div className="aero-toolbar-group">
          <span className="aero-brand">Mumina</span>
          <span className="aero-pill">
            <span className="led led-offline" />
            Disconnected
          </span>
          <span className="aero-pill">
            <span className={`led ${denoiserLedClass()}`} />
            {denoiserLabel()}
          </span>
        </div>

        <div className="aero-toolbar-group">
          <button type="button" className="aero-btn aero-btn-primary" disabled>
            Connect (Milestone 2)
          </button>
          <button
            type="button"
            className="aero-btn"
            onClick={() => setSettingsOpen(true)}
            disabled={!bootstrap}
          >
            Settings...
          </button>
        </div>
      </header>

      <main className="aero-main">
        <aside className="aero-sidebar">
          <div className="aero-section-header">Channels</div>
          <div className="channel-tree">
            {SAMPLE_CHANNELS.map((ch) => (
              <div key={ch.id}>
                <button
                  type="button"
                  className={`channel-item ${selectedChannelId === ch.id ? "is-selected" : ""}`}
                  onClick={() => setSelectedChannelId(ch.id)}
                >
                  <span>{ch.kind === "voice" ? "[V]" : "#"}</span>
                  <span>{ch.name}</span>
                </button>
                {ch.id === 1 && (
                  <div className="channel-peers">
                    <div className="peer-row">
                      <span className="led led-offline" />
                      <span>{bootstrap?.settings.nickname ?? "Guest"} (local)</span>
                    </div>
                  </div>
                )}
              </div>
            ))}
          </div>

          <div className="voice-dock">
            <div className="voice-meta">
              <span>
                Mode:{" "}
                {bootstrap?.settings.voice_mode === "voice_activity" ? "VAD" : "Push-to-Talk"}
              </span>
              <span className="mono">
                {bootstrap?.settings.voice_mode === "push_to_talk"
                  ? bootstrap.settings.ptt_hotkey
                  : `${bootstrap?.settings.vad_sensitivity_db ?? -38} dB`}
              </span>
            </div>
            <div className="voice-dock-row">
              <button
                type="button"
                className={`aero-btn aero-btn-danger ${muted ? "is-active" : ""}`}
                onClick={() => setMuted((m) => !m)}
              >
                {muted ? "Unmute" : "Mute"}
              </button>
              <button
                type="button"
                className={`aero-btn aero-btn-danger ${deafened ? "is-active" : ""}`}
                onClick={() => setDeafened((d) => !d)}
              >
                {deafened ? "Undeafen" : "Deafen"}
              </button>
            </div>
          </div>
        </aside>

        <section className="chat-pane">
          <div className="aero-section-header">
            {selectedChannel.kind === "voice" ? "[Voice & Text] " : "# "}
            {selectedChannel.name}
          </div>

          <div className="chat-messages">
            {error && (
              <div className="chat-msg">
                <div className="chat-msg-head">
                  <span className="chat-author">System Error</span>
                </div>
                <div className="chat-body">{error}</div>
              </div>
            )}
            <div className="chat-msg">
              <div className="chat-msg-head">
                <span className="chat-author">System</span>
                <span className="chat-time">Milestone 0 Shell</span>
              </div>
              <div className="chat-body">
                Mumina desktop shell booted cleanly (Windows 7 Aero, zero animations). Open{" "}
                <strong>Settings...</strong> to configure audio devices, PTT/VAD, and toggle{" "}
                <strong>Advanced Mode</strong> for exhaustive DSP, DPDFNet, Opus, and QUIC
                controls.
              </div>
            </div>
          </div>

          <form
            className="chat-composer"
            onSubmit={(e) => {
              e.preventDefault();
              setDraftMessage("");
            }}
          >
            <input
              className="aero-input"
              placeholder={`Message #${selectedChannel.name} (encrypted chat arrives in Milestone 4)...`}
              value={draftMessage}
              onChange={(e) => setDraftMessage(e.target.value)}
            />
            <button type="submit" className="aero-btn" disabled>
              Send
            </button>
          </form>
        </section>
      </main>

      <footer className="aero-statusbar">
        <span>
          Identity:{" "}
          <span className="mono">{bootstrap?.identity_fingerprint ?? "initializing..."}</span>
        </span>
        <span>
          Mumina v{bootstrap?.app_version ?? "0.1.0"} | Transport: QUIC/TLS 1.3 | Animations: Off
        </span>
      </footer>

      {settingsOpen && bootstrap && (
        <SettingsDialog
          initialSettings={bootstrap.settings}
          devices={bootstrap.devices}
          identityFingerprint={bootstrap.identity_fingerprint}
          denoiserStatus={bootstrap.denoiser_status}
          onRefreshDevices={handleRefreshDevices}
          onSave={handleSaveSettings}
          onClose={() => setSettingsOpen(false)}
        />
      )}
    </div>
  );
}
