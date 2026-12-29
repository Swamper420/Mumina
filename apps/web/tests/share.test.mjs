// Screen shares in the browser client. Run from the repository root with
// node --test apps/web/tests/share.test.mjs (Node 22+).
import test, { beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import { sharesUi } from '../js/shares.js';
import { avc1CodecFromAnnexB } from '../js/video.js';

const HEADER = 2;
/** Frames here are [index into `sent`][unused][payload]. mumina-web-core tests the real header. */
let sent;
const wasm = { decode_video_frame_header: (raw) => JSON.stringify(sent[raw[0]]) };

const HIGH_5_1 = Uint8Array.of(0, 0, 0, 1, 9, 0xf0, 0, 0, 0, 1, 0x67, 0x64, 0, 0x33, 0xac, 0, 0, 1, 0x65, 1);
const HIGH_4_2 = Uint8Array.of(0, 0, 1, 0x67, 0x64, 0, 0x2a, 0xac, 0, 0, 1, 0x65, 1);
const DELTA = Uint8Array.of(0, 0, 1, 0x41, 1);

function packet(fields, payload) {
  sent.push({
    codec: 3, flags: 0, sender_id: 7, generation: 40, format_rev: 0, seq: 0, width: 640, height: 360,
    timestamp_us: 0, header_len: HEADER, payload_len: payload.length, ...fields,
  });
  return Uint8Array.of(sent.length - 1, 0, ...payload);
}
const key = (seq, fields = {}, payload = HIGH_5_1) => packet({ seq, flags: 1, timestamp_us: seq * 16_667, ...fields }, payload);
const delta = (seq, fields = {}) => packet({ seq, timestamp_us: seq * 16_667, ...fields }, DELTA);
const sound = (seq, fields = {}) => packet({ codec: 4, seq, width: 2, height: 0, ...fields }, Uint8Array.of(9));

let decoders;
let audio;
beforeEach(() => {
  sent = [];
  decoders = [];
  audio = { contexts: [], decoders: [], started: [] };
  class Chunk { constructor(init) { Object.assign(this, init); } }
  globalThis.EncodedVideoChunk = Chunk;
  globalThis.EncodedAudioChunk = Chunk;
  class Decoder {
    state = 'unconfigured';
    decodeQueueSize = 0;
    chunks = [];
    constructor(callbacks) { this.callbacks = callbacks; }
    configure(config) { this.config = config; this.state = 'configured'; }
    decode(chunk) {
      assert.equal(this.state, 'configured');
      this.chunks.push(chunk);
    }
    close() {
      assert.notEqual(this.state, 'closed');
      this.state = 'closed';
    }
    fail(name) {
      this.state = 'closed';
      this.callbacks.error(Object.assign(new Error(name), { name }));
    }
  }
  globalThis.VideoDecoder = class extends Decoder {
    constructor(callbacks) { super(callbacks); decoders.push(this); }
    show(displayWidth, displayHeight) {
      const frame = { displayWidth, displayHeight, close() { this.closed = true; } };
      this.callbacks.output(frame);
      assert.ok(frame.closed);
    }
  };
  globalThis.AudioDecoder = class extends Decoder {
    constructor(callbacks) { super(callbacks); audio.decoders.push(this); }
    play() {
      this.callbacks.output({
        numberOfChannels: 2, numberOfFrames: 960, sampleRate: 48000, copyTo() {}, close() {},
      });
    }
  };
  globalThis.AudioContext = class {
    state = audio.blocked ? 'suspended' : 'running';
    currentTime = 0;
    constructor() { audio.contexts.push(this); }
    async resume() { if (!audio.blocked) this.state = 'running'; }
    async close() { this.state = 'closed'; }
    createBuffer(channels, frames, rate) {
      return { duration: frames / rate, getChannelData: () => new Float32Array(frames) };
    }
    createBufferSource() {
      return { connect() {}, start: (at) => audio.started.push(at) };
    }
  };
  console.warn = () => {};
});

const SHARE = { session_id: 7, generation: 40, width: 640, height: 360, source_name: 'Screen', has_audio: true };

function open(share = SHARE) {
  const elements = new Map();
  const element = (id) => {
    const classes = new Set(id === 'video-stage' ? ['hidden'] : []);
    return {
      width: 0, height: 0, children: [], textContent: '', drawn: 0,
      classList: {
        add: (c) => classes.add(c), remove: (c) => classes.delete(c), contains: (c) => classes.has(c),
        toggle: (c, on) => (on ? classes.add(c) : classes.delete(c)),
      },
      append(...children) { this.children.push(...children); },
      replaceChildren(...children) { this.children = children; },
      getContext() { return { clearRect() {}, drawImage: () => { this.drawn += 1; } }; },
      pause() {},
      get hidden() { return classes.has('hidden'); },
    };
  };
  const $ = (id) => {
    if (!elements.has(id)) elements.set(id, element(id));
    return elements.get(id);
  };
  globalThis.document = { createElement: element };
  const control = [];
  const state = { shares: [share], parties: [], peers: [{ session_id: 7, display_name: 'Ann' }], voice: {} };
  const ui = sharesUi({
    state, $, wasm, esc: String,
    mkBtn: (text, _cls, onclick) => ({ text, onclick }),
    sendControl: async (message) => { control.push(message); },
  });
  ui.wire();
  ui.render();
  const watch = () => $('shares-list').children[0].children[0].onclick();
  return { ui, $, state, control, watch };
}
const WATCH = { WatchScreenShare: { presenter_session_id: 7, watch: true } };
const UNWATCH = { WatchScreenShare: { presenter_session_id: 7, watch: false } };
const KEYFRAME = { RequestScreenShareKeyframe: { presenter_session_id: 7 } };

test('the codec string is the one of the sequence parameter set', () => {
  assert.equal(avc1CodecFromAnnexB(HIGH_5_1), 'avc1.640033');
  assert.equal(avc1CodecFromAnnexB(HIGH_4_2), 'avc1.64002a');
  assert.equal(avc1CodecFromAnnexB(DELTA), null);
});

test('decoding starts at a keyframe and follows its format', () => {
  const { ui, $, control, watch } = open();
  watch();
  assert.deepEqual(control, [WATCH]);
  assert.match($('share-status-text').textContent, /Waiting/);
  assert.ok($('share-status-actions').hidden);

  ui.onVideo(delta(1));
  assert.equal(decoders.length, 0);
  ui.onVideo(key(2));
  ui.onVideo(delta(3));
  assert.deepEqual(decoders[0].config, {
    codec: 'avc1.640033', codedWidth: 640, codedHeight: 360, optimizeForLatency: true,
  });
  assert.deepEqual(decoders[0].chunks.map((c) => [c.type, c.timestamp]), [['key', 33_334], ['delta', 50_001]]);
  decoders[0].show(640, 360);
  assert.ok($('share-status').hidden && !$('screen-canvas').hidden);

  // The next keyframe of the same format keeps the decoder, a new format gets a new one.
  ui.onVideo(key(4));
  assert.equal(decoders.length, 1);
  ui.onVideo(key(5, { format_rev: 1, width: 320, height: 180 }, HIGH_4_2));
  assert.equal(decoders.length, 2);
  assert.equal(decoders[0].state, 'closed');
  assert.equal(decoders[1].config.codec, 'avc1.64002a');
  decoders[1].show(320, 180);
  assert.deepEqual([$('screen-canvas').width, $('screen-canvas').height], [320, 180]);
});

test('frames of other shares and old streams are ignored, sequence numbers wrap', () => {
  const { ui, watch } = open();
  ui.onVideo(key(1));
  watch();
  ui.onVideo(key(1, { sender_id: 8 }));
  ui.onVideo(key(1, { generation: 39 }));
  assert.equal(decoders.length, 0);
  ui.onVideo(key(0xffff_ffff));
  ui.onVideo(delta(0));
  ui.onVideo(key(0xffff_fff0));
  ui.onVideo(delta(1));
  assert.equal(decoders[0].chunks.length, 3);
});

test('a gap and a decoder error wait for a keyframe that is asked for once', () => {
  const { ui, control, watch } = open();
  watch();
  ui.onVideo(key(1));
  ui.onVideo(delta(3));
  ui.onVideo(delta(4));
  assert.deepEqual(control, [WATCH, KEYFRAME]);
  assert.equal(decoders[0].chunks.length, 1);
  ui.onVideo(key(5));
  decoders[0].fail('EncodingError');
  ui.onVideo(delta(6));
  ui.onVideo(key(7));
  assert.equal(decoders.length, 2);
  assert.equal(decoders[1].chunks[0].type, 'key');
  assert.equal(control.length, 2);
});

test('a keyframe refused for asking too soon is asked for later, also on a still screen', (t) => {
  let now = 5000;
  t.mock.method(performance, 'now', () => now);
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { ui, control, watch } = open();
  watch();
  ui.onVideo(delta(1));
  ui.onVideo(key(2));
  now += 100;
  decoders[0].fail('EncodingError');
  assert.deepEqual(control, [WATCH, KEYFRAME]);
  now += 900;
  t.mock.timers.tick(900);
  assert.deepEqual(control, [WATCH, KEYFRAME, KEYFRAME]);
});

test('a decoder that falls behind starts over, for good after several times', () => {
  const { ui, $, control, watch } = open();
  watch();
  for (let i = 0; i < 6; i++) {
    ui.onVideo(key(2 * i + 1));
    decoders.at(-1).decodeQueueSize = 100;
    ui.onVideo(delta(2 * i + 2));
  }
  const resyncs = control.filter((m) => m.ResyncScreenShare);
  assert.deepEqual(resyncs, Array(5).fill({ ResyncScreenShare: { presenter_session_id: 7 } }));
  assert.match($('share-status-text').textContent, /cannot keep up/);
  assert.deepEqual(control.at(-1), UNWATCH);
});

test('a format the browser cannot decode is named, with another try and a way out', () => {
  const { ui, $, control, watch } = open();
  watch();
  ui.onVideo(key(1));
  decoders[0].fail('NotSupportedError');
  assert.match($('share-status-text').textContent, /avc1\.640033/);
  assert.ok(!$('share-status-actions').hidden && $('screen-canvas').hidden);
  assert.deepEqual(control, [WATCH, UNWATCH]);
  ui.onVideo(key(2));
  assert.equal(decoders.length, 1);

  $('btn-share-retry').onclick();
  assert.deepEqual(control.at(-1), WATCH);
  ui.onVideo(key(3));
  decoders[1].show(640, 360);
  assert.ok($('share-status').hidden);
  $('btn-share-stop').onclick();
  assert.deepEqual(control.at(-1), UNWATCH);
  assert.ok($('video-stage').hidden);
});

test('a browser without WebCodecs says so and does not subscribe', () => {
  delete globalThis.VideoDecoder;
  const { $, ui, control, watch } = open();
  watch();
  assert.match($('share-status-text').textContent, /WebCodecs/);
  assert.ok(!$('share-status-actions').hidden && !$('video-stage').hidden);
  assert.deepEqual(control, []);
  ui.shareStopped(7);
  assert.ok($('video-stage').hidden);
});

test('share sound is scheduled without gaps and starts afresh after a pause', () => {
  const { ui, watch } = open();
  watch();
  ui.onSound(sound(1));
  ui.onSound(sound(1));
  ui.onSound(sound(2, { generation: 39 }));
  const [decoder] = audio.decoders;
  assert.deepEqual(decoder.config, { codec: 'opus', sampleRate: 48000, numberOfChannels: 2 });
  assert.equal(decoder.chunks.length, 1);
  decoder.play();
  decoder.play();
  assert.deepEqual(audio.started.map((t) => t.toFixed(2)), ['0.08', '0.10']);
  audio.contexts[0].currentTime = 5;
  decoder.play();
  assert.equal(audio.started.at(-1).toFixed(2), '5.08');
  // What would trail the picture is dropped.
  for (let i = 0; i < 100; i++) decoder.play();
  assert.ok(audio.started.at(-1) <= 5.4);
});

test('mute, deafen and a browser that holds sound back', async () => {
  audio.blocked = true;
  const { ui, $, state, watch } = open();
  watch();
  ui.onSound(sound(1));
  assert.equal(audio.decoders.length, 0);
  assert.equal($('btn-share-sound').textContent, 'Turn sound on');
  audio.blocked = false;
  $('btn-share-sound').onclick();
  assert.equal($('btn-share-sound').textContent, 'Mute');
  ui.onSound(sound(2));
  $('btn-share-sound').onclick();
  ui.onSound(sound(3));
  assert.equal($('btn-share-sound').textContent, 'Unmute');
  $('btn-share-sound').onclick();
  state.voice.selfDeafened = true;
  ui.onSound(sound(4));
  state.voice.selfDeafened = false;
  ui.onSound(sound(5));
  assert.equal(audio.decoders[0].chunks.length, 2);
  $('btn-close-video').onclick();
  assert.equal(audio.contexts[0].state, 'closed');
  assert.ok($('btn-share-sound').hidden);
});

test('a silent share opens no sound until packets come', () => {
  const { ui, $, watch } = open({ ...SHARE, has_audio: false });
  watch();
  assert.equal(audio.contexts.length, 0);
  assert.ok($('btn-share-sound').hidden);
  ui.onSound(sound(1));
  assert.equal(audio.contexts.length, 1);
});
