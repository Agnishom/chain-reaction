import { describe, expect, it } from "vitest";
import { setupOf } from "./arbitraries.test-support";
import type { FromAnalyst, ToAnalyst } from "./analysis-protocol";
import { BEST, keyOf } from "./analysis-tree";
import { type Position, createAnalyst } from "./analyst.svelte";
import type { Connect, Crashed } from "./computer.svelte";
import type { AnalysisResult, RankedMove, Vertex } from "./engine";

const NODES = 77;
const A: Position = { setup: setupOf({ rows: 3, cols: 3, players: 2 }), history: [4], viewer: 1 };
const B: Position = { ...A, history: [4, 0] };

/** A made-up ranking of `count` moves, none of which ends the game. */
function ranked(count: number): AnalysisResult {
  const moves = Array.from({ length: count }, (_, vertex): RankedMove => ({
    vertex,
    score: { kind: "estimate", value: -vertex },
    board: { contents: [], players: [] },
    next: { kind: "toMove", player: 0 },
  }));
  return { kind: "ranked", mover: 1, moves, depth: 2, nodes: 0 };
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
    /** Every request sent, to any worker, in order. */
    get sent(): readonly ToAnalyst[] {
      return workers.flatMap((worker) => worker.sent);
    },
    /** The latest worker answers its latest request with `result`. */
    answer(result: AnalysisResult): void {
      const worker = workers.at(-1);
      const last = worker?.sent.at(-1);
      if (worker !== undefined && last !== undefined) {
        worker.hear({ kind: "answered", id: last.id, result });
      }
    },
    say(heard: FromAnalyst | Crashed): void {
      workers.at(-1)?.hear(heard);
    },
  };
}

/** The histories of the requests sent, past the position's own. */
function asked(sent: readonly ToAnalyst[], position: Position): readonly Vertex[][] {
  return sent.map((message) => message.request.history.slice(position.history.length));
}

describe("the analyst", () => {
  it(
    "asks one node at a time, for the position shown and the moves to the node, from the " +
      "viewer's point of view, within its budget, until the panel is two levels deep",
    () => {
      const workers = fakeWorkers();
      const analyst = createAnalyst({ connect: workers.connect, nodes: NODES });
      analyst.show(A);
      expect(workers.sent).toHaveLength(1);
      expect(workers.sent[0]?.request).toEqual({ ...A, history: [...A.history], nodes: NODES });
      expect(analyst.tree?.children.get(keyOf([]))).toEqual({ kind: "waiting" });
      // Each answer lets the next request go: the root, then each of its best moves in order.
      for (let answers = 0; answers <= BEST; answers += 1) {
        expect(workers.sent).toHaveLength(answers + 1);
        workers.answer(ranked(BEST + 2));
      }
      expect(workers.sent).toHaveLength(BEST + 1);
      expect(asked(workers.sent, A)).toEqual([
        [],
        ...Array.from({ length: BEST }, (_, vertex) => [vertex]),
      ]);
      expect(workers.workers).toHaveLength(1);
      // Expanding a node asks for it, and only it.
      analyst.act({ kind: "expand", path: [0, 3] });
      expect(asked(workers.sent, A).at(-1)).toEqual([0, 3]);
      workers.answer(ranked(2));
      expect(analyst.tree?.children.get(keyOf([0, 3]))?.kind).toBe("ranked");
      expect(workers.sent).toHaveLength(BEST + 2);
    },
  );

  it("starts afresh after a real move, and ignores the answer about the position before", () => {
    const workers = fakeWorkers();
    const analyst = createAnalyst({ connect: workers.connect, nodes: NODES });
    analyst.show(A);
    analyst.show(B);
    // The request about A is in flight: B's waits for it.
    expect(workers.sent).toHaveLength(1);
    expect(analyst.tree?.children.size).toBe(0);
    workers.answer(ranked(3));
    expect(analyst.tree?.children.get(keyOf([]))).toEqual({ kind: "waiting" });
    expect(workers.sent.at(-1)?.request.history).toEqual(B.history);
    workers.answer(ranked(4));
    const root = analyst.tree?.children.get(keyOf([]));
    expect(root?.kind === "ranked" ? root.moves.length : undefined).toBe(4);
  });

  it("shows a failure, asks nothing more until the next position, then starts a new worker", () => {
    const workers = fakeWorkers();
    const analyst = createAnalyst({ connect: workers.connect, nodes: NODES });
    analyst.show(A);
    workers.say({ kind: "crashed", message: "out of memory" });
    expect(analyst.failure).toBe("out of memory");
    expect(analyst.tree?.children.get(keyOf([]))).toEqual({
      kind: "failed",
      message: "out of memory",
    });
    expect(workers.workers[0]?.closed).toBe(true);
    analyst.act({ kind: "expand", path: [] });
    expect(workers.sent).toHaveLength(1);
    analyst.show(B);
    expect(analyst.failure).toBeUndefined();
    expect(workers.workers).toHaveLength(2);
    expect(workers.sent.at(-1)?.request.history).toEqual(B.history);
    // An answer that the engine refused is a failure of that node only.
    workers.answer({ kind: "rejected", error: { kind: "gameOver" } });
    expect(analyst.tree?.children.get(keyOf([]))?.kind).toBe("failed");
    expect(analyst.failure).toBeUndefined();
  });

  it(
    "freezes once the player has moved: asks nothing more about the position left, keeps its " +
      "tree as it was, and starts afresh at the next",
    () => {
      const workers = fakeWorkers();
      const analyst = createAnalyst({ connect: workers.connect, nodes: NODES });
      analyst.show(A);
      workers.answer(ranked(BEST + 2));
      // The first of the best moves is asked for; the player moves before it is answered.
      expect(workers.sent).toHaveLength(2);
      analyst.freeze();
      const frozen = analyst.tree;
      workers.answer(ranked(3));
      analyst.act({ kind: "expand", path: [1] });
      analyst.act({ kind: "focus", path: [2] });
      expect(workers.sent).toHaveLength(2);
      expect(analyst.tree?.children).toEqual(frozen?.children);
      analyst.show(B);
      expect(workers.sent).toHaveLength(3);
      expect(workers.sent.at(-1)?.request.history).toEqual(B.history);
      expect(analyst.tree?.children.get(keyOf([]))).toEqual({ kind: "waiting" });
    },
  );

  it("stops: its worker stops, its tree goes, and a late answer changes nothing", () => {
    const workers = fakeWorkers();
    const analyst = createAnalyst({ connect: workers.connect, nodes: NODES });
    analyst.show(A);
    const [worker] = workers.workers;
    analyst.stop();
    expect(worker?.closed).toBe(true);
    expect(analyst.tree).toBeUndefined();
    worker?.hear({ kind: "answered", id: 0, result: ranked(3) });
    expect(analyst.tree).toBeUndefined();
    analyst.act({ kind: "expand", path: [] });
    expect(workers.sent).toHaveLength(1);
  });
});
