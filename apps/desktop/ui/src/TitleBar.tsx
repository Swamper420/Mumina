import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState, type MouseEvent } from "react";
import {
  BrandIcon,
  CloseIcon,
  MaximizeIcon,
  MinimizeIcon,
  RestoreIcon,
} from "./Icons";
import { isTauriRuntime } from "./ipc";

type ResizeDirection =
  | "North"
  | "South"
  | "East"
  | "West"
  | "NorthWest"
  | "NorthEast"
  | "SouthWest"
  | "SouthEast";

interface TitleBarProps {
  subtitle: string | null;
  windowTitle: string;
  onWindowStateChange?: (state: { maximized: boolean; focused: boolean }) => void;
}

const RESIZE_HANDLES: { dir: ResizeDirection; className: string }[] = [
  { dir: "North", className: "win-resize win-resize-n" },
  { dir: "South", className: "win-resize win-resize-s" },
  { dir: "East", className: "win-resize win-resize-e" },
  { dir: "West", className: "win-resize win-resize-w" },
  { dir: "NorthWest", className: "win-resize win-resize-nw" },
  { dir: "NorthEast", className: "win-resize win-resize-ne" },
  { dir: "SouthWest", className: "win-resize win-resize-sw" },
  { dir: "SouthEast", className: "win-resize win-resize-se" },
];

/**
 * Cross-platform Windows 7 Dark Aero window titlebar + frameless edge resize handles.
 * Replaces native OS decorations uniformly on Linux (X11/Wayland), Windows, and macOS.
 */
export function TitleBar({ subtitle, windowTitle, onWindowStateChange }: TitleBarProps) {
  const [isMaximized, setIsMaximized] = useState(false);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [isFocused, setIsFocused] = useState(true);

  useEffect(() => {
    document.title = windowTitle;
    if (!isTauriRuntime()) return;
    void getCurrentWindow().setTitle(windowTitle).catch(() => {});
  }, [windowTitle]);

  useEffect(() => {
    onWindowStateChange?.({ maximized: isMaximized, focused: isFocused });
  }, [isMaximized, isFocused, onWindowStateChange]);

  useEffect(() => {
    if (!isTauriRuntime()) {
      const onFocus = () => setIsFocused(true);
      const onBlur = () => setIsFocused(false);
      window.addEventListener("focus", onFocus);
      window.addEventListener("blur", onBlur);
      return () => {
        window.removeEventListener("focus", onFocus);
        window.removeEventListener("blur", onBlur);
      };
    }

    let mounted = true;
    const appWindow = getCurrentWindow();
    let unlistenResize: (() => void) | undefined;
    let unlistenFocus: (() => void) | undefined;

    const syncWindowState = async () => {
      try {
        const [max, fs, foc] = await Promise.all([
          appWindow.isMaximized(),
          appWindow.isFullscreen(),
          appWindow.isFocused(),
        ]);
        if (!mounted) return;
        setIsMaximized(max);
        setIsFullscreen(fs);
        setIsFocused(foc);
      } catch {
        // Ignore transient window query failures during shutdown.
      }
    };

    void syncWindowState();

    void appWindow
      .onResized(() => {
        void Promise.all([appWindow.isMaximized(), appWindow.isFullscreen()])
          .then(([max, fs]) => {
            if (!mounted) return;
            setIsMaximized(max);
            setIsFullscreen(fs);
          })
          .catch(() => {});
      })
      .then((fn) => {
        if (mounted) unlistenResize = fn;
        else fn();
      });

    void appWindow
      .onFocusChanged(({ payload }) => {
        if (mounted) setIsFocused(payload);
      })
      .then((fn) => {
        if (mounted) unlistenFocus = fn;
        else fn();
      });

    return () => {
      mounted = false;
      unlistenResize?.();
      unlistenFocus?.();
    };
  }, []);

  const handleMinimize = () => {
    if (!isTauriRuntime()) return;
    void getCurrentWindow().minimize().catch(() => {});
  };

  const handleToggleMaximize = () => {
    if (!isTauriRuntime()) {
      setIsMaximized((prev) => !prev);
      return;
    }
    const appWindow = getCurrentWindow();
    void appWindow
      .toggleMaximize()
      .then(() => appWindow.isMaximized())
      .then((max) => setIsMaximized(max))
      .catch(() => {});
  };

  const handleClose = () => {
    if (!isTauriRuntime()) return;
    void getCurrentWindow().close().catch(() => {});
  };

  const handleResizeStart = (dir: ResizeDirection) => (e: MouseEvent<HTMLDivElement>) => {
    if (e.button !== 0 || !isTauriRuntime()) return;
    e.preventDefault();
    e.stopPropagation();
    void getCurrentWindow().startResizeDragging(dir).catch(() => {});
  };

  return (
    <>
      <div
        className={`aero-window-titlebar ${isFocused ? "" : "is-unfocused"}`}
        data-tauri-drag-region
      >
        <div
          className="aero-window-titlebar-left"
          data-tauri-drag-region
          data-tooltip-title="Mumina"
          data-tooltip="Drag titlebar to move window · Double-click to maximize or restore"
        >
          <BrandIcon size={15} className="aero-window-icon" />
          <span className="aero-window-title">Mumina</span>
          {subtitle && (
            <>
              <span className="aero-window-sep">—</span>
              <span className="aero-window-subtitle">{subtitle}</span>
            </>
          )}
        </div>

        <div className="aero-window-drag-spacer" data-tauri-drag-region />

        <div
          className="aero-window-controls"
          onMouseDown={(e) => e.stopPropagation()}
        >
          <button
            type="button"
            className="aero-win-btn"
            aria-label="Minimize"
            data-tooltip="Minimize window"
            onClick={handleMinimize}
          >
            <MinimizeIcon size={10} />
          </button>
          <button
            type="button"
            className="aero-win-btn"
            aria-label={isMaximized ? "Restore" : "Maximize"}
            data-tooltip={isMaximized ? "Restore down" : "Maximize window"}
            onClick={handleToggleMaximize}
          >
            {isMaximized ? <RestoreIcon size={10} /> : <MaximizeIcon size={10} />}
          </button>
          <button
            type="button"
            className="aero-win-btn aero-win-btn-close"
            aria-label="Close"
            data-tooltip="Close Mumina"
            onClick={handleClose}
          >
            <CloseIcon size={10} />
          </button>
        </div>
      </div>

      {!isMaximized && !isFullscreen &&
        RESIZE_HANDLES.map((h) => (
          <div
            key={h.dir}
            className={h.className}
            onMouseDown={handleResizeStart(h.dir)}
          />
        ))}
    </>
  );
}
