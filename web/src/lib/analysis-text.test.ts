import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import {
  cellName,
  chipsText,
  columnName,
  effectText,
  progressText,
  relativeText,
  rowName,
  scoreText,
  scoreWords,
  tieText,
} from "./analysis-text";
import type { Score } from "./engine";

const arbitraryScore: fc.Arbitrary<Score> = fc.oneof(
  fc.record({ kind: fc.constant("won" as const), moves: fc.integer({ min: 1, max: 99 }) }),
  fc.record({ kind: fc.constant("lost" as const), moves: fc.integer({ min: 1, max: 99 }) }),
  fc.record({ kind: fc.constant("estimate" as const), value: fc.integer({ min: -999, max: 999 }) }),
);

describe("a score in words", () => {
  it("says who wins and how soon for a decided value, and the chips ahead or behind otherwise", () => {
    expect(scoreText({ kind: "won", moves: 2 })).toBe("wins in 2");
    expect(scoreText({ kind: "lost", moves: 3 })).toBe("loses in 3");
    expect(scoreText({ kind: "estimate", value: 4 })).toBe("2 chips ahead");
    expect(scoreText({ kind: "estimate", value: -15 })).toBe("7½ chips behind");
    expect(scoreText({ kind: "estimate", value: -1 })).toBe("½ chip behind");
    expect(scoreText({ kind: "estimate", value: 0 })).toBe("even");
    expect(scoreWords({ kind: "won", moves: 1 })).toBe("you win within 1 move");
    expect(scoreWords({ kind: "lost", moves: 3 })).toBe("you lose within 3 moves");
    expect(scoreWords({ kind: "estimate", value: 3 })).toBe("you are 1½ chips ahead");
  });

  it("reads back the score it shows", async () => {
    await fc.assert(
      fc.property(arbitraryScore, (score) => {
        const text = scoreText(score);
        switch (score.kind) {
          case "won":
          case "lost": {
            const [, verb, moves] = /^(wins|loses) in (\d+)$/.exec(text) ?? [];
            expect(verb).toBe(score.kind === "won" ? "wins" : "loses");
            expect(Number(moves)).toBe(score.moves);
            break;
          }
          case "estimate": {
            // Chips, in halves, ahead or behind; or even. No bare number of the evaluation.
            if (score.value === 0) {
              expect(text).toBe("even");
              break;
            }
            const [, whole = "", half = "", side] =
              /^(\d*)(½?) chips? (ahead|behind)$/.exec(text) ?? [];
            const halves = 2 * Number(whole === "" ? 0 : whole) + (half === "" ? 0 : 1);
            expect(side === "ahead" ? halves : -halves).toBe(score.value);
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
    expect(cellName({ row: 2, col: 1 })).toBe(`${columnName(1)}${rowName(2)}`);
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

describe("a difference in chips", () => {
  it("counts the evaluation's half-chips as chips, with a half for an odd count", async () => {
    expect(chipsText(1)).toBe("½ chip");
    expect(chipsText(2)).toBe("1 chip");
    expect(chipsText(3)).toBe("1½ chips");
    expect(chipsText(8)).toBe("4 chips");
    await fc.assert(
      fc.property(fc.integer({ min: 1, max: 999 }), (halves) => {
        const [, whole, half] = /^(\d*)(½?) chips?$/.exec(chipsText(halves)) ?? [];
        expect(2 * Number(whole ?? "") + (half === "½" ? 1 : 0)).toBe(halves);
        expect(chipsText(-halves)).toBe(chipsText(halves));
      }),
    );
  });
});

describe("a move next to the best", () => {
  it("is the best, or gives away chips, for whoever moves; a decided move says so", async () => {
    const estimate = (value: number): Score => ({ kind: "estimate", value });
    expect(relativeText(estimate(4), estimate(4), true)).toBe("best");
    expect(relativeText(estimate(1), estimate(4), true)).toBe("\u22121½ chips");
    // Against the viewer, the best is the lowest score for the viewer.
    expect(relativeText(estimate(4), estimate(1), false)).toBe("\u22121½ chips");
    expect(relativeText({ kind: "won", moves: 2 }, estimate(0), true)).toBe("wins in 2");
    expect(relativeText({ kind: "won", moves: 2 }, estimate(0), false)).toBe("loses in 2");
    expect(relativeText(estimate(3), { kind: "won", moves: 1 }, true)).toBe("misses the win");
    expect(relativeText(estimate(3), { kind: "lost", moves: 1 }, true)).toBe("best");
    await fc.assert(
      fc.property(arbitraryScore, fc.boolean(), (score, forViewer) => {
        // A move is as good as itself.
        const text = relativeText(score, score, forViewer);
        expect(text === "best" || /^(wins|loses) in \d+$/.test(text)).toBe(true);
      }),
    );
  });
});

describe("what a move does", () => {
  it("is said in the game's words, or not at all for a quiet move", () => {
    const stable = { kind: "stable" } as const;
    expect(effectText({ explosions: 0, captured: 0, settling: stable })).toBeUndefined();
    expect(effectText({ explosions: 1, captured: 0, settling: stable })).toBe(
      "sets off 1 explosion",
    );
    expect(effectText({ explosions: 3, captured: 0, settling: stable })).toBe(
      "sets off 3 explosions",
    );
    expect(effectText({ explosions: 3, captured: 5, settling: stable })).toBe("captures 5");
    expect(effectText({ explosions: 99, captured: 5, settling: { kind: "endless" } })).toBe(
      "endless!",
    );
    expect(tieText(3)).toBe("3 equally good moves");
    expect(progressText(0)).toBe("thinking…");
    expect(progressText(1)).toBe("looking 1 move ahead");
    expect(progressText(4)).toBe("looking 4 moves ahead");
  });
});
