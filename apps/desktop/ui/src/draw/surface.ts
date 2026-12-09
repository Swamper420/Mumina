/**
 * Deterministic Draw & Guess canvas: the `DrawCanvas` action rules of `mumina-protocol`
 * (mirrored exactly) plus a pure-TypeScript anti-aliased rasterizer.
 *
 * Every client renders the same ops into the same fixed-size RGBA buffer with the same
 * integer/IEEE arithmetic (no Canvas2D path rendering, no trigonometry), so flood fills, undo
 * and late-join replays produce identical pixels on every machine.
 *
 * Strokes are smoothed with midpoint quadratic curves: piece `i` runs from
 * `mid(P[i-2], P[i-1])` to `mid(P[i-1], P[i])` through control `P[i-1]`, so a stroke can be
 * rendered incrementally as points stream in. Repeating a point makes a sharp corner, and the
 * drawer repeats the last point when a stroke ends so the tail reaches it.
 */

import type { DrawOp } from "../types";

export const CANVAS_W = 1200;
export const CANVAS_H = 900;
/** Sub-pixel steps per pixel for point coordinates and diameters. */
export const SUB = 4;
export const MAX_DIAMETER_PX = 100;
export const MAX_CANVAS_POINTS = 60_000;
export const MAX_POINTS_PER_OP = 1024;
export const MAX_OPS_PER_BATCH = 64;
export const WHITE = 0xffffff;

type Action =
  | { kind: "stroke"; color: number; points: number[] }
  | { kind: "fill"; x: number; y: number; color: number }
  | { kind: "clear" };

export interface Rect {
  x0: number;
  y0: number;
  x1: number; // exclusive
  y1: number; // exclusive
}

/** Fill tolerance: max per-channel difference from the seed colour. */
const FILL_TOLERANCE = 72;
/** Keep a raster checkpoint before every Nth action (fast undo). */
const CHECKPOINT_EVERY = 12;
const MAX_CHECKPOINTS = 10;

function pointCount(a: Action): number {
  return a.kind === "stroke" ? a.points.length / 3 : 0;
}

function clampInt(v: number, lo: number, hi: number): number {
  return v < lo ? lo : v > hi ? hi : v;
}

/** Same clamping as `DrawOp::sanitized` on the server. Returns null for an empty op. */
export function sanitizeOp(op: DrawOp): DrawOp | null {
  const fixPoints = (points: number[]): number[] => {
    const keep = Math.min(Math.floor(points.length / 3), MAX_POINTS_PER_OP) * 3;
    const out = new Array<number>(keep);
    for (let i = 0; i < keep; i += 3) {
      out[i] = clampInt(Math.round(points[i]), 0, CANVAS_W * SUB);
      out[i + 1] = clampInt(Math.round(points[i + 1]), 0, CANVAS_H * SUB);
      out[i + 2] = clampInt(Math.round(points[i + 2]), SUB, MAX_DIAMETER_PX * SUB);
    }
    return out;
  };
  switch (op.op) {
    case "stroke": {
      const points = fixPoints(op.points);
      return points.length ? { op: "stroke", color: op.color & WHITE, points } : null;
    }
    case "extend": {
      const points = fixPoints(op.points);
      return points.length ? { op: "extend", points } : null;
    }
    case "fill":
      return {
        op: "fill",
        x: clampInt(op.x, 0, CANVAS_W - 1),
        y: clampInt(op.y, 0, CANVAS_H - 1),
        color: op.color & WHITE,
      };
    default:
      return op;
  }
}

export class DrawingSurface {
  /** RGBA pixels, always opaque. */
  readonly image = new ImageData(CANVAS_W, CANVAS_H);
  private readonly px = this.image.data;
  private readonly px32 = new Uint32Array(this.px.buffer);
  /** Per-pixel coverage (0-255) the current stroke already applied. */
  private readonly cover = new Uint8Array(CANVAS_W * CANVAS_H);
  private coverBox: Rect | null = null;
  /** Scratch buffers for flood fill. */
  private readonly region = new Uint8Array(CANVAS_W * CANVAS_H);
  /** Run seeds can repeat (seeded from above and below), hence twice the pixel count. */
  private readonly stack = new Int32Array(CANVAS_W * CANVAS_H * 2);

  private actions: Action[] = [];
  private redoStack: Action[] = [];
  private strokeOpen = false;
  private points = 0;
  private checkpoints = new Map<number, Uint8ClampedArray>();
  private dirty: Rect | null = null;
  /** Called whenever pixels change (the board schedules a repaint). */
  onDirty: (() => void) | null = null;

  constructor() {
    this.wipe();
  }

  /** Points held by actions and the redo stack (capped at `MAX_CANVAS_POINTS`). */
  get pointCount(): number {
    return this.points;
  }

  get canUndo(): boolean {
    return this.actions.length > 0;
  }

  get canRedo(): boolean {
    return this.redoStack.length > 0;
  }

  get isBlank(): boolean {
    return this.actions.length === 0 || this.actions[this.actions.length - 1].kind === "clear";
  }

  /** Empty canvas, no history. */
  reset(): void {
    this.actions = [];
    this.redoStack = [];
    this.strokeOpen = false;
    this.points = 0;
    this.checkpoints.clear();
    this.wipe();
  }

  /** Rebuild from a replay op list (`DrawCanvas::replay_ops`). */
  load(ops: DrawOp[]): void {
    this.reset();
    for (const op of ops) this.apply(op);
  }

  /** Dirty region since the last call (null when nothing changed). */
  takeDirty(): Rect | null {
    const d = this.dirty;
    this.dirty = null;
    return d;
  }

  /** `0xRRGGBB` at a whole pixel. */
  colorAt(x: number, y: number): number {
    const i = (clampInt(Math.floor(y), 0, CANVAS_H - 1) * CANVAS_W +
      clampInt(Math.floor(x), 0, CANVAS_W - 1)) * 4;
    return (this.px[i] << 16) | (this.px[i + 1] << 8) | this.px[i + 2];
  }

  /**
   * Apply one op with exactly the server's `DrawCanvas::apply` rules.
   * Returns false when the op is refused (canvas full / nothing to act on).
   */
  apply(op: DrawOp): boolean {
    switch (op.op) {
      case "stroke":
      case "fill": {
        const added = op.op === "stroke" ? op.points.length / 3 : 0;
        let redoPoints = 0;
        for (const a of this.redoStack) redoPoints += pointCount(a);
        if (this.points - redoPoints + added > MAX_CANVAS_POINTS) {
          // A refused stroke must not let its extensions grow the previous one.
          this.strokeOpen = false;
          return false;
        }
        this.points -= redoPoints;
        this.redoStack = [];
        const action: Action =
          op.op === "stroke"
            ? { kind: "stroke", color: op.color, points: op.points.slice() }
            : { kind: "fill", x: op.x, y: op.y, color: op.color };
        this.push(action);
        this.points += added;
        this.strokeOpen = op.op === "stroke";
        if (action.kind === "stroke") {
          this.resetCover();
          this.renderStrokeRange(action, 0, action.points.length / 3);
        } else {
          this.renderAction(action);
        }
        return true;
      }
      case "extend": {
        const last = this.actions[this.actions.length - 1];
        if (!this.strokeOpen || !last || last.kind !== "stroke") return false;
        const added = op.points.length / 3;
        if (this.points + added > MAX_CANVAS_POINTS) return false;
        const from = last.points.length / 3;
        for (const v of op.points) last.points.push(v);
        this.points += added;
        this.renderStrokeRange(last, from, from + added);
        return true;
      }
      case "clear": {
        const last = this.actions[this.actions.length - 1];
        if (!last || last.kind === "clear") return false;
        let redoPoints = 0;
        for (const a of this.redoStack) redoPoints += pointCount(a);
        this.points -= redoPoints;
        this.redoStack = [];
        this.push({ kind: "clear" });
        this.strokeOpen = false;
        this.renderAction({ kind: "clear" });
        return true;
      }
      case "undo": {
        const action = this.actions.pop();
        if (!action) return false;
        this.redoStack.push(action);
        this.strokeOpen = false;
        for (const k of [...this.checkpoints.keys()]) {
          if (k > this.actions.length) this.checkpoints.delete(k);
        }
        this.rebuild();
        return true;
      }
      case "redo": {
        const action = this.redoStack.pop();
        if (!action) return false;
        this.push(action);
        this.strokeOpen = false;
        this.renderAction(action);
        return true;
      }
    }
  }

  // ---- history ------------------------------------------------------------------------------

  private push(action: Action): void {
    const n = this.actions.length;
    if (n > 0 && n % CHECKPOINT_EVERY === 0 && !this.checkpoints.has(n)) {
      this.checkpoints.set(n, this.px.slice());
      while (this.checkpoints.size > MAX_CHECKPOINTS) {
        this.checkpoints.delete(Math.min(...this.checkpoints.keys()));
      }
    }
    this.actions.push(action);
  }

  /** Re-render the visible actions from the best checkpoint (after undo). */
  private rebuild(): void {
    let start = 0;
    for (let i = this.actions.length - 1; i >= 0; i--) {
      if (this.actions[i].kind === "clear") {
        start = i + 1;
        break;
      }
    }
    let best = -1;
    for (const k of this.checkpoints.keys()) {
      if (k >= start && k <= this.actions.length && k > best) best = k;
    }
    if (best >= 0) {
      this.px.set(this.checkpoints.get(best)!);
      start = best;
    } else {
      this.wipe();
    }
    for (let i = start; i < this.actions.length; i++) this.renderAction(this.actions[i]);
    this.markDirty(0, 0, CANVAS_W, CANVAS_H);
  }

  private renderAction(action: Action): void {
    switch (action.kind) {
      case "stroke":
        this.resetCover();
        this.renderStrokeRange(action, 0, action.points.length / 3);
        break;
      case "fill":
        this.floodFill(action.x, action.y, action.color);
        break;
      case "clear":
        this.wipe();
        break;
    }
  }

  // ---- raster -------------------------------------------------------------------------------

  private markDirty(x0: number, y0: number, x1: number, y1: number): void {
    this.onDirty?.();
    const d = this.dirty;
    if (!d) {
      this.dirty = { x0, y0, x1, y1 };
    } else {
      d.x0 = Math.min(d.x0, x0);
      d.y0 = Math.min(d.y0, y0);
      d.x1 = Math.max(d.x1, x1);
      d.y1 = Math.max(d.y1, y1);
    }
  }

  private wipe(): void {
    this.px.fill(255);
    this.markDirty(0, 0, CANVAS_W, CANVAS_H);
  }

  private resetCover(): void {
    const b = this.coverBox;
    if (!b) return;
    for (let y = b.y0; y < b.y1; y++) this.cover.fill(0, y * CANVAS_W + b.x0, y * CANVAS_W + b.x1);
    this.coverBox = null;
  }

  /** Render pieces for points `[from, to)` of a stroke (point 0 is a dot). */
  private renderStrokeRange(stroke: Action & { kind: "stroke" }, from: number, to: number): void {
    const p = stroke.points;
    const r = (k: number) => p[k * 3 + 2] / (2 * SUB);
    const x = (k: number) => p[k * 3] / SUB;
    const y = (k: number) => p[k * 3 + 1] / SUB;
    for (let i = from; i < to; i++) {
      if (i === 0) {
        this.capsule(x(0), y(0), r(0), x(0), y(0), r(0), stroke.color);
        continue;
      }
      const sx = i === 1 ? x(0) : (x(i - 2) + x(i - 1)) / 2;
      const sy = i === 1 ? y(0) : (y(i - 2) + y(i - 1)) / 2;
      const sr = i === 1 ? r(0) : (r(i - 2) + r(i - 1)) / 2;
      const cx = x(i - 1);
      const cy = y(i - 1);
      const ex = (x(i - 1) + x(i)) / 2;
      const ey = (y(i - 1) + y(i)) / 2;
      const er = (r(i - 1) + r(i)) / 2;
      this.quadratic(sx, sy, sr, cx, cy, ex, ey, er, stroke.color);
    }
  }

  private quadratic(
    sx: number, sy: number, sr: number,
    cx: number, cy: number,
    ex: number, ey: number, er: number,
    color: number
  ): void {
    // Only IEEE-exact operations (sqrt, not hypot) so every engine samples identically.
    const len =
      Math.sqrt((cx - sx) * (cx - sx) + (cy - sy) * (cy - sy)) +
      Math.sqrt((ex - cx) * (ex - cx) + (ey - cy) * (ey - cy));
    const step = Math.max(1, Math.min(4, Math.min(sr, er) * 0.75));
    const steps = Math.max(1, Math.ceil(len / step));
    let px = sx;
    let py = sy;
    let pr = sr;
    for (let k = 1; k <= steps; k++) {
      const t = k / steps;
      const u = 1 - t;
      const qx = u * u * sx + 2 * u * t * cx + t * t * ex;
      const qy = u * u * sy + 2 * u * t * cy + t * t * ey;
      const qr = sr + (er - sr) * t;
      this.capsule(px, py, pr, qx, qy, qr, color);
      px = qx;
      py = qy;
      pr = qr;
    }
  }

  /**
   * Union-of-coverage anti-aliased capsule from (ax, ay, ar) to (bx, by, br). A pixel only gets
   * the coverage it gains over what this stroke already gave it, so overlapping segments never
   * darken edges: `new = cur + (color - cur) * (c - m) / (255 - m)`.
   */
  private capsule(
    ax: number, ay: number, ar: number,
    bx: number, by: number, br: number,
    color: number
  ): void {
    const pad = Math.max(ar, br) + 1;
    const x0 = Math.max(0, Math.floor(Math.min(ax, bx) - pad));
    const y0 = Math.max(0, Math.floor(Math.min(ay, by) - pad));
    const x1 = Math.min(CANVAS_W, Math.ceil(Math.max(ax, bx) + pad) + 1);
    const y1 = Math.min(CANVAS_H, Math.ceil(Math.max(ay, by) + pad) + 1);
    if (x0 >= x1 || y0 >= y1) return;
    const dx = bx - ax;
    const dy = by - ay;
    const len2 = dx * dx + dy * dy;
    const cr = (color >> 16) & 255;
    const cg = (color >> 8) & 255;
    const cb = color & 255;
    const px = this.px;
    const cover = this.cover;
    for (let y = y0; y < y1; y++) {
      const fy = y + 0.5 - ay;
      const row = y * CANVAS_W;
      for (let x = x0; x < x1; x++) {
        const fx = x + 0.5 - ax;
        let t = len2 > 0 ? (fx * dx + fy * dy) / len2 : 0;
        t = t < 0 ? 0 : t > 1 ? 1 : t;
        const ddx = fx - t * dx;
        const ddy = fy - t * dy;
        const radius = ar + (br - ar) * t;
        const c = radius + 0.5 - Math.sqrt(ddx * ddx + ddy * ddy);
        if (c <= 0) continue;
        const cov = c >= 1 ? 255 : Math.round(c * 255);
        const ci = row + x;
        const m = cover[ci];
        if (cov <= m) continue;
        cover[ci] = cov;
        const i = ci * 4;
        if (cov === 255) {
          px[i] = cr;
          px[i + 1] = cg;
          px[i + 2] = cb;
        } else {
          const f = (cov - m) / (255 - m);
          px[i] = Math.round(px[i] + (cr - px[i]) * f);
          px[i + 1] = Math.round(px[i + 1] + (cg - px[i + 1]) * f);
          px[i + 2] = Math.round(px[i + 2] + (cb - px[i + 2]) * f);
        }
      }
    }
    const box = this.coverBox;
    if (!box) {
      this.coverBox = { x0, y0, x1, y1 };
    } else {
      box.x0 = Math.min(box.x0, x0);
      box.y0 = Math.min(box.y0, y0);
      box.x1 = Math.max(box.x1, x1);
      box.y1 = Math.max(box.y1, y1);
    }
    this.markDirty(x0, y0, x1, y1);
  }

  /**
   * Scanline flood fill of the region within `FILL_TOLERANCE` of the seed colour, then a
   * one-pixel anti-aliased fringe: border pixels shift towards the fill colour in proportion to
   * how much of the seed colour they still contain (estimated against the next pixel out).
   */
  private floodFill(sx: number, sy: number, color: number): void {
    const px = this.px;
    const region = this.region;
    const stack = this.stack;
    const seed = sy * CANVAS_W + sx;
    const s4 = seed * 4;
    const sr = px[s4];
    const sg = px[s4 + 1];
    const sb = px[s4 + 2];
    const fr = (color >> 16) & 255;
    const fg = (color >> 8) & 255;
    const fb = color & 255;
    if (sr === fr && sg === fg && sb === fb) return;
    const diff = (i: number) => {
      const j = i * 4;
      return Math.max(Math.abs(px[j] - sr), Math.abs(px[j + 1] - sg), Math.abs(px[j + 2] - sb));
    };
    region.fill(0);
    let minX = sx;
    let maxX = sx;
    let minY = sy;
    let maxY = sy;
    let top = 0;
    stack[top++] = seed;
    while (top > 0) {
      const idx = stack[--top];
      if (region[idx]) continue;
      const y = (idx / CANVAS_W) | 0;
      const row = y * CANVAS_W;
      let l = idx - row;
      let r = l;
      while (l > 0 && !region[row + l - 1] && diff(row + l - 1) <= FILL_TOLERANCE) l--;
      while (r < CANVAS_W - 1 && !region[row + r + 1] && diff(row + r + 1) <= FILL_TOLERANCE) r++;
      region.fill(1, row + l, row + r + 1);
      if (l < minX) minX = l;
      if (r > maxX) maxX = r;
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;
      for (const ny of [y - 1, y + 1]) {
        if (ny < 0 || ny >= CANVAS_H) continue;
        const nrow = ny * CANVAS_W;
        let inRun = false;
        for (let x = l; x <= r; x++) {
          const n = nrow + x;
          const ok = !region[n] && diff(n) <= FILL_TOLERANCE;
          if (ok && !inRun && top < stack.length) stack[top++] = n;
          inRun = ok;
        }
      }
    }
    // Fringe first (reads unfilled colours), then the region itself.
    const x0 = Math.max(0, minX - 1);
    const x1 = Math.min(CANVAS_W - 1, maxX + 1);
    const y0 = Math.max(0, minY - 1);
    const y1 = Math.min(CANVAS_H - 1, maxY + 1);
    const fringe: number[] = [];
    for (let y = y0; y <= y1; y++) {
      for (let x = x0; x <= x1; x++) {
        const i = y * CANVAS_W + x;
        if (region[i]) continue;
        let fromX = 0;
        let fromY = 0;
        if (x > 0 && region[i - 1]) fromX = -1;
        else if (x < CANVAS_W - 1 && region[i + 1]) fromX = 1;
        else if (y > 0 && region[i - CANVAS_W]) fromY = -1;
        else if (y < CANVAS_H - 1 && region[i + CANVAS_W]) fromY = 1;
        else continue;
        const fx = x - fromX;
        const fy = y - fromY;
        const here = diff(i);
        const far =
          fx >= 0 && fx < CANVAS_W && fy >= 0 && fy < CANVAS_H ? diff(fy * CANVAS_W + fx) : here;
        const denom = Math.max(here, far, 1);
        const seedShare = 1 - here / denom;
        if (seedShare > 0) fringe.push(i, Math.round(seedShare * 255));
      }
    }
    for (let k = 0; k < fringe.length; k += 2) {
      const j = fringe[k] * 4;
      const w = fringe[k + 1] / 255;
      px[j] = clampInt(Math.round(px[j] + (fr - sr) * w), 0, 255);
      px[j + 1] = clampInt(Math.round(px[j + 1] + (fg - sg) * w), 0, 255);
      px[j + 2] = clampInt(Math.round(px[j + 2] + (fb - sb) * w), 0, 255);
    }
    const fill32 = new Uint32Array(new Uint8Array([fr, fg, fb, 255]).buffer)[0];
    const px32 = this.px32;
    for (let y = minY; y <= maxY; y++) {
      const row = y * CANVAS_W;
      for (let x = minX; x <= maxX; x++) {
        if (region[row + x]) px32[row + x] = fill32;
      }
    }
    this.markDirty(x0, y0, x1 + 1, y1 + 1);
  }
}
