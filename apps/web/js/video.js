// Screen-share viewer (H.264 through WebCodecs onto a canvas) and the synchronized watch-party
// <video> player backed by HTTP Range requests to `/api/media/{id}`.

const CODEC_H264 = 3;
const FLAG_KEYFRAME = 1;
/** Pictures the decoder may be behind before the viewer starts over at a keyframe. */
const MAX_DECODE_QUEUE = 45;
/** So many fresh starts in this time, and the device cannot play the share. */
const MAX_RESTARTS = 5;
const RESTART_WINDOW_MS = 30_000;
const KEYFRAME_REQUEST_MS = 1000;

const NO_WEBCODECS =
  'This browser cannot show screen shares: it has no H.264 decoder for web pages (WebCodecs). ' +
  'A current Safari, Chrome, Edge or Firefox can, over HTTPS.';
const TOO_SLOW = 'This device or its connection cannot keep up with the screen share.';
const BROKEN = 'This browser failed to decode the screen share.';

const unsupported = (codec) =>
  `This browser cannot decode the format of this screen share (${codec}). Try another browser or the Mumina app.`;

export class VideoViewer {
  /**
   * `requestKeyframe()` and `resync()` talk to the server. `onPicture()` follows the first picture
   * of a share, `onProblem(message)` means that watching ended and only another try can help.
   */
  constructor(wasm, canvasEl, partyVideoEl, { requestKeyframe, resync, onPicture, onProblem } = {}) {
    this.wasm = wasm;
    this.canvas = canvasEl;
    this.ctx = canvasEl.getContext('2d');
    this.partyVideo = partyVideoEl;
    this.requestKeyframe = requestKeyframe;
    this.resync = resync;
    this.onPicture = onPicture;
    this.onProblem = onProblem;
    this.decoder = null;
    this.share = null;
    this.askTimer = null;
  }

  /** Show this share from its next keyframe on. */
  watch({ session_id, generation }) {
    this.resetScreen();
    if (typeof globalThis.VideoDecoder !== 'function') {
      this.onProblem?.(NO_WEBCODECS);
      return false;
    }
    this.share = {
      sender: session_id,
      generation,
      waitingForKey: true,
      lastSeq: null,
      format: '', // what the decoder is configured for
      codec: '',
      shown: false,
      restarts: [],
      askedAt: -Infinity,
    };
    return true;
  }

  resetScreen() {
    this.share = null;
    clearTimeout(this.askTimer);
    this.askTimer = null;
    this._closeDecoder();
    this.ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
  }

  onVideoFrame(raw) {
    const share = this.share;
    if (!share) return;
    let hdr;
    try {
      hdr = JSON.parse(this.wasm.decode_video_frame_header(raw));
    } catch (error) {
      console.warn('Unreadable screen share frame:', error);
      return;
    }
    // Leftovers of another share.
    if (hdr.codec !== CODEC_H264 || hdr.sender_id !== share.sender || hdr.generation !== share.generation) return;
    // Leftovers of the stream before a restart. Sequence numbers wrap at 32 bits.
    const step = share.lastSeq === null ? 1 : (hdr.seq - share.lastSeq) | 0;
    if (step <= 0) return;

    const isKey = (hdr.flags & FLAG_KEYFRAME) !== 0;
    if (!isKey) {
      if (step !== 1) share.waitingForKey = true;
      if (share.waitingForKey) return this._askForKeyframe();
    }
    share.lastSeq = hdr.seq;
    const payload = raw.subarray(hdr.header_len, hdr.header_len + hdr.payload_len);
    if (isKey && !this._prepareDecoder(hdr, payload)) return this._askForKeyframe();
    share.waitingForKey = false;

    if (this.decoder.decodeQueueSize > MAX_DECODE_QUEUE) {
      if (this._startOver(TOO_SLOW)) this.resync?.();
      return;
    }
    try {
      this.decoder.decode(
        new EncodedVideoChunk({ type: isKey ? 'key' : 'delta', timestamp: hdr.timestamp_us, data: payload }),
      );
    } catch (error) {
      this._decoderFailed(error);
    }
  }

  /** A keyframe carries its parameter sets. The decoder follows them, whatever was announced. */
  _prepareDecoder(hdr, payload) {
    const share = this.share;
    const codec = avc1CodecFromAnnexB(payload) || share.codec;
    if (!codec) return false;
    const format = `${codec} ${hdr.width}x${hdr.height} ${hdr.format_rev}`;
    if (this.decoder?.state === 'configured' && share.format === format) return true;

    this._closeDecoder();
    share.codec = codec;
    share.format = format;
    const decoder = new VideoDecoder({
      output: (frame) => {
        if (decoder === this.decoder) this._show(frame);
        frame.close();
      },
      error: (error) => {
        if (decoder === this.decoder) this._decoderFailed(error);
      },
    });
    this.decoder = decoder;
    try {
      // Without a `description` the chunks are Annex B, as they come from the presenter.
      decoder.configure({ codec, codedWidth: hdr.width, codedHeight: hdr.height, optimizeForLatency: true });
    } catch (error) {
      this._giveUp(unsupported(codec), error);
      return false;
    }
    return true;
  }

  _show(frame) {
    const { displayWidth: width, displayHeight: height } = frame;
    // Setting the size clears the canvas, even when it stays the same.
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = width;
      this.canvas.height = height;
    }
    this.ctx.drawImage(frame, 0, 0, width, height);
    if (!this.share.shown) {
      this.share.shown = true;
      this.onPicture?.();
    }
  }

  _decoderFailed(error) {
    if (error?.name === 'NotSupportedError') {
      this._giveUp(unsupported(this.share.codec), error);
    } else if (this._startOver(BROKEN, error)) {
      this._askForKeyframe();
    }
  }

  /** Drop the decoder and wait for a keyframe. `false` when that happened too often. */
  _startOver(reason, error) {
    const share = this.share;
    const now = performance.now();
    share.restarts = [...share.restarts.filter((at) => now - at < RESTART_WINDOW_MS), now];
    if (share.restarts.length > MAX_RESTARTS) {
      this._giveUp(reason, error);
      return false;
    }
    this._closeDecoder();
    share.waitingForKey = true;
    return true;
  }

  _giveUp(message, error) {
    console.warn(message, error ?? '');
    this.resetScreen();
    this.onProblem?.(message);
  }

  _askForKeyframe() {
    const now = performance.now();
    if (!this.share || this.askTimer) return;
    const early = this.share.askedAt + KEYFRAME_REQUEST_MS - now;
    if (early > 0) {
      // A still screen sends nothing that would remind us.
      this.askTimer = setTimeout(() => {
        this.askTimer = null;
        if (this.share?.waitingForKey) this._askForKeyframe();
      }, early);
      return;
    }
    this.share.askedAt = now;
    this.requestKeyframe?.();
  }

  _closeDecoder() {
    const decoder = this.decoder;
    this.decoder = null;
    // An error has closed it already.
    if (decoder && decoder.state !== 'closed') decoder.close();
  }

  /** Forget the loaded media. Its URL carries a token that ends with the session. */
  resetParty() {
    this.partyVideo.pause();
    this.partyVideo.removeAttribute('src');
    delete this.partyVideo.dataset.mediaId;
    this.partyVideo.load();
  }

  /** `receivedAt` is the `performance.now()` at which `party` arrived. */
  syncWatchParty(party, mediaToken, receivedAt = performance.now()) {
    const mediaId = party?.media?.media_id;
    if (!mediaId || !mediaToken) return;
    const src = `/api/media/${encodeURIComponent(mediaId)}?token=${encodeURIComponent(mediaToken)}`;
    if (this.partyVideo.dataset.mediaId !== mediaId) {
      this.partyVideo.dataset.mediaId = mediaId;
      this.partyVideo.src = src;
    }
    const elapsed = party.playing ? performance.now() - receivedAt : 0;
    const targetSec = ((party.position_ms || 0) + elapsed) / 1000;
    if (Math.abs(this.partyVideo.currentTime - targetSec) > 1.2) {
      this.partyVideo.currentTime = targetSec;
    }
    if (party.playing && this.partyVideo.paused) {
      this.partyVideo.play().catch(() => {});
    } else if (!party.playing && !this.partyVideo.paused) {
      this.partyVideo.pause();
    }
  }
}

/** `avc1.PPCCLL` from the first sequence parameter set in an Annex B access unit. */
export function avc1CodecFromAnnexB(buf) {
  for (let i = 0; i + 6 < buf.length; i++) {
    // A four byte start code ends with a three byte one.
    if (buf[i] !== 0 || buf[i + 1] !== 0 || buf[i + 2] !== 1 || (buf[i + 3] & 0x1f) !== 7) continue;
    const hex = [...buf.subarray(i + 4, i + 7)].map((byte) => byte.toString(16).padStart(2, '0'));
    return `avc1.${hex.join('')}`;
  }
  return null;
}
