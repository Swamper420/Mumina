// Mumina Dark Aero Web / iOS PWA main controller (zero-Node ES module).
import initWasm, * as wasm from '../pkg/mumina_web_core.js';
import {
  exportSeedDownload,
  loadOrCreateDeviceSeed,
  loadPrefs,
  parseImportedSeedFile,
  saveDeviceSeed,
  savePrefs,
} from './storage.js';
import { FrameReader, MuminaTransport, STREAM_KIND } from './transport.js';
import { VideoViewer } from './video.js';
import { VoiceEngine } from './voice.js';

const $ = (id) => document.getElementById(id);

const state = {
  serverInfo: null,
  seed: null,
  pubkey: null,
  fingerprint: '',
  prefs: loadPrefs(),
  transport: null,
  voice: null,
  video: null,
  ctrlStream: null,
  chatStream: null,
  filesStream: null,
  botStream: null,
  mediaToken: '',

  sessionId: null,
  accountId: null,
  username: '',
  displayName: '',
  role: 'Member',
  capabilities: {},
  channels: [],
  peers: [],
  shares: [],
  parties: [],
  speakingIds: new Set(),

  selectedChannelId: null,
  voiceChannelId: null,
  messagesByChannel: new Map(),
  emojis: new Map(), // name -> { frames, frame_delay_ms }
  replyTo: null,
  files: [],
  botPanels: new Map(),
  devices: [],
  invites: [],
  reqSeq: 1,
  watchingPresenter: null,
};

async function boot() {
  if ('serviceWorker' in navigator && location.protocol === 'https:') {
    navigator.serviceWorker.register('/sw.js').catch(() => {});
  }

  await initWasm();
  state.seed = await loadOrCreateDeviceSeed(wasm);
  updateKeyDisplay();

  // Fetch server metadata (`/api/info`).
  try {
    const resp = await fetch('/api/info');
    if (resp.ok) {
      state.serverInfo = await resp.json();
      $('server-title').textContent = state.serverInfo.server_name || 'Mumina';
      document.title = `${state.serverInfo.server_name || 'Mumina'} — Mumina`;
    }
  } catch (err) {
    showAuthError(`Could not reach server: ${err.message}`);
  }

  // Detect iOS Safari non-standalone mode and warn before consuming single-use invites.
  const isIos = /iP(hone|ad|od)/.test(navigator.userAgent);
  const isStandalone = window.navigator.standalone === true || matchMedia('(display-mode: standalone)').matches;
  if (isIos && !isStandalone) {
    $('ios-install-banner').classList.remove('hidden');
  }

  // Default device label based on platform.
  const defaultLabel = isIos ? 'iPhone' : /Android/.test(navigator.userAgent) ? 'Android Web' : 'Web Browser';
  $('in-invite-device').value = defaultLabel;
  $('in-pair-device').value = defaultLabel;

  // Parse `#invite=<token>` or `#pair=<code>` from URL hash.
  parseUrlHash();
  wireUiEvents();

  // Auto-reconnect on visibility change (iOS screen unlock).
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible' && state.voice?.ctx?.state === 'suspended') {
      state.voice.ctx.resume().catch(() => {});
    }
  });
}

function updateKeyDisplay() {
  state.pubkey = new Uint8Array(wasm.public_key_from_seed(state.seed));
  state.fingerprint = wasm.public_key_fingerprint(state.pubkey);
  $('device-fp-line').textContent = `Device key: ${state.fingerprint.slice(0, 23)}…`;
}

function parseUrlHash() {
  const hash = location.hash.replace(/^#/, '');
  if (!hash) return;
  const params = new URLSearchParams(hash);
  if (params.get('invite')) {
    $('in-invite-token').value = params.get('invite');
    selectAuthTab('invite');
  } else if (params.get('pair')) {
    $('in-pair-code').value = params.get('pair');
    selectAuthTab('pair');
  }
}

function selectAuthTab(tab) {
  for (const t of ['enrolled', 'invite', 'pair']) {
    $(`form-${t}`).classList.toggle('hidden', t !== tab);
    $(`tab-${t}`).classList.toggle('primary', t === tab);
  }
}

function showAuthError(msg) {
  const el = $('auth-error');
  el.textContent = msg;
  el.classList.toggle('hidden', !msg);
}

function showGlobalError(msg) {
  const el = $('global-error');
  el.textContent = msg;
  el.classList.toggle('hidden', !msg);
}

async function connectWithCredential(credential) {
  showAuthError('');
  if (!state.serverInfo) {
    showAuthError('Server info unavailable. Reload the page.');
    return;
  }

  $('conn-led').className = 'led amber';
  $('transport-badge').textContent = 'Connecting…';

  state.video = new VideoViewer(wasm, $('screen-canvas'), $('party-video'));
  const transport = new MuminaTransport({
    onVoice: (raw) => state.voice?.onIncomingDatagram(raw),
    onVideo: (raw) => state.video?.onVideoFrame(raw),
    onMediaToken: (tok) => {
      state.mediaToken = tok;
      renderChatMessages();
      renderFiles();
    },
    onClose: (reason) => {
      handleDisconnected(reason);
    },
  });
  state.transport = transport;
  state.voice = new VoiceEngine(wasm, transport, (speaking) => {
    state.speakingIds = new Set(speaking);
    renderChannels();
  });
  state.voice.usePtt = !!state.prefs.usePtt;
  $('chk-ptt').checked = state.voice.usePtt;

  try {
    await transport.connect(state.serverInfo);
  } catch (err) {
    $('conn-led').className = 'led red';
    $('transport-badge').textContent = 'Offline';
    showAuthError(err.message || 'Connection failed');
    return;
  }

  const ctrlReader = new FrameReader((payload) => {
    const msg = JSON.parse(wasm.decode_control_frame(payload));
    handleControlMessage(msg, credential);
  });
  state.ctrlStream = await transport.openStream(
    STREAM_KIND.Control,
    (chunk) => ctrlReader.push(chunk),
    () => handleDisconnected('Control stream closed'),
  );
}

async function handleControlMessage(msg, pendingCredential) {
  if (msg.ServerHello) {
    const nonce = new Uint8Array(msg.ServerHello.nonce);
    const sig = Array.from(wasm.sign_auth_challenge(state.seed, nonce, state.transport.certSha256));
    const reply = {
      ClientAuth: {
        device_pubkey: Array.from(state.pubkey),
        signature: sig,
        credential: pendingCredential,
      },
    };
    await state.ctrlStream.send(wasm.encode_control_json(JSON.stringify(reply)));
    return;
  }

  if (msg.AuthErr) {
    showAuthError(msg.AuthErr.reason || 'Authentication refused');
    state.transport?.close();
    if (msg.AuthErr.code === 'NotEnrolled') {
      selectAuthTab('pair');
    }
    return;
  }

  if (msg.AuthOk) {
    const ok = msg.AuthOk;
    state.sessionId = ok.session_id;
    state.accountId = ok.account_id;
    state.username = ok.username;
    state.displayName = ok.display_name;
    state.role = ok.role;
    state.capabilities = ok.capabilities || {};
    state.channels = ok.channels || [];
    state.peers = ok.peers || [];
    state.shares = ok.active_screen_shares || [];
    state.parties = ok.active_watch_parties || [];
    state.selectedChannelId = state.channels[0]?.id ?? null;

    if (location.hash) history.replaceState(null, '', '/');

    $('conn-led').className = 'led green';
    $('transport-badge').textContent = state.transport.mode;
    $('denoiser-badge').textContent = `NS: ${state.voice.denoiserStatus()}`;
    $('denoiser-badge').classList.remove('hidden');

    $('auth-view').classList.add('hidden');
    $('app-view').classList.remove('hidden');
    $('dock').classList.remove('hidden');
    $('voice-bar').classList.remove('hidden');
    $('in-new-display-name').value = state.displayName;
    $('account-summary').textContent = `@${state.username} · ${state.role} · ${state.fingerprint.slice(0, 17)}…`;
    if (state.role === 'Admin' || state.capabilities.member_invites) {
      $('invites-panel').classList.remove('hidden');
    }

    renderChannels();
    renderSharesAndParties();
    await openAuxiliaryStreams();
    await sendControl({ Account: 'ListDevices' });
    if (state.role === 'Admin' || state.capabilities.member_invites) {
      await sendControl({ Account: 'ListInvites' });
    }
    return;
  }

  if (msg.PeerJoined) {
    upsertPeer(msg.PeerJoined);
    renderChannels();
  } else if (msg.PeerUpdated) {
    upsertPeer(msg.PeerUpdated);
    renderChannels();
  } else if (msg.PeerLeft) {
    state.peers = state.peers.filter((p) => p.session_id !== msg.PeerLeft.session_id);
    state.voice?.mixer.remove_peer(msg.PeerLeft.session_id);
    renderChannels();
  } else if (msg.ChannelCreated) {
    state.channels.push(msg.ChannelCreated);
    renderChannels();
  } else if (msg.ChannelUpdated) {
    state.channels = state.channels.map((c) => (c.id === msg.ChannelUpdated.id ? msg.ChannelUpdated : c));
    renderChannels();
  } else if (msg.ChannelDeleted) {
    state.channels = state.channels.filter((c) => c.id !== msg.ChannelDeleted.channel_id);
    renderChannels();
  } else if (msg.ScreenShareStarted || msg.ScreenShareUpdated) {
    const info = msg.ScreenShareStarted || msg.ScreenShareUpdated;
    state.shares = [...state.shares.filter((s) => s.session_id !== info.session_id), info];
    renderSharesAndParties();
  } else if (msg.ScreenShareStopped) {
    state.shares = state.shares.filter((s) => s.session_id !== msg.ScreenShareStopped.session_id);
    if (state.watchingPresenter === msg.ScreenShareStopped.session_id) {
      closeVideoStage();
    }
    renderSharesAndParties();
  } else if (msg.WatchPartyUpdated) {
    const p = msg.WatchPartyUpdated;
    state.parties = [...state.parties.filter((x) => x.channel_id !== p.channel_id), p];
    renderSharesAndParties();
    if (!$('party-video').classList.contains('hidden')) {
      state.video?.syncWatchParty(p, state.mediaToken);
    }
  } else if (msg.WatchPartyStopped) {
    state.parties = state.parties.filter((x) => x.channel_id !== msg.WatchPartyStopped.channel_id);
    renderSharesAndParties();
  } else if (msg.AccountEvent) {
    handleAccountEvent(msg.AccountEvent);
  } else if (msg.CapabilitiesUpdated) {
    state.capabilities = msg.CapabilitiesUpdated;
    const canInvite = state.role === 'Admin' || !!state.capabilities.member_invites;
    $('invites-panel').classList.toggle('hidden', !canInvite);
  } else if (msg.Kicked) {
    showAuthError(`Disconnected: ${msg.Kicked.reason}`);
    state.transport?.close();
  } else if (msg.ControlError) {
    showGlobalError(msg.ControlError.message);
  }
}

async function openAuxiliaryStreams() {
  // Chat stream
  const chatReader = new FrameReader((payload) => {
    const frame = JSON.parse(wasm.decode_chat_frame(payload));
    handleChatFrame(frame);
  });
  state.chatStream = await state.transport.openStream(STREAM_KIND.Chat, (c) => chatReader.push(c));
  if (state.selectedChannelId != null) {
    await fetchChatHistory(state.selectedChannelId);
  }

  // Files stream
  const filesReader = new FrameReader((payload) => {
    const frame = JSON.parse(wasm.decode_files_frame(payload));
    handleFilesFrame(frame);
  });
  state.filesStream = await state.transport.openStream(STREAM_KIND.Files, (c) => filesReader.push(c));
  await requestFilesList();

  // BotPanel stream (Music Bot controls)
  const botReader = new FrameReader((payload) => {
    const frame = JSON.parse(wasm.decode_bot_panel_frame(payload));
    handleBotPanelFrame(frame);
  });
  state.botStream = await state.transport.openStream(STREAM_KIND.BotPanel, (c) => botReader.push(c));
}

async function sendControl(obj) {
  if (!state.ctrlStream) return;
  await state.ctrlStream.send(wasm.encode_control_json(JSON.stringify(obj)));
}

async function sendChat(obj) {
  if (!state.chatStream) return;
  await state.chatStream.send(wasm.encode_chat_json(JSON.stringify(obj)));
}

function upsertPeer(peer) {
  const idx = state.peers.findIndex((p) => p.session_id === peer.session_id);
  if (idx >= 0) state.peers[idx] = peer;
  else state.peers.push(peer);
}

function handleDisconnected(reason) {
  state.voice?.stop().catch(() => {});
  state.ctrlStream = null;
  state.chatStream = null;
  state.filesStream = null;
  state.botStream = null;
  state.voiceChannelId = null;
  $('conn-led').className = 'led red';
  $('transport-badge').textContent = 'Offline';
  $('denoiser-badge').classList.add('hidden');
  $('app-view').classList.add('hidden');
  $('dock').classList.add('hidden');
  $('voice-bar').classList.add('hidden');
  $('auth-view').classList.remove('hidden');
  if (reason) showAuthError(reason);
}

// --- Channels & Voice ---

function renderChannels() {
  const list = $('channels-list');
  list.innerHTML = '';
  for (const ch of state.channels) {
    const box = document.createElement('div');
    box.className = 'channel-item';

    const head = document.createElement('div');
    head.className = `channel-head${ch.id === state.selectedChannelId ? ' selected' : ''}`;
    head.innerHTML = `<strong># ${esc(ch.name)}</strong>`;

    const actions = document.createElement('div');
    actions.className = 'row';
    const chatBtn = mkBtn('Chat', 'small', () => {
      state.selectedChannelId = ch.id;
      switchPage('chat');
      fetchChatHistory(ch.id);
    });
    const inThis = state.voiceChannelId === ch.id;
    const joinBtn = mkBtn(inThis ? 'In Voice' : 'Join Voice', `small ${inThis ? 'active' : 'primary'}`, () =>
      joinVoiceChannel(ch.id),
    );
    actions.append(chatBtn, joinBtn);
    head.append(actions);
    box.append(head);

    const members = state.peers.filter((p) => p.channel_id === ch.id);
    for (const p of members) {
      const row = document.createElement('div');
      row.className = 'peer-row';
      const speaking = state.speakingIds.has(p.session_id);
      const label = `${p.display_name}${p.device_label ? ` · ${p.device_label}` : ''}${p.is_bot ? ' [BOT]' : ''}`;
      const left = document.createElement('div');
      left.className = 'row';
      left.innerHTML = `<span class="led ${speaking ? 'green' : p.self_muted || p.server_muted ? 'red' : ''}"></span><span>${esc(label)}</span>`;
      row.append(left);

      if (p.session_id !== state.sessionId) {
        const vol = document.createElement('input');
        vol.type = 'range';
        vol.min = '0';
        vol.max = '2';
        vol.step = '0.05';
        vol.value = String(state.prefs.peerVol?.[p.session_id] ?? 1);
        vol.className = 'peer-vol';
        vol.oninput = () => {
          const g = parseFloat(vol.value);
          state.voice?.setPeerGain(p.session_id, g);
          state.prefs.peerVol = { ...(state.prefs.peerVol || {}), [p.session_id]: g };
          savePrefs(state.prefs);
        };
        row.append(vol);
      }
      box.append(row);
    }
    list.append(box);
  }
}

async function joinVoiceChannel(channelId) {
  showGlobalError('');
  try {
    await state.voice.start(channelId);
    state.voiceChannelId = channelId;
    await sendControl({ JoinChannel: { channel_id: channelId } });
    const ch = state.channels.find((c) => c.id === channelId);
    $('voice-channel-label').textContent = `Voice: #${ch?.name || channelId}`;
    $('voice-led').className = 'led green';
    $('btn-ptt').classList.toggle('hidden', !state.voice.usePtt);
    renderChannels();
  } catch (err) {
    showGlobalError(`Voice error: ${err.message}`);
  }
}

async function leaveVoiceChannel() {
  await state.voice?.stop();
  state.voiceChannelId = null;
  await sendControl({ JoinChannel: { channel_id: null } });
  $('voice-channel-label').textContent = 'Not in voice';
  $('voice-led').className = 'led';
  $('btn-ptt').classList.add('hidden');
  renderChannels();
}

// --- Screen Shares & Watch Parties ---

function renderSharesAndParties() {
  const panel = $('shares-panel');
  const list = $('shares-list');
  list.innerHTML = '';
  const hasAny = state.shares.length > 0 || state.parties.length > 0;
  panel.classList.toggle('hidden', !hasAny);

  for (const sh of state.shares) {
    const peer = state.peers.find((p) => p.session_id === sh.session_id);
    const row = document.createElement('div');
    row.className = 'row';
    row.innerHTML = `<span class="grow">${esc(peer?.display_name || `Session ${sh.session_id}`)} — ${esc(sh.source_name || 'Screen')} (${sh.width}×${sh.height})</span>`;
    row.append(
      mkBtn('Watch', 'small primary', async () => {
        state.watchingPresenter = sh.session_id;
        state.video.resetScreen();
        state.video.setCodecProfile(sh.codec_profile);
        $('video-stage').classList.remove('hidden');
        $('screen-canvas').classList.remove('hidden');
        $('party-video').classList.add('hidden');
        $('video-stage-title').textContent = `Watching ${peer?.display_name || 'Screen Share'}`;
        await sendControl({ WatchScreenShare: { presenter_session_id: sh.session_id, watch: true } });
      }),
    );
    list.append(row);
  }

  for (const party of state.parties) {
    const row = document.createElement('div');
    row.className = 'row';
    row.innerHTML = `<span class="grow">Watch Party: ${esc(party.title || party.media_id || 'Media')}</span>`;
    row.append(
      mkBtn('Open Player', 'small primary', () => {
        $('video-stage').classList.remove('hidden');
        $('screen-canvas').classList.add('hidden');
        $('party-video').classList.remove('hidden');
        $('video-stage-title').textContent = `Watch Party: ${party.title || ''}`;
        state.video.syncWatchParty(party, state.mediaToken);
      }),
    );
    list.append(row);
  }
}

async function closeVideoStage() {
  if (state.watchingPresenter != null) {
    await sendControl({ WatchScreenShare: { presenter_session_id: state.watchingPresenter, watch: false } });
    state.watchingPresenter = null;
  }
  state.video?.resetScreen();
  $('party-video').pause();
  $('video-stage').classList.add('hidden');
}

// --- Chat ---

async function fetchChatHistory(channelId, query = { Before: null }) {
  const ch = state.channels.find((c) => c.id === channelId);
  $('chat-channel-title').textContent = `# ${ch?.name || channelId}`;
  await sendChat({
    FetchHistory: {
      request_id: state.reqSeq++,
      channel_id: channelId,
      query,
      limit: 50,
    },
  });
}

function handleChatFrame(frame) {
  if (frame.HistoryPage) {
    const { channel_id, messages } = frame.HistoryPage;
    state.messagesByChannel.set(channel_id, messages);
    if (channel_id === state.selectedChannelId) renderChatMessages();
  } else if (frame.MessageBroadcast) {
    const m = frame.MessageBroadcast;
    const arr = state.messagesByChannel.get(m.channel_id) || [];
    arr.push(m);
    state.messagesByChannel.set(m.channel_id, arr);
    if (m.channel_id === state.selectedChannelId) renderChatMessages();
  } else if (frame.MessageUpdated) {
    const m = frame.MessageUpdated;
    const arr = (state.messagesByChannel.get(m.channel_id) || []).map((x) => (x.id === m.id ? m : x));
    state.messagesByChannel.set(m.channel_id, arr);
    if (m.channel_id === state.selectedChannelId) renderChatMessages();
  } else if (frame.MessageDeleted) {
    const { channel_id, message_id } = frame.MessageDeleted;
    const arr = (state.messagesByChannel.get(channel_id) || []).filter((x) => x.id !== message_id);
    state.messagesByChannel.set(channel_id, arr);
    if (channel_id === state.selectedChannelId) renderChatMessages();
  } else if (frame.Social?.EmojiCatalog) {
    const names = frame.Social.EmojiCatalog.map((e) => e.name);
    if (names.length) sendChat({ FetchEmojis: { names } });
  } else if (frame.Social?.Emoji) {
    const e = frame.Social.Emoji;
    if (e.frames?.length) state.emojis.set(e.name, e);
    else state.emojis.delete(e.name);
  } else if (frame.Social?.Reactions) {
    const { channel_id, message_id, reactions } = frame.Social.Reactions;
    const arr = (state.messagesByChannel.get(channel_id) || []).map((x) =>
      x.id === message_id ? { ...x, reactions } : x,
    );
    state.messagesByChannel.set(channel_id, arr);
    if (channel_id === state.selectedChannelId) renderChatMessages();
  }
}

function renderChatMessages() {
  const container = $('chat-messages');
  const msgs = state.messagesByChannel.get(state.selectedChannelId) || [];
  container.innerHTML = '';
  for (const m of msgs) {
    const el = document.createElement('div');
    el.className = 'msg';
    const time = new Date(m.created_at_unix_ms).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });

    if (m.reply) {
      const r = document.createElement('div');
      r.className = 'msg-reply';
      r.textContent = `↪ ${m.reply.author}: ${m.reply.excerpt || '(deleted)'}`;
      el.append(r);
    }

    const head = document.createElement('div');
    head.className = 'msg-head';
    head.innerHTML = `<span class="msg-author">${esc(m.sender_nickname)}${m.pinned ? ' 📌' : ''}</span><span class="dim">${time}</span>`;
    const replyBtn = mkBtn('Reply', 'small', () => {
      state.replyTo = m;
      $('reply-preview').textContent = `Replying to ${m.sender_nickname}: ${m.body.slice(0, 48)}`;
      $('reply-bar').classList.remove('hidden');
    });
    head.append(replyBtn);
    el.append(head);

    const body = document.createElement('div');
    body.className = 'msg-body';
    body.textContent = m.body;
    el.append(body);

    if (m.attachments?.length && state.mediaToken) {
      const attWrap = document.createElement('div');
      attWrap.className = 'msg-attach';
      for (const att of m.attachments) {
        const url = `/api/media/${encodeURIComponent(att.media_id)}?token=${encodeURIComponent(state.mediaToken)}`;
        if (att.mime_type.startsWith('image/')) {
          const img = document.createElement('img');
          img.src = url;
          img.alt = att.filename;
          img.loading = 'lazy';
          attWrap.append(img);
        } else if (att.mime_type.startsWith('video/')) {
          const vid = document.createElement('video');
          vid.src = url;
          vid.poster = `/api/thumbnail/${encodeURIComponent(att.media_id)}?token=${encodeURIComponent(state.mediaToken)}`;
          vid.controls = true;
          vid.playsInline = true;
          attWrap.append(vid);
        } else if (att.mime_type.startsWith('audio/')) {
          const aud = document.createElement('audio');
          aud.src = url;
          aud.controls = true;
          attWrap.append(aud);
        } else {
          const a = document.createElement('a');
          a.href = url;
          a.className = 'btn small';
          a.textContent = `📎 ${att.filename}`;
          a.target = '_blank';
          attWrap.append(a);
        }
      }
      el.append(attWrap);
    }

    if (m.reactions?.length) {
      const rWrap = document.createElement('div');
      rWrap.className = 'msg-reactions';
      for (const rx of m.reactions) {
        const pill = document.createElement('span');
        pill.className = 'react-pill';
        pill.textContent = `:${rx.emoji}: ${rx.users.length}`;
        pill.onclick = () =>
          sendChat({
            SetReaction: {
              channel_id: m.channel_id,
              message_id: m.id,
              emoji: rx.emoji,
              selected: true,
            },
          });
        rWrap.append(pill);
      }
      el.append(rWrap);
    }
    container.append(el);
  }
  container.scrollTop = container.scrollHeight;
}

async function uploadAndSendFile(file) {
  if (!state.selectedChannelId) return;
  const bytes = new Uint8Array(await file.arrayBuffer());
  const contentSha256 = Array.from(wasm.sha256_bytes(bytes));
  const initObj = {
    options: { library: false, details: { modified_ms: file.lastModified || null, dimensions: null, duration_ms: null } },
    channel_id: state.selectedChannelId,
    filename: file.name,
    mime_type: file.type || 'application/octet-stream',
    byte_len: bytes.length,
    content_sha256: contentSha256,
    chunk_size: 65536,
    resume_upload_id: null,
  };

  let resolveResp;
  let respPromise = new Promise((r) => (resolveResp = r));
  let stage = 'init';
  const reader = new FrameReader((payload) => {
    const decoded =
      stage === 'init'
        ? JSON.parse(wasm.decode_upload_init_response(payload))
        : JSON.parse(wasm.decode_upload_chunk_ack(payload));
    resolveResp(decoded);
    respPromise = new Promise((r) => (resolveResp = r));
  });

  const stream = await state.transport.openStream(STREAM_KIND.MediaUploadChunked, (c) => reader.push(c));
  await stream.send(wasm.encode_upload_init_json(JSON.stringify(initObj)));
  const initResp = await respPromise;

  let mediaId = null;
  if (initResp.Deduplicated) {
    mediaId = initResp.Deduplicated.media_id;
  } else if (initResp.Ready) {
    stage = 'chunk';
    const chunkSize = initResp.Ready.chunk_size || 65536;
    let offset = initResp.Ready.next_offset || 0;
    while (offset < bytes.length) {
      const slice = bytes.subarray(offset, Math.min(offset + chunkSize, bytes.length));
      const hdr = {
        offset,
        len: slice.length,
        chunk_sha256: Array.from(wasm.sha256_bytes(slice)),
      };
      const hdrBytes = wasm.encode_upload_chunk_header_json(JSON.stringify(hdr));
      const combined = new Uint8Array(hdrBytes.length + slice.length);
      combined.set(hdrBytes);
      combined.set(slice, hdrBytes.length);
      await stream.send(combined);
      const ack = await respPromise;
      if (ack.Complete) {
        mediaId = ack.Complete.media_id;
        break;
      } else if (ack.Accepted) {
        offset = ack.Accepted.next_offset;
      } else {
        showGlobalError(ack.Err?.reason || 'Upload failed');
        break;
      }
    }
  } else {
    showGlobalError(initResp.Err?.reason || 'Upload rejected');
  }
  await stream.close();

  if (mediaId) {
    await sendChat({
      SendMessage: {
        request_id: state.reqSeq++,
        post: {
          client_id: Array.from(wasm.new_client_msg_id()),
          channel_id: state.selectedChannelId,
          body: $('chat-input').value.trim(),
          attachment_ids: [mediaId],
          reply_to: state.replyTo?.id ?? null,
          mentions: [],
        },
      },
    });
    $('chat-input').value = '';
    clearReply();
  }
}

// --- Files ---

async function requestFilesList() {
  if (!state.filesStream) return;
  state.files = [];
  await state.filesStream.send(wasm.encode_files_json(JSON.stringify({ List: { request_id: state.reqSeq++ } })));
}

function handleFilesFrame(frame) {
  if (frame.Listing) {
    state.files.push(...frame.Listing.files);
    if (frame.Listing.done) renderFiles();
  } else if (frame.Resync || frame.Added || frame.Removed || frame.Renamed) {
    requestFilesList();
  }
}

function renderFiles() {
  const list = $('files-list');
  list.innerHTML = '';
  if (!state.files.length) {
    list.innerHTML = '<div class="dim">No shared files yet.</div>';
    return;
  }
  for (const f of state.files) {
    const row = document.createElement('div');
    row.className = 'row';
    const kb = Math.max(1, Math.round((f.byte_len || 0) / 1024));
    row.innerHTML = `<span class="grow">${esc(f.filename)} <span class="dim">(${kb} KiB)</span></span>`;
    if (state.mediaToken) {
      const a = document.createElement('a');
      a.className = 'btn small';
      a.textContent = 'Open';
      a.href = `/api/media/${encodeURIComponent(f.media_id)}?token=${encodeURIComponent(state.mediaToken)}`;
      a.target = '_blank';
      row.append(a);
    }
    list.append(row);
  }
}

// --- Music Bot Panel ---

function handleBotPanelFrame(frame) {
  if (frame.Snapshot) {
    state.botPanels.clear();
    for (const entry of frame.Snapshot) {
      state.botPanels.set(entry.bot_session_id, entry.panel);
    }
    renderBotPanels();
  } else if (frame.Updated) {
    state.botPanels.set(frame.Updated.bot_session_id, frame.Updated.panel);
    renderBotPanels();
  } else if (frame.Removed) {
    state.botPanels.delete(frame.Removed.bot_session_id);
    renderBotPanels();
  }
}

function renderBotPanels() {
  const el = $('music-panels');
  el.innerHTML = '';
  if (state.botPanels.size === 0) {
    el.innerHTML = '<div class="dim">No music bot panel active.</div>';
    return;
  }
  for (const [botSid, panel] of state.botPanels.entries()) {
    const card = document.createElement('div');
    card.className = 'panel col';
    const title = panel.title || panel.kind || `Bot #${botSid}`;
    card.innerHTML = `<strong>${esc(title)}</strong><div class="dim">${esc(panel.summary || '')}</div>`;
    const actions = document.createElement('div');
    actions.className = 'row';
    for (const [label, action] of [
      ['Play / Pause', 'toggle_pause'],
      ['Skip', 'skip'],
      ['Stop', 'stop'],
    ]) {
      actions.append(
        mkBtn(label, 'small', () =>
          state.botStream?.send(
            wasm.encode_bot_panel_json(
              JSON.stringify({
                Request: {
                  request_id: state.reqSeq++,
                  bot_session_id: botSid,
                  action,
                  payload: {},
                },
              }),
            ),
          ),
        ),
      );
    }
    card.append(actions);
    el.append(card);
  }
}

// --- Account, Devices & Invites ---

function handleAccountEvent(ev) {
  if (ev.Devices) {
    state.devices = ev.Devices;
    renderDevices();
  } else if (ev.PairingCreated) {
    const out = $('pairing-output');
    out.textContent = `Pairing code: ${ev.PairingCreated.code} (valid 5 min)`;
    out.classList.remove('hidden');
  } else if (ev.Invites) {
    state.invites = ev.Invites;
    renderInvites();
  } else if (ev.InviteCreated) {
    const out = $('invite-output');
    const url = `${location.origin}/#invite=${ev.InviteCreated.token}`;
    out.textContent = `Invite link (shown once): ${url}`;
    out.classList.remove('hidden');
  }
}

function renderDevices() {
  const list = $('devices-list');
  list.innerHTML = '';
  for (const d of state.devices) {
    const row = document.createElement('div');
    row.className = 'row';
    row.innerHTML = `<span class="grow">${esc(d.label)}${d.current ? ' (this device)' : ''}${d.online ? ' · online' : ''}</span>`;
    if (!d.current) {
      row.append(
        mkBtn('Revoke', 'small danger', () =>
          sendControl({ Account: { RevokeDevice: { device: d.pubkey } } }),
        ),
      );
    }
    list.append(row);
  }
}

function renderInvites() {
  const list = $('invites-list');
  list.innerHTML = '';
  for (const inv of state.invites) {
    const row = document.createElement('div');
    row.className = 'row';
    row.innerHTML = `<span class="grow">${esc(inv.invite_id)} (${inv.uses}/${inv.max_uses || '∞'})</span>`;
    row.append(
      mkBtn('Revoke', 'small danger', () =>
        sendControl({ Account: { RevokeInvite: { invite_id: inv.invite_id } } }),
      ),
    );
    list.append(row);
  }
}

// --- Navigation & Event Wiring ---

function switchPage(page) {
  for (const p of ['channels', 'chat', 'files', 'music', 'account']) {
    $(`page-${p}`).classList.toggle('hidden', p !== page);
  }
  for (const btn of $('dock').querySelectorAll('button')) {
    btn.classList.toggle('active', btn.dataset.page === page);
  }
}

function clearReply() {
  state.replyTo = null;
  $('reply-bar').classList.add('hidden');
}

function wireUiEvents() {
  $('tab-enrolled').onclick = () => selectAuthTab('enrolled');
  $('tab-invite').onclick = () => selectAuthTab('invite');
  $('tab-pair').onclick = () => selectAuthTab('pair');

  $('btn-connect-enrolled').onclick = () => connectWithCredential('EnrolledDevice');
  $('btn-connect-invite').onclick = () =>
    connectWithCredential({
      RedeemInvite: {
        token: $('in-invite-token').value.trim(),
        username: $('in-username').value.trim(),
        display_name: $('in-display-name').value.trim() || $('in-username').value.trim(),
        device_label: $('in-invite-device').value.trim() || 'Web Browser',
      },
    });
  $('btn-connect-pair').onclick = () =>
    connectWithCredential({
      PairDevice: {
        code: $('in-pair-code').value.trim(),
        device_label: $('in-pair-device').value.trim() || 'Web Browser',
      },
    });

  const doExport = () => exportSeedDownload(state.seed, state.fingerprint);
  $('btn-export-key-auth').onclick = doExport;
  $('btn-export-key').onclick = doExport;
  $('btn-import-key-auth').onclick = () => $('file-import-key').click();
  $('file-import-key').onchange = async (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      state.seed = await parseImportedSeedFile(file);
      await saveDeviceSeed(state.seed);
      updateKeyDisplay();
      showAuthError('');
    } catch (err) {
      showAuthError(err.message);
    }
  };

  for (const btn of $('dock').querySelectorAll('button')) {
    btn.onclick = () => switchPage(btn.dataset.page);
  }

  $('btn-mute').onclick = async () => {
    state.voice.selfMuted = !state.voice.selfMuted;
    $('btn-mute').classList.toggle('danger', state.voice.selfMuted);
    $('btn-mute').textContent = state.voice.selfMuted ? 'Unmute' : 'Mute';
    await sendControl({
      VoiceStateUpdate: { self_muted: state.voice.selfMuted, self_deafened: state.voice.selfDeafened },
    });
  };
  $('btn-deafen').onclick = async () => {
    state.voice.selfDeafened = !state.voice.selfDeafened;
    $('btn-deafen').classList.toggle('danger', state.voice.selfDeafened);
    $('btn-deafen').textContent = state.voice.selfDeafened ? 'Undeafen' : 'Deafen';
    await sendControl({
      VoiceStateUpdate: { self_muted: state.voice.selfMuted, self_deafened: state.voice.selfDeafened },
    });
  };
  $('btn-leave-voice').onclick = () => leaveVoiceChannel();

  const pttBtn = $('btn-ptt');
  const setPtt = (on) => {
    if (!state.voice) return;
    state.voice.pttActive = on;
    pttBtn.classList.toggle('active', on);
  };
  pttBtn.onpointerdown = (e) => { e.preventDefault(); setPtt(true); };
  pttBtn.onpointerup = () => setPtt(false);
  pttBtn.onpointercancel = () => setPtt(false);

  $('chk-ptt').onchange = () => {
    state.voice.usePtt = $('chk-ptt').checked;
    state.prefs.usePtt = state.voice.usePtt;
    savePrefs(state.prefs);
    $('btn-ptt').classList.toggle('hidden', !state.voice.usePtt || state.voiceChannelId === null);
  };

  $('btn-send-chat').onclick = sendCurrentChat;
  $('chat-input').onkeydown = (e) => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      sendCurrentChat();
    }
  };
  $('btn-cancel-reply').onclick = clearReply;
  $('btn-upload-chat').onclick = () => $('file-upload-chat').click();
  $('file-upload-chat').onchange = (e) => {
    const f = e.target.files?.[0];
    if (f) uploadAndSendFile(f);
    e.target.value = '';
  };
  $('btn-chat-pins').onclick = () => {
    if (state.selectedChannelId != null) {
      fetchChatHistory(state.selectedChannelId, { Pinned: null });
    }
  };
  $('chat-search-in').onkeydown = (e) => {
    if (e.key === 'Enter' && state.selectedChannelId != null) {
      const q = $('chat-search-in').value.trim();
      fetchChatHistory(state.selectedChannelId, q ? { Search: { query: q, before: null } } : { Before: null });
    }
  };

  $('btn-refresh-files').onclick = () => requestFilesList();
  $('btn-close-video').onclick = () => closeVideoStage();

  $('btn-save-display-name').onclick = () =>
    sendControl({ Account: { SetDisplayName: { display_name: $('in-new-display-name').value.trim() } } });
  $('btn-create-pairing').onclick = () => sendControl({ Account: 'CreateDevicePairing' });
  $('btn-create-invite').onclick = () =>
    sendControl({
      Account: {
        CreateInvite: {
          kind: { NewAccount: { role: 'Member' } },
          max_uses: 1,
          expires_in_secs: 7 * 24 * 3600,
        },
      },
    });
  $('btn-disconnect').onclick = () => state.transport?.close();
}

async function sendCurrentChat() {
  const body = $('chat-input').value.trim();
  if (!body || state.selectedChannelId == null) return;
  $('chat-input').value = '';
  await sendChat({
    SendMessage: {
      request_id: state.reqSeq++,
      post: {
        client_id: Array.from(wasm.new_client_msg_id()),
        channel_id: state.selectedChannelId,
        body,
        attachment_ids: [],
        reply_to: state.replyTo?.id ?? null,
        mentions: [],
      },
    },
  });
  clearReply();
}

function mkBtn(text, cls, onclick) {
  const b = document.createElement('button');
  b.className = `btn ${cls}`;
  b.textContent = text;
  b.onclick = onclick;
  return b;
}

function esc(s) {
  return String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;');
}

boot();
