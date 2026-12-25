// The review of a finished game on the real engine: the boards it steps through are the game's,
// and the studies it rates moves with always rank the move played, the best of them rated best.
// These tests load the engine's WebAssembly module.

import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { setupOf } from "./arbitraries.test-support";
import { loadAnalysis, loadEngine, replay } from "./engine";
import { arbitraryGame } from "./games.test-support";
import { isBest, judged } from "./review";
// The module, inlined as a `data:` URL, since the tests run outside a browser. [ref:wasm-output]
import wasm from "./wasm/chain_reaction_wasm_bg.wasm?inline";

const { game } = await loadEngine("", wasm);
// The module is initialised already: the analysis's loader reuses it.
const open = await loadAnalysis();

/** A random game on a small board, of the classic setup of `setupOf`. */
const arbitrarySmallGame = arbitraryGame(
  game,
  fc
    .record({
      rows: fc.integer({ min: 2, max: 3 }),
      cols: fc.integer({ min: 2, max: 3 }),
      players: fc.integer({ min: 2, max: 3 }),
    })
    .map(setupOf),
);

describe("the review on the engine", () => {
  it("replays the board before each move and at the end, as the game had them", async () => {
    await fc.assert(
      fc.property(arbitrarySmallGame, ({ setup, moves, views }) => {
        expect(replay(setup, moves)).toEqual(views);
        // A move that is not allowed is not replayed.
        expect(replay(setup, [...moves, 999])).toBeUndefined();
      }),
    );
  });

  it("rates the move played at each position by a study for its mover, and its best move as best", async () => {
    await fc.assert(
      fc.property(arbitrarySmallGame, ({ setup, moves, movers }) => {
        moves.forEach((played, index) => {
          const viewer = movers[index] ?? 0;
          const study = open({ setup, history: moves.slice(0, index), viewer });
          try {
            const result = study.nextDepth(1000);
            expect(result.kind).toBe("deepened");
            if (result.kind !== "deepened") {
              return;
            }
            expect(result.ranking.mover).toBe(viewer);
            const verdict = judged(result.ranking, played);
            expect(verdict).toBeDefined();
            const best =
              verdict === undefined ? undefined : judged(result.ranking, verdict.bestMove);
            expect(best === undefined ? false : isBest(best.rating)).toBe(true);
          } finally {
            study.free();
          }
        });
      }),
      { numRuns: 20 },
    );
  });
});
