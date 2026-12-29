// Plays the sound of a watched screen share: Opus packets through WebCodecs into Web Audio.

/** Sound held back at the start and after a gap, against jitter. */
const CUSHION_SEC = 0.08;
/** Sound further ahead than this is dropped, so that it cannot trail the picture. */
const MAX_AHEAD_SEC = 0.4;

export class ShareSound {
  /** `isDeafened()` is asked per packet. `onChange()` follows changes of `state`. */
  constructor(wasm, { isDeafened, onChange } = {}) {
    this.wasm = wasm;
    this.isDeafened = isDeafened;
    this.onChange = onChange;
    this.muted = false;
    this.share = null;
    this.unsupported = false;
    this.ctx = null;
    this.decoder = null;
  }

  /** `none`, `unsupported`, `on`, `muted`, or `blocked` until the user touches a button. */
  get state() {
    if (this.unsupported) return 'unsupported';
    if (!this.ctx) return 'none';
    if (this.muted) return 'muted';
    return this.ctx.state === 'running' ? 'on' : 'blocked';
  }

  /** Call this from a click: browsers only let sound start there. */
  watch({ session_id, generation, has_audio }) {
    this.stop();
    if (typeof globalThis.AudioDecoder !== 'function') {
      this.unsupported = !!has_audio;
      this.onChange?.();
      return;
    }
    this.share = { sender: session_id, generation, lastSeq: null, channels: 0, nextAt: 0 };
    if (has_audio) this._openContext();
  }

  stop() {
    this.share = null;
    this.unsupported = false;
    this._closeDecoder();
    this.ctx?.close().catch(() => {});
    this.ctx = null;
    this.onChange?.();
  }

  /** The sound button: start what the browser held back, or mute and unmute. */
  toggle() {
    if (!this.ctx) return;
    if (this.state === 'blocked') this.ctx.resume().catch(() => {});
    else this.muted = !this.muted;
    this.onChange?.();
  }

  onPacket(raw) {
    const share = this.share;
    if (!share) return;
    let hdr;
    try {
      hdr = JSON.parse(this.wasm.decode_video_frame_header(raw));
    } catch (error) {
      console.warn('Unreadable share sound packet:', error);
      return;
    }
    if (hdr.sender_id !== share.sender || hdr.generation !== share.generation) return;
    if (share.lastSeq !== null && ((hdr.seq - share.lastSeq) | 0) <= 0) return;
    share.lastSeq = hdr.seq;
    if (!this.ctx) this._openContext();
    if (this.state !== 'on' || this.isDeafened?.()) return;

    // Sound packets carry their channel count in the width.
    if (this.decoder?.state !== 'configured' || share.channels !== hdr.width) {
      this._openDecoder(hdr.width);
    }
    try {
      this.decoder.decode(new EncodedAudioChunk({
        type: 'key',
        timestamp: hdr.timestamp_us,
        data: raw.subarray(hdr.header_len, hdr.header_len + hdr.payload_len),
      }));
    } catch (error) {
      console.warn('Share sound:', error);
    }
  }

  _openContext() {
    const ctx = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' });
    this.ctx = ctx;
    ctx.onstatechange = () => ctx === this.ctx && this.onChange?.();
    ctx.resume().catch(() => {});
    this.onChange?.();
  }

  _openDecoder(channels) {
    this._closeDecoder();
    this.share.channels = channels;
    const decoder = new AudioDecoder({
      output: (data) => {
        if (decoder === this.decoder) this._play(data);
        data.close();
      },
      // The next packet opens a new one.
      error: (error) => console.warn('Share sound:', error),
    });
    this.decoder = decoder;
    decoder.configure({ codec: 'opus', sampleRate: 48000, numberOfChannels: channels });
  }

  _play(data) {
    const { ctx, share } = this;
    if (share.nextAt <= ctx.currentTime) share.nextAt = ctx.currentTime + CUSHION_SEC;
    if (share.nextAt > ctx.currentTime + MAX_AHEAD_SEC) return;
    const buffer = ctx.createBuffer(data.numberOfChannels, data.numberOfFrames, data.sampleRate);
    for (let i = 0; i < data.numberOfChannels; i++) {
      data.copyTo(buffer.getChannelData(i), { planeIndex: i, format: 'f32-planar' });
    }
    const source = ctx.createBufferSource();
    source.buffer = buffer;
    source.connect(ctx.destination);
    source.start(share.nextAt);
    share.nextAt += buffer.duration;
  }

  _closeDecoder() {
    const decoder = this.decoder;
    this.decoder = null;
    if (decoder && decoder.state !== 'closed') decoder.close();
  }
}
