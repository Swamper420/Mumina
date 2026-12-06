/**
 * Binary `mumvid://` pull protocol parser (mirrors `VideoPull::to_bytes` in
 * `mumina-client-core/src/video/sink.rs` and `VideoFrame::encode` in `mumina-protocol`).
 *
 * All integers are big-endian.
 * - empty:   `[0]`
 * - encoded: `[1, 0, count:u16]` + `count` wire `VideoFrame`s (23-byte header + payload)
 * - decoded: `[2, fmt, w:u16, h:u16, 0:u16, counter:u64, seq:u32, ts:u32]` + pixels
 * - gone:    `[3]`
 */

import type { VideoCodec } from "../types";

export const VIDEO_FRAME_HEADER_LEN = 23;
const FLAG_KEYFRAME = 1;

export interface WireVideoFrame {
  codec: VideoCodec;
  keyframe: boolean;
  senderId: number;
  seq: number;
  width: number;
  height: number;
  timestampMs: number;
  payload: Uint8Array<ArrayBuffer>;
}

export interface DecodedPictureView {
  format: "i420" | "rgba";
  width: number;
  height: number;
  counter: number;
  seq: number;
  timestampMs: number;
  pixels: Uint8Array<ArrayBuffer>;
}

export type PullResult =
  | { kind: "empty" }
  | { kind: "gone" }
  | { kind: "encoded"; frames: WireVideoFrame[] }
  | { kind: "decoded"; picture: DecodedPictureView };

function codecFromByte(b: number): VideoCodec | null {
  switch (b) {
    case 1:
      return "jpeg";
    case 2:
      return "jpeg_tiles";
    case 3:
      return "h264";
    default:
      return null;
  }
}

export function parsePullBody(buf: ArrayBuffer): PullResult {
  const view = new DataView(buf);
  if (buf.byteLength < 1) return { kind: "empty" };
  const kind = view.getUint8(0);
  if (kind === 3) return { kind: "gone" };
  if (kind === 1 && buf.byteLength >= 4) {
    const count = view.getUint16(2);
    const frames: WireVideoFrame[] = [];
    let off = 4;
    for (let i = 0; i < count; i += 1) {
      if (off + VIDEO_FRAME_HEADER_LEN > buf.byteLength) break;
      const codec = codecFromByte(view.getUint8(off + 1));
      const flags = view.getUint8(off + 2);
      const senderId = view.getUint16(off + 5);
      const seq = view.getUint32(off + 7);
      const width = view.getUint16(off + 11);
      const height = view.getUint16(off + 13);
      const timestampMs = view.getUint32(off + 15);
      const len = view.getUint32(off + 19);
      const start = off + VIDEO_FRAME_HEADER_LEN;
      if (start + len > buf.byteLength) break;
      off = start + len;
      if (codec === null) continue;
      frames.push({
        codec,
        keyframe: (flags & FLAG_KEYFRAME) !== 0,
        senderId,
        seq,
        width,
        height,
        timestampMs,
        payload: new Uint8Array(buf, start, len),
      });
    }
    return { kind: "encoded", frames };
  }
  if (kind === 2 && buf.byteLength >= 24) {
    const format = view.getUint8(1) === 1 ? "rgba" : "i420";
    const width = view.getUint16(2);
    const height = view.getUint16(4);
    const counter = Number(view.getBigUint64(8));
    const seq = view.getUint32(16);
    const timestampMs = view.getUint32(20);
    const expected =
      format === "rgba" ? width * height * 4 : (width * height * 3) / 2;
    if (buf.byteLength - 24 < expected) return { kind: "empty" };
    return {
      kind: "decoded",
      picture: {
        format,
        width,
        height,
        counter,
        seq,
        timestampMs,
        pixels: new Uint8Array(buf, 24, expected),
      },
    };
  }
  return { kind: "empty" };
}

export interface JpegTile {
  x: number;
  y: number;
  width: number;
  height: number;
  jpeg: Uint8Array<ArrayBuffer>;
}

/** Unpack a `VideoCodec::JpegTiles` payload (`count:u16` + `x,y,w,h:u16, len:u32, jpeg`). */
export function parseJpegTiles(payload: Uint8Array<ArrayBuffer>): JpegTile[] {
  const view = new DataView(payload.buffer, payload.byteOffset, payload.byteLength);
  if (payload.byteLength < 2) return [];
  const count = view.getUint16(0);
  const tiles: JpegTile[] = [];
  let off = 2;
  for (let i = 0; i < count; i += 1) {
    if (off + 12 > payload.byteLength) break;
    const x = view.getUint16(off);
    const y = view.getUint16(off + 2);
    const width = view.getUint16(off + 4);
    const height = view.getUint16(off + 6);
    const len = view.getUint32(off + 8);
    off += 12;
    if (off + len > payload.byteLength) break;
    tiles.push({ x, y, width, height, jpeg: payload.subarray(off, off + len) });
    off += len;
  }
  return tiles;
}

function nalUnits(au: Uint8Array): Uint8Array[] {
  const units: Uint8Array[] = [];
  let start = -1;
  let i = 0;
  while (i + 2 < au.length) {
    if (au[i] === 0 && au[i + 1] === 0 && au[i + 2] === 1) {
      if (start >= 0) {
        let end = i;
        if (end > start && au[end - 1] === 0) end -= 1;
        units.push(au.subarray(start, end));
      }
      i += 3;
      start = i;
    } else {
      i += 1;
    }
  }
  if (start >= 0 && start < au.length) units.push(au.subarray(start));
  return units;
}

/** `avc1.PPCCLL` codec string from the SPS of an Annex-B access unit, if one is present. */
export function avcCodecString(au: Uint8Array): string | null {
  for (const nal of nalUnits(au)) {
    if (nal.length >= 4 && (nal[0] & 0x1f) === 7) {
      const hex = (b: number) => b.toString(16).padStart(2, "0");
      return `avc1.${hex(nal[1])}${hex(nal[2])}${hex(nal[3])}`;
    }
  }
  return null;
}

/** Build the long-poll URL for one presenter's stream. */
export function pullUrl(
  base: string,
  presenter: number,
  params: {
    mode: "encoded" | "decoded";
    format?: "i420" | "rgba";
    maxWidth?: number;
    maxHeight?: number;
    after?: number;
    timeoutMs?: number;
  }
): string {
  const q = new URLSearchParams();
  q.set("presenter", String(presenter));
  q.set("mode", params.mode);
  if (params.format) q.set("format", params.format);
  if (params.maxWidth) q.set("maxw", String(Math.round(params.maxWidth)));
  if (params.maxHeight) q.set("maxh", String(Math.round(params.maxHeight)));
  if (params.after !== undefined) q.set("after", String(params.after));
  q.set("timeout", String(params.timeoutMs ?? 1000));
  return `${base}?${q.toString()}`;
}
