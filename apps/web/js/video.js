// Watch-only Screen-Share renderer (WebCodecs H.264 VideoDecoder + JpegTiles canvas fallback)
// and Watch-Party synchronized HTML5 <video> player backed by HTTP Range `/api/media/{id}`.

const CODEC_JPEG_TILES = 1;
const CODEC_H264 = 2;
const FLAG_KEYFRAME = 1;

export class VideoViewer {
  constructor(wasm, canvasEl, partyVideoEl) {
    this.wasm = wasm;
    this.canvas = canvasEl;
    this.ctx = canvasEl.getContext('2d');
    this.partyVideo = partyVideoEl;
    this.decoder = null;
    this.waitingForKey = true;
  }

  resetScreen() {
    if (this.decoder) {
      try { this.decoder.close(); } catch {}
      this.decoder = null;
    }
    this.waitingForKey = true;
    this.ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
  }

  onVideoFrame(raw) {
    try {
      const hdr = JSON.parse(this.wasm.decode_video_frame_header(raw));
      const payload = raw.subarray(hdr.header_len, hdr.header_len + hdr.payload_len);
      if (this.canvas.width !== hdr.width || this.canvas.height !== hdr.height) {
        this.canvas.width = hdr.width;
        this.canvas.height = hdr.height;
      }

      if (hdr.codec === CODEC_JPEG_TILES) {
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

    if (!this.decoder) {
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
        codec: 'avc1.42E01E',
        optimizeForLatency: true,
      });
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

  syncWatchParty(party, mediaToken) {
    if (!party || !party.media_id || !mediaToken) return;
    const src = `/api/media/${encodeURIComponent(party.media_id)}?token=${encodeURIComponent(mediaToken)}`;
    if (this.partyVideo.dataset.mediaId !== party.media_id) {
      this.partyVideo.dataset.mediaId = party.media_id;
      this.partyVideo.src = src;
    }
    const targetSec = (party.position_ms || 0) / 1000;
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
