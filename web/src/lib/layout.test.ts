// The board you see is the board you play (docs/design/boards.md): the start screen's preview,
// drawn from the setup alone by `cellsOf`, has the cells of the game the engine starts with that
// setup, in the order of its vertices. These tests load the engine's WebAssembly module.

import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { type Board, type Setup, loadEngine } from "./engine";
import { type Box, cellsOf, floatOver, tilingOf } from "./layout";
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

describe("a box floating over a board", () => {
  const INSET = 4;
  /** A board, a cell within it, and the size of a box that fits within the board. */
  const arbitraryFloat = fc
    .record({
      left: fc.integer({ min: -50, max: 50 }),
      top: fc.integer({ min: -50, max: 50 }),
      width: fc.integer({ min: 100, max: 1000 }),
      height: fc.integer({ min: 100, max: 1000 }),
    })
    .chain((board) =>
      fc.record({
        board: fc.constant<Box>(board),
        cell: fc
          .record({
            x: fc.double({ min: 0, max: 0.9, noNaN: true }),
            y: fc.double({ min: 0, max: 0.9, noNaN: true }),
            side: fc.double({ min: 0.05, max: 0.1, noNaN: true }),
          })
          .map(({ x, y, side }): Box => ({
            left: board.left + x * board.width,
            top: board.top + y * board.height,
            width: side * board.width,
            height: side * board.height,
          })),
        size: fc.record({
          width: fc.integer({ min: 1, max: board.width - 2 * INSET }),
          height: fc.integer({ min: 1, max: board.height - 2 * INSET }),
        }),
      }),
    );

  it("stays inside the board's edges when it fits", async () => {
    await fc.assert(
      fc.property(arbitraryFloat, ({ board, cell, size }) => {
        const { x, y } = floatOver(cell, board, size, INSET);
        expect(x).toBeGreaterThanOrEqual(board.left + INSET);
        expect(x + size.width).toBeLessThanOrEqual(board.left + board.width - INSET + 1e-9);
        expect(y).toBeGreaterThanOrEqual(board.top + INSET);
        expect(y + size.height).toBeLessThanOrEqual(board.top + board.height - INSET + 1e-9);
      }),
    );
  });

  it("leaves the cell uncovered, under it or else over it, when there is room", async () => {
    await fc.assert(
      fc.property(arbitraryFloat, ({ board, cell, size }) => {
        const { y } = floatOver(cell, board, size, INSET);
        const under = cell.top + cell.height + size.height <= board.top + board.height - INSET;
        const over = cell.top - size.height >= board.top + INSET;
        if (under || over) {
          // The cell stays in sight.
          expect(y >= cell.top + cell.height || y + size.height <= cell.top).toBe(true);
        }
        if (under) {
          // Under it, near it: where the eye is.
          expect(y).toBe(cell.top + cell.height);
        }
      }),
    );
  });

  /** Whether two boxes overlap. */
  function overlap(a: Box, b: Box): boolean {
    return (
      a.left < b.left + b.width &&
      b.left < a.left + a.width &&
      a.top < b.top + b.height &&
      b.top < a.top + a.height
    );
  }

  /** A board of any proportions (short rows too), a cell within it, and a box that fits in it. */
  const arbitraryAnyFloat = fc
    .record({
      left: fc.integer({ min: -50, max: 50 }),
      top: fc.integer({ min: -50, max: 50 }),
      width: fc.integer({ min: 2 * INSET + 1, max: 1000 }),
      height: fc.integer({ min: 2 * INSET + 1, max: 1000 }),
    })
    .chain((board) =>
      fc.record({
        board: fc.constant<Box>(board),
        cell: fc
          .record({
            width: fc.double({ min: 0.02, max: 0.6, noNaN: true }),
            height: fc.double({ min: 0.02, max: 0.6, noNaN: true }),
            x: fc.double({ min: 0, max: 1, noNaN: true }),
            y: fc.double({ min: 0, max: 1, noNaN: true }),
          })
          .map(({ width, height, x, y }): Box => ({
            left: board.left + x * (1 - width) * board.width,
            top: board.top + y * (1 - height) * board.height,
            width: width * board.width,
            height: height * board.height,
          })),
        size: fc.record({
          width: fc.integer({ min: 1, max: board.width - 2 * INSET }),
          height: fc.integer({ min: 1, max: board.height - 2 * INSET }),
        }),
      }),
    );

  it("leaves the cell uncovered whenever there is room around it, beside it too", async () => {
    await fc.assert(
      fc.property(arbitraryAnyFloat, ({ board, cell, size }) => {
        const { x, y } = floatOver(cell, board, size, INSET);
        const [left, right] = [board.left + INSET, board.left + board.width - INSET];
        const [top, bottom] = [board.top + INSET, board.top + board.height - INSET];
        // Inside the board's edges, since it fits.
        expect(x).toBeGreaterThanOrEqual(left);
        expect(x + size.width).toBeLessThanOrEqual(right + 1e-9);
        expect(y).toBeGreaterThanOrEqual(top);
        expect(y + size.height).toBeLessThanOrEqual(bottom + 1e-9);
        const room =
          cell.top + cell.height + size.height <= bottom ||
          cell.top - size.height >= top ||
          cell.left + cell.width + size.width <= right ||
          cell.left - size.width >= left;
        if (room) {
          expect(overlap({ left: x, top: y, ...size }, cell)).toBe(false);
        }
      }),
    );
  });

  it("sits beside a cell of a board of two short rows at phone width", () => {
    // Two rows of twelve 24-pixel cells, 3 pixels apart, at 360 pixels: the preview's two
    // 44-pixel buttons fit neither under nor over a cell, but beside it.
    const board: Box = { left: 16, top: 0, width: 327, height: 57 };
    const size = { width: 96, height: 44 };
    for (const [row, col] of [
      [0, 0],
      [0, 5],
      [1, 11],
    ] as const) {
      const cell: Box = { left: 16 + 3 + 27 * col, top: 3 + 27 * row, width: 24, height: 24 };
      const { x, y } = floatOver(cell, board, size, 6);
      expect(overlap({ left: x, top: y, ...size }, cell)).toBe(false);
    }
  });
});
