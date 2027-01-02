// The list of screen shares and watch parties, and the stage that shows one of them.
import { ShareSound } from './sharesound.js';
import { VideoViewer } from './video.js';

const SOUND_BUTTON = {
  on: 'Mute',
  muted: 'Unmute',
  blocked: 'Turn sound on',
  unsupported: 'No sound in this browser',
};

export function sharesUi({ state, $, mkBtn, esc, wasm, sendControl }) {
  let presenter = null; // session the server sends us the share of
  let shown = null; // the share on the stage, also when it cannot be played
  let party = null; // channel whose watch party is open in the player

  const viewer = new VideoViewer(wasm, $('screen-canvas'), $('party-video'), {
    requestKeyframe: () => tell({ RequestScreenShareKeyframe: { presenter_session_id: presenter } }),
    resync: () => tell({ ResyncScreenShare: { presenter_session_id: presenter } }),
    onPicture: () => showStatus(null),
    onProblem(message) {
      unsubscribe();
      showStatus(message, true);
    },
  });
  const sound = new ShareSound(wasm, {
    isDeafened: () => state.voice?.selfDeafened,
    onChange() {
      $('btn-share-sound').classList.toggle('hidden', sound.state === 'none');
      $('btn-share-sound').disabled = sound.state === 'unsupported';
      $('btn-share-sound').textContent = SOUND_BUTTON[sound.state] ?? '';
    },
  });

  function tell(message) {
    return sendControl(message).catch((error) => console.warn('Screen share:', error));
  }

  function showStatus(text, withActions = false) {
    $('share-status').classList.toggle('hidden', !text);
    $('share-status-text').textContent = text ?? '';
    $('share-status-actions').classList.toggle('hidden', !withActions);
    $('screen-canvas').classList.toggle('hidden', !shown || !!text);
  }

  function unsubscribe() {
    sound.stop();
    if (presenter === null) return;
    tell({ WatchScreenShare: { presenter_session_id: presenter, watch: false } });
    presenter = null;
  }

  function clearStage() {
    unsubscribe();
    viewer.resetScreen();
    shown = null;
    party = null;
    $('party-video').pause();
    showStatus(null);
  }

  function close() {
    clearStage();
    $('video-stage').classList.add('hidden');
  }

  function watch(share) {
    clearStage();
    shown = share;
    const peer = state.peers.find((p) => p.session_id === share.session_id);
    $('video-stage-title').textContent = `Watching ${peer?.display_name || 'Screen Share'}`;
    $('video-stage').classList.remove('hidden');
    $('party-video').classList.add('hidden');
    showStatus('Waiting for the picture…');
    if (!viewer.watch(share)) return;
    presenter = share.session_id;
    sound.watch(share);
    tell({ WatchScreenShare: { presenter_session_id: presenter, watch: true } });
  }

  function openParty(p) {
    clearStage();
    party = p.channel_id;
    $('video-stage').classList.remove('hidden');
    $('party-video').classList.remove('hidden');
    showParty(p);
  }

  function showParty(p) {
    $('video-stage-title').textContent = `Watch Party: ${p.media.filename}`;
    viewer.syncWatchParty(p, state.mediaToken, state.partyTimes.get(p.channel_id));
  }

  function render() {
    const list = $('shares-list');
    list.replaceChildren();
    $('shares-panel').classList.toggle('hidden', !state.shares.length && !state.parties.length);
    const add = (text, button) => {
      const row = document.createElement('div');
      row.className = 'row';
      row.innerHTML = `<span class="grow">${esc(text)}</span>`;
      row.append(button);
      list.append(row);
    };
    for (const share of state.shares) {
      const peer = state.peers.find((p) => p.session_id === share.session_id);
      const name = peer?.display_name || `Session ${share.session_id}`;
      add(`${name} — ${share.source_name || 'Screen'} (${share.width}×${share.height})`,
        mkBtn('Watch', 'small primary', () => watch(share)));
    }
    for (const p of state.parties) {
      add(`Watch Party: ${p.media.filename}`, mkBtn('Open Player', 'small primary', () => openParty(p)));
    }
  }

  return {
    render,
    onVideo: (raw) => viewer.onVideoFrame(raw),
    onSound: (raw) => sound.onPacket(raw),
    shareStopped(sessionId) {
      if (shown?.session_id === sessionId) close();
      render();
    },
    partyUpdated(p) {
      render();
      if (party === p.channel_id) showParty(p);
    },
    partyEnded(channelId) {
      if (party === channelId) close();
      render();
    },
    disconnected() {
      presenter = null; // nobody left to tell
      close();
      viewer.resetParty();
    },
    wire() {
      $('btn-close-video').onclick = close;
      $('btn-share-stop').onclick = close;
      $('btn-share-sound').onclick = () => sound.toggle();
      $('btn-share-retry').onclick = () => {
        if (!shown) return;
        // The presenter may have changed the share since.
        watch(state.shares.find((s) => s.session_id === shown.session_id) ?? shown);
      };
    },
  };
}
