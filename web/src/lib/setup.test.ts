import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { Setup } from "./engine";
import {
  BOARD_KINDS,
  type Change,
  RULE_KINDS,
  type SetupField,
  adjust,
  choose,
  parseSetup,
  setupText,
  unavailability,
} from "./setup";
import { BOARDS, DEFAULTS, FIELDS, LIMITS, arbitrarySetup, isOffered } from "./setup.test-support";

/** A query value that is not a whole number within `field`'s limits. */
function arbitraryInvalid(field: SetupField): fc.Arbitrary<string> {
  const { min, max } = LIMITS[field];
  return fc.oneof(
    fc.integer({ max: min - 1 }).map(String),
    fc.integer({ min: max + 1 }).map(String),
    fc.string().filter((text) => !/^[0-9]+$/.test(text)),
    fc.integer(LIMITS[field]).map((n) => `${String(n)}.5`),
    fc.integer(LIMITS[field]).map((n) => ` ${String(n)}`),
    fc.constant(""),
  );
}

/** The fields of the text, as `setupText` writes them. */
const TEXT_FIELDS = ["rows", "cols", "players", "board", "holes", "rule", "moves"] as const;

/** Text that names no kind of `kinds`. */
function notOneOf(kinds: readonly string[]): fc.Arbitrary<string> {
  return fc.string().filter((text) => !kinds.includes(text));
}

/**
 * A corruption of `setup`'s text: some fields missing (`null`) or invalid. An invalid board is
 * a kind that does not exist, or holes that are not in order, out of range, or rejected by the
 * oracle; an invalid rule is one that does not exist or that the players do not allow; invalid
 * moves are outside the board's bounds.
 */
function arbitraryCorruption(setup: Setup) {
  const cells = setup.rows * setup.cols;
  const unavailable = RULE_KINDS.filter(
    (kind) => unavailability(kind, setup.players) !== undefined,
  );
  const invalidHoles = fc.oneof(
    fc.string().filter((text) => !/^[0-9,]*$/.test(text)),
    fc.integer({ min: cells, max: 999 }).map(String),
    fc.integer({ min: 0, max: cells - 1 }).map((hole) => `${String(hole)},${String(hole)}`),
    fc.constant(Array.from({ length: Math.floor(cells / 2) + 1 }, (_, i) => String(i)).join(",")),
  );
  const invalidBoard = fc.oneof(
    notOneOf(BOARD_KINDS).map((board) => ({ board, holes: null })),
    invalidHoles.map((holes) => ({ board: "holes", holes })),
  );
  const horizons = BOARDS.horizons(setup.rows, setup.cols, setup.board);
  const invalidMoves = fc.oneof(
    fc.constant("0"),
    fc.integer({ min: (horizons?.moves.max ?? 0) + 1, max: 999999 }).map(String),
    fc.string().filter((text) => !/^[0-9]+$/.test(text)),
  );
  return fc.record(
    {
      rows: fc.option(arbitraryInvalid("rows")),
      cols: fc.option(arbitraryInvalid("cols")),
      players: fc.option(arbitraryInvalid("players")),
      board: fc.option(invalidBoard),
      rule: fc.option(
        fc.oneof(
          notOneOf(RULE_KINDS),
          ...(unavailable.length === 0 ? [] : [fc.constantFrom(...unavailable)]),
        ),
      ),
      moves: fc.option(invalidMoves),
    },
    { requiredKeys: [] },
  );
}

describe("the setup as text", () => {
  it("reads back what it writes", async () => {
    await fc.assert(
      fc.property(arbitrarySetup, (setup) => {
        expect(parseSetup(setupText(setup), DEFAULTS, LIMITS, BOARDS)).toEqual(setup);
      }),
    );
  });

  it("reads any text as a setup the start screen offers", async () => {
    const value = fc.oneof(
      fc.string(),
      fc.nat(1000).map(String),
      fc.constantFrom(...BOARD_KINDS, ...RULE_KINDS),
      fc.array(fc.nat(150), { maxLength: 8 }).map((holes) => holes.join(",")),
    );
    const text = fc.oneof(
      fc.string(),
      fc
        .array(fc.tuple(fc.oneof(fc.constantFrom(...TEXT_FIELDS), fc.string()), value))
        .map((pairs) => new URLSearchParams(pairs).toString()),
    );
    await fc.assert(
      fc.property(text, (query) => {
        expect(isOffered(parseSetup(query, DEFAULTS, LIMITS, BOARDS))).toBe(true);
      }),
    );
  });

  it("takes the default for a missing or invalid field, and keeps the fields it does not depend on", async () => {
    await fc.assert(
      fc.property(
        arbitrarySetup.chain((setup) => fc.tuple(fc.constant(setup), arbitraryCorruption(setup))),
        fc.boolean(),
        ([setup, corrupt], withMark) => {
          const written = new URLSearchParams(setupText(setup));
          const params = new URLSearchParams(
            TEXT_FIELDS.flatMap((field): [string, string][] => {
              const value = ((): string | null | undefined => {
                switch (field) {
                  case "board":
                    return corrupt.board === undefined ? written.get(field) : corrupt.board?.board;
                  case "holes":
                    return corrupt.board === undefined ? written.get(field) : corrupt.board?.holes;
                  case "rows":
                  case "cols":
                  case "players":
                  case "rule":
                  case "moves":
                    return field in corrupt ? corrupt[field] : written.get(field);
                }
              })();
              return value === null || value === undefined ? [] : [[field, value]];
            }),
          );
          const parsed = parseSetup(
            `${withMark ? "?" : ""}${params.toString()}`,
            DEFAULTS,
            LIMITS,
            BOARDS,
          );
          const broken = (field: string): boolean => field in corrupt;
          for (const field of FIELDS) {
            expect(parsed[field]).toBe(broken(field) ? DEFAULTS[field] : setup[field]);
          }
          // The holes of a board belong to its size: with the size broken, they may be valid or not.
          if (!broken("rows") && !broken("cols")) {
            expect(parsed.board).toEqual(broken("board") ? DEFAULTS.board : setup.board);
          }
          // Whether a rule is allowed depends on the players.
          if (!broken("players")) {
            if (broken("rule")) {
              expect(parsed.endRule).toEqual(DEFAULTS.endRule);
            } else {
              expect(parsed.endRule.kind).toBe(setup.endRule.kind);
            }
          }
          const intact = !["rows", "cols", "players", "board", "rule"].some(broken);
          if (intact && setup.endRule.kind === "fixedHorizon") {
            const horizons = BOARDS.horizons(setup.rows, setup.cols, setup.board);
            expect(parsed.endRule).toEqual({
              kind: "fixedHorizon",
              moves: broken("moves") ? horizons?.suggested : setup.endRule.moves,
            });
          }
          expect(isOffered(parsed)).toBe(true);
        },
      ),
    );
  });
});

describe("rule availability", () => {
  it("offers One owner from three players and Misère to two only, and the rest to all", () => {
    for (const players of [2, 3, 4, 5, 6]) {
      for (const kind of RULE_KINDS) {
        const offered = unavailability(kind, players) === undefined;
        switch (kind) {
          case "oneOwner":
            expect(offered).toBe(players >= 3);
            break;
          case "misere":
            expect(offered).toBe(players === 2);
            break;
          case "elimination":
          case "mostChips":
          case "fixedHorizon":
            expect(offered).toBe(true);
            break;
        }
      }
    }
  });
});

/** A change of the start screen's choices. */
const arbitraryChange: fc.Arbitrary<Change> = fc.oneof(
  fc.record({
    kind: fc.constant("step" as const),
    field: fc.constantFrom(...FIELDS),
    delta: fc.integer({ min: -3, max: 3 }),
  }),
  fc.record({ kind: fc.constant("board" as const), board: fc.constantFrom(...BOARD_KINDS) }),
  fc.record({ kind: fc.constant("rule" as const), rule: fc.constantFrom(...RULE_KINDS) }),
  fc.record({ kind: fc.constant("horizon" as const), moves: fc.integer({ min: -5, max: 500 }) }),
);

describe("choosing the setup", () => {
  it("always leads to a setup the start screen offers", async () => {
    await fc.assert(
      fc.property(
        arbitrarySetup,
        fc.array(fc.tuple(arbitraryChange, fc.nat()), { maxLength: 12 }),
        (setup, changes) => {
          changes.reduce((at, [change, seed]) => {
            const next = choose(at, change, { limits: LIMITS, boards: BOARDS, seed });
            expect(isOffered(next)).toBe(true);
            return next;
          }, setup);
        },
      ),
    );
  });

  it("changes what was chosen, and the rest only as it must", async () => {
    await fc.assert(
      fc.property(arbitrarySetup, arbitraryChange, fc.nat(), (setup, change, seed) => {
        const next = choose(setup, change, { limits: LIMITS, boards: BOARDS, seed });
        switch (change.kind) {
          case "step": {
            const moved = adjust(setup, change.field, change.delta, LIMITS);
            expect(FIELDS.map((field) => next[field])).toEqual(FIELDS.map((f) => moved[f]));
            expect(next.board.kind).toBe(setup.board.kind);
            const resized = moved.rows !== setup.rows || moved.cols !== setup.cols;
            if (setup.board.kind === "holes" && resized) {
              // A random board belongs to its size: it is drawn again.
              expect(next.board).toEqual(BOARDS.random(next.rows, next.cols, seed));
            } else {
              expect(next.board).toEqual(setup.board);
            }
            // A rule falls back to Elimination exactly when the players no longer allow it.
            expect(next.endRule.kind).toBe(
              unavailability(setup.endRule.kind, next.players) === undefined
                ? setup.endRule.kind
                : "elimination",
            );
            break;
          }
          case "board":
            expect(next.board.kind).toBe(change.board);
            if (change.board === "holes") {
              expect(next.board).toEqual(BOARDS.random(setup.rows, setup.cols, seed));
            }
            expect(next.endRule.kind).toBe(setup.endRule.kind);
            break;
          case "rule": {
            const allowed = unavailability(change.rule, setup.players) === undefined;
            expect(next.endRule.kind).toBe(allowed ? change.rule : setup.endRule.kind);
            if (
              allowed &&
              change.rule === "fixedHorizon" &&
              setup.endRule.kind !== "fixedHorizon"
            ) {
              expect(next.endRule).toEqual({
                kind: "fixedHorizon",
                moves: BOARDS.horizons(setup.rows, setup.cols, setup.board)?.suggested,
              });
            }
            expect({ ...next, endRule: setup.endRule }).toEqual(setup);
            break;
          }
          case "horizon": {
            const horizons = BOARDS.horizons(setup.rows, setup.cols, setup.board);
            if (setup.endRule.kind === "fixedHorizon" && horizons !== undefined) {
              const { min, max } = horizons.moves;
              expect(next.endRule).toEqual({
                kind: "fixedHorizon",
                moves: Math.min(max, Math.max(min, change.moves)),
              });
            } else {
              expect(next).toEqual(setup);
            }
            break;
          }
        }
      }),
    );
  });
});

describe("adjusting the setup", () => {
  it("moves only the field, by the step if it can, and never past the limits", async () => {
    await fc.assert(
      fc.property(
        arbitrarySetup,
        fc.constantFrom(...FIELDS),
        fc.integer({ min: -20, max: 20 }),
        (setup, field, delta) => {
          const { min, max } = LIMITS[field];
          const adjusted = adjust(setup, field, delta, LIMITS);
          expect({ ...adjusted, [field]: setup[field] }).toEqual(setup);
          expect(adjusted[field]).toBeGreaterThanOrEqual(min);
          expect(adjusted[field]).toBeLessThanOrEqual(max);
          const target = setup[field] + delta;
          if (min <= target && target <= max) {
            expect(adjusted[field]).toBe(target);
          } else {
            expect(adjusted[field]).toBe(target < min ? min : max);
          }
        },
      ),
    );
  });
});
