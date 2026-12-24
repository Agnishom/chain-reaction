// The review of a finished game, its pure part: rating a move against the best, the order of the
// ratings, stepping through the game, its keys, the chart and the summary. Properties over made-up
// scores and rankings, which follow the interface's shapes only.

import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { ratingText, ratingWords, reviewStepText } from "./analysis-text";
import type { Player, Ranking, Score } from "./engine";
import {
  type Rating,
  type Step,
  chartOf,
  columnAt,
  compared,
  isBest,
  judged,
  nextToRate,
  preference,
  reviewKey,
  severity,
  stepped,
  summaryOf,
} from "./review";

/** Any score: a win or a loss in a few moves, or an estimate in half chips. */
const arbitraryScore: fc.Arbitrary<Score> = fc.oneof(
  fc.record({ kind: fc.constant("won" as const), moves: fc.integer({ min: 1, max: 30 }) }),
  fc.record({ kind: fc.constant("lost" as const), moves: fc.integer({ min: 1, max: 30 }) }),
  fc.record({ kind: fc.constant("estimate" as const), value: fc.integer({ min: -60, max: 60 }) }),
);

/** Two scores, the second at least as good as the first: a move played, and the best. */
const arbitraryPair = fc
  .tuple(arbitraryScore, arbitraryScore)
  .map(([a, b]) => (preference(a, b) <= 0 ? { played: a, best: b } : { played: b, best: a }));

/**
 * A ranking as the study gives it: runs of distinct scores, best first, each of distinct moves,
 * every vertex once.
 */
const arbitraryRanking: fc.Arbitrary<Ranking> = fc
  .record({
    scores: fc.uniqueArray(arbitraryScore, {
      minLength: 1,
      maxLength: 6,
      comparator: (a, b) => preference(a, b) === 0,
    }),
    sizes: fc.array(fc.integer({ min: 1, max: 4 }), { minLength: 6, maxLength: 6 }),
    mover: fc.integer({ min: 0, max: 3 }),
  })
  .map(({ scores, sizes, mover }) => {
    const sorted = [...scores].sort((a, b) => preference(b, a));
    let next = 0;
    const ties = sorted.map((score, index) => ({
      score,
      moves: Array.from({ length: sizes[index] ?? 1 }, () => {
        next += 1;
        return {
          vertex: next - 1,
          score,
          line: [],
          spread: { kind: "unmeasured" as const },
        };
      }),
    }));
    return { mover, ties };
  });

describe("rating a move", () => {
  it("orders scores as the player prefers them: a loss, then estimates, then a win", async () => {
    await fc.assert(
      fc.property(arbitraryScore, arbitraryScore, arbitraryScore, (a, b, c) => {
        expect(Math.sign(preference(a, b)) + Math.sign(preference(b, a))).toBe(0);
        expect(preference(a, a)).toBe(0);
        if (preference(a, b) >= 0 && preference(b, c) >= 0) {
          expect(preference(a, c)).toBeGreaterThanOrEqual(0);
        }
      }),
    );
    expect(preference({ kind: "won", moves: 9 }, { kind: "estimate", value: 60 })).toBeGreaterThan(
      0,
    );
    expect(
      preference({ kind: "estimate", value: -60 }, { kind: "lost", moves: 1 }),
    ).toBeGreaterThan(0);
    expect(preference({ kind: "won", moves: 2 }, { kind: "won", moves: 3 })).toBeGreaterThan(0);
    expect(preference({ kind: "lost", moves: 3 }, { kind: "lost", moves: 2 })).toBeGreaterThan(0);
  });

  it("calls a move best exactly when it scores as well as the best, and says what it gave away", async () => {
    await fc.assert(
      fc.property(arbitraryPair, ({ played, best }) => {
        const rating = compared(played, best);
        expect(isBest(rating)).toBe(preference(played, best) === 0);
        expect(severity(rating) > 0).toBe(!isBest(rating));
        switch (rating.kind) {
          case "only":
            throw new Error("compared never says only");
          case "best":
            break;
          case "chips":
            expect(played.kind).toBe("estimate");
            expect(best.kind).toBe("estimate");
            expect(rating.given).toBeGreaterThan(0);
            if (played.kind === "estimate" && best.kind === "estimate") {
              expect(rating.given).toBe(best.value - played.value);
            }
            break;
          case "missedWin":
            expect(best).toEqual({ kind: "won", moves: rating.moves });
            expect(played.kind).not.toBe("won");
            break;
          case "slowerWin":
            expect(best).toEqual({ kind: "won", moves: rating.fastest });
            expect(played).toEqual({ kind: "won", moves: rating.moves });
            expect(rating.moves).toBeGreaterThan(rating.fastest);
            break;
          case "intoLoss":
            expect(best.kind).toBe("estimate");
            expect(played).toEqual({ kind: "lost", moves: rating.moves });
            break;
          case "quickerLoss":
            expect(best).toEqual({ kind: "lost", moves: rating.longest });
            expect(played).toEqual({ kind: "lost", moves: rating.moves });
            expect(rating.moves).toBeLessThan(rating.longest);
            break;
        }
      }),
    );
  });

  it("judges a move by the run it is in, against the first run; a move not ranked is not judged", async () => {
    await fc.assert(
      fc.property(arbitraryRanking, fc.nat(), (ranking, pick) => {
        const all = ranking.ties.flatMap((tie) => tie.moves.map((move) => move.vertex));
        const played = all[pick % all.length] ?? 0;
        const verdict = judged(ranking, played);
        const first = ranking.ties[0];
        expect(verdict).toBeDefined();
        expect(verdict?.best).toEqual(first?.score);
        expect(verdict?.bestMove).toBe(first?.moves[0]?.vertex);
        const inFirst = first?.moves.some((move) => move.vertex === played) ?? false;
        expect(verdict === undefined ? false : isBest(verdict.rating)).toBe(inFirst);
        expect(verdict?.rating.kind === "only").toBe(all.length === 1);
        expect(judged(ranking, all.length)).toBeUndefined();
      }),
    );
  });

  it("ranks a missed win above any chips, and says each rating in words", () => {
    const ratings: Rating[] = [
      { kind: "only" },
      { kind: "best" },
      { kind: "chips", given: 5 },
      { kind: "missedWin", moves: 3 },
      { kind: "slowerWin", moves: 5, fastest: 3 },
      { kind: "intoLoss", moves: 4 },
      { kind: "quickerLoss", moves: 2, longest: 6 },
    ];
    expect(ratings.map(ratingText)).toEqual([
      "only move",
      "best",
      "\u22122½ chips",
      "missed a win in 3",
      "slower win: in 5, not 3",
      "walked into a loss in 4",
      "lost sooner: in 2, not 6",
    ]);
    expect(ratings.map(ratingWords).every((words) => !words.includes("\u2212"))).toBe(true);
    expect(severity({ kind: "missedWin", moves: 9 })).toBeGreaterThan(
      severity({ kind: "chips", given: 400 }),
    );
    expect(
      reviewStepText(
        4,
        23,
        {
          mover: "Vermilion circle",
          cell: "c3",
          rated: { kind: "rated", rating: { kind: "chips", given: 4 }, best: "b1" },
        },
        "",
      ),
    ).toBe("Move 5 of 23: Vermilion circle played c3, gave away 2 chips; best was b1.");
    expect(
      reviewStepText(0, 2, { mover: "Blue square", cell: "a1", rated: { kind: "pending" } }, ""),
    ).toBe("Move 1 of 2: Blue square played a1, not yet rated.");
    // A move that will not be rated is not said to be waiting for it.
    expect(
      reviewStepText(0, 2, { mover: "Blue square", cell: "a1", rated: { kind: "unrated" } }, ""),
    ).toBe("Move 1 of 2: Blue square played a1, not rated.");
    expect(reviewStepText(2, 2, undefined, "Draw.")).toBe("The end, after 2 moves: Draw.");
  });
});

describe("the order of the ratings", () => {
  it("rates the position selected first, if it is not yet, and otherwise the first not rated", async () => {
    await fc.assert(
      fc.property(
        fc.array(fc.boolean(), { maxLength: 30 }),
        fc.integer({ min: -2, max: 32 }),
        (done, selected) => {
          const next = nextToRate(done, selected);
          if (done.every(Boolean)) {
            expect(next).toBeUndefined();
            return;
          }
          expect(next).toBeDefined();
          expect(done[next ?? -1]).toBe(false);
          expect(next).toBe(done[selected] === false ? selected : done.indexOf(false));
        },
      ),
    );
  });

  it("rates every position once, whatever is selected meanwhile", async () => {
    await fc.assert(
      fc.property(fc.integer({ min: 0, max: 30 }), fc.array(fc.nat()), (count, selections) => {
        const done = Array.from({ length: count }, () => false);
        const order: number[] = [];
        let selected = 0;
        for (let round = 0; round <= count; round += 1) {
          selected = selections[round] ?? selected;
          const next = nextToRate(done, selected % Math.max(count, 1));
          if (next === undefined) {
            break;
          }
          done[next] = true;
          order.push(next);
        }
        expect([...order].sort((a, b) => a - b)).toEqual(
          Array.from({ length: count }, (_, index) => index),
        );
      }),
    );
  });
});

describe("stepping through the game", () => {
  const steps: Step[] = ["first", "previous", "next", "last"];

  it("stays within the game, and next and previous undo each other inside it", async () => {
    await fc.assert(
      fc.property(
        fc.integer({ min: 1, max: 60 }),
        fc.nat(),
        fc.array(fc.constantFrom(...steps)),
        (positions, start, walk) => {
          let at = start % positions;
          for (const step of walk) {
            const next = stepped(at, step, positions);
            expect(next).toBeGreaterThanOrEqual(0);
            expect(next).toBeLessThan(positions);
            if (step === "next" && at < positions - 1) {
              expect(next).toBe(at + 1);
              expect(stepped(next, "previous", positions)).toBe(at);
            }
            if (step === "previous" && at > 0) {
              expect(next).toBe(at - 1);
            }
            at = next;
          }
          expect(stepped(at, "first", positions)).toBe(0);
          expect(stepped(at, "last", positions)).toBe(positions - 1);
        },
      ),
    );
  });

  it("steps with the arrows, Home and End, unless a modifier is held", () => {
    const key = (
      name: string,
      modifier: Partial<Record<"ctrlKey" | "metaKey" | "altKey", boolean>> = {},
    ) => reviewKey({ key: name, ctrlKey: false, metaKey: false, altKey: false, ...modifier });
    expect(
      ["ArrowLeft", "ArrowRight", "Home", "End", "ArrowUp", "a"].map((name) => key(name)),
    ).toEqual(["previous", "next", "first", "last", undefined, undefined]);
    expect(key("ArrowLeft", { altKey: true })).toBeUndefined();
    expect(key("Home", { ctrlKey: true })).toBeUndefined();
    expect(key("End", { metaKey: true })).toBeUndefined();
  });

  it("takes a click on the chart to the column under it", async () => {
    await fc.assert(
      fc.property(
        fc.integer({ min: 1, max: 80 }),
        fc.double({ min: -0.5, max: 1.5, noNaN: true }),
        (count, x) => {
          const column = columnAt(x, count);
          expect(column).toBeGreaterThanOrEqual(0);
          expect(column).toBeLessThan(count);
          if (x >= 0 && x < 1) {
            expect(column / count).toBeLessThanOrEqual(x);
            expect((column + 1) / count).toBeGreaterThan(x);
          }
        },
      ),
    );
  });
});

describe("the chart of the advantage", () => {
  /** A game's values (some not rated yet), movers and winner. */
  const arbitraryGame = fc
    .record({
      players: fc.integer({ min: 2, max: 4 }),
      values: fc.array(fc.option(arbitraryScore, { nil: undefined }), { maxLength: 30 }),
      reference: fc.nat(),
      winner: fc.option(fc.nat(), { nil: undefined }),
      seed: fc.array(fc.nat(), { minLength: 30, maxLength: 30 }),
    })
    .map(({ players, values, reference, winner, seed }) => ({
      players,
      values,
      movers: values.map((_, index) => (seed[index] ?? 0) % players),
      reference: reference % players,
      winner: winner === undefined ? undefined : winner % players,
      scale: 9,
    }));

  it("has a column per position and one for the end, leaning towards the player it is drawn for", async () => {
    await fc.assert(
      fc.property(arbitraryGame, (game) => {
        const columns = chartOf(game);
        expect(columns).toHaveLength(game.values.length + 1);
        columns.forEach((column, index) => {
          const value = game.values[index];
          if (index < game.values.length && value === undefined) {
            expect(column).toEqual({ lean: undefined, player: undefined });
            return;
          }
          const lean = column.lean ?? Number.NaN;
          expect(lean).toBeGreaterThanOrEqual(0);
          expect(lean).toBeLessThanOrEqual(1);
          expect(column.player === undefined).toBe(lean === 0.5);
          if (game.players === 2 && lean !== 0.5) {
            expect(column.player === game.reference).toBe(lean > 0.5);
          }
          if (game.players > 2 && index < game.values.length && lean !== 0.5) {
            expect(column.player).toBe(game.movers[index]);
          }
          if (value?.kind === "won") {
            const towards = game.players > 2 || game.movers[index] === game.reference;
            expect(lean).toBe(towards ? 1 : 0);
          }
        });
        const last = columns.at(-1);
        if (game.winner === undefined) {
          expect(last).toEqual({ lean: 0.5, player: undefined });
        } else {
          expect(last?.player).toBe(game.winner);
        }
      }),
    );
  });

  it("with two players, mirrors when drawn for the other player", async () => {
    await fc.assert(
      fc.property(arbitraryGame, (game) => {
        const duel = { ...game, players: 2, movers: game.movers.map((mover) => mover % 2) };
        const winner = duel.winner === undefined ? undefined : duel.winner % 2;
        const ours = chartOf({ ...duel, winner, reference: 0 });
        const theirs = chartOf({ ...duel, winner, reference: 1 });
        ours.forEach((column, index) => {
          const mirror = theirs[index];
          if (column.lean === undefined) {
            expect(mirror?.lean).toBeUndefined();
          } else {
            expect(1 - (mirror?.lean ?? Number.NaN)).toBeCloseTo(column.lean);
          }
          expect(mirror?.player).toBe(column.player);
        });
      }),
    );
  });
});

describe("the summary at the end", () => {
  const arbitraryRating: fc.Arbitrary<Rating> = arbitraryPair.map(({ played, best }) =>
    compared(played, best),
  );

  it("counts each player's moves rated and best, and lists their worst, worst first", async () => {
    await fc.assert(
      fc.property(
        fc.integer({ min: 2, max: 4 }),
        fc.array(fc.tuple(fc.option(arbitraryRating, { nil: undefined }), fc.nat())),
        fc.integer({ min: 1, max: 4 }),
        (players, moves, most) => {
          const ratings = moves.map(([rating]) => rating);
          const movers: Player[] = moves.map(([, mover]) => mover % players);
          const summary = summaryOf(ratings, movers, players, most);
          expect(summary.map((entry) => entry.player)).toEqual(
            Array.from({ length: players }, (_, player) => player),
          );
          for (const entry of summary) {
            const own = ratings.filter(
              (rating, index) => rating !== undefined && movers[index] === entry.player,
            );
            expect(entry.rated).toBe(own.length);
            expect(entry.best).toBe(
              own.filter((rating) => rating !== undefined && isBest(rating)).length,
            );
            expect(entry.worst.length).toBeLessThanOrEqual(most);
            const severities = entry.worst.map((index) => {
              const rating = ratings[index];
              expect(movers[index]).toBe(entry.player);
              expect(rating === undefined ? true : isBest(rating)).toBe(false);
              return rating === undefined ? 0 : severity(rating);
            });
            expect(severities).toEqual([...severities].sort((a, b) => b - a));
            expect(entry.worst.length).toBe(Math.min(most, entry.rated - entry.best));
          }
        },
      ),
    );
  });
});
