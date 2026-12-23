// Generators of the engine's data for property tests. They follow the shape of the generated
// types only: the UI must not rely on the rules, so the tests must not either.

import * as fc from "fast-check";
import type {
  Content,
  GameView,
  MoveReport,
  Setup,
  Snapshot,
  Status,
  Vertex,
  Wave,
} from "./engine";

/** A small board size and number of players. */
export const arbitrarySize = fc.record({
  rows: fc.integer({ min: 2, max: 5 }),
  cols: fc.integer({ min: 2, max: 5 }),
  players: fc.integer({ min: 2, max: 4 }),
});

export type Size = typeof arbitrarySize extends fc.Arbitrary<infer T> ? T : never;

/** The setup of a size, on the classic board, won by the most chips. */
export function setupOf(size: Size): Setup {
  return { ...size, board: { kind: "classic" }, endRule: { kind: "mostChips" } };
}

/** What a vertex holds, in a game of `players`. */
export function arbitraryContent(players: number): fc.Arbitrary<Content> {
  return fc.oneof(
    fc.constant<Content>({ kind: "empty" }),
    fc.record({
      kind: fc.constant("owned" as const),
      owner: fc.integer({ min: 0, max: players - 1 }),
      chips: fc.integer({ min: 1, max: 6 }),
    }),
  );
}

/** What every vertex of a board of `size` holds. */
export function arbitraryContents(size: Size): fc.Arbitrary<Content[]> {
  const count = size.rows * size.cols;
  return fc.array(arbitraryContent(size.players), { minLength: count, maxLength: count });
}

/** A board of `size`: what every vertex holds, and each player's chips (unrelated, as far as the
 * UI may know). */
export function arbitrarySnapshot(size: Size): fc.Arbitrary<Snapshot> {
  return fc.record({
    contents: arbitraryContents(size),
    players: fc
      .array(fc.nat(100), { minLength: size.players, maxLength: size.players })
      .map((chips) => chips.map((count, player) => ({ player, chips: count }))),
  });
}

/** A set of vertices of a board of `size`, in increasing order. */
export function arbitraryVertices(size: Size): fc.Arbitrary<Vertex[]> {
  return fc
    .uniqueArray(fc.integer({ min: 0, max: size.rows * size.cols - 1 }), {
      maxLength: size.rows * size.cols,
    })
    .map((vertices) => vertices.sort((a, b) => a - b));
}

/** A game view of `size` with `contents` and `status`, after `moves` moves. */
export function gameView(
  size: Size,
  contents: readonly Content[],
  status: Status,
  moves = 0,
): GameView {
  return {
    rows: size.rows,
    cols: size.cols,
    tiling: { kind: "square" },
    cells: contents.map((content, vertex) => ({
      vertex,
      row: Math.floor(vertex / size.cols),
      col: vertex % size.cols,
      threshold: 4,
      content,
    })),
    players: Array.from({ length: size.players }, (_, player) => ({ player, chips: 0 })),
    out: [],
    moves,
    status,
  };
}

/** A wave on a board of `size`. */
export function arbitraryWave(size: Size): fc.Arbitrary<Wave> {
  return fc.record({
    fired: arbitraryVertices(size),
    captured: arbitraryVertices(size),
    after: arbitrarySnapshot(size),
  });
}

/** A move report on a board of `size`, with `waves`. */
export function arbitraryReport(size: Size, waves: fc.Arbitrary<Wave[]>): fc.Arbitrary<MoveReport> {
  const vertex = fc.integer({ min: 0, max: size.rows * size.cols - 1 });
  const player = fc.integer({ min: 0, max: size.players - 1 });
  return fc
    .record({
      mover: player,
      vertex,
      placed: arbitrarySnapshot(size),
      waves,
      settling: fc.constantFrom({ kind: "stable" } as const, { kind: "endless" } as const),
      final: arbitraryContents(size),
      next: player,
    })
    .map(({ final, next, ...report }) => ({
      ...report,
      eliminated: [],
      skipped: [],
      view: gameView(size, final, { kind: "toMove", player: next, legal: [] }),
    }));
}

/** A move report with up to `maxWaves` distinct waves. */
export function arbitraryReportOfSize(maxWaves: number): fc.Arbitrary<MoveReport> {
  return arbitrarySize.chain((size) =>
    arbitraryReport(size, fc.array(arbitraryWave(size), { maxLength: maxWaves })),
  );
}
