// The review's rater, with fake workers: one study per position, the one selected first, each
// rating updated at each step and settled when its study stops; stale answers ignored; a failure
// of the worker shown, and nothing more asked until the next review.

import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { FromAnalyst, ToAnalyst } from "./analysis-protocol";
import { setupOf } from "./arbitraries.test-support";
import type { Connect, Crashed } from "./computer.svelte";
import type { DepthResult, Score, Vertex } from "./engine";
import { createRater, standingOf } from "./rater.svelte";
import type { Finished } from "./review";

const BUDGET = 55;
const GAME: Finished = {
  setup: setupOf({ rows: 3, cols: 3, players: 2 }),
  moves: [4, 0, 8, 2],
  movers: [0, 1, 0, 1],
  end: { kind: "oneOwner", winner: 0 },
};

/** A step of a study at `steps` steps ranking moves 0 to 8, each scored `-vertex`. */
function step(
  steps: number,
  exact = false,
  score: (vertex: Vertex) => Score = (vertex) => ({
    kind: "estimate",
    value: 0 - vertex,
  }),
): DepthResult {
  const moves = Array.from({ length: 9 }, (_, vertex) => ({
    vertex,
    score: score(vertex),
    line: [],
    spread: { kind: "unmeasured" } as const,
  }));
  return {
    kind: "deepened",
    steps,
    plies: 2 * steps,
    exact,
    nodes: 0,
    positions: [],
    ranking: { mover: 0, ties: moves.map((move) => ({ score: move.score, moves: [move] })) },
  };
}

/** Fake workers: what each was sent, whether it was stopped, and a way to make it say something. */
function fakeWorkers() {
  const workers: {
    sent: ToAnalyst[];
    hear: (heard: FromAnalyst | Crashed) => void;
    closed: boolean;
  }[] = [];
  const connect: Connect<ToAnalyst, FromAnalyst> = (hear) => {
    const worker = { sent: [] as ToAnalyst[], hear, closed: false };
    workers.push(worker);
    return {
      send(message) {
        worker.sent.push(message);
      },
      close() {
        worker.closed = true;
      },
    };
  };
  return {
    connect,
    workers,
    get sent(): readonly ToAnalyst[] {
      return workers.flatMap((worker) => worker.sent);
    },
    /** The study last asked for. */
    get last(): Extract<ToAnalyst, { kind: "study" }> | undefined {
      const message = workers.flatMap((worker) => worker.sent).at(-1);
      return message?.kind === "study" ? message : undefined;
    },
    say(heard: FromAnalyst | Crashed): void {
      workers.at(-1)?.hear(heard);
    },
  };
}

describe("the rater", () => {
  it("studies each position for its mover, rating the move played, and settles it when the study stops", () => {
    const workers = fakeWorkers();
    const rater = createRater({ connect: workers.connect, budgetMs: BUDGET });
    rater.start(GAME);
    expect(workers.sent).toEqual([
      {
        kind: "study",
        id: 1,
        request: { setup: GAME.setup, history: [], viewer: 0 },
        budgetMs: BUDGET,
      },
    ]);
    expect(rater.marks).toEqual([undefined, undefined, undefined, undefined]);

    // A step rates the move (4, scored -4, where 0 scores 0): provisional until the study stops.
    workers.say({ kind: "depth", id: 1, result: step(1) });
    expect(rater.marks[0]).toEqual({
      kind: "rated",
      steps: 1,
      final: false,
      judged: {
        rating: { kind: "chips", given: 4 },
        best: { kind: "estimate", value: 0 },
        played: { kind: "estimate", value: -4 },
        bestMove: 0,
      },
    });
    expect(rater.done).toBe(0);
    expect(workers.sent).toHaveLength(1);
    workers.say({ kind: "depth", id: 1, result: { kind: "outOfTime" } });
    expect(rater.marks[0]).toMatchObject({ kind: "rated", steps: 1, final: true });
    expect(rater.done).toBe(1);

    // The next position, for its mover.
    expect(workers.last).toEqual({
      kind: "study",
      id: 2,
      request: { setup: GAME.setup, history: [4], viewer: 1 },
      budgetMs: BUDGET,
    });
    // An exact step settles it at once: the worker says nothing more about it.
    workers.say({ kind: "depth", id: 2, result: step(2, true) });
    expect(rater.marks[1]).toMatchObject({
      kind: "rated",
      final: true,
      judged: { rating: { kind: "best" } },
    });
    expect(workers.last?.request.history).toEqual([4, 0]);
  });

  it("rates the position selected next, once the study in flight stops, and ignores stale answers", () => {
    const workers = fakeWorkers();
    const rater = createRater({ connect: workers.connect, budgetMs: BUDGET });
    rater.start(GAME);
    rater.select(3);
    // Nothing more is asked while a study is in flight.
    expect(workers.sent).toHaveLength(1);
    workers.say({ kind: "depth", id: 1, result: { kind: "finished" } });
    // A study that stopped with no step could not rate its move.
    expect(rater.marks[0]).toEqual({
      kind: "failed",
      message: "It took too long to rate this move.",
    });
    expect(workers.last).toMatchObject({ id: 2, request: { history: [4, 0, 8], viewer: 1 } });
    // An answer about the study before is stale.
    workers.say({ kind: "depth", id: 1, result: step(5) });
    expect(rater.marks[3]).toBeUndefined();
    workers.say({
      kind: "depth",
      id: 2,
      result: { kind: "rejected", error: { kind: "gameOver" } },
    });
    expect(rater.marks[3]).toEqual({
      kind: "failed",
      message: "It could not be rated: the game is over",
    });
    // Then the first not rated.
    expect(workers.last).toMatchObject({ id: 3, request: { history: [4] } });
  });

  it("rates every move once and then stops asking, whatever is selected meanwhile", async () => {
    await fc.assert(
      fc.property(fc.array(fc.nat(), { maxLength: 10 }), (selections) => {
        const workers = fakeWorkers();
        const rater = createRater({ connect: workers.connect, budgetMs: BUDGET });
        rater.start(GAME);
        for (let round = 0; round < 10; round += 1) {
          const selection = selections[round];
          if (selection !== undefined) {
            rater.select(selection % (GAME.moves.length + 1));
          }
          const asked = workers.last;
          if (asked !== undefined) {
            workers.say({ kind: "depth", id: asked.id, result: step(1, true) });
          }
        }
        const studied = workers.sent.flatMap((message) =>
          message.kind === "study" ? [message.request.history.length] : [],
        );
        expect([...studied].sort()).toEqual([0, 1, 2, 3]);
        expect(rater.done).toBe(GAME.moves.length);
        expect(rater.marks.every((mark) => mark?.kind === "rated" && mark.final)).toBe(true);
      }),
    );
  });

  it("rates a missed win as such", () => {
    const workers = fakeWorkers();
    const rater = createRater({ connect: workers.connect, budgetMs: BUDGET });
    rater.start(GAME);
    workers.say({
      kind: "depth",
      id: 1,
      result: step(1, true, (vertex) =>
        vertex === 0 ? { kind: "won", moves: 3 } : { kind: "estimate", value: -vertex },
      ),
    });
    expect(rater.marks[0]).toMatchObject({
      judged: { rating: { kind: "missedWin", moves: 3 }, bestMove: 0 },
    });
  });

  it("shows a failure of the worker and asks nothing more, until the next review; stop ends it", () => {
    const workers = fakeWorkers();
    const rater = createRater({ connect: workers.connect, budgetMs: BUDGET });
    rater.start(GAME);
    workers.say({ kind: "crashed", message: "boom" });
    expect(rater.failure).toBe("boom");
    rater.select(2);
    expect(workers.sent).toHaveLength(1);
    expect(workers.workers[0]?.closed).toBe(true);

    rater.start(GAME);
    expect(rater.failure).toBeUndefined();
    expect(workers.workers).toHaveLength(2);
    workers.say({ kind: "failed", id: 1, message: "no engine" });
    // Not the study in flight (its number is 2): ignored.
    expect(rater.failure).toBeUndefined();
    workers.say({ kind: "failed", id: 2, message: "no engine" });
    expect(rater.failure).toBe("no engine");

    rater.start(GAME);
    rater.stop();
    expect(workers.workers.every((worker) => worker.closed)).toBe(true);
    expect(rater.marks).toEqual([]);
    expect(rater.done).toBe(0);
  });
  it("says a move is pending only while it can still be rated", () => {
    const workers = fakeWorkers();
    const rater = createRater({ connect: workers.connect, budgetMs: BUDGET });
    rater.start(GAME);
    const standings = () => rater.marks.map((mark) => standingOf(mark, rater.failure).kind);
    expect(standings()).toEqual(["pending", "pending", "pending", "pending"]);
    workers.say({ kind: "depth", id: 1, result: step(1) });
    workers.say({ kind: "depth", id: 1, result: { kind: "outOfTime" } });
    workers.say({
      kind: "depth",
      id: 2,
      result: { kind: "rejected", error: { kind: "gameOver" } },
    });
    expect(standings()).toEqual(["rated", "unrated", "pending", "pending"]);
    expect(standingOf(rater.marks[1], rater.failure)).toEqual({
      kind: "unrated",
      message: "It could not be rated: the game is over",
    });
    // Once the worker failed, nothing more is rated: the moves left are not pending, but unrated.
    workers.say({ kind: "crashed", message: "boom" });
    expect(standings()).toEqual(["rated", "unrated", "unrated", "unrated"]);
    expect(standingOf(rater.marks[2], rater.failure)).toEqual({
      kind: "unrated",
      message: "It was not rated.",
    });
  });
});
