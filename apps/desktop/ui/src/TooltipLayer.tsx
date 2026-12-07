import { useEffect, useLayoutEffect, useRef, useState } from "react";

interface TooltipState {
  target: HTMLElement;
  text: string;
  title: string | null;
}

const INITIAL_DELAY_MS = 300;
const WARM_DELAY_MS = 45;
const WARM_WINDOW_MS = 450;
const VIEWPORT_MARGIN = 8;
const ANCHOR_GAP = 7;

function findTooltipTarget(
  eventTarget: EventTarget | null,
  clientX: number,
  clientY: number
): HTMLElement | null {
  if (eventTarget instanceof Element) {
    const direct = eventTarget.closest<HTMLElement>("[data-tooltip]");
    if (direct && direct.dataset.tooltip?.trim()) {
      return direct;
    }
  }
  // Disabled buttons do not receive pointermove directly; check the topmost element at cursor.
  if (typeof document.elementsFromPoint === "function") {
    const hit = document.elementsFromPoint(clientX, clientY)[0];
    if (hit instanceof Element) {
      const viaHit = hit.closest<HTMLElement>("[data-tooltip]");
      if (viaHit && viaHit.dataset.tooltip?.trim()) {
        return viaHit;
      }
    }
  }
  return null;
}

/**
 * Global Windows 7 Dark Aero tooltip renderer (strictly zero animations).
 * Attach `data-tooltip="..."` (and optionally `data-tooltip-title="..."`) to any element,
 * including disabled controls, to display a crisp viewport-clamped Aero tooltip.
 */
export function TooltipLayer() {
  const [active, setActive] = useState<TooltipState | null>(null);
  const [coords, setCoords] = useState<{ left: number; top: number }>({ left: -9999, top: -9999 });

  const tipRef = useRef<HTMLDivElement | null>(null);
  const pendingTargetRef = useRef<HTMLElement | null>(null);
  const timerRef = useRef<number | null>(null);
  const lastVisibleAtRef = useRef<number>(0);

  useEffect(() => {
    const clearTimer = () => {
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
        timerRef.current = null;
      }
    };

    const hideNow = () => {
      clearTimer();
      pendingTargetRef.current = null;
      setActive((prev) => {
        if (prev) lastVisibleAtRef.current = Date.now();
        return null;
      });
    };

    const scheduleShow = (el: HTMLElement, immediate = false) => {
      const text = el.dataset.tooltip?.trim() ?? "";
      if (!text) {
        hideNow();
        return;
      }
      const title = el.dataset.tooltipTitle?.trim() || null;

      if (pendingTargetRef.current === el) {
        // Keep text live if an active tooltip updates dynamically (e.g. mic dB / RTT).
        setActive((prev) =>
          prev && prev.target === el && (prev.text !== text || prev.title !== title)
            ? { target: el, text, title }
            : prev
        );
        return;
      }

      clearTimer();
      pendingTargetRef.current = el;

      const warm = Date.now() - lastVisibleAtRef.current < WARM_WINDOW_MS;
      const delay = immediate ? 0 : warm ? WARM_DELAY_MS : INITIAL_DELAY_MS;

      if (delay === 0) {
        setActive({ target: el, text, title });
        lastVisibleAtRef.current = Date.now();
      } else {
        timerRef.current = window.setTimeout(() => {
          timerRef.current = null;
          if (pendingTargetRef.current === el && el.isConnected) {
            const liveText = el.dataset.tooltip?.trim() ?? "";
            const liveTitle = el.dataset.tooltipTitle?.trim() || null;
            if (liveText) {
              setActive({ target: el, text: liveText, title: liveTitle });
              lastVisibleAtRef.current = Date.now();
            }
          }
        }, delay);
      }
    };

    const onPointerMove = (e: PointerEvent) => {
      if (e.buttons !== 0) {
        hideNow();
        return;
      }
      const hit = findTooltipTarget(e.target, e.clientX, e.clientY);
      if (!hit) {
        if (pendingTargetRef.current !== null) hideNow();
        return;
      }
      scheduleShow(hit);
    };

    const onFocusIn = (e: FocusEvent) => {
      const el = e.target instanceof HTMLElement ? e.target : null;
      if (!el) return;
      // Only show on keyboard focus so mouse clicks do not leave lingering tooltips.
      if (el.matches(":focus-visible")) {
        const hit = el.closest<HTMLElement>("[data-tooltip]");
        if (hit && hit.dataset.tooltip?.trim()) {
          scheduleShow(hit, false);
        }
      }
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") hideNow();
    };

    const onDocLeave = (e: MouseEvent) => {
      if (e.relatedTarget === null) hideNow();
    };

    window.addEventListener("pointermove", onPointerMove, { passive: true });
    window.addEventListener("pointerdown", hideNow, true);
    window.addEventListener("wheel", hideNow, { capture: true, passive: true });
    window.addEventListener("scroll", hideNow, { capture: true, passive: true });
    window.addEventListener("focusin", onFocusIn, true);
    window.addEventListener("focusout", hideNow, true);
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("contextmenu", hideNow, true);
    window.addEventListener("blur", hideNow);
    document.addEventListener("mouseout", onDocLeave);

    return () => {
      clearTimer();
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerdown", hideNow, true);
      window.removeEventListener("wheel", hideNow, true);
      window.removeEventListener("scroll", hideNow, true);
      window.removeEventListener("focusin", onFocusIn, true);
      window.removeEventListener("focusout", hideNow, true);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("contextmenu", hideNow, true);
      window.removeEventListener("blur", hideNow);
      document.removeEventListener("mouseout", onDocLeave);
    };
  }, []);

  useLayoutEffect(() => {
    if (!active || !tipRef.current) return;
    if (!active.target.isConnected) {
      setActive(null);
      return;
    }

    const anchor = active.target.getBoundingClientRect();
    const tip = tipRef.current.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;

    let left = anchor.left + anchor.width / 2 - tip.width / 2;
    left = Math.max(VIEWPORT_MARGIN, Math.min(left, vw - tip.width - VIEWPORT_MARGIN));

    let top = anchor.bottom + ANCHOR_GAP;
    if (top + tip.height > vh - VIEWPORT_MARGIN) {
      const above = anchor.top - tip.height - ANCHOR_GAP;
      top = above >= VIEWPORT_MARGIN ? above : Math.max(VIEWPORT_MARGIN, vh - tip.height - VIEWPORT_MARGIN);
    }

    setCoords({ left: Math.round(left), top: Math.round(top) });
  }, [active]);

  if (!active) return null;

  return (
    <div
      ref={tipRef}
      role="tooltip"
      className="aero-tooltip"
      style={{ left: coords.left, top: coords.top }}
    >
      {active.title && <div className="aero-tooltip-title">{active.title}</div>}
      <div className="aero-tooltip-body">{active.text}</div>
    </div>
  );
}
