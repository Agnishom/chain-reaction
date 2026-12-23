// Setups for property tests of the start screen's choices: the engine's defaults and limits, an
// oracle of boards with simple rules of its own, and setups the start screen may offer.

import * as fc from "fast-check";
import type { Board, EndRule, Setup, SetupLimits } from "./engine";
import { type BoardOracle, RULE_KINDS, type SetupField, unavailability } from "./setup";

// As the engine's `defaultSetup()` and `setupLimits()` report them.
export const DEFAULTS: Setup = {
  rows: 9,
  cols: 6,
  players: 2,
  board: { kind: "classic" },
  endRule: { kind: "elimination" },
};
export const LIMITS: SetupLimits = {
  rows: { min: 2, max: 12 },
  cols: { min: 2, max: 12 },
  players: { min: 2, max: 6 },
};

export const FIELDS = ["rows", "cols", "players"] as const satisfies readonly SetupField[];

/** The holes of a board. */
function holesOf(board: Board): readonly number[] {
  switch (board.kind) {
    case "classic":
    case "hexagon":
      return [];
    case "holes":
      return board.cells;
  }
}

/**
 * An oracle with the engine's interface and simpler rules of its own: a board is rejected when
 * more than half of its cells are holes; a fixed horizon goes up to three times the cells left.
 * Its random boards are accepted, as the engine's are.
 */
export const BOARDS: BoardOracle = {
  random: (rows, cols, seed) => {
    const cells = rows * cols;
    const holes = Array.from({ length: cells }, (_, i) => i)
      .filter((i) => (Math.imul(i + 1, 2654435761) ^ seed) >>> 29 === 0)
      .slice(0, Math.floor(cells / 2));
    return { kind: "holes", cells: holes };
  },
  horizons: (rows, cols, board) => {
    const holes = holesOf(board);
    const left = rows * cols - holes.length;
    const valid =
      holes.every((hole, i) => hole < rows * cols && (i === 0 || (holes[i - 1] ?? hole) < hole)) &&
      2 * holes.length <= rows * cols;
    return valid ? { moves: { min: 1, max: 3 * left }, suggested: left } : undefined;
  },
};

/** Whether `setup` is one the start screen may offer. */
export function isOffered(setup: Setup): boolean {
  const horizons = BOARDS.horizons(setup.rows, setup.cols, setup.board);
  const { endRule: rule } = setup;
  const inLimits = FIELDS.every(
    (field) => LIMITS[field].min <= setup[field] && setup[field] <= LIMITS[field].max,
  );
  const horizonOk =
    rule.kind !== "fixedHorizon" ||
    (horizons !== undefined &&
      horizons.moves.min <= rule.moves &&
      rule.moves <= horizons.moves.max &&
      Number.isInteger(rule.moves));
  return (
    inLimits &&
    horizons !== undefined &&
    unavailability(rule.kind, setup.players) === undefined &&
    horizonOk
  );
}

/** A board of a size that the oracle accepts. */
function arbitraryBoard(rows: number, cols: number): fc.Arbitrary<Board> {
  return fc.oneof(
    fc.constant<Board>({ kind: "classic" }),
    fc.constant<Board>({ kind: "hexagon" }),
    fc
      .uniqueArray(fc.integer({ min: 0, max: rows * cols - 1 }), {
        maxLength: Math.floor((rows * cols) / 2),
      })
      .map((cells): Board => ({ kind: "holes", cells: cells.sort((a, b) => a - b) })),
  );
}

/** A rule offered for `players` on `board`. */
function arbitraryRule(setup: Omit<Setup, "endRule">): fc.Arbitrary<EndRule> {
  const horizons = BOARDS.horizons(setup.rows, setup.cols, setup.board);
  const kinds = RULE_KINDS.filter((kind) => unavailability(kind, setup.players) === undefined);
  return fc.constantFrom(...kinds).chain((kind): fc.Arbitrary<EndRule> => {
    switch (kind) {
      case "fixedHorizon":
        return horizons === undefined
          ? fc.constant({ kind: "elimination" })
          : fc.integer(horizons.moves).map((moves) => ({ kind, moves }));
      case "elimination":
      case "mostChips":
      case "oneOwner":
      case "misere":
        return fc.constant({ kind });
    }
  });
}

/** A setup the start screen may offer. */
export const arbitrarySetup: fc.Arbitrary<Setup> = fc
  .record({
    rows: fc.integer(LIMITS.rows),
    cols: fc.integer(LIMITS.cols),
    players: fc.integer(LIMITS.players),
  })
  .chain((size) => arbitraryBoard(size.rows, size.cols).map((board) => ({ ...size, board })))
  .chain((setup) => arbitraryRule(setup).map((endRule) => ({ ...setup, endRule })));
