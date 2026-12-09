import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ChannelInfo, ClientSnapshot, PeerView } from "./types";
import {
  MAX_PEER_VOLUME_PCT,
  PEER_VOLUME_SLIDER_MAX,
  peerVolumeToSlider,
  sliderToPeerVolume,
} from "./peerVolume";

export type ContextMenuTarget =
  | { kind: "channel-area" }
  | { kind: "channel"; channelId: number }
  | { kind: "peer"; sessionId: number };

export interface ContextMenuState {
  x: number;
  y: number;
  target: ContextMenuTarget;
}

interface ContextMenuProps {
  menu: ContextMenuState;
  snapshot: ClientSnapshot;
  onClose: () => void;
  onJoinChannel: (channelId: number) => void;
  onLeaveVoice: () => void;
  onSelectChannel: (channelId: number) => void;
  onCreateChannel: () => void;
  onEditChannel: (channel: ChannelInfo) => void;
  onDeleteChannel: (channel: ChannelInfo) => void;
  onSetPeerVolume: (sessionId: number, volumePct: number, localMuted: boolean) => void;
  onToggleMute: () => void;
  onToggleDeafen: () => void;
  onOpenScreenShare: () => void;
  onStopScreenShare: () => void;
  onWatchScreenShare: (presenterSessionId: number, watch: boolean) => void;
  onOpenSettings: () => void;
  onCopyFingerprint: (fingerprint: string) => void;
}

export function ContextMenu({
  menu,
  snapshot,
  onClose,
  onJoinChannel,
  onLeaveVoice,
  onSelectChannel,
  onCreateChannel,
  onEditChannel,
  onDeleteChannel,
  onSetPeerVolume,
  onToggleMute,
  onToggleDeafen,
  onOpenScreenShare,
  onStopScreenShare,
  onWatchScreenShare,
  onOpenSettings,
  onCopyFingerprint,
}: ContextMenuProps) {
  const menuRef = useRef<HTMLDivElement | null>(null);
  const [pos, setPos] = useState({ left: menu.x, top: menu.y });

  useLayoutEffect(() => {
    const el = menuRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const margin = 6;
    const maxLeft = Math.max(margin, window.innerWidth - rect.width - margin);
    const maxTop = Math.max(margin, window.innerHeight - rect.height - margin);
    setPos({
      left: Math.min(Math.max(margin, menu.x), maxLeft),
      top: Math.min(Math.max(margin, menu.y), maxTop),
    });
  }, [menu.x, menu.y, menu.target]);

  useEffect(() => {
    const onMouseDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    const onBlur = () => onClose();

    window.addEventListener("mousedown", onMouseDown, true);
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("mousedown", onMouseDown, true);
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("blur", onBlur);
    };
  }, [onClose]);

  const runAndClose = (fn: () => void) => {
    onClose();
    fn();
  };

  const target = menu.target;

  if (target.kind === "channel-area") {
    return (
      <div
        ref={menuRef}
        className="aero-context-menu"
        style={{ left: pos.left, top: pos.top }}
        role="menu"
        onContextMenu={(e) => e.preventDefault()}
      >
        <button
          type="button"
          className="aero-context-item"
          role="menuitem"
          data-tooltip="Create a new voice & text channel on this server"
          onClick={() => runAndClose(onCreateChannel)}
        >
          Create Channel...
        </button>
        {snapshot.current_channel_id !== null && (
          <>
            <div className="aero-context-sep" role="separator" />
            <button
              type="button"
              className="aero-context-item"
              role="menuitem"
              data-tooltip="Disconnect from voice while staying connected to text chat"
              onClick={() => runAndClose(onLeaveVoice)}
            >
              Leave Voice
            </button>
          </>
        )}
      </div>
    );
  }

  if (target.kind === "channel") {
    const channelId = target.channelId;
    const channel = snapshot.channels.find((c) => c.id === channelId);
    if (!channel) return null;
    const isJoined = snapshot.current_channel_id === channel.id;

    return (
      <div
        ref={menuRef}
        className="aero-context-menu"
        style={{ left: pos.left, top: pos.top }}
        role="menu"
        onContextMenu={(e) => e.preventDefault()}
      >
        <div className="aero-context-header">
          <span>{channel.name}</span>
          {channel.is_default && <span className="aero-context-tag">Default</span>}
        </div>
        {isJoined ? (
          <button
            type="button"
            className="aero-context-item"
            role="menuitem"
            data-tooltip="Disconnect from this voice channel"
            onClick={() => runAndClose(onLeaveVoice)}
          >
            Leave Voice
          </button>
        ) : (
          <button
            type="button"
            className="aero-context-item aero-context-item-bold"
            role="menuitem"
            data-tooltip={`Connect voice audio to #${channel.name}`}
            onClick={() => runAndClose(() => onJoinChannel(channel.id))}
          >
            Join Voice
          </button>
        )}
        <button
          type="button"
          className="aero-context-item"
          role="menuitem"
          data-tooltip={`View text chat history for #${channel.name}`}
          onClick={() => runAndClose(() => onSelectChannel(channel.id))}
        >
          Open Chat
        </button>

        <div className="aero-context-sep" role="separator" />

        <button
          type="button"
          className="aero-context-item"
          role="menuitem"
          data-tooltip="Create a new channel on this server"
          onClick={() => runAndClose(onCreateChannel)}
        >
          Create Channel...
        </button>
        <button
          type="button"
          className="aero-context-item"
          role="menuitem"
          data-tooltip={`Rename or update description for #${channel.name}`}
          onClick={() => runAndClose(() => onEditChannel(channel))}
        >
          Edit Channel...
        </button>
        <button
          type="button"
          className="aero-context-item aero-context-item-danger"
          role="menuitem"
          disabled={channel.is_default}
          data-tooltip={
            channel.is_default
              ? "The default channel cannot be deleted"
              : `Permanently delete #${channel.name}`
          }
          onClick={() => runAndClose(() => onDeleteChannel(channel))}
        >
          Delete Channel...
        </button>
      </div>
    );
  }

  // Peer target
  const sessionId = target.sessionId;
  const peer: PeerView | undefined = snapshot.peers.find(
    (p) => p.session_id === sessionId
  );
  if (!peer) return null;
  const isSelf = peer.session_id === snapshot.session_id;

  if (isSelf) {
    return (
      <div
        ref={menuRef}
        className="aero-context-menu"
        style={{ left: pos.left, top: pos.top }}
        role="menu"
        onContextMenu={(e) => e.preventDefault()}
      >
        <div className="aero-context-header">
          <span>{peer.nickname} (you)</span>
          {peer.is_admin && <span className="aero-context-tag">Admin</span>}
        </div>
        <button
          type="button"
          className="aero-context-item"
          role="menuitemcheckbox"
          aria-checked={snapshot.self_muted}
          data-tooltip="Toggle microphone mute"
          onClick={() => runAndClose(onToggleMute)}
        >
          <span className="aero-context-check">{snapshot.self_muted ? "✓" : ""}</span>
          <span>{snapshot.self_muted ? "Unmute Microphone" : "Mute Microphone"}</span>
        </button>
        <button
          type="button"
          className="aero-context-item"
          role="menuitemcheckbox"
          aria-checked={snapshot.self_deafened}
          data-tooltip="Toggle deafen (mutes incoming voice and your microphone)"
          onClick={() => runAndClose(onToggleDeafen)}
        >
          <span className="aero-context-check">{snapshot.self_deafened ? "✓" : ""}</span>
          <span>{snapshot.self_deafened ? "Undeafen" : "Deafen"}</span>
        </button>
        {snapshot.current_channel_id !== null && (
          <>
            {snapshot.local_screen_sharing ? (
              <button
                type="button"
                className="aero-context-item aero-context-item-danger"
                role="menuitem"
                data-tooltip="Stop broadcasting your screen"
                onClick={() => runAndClose(onStopScreenShare)}
              >
                <span className="aero-context-check" />
                <span>Stop Screen Share</span>
              </button>
            ) : (
              <button
                type="button"
                className="aero-context-item"
                role="menuitem"
                data-tooltip="Share a display or window with peers in this channel"
                onClick={() => runAndClose(onOpenScreenShare)}
              >
                <span className="aero-context-check" />
                <span>Share Screen...</span>
              </button>
            )}
            <button
              type="button"
              className="aero-context-item"
              role="menuitem"
              data-tooltip="Leave the current voice channel"
              onClick={() => runAndClose(onLeaveVoice)}
            >
              <span className="aero-context-check" />
              <span>Leave Voice</span>
            </button>
          </>
        )}
        <div className="aero-context-sep" role="separator" />
        <button
          type="button"
          className="aero-context-item"
          role="menuitem"
          data-tooltip="Copy your Ed25519 public key fingerprint to the clipboard"
          onClick={() => runAndClose(() => onCopyFingerprint(peer.pubkey_fingerprint))}
        >
          <span className="aero-context-check" />
          <span>Copy Fingerprint</span>
        </button>
        <button
          type="button"
          className="aero-context-item"
          role="menuitem"
          data-tooltip="Open Audio & Voice Settings"
          onClick={() => runAndClose(onOpenSettings)}
        >
          <span className="aero-context-check" />
          <span>Audio &amp; Voice Settings...</span>
        </button>
      </div>
    );
  }

  return (
    <div
      ref={menuRef}
      className="aero-context-menu aero-context-menu-peer"
      style={{ left: pos.left, top: pos.top }}
      role="menu"
      onContextMenu={(e) => e.preventDefault()}
    >
      <div className="aero-context-header">
        <span>{peer.nickname}</span>
        {peer.is_admin && <span className="aero-context-tag">Admin</span>}
      </div>

      {peer.screen_sharing && (
        <>
          {snapshot.watching_session_ids.includes(peer.session_id) ? (
            <button
              type="button"
              className="aero-context-item aero-context-item-danger"
              role="menuitem"
              data-tooltip={`Stop receiving ${peer.nickname}'s screen share`}
              onClick={() => runAndClose(() => onWatchScreenShare(peer.session_id, false))}
            >
              <span className="aero-context-check" />
              <span>Stop Watching Stream</span>
            </button>
          ) : (
            <button
              type="button"
              className="aero-context-item aero-context-item-bold"
              role="menuitem"
              data-tooltip={`Watch ${peer.nickname}'s live screen share`}
              onClick={() => runAndClose(() => onWatchScreenShare(peer.session_id, true))}
            >
              <span className="aero-context-check" />
              <span>Watch Screen Share</span>
            </button>
          )}
          <div className="aero-context-sep" role="separator" />
        </>
      )}

      <div
        className="aero-context-slider-block"
        data-tooltip={`Adjust local playback gain for ${peer.nickname} (0%–${MAX_PEER_VOLUME_PCT}%)`}
      >
        <div className="aero-context-slider-head">
          <span>User Volume</span>
          <span className="mono">{peer.local_volume_pct}%</span>
        </div>
        <input
          type="range"
          min={0}
          max={PEER_VOLUME_SLIDER_MAX}
          step={1}
          value={peerVolumeToSlider(peer.local_volume_pct)}
          aria-label={`Volume for ${peer.nickname}`}
          aria-valuetext={`${peer.local_volume_pct}%`}
          onChange={(e) => {
            const nextVol = sliderToPeerVolume(Number(e.target.value));
            onSetPeerVolume(peer.session_id, nextVol, peer.local_muted);
          }}
        />
      </div>

      <button
        type="button"
        className="aero-context-item"
        role="menuitemcheckbox"
        aria-checked={peer.local_muted}
        data-tooltip={`Silence ${peer.nickname} on your device only`}
        onClick={() =>
          onSetPeerVolume(peer.session_id, peer.local_volume_pct, !peer.local_muted)
        }
      >
        <span className="aero-context-check">{peer.local_muted ? "✓" : ""}</span>
        <span>Mute Locally</span>
      </button>

      <button
        type="button"
        className="aero-context-item"
        role="menuitem"
        disabled={peer.local_volume_pct === 100 && !peer.local_muted}
        data-tooltip={`Restore ${peer.nickname}'s volume to 100% and unmute locally`}
        onClick={() => onSetPeerVolume(peer.session_id, 100, false)}
      >
        <span className="aero-context-check" />
        <span>Reset Volume (100%)</span>
      </button>

      <div className="aero-context-sep" role="separator" />

      <button
        type="button"
        className="aero-context-item"
        role="menuitem"
        data-tooltip={`Copy ${peer.nickname}'s Ed25519 fingerprint to the clipboard`}
        onClick={() => runAndClose(() => onCopyFingerprint(peer.pubkey_fingerprint))}
      >
        <span className="aero-context-check" />
        <span>Copy Fingerprint</span>
      </button>
    </div>
  );
}
