import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { type Navigation, type Position, type Size, navigate } from "./navigation";

const navigations: readonly Navigation[] = [
  "up",
  "down",
  "left",
  "right",
  "rowStart",
  "rowEnd",
  "first",
  "last",
];

const arbitrarySize: fc.Arbitrary<Size> = fc.record({
  rows: fc.integer({ min: 1, max: 12 }),
  cols: fc.integer({ min: 1, max: 12 }),
});

/** A size and a position in it. */
const sizeAndPosition = arbitrarySize.chain((size) =>
  fc.tuple(
    fc.constant(size),
    fc.record({
      row: fc.integer({ min: 0, max: size.rows - 1 }),
      col: fc.integer({ min: 0, max: size.cols - 1 }),
    }),
  ),
);

function inBounds({ row, col }: Position, { rows, cols }: Size): boolean {
  return 0 <= row && row < rows && 0 <= col && col < cols;
}

describe("roving focus", () => {
  it("stays in bounds, whatever the keys", async () => {
    await fc.assert(
      fc.property(
        sizeAndPosition,
        fc.array(fc.constantFrom(...navigations), { maxLength: 40 }),
        ([size, start], keys) => {
          const end = keys.reduce((at, key) => {
            const next = navigate(at, key, size);
            expect(inBounds(next, size)).toBe(true);
            return next;
          }, start);
          expect(inBounds(end, size)).toBe(true);
        },
      ),
    );
  });

  it("comes back with the opposite arrow, away from the edges", async () => {
    const opposites = [
      ["up", "down"],
      ["down", "up"],
      ["left", "right"],
      ["right", "left"],
    ] as const;
    await fc.assert(
      fc.property(sizeAndPosition, fc.constantFrom(...opposites), ([size, at], [there, back]) => {
        const moved = navigate(at, there, size);
        // At an edge the focus stays; otherwise it moves by one cell and comes back.
        const distance = Math.abs(moved.row - at.row) + Math.abs(moved.col - at.col);
        expect(distance).toBeLessThanOrEqual(1);
        if (distance === 1) {
          expect(navigate(moved, back, size)).toEqual(at);
        }
      }),
    );
  });

  it("brings a position from a larger grid back in bounds", async () => {
    await fc.assert(
      fc.property(
        arbitrarySize,
        fc.record({ row: fc.nat(30), col: fc.nat(30) }),
        fc.constantFrom(...navigations),
        (size, at, key) => {
          expect(inBounds(navigate(at, key, size), size)).toBe(true);
        },
      ),
    );
  });
});
