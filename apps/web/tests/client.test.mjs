// Run from the repository root with node --test apps/web/tests/client.test.mjs (Node 22+).
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { adminUi, inviteTitle, movedOrder } from '../js/admin.js';
import { VoiceEngine } from '../js/voice.js';
import { channelsUi, volumeKey } from '../js/channels.js';
import { Outbox } from '../js/delivery.js';
import { FrameReader, MuminaTransport, STREAM_KIND, protocolMismatchMessage } from '../js/transport.js';
import { VideoViewer } from '../js/video.js';
import { chatUi } from '../js/chat.js';

const wasm = {
  new_client_msg_id: () => new Uint8Array(16).fill(5),
  WebCaptureDsp: class {
    // Same contract as mumina-web-core: 1 = transmit, 2 = end of stream.
    process_frame(pcm, pttActive, usePtt) {
      const active = usePtt ? pttActive : pcm[0] > 0;
      const flags = active ? 1 : this.speaking ? 3 : 0;
      this.speaking = active;
      return flags;
    }
  },
  WebJitterMixer: class {
    free() {}
    set_peer_gain(id, value) { this.gain = [id, value]; }
    speaking_senders() { return []; }
  },
  UploadHasher: class {
    hash = createHash('sha256');
    update(bytes) { this.hash.update(bytes); }
    finish() { return this.hash.digest(); }
  },
  encode_chat_json: JSON.parse,
};

function setup() {
  const elements = new Map();
  const element = () => ({
    classList: { toggle() {}, add() {}, remove() {} },
    children: [],
    append(...children) { this.children.push(...children); },
    replaceChildren(...children) { this.children = children; },
    setPointerCapture(id) { this.captured = id; },
    addEventListener() {},
    getBoundingClientRect() { return { top: 0, bottom: 100 }; },
    get lastElementChild() { return this.children.at(-1); },
    clientHeight: 100,
  });
  const $ = (id) => {
    if (!elements.has(id)) elements.set(id, element());
    return elements.get(id);
  };
  globalThis.window = new EventTarget();
  globalThis.document = Object.assign(new EventTarget(), { createElement: element, hasFocus: () => true });
  const state = {
    peers: [], prefs: { usePtt: true, selfMuted: true, selfDeafened: true },
    sessionId: 1, channels: [{ id: 1, name: 'A' }, { id: 2, name: 'B' }],
    serverInfo: { cert_sha256: 'A' }, selectedChannelId: 1, reqSeq: 1,
  };
  return { $, state, wasm, esc: String, mkBtn: (text, cls, onclick) => ({ text, onclick }), sendControl: async () => {} };
}

test('mute and deafen survive reconnect, PTT releases outside and on loss of visibility', () => {
  const opts = setup();
  const { state, $ } = opts;
  const ui = channelsUi(opts);
  ui.wire();
  for (let attempt = 0; attempt < 2; attempt++) {
    state.voice = new VoiceEngine(wasm, null, ui.speakingChanged, state.prefs);
    const track = {};
    state.voice.stream = { getAudioTracks: () => [track], getTracks: () => [] };
    state.voice.move(1);
    ui.renderControls();
    assert.equal(track.enabled, false);
    assert.equal($('btn-mute').textContent, 'Unmute');
    assert.equal($('btn-deafen').textContent, 'Undeafen');
    if (!attempt) ui.stop();
  }
  const voice = state.voice;
  voice.selfMuted = voice.selfDeafened = false;
  const btn = $('btn-ptt');
  const press = () => {
    btn.onpointerdown({ pointerId: 17, preventDefault() {}, button: 0 });
    assert.equal(btn.captured, 17);
    assert.equal(voice.pttActive, true);
  };
  press();
  btn.onlostpointercapture({ pointerId: 17 });
  assert.equal(voice.pttActive, false);
  press();
  window.dispatchEvent(new Event('blur'));
  assert.equal(voice.pttActive, false);
  press();
  document.hidden = true;
  document.dispatchEvent(new Event('visibilitychange'));
  assert.equal(voice.pttActive, false);
});

test('roster ignores repeated speaking sets and restores device gain across a move', () => {
  const opts = setup();
  const { state } = opts;
  let changes = 0;
  const ui = channelsUi(opts);
  const voice = state.voice = new VoiceEngine(wasm, null, () => changes++);
  for (let i = 0; i < 50; i++) voice._updateSpeaking([]);
  assert.equal(changes, 0);
  voice._updateSpeaking([1, 2]);
  voice._updateSpeaking([2, 1]);
  assert.equal(changes, 1);
  const remote = { account_id: [3], device_label: 'PC', channel_id: 2, session_id: 25 };
  state.prefs.peerVol = { [volumeKey({ ...remote, session_id: 2 })]: 0.4 };
  const self = { session_id: 1, channel_id: 1 };
  state.peers = [self, remote];
  document.createElement = () => ({ append() {}, setAttribute() {} });
  voice.move(1);
  ui.updatePeer({ ...self, channel_id: 2 });
  assert.equal(voice.channelId, 2);
  assert.deepEqual(voice.mixer.gain, [25, 0.4]);
  ui.updatePeer({ ...self, channel_id: null });
  ui.updatePeer(self);
  assert.equal(voice.channelId, null);
});

test('receipt clears only its original unchanged draft and retry reuses client ID', async () => {
  const outbox = new Outbox(wasm, () => {});
  outbox.edit(1, 'Hello', { id: 8 });
  const item = outbox.stage(1);
  const sent = [];
  const send = async (frame) => sent.push(frame.SendMessage);
  await outbox.deliver(item, null, 2, send);
  outbox.receipt({ Error: { request_id: 2, message: 'Rejected' } });
  assert.equal(item.error, 'Rejected');
  assert.equal(outbox.draft(1).text, 'Hello');
  outbox.edit(1, 'Edited', null);
  outbox.edit(2, 'Other channel', null);
  await outbox.deliver(item, null, 3, send);
  assert.equal(sent[1].post.reply_to, 8);
  assert.equal(sent[1].post.channel_id, 1);
  assert.equal(sent[0].post.client_id, sent[1].post.client_id);
  outbox.receipt({ Committed: { request_id: 3 } });
  assert.equal(outbox.draft(1).text, 'Edited');
  assert.equal(outbox.draft(2).text, 'Other channel');
  await outbox.deliver(outbox.stage(2), null, 4, send);
  outbox.receipt({ Committed: { request_id: 4 } });
  assert.equal(outbox.draft(2).text, '');
});

test('upload reads bounded slices and accepts immediate acknowledgements, retry keeps media ID', async () => {
  const data = Buffer.alloc(140_000, 42);
  const file = new File([data], 'test.bin');
  const reads = [];
  file.slice = (from, to) => {
    reads.push(to - from);
    return Blob.prototype.slice.call(file, from, to);
  };
  file.arrayBuffer = () => assert.fail('Read the entire file');
  const sha256 = (b) => createHash('sha256').update(b).digest();
  const outbox = new Outbox({
    ...wasm,
    sha256_bytes: sha256,
    encode_upload_init_json: JSON.parse,
    decode_upload_init_response: () => JSON.stringify({ Ready: { chunk_size: 65536, next_offset: 0 } }),
    encode_upload_chunk_header_json: () => new Uint8Array(),
    decode_upload_chunk_ack: (bytes) => new TextDecoder().decode(bytes),
  }, () => {});
  let offset = 0;
  const transport = {
    async openStream(kind, receive) {
      assert.equal(kind, 7);
      return {
        async close() {},
        async send(chunk) {
          if (chunk.channel_id != null) {
            assert.equal(chunk.channel_id, 1);
            assert.deepEqual(chunk.content_sha256, [...sha256(data)]);
          } else {
            offset += chunk.length;
          }
          const ack = offset === data.length ? { Complete: { media_id: 'photo' } } : { Accepted: { next_offset: offset } };
          const bytes = Buffer.from(JSON.stringify(ack));
          receive(Uint8Array.of(0, 0, 0, bytes.length));
          receive(bytes);
        },
      };
    },
  };
  outbox.edit(1, 'Caption', null);
  const item = outbox.stage(1, file);
  const sent = [];
  const send = async (frame) => sent.push(frame.SendMessage.post);
  const upload = outbox.deliver(item, transport, 7, send);
  outbox.edit(2, 'Elsewhere', null);
  await upload;
  assert.equal(item.error, '');
  assert.equal(offset, data.length);
  assert.deepEqual(reads, Array(6).fill(65536));
  outbox.disconnect();
  await outbox.deliver(item, null, 8, send);
  assert.deepEqual(sent[1].attachment_ids, ['photo']);
  assert.equal(sent[1].body, 'Caption');
  assert.equal(sent[1].channel_id, 1);
  outbox.receipt({ Committed: { request_id: 8 } });
  assert.equal(outbox.draft(2).text, 'Elsewhere');
});

test('hidden and pinned chat stay unread until the live tail is visible', () => {
  const opts = setup();
  const { $, state } = opts;
  const sent = [];
  state.chatStream = { send: (frame) => sent.push(frame) };
  const chat = chatUi(opts);
  chat.wire();
  chat.connect();
  const respond = (id) => chat.handle({ HistoryPage: {
    channel_id: 1, request_id: sent.at(-1).FetchHistory.request_id,
    messages: [{ id, channel_id: 1, body: 'test' }],
  } });
  document.hidden = true;
  respond(1);
  assert.equal(sent.length, 1);
  document.hidden = false;
  chat.visibility();
  assert.equal(sent.at(-1).MarkRead.last_read_message_id, 1);
  $('btn-chat-pins').onclick();
  respond(1);
  chat.handle({ MessageBroadcast: { id: 2, channel_id: 1, body: '@me' } });
  assert.match($('btn-chat-latest').textContent, /1 new/);
  assert.equal(sent.length, 3);
  $('btn-chat-latest').onclick();
  respond(2);
  assert.equal(sent.at(-1).MarkRead.last_read_message_id, 2);
  chat.disconnect();
});

test('stream reader handles fragments, coalescing and rejects invalid lengths', () => {
  assert.equal(STREAM_KIND.Files, 5);
  const frames = [];
  const reader = new FrameReader((data) => frames.push([...data]));
  reader.push(Uint8Array.of(0, 0, 0));
  reader.push(Uint8Array.of(2, 1, 2, 0, 0, 0, 1, 3));
  assert.deepEqual(frames, [[1, 2], [3]]);
  assert.throws(() => reader.push(Uint8Array.of(255, 255, 255, 255)), /frame size/);
});

test('drafts stay scoped to the certificate, identity and channel across reconnects', () => {
  const opts = setup();
  const { $, state } = opts;
  const chat = chatUi(opts);
  chat.wire();
  chat.connect();
  const input = $('chat-input');
  input.value = 'First server';
  input.oninput();
  chat.select(2);
  assert.equal(input.value, '');
  chat.select(1);
  assert.equal(input.value, 'First server');
  chat.disconnect();
  state.serverInfo.cert_sha256 = 'B';
  chat.connect();
  assert.equal(input.value, '');
  chat.disconnect();
  state.serverInfo.cert_sha256 = 'A';
  state.accountId = [1];
  chat.connect();
  assert.equal(input.value, '');
  chat.disconnect();
  state.accountId = undefined;
  chat.connect();
  assert.equal(input.value, 'First server');
  chat.disconnect();
});

test('leaving during the permission prompt stops a late microphone grant', async () => {
  let grant;
  const request = new Promise((resolve) => { grant = resolve; });
  let stopped = false;
  const voice = new VoiceEngine(wasm, null);
  voice.ctx = { state: 'running', close: async () => {} };
  const nav = globalThis.navigator || (globalThis.navigator = {});
  const old = nav.mediaDevices;
  try {
    nav.mediaDevices = { getUserMedia: () => request };
    const start = voice.start(3);
    await voice.stop();
    grant({ getTracks: () => [{ stop() { stopped = true; } }] });
    assert.equal(await start, false);
    assert.equal(stopped, true);
    assert.equal(voice.channelId, null);
  } finally {
    nav.mediaDevices = old;
  }
});

test('releasing PTT and muting end the talkspurt exactly once', () => {
  const voice = new VoiceEngine(wasm, null, null, { usePtt: true });
  const encoded = [];
  voice._encode = (pcm, flags) => encoded.push([pcm[0], flags]);
  const loud = new Float32Array(960).fill(0.5);
  const setPtt = (active) => { voice.pttActive = active; voice.syncCapture(); };
  voice.move(1);
  setPtt(true);
  voice._onCaptureFrame(loud);
  setPtt(false);
  setPtt(false);
  assert.deepEqual(encoded, [[0.5, 0], [0, 1]]);
  setPtt(true); // released before a frame was captured, so there is nothing to end
  setPtt(false);
  assert.equal(encoded.length, 2);

  voice.usePtt = false;
  voice.syncCapture();
  voice._onCaptureFrame(loud);
  voice.selfMuted = true;
  voice.syncCapture();
  assert.deepEqual(encoded.slice(2), [[0.5, 0], [0, 1]]);
});

test('files without a caption queue side by side, a caption is sent once', () => {
  const outbox = new Outbox(wasm, () => {});
  const [a, b] = ['a', 'b'].map((name) => outbox.stage(1, { name }));
  assert.notEqual(a, b);
  assert.deepEqual([...outbox.items].map((item) => item.filename), ['a', 'b']);
  outbox.edit(1, 'Caption', null);
  const captioned = outbox.stage(1, { name: 'c' });
  assert.equal(captioned.post.body, 'Caption');
  assert.equal(outbox.stage(1, { name: 'd' }), captioned);
  assert.equal(outbox.draft(1).text, 'Caption');
});

test('watch party plays its media and loads it again after a reconnect', () => {
  const video = {
    dataset: {}, currentTime: 0, paused: true,
    play() { this.paused = false; return Promise.resolve(); },
    pause() { this.paused = true; },
    removeAttribute() { this.src = ''; },
    load() {},
  };
  const connect = () => new VideoViewer(wasm, { getContext() {} }, video);
  const party = { channel_id: 1, media: { media_id: 'film', filename: 'film.mp4' }, playing: true, position_ms: 5000 };
  const viewer = connect();
  viewer.syncWatchParty(party, 'one', performance.now() - 60_000);
  assert.match(video.src, /film\?token=one$/);
  assert.ok(Math.abs(video.currentTime - 65) < 1, String(video.currentTime));
  assert.equal(video.paused, false);
  viewer.resetParty();
  assert.equal(video.paused, true);
  connect().syncWatchParty({ ...party, playing: false }, 'two');
  assert.match(video.src, /film\?token=two$/);
  assert.equal(video.currentTime, 5);
});

test('every admin request the browser sends exists in the protocol', () => {
  const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
  const js = read('../js/admin.js');
  const variants = (file, name) => {
    const source = read(`../../../crates/mumina-protocol/src/${file}.rs`);
    const body = source.slice(source.indexOf(`enum ${name}`));
    return new Set(body.slice(0, body.indexOf('\n}')).match(/^    [A-Z]\w+/gm).map((v) => v.trim()));
  };
  const sent = (pattern) => [...js.matchAll(pattern)].map((m) => m[1]);
  const control = [...sent(/\bsend\(\{ ([A-Z]\w+)/g), ...sent(/\? \{ (UpdateChannel)/g), ...sent(/: \{ (CreateChannel)/g)];
  const account = sent(/\baccount\(\{\s*([A-Z]\w+)/g);
  for (const name of ['ServerMutePeer', 'MovePeer', 'KickPeer', 'StopPeerScreenShare', 'DeleteChannel']) assert.ok(control.includes(name), name);
  for (const name of ['SetMuted', 'RenameAccount', 'SignOutAccount', 'SetRole', 'SetDisabled']) assert.ok(account.includes(name), name);
  assert.deepEqual(control.filter((n) => !variants('control', 'ControlMessage').has(n) && n !== 'Account'), []);
  assert.deepEqual(account.filter((n) => !variants('account', 'AccountRequest').has(n)), []);
});

test('admin controls follow the role the server gives', () => {
  const opts = setup();
  Object.assign(opts.state, { role: 'Member', capabilities: {}, accounts: [{ account_id: [3] }], invites: [{ kind: {} }] });
  const asked = [];
  const admin = adminUi({ ...opts, sendControl: async (m) => { asked.push(m.Account); } });
  const peer = { session_id: 9, account_id: [3], display_name: 'Bo', username: 'bo' };
  assert.equal(admin.peerButton(peer), null);
  assert.equal(admin.channelButton({ id: 1, name: 'A' }), null);
  admin.permissionsChanged();
  assert.deepEqual([asked, opts.state.accounts, opts.state.invites], [[], [], []]);
  opts.state.capabilities = { open_channels: true };
  assert.ok(admin.channelButton({ id: 1, name: 'A' }));
  assert.equal(admin.peerButton(peer), null);
  opts.state.role = 'Admin';
  assert.ok(admin.peerButton(peer));
  assert.equal(admin.peerButton({ ...peer, session_id: 1 }), null);
  admin.permissionsChanged();
  assert.deepEqual(asked, ['ListInvites', 'ListAccounts']);
});

test('channel order and invite titles', () => {
  const list = [{ id: 1 }, { id: 2 }, { id: 3 }];
  assert.deepEqual(movedOrder(list, 2, -1), [2, 1, 3]);
  assert.deepEqual(movedOrder(list, 2, 1), [1, 3, 2]);
  for (const [id, step] of [[1, -1], [3, 1], [9, 1]]) assert.equal(movedOrder(list, id, step), null);
  assert.equal(inviteTitle({ kind: { NewAccount: { role: 'Bot' } } }, []), 'Bot invite');
  const recovery = { kind: { RecoverAccount: { account_id: [3] } } };
  assert.equal(inviteTitle(recovery, [{ account_id: [3], username: 'bo' }]), 'Recovery link for @bo');
  assert.equal(inviteTitle(recovery, []), 'Recovery link');
});

test('every control message app.js handles exists in the protocol', () => {
  const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
  const control = read('../../../crates/mumina-protocol/src/control.rs');
  const variants = new Set(control.slice(control.indexOf('enum ControlMessage')).match(/^    [A-Z]\w+/gm).map((v) => v.trim()));
  const handled = [...read('../js/app.js').matchAll(/\bmsg\.([A-Z]\w+)/g)].map((m) => m[1]);
  assert.ok(handled.includes('WatchPartyEnded'));
  assert.deepEqual(handled.filter((name) => !variants.has(name)), []);
});

test('a late echo of Leave keeps the next call, a moderator removal still ends it', () => {
  const opts = setup();
  const { $, state } = opts;
  document.createElement = () => ({ append() {}, setAttribute() {} });
  const ui = channelsUi(opts);
  ui.wire();
  const voice = state.voice = new VoiceEngine(wasm, null, ui.speakingChanged);
  const self = (channel_id) => ui.updatePeer({ session_id: 1, channel_id });
  voice.move(1);
  self(1);
  $('btn-leave-voice').onclick();
  assert.equal(voice.channelId, null);
  voice.move(2);
  self(null);
  assert.equal(voice.channelId, 2);
  self(2);
  self(null);
  assert.equal(voice.channelId, null);

  // Leave while already out of voice: its echo changes nothing, and must not linger either.
  $('btn-leave-voice').onclick();
  self(null);
  voice.move(1);
  self(1);
  self(null);
  assert.equal(voice.channelId, null);
});

test('WebTransport pictures and share sound are joined into whole frames', async () => {
  const rust = readFileSync(new URL('../../../crates/mumina-protocol/src/lib.rs', import.meta.url), 'utf8');
  const headerLen = Number(rust.match(/VIDEO_FRAME_HEADER_LEN: usize = (\d+)/)[1]);
  const frame = (payload) => {
    const bytes = new Uint8Array(headerLen + payload.length);
    new DataView(bytes.buffer).setUint32(headerLen - 4, payload.length);
    bytes.set(payload, headerLen);
    return bytes;
  };
  const stream = (bytes, size) => new ReadableStream({
    start(controller) {
      for (let i = 0; i < bytes.length; i += size) controller.enqueue(bytes.slice(i, i + size));
      controller.close();
    },
  });
  const expected = [frame(new Uint8Array(3000).fill(7)), frame(Uint8Array.of(1, 2))];
  const got = { pictures: [], sounds: [] };
  const transport = new MuminaTransport({
    onVideo: (raw) => got.pictures.push(raw),
    onShareAudio: (raw) => got.sounds.push(raw),
  });
  for (const [kind, target, other] of [
    [STREAM_KIND.VideoTrack, 'pictures', 'sounds'],
    [STREAM_KIND.ShareAudio, 'sounds', 'pictures'],
  ]) {
    const wire = Uint8Array.of(kind, ...expected[0], ...expected[1]);
    for (const size of [1, 700, wire.length]) {
      got[target].length = 0;
      await transport._readWtUni(stream(wire, size));
      assert.deepEqual(got[target], expected);
    }
    got[target].length = 0;
    const oversized = frame(Uint8Array.of(1));
    new DataView(oversized.buffer).setUint32(headerLen - 4, 4 * 1024 * 1024 + 1);
    await transport._readWtUni(stream(Uint8Array.of(kind, ...oversized), 700));
    assert.deepEqual(got[target], []);
    got[other].length = 0;
  }
});

test('stream kinds and WebSocket tags are those of the server', () => {
  const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
  const kinds = read('../../../crates/mumina-protocol/src/lib.rs');
  for (const [name, value] of Object.entries(STREAM_KIND)) {
    assert.equal(Number(kinds.match(new RegExp(`\\b${name} = (0x[0-9a-fA-F]+)`))?.[1]), value, name);
  }
  const server = read('../../../crates/mumina-server/src/web/ws.rs');
  const tags = [...read('../js/transport.js').matchAll(/^const (TAG_\w+) = (0x\w+)/gm)];
  assert.ok(tags.length >= 8);
  for (const [, name, value] of tags) {
    assert.equal(server.match(new RegExp(`\\b${name}: u8 = (0x\\w+)`))?.[1], value, name);
  }
});

test('protocol version check rejects mismatched server hello and voice adapts RED depth', () => {
  assert.equal(protocolMismatchMessage(10, 10), null);
  assert.match(protocolMismatchMessage(10, 9), /server v10, web app v9/);

  let currentDepth = 1;
  const reports = [];
  const voiceWasm = {
    ...wasm,
    WebVoiceRedEncoder: class {
      set_red_depth(d) { currentDepth = d; }
      reset() {}
    },
    WebJitterMixer: class {
      free() {}
      speaking_senders() { return []; }
      take_quality_report() { return Uint16Array.of(35, 12); }
    },
  };
  const voice = new VoiceEngine(voiceWasm, null, () => {}, {}, (r) => reports.push(r));
  voice.move(1);
  assert.equal(currentDepth, 1);
  voice.setRecommendedRedDepth(2);
  assert.equal(currentDepth, 2);
  assert.deepEqual(voice.pollQualityReport(2.0), { loss_pct_x10: 35, late_per_min: 12 });
  assert.deepEqual(reports, [{ loss_pct_x10: 35, late_per_min: 12 }]);
  // Moving channels resets per-channel RED advice back to 1x.
  voice.move(2);
  assert.equal(currentDepth, 1);
});
