import { useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { CloseIcon, ConnectIcon } from "./Icons";
import { cancelConnect, connectServer, parseInviteUri } from "./ipc";
import type { ClientSnapshot, ConnectResult, ServerBookmark } from "./types";

const DEFAULT_PORT = 7474;

interface ConnectDialogProps {
  bookmarks: ServerBookmark[];
  onConnected: (snapshot: ClientSnapshot) => void;
  onClose: () => void;
}

/** `host`, `host:port`, `[v6]:port` as typed by people (default port omitted). */
function formatAddress(host: string, port: number): string {
  const h = host.includes(":") ? `[${host}]` : host;
  return port === DEFAULT_PORT ? host : `${h}:${port}`;
}

interface Target {
  host: string;
  port: number;
  fingerprint: string | null;
}

/** Accepts a plain address (`host`, `host:port`, `[v6]:port`, bare IPv6) or a `mumina://` invite. */
async function resolveAddress(raw: string): Promise<Target> {
  const text = raw.trim();
  if (/^mumina:\/\//i.test(text)) {
    const parsed = await parseInviteUri(text);
    return { host: parsed.host, port: parsed.port, fingerprint: parsed.fingerprint };
  }
  // Bare IPv6 (several colons, no brackets): the whole thing is the host.
  if ((text.match(/:/g)?.length ?? 0) > 1 && !text.startsWith("[")) {
    return { host: text, port: DEFAULT_PORT, fingerprint: null };
  }
  const parsed = await parseInviteUri(`mumina://${text}`);
  return { host: parsed.host, port: parsed.port, fingerprint: null };
}

export function ConnectDialog({ bookmarks, onConnected, onClose }: ConnectDialogProps) {
  const initialBm = bookmarks[0];
  const [selectedId, setSelectedId] = useState<string>(initialBm?.id ?? "");
  const [address, setAddress] = useState(
    initialBm ? formatAddress(initialBm.host, initialBm.port) : ""
  );
  const [password, setPassword] = useState(initialBm?.saved_password ?? "");
  const [showMore, setShowMore] = useState(false);
  const [fingerprint, setFingerprint] = useState("");
  const [bookmarkLabel, setBookmarkLabel] = useState(initialBm?.label ?? "");
  const [saveBookmark, setSaveBookmark] = useState(true);
  const [rememberPassword, setRememberPassword] = useState(true);

  const [connecting, setConnecting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [certificate, setCertificate] = useState<
    Exclude<ConnectResult, { outcome: "connected" }> | null
  >(null);
  const tofuPrompt = certificate?.outcome === "tofu_prompt" ? certificate : null;
  const tofuMismatch = certificate?.outcome === "tofu_mismatch" ? certificate : null;
  const certificateRef = useRef<HTMLDivElement>(null);
  /** Set when the user stops an attempt, so its "cancelled" rejection is not shown as an error. */
  const cancelRequested = useRef(false);
  const addressRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (certificate) certificateRef.current?.focus();
  }, [certificate]);

  useEffect(() => {
    // Focus the address box on open when there is nothing saved to pick from.
    if (bookmarks.length === 0) addressRef.current?.focus();
  }, []);

  /** Stop a running attempt (the form stays open to fix the address), else close the dialog. */
  const stopConnecting = () => {
    cancelRequested.current = true;
    void cancelConnect();
  };
  const closeDialog = () => {
    if (connecting) stopConnecting();
    onClose();
  };

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      if (connecting) stopConnecting();
      else onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [connecting, onClose]);

  const selectBookmark = (bm: ServerBookmark) => {
    setSelectedId(bm.id);
    setAddress(formatAddress(bm.host, bm.port));
    setPassword(bm.saved_password ?? "");
    setBookmarkLabel(bm.label);
    setFingerprint("");
    setCertificate(null);
    setError(null);
  };

  /** `fromBookmark` connects straight from a saved server (double-click) without waiting for
   * the form state to update. */
  const runConnect = async (
    approved?: NonNullable<typeof certificate>,
    fromBookmark?: ServerBookmark
  ) => {
    setConnecting(true);
    setError(null);
    cancelRequested.current = false;
    try {
      let host: string;
      let port: number;
      let expected: string | null;
      if (approved) {
        host = approved.host;
        port = approved.port;
        expected =
          approved.outcome === "tofu_mismatch"
            ? approved.actual_fingerprint
            : approved.fingerprint;
      } else {
        const target = fromBookmark
          ? { host: fromBookmark.host, port: fromBookmark.port, fingerprint: null }
          : await resolveAddress(address);
        host = target.host;
        port = target.port;
        // Saved servers keep their pin server-side; only pass one the user gave us.
        expected = fingerprint.trim() || target.fingerprint;
      }
      if (cancelRequested.current) return; // stopped while the address was being parsed
      const result: ConnectResult = await connectServer({
        host,
        port,
        password: (fromBookmark ? fromBookmark.saved_password : password) || null,
        expected_fingerprint: fromBookmark ? null : expected,
        save_bookmark: saveBookmark,
        bookmark_label: (fromBookmark ? fromBookmark.label : bookmarkLabel.trim()) || null,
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
      if (!cancelRequested.current) setError(String(err).replace(/^Error:\s*/, ""));
    } finally {
      setConnecting(false);
    }
  };

  const canConnect = !connecting && address.trim().length > 0;
  const submitOnEnter = (e: ReactKeyboardEvent) => {
    if (e.key === "Enter" && canConnect) {
      e.preventDefault();
      void runConnect();
    }
  };

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Connect to a server"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !connecting) onClose();
      }}
    >
      <div className="aero-dialog aero-dialog-connect">
        <div className="aero-dialog-titlebar">
          <span>Connect to a Server</span>
          <button
            type="button"
            className="aero-btn aero-dialog-close"
            aria-label="Close"
            data-tooltip="Close (Esc)"
            onClick={closeDialog}
          >
            <CloseIcon size={10} />
          </button>
        </div>

        <div className="connect-dialog-body">
          {bookmarks.length > 0 && (
            <div className="connect-saved">
              <div className="connect-section-label">Saved servers</div>
              <div className="connect-server-list" role="listbox" aria-label="Saved servers">
                {bookmarks.map((bm) => (
                  <button
                    key={bm.id}
                    type="button"
                    role="option"
                    aria-selected={bm.id === selectedId}
                    className={`connect-server-item${bm.id === selectedId ? " is-selected" : ""}`}
                    disabled={connecting}
                    data-tooltip="Double-click to connect"
                    onClick={() => selectBookmark(bm)}
                    onDoubleClick={() => {
                      selectBookmark(bm);
                      void runConnect(undefined, bm);
                    }}
                  >
                    <span className="connect-server-name">{bm.label}</span>
                    <span className="connect-server-addr mono">
                      {formatAddress(bm.host, bm.port)}
                    </span>
                  </button>
                ))}
              </div>
            </div>
          )}

          <fieldset className="connect-form" disabled={connecting}>
            <label className="connect-section-label" htmlFor="srv-address">
              Server address
            </label>
            <input
              id="srv-address"
              ref={addressRef}
              className="aero-input"
              placeholder="example.com  or  mumina://invite-link"
              value={address}
              onChange={(e) => {
                setAddress(e.target.value);
                setSelectedId("");
                setCertificate(null);
              }}
              onKeyDown={submitOnEnter}
            />

            <label className="connect-section-label" htmlFor="srv-pass">
              Password <span className="connect-optional">(if the server has one)</span>
            </label>
            <input
              id="srv-pass"
              type="password"
              className="aero-input"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              onKeyDown={submitOnEnter}
            />

            <button
              type="button"
              className="connect-more-toggle"
              aria-expanded={showMore}
              onClick={() => setShowMore((v) => !v)}
            >
              {showMore ? "▾" : "▸"} More options
            </button>

            {showMore && (
              <div className="connect-more">
                <label className="checkbox-label">
                  <input
                    type="checkbox"
                    checked={saveBookmark}
                    onChange={(e) => setSaveBookmark(e.target.checked)}
                  />
                  Remember this server
                </label>
                <label className="checkbox-label">
                  <input
                    type="checkbox"
                    checked={rememberPassword}
                    onChange={(e) => setRememberPassword(e.target.checked)}
                  />
                  Remember the password (saved only on this computer)
                </label>
                <label className="connect-section-label" htmlFor="bm-label">
                  Name in saved servers
                </label>
                <input
                  id="bm-label"
                  className="aero-input"
                  placeholder="Same as the address"
                  value={bookmarkLabel}
                  onChange={(e) => setBookmarkLabel(e.target.value)}
                />
                <label className="connect-section-label" htmlFor="srv-fp">
                  Certificate fingerprint
                </label>
                <input
                  id="srv-fp"
                  className="aero-input mono"
                  placeholder="Optional: ask the first time instead"
                  data-tooltip="SHA-256 fingerprint from the server owner. Invite links already include it."
                  value={fingerprint}
                  onChange={(e) => {
                    setFingerprint(e.target.value);
                    setCertificate(null);
                  }}
                />
              </div>
            )}
          </fieldset>

          {tofuPrompt && (
            <div ref={certificateRef} tabIndex={-1} className="aero-alert aero-alert-warn">
              <div className="aero-alert-title">First time connecting to this server</div>
              <div>
                If the server owner gave you a fingerprint, check that it matches this one:
              </div>
              <div className="mono aero-fp-box">{tofuPrompt.fingerprint}</div>
              <div className="aero-toolbar-group" style={{ marginTop: 8 }}>
                <button
                  type="button"
                  className="aero-btn aero-btn-primary"
                  disabled={connecting}
                  onClick={() => void runConnect(tofuPrompt)}
                >
                  Trust &amp; Connect
                </button>
                <button
                  type="button"
                  className="aero-btn"
                  disabled={connecting}
                  onClick={() => setCertificate(null)}
                >
                  Cancel
                </button>
              </div>
            </div>
          )}

          {tofuMismatch && (
            <div ref={certificateRef} tabIndex={-1} className="aero-alert aero-alert-danger">
              <div className="aero-alert-title">Warning: this server's identity changed</div>
              <div>
                <span className="mono">{formatAddress(tofuMismatch.host, tofuMismatch.port)}</span>{" "}
                is presenting a different certificate than last time. This can mean someone is
                intercepting the connection. Only continue if the server owner confirms they
                changed it.
              </div>
              <div className="mono aero-fp-box">
                Previous: {tofuMismatch.expected_fingerprint}
                {"\n"}
                New: {tofuMismatch.actual_fingerprint}
              </div>
              <div className="aero-toolbar-group" style={{ marginTop: 8 }}>
                <button
                  type="button"
                  className="aero-btn"
                  disabled={connecting}
                  onClick={() => setCertificate(null)}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  className="aero-btn aero-btn-danger"
                  disabled={connecting}
                  onClick={() => void runConnect(tofuMismatch)}
                >
                  Trust New Certificate
                </button>
              </div>
            </div>
          )}

          {error && (
            <div className="aero-alert aero-alert-danger" role="alert">
              <div className="aero-alert-title">Could not connect</div>
              <div>{error}</div>
            </div>
          )}
        </div>

        <div className="aero-dialog-footer connect-dialog-footer">
          <button
            type="button"
            className="aero-btn"
            data-tooltip={connecting ? "Stop connecting (Esc)" : undefined}
            onClick={connecting ? stopConnecting : onClose}
          >
            {connecting ? "Stop" : "Cancel"}
          </button>
          <button
            type="button"
            className="aero-btn aero-btn-primary"
            disabled={!canConnect}
            onClick={() => void runConnect()}
          >
            <ConnectIcon size={13} />
            <span>{connecting ? "Connecting..." : "Connect"}</span>
          </button>
        </div>
      </div>
    </div>
  );
}
