// Dual transport client: HTTP/3 WebTransport (primary on Safari 26.4+ / Chromium / Firefox)
// with seamless fallback to WebSocket binary stream + voice datagram multiplexing (`wss://.../ws`).

export const STREAM_KIND = {
  Control: 0x01,
  Chat: 0x02,
  Files: 0x05,
  MediaThumbnail: 0x06,
  MediaUploadChunked: 0x07,
  MediaDownloadChunked: 0x08,
  VideoTrack: 0x10,
  ShareAudio: 0x13,
  BotPanel: 0x0a,
};

const TAG_VOICE = 0x01;
const TAG_STREAM_OPEN = 0x02;
const TAG_STREAM_DATA = 0x03;
const TAG_STREAM_CLOSE = 0x04;
const TAG_VIDEO_FRAME = 0x05;
const TAG_MEDIA_TOKEN = 0x06;
const TAG_CERT_FINGERPRINT = 0x07;
const TAG_SHARE_AUDIO = 0x08;
const WT_UNI_TAG_MEDIA_TOKEN = 0xfe;

/**
 * Cuts arbitrary byte chunks into frames. A frame header ends with the payload length (u32 BE).
 * By default that length is the whole header, as for CBOR frames, and only the payload is passed on.
 */
export class FrameReader {
  constructor(onPayload, { headerLen = 4, maxLen = 1024 * 1024, keepHeader = false } = {}) {
    this.onPayload = onPayload;
    this.maxLen = maxLen;
    this.keepHeader = keepHeader;
    this.header = new Uint8Array(headerLen);
    this.buf = this.header;
    this.used = 0;
  }

  push(chunk) {
    let offset = 0;
    while (offset < chunk.length) {
      const count = Math.min(chunk.length - offset, this.buf.length - this.used);
      this.buf.set(chunk.subarray(offset, offset + count), this.used);
      offset += count;
      this.used += count;
      if (this.used < this.buf.length) return;
      this.used = 0;
      if (this.buf === this.header) {
        const len = new DataView(this.header.buffer).getUint32(this.header.length - 4);
        if (!len || len > this.maxLen) throw new Error('Invalid frame size');
        const kept = this.keepHeader ? this.header.length : 0;
        this.buf = new Uint8Array(kept + len);
        this.buf.set(this.header.subarray(0, kept));
        this.used = kept;
      } else {
        const payload = this.buf;
        this.buf = this.header;
        this.onPayload(payload);
      }
    }
  }
}

/** Whole screen-share pictures or sound packets, header included (`VideoFrameHeader` in mumina-protocol). */
export function videoFrameReader(onFrame) {
  return new FrameReader(onFrame, { headerLen: 33, maxLen: 4 * 1024 * 1024, keepHeader: true });
}

/**
 * Actionable error when server and web bundle speak different wire protocol versions,
 * or null when they match.
 */
export function protocolMismatchMessage(serverVersion, clientVersion) {
  if (serverVersion == null || clientVersion == null || serverVersion === clientVersion) {
    return null;
  }
  return `Protocol version mismatch (server v${serverVersion}, web app v${clientVersion}). Reload the page to update.`;
}

export class MuminaTransport {
  constructor({ onVoice, onVideo, onShareAudio, onMediaToken, onClose }) {
    this.onVoice = onVoice;
    this.onVideo = onVideo;
    this.onShareAudio = onShareAudio;
    this.onMediaToken = onMediaToken;
    this.onClose = onClose;
    this.mode = 'offline';
    this.certSha256 = null;
    this.ws = null;
    this.wt = null;
    this.wtDgramWriter = null;
    this.nextStreamId = 1;
    this.wsStreams = new Map(); // id -> { onData, onClose }
  }

  async connect(serverInfo) {
    this.certSha256 = hexToBytes(serverInfo.cert_sha256);

    // Primary: HTTP/3 WebTransport when supported by browser and server.
    if (
      serverInfo.webtransport &&
      typeof globalThis.WebTransport === 'function' &&
      location.protocol === 'https:'
    ) {
      try {
        const wt = new WebTransport(`https://${location.host}/wt`);
        await wt.ready;
        this.wt = wt;
        this.mode = 'WebTransport';
        this.wtDgramWriter = wt.datagrams.writable.getWriter();
        this._pumpWtDatagrams(wt);
        this._pumpWtUniStreams(wt);
        wt.closed.then(() => this.onClose?.('WebTransport closed')).catch(() => this.onClose?.('WebTransport lost'));
        return;
      } catch (err) {
        console.warn('WebTransport unavailable, falling back to WebSocket:', err);
      }
    }

    // Fallback: WebSocket binary multiplexer.
    const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
    const ws = new WebSocket(`${proto}//${location.host}/ws`);
    ws.binaryType = 'arraybuffer';
    await new Promise((resolve, reject) => {
      ws.onopen = () => resolve();
      ws.onerror = () => reject(new Error('WebSocket connection failed'));
    });
    this.ws = ws;
    this.mode = 'WebSocket';
    ws.onmessage = (ev) => this._handleWsMessage(new Uint8Array(ev.data));
    ws.onclose = () => this.onClose?.('WebSocket closed');
  }

  async openStream(kind, onData, onEnd) {
    if (this.wt) {
      const bi = await this.wt.createBidirectionalStream();
      const writer = bi.writable.getWriter();
      await writer.write(new Uint8Array([kind]));
      const reader = bi.readable.getReader();
      (async () => {
        try {
          while (true) {
            const { value, done } = await reader.read();
            if (done) break;
            if (value) onData(value);
          }
        } catch (error) {
          onEnd?.(error);
          return;
        }
        onEnd?.();
      })();
      return {
        send: (bytes) => writer.write(bytes),
        close: () => writer.close().catch(() => {}),
      };
    }

    if (this.ws?.readyState !== WebSocket.OPEN) throw new Error('Connection closed');
    const id = this.nextStreamId++;
    this.wsStreams.set(id, { onData, onEnd });
    const open = new Uint8Array(6);
    open[0] = TAG_STREAM_OPEN;
    new DataView(open.buffer).setUint32(1, id, false);
    open[5] = kind;
    this.ws.send(open);

    return {
      send: async (bytes) => {
        if (this.ws?.readyState !== WebSocket.OPEN || !this.wsStreams.has(id)) {
          throw new Error('Stream closed');
        }
        const msg = new Uint8Array(5 + bytes.length);
        msg[0] = TAG_STREAM_DATA;
        new DataView(msg.buffer).setUint32(1, id, false);
        msg.set(bytes, 5);
        this.ws.send(msg);
      },
      close: async () => {
        if (!this.ws || this.ws.readyState !== WebSocket.OPEN) return;
        const msg = new Uint8Array(5);
        msg[0] = TAG_STREAM_CLOSE;
        new DataView(msg.buffer).setUint32(1, id, false);
        this.ws.send(msg);
        this.wsStreams.delete(id);
      },
    };
  }

  sendVoiceDatagram(bytes) {
    if (this.wt && this.wtDgramWriter) {
      this.wtDgramWriter.write(bytes).catch(() => {});
      return;
    }
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      // Backpressure guard: drop outbound voice if browser WS buffer > 16 KiB.
      if (this.ws.bufferedAmount > 16384) return;
      const msg = new Uint8Array(1 + bytes.length);
      msg[0] = TAG_VOICE;
      msg.set(bytes, 1);
      this.ws.send(msg);
    }
  }

  close() {
    if (this.wt) {
      try { this.wt.close(); } catch {}
      this.wt = null;
    }
    if (this.ws) {
      try { this.ws.close(); } catch {}
      this.ws = null;
    }
    this.wsStreams.clear();
    this.mode = 'offline';
  }

  _handleWsMessage(data) {
    if (!data.length) return;
    const tag = data[0];
    if (tag === TAG_VOICE) {
      this.onVoice?.(data.subarray(1));
    } else if (tag === TAG_STREAM_DATA && data.length >= 5) {
      const id = new DataView(data.buffer, data.byteOffset, 5).getUint32(1, false);
      const stream = this.wsStreams.get(id);
      try {
        stream?.onData(data.subarray(5));
      } catch (error) {
        this.wsStreams.delete(id);
        stream?.onEnd?.(error);
      }
    } else if (tag === TAG_STREAM_CLOSE && data.length >= 5) {
      const id = new DataView(data.buffer, data.byteOffset, 5).getUint32(1, false);
      const s = this.wsStreams.get(id);
      this.wsStreams.delete(id);
      s?.onEnd?.();
    } else if (tag === TAG_VIDEO_FRAME) {
      this.onVideo?.(data.subarray(1));
    } else if (tag === TAG_SHARE_AUDIO) {
      this.onShareAudio?.(data.subarray(1));
    } else if (tag === TAG_MEDIA_TOKEN) {
      const token = new TextDecoder().decode(data.subarray(1));
      this.onMediaToken?.(token);
    } else if (tag === TAG_CERT_FINGERPRINT && data.length === 33) {
      this.certSha256 = data.slice(1, 33);
    }
  }

  async _pumpWtDatagrams(wt) {
    const reader = wt.datagrams.readable.getReader();
    try {
      while (true) {
        const { value, done } = await reader.read();
        if (done) break;
        if (value) this.onVoice?.(value);
      }
    } catch {}
  }

  async _pumpWtUniStreams(wt) {
    const reader = wt.incomingUnidirectionalStreams.getReader();
    try {
      while (true) {
        const { value: stream, done } = await reader.read();
        if (done) break;
        this._readWtUni(stream);
      }
    } catch {}
  }

  async _readWtUni(stream) {
    const r = stream.getReader();
    let tag = null;
    const chunks = [];
    const frames = videoFrameReader((frame) => {
      if (tag === STREAM_KIND.ShareAudio) this.onShareAudio?.(frame);
      else this.onVideo?.(frame);
    });
    try {
      while (true) {
        const { value, done } = await r.read();
        if (done) break;
        if (!value || !value.length) continue;
        let offset = 0;
        if (tag === null) {
          tag = value[0];
          offset = 1;
        }
        const slice = offset ? value.subarray(offset) : value;
        if (tag === WT_UNI_TAG_MEDIA_TOKEN) {
          chunks.push(slice);
        } else if (tag === STREAM_KIND.VideoTrack || tag === STREAM_KIND.ShareAudio) {
          frames.push(slice);
        }
      }
      if (tag === WT_UNI_TAG_MEDIA_TOKEN) {
        const total = chunks.reduce((a, c) => a + c.length, 0);
        const merged = new Uint8Array(total);
        let pos = 0;
        for (const c of chunks) { merged.set(c, pos); pos += c.length; }
        this.onMediaToken?.(new TextDecoder().decode(merged));
      }
    } catch {
      r.cancel().catch(() => {});
    }
  }
}

function hexToBytes(hex) {
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i++) {
    out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}
