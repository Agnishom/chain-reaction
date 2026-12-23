import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { End, Outcome } from "./engine";
import { winnerOf } from "./match.svelte";
import { playerName, playerTitle } from "./players";
import {
  endAnnouncement,
  endReason,
  resultText,
  ruleName,
  ruleSummary,
  unavailabilityText,
} from "./rules-text";
import { RULE_KINDS, unavailability } from "./setup";

const PLAYERS = 6;
const arbitraryPlayer = fc.integer({ min: 0, max: PLAYERS - 1 });
const arbitraryOutcome: fc.Arbitrary<Outcome> = fc.oneof(
  fc.constant<Outcome>({ kind: "drawn" }),
  arbitraryPlayer.map((player): Outcome => ({ kind: "won", player })),
);

/** The ends of each kind: a record, so that a new kind of end is a compile error here. */
const ENDS: Record<End["kind"], fc.Arbitrary<End>> = {
  endless: fc
    .tuple(arbitraryPlayer, arbitraryPlayer)
    .map(([winner, mover]): End => ({ kind: "endless", winner, mover })),
  noOneCanPlace: arbitraryOutcome.map((outcome): End => ({ kind: "noOneCanPlace", outcome })),
  eliminated: arbitraryPlayer.map((winner): End => ({ kind: "eliminated", winner })),
  oneOwner: arbitraryPlayer.map((winner): End => ({ kind: "oneOwner", winner })),
  horizon: arbitraryOutcome.map((outcome): End => ({ kind: "horizon", outcome })),
};

const arbitraryEnd = fc.oneof(...Object.values(ENDS));
const arbitraryMoves = fc.integer({ min: 1, max: 700 });

describe("the words for the end of a game", () => {
  it("name the winner, or a draw, and no other player but the mover of an endless reaction", async () => {
    await fc.assert(
      fc.property(arbitraryEnd, arbitraryMoves, (end, moves) => {
        const winner = winnerOf(end);
        const result = resultText(end);
        expect(result).toBe(winner === undefined ? "Draw" : `${playerTitle(winner)} wins`);
        const others = Array.from({ length: PLAYERS }, (_, p) => p).filter((p) => p !== winner);
        const named = others.filter((p) => endReason(end, moves).includes(playerName(p)));
        // Under Misère the winner did not set off the endless reaction: its mover is named.
        const mover = end.kind === "endless" && end.mover !== end.winner ? [end.mover] : [];
        expect(named).toEqual(mover);
      }),
    );
  });

  it("give each kind of end its own reason, whoever won", async () => {
    await fc.assert(
      fc.property(
        fc.record(ENDS),
        fc.constantFrom<End["kind"]>(...(Object.keys(ENDS) as End["kind"][])),
        arbitraryMoves,
        (ends, kind, moves) => {
          const reason = endReason(ends[kind], moves);
          for (const [other, end] of Object.entries(ends)) {
            if (other !== kind) {
              expect(endReason(end, moves)).not.toBe(reason);
            }
          }
        },
      ),
    );
  });

  it("tell an endless reaction that wins for its mover from one that loses (Misère)", async () => {
    await fc.assert(
      fc.property(arbitraryPlayer, arbitraryPlayer, arbitraryMoves, (winner, mover, moves) => {
        const reason = endReason({ kind: "endless", winner, mover }, moves);
        const won = endReason({ kind: "endless", winner: mover, mover }, moves);
        expect(reason === won).toBe(winner === mover);
      }),
    );
  });

  it("say how many moves a fixed horizon lasted", async () => {
    await fc.assert(
      fc.property(ENDS.horizon, arbitraryMoves, (end, moves) => {
        expect(endReason(end, moves)).toContain(String(moves));
      }),
    );
  });

  it("are announced as the reason, then the result", async () => {
    await fc.assert(
      fc.property(arbitraryEnd, arbitraryMoves, (end, moves) => {
        expect(endAnnouncement(end, moves)).toBe(`${endReason(end, moves)}. ${resultText(end)}.`);
      }),
    );
  });
});

describe("the words for the end rules", () => {
  it("give each rule its own name and line, and say why a rule is not offered", () => {
    const names = RULE_KINDS.map(ruleName);
    expect(new Set(names).size).toBe(RULE_KINDS.length);
    const lines = RULE_KINDS.map((kind) =>
      ruleSummary(kind === "fixedHorizon" ? { kind, moves: 40 } : { kind }),
    );
    expect(new Set(lines).size).toBe(RULE_KINDS.length);
    expect(ruleSummary({ kind: "fixedHorizon", moves: 40 })).toContain("40");
    const reasons = [2, 3, 4, 5, 6].flatMap((players) =>
      RULE_KINDS.flatMap((kind) => {
        const why = unavailability(kind, players);
        return why === undefined ? [] : [unavailabilityText(why)];
      }),
    );
    expect(new Set(reasons).size).toBe(2);
  });
});
