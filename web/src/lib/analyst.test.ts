import { describe, expect, it } from "vitest";
import { setupOf } from "./arbitraries.test-support";
import type { FromAnalyst, ToAnalyst } from "./analysis-protocol";
import { keyOf } from "./analysis-tree";
import { type Position, createAnalyst } from "./analyst.svelte";
import type { Connect, Crashed } from "./computer.svelte";
import type { DepthResult, ExpandResult, Ranking, TreePosition, Vertex } from "./engine";

const BUDGET = 77;
const A: Position = { setup: setupOf({ rows: 3, cols: 3, players: 2 }), history: [4], viewer: 1 };
const B: Position = { ...A, history: [4, 0] };

/** A made-up position at `path`: someone is to move there. */
function positionAt(path: readonly Vertex[]): TreePosition {
  return {
    path: [...path],
    board: { contents: [], players: [] },
    next: { kind: "toMove", player: path.length % 2 },
    effect: { explosions: 0, captured: 0, settling: { kind: "stable" } },
  };
}

/** A made-up ranking of `count` moves from `path`, each with a line of one move, all reported. */
function ranked(path: readonly Vertex[], count: number) {
  const moves = Array.from({ length: count }, (_, vertex) => ({
    vertex,
    score: { kind: "estimate", value: -vertex } as const,
    line: [(vertex + 1) % count],
    spread: { kind: "unmeasured" } as const,
  }));
  const ranking: Ranking = {
    mover: path.length % 2,
    ties: moves.map((move) => ({ score: move.score, moves: [move] })),
  };
  const positions = moves.flatMap((move) => [
    positionAt([...path, move.vertex]),
    positionAt([...path, move.vertex, ...move.line]),
  ]);
  return { ranking, positions };
}

/** A made-up step of the study: `count` moves of the origin at `steps` steps. */
function deepened(steps: number, count: number, exact = false): DepthResult {
  return { kind: "deepened", steps, plies: 2 * steps, exact, nodes: 0, ...ranked([], count) };
}

/** A made-up expansion of the node at `path` at `steps` steps. */
function expanded(path: readonly Vertex[], steps: number, count: number): ExpandResult {
  return {
    kind: "expanded",
    path: [...path],
    steps,
    reach: { kind: "within" },
    nodes: 0,
    ...ranked(path, count),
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
    /** Every message sent, to any worker, in order. */
    get sent(): readonly ToAnalyst[] {
      return workers.flatMap((worker) => worker.sent);
    },
    /** The latest worker says `heard`. */
    say(heard: FromAnalyst | Crashed): void {
      workers.at(-1)?.hear(heard);
    },
  };
}

describe("the analyst", () => {
  it(
    "studies the position shown within its budget, grows the tree with each step, and asks " +
      "for the moves of a node expanded, then again once the study is deeper",
    () => {
      const workers = fakeWorkers();
      const analyst = createAnalyst({ connect: workers.connect, budgetMs: BUDGET });
      analyst.show(A);
      expect(workers.sent).toEqual([
        { kind: "study", id: 1, request: { ...A, history: [...A.history] }, budgetMs: BUDGET },
      ]);
      expect(analyst.tree?.children.get(keyOf([]))).toEqual({ kind: "waiting" });
      expect(analyst.progress).toEqual({ steps: 0, plies: 0, thinking: true });

      workers.say({ kind: "depth", id: 1, result: deepened(1, 3) });
      expect(analyst.progress).toEqual({ steps: 1, plies: 2, thinking: true });
      const root = analyst.tree?.children.get(keyOf([]));
      expect(root?.kind === "ranked" ? root.moves.map((move) => move.vertex) : []).toEqual([
        0, 1, 2,
      ]);
      // Each move's line gives its node a child; nothing is asked while nothing is expanded.
      expect(analyst.tree?.children.get(keyOf([0]))).toMatchObject({
        moves: [{ vertex: 1 }],
        source: { kind: "line" },
      });
      expect(workers.sent).toHaveLength(1);

      // Expanding a node asks for it, and only it, one at a time.
      analyst.act({ kind: "expand", path: [0] });
      analyst.act({ kind: "expand", path: [1] });
      expect(workers.sent.slice(1)).toEqual([{ kind: "expand", id: 1, path: [0] }]);
      workers.say({ kind: "expanded", id: 1, path: [0], result: expanded([0], 1, 2) });
      expect(analyst.tree?.children.get(keyOf([0]))).toMatchObject({
        source: { kind: "ranking", steps: 1 },
      });
      expect(workers.sent.slice(2)).toEqual([{ kind: "expand", id: 1, path: [1] }]);
      workers.say({ kind: "expanded", id: 1, path: [1], result: expanded([1], 1, 2) });
      expect(workers.sent).toHaveLength(3);

      // A deeper step: the nodes expanded are asked for again, and stay shown meanwhile.
      workers.say({ kind: "depth", id: 1, result: deepened(2, 3) });
      expect(analyst.tree?.steps).toBe(2);
      expect(workers.sent.slice(3)).toEqual([{ kind: "expand", id: 1, path: [0] }]);
      expect(analyst.tree?.children.get(keyOf([0]))).toMatchObject({
        source: { kind: "ranking", steps: 1 },
      });
      workers.say({ kind: "expanded", id: 1, path: [0], result: expanded([0], 2, 2) });
      workers.say({ kind: "expanded", id: 1, path: [1], result: expanded([1], 2, 2) });
      expect(workers.sent).toHaveLength(5);

      // The study ends when its time is spent.
      workers.say({ kind: "depth", id: 1, result: { kind: "outOfTime" } });
      expect(analyst.progress).toEqual({ steps: 2, plies: 4, thinking: false });
      expect(workers.workers).toHaveLength(1);
    },
  );

  it("starts afresh after a real move, and ignores the answers about the position before", () => {
    const workers = fakeWorkers();
    const analyst = createAnalyst({ connect: workers.connect, budgetMs: BUDGET });
    analyst.show(A);
    analyst.show(B);
    expect(workers.sent.map((message) => [message.kind, message.id])).toEqual([
      ["study", 1],
      ["study", 2],
    ]);
    workers.say({ kind: "depth", id: 1, result: deepened(1, 3) });
    expect(analyst.tree?.children.get(keyOf([]))).toEqual({ kind: "waiting" });
    expect(analyst.progress?.steps).toBe(0);
    workers.say({ kind: "depth", id: 2, result: deepened(1, 4) });
    const root = analyst.tree?.children.get(keyOf([]));
    expect(root?.kind === "ranked" ? root.moves.length : undefined).toBe(4);
  });

  it("shows a failure, asks nothing more until the next position, then starts a new worker", () => {
    const workers = fakeWorkers();
    const analyst = createAnalyst({ connect: workers.connect, budgetMs: BUDGET });
    analyst.show(A);
    workers.say({ kind: "crashed", message: "out of memory" });
    expect(analyst.failure).toBe("out of memory");
    expect(analyst.tree?.children.get(keyOf([]))).toEqual({
      kind: "failed",
      message: "out of memory",
    });
    expect(analyst.progress?.thinking).toBe(false);
    expect(workers.workers[0]?.closed).toBe(true);
    analyst.act({ kind: "expand", path: [0] });
    expect(workers.sent).toHaveLength(1);
    analyst.show(B);
    expect(analyst.failure).toBeUndefined();
    expect(workers.workers).toHaveLength(2);
    expect(workers.sent.at(-1)).toMatchObject({ kind: "study", id: 2 });
    // A position the engine refuses fails at its root; a node refused fails alone.
    workers.say({ kind: "depth", id: 2, result: deepened(1, 3) });
    analyst.act({ kind: "expand", path: [2] });
    workers.say({
      kind: "expanded",
      id: 2,
      path: [2],
      result: { kind: "refused", refusal: { kind: "decided" } },
    });
    expect(analyst.tree?.children.get(keyOf([2]))?.kind).toBe("failed");
    expect(analyst.failure).toBeUndefined();
    workers.say({ kind: "failed", id: 2, message: "the engine threw" });
    expect(analyst.failure).toBe("the engine threw");
  });

  it(
    "freezes once the player has moved: stops the study, asks and learns nothing more about " +
      "the position left, keeps its tree as it was, and starts afresh at the next",
    () => {
      const workers = fakeWorkers();
      const analyst = createAnalyst({ connect: workers.connect, budgetMs: BUDGET });
      analyst.show(A);
      workers.say({ kind: "depth", id: 1, result: deepened(1, 3) });
      analyst.act({ kind: "expand", path: [0] });
      analyst.freeze();
      expect(workers.sent.at(-1)).toEqual({ kind: "stop", id: 1 });
      expect(analyst.progress?.thinking).toBe(false);
      const frozen = analyst.tree;
      workers.say({ kind: "expanded", id: 1, path: [0], result: expanded([0], 1, 2) });
      workers.say({ kind: "depth", id: 1, result: deepened(2, 3) });
      analyst.act({ kind: "expand", path: [1] });
      expect(workers.sent).toHaveLength(3);
      expect(analyst.tree?.children).toEqual(frozen?.children);
      // The next position follows it: what was known about it stays, as from an earlier study.
      analyst.show(B);
      expect(workers.sent.at(-1)).toMatchObject({ kind: "study", id: 2 });
      expect(analyst.tree?.children.get(keyOf([]))).toMatchObject({
        moves: [{ vertex: 1 }],
        source: { kind: "earlier" },
      });
    },
  );

  it(
    "re-roots the tree at the node a move on the board leads to, keeping what is known there, " +
      "and starts afresh for a position of another game",
    () => {
      const workers = fakeWorkers();
      const analyst = createAnalyst({ connect: workers.connect, budgetMs: BUDGET });
      analyst.show(A);
      workers.say({ kind: "depth", id: 1, result: deepened(1, 3) });
      analyst.act({ kind: "expand", path: [2] });
      workers.say({ kind: "expanded", id: 1, path: [2], result: expanded([2], 1, 4) });
      const before = analyst.tree;
      const known = before?.children.get(keyOf([2]));
      expect(known?.kind).toBe("ranked");
      // The move is made: the study stops, and the tree moves on at once, the node played its root.
      analyst.played([2]);
      expect(workers.sent.at(-1)).toEqual({ kind: "stop", id: 1 });
      expect(analyst.history).toEqual([...A.history, 2]);
      expect(analyst.progress).toBeUndefined();
      const moved = analyst.tree;
      expect(moved?.position).not.toBe(before?.position);
      expect(moved?.children.get(keyOf([]))).toEqual(
        known?.kind === "ranked" ? { ...known, source: { kind: "earlier" } } : undefined,
      );
      // Each move keeps its object, so that the panel draws nothing again.
      const root = moved?.children.get(keyOf([]));
      if (root?.kind === "ranked" && known?.kind === "ranked") {
        root.moves.forEach((move, index) => {
          expect(move).toBe(known.moves[index]);
        });
      }
      // The game then shows the position: its study starts from what is known.
      analyst.show({ ...A, history: [...A.history, 2] });
      expect(workers.sent.at(-1)).toMatchObject({ kind: "study", id: 3 });
      expect(analyst.tree?.children.get(keyOf([]))).toMatchObject({ source: { kind: "earlier" } });
      workers.say({ kind: "depth", id: 3, result: deepened(1, 2) });
      expect(analyst.tree?.children.get(keyOf([]))).toMatchObject({
        source: { kind: "ranking", steps: 1 },
      });
      // Another game: afresh.
      analyst.show({ ...A, setup: setupOf({ rows: 3, cols: 4, players: 2 }) });
      expect(analyst.tree?.children.get(keyOf([]))).toEqual({ kind: "waiting" });
      // A move to a node not known: the root waits.
      analyst.played([0]);
      expect(analyst.tree?.children.get(keyOf([]))).toEqual({ kind: "waiting" });
    },
  );

  it(
    "shows again the tree an earlier position had when moves are taken back to it, as known " +
      "from an earlier study until its new study replaces it, the focus back on the origin; " +
      "and starts afresh for a position it no longer has",
    () => {
      const workers = fakeWorkers();
      const analyst = createAnalyst({ connect: workers.connect, budgetMs: BUDGET });
      analyst.show(A);
      workers.say({ kind: "depth", id: 1, result: deepened(2, 3) });
      analyst.act({ kind: "expand", path: [1] });
      workers.say({ kind: "expanded", id: 1, path: [1], result: expanded([1], 2, 2) });
      analyst.act({ kind: "focus", path: [1] });
      const left = analyst.tree;
      const leftRoot = left?.children.get(keyOf([]));
      // You move, and the computer answers: the tree follows, and the position after is studied.
      analyst.freeze();
      analyst.played([1]);
      analyst.played([0]);
      const after: Position = { ...A, history: [...A.history, 1, 0] };
      analyst.show(after);
      workers.say({ kind: "depth", id: workers.sent.at(-1)?.id ?? -1, result: deepened(1, 2) });

      // Taken back, in a rebuilt game (its setup a fresh object of the same value).
      analyst.show({ ...A, setup: { ...A.setup }, history: [...A.history] });
      const id = workers.sent.at(-1)?.id;
      expect(workers.sent.at(-1)).toMatchObject({ kind: "study", request: { history: A.history } });
      expect(analyst.history).toEqual(A.history);
      const back = analyst.tree;
      expect(back?.position).toBe(id);
      expect(back?.steps).toBe(0);
      expect(back?.focus).toEqual([]);
      expect(back?.expanded).toEqual(left?.expanded);
      const root = back?.children.get(keyOf([]));
      expect(root).toEqual(
        leftRoot?.kind === "ranked" ? { ...leftRoot, source: { kind: "earlier" } } : undefined,
      );
      // Each move keeps its object, so that the panel draws nothing again.
      if (root?.kind === "ranked" && leftRoot?.kind === "ranked") {
        expect(root.moves).toBe(leftRoot.moves);
      }
      expect(back?.children.get(keyOf([1]))).toMatchObject({ source: { kind: "earlier" } });
      // The new study replaces it, and asks again for the node expanded.
      workers.say({ kind: "depth", id: id ?? -1, result: deepened(1, 3) });
      expect(analyst.tree?.children.get(keyOf([]))).toMatchObject({
        source: { kind: "ranking", steps: 1 },
      });
      expect(workers.sent.at(-1)).toEqual({ kind: "expand", id, path: [1] });

      // Further back than the first position shown: afresh.
      analyst.show({ ...A, history: [] });
      expect(analyst.tree?.children.get(keyOf([]))).toEqual({ kind: "waiting" });
      // And forward again to a position whose tree was dropped: re-rooted from what is known.
      analyst.show(after);
      expect(analyst.tree?.children.get(keyOf([]))).toEqual({ kind: "waiting" });
    },
  );

  it("stops: its worker stops, its tree goes, and a late answer changes nothing", () => {
    const workers = fakeWorkers();
    const analyst = createAnalyst({ connect: workers.connect, budgetMs: BUDGET });
    analyst.show(A);
    const [worker] = workers.workers;
    analyst.stop();
    expect(worker?.closed).toBe(true);
    expect(analyst.tree).toBeUndefined();
    expect(analyst.progress).toBeUndefined();
    worker?.hear({ kind: "depth", id: 1, result: deepened(1, 3) });
    expect(analyst.tree).toBeUndefined();
    analyst.act({ kind: "expand", path: [] });
    expect(workers.sent).toHaveLength(1);
  });
});
