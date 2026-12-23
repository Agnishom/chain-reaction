// The animation of a move, as a pure function of the engine's report: the frames to show, how
// long to show each, and the board to rest on. The board view plays it; explainers can too.
//
// A move is shown as the chip being added, then each wave of its stabilization. The first waves,
// where the eye is, are slow, and later ones speed up. A move never animates for longer than
// `MOVE_CAP_MS`: playback then snaps to the final board, which is always the engine's. This also
// bounds a stabilization that never ends, of which only a prefix is shown.

import type { MoveReport } from "./engine";
import { type Frame, NO_VERTICES, restingFrame } from "./frame";

/** Whether the player asked for reduced motion. */
export type Motion = "full" | "reduced";

/** A frame and how long it is shown, in milliseconds. */
export interface Step {
  readonly frame: Frame;
  readonly duration: number;
}

/** The animation of a move. */
export interface Timeline {
  /** The frames to show, in order; a prefix of the chip being added and the waves. */
  readonly steps: readonly Step[];
  /** The board after the move, shown when the steps are over or skipped. */
  readonly final: Frame;
}

/** The longest a move animates, in milliseconds. */
export const MOVE_CAP_MS = 5000;

/** How long the chip being added is shown. */
function placeDuration(motion: Motion): number {
  switch (motion) {
    case "full":
      return 150;
    case "reduced":
      return 400;
  }
}

/**
 * How long wave `index` (from 0) is shown: a ramp down to 60 ms. With reduced motion, a wave is a
 * still picture held long enough to be read, and never flashes faster than about twice a second.
 */
function waveDuration(index: number, motion: Motion): number {
  switch (motion) {
    case "full":
      return Math.max(60, 300 * 0.85 ** index);
    case "reduced":
      return 400;
  }
}

/** The longest prefix of `steps` that lasts at most `cap` milliseconds. */
function withinCap(steps: readonly Step[], cap: number): readonly Step[] {
  const ends = steps.reduce<number[]>((acc, step) => {
    acc.push((acc.at(-1) ?? 0) + step.duration);
    return acc;
  }, []);
  const shown = ends.findIndex((end) => end > cap);
  return shown === -1 ? steps : steps.slice(0, shown);
}

/** The animation of the move that `report` describes. */
export function timeline(report: MoveReport, motion: Motion): Timeline {
  const placed = report.vertex;
  const steps: Step[] = [
    {
      frame: { ...report.placed, fired: NO_VERTICES, captured: NO_VERTICES, placed },
      duration: placeDuration(motion),
    },
    ...report.waves.map((wave, index) => ({
      frame: {
        ...wave.after,
        fired: new Set(wave.fired),
        captured: new Set(wave.captured),
        placed,
      },
      duration: waveDuration(index, motion),
    })),
  ];
  return { steps: withinCap(steps, MOVE_CAP_MS), final: restingFrame(report.view, placed) };
}
