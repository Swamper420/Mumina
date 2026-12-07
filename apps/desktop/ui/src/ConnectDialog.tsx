import { useEffect, useRef, useState } from "react";
import { CloseIcon, ConnectIcon } from "./Icons";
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
  const [parsingInvite, setParsingInvite] = useState(false);
  const busy = connecting || parsingInvite;
  const [error, setError] = useState<string | null>(null);
  const [certificate, setCertificate] = useState<
    Exclude<ConnectResult, { outcome: "connected" }> | null
  >(null);
  const tofuPrompt = certificate?.outcome === "tofu_prompt" ? certificate : null;
  const tofuMismatch = certificate?.outcome === "tofu_mismatch" ? certificate : null;
  const certificateRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (certificate) certificateRef.current?.focus();
  }, [certificate]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [busy, onClose]);

  const handleSelectBookmark = (id: string) => {
    setSelectedBookmarkId(id);
    setCertificate(null);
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
    setParsingInvite(true);
    setError(null);
    setCertificate(null);
    try {
      const parsed = await parseInviteUri(inviteUri);
      setHost(parsed.host);
      setPort(parsed.port);
      setExpectedFingerprint(parsed.fingerprint ?? "");
      setSelectedBookmarkId("");
    } catch (err) {
      setError(String(err));
    } finally {
      setParsingInvite(false);
    }
  };

  const runConnect = async (approvedCertificate?: NonNullable<typeof certificate>) => {
    setConnecting(true);
    setError(null);

    try {
      const fingerprint = approvedCertificate?.outcome === "tofu_mismatch"
        ? approvedCertificate.actual_fingerprint
        : approvedCertificate?.fingerprint ?? (expectedFingerprint.trim() || null);

      const result: ConnectResult = await connectServer({
        host: approvedCertificate?.host ?? host.trim(),
        port: approvedCertificate?.port ?? port,
        password: password || null,
        expected_fingerprint: fingerprint,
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
        case "tofu_mismatch":
          setCertificate(result);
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
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !busy) onClose();
      }}
    >
      <div className="aero-dialog aero-dialog-compact">
        <div className="aero-dialog-titlebar">
          <span>Connect to Server</span>
          <button
            type="button"
            className="aero-btn aero-dialog-close"
            aria-label="Close"
            data-tooltip="Close dialog (Esc)"
            onClick={onClose}
            disabled={busy}
          >
            <CloseIcon size={10} />
          </button>
        </div>

        <div className="connect-dialog-body">
          <fieldset className="settings-group" disabled={busy}>
            <h3 className="settings-group-title">Bookmark or Invite URI</h3>
            <div className="field-grid">
              <label className="field-label" htmlFor="bm-select">
                Saved Bookmark
              </label>
              <select
                id="bm-select"
                className="aero-select"
                data-tooltip="Load a previously saved server endpoint and pinned TOFU fingerprint"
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
                  data-tooltip="Paste a mumina:// invite link to auto-fill host, port, and SHA-256 fingerprint"
                  value={inviteUri}
                  onChange={(e) => setInviteUri(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      void handleParseUri();
                    }
                  }}
                />
                <button
                  type="button"
                  className="aero-btn"
                  data-tooltip="Parse invite URI and populate the endpoint fields below"
                  onClick={() => void handleParseUri()}
                >
                  Apply URI
                </button>
              </div>
            </div>
          </fieldset>

          <fieldset className="settings-group" disabled={busy}>
            <h3 className="settings-group-title">Server Endpoint &amp; Credentials</h3>
            <div className="field-grid">
              <label className="field-label" htmlFor="srv-host">
                Host / IP
              </label>
              <input
                id="srv-host"
                className="aero-input mono"
                data-tooltip="Hostname, domain, or IP address of the Mumina server"
                value={host}
                onChange={(e) => {
                  setHost(e.target.value);
                  setCertificate(null);
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && host.trim()) {
                    e.preventDefault();
                    void runConnect();
                  }
                }}
              />

              <label className="field-label" htmlFor="srv-port">
                UDP Port
              </label>
              <input
                id="srv-port"
                type="number"
                className="aero-input mono"
                data-tooltip="Single-port QUIC UDP port (default 7474)"
                min={1}
                max={65535}
                value={port}
                onChange={(e) => {
                  setPort(Number(e.target.value));
                  setCertificate(null);
                }}
              />

              <label className="field-label" htmlFor="srv-pass">
                Server Password
              </label>
              <input
                id="srv-pass"
                type="password"
                className="aero-input"
                placeholder="Shared server password"
                data-tooltip="Shared password required by the Mumina server (leave blank if none)"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && host.trim()) {
                    e.preventDefault();
                    void runConnect();
                  }
                }}
              />

              <span className="field-label">Remember Password</span>
              <label
                className="checkbox-label"
                data-tooltip="Store this server password inside your local user-only settings file"
              >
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
                data-tooltip="Expected SHA-256 TLS certificate fingerprint for Trust-On-First-Use verification"
                value={expectedFingerprint}
                onChange={(e) => {
                  setExpectedFingerprint(e.target.value);
                  setCertificate(null);
                }}
              />

              <label className="field-label" htmlFor="bm-label">
                Bookmark Label
              </label>
              <input
                id="bm-label"
                className="aero-input"
                placeholder="Optional bookmark name"
                data-tooltip="Friendly name shown in your Saved Bookmarks list"
                value={bookmarkLabel}
                onChange={(e) => setBookmarkLabel(e.target.value)}
              />

              <span className="field-label">Remember Server</span>
              <label
                className="checkbox-label"
                data-tooltip="Save this server to your bookmarks and pin its TLS fingerprint after connecting"
              >
                <input
                  type="checkbox"
                  checked={saveBookmark}
                  onChange={(e) => setSaveBookmark(e.target.checked)}
                />
                Save bookmark and pin TOFU certificate fingerprint
              </label>
            </div>
          </fieldset>

          {tofuPrompt && (
            <div ref={certificateRef} tabIndex={-1} className="aero-alert aero-alert-warn">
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
                  disabled={busy}
                  data-tooltip="Accept this certificate, pin its SHA-256 fingerprint, and connect"
                  onClick={() => void runConnect(tofuPrompt)}
                >
                  Trust &amp; Pin Certificate
                </button>
                <button
                  type="button"
                  className="aero-btn"
                  disabled={busy}
                  data-tooltip="Reject this certificate and abort connecting"
                  onClick={() => setCertificate(null)}
                >
                  Reject
                </button>
              </div>
            </div>
          )}

          {tofuMismatch && (
            <div ref={certificateRef} tabIndex={-1} className="aero-alert aero-alert-danger">
              <div className="aero-alert-title">
                SECURITY WARNING: Server Certificate Fingerprint Mismatch
              </div>
              <div>
                The server at{" "}
                <span className="mono">
                  {tofuMismatch.host}:{tofuMismatch.port}
                </span>{" "}
                presented a different certificate. Verify the new fingerprint
                with the server operator before trusting it. A successful
                connection will replace the old certificate in the saved bookmark
                for this endpoint.
              </div>
              <div className="mono aero-fp-box">
                Previous: {tofuMismatch.expected_fingerprint}
                {"\n"}
                New: {tofuMismatch.actual_fingerprint}
              </div>
              <div className="aero-toolbar-group" style={{ marginTop: 8 }}>
                <button
                  type="button"
                  className="aero-btn aero-btn-primary"
                  disabled={busy}
                  data-tooltip="Replace the previously pinned fingerprint with the new certificate and connect"
                  onClick={() => void runConnect(tofuMismatch)}
                >
                  Trust New Certificate &amp; Connect
                </button>
                <button
                  type="button"
                  className="aero-btn"
                  disabled={busy}
                  data-tooltip="Reject the changed certificate and abort connecting"
                  onClick={() => setCertificate(null)}
                >
                  Reject
                </button>
              </div>
            </div>
          )}

          {error && (
            <div className="aero-alert aero-alert-danger" role="alert">
              <div className="aero-alert-title">Connection Error</div>
              <div>{error}</div>
            </div>
          )}
        </div>

        <div className="aero-dialog-footer">
          <span
            style={{ color: "var(--text-secondary)", fontSize: 11.5 }}
            data-tooltip="Encrypted single-port UDP QUIC transport with TLS 1.3 and TOFU pinning"
          >
            Transport: QUIC / TLS 1.3 (TOFU)
          </span>
          <div className="aero-toolbar-group">
            <button
              type="button"
              className="aero-btn"
              data-tooltip="Close without connecting (Esc)"
              onClick={onClose}
              disabled={busy}
            >
              Cancel
            </button>
            <button
              type="button"
              className="aero-btn aero-btn-primary"
              disabled={busy || !host.trim()}
              data-tooltip={
                !host.trim()
                  ? "Enter a server host or IP address first"
                  : "Establish QUIC connection and authenticate with your Ed25519 identity"
              }
              onClick={() => void runConnect()}
            >
              <ConnectIcon size={13} />
              <span>{connecting ? "Connecting..." : "Connect"}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
