// The board you see is the board you play (docs/design/boards.md): the start screen's preview,
// drawn from the setup alone by `cellsOf`, has the cells of the game the engine starts with that
// setup, in the order of its vertices. These tests load the engine's WebAssembly module.

import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { type Board, type Setup, loadEngine } from "./engine";
import { cellsOf, tilingOf } from "./layout";
// The module, inlined as a `data:` URL, since the tests run outside a browser. [ref:wasm-output]
import wasm from "./wasm/chain_reaction_wasm_bg.wasm?inline";

const engine = await loadEngine("", wasm);
const { rows, cols } = engine.limits;

/** A size within the limits, and a kind of board: classic, hexagonal, random, or chosen holes. */
const arbitrarySetup = fc
  .record({
    rows: fc.integer(rows),
    cols: fc.integer(cols),
    seed: fc.integer({ min: 0, max: 0xffffffff }),
    kind: fc.constantFrom("classic", "hexagon", "random", "chosen"),
    chosen: fc.uniqueArray(fc.nat(rows.max * cols.max - 1), { maxLength: 4 }),
  })
  .map(({ rows, cols, seed, kind, chosen }): { kind: typeof kind; setup: Setup } => {
    const board = ((): Board => {
      switch (kind) {
        case "classic":
          return { kind: "classic" };
        case "hexagon":
          return { kind: "hexagon" };
        case "random":
          return engine.boards.random(rows, cols, seed) ?? { kind: "classic" };
        case "chosen":
          return {
            kind: "holes",
            cells: chosen.filter((hole) => hole < rows * cols).sort((a, b) => a - b),
          };
      }
    })();
    return { kind, setup: { rows, cols, players: 2, board, endRule: { kind: "elimination" } } };
  });

describe("the preview of a board", () => {
  it("has the cells and the tiling of the game the engine starts, in the order of its vertices", async () => {
    await fc.assert(
      fc.property(arbitrarySetup, ({ kind, setup }) => {
        const result = engine.game.restart(setup);
        switch (result.kind) {
          case "started": {
            const { view } = result;
            expect(view.cells.map(({ row, col }) => ({ row, col }))).toEqual(cellsOf(setup));
            expect(view.cells.map(({ vertex }) => vertex)).toEqual(view.cells.map((_, i) => i));
            expect(view.tiling.kind).toBe(tilingOf(setup.board));
            break;
          }
          case "rejected":
            // Chosen holes may cut the board apart; random boards and full boards never do.
            expect(kind).toBe("chosen");
            break;
        }
      }),
    );
  });
});
