// The animation of a move, as a pure function of the engine's report: the frames to show, how
// long to show each, and the board to rest on. The board view plays it; explainers can too.
//
// A move is shown as the chip being added, then each wave of its stabilization. The first waves,
// where the eye is, are slow, and later ones speed up. A move never animates for longer than
// `MOVE_CAP_MS`: playback then snaps to the final board, which is always the engine's. A
// stabilization that never ends is reported up to the board on which the engine found so, which
// is its final board; the waves after it, the reaction, come one at a time from the engine's
// cursor, each shown as `reactionStep` says, at a steady pace (see match.svelte.ts).

import type { MoveReport, Vertex, Wave } from "./engine";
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

/** The frame after `wave` of the move at `placed`. */
function waveFrame(wave: Wave, placed: Vertex): Frame {
  return { ...wave.after, fired: new Set(wave.fired), captured: new Set(wave.captured), placed };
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
      frame: waveFrame(wave, placed),
      duration: waveDuration(index, motion),
    })),
  ];
  return { steps: withinCap(steps, MOVE_CAP_MS), final: restingFrame(report.view, placed) };
}

/**
 * How long each wave of a reaction is shown. The reaction goes on without end, so it keeps a
 * steady pace that the eye can follow, the loop included: slower than any wave of a move, and
 * longer than the flash of a vertex that fires (320 ms, see BoardView), which then plays out in
 * full each time; so a vertex flashes at most two and a half times a second, below the three
 * flashes a second of WCAG's 2.3.1.
 */
export const REACTION_WAVE_MS = 400;

/**
 * The step of `wave`, a wave of the reaction of the move at `placed`, a move that never ends:
 * shown as a wave of the move, for `REACTION_WAVE_MS`. Only with full motion; with reduced
 * motion, the reaction is not shown.
 */
export function reactionStep(wave: Wave, placed: Vertex): Step {
  return { frame: waveFrame(wave, placed), duration: REACTION_WAVE_MS };
}
