import { useState } from "react";
import { connectServer, parseInviteUri } from "./ipc";
import type { ClientSnapshot, ConnectResult, ServerBookmark } from "./types";

interface ConnectDialogProps {
  bookmarks: ServerBookmark[];
  onConnected: (snapshot: ClientSnapshot) => void;
  onClose: () => void;
}

export function ConnectDialog({
  bookmarks,
  onConnected,
  onClose,
}: ConnectDialogProps) {
  const initialBm = bookmarks[0];
  const [selectedBookmarkId, setSelectedBookmarkId] = useState<string>(
    initialBm?.id ?? ""
  );
  const [inviteUri, setInviteUri] = useState("");
  const [host, setHost] = useState(initialBm?.host ?? "127.0.0.1");
  const [port, setPort] = useState(initialBm?.port ?? 7474);
  const [password, setPassword] = useState(initialBm?.saved_password ?? "");
  const [rememberPassword, setRememberPassword] = useState(true);
  const [expectedFingerprint, setExpectedFingerprint] = useState(
    initialBm?.pinned_fingerprint ?? ""
  );
  const [bookmarkLabel, setBookmarkLabel] = useState(initialBm?.label ?? "");
  const [saveBookmark, setSaveBookmark] = useState(true);

  const [connecting, setConnecting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [tofuPrompt, setTofuPrompt] = useState<{
    host: string;
    port: number;
    fingerprint: string;
  } | null>(null);
  const [tofuMismatch, setTofuMismatch] = useState<{
    host: string;
    port: number;
    expected_fingerprint: string;
    actual_fingerprint: string;
  } | null>(null);

  const handleSelectBookmark = (id: string) => {
    setSelectedBookmarkId(id);
    setTofuPrompt(null);
    setTofuMismatch(null);
    setError(null);
    const bm = bookmarks.find((b) => b.id === id);
    if (bm) {
      setHost(bm.host);
      setPort(bm.port);
      setBookmarkLabel(bm.label);
      setExpectedFingerprint(bm.pinned_fingerprint ?? "");
      setPassword(bm.saved_password ?? "");
    }
  };

  const handleParseUri = async () => {
    if (!inviteUri.trim()) return;
    setError(null);
    setTofuPrompt(null);
    setTofuMismatch(null);
    try {
      const parsed = await parseInviteUri(inviteUri);
      setHost(parsed.host);
      setPort(parsed.port);
      setExpectedFingerprint(parsed.fingerprint ?? "");
      setSelectedBookmarkId("");
    } catch (err) {
      setError(String(err));
    }
  };

  const runConnect = async (overrideFingerprint?: string | null) => {
    setConnecting(true);
    setError(null);
    setTofuPrompt(null);
    setTofuMismatch(null);

    try {
      const fpToUse =
        overrideFingerprint !== undefined
          ? overrideFingerprint
          : expectedFingerprint.trim() || null;

      const result: ConnectResult = await connectServer({
        host: host.trim(),
        port: Number(port),
        password: password || null,
        expected_fingerprint: fpToUse,
        save_bookmark: saveBookmark,
        bookmark_label: bookmarkLabel.trim() || null,
        remember_password: rememberPassword,
      });

      switch (result.outcome) {
        case "connected":
          onConnected(result.snapshot);
          onClose();
          break;
        case "tofu_prompt":
          setTofuPrompt({
            host: result.host,
            port: result.port,
            fingerprint: result.fingerprint,
          });
          break;
        case "tofu_mismatch":
          setTofuMismatch({
            host: result.host,
            port: result.port,
            expected_fingerprint: result.expected_fingerprint,
            actual_fingerprint: result.actual_fingerprint,
          });
          break;
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setConnecting(false);
    }
  };

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Connect to Mumina Server"
    >
      <div className="aero-dialog aero-dialog-compact">
        <div className="aero-dialog-titlebar">
          <span>Connect to Server</span>
          <button type="button" className="aero-btn" onClick={onClose}>
            X
          </button>
        </div>

        <div className="connect-dialog-body">
          <div className="settings-group">
            <h3 className="settings-group-title">Bookmark or Invite URI</h3>
            <div className="field-grid">
              <label className="field-label" htmlFor="bm-select">
                Saved Bookmark
              </label>
              <select
                id="bm-select"
                className="aero-select"
                value={selectedBookmarkId}
                onChange={(e) => handleSelectBookmark(e.target.value)}
              >
                <option value="">(Custom Server)</option>
                {bookmarks.map((bm) => (
                  <option key={bm.id} value={bm.id}>
                    {bm.label} ({bm.host}:{bm.port})
                  </option>
                ))}
              </select>

              <label className="field-label" htmlFor="invite-uri">
                Invite URI
              </label>
              <div className="field-inline">
                <input
                  id="invite-uri"
                  className="aero-input mono"
                  style={{ flex: 1 }}
                  placeholder="mumina://host:7474#sha256:..."
                  value={inviteUri}
                  onChange={(e) => setInviteUri(e.target.value)}
                />
                <button
                  type="button"
                  className="aero-btn"
                  onClick={() => void handleParseUri()}
                >
                  Apply URI
                </button>
              </div>
            </div>
          </div>

          <div className="settings-group">
            <h3 className="settings-group-title">Server Endpoint &amp; Credentials</h3>
            <div className="field-grid">
              <label className="field-label" htmlFor="srv-host">
                Host / IP
              </label>
              <input
                id="srv-host"
                className="aero-input mono"
                value={host}
                onChange={(e) => setHost(e.target.value)}
              />

              <label className="field-label" htmlFor="srv-port">
                UDP Port
              </label>
              <input
                id="srv-port"
                type="number"
                className="aero-input mono"
                min={1}
                max={65535}
                value={port}
                onChange={(e) => setPort(Number(e.target.value))}
              />

              <label className="field-label" htmlFor="srv-pass">
                Server Password
              </label>
              <input
                id="srv-pass"
                type="password"
                className="aero-input"
                placeholder="Shared server password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
              />

              <span className="field-label">Remember Password</span>
              <label className="checkbox-label">
                <input
                  type="checkbox"
                  checked={rememberPassword}
                  onChange={(e) => setRememberPassword(e.target.checked)}
                />
                Save password with the bookmark (stored in your user-only settings file)
              </label>

              <label className="field-label" htmlFor="srv-fp">
                Pinned Fingerprint
              </label>
              <input
                id="srv-fp"
                className="aero-input mono"
                placeholder="(Unpinned — prompt on first connect)"
                value={expectedFingerprint}
                onChange={(e) => setExpectedFingerprint(e.target.value)}
              />

              <label className="field-label" htmlFor="bm-label">
                Bookmark Label
              </label>
              <input
                id="bm-label"
                className="aero-input"
                placeholder="Optional bookmark name"
                value={bookmarkLabel}
                onChange={(e) => setBookmarkLabel(e.target.value)}
              />

              <span className="field-label">Remember Server</span>
              <label className="checkbox-label">
                <input
                  type="checkbox"
                  checked={saveBookmark}
                  onChange={(e) => setSaveBookmark(e.target.checked)}
                />
                Save bookmark and pin TOFU certificate fingerprint
              </label>
            </div>
          </div>

          {tofuPrompt && (
            <div className="aero-alert aero-alert-warn">
              <div className="aero-alert-title">
                Verify Server Certificate (Trust-On-First-Use)
              </div>
              <div>
                First time connecting to{" "}
                <span className="mono">
                  {tofuPrompt.host}:{tofuPrompt.port}
                </span>
                . Confirm this SHA-256 certificate fingerprint with the server
                operator before trusting:
              </div>
              <div className="mono aero-fp-box">{tofuPrompt.fingerprint}</div>
              <div className="aero-toolbar-group" style={{ marginTop: 8 }}>
                <button
                  type="button"
                  className="aero-btn aero-btn-primary"
                  disabled={connecting}
                  onClick={() => {
                    setExpectedFingerprint(tofuPrompt.fingerprint);
                    void runConnect(tofuPrompt.fingerprint);
                  }}
                >
                  Trust &amp; Pin Certificate
                </button>
                <button
                  type="button"
                  className="aero-btn"
                  onClick={() => setTofuPrompt(null)}
                >
                  Reject
                </button>
              </div>
            </div>
          )}

          {tofuMismatch && (
            <div className="aero-alert aero-alert-danger">
              <div className="aero-alert-title">
                SECURITY WARNING: Server Certificate Fingerprint Mismatch
              </div>
              <div>
                The server at{" "}
                <span className="mono">
                  {tofuMismatch.host}:{tofuMismatch.port}
                </span>{" "}
                presented a different certificate than the pinned TOFU
                fingerprint. Connection aborted.
              </div>
              <div className="mono aero-fp-box">
                Expected: {tofuMismatch.expected_fingerprint}
                {"\n"}
                Received: {tofuMismatch.actual_fingerprint}
              </div>
            </div>
          )}

          {error && (
            <div className="aero-alert aero-alert-danger">
              <div className="aero-alert-title">Connection Error</div>
              <div>{error}</div>
            </div>
          )}
        </div>

        <div className="aero-dialog-footer">
          <span style={{ color: "var(--text-secondary)", fontSize: 11.5 }}>
            Transport: QUIC / TLS 1.3 (TOFU)
          </span>
          <div className="aero-toolbar-group">
            <button type="button" className="aero-btn" onClick={onClose}>
              Cancel
            </button>
            <button
              type="button"
              className="aero-btn aero-btn-primary"
              disabled={connecting || !host.trim()}
              onClick={() => void runConnect()}
            >
              {connecting ? "Connecting..." : "Connect"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
