import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { Score } from "./engine";
import { barOf, lean, scaleFor } from "./outcome-bar";

const arbitraryEstimate = fc.integer({ min: -400, max: 400 });
const arbitraryScale = fc.integer({ min: 1, max: 200 });
const arbitraryScore: fc.Arbitrary<Score> = fc.oneof(
  fc.record({ kind: fc.constant("won" as const), moves: fc.integer({ min: 1, max: 40 }) }),
  fc.record({ kind: fc.constant("lost" as const), moves: fc.integer({ min: 1, max: 40 }) }),
  arbitraryEstimate.map((value): Score => ({ kind: "estimate", value })),
);

describe("the outcome bar", () => {
  it(
    "leans your way as the estimate grows, evenly at 0, symmetrically, never all the way; a " +
      "win fills it, a loss empties it",
    async () => {
      await fc.assert(
        fc.property(arbitraryEstimate, arbitraryEstimate, arbitraryScale, (a, b, scale) => {
          const at = (value: number) => lean({ kind: "estimate", value }, scale);
          expect(at(0)).toBe(0.5);
          expect(at(a) + at(-a)).toBeCloseTo(1, 12);
          expect(at(a)).toBeGreaterThan(0);
          expect(at(a)).toBeLessThan(1);
          if (a < b) {
            expect(at(a)).toBeLessThan(at(b));
          }
          expect(at(scale)).toBeCloseTo(0.75, 12);
        }),
      );
      expect(lean({ kind: "won", moves: 3 }, 25)).toBe(1);
      expect(lean({ kind: "lost", moves: 3 }, 25)).toBe(0);
    },
  );

  it("shows the spread of the replies as a range around the move's own lean", async () => {
    await fc.assert(
      fc.property(arbitraryScore, arbitraryScore, arbitraryScale, (worst, best, scale) => {
        const bar = barOf(worst, { kind: "measured", worst, best }, scale);
        const [a, b] = [lean(worst, scale), lean(best, scale)];
        if (a === b) {
          expect(bar.range).toBeUndefined();
        } else {
          expect(bar.range).toEqual({ from: Math.min(a, b), to: Math.max(a, b) });
          expect(bar.lean).toBeGreaterThanOrEqual(bar.range?.from ?? 0);
          expect(bar.lean).toBeLessThanOrEqual(bar.range?.to ?? 1);
        }
        expect(bar.decided).toBe(worst.kind === "estimate" ? undefined : worst.kind);
        expect(barOf(worst, { kind: "unmeasured" }, scale).range).toBeUndefined();
      }),
    );
  });

  it("scales with the board, never below 4", async () => {
    await fc.assert(
      fc.property(fc.integer({ min: 1, max: 400 }), fc.integer({ min: 1, max: 400 }), (a, b) => {
        expect(scaleFor(a)).toBeGreaterThanOrEqual(4);
        if (a <= b) {
          expect(scaleFor(a)).toBeLessThanOrEqual(scaleFor(b));
        }
      }),
    );
  });
});
