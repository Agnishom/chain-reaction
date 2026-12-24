import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { arbitraryContents, arbitrarySize } from "./arbitraries.test-support";
import { miniBoard, rememberedBoard } from "./mini-board";

/** How many shapes a path draws: one moveto each. */
function shapes(d: string): number {
  return (d.match(/M/g) ?? []).length;
}

describe("a mini board", () => {
  it(
    "draws every cell, tints each owned cell in its owner's colour, rings the cell played, " +
      "and draws each chip once, in its owner's path, up to the cell's slots",
    async () => {
      await fc.assert(
        fc.property(
          arbitrarySize.chain((size) =>
            fc.tuple(fc.constant(size), arbitraryContents(size), fc.nat()),
          ),
          ([size, contents, pick]) => {
            // A square board whose corner cells take 2 chips, its edges 3 and the rest 4.
            const cells = contents.map((_, vertex) => {
              const row = Math.floor(vertex / size.cols);
              const col = vertex % size.cols;
              const edges =
                Number(row === 0 || row === size.rows - 1) +
                Number(col === 0 || col === size.cols - 1);
              return { vertex, row, col, threshold: 4 - edges };
            });
            const view = { cells };
            const shape = {
              rows: size.rows,
              cols: size.cols,
              tiling: "square" as const,
              cells,
            };
            const placed = view.cells[pick % view.cells.length]?.vertex;
            const board = miniBoard(shape, contents, placed);
            expect(shapes(board.cells)).toBe(view.cells.length);
            expect(board.placed === "").toBe(placed === undefined);
            for (const player of new Set(board.owned.map((owned) => owned.player))) {
              const cells = view.cells.filter((cell) => {
                const content = contents[cell.vertex];
                return content?.kind === "owned" && content.owner === player;
              });
              expect(shapes(board.owned.find((owned) => owned.player === player)?.d ?? "")).toBe(
                cells.length,
              );
              const chips = cells.reduce((sum, cell) => {
                const content = contents[cell.vertex];
                return (
                  sum +
                  (content?.kind === "owned" ? Math.min(content.chips, cell.threshold - 1) : 0)
                );
              }, 0);
              expect(
                shapes(board.chips.find((painted) => painted.player === player)?.d ?? ""),
              ).toBe(chips);
              const full = cells.filter((cell) => {
                const content = contents[cell.vertex];
                return content?.kind === "owned" && content.chips === cell.threshold - 1;
              }).length;
              expect(shapes(board.full.find((painted) => painted.player === player)?.d ?? "")).toBe(
                full,
              );
            }
            // Each board is drawn once: asked again, it is the same.
            expect(rememberedBoard(shape, contents, placed)).toBe(
              rememberedBoard(shape, contents, placed),
            );
            expect(rememberedBoard(shape, contents, placed)).toEqual(board);
          },
        ),
      );
    },
  );
});
