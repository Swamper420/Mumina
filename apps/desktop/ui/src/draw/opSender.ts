import { drawGameRequest } from "../ipc";
import type { DrawOp } from "../types";
import { MAX_OPS_PER_BATCH, MAX_POINTS_PER_OP } from "./surface";

/** Batching interval for outgoing drawing ops (≈30 updates per second for viewers). */
const FLUSH_MS = 30;

/**
 * Serialized, batched sender for the drawer's ops. Batches go out strictly one after another
 * (Tauri may run concurrent `invoke`s out of order), and consecutive stroke points are merged
 * into one op while that keeps the canvas result identical.
 */
export class OpSender {
  private queue: DrawOp[] = [];
  private timer: number | null = null;
  private inFlight: Promise<void> | null = null;

  constructor(private readonly onError: (message: string) => void) {}

  push(op: DrawOp): void {
    const last = this.queue[this.queue.length - 1];
    if (
      op.op === "extend" &&
      last &&
      (last.op === "extend" || last.op === "stroke") &&
      (last.points.length + op.points.length) / 3 <= MAX_POINTS_PER_OP
    ) {
      // Stroke+Extend == Stroke with the points appended (same canvas, same point count).
      last.points = last.points.concat(op.points);
    } else {
      this.queue.push(
        op.op === "stroke" || op.op === "extend" ? { ...op, points: op.points.slice() } : op
      );
    }
    this.schedule();
  }

  private schedule(): void {
    if (this.timer === null && this.inFlight === null) {
      this.timer = window.setTimeout(() => {
        this.timer = null;
        void this.flush();
      }, FLUSH_MS);
    }
  }

  private async flush(): Promise<void> {
    if (this.inFlight || this.queue.length === 0) return;
    const ops = this.queue.splice(0, MAX_OPS_PER_BATCH);
    this.inFlight = drawGameRequest({ kind: "draw", ops }).catch((err: unknown) =>
      this.onError(String(err))
    );
    await this.inFlight;
    this.inFlight = null;
    if (this.queue.length > 0) this.schedule();
  }

  /** Resolve once everything queued so far has been handed to the controller. */
  async drain(): Promise<void> {
    if (this.timer !== null) {
      window.clearTimeout(this.timer);
      this.timer = null;
    }
    while (this.inFlight || this.queue.length > 0) {
      if (this.inFlight) await this.inFlight;
      else await this.flush();
    }
  }

  /** Forget unsent ops (the turn changed). */
  discard(): void {
    this.queue = [];
  }
}
