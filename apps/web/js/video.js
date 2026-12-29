// Watch-only Screen-Share renderer (WebCodecs H.264 VideoDecoder + Jpeg/JpegTiles canvas fallback)
// and Watch-Party synchronized HTML5 <video> player backed by HTTP Range `/api/media/{id}`.

const CODEC_JPEG = 1;
const CODEC_JPEG_TILES = 2;
const CODEC_H264 = 3;
const FLAG_KEYFRAME = 1;

export class VideoViewer {
  constructor(wasm, canvasEl, partyVideoEl) {
    this.wasm = wasm;
    this.canvas = canvasEl;
    this.ctx = canvasEl.getContext('2d');
    this.partyVideo = partyVideoEl;
    this.decoder = null;
    this.configuredProfile = null;
    this.hintedProfile = null;
    this.waitingForKey = true;
  }

  setCodecProfile(profile) {
    this.hintedProfile = profile || null;
  }

  resetScreen() {
    if (this.decoder) {
      try { this.decoder.close(); } catch {}
      this.decoder = null;
    }
    this.configuredProfile = null;
    this.waitingForKey = true;
    this.ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
  }

  onVideoFrame(raw) {
    try {
      const hdr = JSON.parse(this.wasm.decode_video_frame_header(raw));
      const payload = raw.subarray(hdr.header_len, hdr.header_len + hdr.payload_len);
      if (hdr.width > 0 && hdr.height > 0 && (this.canvas.width !== hdr.width || this.canvas.height !== hdr.height)) {
        this.canvas.width = hdr.width;
        this.canvas.height = hdr.height;
      }

      if (hdr.codec === CODEC_JPEG) {
        this._drawFullJpeg(payload);
      } else if (hdr.codec === CODEC_JPEG_TILES) {
        this._drawJpegTiles(payload);
      } else if (hdr.codec === CODEC_H264) {
        this._decodeH264(hdr, payload);
      }
    } catch {}
  }

  _decodeH264(hdr, payload) {
    if (typeof globalThis.VideoDecoder !== 'function') return;
    const isKey = (hdr.flags & FLAG_KEYFRAME) !== 0;
    if (this.waitingForKey && !isKey) return;
    this.waitingForKey = false;

    const spsProfile = isKey ? extractAvc1ProfileFromAnnexB(payload) : null;
    const targetProfile = spsProfile || this.hintedProfile || 'avc1.42E01E';

    if (!this.decoder || (spsProfile && this.configuredProfile !== spsProfile)) {
      if (this.decoder) {
        try { this.decoder.close(); } catch {}
      }
      this.decoder = new VideoDecoder({
        output: (frame) => {
          this.ctx.drawImage(frame, 0, 0, this.canvas.width, this.canvas.height);
          frame.close();
        },
        error: () => {
          this.waitingForKey = true;
        },
      });
      this.decoder.configure({
        codec: targetProfile,
        optimizeForLatency: true,
      });
      this.configuredProfile = targetProfile;
    }

    if (this.decoder.state === 'configured') {
      this.decoder.decode(
        new EncodedVideoChunk({
          type: isKey ? 'key' : 'delta',
          timestamp: hdr.timestamp_ms * 1000,
          data: payload,
        }),
      );
    }
  }

  _drawFullJpeg(payload) {
    const blob = new Blob([payload], { type: 'image/jpeg' });
    createImageBitmap(blob)
      .then((bmp) => {
        this.ctx.drawImage(bmp, 0, 0, this.canvas.width, this.canvas.height);
        bmp.close();
      })
      .catch(() => {});
  }

  _drawJpegTiles(payload) {
    // JpegTiles wire format: [u16 tile_count LE] then each tile: [u16 x, u16 y, u16 w, u16 h, u32 len, jpeg...]
    if (payload.length < 2) return;
    const dv = new DataView(payload.buffer, payload.byteOffset, payload.byteLength);
    const count = dv.getUint16(0, true);
    let pos = 2;
    for (let i = 0; i < count && pos + 10 <= payload.length; i++) {
      const x = dv.getUint16(pos, true);
      const y = dv.getUint16(pos + 2, true);
      const w = dv.getUint16(pos + 4, true);
      const h = dv.getUint16(pos + 6, true);
      const len = dv.getUint32(pos + 8, true);
      pos += 12;
      if (pos + len > payload.length) break;
      const blob = new Blob([payload.subarray(pos, pos + len)], { type: 'image/jpeg' });
      pos += len;
      createImageBitmap(blob)
        .then((bmp) => {
          this.ctx.drawImage(bmp, x, y, w, h);
          bmp.close();
        })
        .catch(() => {});
    }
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

/** Parse `avc1.PPCCLL` from the first H.264 SPS NAL unit (type 7) in an Annex-B access unit. */
function extractAvc1ProfileFromAnnexB(buf) {
  for (let i = 0; i + 6 < buf.length; i++) {
    let scLen = 0;
    if (buf[i] === 0 && buf[i + 1] === 0 && buf[i + 2] === 1) scLen = 3;
    else if (buf[i] === 0 && buf[i + 1] === 0 && buf[i + 2] === 0 && buf[i + 3] === 1) scLen = 4;
    if (!scLen) continue;
    const nalStart = i + scLen;
    if (nalStart + 3 < buf.length && (buf[nalStart] & 0x1f) === 7) {
      const p = buf[nalStart + 1].toString(16).padStart(2, '0').toUpperCase();
      const c = buf[nalStart + 2].toString(16).padStart(2, '0').toUpperCase();
      const l = buf[nalStart + 3].toString(16).padStart(2, '0').toUpperCase();
      return `avc1.${p}${c}${l}`;
    }
  }
  return null;
}
