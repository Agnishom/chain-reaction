import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import {
  arbitraryReport,
  arbitraryReportOfSize,
  arbitrarySize,
  arbitraryWave,
} from "./arbitraries.test-support";
import type { MoveReport } from "./engine";
import type { Frame } from "./frame";
import {
  MOVE_CAP_MS,
  type Motion,
  REACTION_WAVE_MS,
  type Step,
  reactionStep,
  timeline,
} from "./timeline";

const motions: readonly Motion[] = ["full", "reduced"];
const arbitraryMotion = fc.constantFrom(...motions);

/** A frame as plain data. */
interface Plain {
  readonly contents: unknown;
  readonly players: unknown;
  readonly fired: number[];
  readonly captured: number[];
}

/** Every frame of a move, uncapped: the chip being added, then each wave. */
function allFrames(report: MoveReport): Plain[] {
  return [
    { ...report.placed, fired: [], captured: [] },
    ...report.waves.map((wave) => ({
      ...wave.after,
      fired: wave.fired,
      captured: wave.captured,
    })),
  ];
}

/** A frame in the shape of `allFrames`. */
function plain(frame: Frame): Plain {
  return {
    contents: frame.contents,
    players: frame.players,
    fired: [...frame.fired].sort((a, b) => a - b),
    captured: [...frame.captured].sort((a, b) => a - b),
  };
}

/** The same move with only its first `count` waves. */
function withWaves(report: MoveReport, count: number): MoveReport {
  return { ...report, waves: report.waves.slice(0, count) };
}

function total(steps: readonly Step[]): number {
  return steps.reduce((sum, step) => sum + step.duration, 0);
}

/** Reports with long stabilizations: one wave repeated up to 5000 times. */
const longReports = arbitrarySize.chain((size) =>
  arbitraryReport(
    size,
    fc
      .tuple(arbitraryWave(size), fc.integer({ min: 0, max: 5000 }))
      .map(([wave, count]) => Array.from({ length: count }, () => wave)),
  ),
);

/** Reports with short and long stabilizations. */
const reports = fc.oneof(arbitraryReportOfSize(80), longReports);

describe("timeline", () => {
  it("lasts at most the cap", async () => {
    await fc.assert(
      fc.property(reports, arbitraryMotion, (report, motion) => {
        expect(total(timeline(report, motion).steps)).toBeLessThanOrEqual(MOVE_CAP_MS);
      }),
    );
  });

  it("ends on the engine's final board, capped or not", async () => {
    await fc.assert(
      fc.property(reports, arbitraryMotion, (report, motion) => {
        const { final } = timeline(report, motion);
        expect(final.contents).toEqual(report.view.cells.map((cell) => cell.content));
        expect(final.players).toEqual(report.view.players);
        expect(final.fired.size).toBe(0);
        expect(final.captured.size).toBe(0);
        expect(final.placed).toBe(report.vertex);
      }),
    );
  });

  it("shows a prefix of the move's frames, in order, with the move's vertex marked", async () => {
    await fc.assert(
      fc.property(reports, arbitraryMotion, (report, motion) => {
        const { steps } = timeline(report, motion);
        const frames = allFrames(report);
        expect(steps.length).toBeGreaterThan(0);
        expect(steps.map((step) => plain(step.frame))).toEqual(frames.slice(0, steps.length));
        expect(steps.every((step) => step.frame.placed === report.vertex)).toBe(true);
      }),
    );
  });

  it("cuts the frames only where the next one would pass the cap", async () => {
    await fc.assert(
      fc.property(reports, arbitraryMotion, (report, motion) => {
        const shown = timeline(report, motion).steps.length;
        if (shown <= report.waves.length) {
          // The frames shown fit whole, and adding the next one alone cuts it again.
          const fitting = timeline(withWaves(report, shown - 1), motion).steps;
          expect(fitting).toHaveLength(shown);
          expect(timeline(withWaves(report, shown), motion).steps).toHaveLength(shown);
        }
      }),
      { numRuns: 50 },
    );
  });

  it("shows a bounded prefix of an endless stabilization", async () => {
    await fc.assert(
      fc.property(longReports, arbitraryMotion, (report, motion) => {
        const endless: MoveReport = { ...report, settling: { kind: "endless" } };
        const { steps } = timeline(endless, motion);
        // Every wave lasts at least 60 ms.
        expect(steps.length).toBeLessThanOrEqual(1 + Math.floor(MOVE_CAP_MS / 60));
      }),
      { numRuns: 30 },
    );
  });

  it("shows a reaction's waves as a move's waves, at a steady pace slower than any of them", async () => {
    await fc.assert(
      fc.property(arbitraryReportOfSize(80), (report) => {
        const { steps } = timeline(report, "full");
        const waves = steps.slice(1);
        const reaction = report.waves
          .slice(0, waves.length)
          .map((wave) => reactionStep(wave, report.vertex));
        expect(reaction.map((step) => step.frame)).toEqual(waves.map((step) => step.frame));
        for (const step of reaction) {
          expect(step.duration).toBe(REACTION_WAVE_MS);
        }
        for (const step of waves) {
          expect(step.duration).toBeLessThan(REACTION_WAVE_MS);
        }
      }),
    );
  });

  it("keeps the frames under reduced motion, and shows the first wave", async () => {
    await fc.assert(
      fc.property(reports, (report) => {
        const full = timeline(report, "full").steps.map((step) => step.frame);
        const reduced = timeline(report, "reduced").steps.map((step) => step.frame);
        const shared = Math.min(full.length, reduced.length);
        expect(reduced.slice(0, shared)).toEqual(full.slice(0, shared));
        expect(reduced.length).toBeGreaterThanOrEqual(Math.min(2, report.waves.length + 1));
      }),
    );
  });
});
