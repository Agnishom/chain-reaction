// A frame: one picture of the board, as the board view shows it. Frames come from the engine's
// states and move reports (see timeline.ts); the UI never computes them from the rules.

import type { Content, GameView, PlayerView, Snapshot, Vertex } from "./engine";

/** One picture of the board. */
export interface Frame {
  /** What every vertex holds, in the order of the vertices. */
  readonly contents: readonly Content[];
  /** Every player in turn order, with their chips, as the engine counts them. */
  readonly players: readonly PlayerView[];
  /** The vertices that fired just before this picture. */
  readonly fired: ReadonlySet<Vertex>;
  /** The vertices that changed owner just before this picture. */
  readonly captured: ReadonlySet<Vertex>;
  /** The vertex of the move being shown, or of the last move. */
  readonly placed?: Vertex;
}

/** The empty set of vertices. */
export const NO_VERTICES: ReadonlySet<Vertex> = new Set();

/** The board of `view` as a snapshot. */
function snapshotOf(view: GameView): Snapshot {
  return { contents: view.cells.map((cell) => cell.content), players: view.players };
}

/** The board at rest in `view`, with the last move's vertex marked if there is one. */
export function restingFrame(view: GameView, placed?: Vertex): Frame {
  const { contents, players } = snapshotOf(view);
  const frame = { contents, players, fired: NO_VERTICES, captured: NO_VERTICES };
  return placed === undefined ? frame : { ...frame, placed };
}
