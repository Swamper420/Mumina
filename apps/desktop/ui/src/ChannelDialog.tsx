import { useEffect, useRef, useState } from "react";
import { CloseIcon } from "./Icons";
import type { ChannelInfo } from "./types";

export type ChannelDialogMode =
  | { kind: "create" }
  | { kind: "edit"; channel: ChannelInfo }
  | { kind: "delete"; channel: ChannelInfo };

interface ChannelDialogProps {
  mode: ChannelDialogMode;
  onCreate: (name: string, description: string) => Promise<void>;
  onUpdate: (channelId: number, name: string, description: string) => Promise<void>;
  onDelete: (channelId: number) => Promise<void>;
  onClose: () => void;
}

export function ChannelDialog({
  mode,
  onCreate,
  onUpdate,
  onDelete,
  onClose,
}: ChannelDialogProps) {
  const [name, setName] = useState(
    mode.kind === "edit" ? mode.channel.name : ""
  );
  const [description, setDescription] = useState(
    mode.kind === "edit" ? mode.channel.description : ""
  );
  const [busy, setBusy] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const nameInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    nameInputRef.current?.focus();
    nameInputRef.current?.select();
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [busy, onClose]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (mode.kind !== "delete" && !name.trim()) {
      setLocalError("Channel name cannot be empty.");
      return;
    }
    setLocalError(null);
    setBusy(true);
    try {
      if (mode.kind === "create") {
        await onCreate(name.trim(), description.trim());
      } else if (mode.kind === "edit") {
        await onUpdate(mode.channel.id, name.trim(), description.trim());
      } else {
        await onDelete(mode.channel.id);
      }
      onClose();
    } catch (err) {
      setLocalError(String(err));
    } finally {
      setBusy(false);
    }
  };

  if (mode.kind === "delete") {
    return (
      <div className="modal-backdrop">
        <form
          className="aero-dialog aero-dialog-compact"
          style={{ width: 400 }}
          onSubmit={(e) => void handleSubmit(e)}
        >
          <div className="aero-dialog-titlebar">
            <span>Delete Channel</span>
            <button
              type="button"
              className="aero-btn aero-dialog-close"
              aria-label="Close"
              data-tooltip="Close dialog (Esc)"
              disabled={busy}
              onClick={onClose}
            >
              <CloseIcon size={10} />
            </button>
          </div>
          <div className="connect-dialog-body">
            <p className="channel-dialog-copy">
              Delete channel <strong>{mode.channel.name}</strong>? Any users currently in
              this voice channel will be moved to the lobby.
            </p>
            {localError && (
              <div className="aero-alert aero-alert-danger">{localError}</div>
            )}
          </div>
          <div className="aero-dialog-footer">
            <span />
            <div className="aero-toolbar-group">
              <button
                type="button"
                className="aero-btn"
                disabled={busy}
                data-tooltip="Cancel without deleting (Esc)"
                onClick={onClose}
              >
                Cancel
              </button>
              <button
                type="submit"
                className="aero-btn aero-btn-danger is-active"
                disabled={busy}
                data-tooltip={`Permanently delete #${mode.channel.name}`}
              >
                {busy ? "Deleting..." : "Delete"}
              </button>
            </div>
          </div>
        </form>
      </div>
    );
  }

  const isEdit = mode.kind === "edit";

  return (
    <div className="modal-backdrop">
      <form
        className="aero-dialog aero-dialog-compact"
        style={{ width: 420 }}
        onSubmit={(e) => void handleSubmit(e)}
      >
        <div className="aero-dialog-titlebar">
          <span>{isEdit ? "Edit Channel" : "Create Channel"}</span>
          <button
            type="button"
            className="aero-btn aero-dialog-close"
            aria-label="Close"
            data-tooltip="Close dialog (Esc)"
            disabled={busy}
            onClick={onClose}
          >
            <CloseIcon size={10} />
          </button>
        </div>
        <div className="connect-dialog-body">
          <div className="form-row">
            <label htmlFor="channel-name-input">Channel Name</label>
            <input
              ref={nameInputRef}
              id="channel-name-input"
              type="text"
              className="aero-input"
              maxLength={48}
              placeholder="e.g. Gaming, Music, AFK"
              data-tooltip="Display name for the voice & text channel (max 48 characters)"
              value={name}
              onChange={(e) => setName(e.target.value)}
              disabled={busy}
            />
          </div>
          <div className="form-row">
            <label htmlFor="channel-desc-input">Description (optional)</label>
            <input
              id="channel-desc-input"
              type="text"
              className="aero-input"
              maxLength={200}
              placeholder="Short topic or note shown on hover"
              data-tooltip="Optional topic displayed in the channel tooltip and chat header"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              disabled={busy}
            />
          </div>
          {localError && (
            <div className="aero-alert aero-alert-danger">{localError}</div>
          )}
        </div>
        <div className="aero-dialog-footer">
          <span className="channel-dialog-hint">Max 48 chars</span>
          <div className="aero-toolbar-group">
            <button
              type="button"
              className="aero-btn"
              disabled={busy}
              data-tooltip="Discard changes and close (Esc)"
              onClick={onClose}
            >
              Cancel
            </button>
            <button
              type="submit"
              className="aero-btn aero-btn-primary"
              disabled={busy || !name.trim()}
              data-tooltip={
                !name.trim()
                  ? "Enter a channel name first"
                  : isEdit
                  ? "Save channel name and description"
                  : "Create this new channel on the server"
              }
            >
              {busy
                ? isEdit
                  ? "Saving..."
                  : "Creating..."
                : isEdit
                ? "Save"
                : "Create"}
            </button>
          </div>
        </div>
      </form>
    </div>
  );
}
