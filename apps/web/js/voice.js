// Browser/iOS voice pipeline: getUserMedia (hardware AEC/NS/AGC) + AudioWorklet + WASM
// WebCaptureDsp & WebJitterMixer + WebCodecs Opus AudioEncoder/AudioDecoder + Screen WakeLock.

const TICK_SAMPLES = 960; // 20 ms at 48 kHz
const MAX_QUEUED_SAMPLES = 6 * TICK_SAMPLES;
// Ticks an incomplete rest is held back for more audio before it is played out.
const FLUSH_TICKS = 3;

/** Decoded audio of one peer, cut into ticks whatever Opus frame duration the peer sends. */
export class PcmQueue {
  constructor() {
    this.chunks = [];
    this.samples = 0;
    this.waited = 0;
  }

  push(pcm) {
    if (this.samples + pcm.length > MAX_QUEUED_SAMPLES) return;
    this.chunks.push(pcm);
    this.samples += pcm.length;
  }

  /** One tick of audio, or null if there is not enough yet. */
  take() {
    if (this.samples === 0) return null;
    if (this.samples < TICK_SAMPLES && ++this.waited < FLUSH_TICKS) return null;
    this.waited = 0;
    const out = new Float32Array(TICK_SAMPLES);
    let filled = 0;
    while (filled < TICK_SAMPLES && this.chunks.length > 0) {
      const chunk = this.chunks[0];
      const n = Math.min(chunk.length, TICK_SAMPLES - filled);
      out.set(chunk.subarray(0, n), filled);
      filled += n;
      if (n === chunk.length) this.chunks.shift();
      else this.chunks[0] = chunk.subarray(n);
    }
    this.samples -= filled;
    return out;
  }
}

export class VoiceEngine {
  constructor(wasm, transport, onSpeakingChange, prefs = {}, onQualityReport = null) {
    this.wasm = wasm;
    this.transport = transport;
    this.onSpeakingChange = onSpeakingChange;
    this.onQualityReport = onQualityReport;

    this.ctx = null;
    this.stream = null;
    this.worklet = null;
    this.dsp = new wasm.WebCaptureDsp(-42.0, -48.0, 220);
    this.mixer = new wasm.WebJitterMixer();
    this.redEncoder = typeof wasm.WebVoiceRedEncoder === 'function'
      ? new wasm.WebVoiceRedEncoder()
      : null;
    this.recommendedRedDepth = 1;
    this.qualityTicks = 0;

    this.channelId = null;
    this.selfMuted = !!prefs.selfMuted;
    this.selfDeafened = !!prefs.selfDeafened;
    this.usePtt = !!prefs.usePtt;
    this.pttActive = false;
    this.generation = 1;
    this.captureEpoch = 0;
    this.capturing = false;
    this.pendingLeaves = 0; // own Leave requests the server has not echoed yet
    this.speaking = new Set();
    this.seq = 0;
    this.timestamp = 0;
    this.wakeLock = null;

    this.opusEncoder = null;
    this.opusDecoders = new Map(); // senderId -> { dec, queue }
    this.playTimer = null;
    this.pendingEncodedFlags = [];
  }

  denoiserStatus() {
    return this.dsp.denoiser_status();
  }

  async start(channelId) {
    if (this.channelId !== null) {
      this.move(channelId);
      return true;
    }
    const generation = ++this.generation;

    if (!this.ctx) {
      this.ctx = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' });
      await this.ctx.audioWorklet.addModule('/js/worklet.js');
    }
    if (generation !== this.generation) return false;
    if (this.ctx.state === 'suspended') {
      await this.ctx.resume();
    }

    if (generation !== this.generation) return false;
    if (!this.stream) {
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: {
          echoCancellation: true,
          noiseSuppression: true,
          autoGainControl: true,
          sampleRate: 48000,
          channelCount: 1,
        },
        video: false,
      });
      if (generation !== this.generation) {
        stream.getTracks().forEach((t) => t.stop());
        return false;
      }
      this.stream = stream;
      this.syncCapture();
    }

    if (!this.worklet) {
      const src = this.ctx.createMediaStreamSource(this.stream);
      this.worklet = new AudioWorkletNode(this.ctx, 'mumina-audio-processor', {
        numberOfInputs: 1,
        numberOfOutputs: 1,
        outputChannelCount: [2],
      });
      src.connect(this.worklet);
      this.worklet.connect(this.ctx.destination);
      this.worklet.port.onmessage = ({ data }) => {
        if (data.epoch === this.captureEpoch) this._onCaptureFrame(data.pcm);
      };
    }

    await this._initOpusEncoder(generation);
    if (generation !== this.generation) return false;
    this.move(channelId);
    this._startPlaybackLoop();
    this._acquireWakeLock(this.ctx);
    return true;
  }

  syncCapture() {
    const enabled = this.channelId !== null && !this.selfMuted && !this.selfDeafened &&
      (!this.usePtt || this.pttActive);
    for (const track of this.stream?.getAudioTracks() || []) track.enabled = enabled;
    this.captureEpoch++;
    this.worklet?.port.postMessage({ epoch: this.captureEpoch, enabled, flush: this.selfDeafened });
    const stopped = this.capturing && !enabled && this.channelId !== null;
    this.capturing = enabled;
    if (stopped) this._endTalkspurt();
  }

  /** Close a talkspurt with one silent frame, or listeners conceal the gap as packet loss. */
  _endTalkspurt() {
    const silence = new Float32Array(TICK_SAMPLES);
    if (this.dsp.process_frame(silence, false, true) !== 0) this._encode(silence, 1);
  }

  move(channelId) {
    this.generation++;
    this.seq = 0;
    this.timestamp = 0;
    this.pttActive = false;
    this.channelId = channelId;
    this.qualityTicks = 0;
    this.setRecommendedRedDepth(1);
    this.redEncoder?.reset();
    this.syncCapture();
    this.worklet?.port.postMessage({ flush: true });
    this.resetPlayback();
  }

  setRecommendedRedDepth(depth) {
    const clamped = Math.max(1, Math.min(2, Number(depth) || 1));
    this.recommendedRedDepth = clamped;
    this.redEncoder?.set_red_depth(clamped);
  }

  pollQualityReport(elapsedSecs = 2.0) {
    if (
      this.channelId === null ||
      this.selfDeafened ||
      typeof this.mixer?.take_quality_report !== 'function'
    ) {
      return null;
    }
    const report = this.mixer.take_quality_report(elapsedSecs);
    if (!report || report.length < 2) return null;
    const payload = {
      loss_pct_x10: report[0],
      late_per_min: report[1],
    };
    this.onQualityReport?.(payload);
    return payload;
  }

  resetPlayback() {
    for (const entry of this.opusDecoders.values()) {
      try { entry.dec.close(); } catch {}
    }
    this.opusDecoders.clear();
    this.mixer.free();
    this.mixer = new this.wasm.WebJitterMixer();
    this._updateSpeaking([]);
  }

  removePeer(id) {
    this.mixer.remove_peer(id);
    try { this.opusDecoders.get(id)?.dec.close(); } catch {}
    this.opusDecoders.delete(id);
    this._updateSpeaking(this.mixer.speaking_senders());
  }

  async stop() {
    this.move(null);
    if (this.playTimer) {
      clearInterval(this.playTimer);
      this.playTimer = null;
    }
    if (this.stream) {
      this.stream.getTracks().forEach((t) => t.stop());
      this.stream = null;
    }
    if (this.worklet) {
      this.worklet.port.onmessage = null;
      this.worklet.disconnect();
      this.worklet = null;
    }
    if (this.opusEncoder) {
      try { this.opusEncoder.close(); } catch {}
      this.opusEncoder = null;
    }
    this.pendingEncodedFlags = [];
    this.ctx?.close().catch(() => {});
    this.ctx = null;
    await this._releaseWakeLock();
  }

  setPeerGain(sessionId, gain) {
    this.mixer.set_peer_gain(sessionId, gain);
  }

  setPeerMuted(sessionId, muted) {
    this.mixer.set_peer_muted(sessionId, muted);
  }

  onIncomingDatagram(raw) {
    if (this.selfDeafened || this.channelId === null) return;
    try {
      const hdr = JSON.parse(this.wasm.decode_voice_datagram_header(raw));
      if (hdr.channel_id !== this.channelId) return;
      const opus = raw.subarray(hdr.header_len, hdr.header_len + hdr.payload_len);
      this.mixer.push_packet(
        hdr.sender_id,
        hdr.generation,
        hdr.seq,
        hdr.timestamp,
        hdr.flags,
        opus,
      );
    } catch {}
  }

  async _initOpusEncoder(generation) {
    if (typeof globalThis.AudioEncoder !== 'function') {
      console.warn('WebCodecs AudioEncoder not available in this browser.');
      return;
    }
    const cfg = {
      codec: 'opus',
      sampleRate: 48000,
      numberOfChannels: 1,
      bitrate: 64000,
      opus: { frameDuration: 20000, application: 'voip' },
    };
    const sup = await AudioEncoder.isConfigSupported(cfg).catch(() => ({ supported: false }));
    if (!sup.supported || generation !== this.generation) return;
    const encoder = new AudioEncoder({
      output: (chunk) => {
        if (this.opusEncoder !== encoder) return;
        const frame = this.pendingEncodedFlags.shift();
        if (this.channelId === null || frame?.epoch !== this.captureEpoch) return;
        const opus = new Uint8Array(chunk.byteLength);
        chunk.copyTo(opus);
        const flags = frame.flags;
        const seq = this.seq++;
        const dgram = this.redEncoder
          ? this.redEncoder.encode_datagram(
              this.channelId,
              this.generation,
              seq,
              this.timestamp,
              flags,
              opus,
            )
          : this.wasm.encode_voice_datagram(
              this.channelId,
              this.generation,
              seq,
              this.timestamp,
              flags,
              opus,
            );
        this.timestamp = (this.timestamp + 960) >>> 0;
        this.transport.sendVoiceDatagram(dgram);
      },
      error: (err) => console.warn('Opus AudioEncoder error:', err),
    });
    this.opusEncoder = encoder;
    encoder.configure(cfg);
  }

  _onCaptureFrame(pcm) {
    if (this.channelId === null || this.selfMuted || this.selfDeafened || (this.usePtt && !this.pttActive)) return;
    const flagsMask = this.dsp.process_frame(pcm, this.pttActive, this.usePtt);
    if (flagsMask === 0) return;

    this._encode(pcm, (flagsMask & 2) ? 1 : 0); // VoiceFlags::END_OF_STREAM = 1
  }

  _encode(pcm, wireFlags) {
    if (this.opusEncoder && this.opusEncoder.state === 'configured') {
      const audioData = new AudioData({
        format: 'f32-planar',
        sampleRate: 48000,
        numberOfFrames: pcm.length,
        numberOfChannels: 1,
        timestamp: Math.round(performance.now() * 1000),
        data: pcm,
      });
      this.pendingEncodedFlags.push({ flags: wireFlags, epoch: this.captureEpoch });
      try {
        this.opusEncoder.encode(audioData);
      } catch (err) {
        this.pendingEncodedFlags.pop();
        console.warn('Opus AudioEncoder encode failed:', err);
      } finally {
        audioData.close();
      }
    }
  }

  _updateSpeaking(ids) {
    if (ids.length === this.speaking.size && ids.every((id) => this.speaking.has(id))) return;
    const previous = this.speaking;
    this.speaking = new Set(ids);
    this.onSpeakingChange?.(this.speaking, previous);
  }

  _startPlaybackLoop() {
    if (this.playTimer) clearInterval(this.playTimer);
    this.playTimer = setInterval(() => {
      if (this.channelId === null || this.selfDeafened) return;
      const popped = JSON.parse(this.mixer.pop_tick_json());
      this._updateSpeaking(this.mixer.speaking_senders());

      for (const item of popped) {
        if (item.kind === 'packet' && item.opus_b64) {
          this._decodePeerOpus(item.sender_id, base64ToBytes(item.opus_b64));
        }
      }

      const readyIds = [];
      const chunks = [];
      for (const [sid, entry] of this.opusDecoders.entries()) {
        const pcm = entry.queue.take();
        if (pcm) {
          readyIds.push(sid);
          chunks.push(pcm);
        }
      }
      if (readyIds.length > 0 && this.worklet) {
        const flat = new Float32Array(readyIds.length * TICK_SAMPLES);
        chunks.forEach((c, i) => flat.set(c, i * TICK_SAMPLES));
        const mixed = this.mixer.mix_decoded_frames(new Uint16Array(readyIds), flat, TICK_SAMPLES);
        this.worklet.port.postMessage(mixed);
      }

      if (++this.qualityTicks >= 100) {
        this.qualityTicks = 0;
        this.pollQualityReport(2.0);
      }
    }, 20);
  }

  _decodePeerOpus(senderId, opusBytes) {
    if (typeof globalThis.AudioDecoder !== 'function') return;
    let entry = this.opusDecoders.get(senderId);
    if (!entry || entry.dec.state === 'closed') {
      const queue = entry?.queue ?? new PcmQueue();
      entry = { queue, dec: null };
      entry.dec = new AudioDecoder({
        output: (audioData) => {
          const pcm = new Float32Array(audioData.numberOfFrames);
          audioData.copyTo(pcm, { planeIndex: 0, format: 'f32-planar' });
          audioData.close();
          entry.queue.push(pcm);
        },
        error: () => {},
      });
      entry.dec.configure({ codec: 'opus', sampleRate: 48000, numberOfChannels: 1 });
      this.opusDecoders.set(senderId, entry);
    }
    if (entry.dec.state === 'configured') {
      entry.dec.decode(
        new EncodedAudioChunk({
          type: 'key',
          timestamp: Math.round(performance.now() * 1000),
          data: opusBytes,
        }),
      );
    }
  }

  async _acquireWakeLock(ctx) {
    if ('wakeLock' in navigator) {
      try {
        const lock = await navigator.wakeLock.request('screen');
        if (this.ctx === ctx) this.wakeLock = lock;
        else await lock.release();
      } catch {}
    }
  }

  async _releaseWakeLock() {
    if (this.wakeLock) {
      const lock = this.wakeLock;
      this.wakeLock = null;
      try { await lock.release(); } catch {}
    }
  }
}

function base64ToBytes(b64) {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}
