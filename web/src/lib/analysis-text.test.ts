import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { cellName, scoreText, scoreWords, toneOf } from "./analysis-text";
import type { Score } from "./engine";

const arbitraryScore: fc.Arbitrary<Score> = fc.oneof(
  fc.record({ kind: fc.constant("won" as const), moves: fc.integer({ min: 1, max: 99 }) }),
  fc.record({ kind: fc.constant("lost" as const), moves: fc.integer({ min: 1, max: 99 }) }),
  fc.record({ kind: fc.constant("estimate" as const), value: fc.integer({ min: -999, max: 999 }) }),
);

describe("a score in words", () => {
  it("says who wins and how soon for a decided value, and the signed estimate otherwise", () => {
    expect(scoreText({ kind: "won", moves: 2 })).toBe("wins in 2");
    expect(scoreText({ kind: "lost", moves: 3 })).toBe("loses in 3");
    expect(scoreText({ kind: "estimate", value: 4 })).toBe("+4");
    expect(scoreText({ kind: "estimate", value: -2 })).toBe("\u22122");
    expect(scoreText({ kind: "estimate", value: 0 })).toBe("0");
    expect(scoreWords({ kind: "won", moves: 1 })).toBe("you win within 1 move");
    expect(scoreWords({ kind: "lost", moves: 3 })).toBe("you lose within 3 moves");
  });

  it("reads back the score it shows, with a tone that agrees with it", async () => {
    await fc.assert(
      fc.property(arbitraryScore, (score) => {
        const text = scoreText(score);
        switch (score.kind) {
          case "won":
          case "lost": {
            const [, verb, moves] = /^(wins|loses) in (\d+)$/.exec(text) ?? [];
            expect(verb).toBe(score.kind === "won" ? "wins" : "loses");
            expect(Number(moves)).toBe(score.moves);
            expect(toneOf(score)).toBe(score.kind === "won" ? "good" : "bad");
            break;
          }
          case "estimate": {
            // A sign, unless 0, and the magnitude: the minus sign reads as a negative number.
            expect(Number(text.replace("\u2212", "-"))).toBe(score.value);
            expect(text.startsWith("+")).toBe(score.value > 0);
            expect(toneOf(score)).toBe(score.value > 0 ? "good" : score.value < 0 ? "bad" : "even");
            break;
          }
        }
      }),
    );
  });
});

describe("a cell's short name", () => {
  it("is its column as a letter and its row from 1, distinct for distinct cells", async () => {
    expect(cellName({ row: 2, col: 1 })).toBe("b3");
    await fc.assert(
      fc.property(
        fc.record({ row: fc.nat(11), col: fc.nat(11) }),
        fc.record({ row: fc.nat(11), col: fc.nat(11) }),
        (a, b) => {
          expect(cellName(a) === cellName(b)).toBe(a.row === b.row && a.col === b.col);
        },
      ),
    );
  });
});
