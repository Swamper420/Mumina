import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import type { DrawOp } from "../types";
import { CANVAS_H, CANVAS_W, DrawingSurface, SUB, WHITE } from "./surface";

export type DrawTool = "brush" | "eraser" | "fill" | "picker" | "line" | "rect" | "ellipse";

export interface ToolState {
  tool: DrawTool;
  color: number;
  /** Brush diameter in canvas pixels. */
  size: number;
  /** Stroke stabilizer level, 0 (off) to 3 (strong). */
  smoothing: number;
  /** Pen pressure changes the stroke width. */
  pressure: boolean;
}

interface DrawingBoardProps {
  surface: DrawingSurface;
  canDraw: boolean;
  tools: ToolState;
  /** Eyedropper result (switches back to the previous tool). */
  onPickColor: (color: number) => void;
  /** Apply locally and send; false when refused (canvas full). */
  emit: (op: DrawOp) => boolean;
}

interface LiveStroke {
  smoothX: number;
  smoothY: number;
  last: [number, number, number];
  ok: boolean;
}

interface ShapeDrag {
  tool: "line" | "rect" | "ellipse";
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

/** How much of the remaining distance the stabilizer moves per input sample. */
const SMOOTHING_FOLLOW = [1, 0.55, 0.32, 0.18];
/** Minimum spacing between recorded stroke points, in canvas pixels. */
const MIN_POINT_SPACING = 1.25;

const q = (v: number) => Math.round(v * SUB);

/** Apply Shift constraints: 45° lines, squares and circles. */
function constrain(d: ShapeDrag, shift: boolean): ShapeDrag {
  if (!shift) return d;
  const dx = d.x1 - d.x0;
  const dy = d.y1 - d.y0;
  if (d.tool === "line") {
    const angle = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * (Math.PI / 4);
    const len = Math.sqrt(dx * dx + dy * dy);
    return { ...d, x1: d.x0 + Math.cos(angle) * len, y1: d.y0 + Math.sin(angle) * len };
  }
  const side = Math.max(Math.abs(dx), Math.abs(dy));
  return { ...d, x1: d.x0 + Math.sign(dx || 1) * side, y1: d.y0 + Math.sign(dy || 1) * side };
}

/** Stroke points (flat triples) for a shape; corners are doubled to stay sharp. */
function shapePoints(d: ShapeDrag, diameter: number): number[] {
  const dq = q(diameter);
  const pts: number[] = [];
  const add = (x: number, y: number, twice = false) => {
    const px = q(Math.min(Math.max(x, 0), CANVAS_W));
    const py = q(Math.min(Math.max(y, 0), CANVAS_H));
    pts.push(px, py, dq);
    if (twice) pts.push(px, py, dq);
  };
  if (d.tool === "line") {
    add(d.x0, d.y0, true);
    add(d.x1, d.y1, true);
  } else if (d.tool === "rect") {
    add(d.x0, d.y0, true);
    add(d.x1, d.y0, true);
    add(d.x1, d.y1, true);
    add(d.x0, d.y1, true);
    add(d.x0, d.y0, true);
  } else {
    const cx = (d.x0 + d.x1) / 2;
    const cy = (d.y0 + d.y1) / 2;
    const rx = Math.abs(d.x1 - d.x0) / 2;
    const ry = Math.abs(d.y1 - d.y0) / 2;
    const n = Math.min(240, Math.max(24, Math.round((Math.PI * (rx + ry)) / 5)));
    for (let k = 0; k <= n; k++) {
      const a = (k / n) * Math.PI * 2;
      add(cx + Math.cos(a) * rx, cy + Math.sin(a) * ry);
    }
    add(cx + rx, cy);
    add(cx + rx, cy);
  }
  return pts;
}

function cssColor(color: number): string {
  return `#${color.toString(16).padStart(6, "0")}`;
}

/**
 * The game canvas: shows the deterministic `DrawingSurface` scaled to fit (4:3), and turns the
 * drawer's pointer input into ops: stabilized, pressure-aware freehand strokes, shapes with
 * live preview, flood fill and an eyedropper. Alt+click picks a colour with any tool.
 */
export function DrawingBoard({ surface, canDraw, tools, onPickColor, emit }: DrawingBoardProps) {
  const hostRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const overlayRef = useRef<HTMLCanvasElement>(null);
  const [box, setBox] = useState({ w: 400, h: 300 });
  const stroke = useRef<LiveStroke | null>(null);
  const shape = useRef<ShapeDrag | null>(null);
  const cursor = useRef<{ x: number; y: number } | null>(null);
  const shiftDown = useRef(false);
  const paintFrame = useRef<number | null>(null);
  const toolsRef = useRef(tools);
  toolsRef.current = tools;

  // ---- display ------------------------------------------------------------------------------

  const paint = useCallback(() => {
    paintFrame.current = null;
    const ctx = canvasRef.current?.getContext("2d");
    const d = surface.takeDirty();
    if (!ctx || !d) return;
    ctx.putImageData(surface.image, 0, 0, d.x0, d.y0, d.x1 - d.x0, d.y1 - d.y0);
  }, [surface]);

  useEffect(() => {
    const schedule = () => {
      if (paintFrame.current === null) paintFrame.current = requestAnimationFrame(paint);
    };
    surface.onDirty = schedule;
    // Full repaint for a freshly mounted canvas.
    const ctx = canvasRef.current?.getContext("2d");
    ctx?.putImageData(surface.image, 0, 0);
    surface.takeDirty();
    return () => {
      surface.onDirty = null;
      if (paintFrame.current !== null) cancelAnimationFrame(paintFrame.current);
      paintFrame.current = null;
    };
  }, [surface, paint]);

  useLayoutEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    const fit = () => {
      const w = host.clientWidth;
      const h = host.clientHeight;
      const scale = Math.max(0.1, Math.min(w / CANVAS_W, h / CANVAS_H));
      setBox({ w: Math.floor(CANVAS_W * scale), h: Math.floor(CANVAS_H * scale) });
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(host);
    return () => ro.disconnect();
  }, []);

  const drawOverlay = useCallback(() => {
    const overlay = overlayRef.current;
    const ctx = overlay?.getContext("2d");
    if (!overlay || !ctx) return;
    const dpr = window.devicePixelRatio || 1;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, overlay.width, overlay.height);
    if (!canDraw) return;
    const scale = (overlay.width / CANVAS_W) / dpr;
    ctx.setTransform(dpr * scale, 0, 0, dpr * scale, 0, 0);
    const t = toolsRef.current;
    const s = shape.current;
    if (s) {
      const pts = shapePoints(constrain(s, shiftDown.current), t.size);
      ctx.strokeStyle = cssColor(t.color);
      ctx.lineWidth = t.size;
      ctx.lineCap = "round";
      ctx.lineJoin = "round";
      ctx.beginPath();
      for (let i = 0; i < pts.length; i += 3) {
        const x = pts[i] / SUB;
        const y = pts[i + 1] / SUB;
        if (i === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
    const c = cursor.current;
    if (c && t.tool !== "fill" && t.tool !== "picker") {
      const r = Math.max(t.size / 2, 1.5 / scale);
      ctx.lineWidth = 1 / scale;
      ctx.beginPath();
      ctx.arc(c.x, c.y, r + 0.5 / scale, 0, Math.PI * 2);
      ctx.strokeStyle = "rgba(0,0,0,0.85)";
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(c.x, c.y, r + 1.5 / scale, 0, Math.PI * 2);
      ctx.strokeStyle = "rgba(255,255,255,0.9)";
      ctx.stroke();
      ctx.fillStyle = "rgba(0,0,0,0.75)";
      ctx.fillRect(c.x - 0.75 / scale, c.y - 0.75 / scale, 1.5 / scale, 1.5 / scale);
    }
  }, [canDraw]);

  useEffect(() => {
    drawOverlay();
  }, [drawOverlay, tools, box]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (shiftDown.current !== e.shiftKey) {
        shiftDown.current = e.shiftKey;
        if (shape.current) drawOverlay();
      }
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("keyup", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keyup", onKey);
    };
  }, [drawOverlay]);

  // Losing the turn mid-gesture drops the gesture.
  useEffect(() => {
    if (!canDraw) {
      stroke.current = null;
      shape.current = null;
      drawOverlay();
    }
  }, [canDraw, drawOverlay]);

  // ---- input --------------------------------------------------------------------------------

  const toCanvas = (e: { clientX: number; clientY: number }) => {
    const rect = overlayRef.current!.getBoundingClientRect();
    return {
      x: ((e.clientX - rect.left) / rect.width) * CANVAS_W,
      y: ((e.clientY - rect.top) / rect.height) * CANVAS_H,
    };
  };

  const diameterFor = (e: PointerEvent | ReactPointerEvent) => {
    const t = toolsRef.current;
    if (t.pressure && e.pointerType === "pen" && e.pressure > 0) {
      return Math.max(1, t.size * (0.15 + 0.85 * e.pressure));
    }
    return t.size;
  };

  const clampPoint = (x: number, y: number): [number, number] => [
    Math.min(Math.max(x, 0), CANVAS_W),
    Math.min(Math.max(y, 0), CANVAS_H),
  ];

  const addStrokePoint = (x: number, y: number, diameter: number) => {
    const s = stroke.current;
    if (!s || !s.ok) return;
    const follow = SMOOTHING_FOLLOW[toolsRef.current.smoothing] ?? 1;
    s.smoothX += (x - s.smoothX) * follow;
    s.smoothY += (y - s.smoothY) * follow;
    const [sx, sy] = clampPoint(s.smoothX, s.smoothY);
    const dx = sx - s.last[0] / SUB;
    const dy = sy - s.last[1] / SUB;
    if (dx * dx + dy * dy < MIN_POINT_SPACING * MIN_POINT_SPACING) return;
    const point: [number, number, number] = [q(sx), q(sy), q(diameter)];
    s.ok = emit({ op: "extend", points: point });
    s.last = point;
  };

  const onPointerDown = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (!canDraw || (e.pointerType === "mouse" && e.button !== 0)) return;
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    e.preventDefault();
    const { x, y } = toCanvas(e);
    const t = toolsRef.current;
    if (t.tool === "picker" || e.altKey) {
      onPickColor(surface.colorAt(x, y));
      return;
    }
    if (t.tool === "fill") {
      emit({ op: "fill", x: Math.floor(x), y: Math.floor(y), color: t.color });
      return;
    }
    e.currentTarget.setPointerCapture(e.pointerId);
    const [cx, cy] = clampPoint(x, y);
    if (t.tool === "line" || t.tool === "rect" || t.tool === "ellipse") {
      shape.current = { tool: t.tool, x0: cx, y0: cy, x1: cx, y1: cy };
      drawOverlay();
      return;
    }
    const color = t.tool === "eraser" ? WHITE : t.color;
    const first: [number, number, number] = [q(cx), q(cy), q(diameterFor(e))];
    stroke.current = {
      smoothX: cx,
      smoothY: cy,
      last: first,
      ok: emit({ op: "stroke", color, points: first }),
    };
  };

  const onPointerMove = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const p = toCanvas(e);
    cursor.current = p;
    if (stroke.current) {
      const native = e.nativeEvent;
      const samples =
        typeof native.getCoalescedEvents === "function" ? native.getCoalescedEvents() : [];
      for (const ev of samples.length > 0 ? samples : [native]) {
        const c = toCanvas(ev);
        addStrokePoint(c.x, c.y, diameterFor(ev));
      }
    } else if (shape.current) {
      const [x1, y1] = clampPoint(p.x, p.y);
      shape.current = { ...shape.current, x1, y1 };
      shiftDown.current = e.shiftKey;
    }
    drawOverlay();
  };

  const finish = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const s = stroke.current;
    if (s) {
      stroke.current = null;
      // Repeat the last point so the smoothed curve reaches the stroke's end.
      if (s.ok) emit({ op: "extend", points: s.last });
    }
    const d = shape.current;
    if (d) {
      shape.current = null;
      const c = constrain(d, e.shiftKey);
      const t = toolsRef.current;
      emit({ op: "stroke", color: t.color, points: shapePoints(c, t.size) });
    }
    drawOverlay();
  };

  const cursorStyle = !canDraw
    ? "default"
    : tools.tool === "fill" || tools.tool === "picker"
      ? "crosshair"
      : "none";

  return (
    <div ref={hostRef} className="draw-board-host">
      <div className="draw-board" style={{ width: box.w, height: box.h }}>
        <canvas ref={canvasRef} className="draw-board-canvas" width={CANVAS_W} height={CANVAS_H} />
        <canvas
          ref={overlayRef}
          className="draw-board-overlay"
          width={Math.round(box.w * (window.devicePixelRatio || 1))}
          height={Math.round(box.h * (window.devicePixelRatio || 1))}
          style={{ cursor: cursorStyle, touchAction: "none" }}
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={finish}
          onPointerCancel={finish}
          onPointerLeave={() => {
            cursor.current = null;
            drawOverlay();
          }}
          onContextMenu={(e) => e.preventDefault()}
        />
      </div>
    </div>
  );
}
