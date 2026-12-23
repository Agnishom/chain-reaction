import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { Setup, SetupLimits } from "./engine";
import { adjust, parseSetup, setupText } from "./setup";

// As the engine's `defaultSetup()` and `setupLimits()` report them.
const DEFAULTS: Setup = { rows: 9, cols: 6, players: 2 };
const LIMITS: SetupLimits = {
  rows: { min: 2, max: 12 },
  cols: { min: 2, max: 12 },
  players: { min: 2, max: 6 },
};

const FIELDS = ["rows", "cols", "players"] as const;
type Field = (typeof FIELDS)[number];

const arbitrarySetup: fc.Arbitrary<Setup> = fc.record({
  rows: fc.integer(LIMITS.rows),
  cols: fc.integer(LIMITS.cols),
  players: fc.integer(LIMITS.players),
});

/** A query value that is not a whole number within `field`'s limits. */
function arbitraryInvalid(field: Field): fc.Arbitrary<string> {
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

describe("the setup as text", () => {
  it("reads back what it writes", async () => {
    await fc.assert(
      fc.property(arbitrarySetup, (setup) => {
        expect(parseSetup(setupText(setup), DEFAULTS, LIMITS)).toEqual(setup);
      }),
    );
  });

  it("takes the default for a missing or invalid field, and keeps the others", async () => {
    const corruption = fc.record(
      {
        rows: fc.option(arbitraryInvalid("rows")),
        cols: fc.option(arbitraryInvalid("cols")),
        players: fc.option(arbitraryInvalid("players")),
      },
      { requiredKeys: [] },
    );
    await fc.assert(
      fc.property(arbitrarySetup, corruption, fc.boolean(), (setup, corrupt, withMark) => {
        // A field is valid, missing (absent from `corrupt` or null) or invalid (a string).
        const params = new URLSearchParams(
          FIELDS.flatMap((field): [string, string][] => {
            const value = field in corrupt ? corrupt[field] : String(setup[field]);
            return value === null || value === undefined ? [] : [[field, value]];
          }),
        );
        const query = `${withMark ? "?" : ""}${params.toString()}`;
        const expected = Object.fromEntries(
          FIELDS.map((field) => [field, field in corrupt ? DEFAULTS[field] : setup[field]]),
        );
        expect(parseSetup(query, DEFAULTS, LIMITS)).toEqual(expected);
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
