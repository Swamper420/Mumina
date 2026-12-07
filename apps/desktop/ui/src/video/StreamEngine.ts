/**
 * Per-presenter screen-share playback engine.
 *
 * Long-polls the `mumvid://` protocol and picks a render path:
 * - `webcodecs`: H.264 access units decoded by the webview's `VideoDecoder` (GPU, zero-copy).
 * - `native`:    H.264 decoded by FFmpeg in the client core (VA-API / D3D11VA / CUDA / software),
 *                uploaded as I420 planes and converted to RGB by a WebGL2 shader (RGBA fallback).
 * - `jpeg`:      legacy JPEG / dirty-tile frames drawn with `createImageBitmap`.
 *
 * Decoder errors request a fresh keyframe from the presenter; repeated WebCodecs failures fall
 * back to native decoding (unless the user forced the browser path). No CSS animations: frames are
 * drawn with `requestAnimationFrame` only.
 */

import { requestVideoKeyframe } from "../ipc";
import type { VideoCodec, VideoRenderMode } from "../types";
import {
  avcCodecString,
  parseJpegTiles,
  parsePullBody,
  pullUrl,
  type DecodedPictureView,
  type WireVideoFrame,
} from "./pull";
import { drawRgba, I420GlRenderer } from "./yuvRenderer";

export type RenderPath = "pending" | "webcodecs" | "native" | "jpeg";

export interface PlayerStatus {
  path: RenderPath;
  width: number;
  height: number;
  fps: number;
  /** Human-readable decoder label, e.g. `WebCodecs (prefer-hardware)` or `native I420/WebGL`. */
  decoder: string;
  waitingForKeyframe: boolean;
  ended: boolean;
  error: string | null;
}

export interface StreamEngineOptions {
  baseUrl: string;
  presenter: number;
  container: HTMLElement;
  codecHint: VideoCodec;
  renderMode: VideoRenderMode;
  preferHardware: boolean;
  fit: "fit" | "native";
  onStatus: (status: PlayerStatus) => void;
}

const WEBCODECS_ERROR_LIMIT = 3;
const WEBCODECS_ERROR_WINDOW_MS = 10_000;
const MAX_DECODE_QUEUE = 8;
const PULL_TIMEOUT_MS = 1000;

const supportCache = new Map<string, Promise<boolean>>();

function webCodecsAvailable(): boolean {
  return typeof window !== "undefined" && "VideoDecoder" in window && "EncodedVideoChunk" in window;
}

function decoderConfig(codec: string, preferHardware: boolean): VideoDecoderConfig {
  return {
    codec,
    optimizeForLatency: true,
    hardwareAcceleration: preferHardware ? "prefer-hardware" : "no-preference",
  };
}

async function isWebCodecsSupported(codec: string, preferHardware: boolean): Promise<boolean> {
  if (!webCodecsAvailable()) return false;
  const key = `${codec}|${preferHardware}`;
  let cached = supportCache.get(key);
  if (!cached) {
    cached = VideoDecoder.isConfigSupported(decoderConfig(codec, preferHardware))
      .then((r) => r.supported === true)
      .catch(() => false);
    supportCache.set(key, cached);
  }
  return cached;
}

function sleep(ms: number, signal: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    const t = window.setTimeout(resolve, ms);
    signal.addEventListener(
      "abort",
      () => {
        window.clearTimeout(t);
        resolve();
      },
      { once: true }
    );
  });
}

export class StreamEngine {
  private readonly opts: StreamEngineOptions;
  private readonly abort = new AbortController();
  private canvas: HTMLCanvasElement | null = null;
  private canvasKind: "2d" | "webgl" | null = null;
  private gl: I420GlRenderer | null = null;
  private renderMode: VideoRenderMode;
  private preferHardware: boolean;
  private fit: "fit" | "native";

  private path: RenderPath = "pending";
  private nativeFormat: "i420" | "rgba" = "i420";
  private afterCounter = 0;

  // WebCodecs state
  private decoder: VideoDecoder | null = null;
  private decoderCodec: string | null = null;
  private needKey = true;
  private chunkTs = 0;
  private pendingFrame: VideoFrame | null = null;
  private rafScheduled = false;
  private errorTimes: number[] = [];

  // JPEG state
  private haveJpegBase = false;

  // Stats
  private drawn = 0;
  private statWindowStart = performance.now();
  private status: PlayerStatus = {
    path: "pending",
    width: 0,
    height: 0,
    fps: 0,
    decoder: "starting",
    waitingForKeyframe: true,
    ended: false,
    error: null,
  };
  private statusTimer: number | undefined;

  constructor(opts: StreamEngineOptions) {
    this.opts = opts;
    this.renderMode = opts.renderMode;
    this.preferHardware = opts.preferHardware;
    this.fit = opts.fit;
    if (opts.codecHint === "h264" && opts.renderMode === "native") {
      this.path = "native";
    }
  }

  start(): void {
    this.statusTimer = window.setInterval(() => this.emitStatus(), 1000);
    void this.run();
  }

  stop(): void {
    this.abort.abort();
    window.clearInterval(this.statusTimer);
    this.closeDecoder();
    this.pendingFrame?.close();
    this.pendingFrame = null;
    this.canvas?.remove();
    this.canvas = null;
  }

  /** Apply settings changes without tearing the stream down. */
  configure(renderMode: VideoRenderMode, preferHardware: boolean, fit: "fit" | "native"): void {
    const changed = renderMode !== this.renderMode || preferHardware !== this.preferHardware;
    this.renderMode = renderMode;
    this.preferHardware = preferHardware;
    this.fit = fit;
    if (!changed || this.path === "jpeg") return;
    this.closeDecoder();
    this.errorTimes = [];
    this.setPath(renderMode === "native" ? "native" : "pending");
  }

  /** The canvas currently showing video (for fullscreen / snapshot helpers). */
  get element(): HTMLCanvasElement | null {
    return this.canvas;
  }

  private setStatus(patch: Partial<PlayerStatus>): void {
    this.status = { ...this.status, ...patch };
  }

  private emitStatus(): void {
    const now = performance.now();
    const dt = Math.max(1, now - this.statWindowStart) / 1000;
    this.setStatus({ fps: this.drawn / dt });
    this.drawn = 0;
    this.statWindowStart = now;
    this.opts.onStatus({ ...this.status });
  }

  private setPath(path: RenderPath): void {
    if (this.path === path) return;
    this.path = path;
    this.needKey = true;
    this.haveJpegBase = false;
    this.afterCounter = 0;
    this.setStatus({ path, waitingForKeyframe: true, error: null });
    this.emitStatus();
  }

  private ensureCanvas(kind: "2d" | "webgl"): HTMLCanvasElement {
    if (this.canvas && this.canvasKind === kind) return this.canvas;
    const old = this.canvas;
    const canvas = document.createElement("canvas");
    canvas.className = "screen-canvas";
    if (old) {
      canvas.width = old.width;
      canvas.height = old.height;
      old.replaceWith(canvas);
    } else {
      this.opts.container.appendChild(canvas);
    }
    this.canvas = canvas;
    this.canvasKind = kind;
    this.gl = null;
    if (kind === "webgl") {
      this.gl = I420GlRenderer.create(canvas);
    }
    return canvas;
  }

  private frameDrawn(width: number, height: number): void {
    this.drawn += 1;
    if (
      this.status.waitingForKeyframe ||
      this.status.ended ||
      this.status.error ||
      this.status.width !== width ||
      this.status.height !== height
    ) {
      this.setStatus({ width, height, waitingForKeyframe: false, ended: false, error: null });
      this.emitStatus();
    }
  }

  private async run(): Promise<void> {
    const signal = this.abort.signal;
    const base = this.opts.baseUrl;
    while (!signal.aborted) {
      const decodedMode = this.path === "native";
      if (decodedMode && !this.gl && this.nativeFormat === "i420") {
        this.ensureCanvas("webgl");
        if (!this.gl) this.nativeFormat = "rgba";
      }
      const container = this.opts.container;
      const dpr = window.devicePixelRatio || 1;
      const bucket = (v: number) => Math.max(256, Math.ceil((v * dpr) / 64) * 64);
      // The 1:1 view needs the source resolution, independent of the scroll viewport.
      const maxWidth = this.fit === "native" ? 7680 : Math.min(7680, bucket(container.clientWidth));
      const maxHeight = this.fit === "native" ? 4320 : Math.min(4320, bucket(container.clientHeight));
      const url = pullUrl(base, this.opts.presenter, {
        mode: decodedMode ? "decoded" : "encoded",
        format: decodedMode ? this.nativeFormat : undefined,
        maxWidth: decodedMode ? maxWidth : undefined,
        maxHeight: decodedMode ? maxHeight : undefined,
        after: decodedMode ? this.afterCounter : undefined,
        timeoutMs: PULL_TIMEOUT_MS,
      });
      let body: ArrayBuffer;
      try {
        const res = await fetch(url, { signal, cache: "no-store" });
        body = await res.arrayBuffer();
      } catch {
        if (signal.aborted) return;
        await sleep(500, signal);
        continue;
      }
      if (signal.aborted) return;
      const result = parsePullBody(body);
      switch (result.kind) {
        case "gone":
          this.setStatus({ ended: true });
          await sleep(500, signal);
          break;
        case "empty":
          break;
        case "decoded":
          this.afterCounter = result.picture.counter;
          this.drawNative(result.picture);
          break;
        case "encoded":
          await this.handleEncoded(result.frames);
          break;
      }
    }
  }

  private drawNative(picture: DecodedPictureView): void {
    if (picture.format === "i420") {
      this.ensureCanvas("webgl");
      if (!this.gl) {
        this.nativeFormat = "rgba";
        return;
      }
      this.gl.draw(picture);
    } else {
      drawRgba(this.ensureCanvas("2d"), picture);
    }
    this.setStatus({
      decoder: picture.format === "i420" ? "native → WebGL (I420)" : "native → canvas (RGBA)",
    });
    this.frameDrawn(picture.width, picture.height);
  }

  private async handleEncoded(frames: WireVideoFrame[]): Promise<void> {
    // JPEG: skip straight to the newest full keyframe in a backlog.
    let start = 0;
    for (let i = frames.length - 1; i > 0; i -= 1) {
      if (frames[i].codec === "jpeg" && frames[i].keyframe) {
        start = i;
        break;
      }
    }
    for (let i = 0; i < frames.length; i += 1) {
      const frame = frames[i];
      if (frame.codec === "h264") {
        if (!(await this.handleH264(frame))) return;
      } else if (i >= start) {
        if (this.path !== "jpeg") {
          this.closeDecoder();
          this.setPath("jpeg");
        }
        await this.drawJpeg(frame);
      }
    }
  }

  /** Returns false when the remaining batch should be discarded (path switch). */
  private async handleH264(frame: WireVideoFrame): Promise<boolean> {
    if (this.path === "native") return false; // sink flips to decoded mode on the next pull
    if (this.path === "jpeg") this.setPath("pending");
    if (this.renderMode === "native") {
      this.setPath("native");
      return false;
    }
    if (this.needKey && !frame.keyframe) return true;

    const codec = frame.keyframe ? avcCodecString(frame.payload) : this.decoderCodec;
    if (!codec) return true;

    if (!this.decoder || this.decoder.state === "closed" || codec !== this.decoderCodec) {
      const supported = await isWebCodecsSupported(codec, this.preferHardware);
      if (this.abort.signal.aborted) return false;
      if (!supported) {
        if (this.renderMode === "browser") {
          this.setStatus({ error: `WebCodecs cannot decode ${codec} in this webview` });
          this.emitStatus();
          return false;
        }
        this.setPath("native");
        return false;
      }
      this.openDecoder(codec);
      this.setPath("webcodecs");
      if (!this.decoder) return false;
    }

    const decoder = this.decoder as VideoDecoder | null;
    if (!decoder) return false;
    if (decoder.decodeQueueSize > MAX_DECODE_QUEUE) {
      // Decoder fell behind the stream: restart from the next keyframe rather than lag.
      this.resetDecoderForKeyframe();
      return true;
    }
    try {
      this.chunkTs += 16_667;
      decoder.decode(
        new EncodedVideoChunk({
          type: frame.keyframe ? "key" : "delta",
          timestamp: this.chunkTs,
          data: frame.payload,
        })
      );
      this.needKey = false;
    } catch (err) {
      this.onDecoderError(err);
    }
    return true;
  }

  private openDecoder(codec: string): void {
    this.closeDecoder();
    try {
      const decoder = new VideoDecoder({
        output: (videoFrame) => this.onDecodedFrame(videoFrame),
        error: (err) => this.onDecoderError(err),
      });
      decoder.configure(decoderConfig(codec, this.preferHardware));
      this.decoder = decoder;
      this.decoderCodec = codec;
      this.needKey = true;
      this.setStatus({
        decoder: `WebCodecs ${codec}${this.preferHardware ? " (prefer-hardware)" : ""}`,
      });
    } catch (err) {
      this.onDecoderError(err);
    }
  }

  private closeDecoder(): void {
    const decoder = this.decoder;
    this.decoder = null;
    this.decoderCodec = null;
    this.needKey = true;
    if (decoder && decoder.state !== "closed") {
      try {
        decoder.close();
      } catch {
        // already closed by an error
      }
    }
  }

  private resetDecoderForKeyframe(): void {
    if (this.decoder && this.decoder.state === "configured") {
      try {
        this.decoder.reset();
        if (this.decoderCodec) {
          this.decoder.configure(decoderConfig(this.decoderCodec, this.preferHardware));
        }
      } catch {
        this.closeDecoder();
      }
    }
    this.needKey = true;
    void requestVideoKeyframe(this.opts.presenter);
  }

  private onDecoderError(err: unknown): void {
    const now = performance.now();
    this.errorTimes = this.errorTimes.filter((t) => now - t < WEBCODECS_ERROR_WINDOW_MS);
    this.errorTimes.push(now);
    this.closeDecoder();
    void requestVideoKeyframe(this.opts.presenter);
    const message = err instanceof Error ? err.message : String(err);
    if (this.errorTimes.length >= WEBCODECS_ERROR_LIMIT && this.renderMode !== "browser") {
      this.setStatus({ error: `WebCodecs failed (${message}); using native decoder` });
      this.setPath("native");
    } else {
      this.setStatus({ error: `WebCodecs decode error: ${message}` });
    }
    this.emitStatus();
  }

  private onDecodedFrame(videoFrame: VideoFrame): void {
    if (this.abort.signal.aborted) {
      videoFrame.close();
      return;
    }
    // Latest frame wins: never queue more than one picture for display.
    this.pendingFrame?.close();
    this.pendingFrame = videoFrame;
    if (this.rafScheduled) return;
    this.rafScheduled = true;
    requestAnimationFrame(() => {
      this.rafScheduled = false;
      const frame = this.pendingFrame;
      this.pendingFrame = null;
      if (!frame) return;
      const canvas = this.ensureCanvas("2d");
      const w = frame.displayWidth;
      const h = frame.displayHeight;
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
      canvas.getContext("2d")?.drawImage(frame, 0, 0, w, h);
      frame.close();
      this.frameDrawn(w, h);
    });
  }

  private async drawJpeg(frame: WireVideoFrame): Promise<void> {
    const canvas = this.ensureCanvas("2d");
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    try {
      if (frame.codec === "jpeg") {
        const bitmap = await createImageBitmap(new Blob([frame.payload], { type: "image/jpeg" }));
        if (canvas.width !== frame.width || canvas.height !== frame.height) {
          canvas.width = frame.width;
          canvas.height = frame.height;
        }
        ctx.drawImage(bitmap, 0, 0, frame.width, frame.height);
        bitmap.close();
        this.haveJpegBase = true;
      } else {
        if (!this.haveJpegBase) return;
        const tiles = parseJpegTiles(frame.payload);
        const bitmaps = await Promise.all(
          tiles.map((t) => createImageBitmap(new Blob([t.jpeg], { type: "image/jpeg" })))
        );
        tiles.forEach((t, idx) => {
          ctx.drawImage(bitmaps[idx], t.x, t.y, t.width, t.height);
          bitmaps[idx].close();
        });
      }
      this.setStatus({ decoder: frame.codec === "jpeg" ? "JPEG" : "JPEG tiles" });
      this.frameDrawn(frame.width, frame.height);
    } catch {
      this.haveJpegBase = false;
      void requestVideoKeyframe(this.opts.presenter);
    }
  }
}
