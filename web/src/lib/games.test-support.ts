// Games played on the real engine, for property tests: random legal moves from a setup.

import * as fc from "fast-check";
import type { GameHandle, GameView, Player, Setup, Vertex } from "./engine";

/** A game played on the engine: its setup, its moves, their movers, and the view after each. */
export interface PlayedGame {
  readonly setup: Setup;
  readonly moves: readonly Vertex[];
  readonly movers: readonly Player[];
  /** The views before the first move and after each, one more than the moves. */
  readonly views: readonly GameView[];
}

/**
 * A game of a setup from `setups` that the engine accepts, played on `game` (restarted for each
 * value, so that the value depends on nothing else): at most `maxMoves` moves, each a legal one
 * picked by an index, until the game is over.
 */
export function arbitraryGame(
  game: GameHandle,
  setups: fc.Arbitrary<Setup>,
  maxMoves = 16,
): fc.Arbitrary<PlayedGame> {
  return fc
    .record({
      setup: setups.filter((setup) => game.restart(setup).kind === "started"),
      choices: fc.array(fc.nat(), { maxLength: maxMoves }),
    })
    .map(({ setup, choices }) => {
      const started = game.restart(setup);
      if (started.kind !== "started") {
        throw new Error("the engine rejected a setup it accepted");
      }
      const views: GameView[] = [started.view];
      const moves: Vertex[] = [];
      const movers: Player[] = [];
      for (const choice of choices) {
        const status = views.at(-1)?.status;
        if (status?.kind !== "toMove") {
          break;
        }
        const vertex = status.legal[choice % status.legal.length];
        const played = vertex === undefined ? undefined : game.play(vertex);
        if (vertex === undefined || played?.kind !== "played") {
          throw new Error("the engine rejected a legal move");
        }
        moves.push(vertex);
        movers.push(played.report.mover);
        views.push(played.report.view);
      }
      return { setup: game.setup(), moves, movers, views };
    });
}
