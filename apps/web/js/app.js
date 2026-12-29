// Mumina Dark Aero Web / iOS PWA main controller (zero-Node ES module).
import initWasm, * as wasm from '../pkg/mumina_web_core.js';
import {
  exportSeedDownload,
  loadOrCreateDeviceSeed,
  loadPrefs,
  parseImportedSeedFile,
  saveDeviceSeed,
} from './storage.js';
import { FrameReader, MuminaTransport, STREAM_KIND } from './transport.js';
import { adminUi } from './admin.js';
import { panelsUi } from './panels.js';
import { chatUi } from './chat.js';
import { channelsUi } from './channels.js';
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

  selectedChannelId: null,
  maxUploadBytes: null,
  files: [],
  botPanels: new Map(),
  devices: [],
  invites: [],
  accounts: [], // every member, for admins
  reqSeq: 1,
  watchingPresenter: null,
  watchingParty: null, // channel whose watch party is open in the player
  partyTimes: new Map(), // channel id -> performance.now() of its last update
};

const ui = { state, $, mkBtn, esc, wasm, showGlobalError };
const admin = adminUi({ ...ui, sendControl });
const { requestFilesList, renderFiles, handleFilesFrame, handleBotPanelFrame } = panelsUi(ui);
const chat = chatUi({ ...ui, admin });
const channels = channelsUi({
  ...ui, sendControl, admin,
  openChat(id) {
    chat.select(id);
    switchPage('chat');
  },
});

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
  if (state.transport) return;
  if (!state.serverInfo) {
    showAuthError('Server info unavailable. Reload the page.');
    return;
  }

  $('conn-led').className = 'led amber';
  $('transport-badge').textContent = 'Connecting…';

  state.video = new VideoViewer(wasm, $('screen-canvas'), $('party-video'));
  const transport = new MuminaTransport({
    onVoice: (raw) => transport === state.transport && state.voice?.onIncomingDatagram(raw),
    onVideo: (raw) => transport === state.transport && state.video?.onVideoFrame(raw),
    onMediaToken: (tok) => {
      if (state.transport !== transport) return;
      state.mediaToken = tok;
      chat.render();
      renderFiles();
    },
    onClose: (reason) => {
      if (state.transport === transport) handleDisconnected(reason);
    },
  });
  state.transport = transport;
  state.voice = new VoiceEngine(wasm, transport, channels.speakingChanged, state.prefs);

  function failed(error) {
    if (state.transport === transport) handleDisconnected(error?.message || String(error));
  }

  try {
    await transport.connect(state.serverInfo);
    if (state.transport !== transport) return transport.close();
    const ctrlReader = new FrameReader((payload) => {
      if (state.transport !== transport) return;
      const msg = JSON.parse(wasm.decode_control_frame(payload));
      handleControlMessage(msg, credential).catch(failed);
    });
    const ctrl = await transport.openStream(
      STREAM_KIND.Control, (chunk) => ctrlReader.push(chunk),
      (error) => failed(error || 'Control stream closed'),
    );
    if (state.transport === transport) state.ctrlStream = ctrl;
  } catch (error) {
    failed(error);
  }
}

async function handleControlMessage(msg, pendingCredential) {
  if (msg.ServerHello) {
    state.maxUploadBytes = msg.ServerHello.max_upload_bytes;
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
    handleDisconnected(msg.AuthErr.reason || 'Authentication refused');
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
    for (const p of state.parties) state.partyTimes.set(p.channel_id, performance.now());
    state.selectedChannelId = state.channels[0]?.id ?? null;
    chat.connect();

    if (location.hash) history.replaceState(null, '', '/');

    $('conn-led').className = 'led green';
    $('transport-badge').textContent = state.transport.mode;
    $('denoiser-badge').textContent = `NS: ${state.voice.denoiserStatus()}`;
    $('denoiser-badge').classList.remove('hidden');

    $('auth-view').classList.add('hidden');
    $('app-view').classList.remove('hidden');
    $('dock').classList.remove('hidden');
    channels.renderControls();
    $('voice-bar').classList.remove('hidden');
    renderAccount();

    channels.renderChannels();
    renderSharesAndParties();
    const transport = state.transport;
    await channels.publishVoiceState();
    if (transport !== state.transport) return;
    await openAuxiliaryStreams(transport);
    if (transport !== state.transport) return;
    await sendControl({ Account: 'ListDevices' });
    if (transport !== state.transport) return;
    await admin.permissionsChanged();
    return;
  }

  if (msg.PeerJoined) {
    channels.updatePeer(msg.PeerJoined);
  } else if (msg.PeerUpdated) {
    channels.updatePeer(msg.PeerUpdated);
    if (msg.PeerUpdated.session_id === state.sessionId) await ownAccountChanged(msg.PeerUpdated);
  } else if (msg.PeerLeft) {
    state.peers = state.peers.filter((p) => p.session_id !== msg.PeerLeft.session_id);
    state.voice?.removePeer(msg.PeerLeft.session_id);
    admin.peerLeft(msg.PeerLeft.session_id);
    channels.renderChannels();
  } else if (msg.ChannelCreated) {
    state.channels.push(msg.ChannelCreated);
    if (state.selectedChannelId == null) chat.select(msg.ChannelCreated.id);
    channels.renderChannels();
  } else if (msg.ChannelUpdated) {
    state.channels = state.channels.map((c) => (c.id === msg.ChannelUpdated.id ? msg.ChannelUpdated : c));
    channels.renderControls();
    channels.renderChannels();
  } else if (msg.ChannelsReordered) {
    state.channels = msg.ChannelsReordered.channels;
    channels.renderChannels();
  } else if (msg.ChannelDeleted) {
    const id = msg.ChannelDeleted.channel_id;
    state.channels = state.channels.filter((c) => c.id !== id);
    if (state.voice.channelId === id) channels.stop();
    if (state.selectedChannelId === id) chat.select(state.channels[0]?.id ?? null);
    channels.renderChannels();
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
    state.partyTimes.set(p.channel_id, performance.now());
    renderSharesAndParties();
    if (state.watchingParty === p.channel_id) showParty(p);
  } else if (msg.WatchPartyEnded) {
    const id = msg.WatchPartyEnded.channel_id;
    state.parties = state.parties.filter((x) => x.channel_id !== id);
    if (state.watchingParty === id) closeVideoStage();
    renderSharesAndParties();
  } else if (msg.AccountEvent) {
    handleAccountEvent(msg.AccountEvent);
  } else if (msg.CapabilitiesUpdated) {
    state.capabilities = msg.CapabilitiesUpdated;
    channels.renderChannels();
    await admin.permissionsChanged();
  } else if (msg.Kicked) {
    handleDisconnected(`Disconnected: ${msg.Kicked.reason}`);
  } else if (msg.ControlError) {
    showGlobalError(msg.ControlError.message);
  }
}

async function openAuxiliaryStreams(transport) {
  async function open(key, kind, decode, handle, onEnd) {
    const reader = new FrameReader((payload) => {
      if (transport === state.transport) handle(JSON.parse(decode(payload)));
    });
    const stream = await transport.openStream(kind, (chunk) => reader.push(chunk), onEnd);
    if (transport !== state.transport) return false;
    state[key] = stream;
    return true;
  }

  if (!await open('chatStream', STREAM_KIND.Chat, wasm.decode_chat_frame, chat.handle, () => {
    if (transport === state.transport) handleDisconnected('Chat stream closed. Reconnect to retry pending messages.');
  })) return;
  chat.historyPage();
  if (!await open('filesStream', STREAM_KIND.Files, wasm.decode_files_frame, handleFilesFrame)) return;
  await requestFilesList();
  if (transport === state.transport) {
    await open('botStream', STREAM_KIND.BotPanel, wasm.decode_bot_panel_frame, handleBotPanelFrame);
  }
}

async function sendControl(obj) {
  if (!state.ctrlStream) return;
  await state.ctrlStream.send(wasm.encode_control_json(JSON.stringify(obj)));
}

function handleDisconnected(reason) {
  const transport = state.transport;
  if (!transport) return;
  state.transport = null;
  channels.stop();
  chat.disconnect();
  transport.close();
  state.mediaToken = '';
  state.devices = [];
  state.invites = [];
  state.accounts = [];
  admin.close();
  $('pairing-output').classList.add('hidden');
  $('invite-output').classList.add('hidden');
  state.files = [];
  state.botPanels.clear();
  state.watchingPresenter = null;
  closeVideoStage();
  state.video.resetParty();
  for (const id of ['music-panels', 'files-list', 'devices-list', 'invites-list', 'members-list', 'pairing-output', 'invite-output']) {
    $(id).replaceChildren();
  }
  showGlobalError('');
  switchPage('channels');
  state.ctrlStream = null;
  state.chatStream = null;
  state.filesStream = null;
  state.botStream = null;
  state.voice = null;
  $('conn-led').className = 'led red';
  $('transport-badge').textContent = 'Offline';
  $('denoiser-badge').classList.add('hidden');
  $('app-view').classList.add('hidden');
  $('dock').classList.add('hidden');
  $('voice-bar').classList.add('hidden');
  $('auth-view').classList.remove('hidden');
  if (reason) showAuthError(reason);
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
        state.watchingParty = null;
        $('party-video').pause();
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
    row.innerHTML = `<span class="grow">Watch Party: ${esc(party.media.filename)}</span>`;
    row.append(
      mkBtn('Open Player', 'small primary', () => {
        $('video-stage').classList.remove('hidden');
        $('screen-canvas').classList.add('hidden');
        $('party-video').classList.remove('hidden');
        state.watchingParty = party.channel_id;
        showParty(party);
      }),
    );
    list.append(row);
  }
}

function showParty(party) {
  $('video-stage-title').textContent = `Watch Party: ${party.media.filename}`;
  state.video.syncWatchParty(party, state.mediaToken, state.partyTimes.get(party.channel_id));
}

async function closeVideoStage() {
  state.watchingParty = null;
  $('party-video').pause();
  $('video-stage').classList.add('hidden');
  if (state.watchingPresenter != null) {
    await sendControl({ WatchScreenShare: { presenter_session_id: state.watchingPresenter, watch: false } });
    state.watchingPresenter = null;
  }
  state.video?.resetScreen();
}

// --- Account & Devices (invites and members: admin.js) ---

function renderAccount() {
  $('in-new-display-name').value = state.displayName;
  $('account-summary').textContent = `@${state.username} · ${state.role} · ${state.fingerprint.slice(0, 17)}…`;
}

/** An admin can rename us or change our role while we are online. */
async function ownAccountChanged(peer) {
  const role = peer.is_admin ? 'Admin' : peer.is_bot ? 'Bot' : 'Member';
  const renamed = peer.display_name !== state.displayName;
  if (!renamed && role === state.role) return;
  state.displayName = peer.display_name;
  const promoted = role !== state.role;
  state.role = role;
  renderAccount();
  if (!promoted) return;
  channels.renderChannels();
  chat.render();
  await admin.permissionsChanged();
}

function handleAccountEvent(ev) {
  if (ev.Error) {
    showGlobalError(ev.Error.message);
  } else if (ev.Devices) {
    state.devices = ev.Devices;
    renderDevices();
  } else if (ev.PairingCreated) {
    const out = $('pairing-output');
    out.textContent = `Pairing code: ${ev.PairingCreated.code} (valid 5 min)`;
    out.classList.remove('hidden');
  } else if (ev.Invites) {
    state.invites = ev.Invites;
    admin.renderInvites();
  } else if (ev.Accounts) {
    state.accounts = ev.Accounts;
    admin.renderMembers();
    admin.renderInvites();
  } else if (ev.InviteCreated) {
    admin.inviteCreated(ev.InviteCreated);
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

// --- Navigation & Event Wiring ---

function switchPage(page) {
  for (const p of ['channels', 'chat', 'files', 'music', 'account']) {
    $(`page-${p}`).classList.toggle('hidden', p !== page);
  }
  for (const btn of $('dock').querySelectorAll('button')) {
    btn.classList.toggle('active', btn.dataset.page === page);
  }
  if (page === 'chat') chat.visibility();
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

  channels.wire();
  chat.wire();
  admin.wire();

  $('btn-refresh-files').onclick = () => requestFilesList();
  $('btn-close-video').onclick = () => closeVideoStage();

  $('btn-save-display-name').onclick = () =>
    sendControl({ Account: { SetDisplayName: { display_name: $('in-new-display-name').value.trim() } } });
  $('btn-create-pairing').onclick = () => sendControl({ Account: 'CreateDevicePairing' });
  $('btn-disconnect').onclick = () => handleDisconnected();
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
