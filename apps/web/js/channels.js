import { savePrefs } from './storage.js';

// PeerInfo exposes an account ID and device label, but no device key.
export function volumeKey(peer) {
  return JSON.stringify([peer.account_id, peer.device_label]);
}

export function channelsUi({ state, $, mkBtn, esc, sendControl, showGlobalError, openChat, admin }) {
  const leds = new Map();
  let joining = null;
  let pointer = null;

  function speakingChanged(current, previous) {
    for (const id of previous) {
      if (!current.has(id)) leds.get(id)?.classList.remove('green');
    }
    for (const id of current) {
      if (!previous.has(id)) leds.get(id)?.classList.add('green');
    }
  }

  function peerGain(peer) {
    return state.prefs.peerVol?.[volumeKey(peer)] ?? 1;
  }

  function restoreGains() {
    if (state.voice.channelId == null) return;
    for (const p of state.peers) {
      if (p.session_id !== state.sessionId && p.channel_id === state.voice.channelId && peerGain(p) !== 1) {
        state.voice.setPeerGain(p.session_id, peerGain(p));
      }
    }
  }

  function updatePeer(peer) {
    const idx = state.peers.findIndex((p) => p.session_id === peer.session_id);
    const previous = state.peers[idx];
    if (previous) state.peers[idx] = peer;
    else state.peers.push(peer);
    const voice = state.voice;
    // Leaving is never refused, so every request gets exactly one echo and cannot linger.
    const leaving = peer.session_id === state.sessionId && peer.channel_id == null && voice.pendingLeaves > 0;
    if (leaving) voice.pendingLeaves--;
    if (previous?.channel_id !== peer.channel_id) {
      if (leaving) {
        // Our own Leave, echoed after a new Join already started. Keep the new call.
      } else if (peer.session_id === state.sessionId) {
        // A moderator can reroute an active call. Only a local Join may start the mic.
        if (voice.channelId != null && peer.channel_id !== voice.channelId) {
          release();
          if (peer.channel_id == null) voice.stop();
          else voice.move(peer.channel_id);
          renderControls();
        }
      } else if (previous) voice.removePeer(peer.session_id);
      restoreGains();
    }
    if (peer.session_id === state.sessionId && previous?.server_muted !== peer.server_muted) renderControls();
    renderChannels();
  }

  function renderControls() {
    const voice = state.voice;
    const channel = state.channels.find((c) => c.id === voice.channelId);
    $('voice-channel-label').textContent = channel ? `Voice: #${channel.name}` : 'Not in voice';
    $('voice-led').className = channel ? 'led green' : 'led';
    $('btn-ptt').classList.toggle('hidden', !voice.usePtt || !channel);
    $('btn-ptt').classList.toggle('active', voice.pttActive);
    $('chk-ptt').checked = voice.usePtt;
    const serverMuted = state.peers.some((p) => p.session_id === state.sessionId && p.server_muted);
    $('server-muted').classList.toggle('hidden', !serverMuted);
    $('btn-mute').classList.toggle('danger', voice.selfMuted);
    $('btn-mute').textContent = voice.selfMuted ? 'Unmute' : 'Mute';
    $('btn-deafen').classList.toggle('danger', voice.selfDeafened);
    $('btn-deafen').textContent = voice.selfDeafened ? 'Undeafen' : 'Deafen';
  }

  function publishVoiceState() {
    const { selfMuted, selfDeafened } = state.voice;
    return sendControl({ VoiceStateUpdate: { self_muted: selfMuted, self_deafened: selfDeafened } });
  }

  function release(event) {
    if (event?.pointerId != null && event.pointerId !== pointer) return;
    pointer = null;
    if (state.voice?.pttActive) {
      state.voice.pttActive = false;
      state.voice.syncCapture();
    }
    $('btn-ptt').classList.remove('active');
  }

  function wire() {
    function toggle(key) {
      release();
      const voice = state.voice;
      state.prefs[key] = voice[key] = !voice[key];
      voice.syncCapture();
      if (voice.selfDeafened) voice.resetPlayback();
      else restoreGains();
      renderControls();
      if (key !== 'usePtt') publishVoiceState().catch((e) => showGlobalError(e.message));
      savePrefs(state.prefs);
    }
    $('btn-mute').onclick = () => toggle('selfMuted');
    $('btn-deafen').onclick = () => toggle('selfDeafened');
    $('chk-ptt').onchange = () => toggle('usePtt');
    $('btn-leave-voice').onclick = leave;
    const btn = $('btn-ptt');
    btn.onpointerdown = (event) => {
      event.preventDefault();
      const voice = state.voice;
      if (pointer != null || event.button !== 0 || !voice?.usePtt ||
          voice.channelId == null || voice.selfMuted || voice.selfDeafened) return;
      btn.setPointerCapture(event.pointerId);
      pointer = event.pointerId;
      voice.pttActive = true;
      voice.syncCapture();
      btn.classList.add('active');
    };
    btn.onpointerup = btn.onpointercancel = btn.onlostpointercapture = release;
    window.addEventListener('blur', release);
    window.addEventListener('pagehide', release);
    document.addEventListener('visibilitychange', () => { if (document.hidden) release(); });
  }

  async function joinVoiceChannel(channelId) {
    const voice = state.voice;
    if (joining || voice.channelId === channelId) return;
    const attempt = joining = {};
    release();
    showGlobalError('');
    try {
      if (!await voice.start(channelId) || joining !== attempt) return;
      if (!state.channels.some((ch) => ch.id === channelId)) return stop();
      restoreGains();
      renderControls();
      renderChannels();
      await sendControl({ JoinChannel: { channel_id: channelId } });
    } catch (err) {
      if (joining !== attempt) return;
      stop();
      renderChannels();
      showGlobalError(`Voice error: ${err.message}`);
    } finally {
      if (joining === attempt) joining = null;
    }
  }

  function stop() {
    joining = null;
    release();
    state.voice.stop();
    renderControls();
  }

  function leave() {
    stop();
    renderChannels();
    state.voice.pendingLeaves++;
    sendControl({ JoinChannel: { channel_id: null } }).catch((e) => showGlobalError(e.message));
  }

  function renderChannels() {
    const list = $('channels-list');
    list.innerHTML = '';
    leds.clear();
    for (const ch of state.channels) {
      const box = document.createElement('div');
      box.className = 'channel-item';

      const head = document.createElement('div');
      head.className = `channel-head${ch.id === state.selectedChannelId ? ' selected' : ''}`;
      head.innerHTML = `<strong># ${esc(ch.name)}</strong>`;

      const actions = document.createElement('div');
      actions.className = 'row';
      const chatBtn = mkBtn('Chat', 'small', () => {
        openChat(ch.id);
        renderChannels();
      });
      const inThis = state.voice.channelId === ch.id;
      const joinBtn = mkBtn(inThis ? 'In Voice' : 'Join Voice', `small ${inThis ? 'active' : 'primary'}`, () =>
        joinVoiceChannel(ch.id),
      );
      actions.append(chatBtn, joinBtn);
      const edit = admin?.channelButton(ch);
      if (edit) actions.append(edit);
      if (ch.description) head.title = ch.description;
      head.append(actions);
      box.append(head);
      appendPeers(box, state.peers.filter((p) => p.channel_id === ch.id));
      list.append(box);
    }
    const others = state.peers.filter((p) => p.channel_id == null);
    if (others.length) {
      const box = document.createElement('div');
      box.className = 'channel-item';
      const head = document.createElement('div');
      head.className = 'channel-head';
      head.innerHTML = '<strong>Online, not in voice</strong>';
      box.append(head);
      appendPeers(box, others);
      list.append(box);
    }
  }

  function appendPeers(box, peers) {
    for (const p of peers) {
      const row = document.createElement('div');
      row.className = 'peer-row';
      const speaking = state.voice.speaking.has(p.session_id);
      const label = `${p.display_name}${p.device_label ? ` · ${p.device_label}` : ''}${p.is_bot ? ' [BOT]' : ''}`;
      const left = document.createElement('div');
      left.className = 'row';
      left.innerHTML = `<span class="led ${speaking ? 'green' : ''} ${p.self_muted || p.server_muted ? 'red' : ''}"></span><span>${esc(label)}</span>${p.server_muted ? '<span class="badge">Muted by admin</span>' : ''}`;
      leds.set(p.session_id, left.firstElementChild);
      row.append(left);

      if (p.session_id !== state.sessionId) {
        const vol = document.createElement('input');
        vol.type = 'range';
        vol.setAttribute('aria-label', `Volume for ${label}`);
        vol.min = '0';
        vol.max = '2';
        vol.step = '0.05';
        vol.value = String(peerGain(p));
        vol.className = 'peer-vol';
        vol.oninput = () => {
          const g = parseFloat(vol.value);
          state.voice?.setPeerGain(p.session_id, g);
          state.prefs.peerVol = { ...(state.prefs.peerVol || {}), [volumeKey(p)]: g };
          savePrefs(state.prefs);
        };
        if (p.channel_id != null) row.append(vol);
        const manage = admin?.peerButton(p);
        if (manage) row.append(manage);
      }
      box.append(row);
    }
  }

  return { wire, renderControls, publishVoiceState, renderChannels, speakingChanged, updatePeer, stop };
}
