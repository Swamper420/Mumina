import { useEffect, useRef, useState, type PointerEvent } from "react";
import { suggestVadThresholds } from "./ipc";
import type { VadCalibrationResult, VoiceTelemetry } from "./types";

const METER_MIN_DB = -80;
const METER_MAX_DB = 0;
const SCALE_TICKS_DB = [-80, -60, -40, -20, 0];
const RECENT_MAX_WINDOW_MS = 2000;
const WARMUP_MS = 500;
const QUIET_PHASE_MS = 3000;
const SPEAK_PHASE_MS = 4000;
/** Gap used when dragging the open marker and no wider gap was configured. */
const MIN_HYSTERESIS_DB = 3;

type CalibrationPhase =
  | { kind: "idle" }
  | { kind: "quiet"; startedAt: number }
  | { kind: "speak"; startedAt: number }
  | { kind: "computing" }
  | { kind: "done"; result: VadCalibrationResult }
  | { kind: "error"; message: string };

interface VadHelperProps {
  openDb: number;
  closeDb: number;
  holdMs: number;
  telemetry: VoiceTelemetry;
  /** Levels are flowing (mic self-test running or voice engine active in a channel). */
  levelsLive: boolean;
  micTestActive: boolean;
  micTestPlayback: boolean;
  onSetMicTest: (enabled: boolean, playback: boolean) => Promise<void>;
  onThresholdsChange: (openDb: number, closeDb: number) => void;
}

function dbToPct(db: number): number {
  if (!Number.isFinite(db)) return 0;
  const clamped = Math.max(METER_MIN_DB, Math.min(METER_MAX_DB, db));
  return ((clamped - METER_MIN_DB) / (METER_MAX_DB - METER_MIN_DB)) * 100;
}

function pctToDb(pct: number): number {
  const clamped = Math.max(0, Math.min(100, pct));
  return Math.round(METER_MIN_DB + (clamped / 100) * (METER_MAX_DB - METER_MIN_DB));
}

function qualityMessage(result: VadCalibrationResult): string {
  const sep = (result.speech_level_db - result.noise_floor_db).toFixed(0);
  switch (result.quality) {
    case "good":
      return `Calibrated: your voice is ${sep} dB above background noise. Thresholds applied — press Save to keep them.`;
    case "low_separation":
      return `Your voice is only ${sep} dB above background noise. Thresholds applied, but VAD may cut words or pick up noise — consider enabling noise cancellation, moving the mic closer, or using Push-to-Talk.`;
    case "no_speech_detected":
      return "No speech detected during the speaking step. Check the selected input device and input volume, then try again.";
  }
}

/**
 * Visual Voice Activation helper: live mic level vs. draggable open/close thresholds, a
 * "would transmit" preview evaluated against the *unsaved* draft values, and a two-step
 * auto-calibration (stay quiet, then speak) whose math lives in `mumina-client-core`.
 */
export function VadHelper({
  openDb,
  closeDb,
  holdMs,
  telemetry,
  levelsLive,
  micTestActive,
  micTestPlayback,
  onSetMicTest,
  onThresholdsChange,
}: VadHelperProps) {
  const [phase, setPhase] = useState<CalibrationPhase>({ kind: "idle" });
  const [now, setNow] = useState(() => Date.now());
  const [gateOpen, setGateOpen] = useState(false);
  const [recentMaxDb, setRecentMaxDb] = useState<number>(-100);
  const [busy, setBusy] = useState(false);
  const [micError, setMicError] = useState<string | null>(null);

  const gateRef = useRef({ open: false, lastAboveCloseMs: 0 });
  const historyRef = useRef<Array<{ t: number; db: number }>>([]);
  const quietSamplesRef = useRef<number[]>([]);
  const speakSamplesRef = useRef<number[]>([]);
  const priorMicTestRef = useRef<{ active: boolean; playback: boolean } | null>(null);
  const draggingRef = useRef(false);
  const meterRef = useRef<HTMLDivElement | null>(null);

  const level = telemetry.input_level_db;
  const calibrating = phase.kind === "quiet" || phase.kind === "speak";

  // Per-telemetry-frame: gate preview, recent max, and calibration sampling.
  useEffect(() => {
    const t = Date.now();
    if (!levelsLive) {
      gateRef.current = { open: false, lastAboveCloseMs: 0 };
      historyRef.current = [];
      setGateOpen(false);
      setRecentMaxDb(-100);
      return;
    }

    // Mirror `mumina_audio::VadGate`: open at >= open threshold, stay open while >= close,
    // then keep transmitting for the hold time before closing.
    const gate = gateRef.current;
    if (gate.open) {
      if (level >= closeDb) {
        gate.lastAboveCloseMs = t;
      } else if (t - gate.lastAboveCloseMs > holdMs) {
        gate.open = false;
      }
    } else if (level >= openDb) {
      gate.open = true;
      gate.lastAboveCloseMs = t;
    }
    setGateOpen(gate.open);

    const hist = historyRef.current;
    hist.push({ t, db: level });
    while (hist.length > 0 && t - hist[0].t > RECENT_MAX_WINDOW_MS) hist.shift();
    setRecentMaxDb(hist.reduce((m, s) => Math.max(m, s.db), -100));

    if (phase.kind === "quiet" && t - phase.startedAt >= WARMUP_MS) {
      quietSamplesRef.current.push(level);
    } else if (phase.kind === "speak" && t - phase.startedAt >= WARMUP_MS) {
      speakSamplesRef.current.push(level);
    }
    // Deliberately keyed on telemetry arrival only: each frame reads the current thresholds.
  }, [telemetry, levelsLive]);

  const restoreMicTest = async () => {
    const prior = priorMicTestRef.current;
    priorMicTestRef.current = null;
    if (!prior) return;
    try {
      await onSetMicTest(prior.active, prior.playback);
    } catch {
      // Restoring the previous meter mode is best-effort.
    }
  };

  // Countdown ticker + phase transitions while calibrating.
  useEffect(() => {
    if (!calibrating) return;
    const id = window.setInterval(() => {
      const t = Date.now();
      setNow(t);
      if (phase.kind === "quiet" && t - phase.startedAt >= QUIET_PHASE_MS) {
        speakSamplesRef.current = [];
        setPhase({ kind: "speak", startedAt: t });
      } else if (phase.kind === "speak" && t - phase.startedAt >= SPEAK_PHASE_MS) {
        setPhase({ kind: "computing" });
        void suggestVadThresholds(quietSamplesRef.current, speakSamplesRef.current)
          .then((result) => {
            if (result.quality !== "no_speech_detected") {
              onThresholdsChange(result.open_threshold_db, result.close_threshold_db);
            }
            setPhase({ kind: "done", result });
          })
          .catch((err: unknown) => setPhase({ kind: "error", message: String(err) }))
          .finally(() => void restoreMicTest());
      }
    }, 100);
    return () => window.clearInterval(id);
  }, [phase, calibrating]);

  const startCalibration = async () => {
    setMicError(null);
    setBusy(true);
    try {
      // Calibrate on a silent meter: never play the mic through speakers (feedback) and
      // never transmit to the channel while the user is told to speak.
      priorMicTestRef.current = { active: micTestActive, playback: micTestPlayback };
      if (!micTestActive || micTestPlayback) {
        await onSetMicTest(true, false);
      }
      quietSamplesRef.current = [];
      speakSamplesRef.current = [];
      const t = Date.now();
      setNow(t);
      setPhase({ kind: "quiet", startedAt: t });
    } catch (err) {
      priorMicTestRef.current = null;
      setPhase({ kind: "error", message: String(err) });
    } finally {
      setBusy(false);
    }
  };

  const cancelCalibration = () => {
    setPhase({ kind: "idle" });
    void restoreMicTest();
  };

  const toggleMeter = async () => {
    setMicError(null);
    setBusy(true);
    try {
      await onSetMicTest(!micTestActive, false);
    } catch (err) {
      setMicError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const toggleHearMyself = async (checked: boolean) => {
    setMicError(null);
    try {
      await onSetMicTest(true, checked);
    } catch (err) {
      setMicError(String(err));
    }
  };

  const setOpenFromPointer = (clientX: number) => {
    const el = meterRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0) return;
    const nextOpen = pctToDb(((clientX - rect.left) / rect.width) * 100);
    const gap = Math.max(MIN_HYSTERESIS_DB, openDb - closeDb);
    onThresholdsChange(nextOpen, Math.max(METER_MIN_DB, nextOpen - gap));
  };

  const onMeterPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (calibrating) return;
    draggingRef.current = true;
    e.currentTarget.setPointerCapture(e.pointerId);
    setOpenFromPointer(e.clientX);
  };
  const onMeterPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (draggingRef.current) setOpenFromPointer(e.clientX);
  };
  const onMeterPointerUp = (e: PointerEvent<HTMLDivElement>) => {
    draggingRef.current = false;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
  };

  const openPct = dbToPct(openDb);
  const closePct = dbToPct(closeDb);

  let calibrationText: string | null = null;
  if (phase.kind === "quiet") {
    const left = Math.max(0, Math.ceil((QUIET_PHASE_MS - (now - phase.startedAt)) / 1000));
    calibrationText = `Step 1 of 2: Stay quiet — measuring background noise... ${left}s`;
  } else if (phase.kind === "speak") {
    const left = Math.max(0, Math.ceil((SPEAK_PHASE_MS - (now - phase.startedAt)) / 1000));
    calibrationText = `Step 2 of 2: Speak normally (e.g. count from one to ten)... ${left}s`;
  } else if (phase.kind === "computing") {
    calibrationText = "Calculating thresholds...";
  }

  return (
    <div className="vad-helper">
      <div className="vad-helper-status">
        <span
          className={`led ${!levelsLive ? "led-offline" : gateOpen ? "led-online" : "led-danger"}`}
        />
        <strong>
          {!levelsLive ? "Meter off" : gateOpen ? "Would transmit" : "Silent (not transmitting)"}
        </strong>
        <span className="mono vad-helper-readout">
          {levelsLive ? `Mic ${level.toFixed(1)} dBFS` : "—"} | Open {openDb} / Close {closeDb}{" "}
          dBFS
        </span>
      </div>

      <div
        ref={meterRef}
        className={`vad-meter ${calibrating ? "is-locked" : ""}`}
        data-tooltip="Click or drag horizontally to adjust the Voice Activation open threshold"
        onPointerDown={onMeterPointerDown}
        onPointerMove={onMeterPointerMove}
        onPointerUp={onMeterPointerUp}
        onPointerCancel={onMeterPointerUp}
      >
        <div className="vad-zone vad-zone-silent" style={{ left: 0, width: `${closePct}%` }} />
        <div
          className="vad-zone vad-zone-hold"
          style={{ left: `${closePct}%`, width: `${Math.max(0, openPct - closePct)}%` }}
        />
        <div
          className="vad-zone vad-zone-speech"
          style={{ left: `${openPct}%`, width: `${100 - openPct}%` }}
        />
        {levelsLive && (
          <>
            <div
              className={`vad-meter-level ${gateOpen ? "is-open" : ""}`}
              style={{ width: `${dbToPct(level)}%` }}
            />
            <div
              className="vad-meter-recent"
              style={{ left: `${dbToPct(recentMaxDb)}%` }}
              data-tooltip="Peak microphone level seen in the last 2 seconds"
            />
          </>
        )}
        <div
          className="vad-marker vad-marker-close"
          style={{ left: `${closePct}%` }}
        />
        <div
          className="vad-marker vad-marker-open"
          style={{ left: `${openPct}%` }}
        />
      </div>
      <div className="vad-scale mono">
        {SCALE_TICKS_DB.map((db) => (
          <span key={db} style={{ left: `${dbToPct(db)}%` }}>
            {db}
          </span>
        ))}
      </div>

      <div className="vad-helper-legend">
        <span>
          <i className="vad-swatch vad-zone-silent" /> Ignored
        </span>
        <span>
          <i className="vad-swatch vad-zone-hold" /> Keeps talking open
        </span>
        <span>
          <i className="vad-swatch vad-zone-speech" /> Starts transmitting
        </span>
      </div>

      <div className="field-inline vad-helper-actions">
        {calibrating || phase.kind === "computing" ? (
          <button
            type="button"
            className="aero-btn"
            data-tooltip="Abort automatic threshold calibration"
            onClick={cancelCalibration}
          >
            Cancel Calibration
          </button>
        ) : (
          <button
            type="button"
            className="aero-btn aero-btn-primary"
            disabled={busy}
            data-tooltip="Measure 3s of room silence and 4s of normal speech to recommend ideal open/close VAD thresholds"
            onClick={() => void startCalibration()}
          >
            Auto-Calibrate...
          </button>
        )}
        <button
          type="button"
          className={`aero-btn ${micTestActive ? "is-active" : ""}`}
          disabled={busy || calibrating}
          data-tooltip="Toggle live silent microphone metering to preview when VAD would open"
          onClick={() => void toggleMeter()}
        >
          {micTestActive ? "Stop Level Meter" : "Start Level Meter"}
        </button>
        <label
          className="checkbox-label"
          data-tooltip="Route post-denoiser mic audio to your headphones so you can hear yourself while adjusting VAD"
        >
          <input
            type="checkbox"
            disabled={!micTestActive || calibrating}
            checked={micTestActive && micTestPlayback}
            onChange={(e) => void toggleHearMyself(e.target.checked)}
          />
          Hear myself (use headphones)
        </label>
      </div>

      {calibrationText && <div className="vad-helper-note is-active">{calibrationText}</div>}
      {phase.kind === "done" && (
        <div
          className={`vad-helper-note ${phase.result.quality === "good" ? "is-good" : "is-warn"}`}
        >
          {qualityMessage(phase.result)}
          <span className="mono">
            {" "}
            (noise {phase.result.noise_floor_db.toFixed(1)} dB, voice{" "}
            {phase.result.speech_level_db.toFixed(1)} dB)
          </span>
        </div>
      )}
      {phase.kind === "error" && <div className="voice-audio-warn">{phase.message}</div>}
      {micError && <div className="voice-audio-warn">{micError}</div>}
      {!levelsLive && phase.kind === "idle" && (
        <div className="vad-helper-note">
          Start the level meter (or Auto-Calibrate) and talk: the bar must cross the green marker
          when you speak and stay left of the amber marker when you are quiet. Click or drag the
          meter to move the threshold.
        </div>
      )}
    </div>
  );
}
