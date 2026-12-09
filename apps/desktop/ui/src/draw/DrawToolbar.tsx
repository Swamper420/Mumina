import type { ReactNode } from "react";
import type { DrawTool, ToolState } from "./DrawingBoard";
import { MAX_DIAMETER_PX } from "./surface";
import {
  BrushIcon,
  BucketIcon,
  EllipseIcon,
  EraserIcon,
  LineIcon,
  PickerIcon,
  RectIcon,
  RedoIcon,
  TrashIcon,
  UndoIcon,
} from "./toolIcons";

/** Two rows: light/vivid on top, dark/muted below. */
export const PALETTE: number[] = [
  0xffffff, 0xc1c1c1, 0xef130b, 0xff7100, 0xffe400, 0x00cc00, 0x00ff91, 0x00b2ff, 0x231fd3,
  0xa300ba, 0xdf69a7, 0xffac8e, 0xa0522d,
  0x000000, 0x505050, 0x740b07, 0xc23800, 0xe8a200, 0x005510, 0x00785d, 0x00569e, 0x0e0865,
  0x550069, 0x873554, 0xcc774d, 0x63300d,
];

export const SIZE_PRESETS = [3, 6, 12, 22, 36, 60];

interface ToolDef {
  tool: DrawTool;
  label: string;
  key: string;
  icon: ReactNode;
  tip: string;
}

const TOOLS: ToolDef[] = [
  { tool: "brush", label: "Brush", key: "B", icon: <BrushIcon />, tip: "Freehand brush. Pen pressure changes the width." },
  { tool: "eraser", label: "Eraser", key: "E", icon: <EraserIcon />, tip: "Paint the canvas white again." },
  { tool: "fill", label: "Fill", key: "F", icon: <BucketIcon />, tip: "Flood-fill an area with the current colour." },
  { tool: "picker", label: "Pick colour", key: "I", icon: <PickerIcon />, tip: "Pick a colour from the canvas (or Alt+click with any tool)." },
  { tool: "line", label: "Line", key: "L", icon: <LineIcon />, tip: "Straight line. Hold Shift to snap to 45°." },
  { tool: "rect", label: "Rectangle", key: "R", icon: <RectIcon />, tip: "Rectangle outline. Hold Shift for a square." },
  { tool: "ellipse", label: "Ellipse", key: "O", icon: <EllipseIcon />, tip: "Ellipse outline. Hold Shift for a circle." },
];

export const TOOL_KEYS: Record<string, DrawTool> = Object.fromEntries(
  TOOLS.map((t) => [t.key.toLowerCase(), t.tool])
);

const SMOOTHING_LABELS = ["Off", "Low", "Medium", "High"];

export function cssColor(color: number): string {
  return `#${color.toString(16).padStart(6, "0")}`;
}

interface DrawToolbarProps {
  tools: ToolState;
  onChange: (next: Partial<ToolState>) => void;
  /** A palette colour was clicked (also leaves the eraser/picker). */
  onPaletteColor: (color: number) => void;
  canUndo: boolean;
  canRedo: boolean;
  canClear: boolean;
  onUndo: () => void;
  onRedo: () => void;
  onClear: () => void;
  /** Canvas use, 0..1 (warns near the point cap). */
  fullness: number;
}

export function DrawToolbar({
  tools,
  onChange,
  onPaletteColor,
  canUndo,
  canRedo,
  canClear,
  onUndo,
  onRedo,
  onClear,
  fullness,
}: DrawToolbarProps) {
  return (
    <div className="draw-toolbar">
      <div className="draw-toolbar-row">
        <div className="draw-tool-group" role="toolbar" aria-label="Tools">
          {TOOLS.map((t) => (
            <button
              key={t.tool}
              type="button"
              className={`aero-btn draw-tool-btn ${tools.tool === t.tool ? "is-active" : ""}`}
              aria-pressed={tools.tool === t.tool}
              aria-label={t.label}
              data-tooltip-title={`${t.label} (${t.key})`}
              data-tooltip={t.tip}
              onClick={() => onChange({ tool: t.tool })}
            >
              {t.icon}
            </button>
          ))}
        </div>

        <div className="draw-tool-group draw-size-group">
          {SIZE_PRESETS.map((s) => (
            <button
              key={s}
              type="button"
              className={`aero-btn draw-size-btn ${tools.size === s ? "is-active" : ""}`}
              aria-label={`Brush size ${s}`}
              data-tooltip={`Brush size ${s} px`}
              onClick={() => onChange({ size: s })}
            >
              <span
                className="draw-size-dot"
                style={{ width: Math.max(2, Math.round(s / 3.2)), height: Math.max(2, Math.round(s / 3.2)) }}
              />
            </button>
          ))}
          <input
            type="range"
            className="draw-size-slider"
            min={1}
            max={MAX_DIAMETER_PX}
            value={tools.size}
            aria-label="Brush size"
            data-tooltip="Brush size ([ and ] keys, Ctrl+wheel on the canvas)"
            onChange={(e) => onChange({ size: Number(e.target.value) })}
          />
          <span className="draw-size-label mono">{tools.size}px</span>
        </div>

        <div className="draw-tool-group">
          <label
            className="draw-inline-field"
            data-tooltip-title="Stroke stabilizer"
            data-tooltip="Smooths shaky lines by letting the brush trail the pointer slightly."
          >
            <span>Smooth</span>
            <select
              className="aero-select draw-select"
              value={tools.smoothing}
              onChange={(e) => onChange({ smoothing: Number(e.target.value) })}
            >
              {SMOOTHING_LABELS.map((label, i) => (
                <option key={label} value={i}>
                  {label}
                </option>
              ))}
            </select>
          </label>
          <label
            className="draw-inline-field"
            data-tooltip="Vary the brush width with pen/tablet pressure."
          >
            <input
              type="checkbox"
              checked={tools.pressure}
              onChange={(e) => onChange({ pressure: e.target.checked })}
            />
            <span>Pressure</span>
          </label>
        </div>
      </div>

      <div className="draw-toolbar-row">
        <div
          className="draw-current-color"
          style={{ background: cssColor(tools.color) }}
          data-tooltip={`Current colour ${cssColor(tools.color).toUpperCase()}`}
        />
        <div className="draw-palette" role="listbox" aria-label="Colours">
          {PALETTE.map((c, i) => (
            <button
              key={c}
              type="button"
              role="option"
              aria-selected={tools.color === c}
              className={`draw-swatch ${tools.color === c ? "is-active" : ""}`}
              style={{ background: cssColor(c) }}
              data-tooltip={`${cssColor(c).toUpperCase()}${i < 9 ? ` (${i + 1})` : ""}`}
              onClick={() => onPaletteColor(c)}
            />
          ))}
        </div>
        <label className="aero-btn draw-custom-color" data-tooltip="Choose any colour">
          <input
            type="color"
            value={cssColor(tools.color)}
            onChange={(e) =>
              onChange({ color: parseInt(e.target.value.slice(1), 16) & 0xffffff })
            }
          />
          <span>Custom…</span>
        </label>

        <div className="draw-tool-group draw-history-group">
          {fullness > 0.85 && (
            <span className="draw-full-warn" data-tooltip="The canvas holds a limited number of points per turn.">
              {fullness >= 1 ? "Canvas full" : `Canvas ${Math.round(fullness * 100)}% full`}
            </span>
          )}
          <button
            type="button"
            className="aero-btn draw-tool-btn"
            disabled={!canUndo}
            aria-label="Undo"
            data-tooltip="Undo (Ctrl+Z)"
            onClick={onUndo}
          >
            <UndoIcon />
          </button>
          <button
            type="button"
            className="aero-btn draw-tool-btn"
            disabled={!canRedo}
            aria-label="Redo"
            data-tooltip="Redo (Ctrl+Y / Ctrl+Shift+Z)"
            onClick={onRedo}
          >
            <RedoIcon />
          </button>
          <button
            type="button"
            className="aero-btn draw-tool-btn"
            disabled={!canClear}
            aria-label="Clear canvas"
            data-tooltip="Clear the canvas (undoable)"
            onClick={onClear}
          >
            <TrashIcon />
          </button>
        </div>
      </div>
    </div>
  );
}
