// The accessible names of the board's cells: a cell of a move previewed, not made, says so, since
// only the fade shows it otherwise.

import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { cellLabel } from "./cell-label";
import type { Content } from "./engine";
import { playerName } from "./players";

const arbitraryPlace = fc.record({
  row: fc.nat({ max: 20 }),
  col: fc.nat({ max: 20 }),
  threshold: fc.integer({ min: 2, max: 6 }),
});

const arbitraryContent: fc.Arbitrary<Content> = fc.oneof(
  fc.constant<Content>({ kind: "empty" }),
  fc
    .record({ owner: fc.nat({ max: 5 }), chips: fc.integer({ min: 1, max: 5 }) })
    .map(({ owner, chips }): Content => ({ kind: "owned", owner, chips })),
);

describe("the name of a cell", () => {
  it("says where the cell is and what it holds", () => {
    expect(cellLabel({ row: 1, col: 2, threshold: 4 }, { kind: "empty" }, false)).toBe(
      "Row 2, column 3: empty, 0 of 4",
    );
    expect(
      cellLabel({ row: 0, col: 0, threshold: 2 }, { kind: "owned", owner: 1, chips: 1 }, false),
    ).toBe(`Row 1, column 1: 1 of 2, ${playerName(1)}`);
  });

  it("says that it is in a preview, exactly when it is", async () => {
    await fc.assert(
      fc.property(arbitraryPlace, arbitraryContent, fc.boolean(), (place, content, previewed) => {
        const name = cellLabel(place, content, previewed);
        expect(name.startsWith(cellLabel(place, content, false))).toBe(true);
        expect(name.includes("preview")).toBe(previewed);
      }),
    );
  });
});
