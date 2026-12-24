import { describe, expect, it } from "vitest";
import { setupOf } from "./arbitraries.test-support";
import type { FromAnalyst } from "./analysis-protocol";
import { EXPAND_MS, createAnalysisServer } from "./analysis-server";
import type { DepthResult, ExpandRequest, ExpandResult, StudyHandle, StudyRequest } from "./engine";

const REQUEST: StudyRequest = {
  setup: setupOf({ rows: 3, cols: 3, players: 2 }),
  history: [],
  viewer: 0,
};

/** A step that completed: its depth is all a test looks at. */
function deepened(steps: number, exact = false): DepthResult {
  return {
    kind: "deepened",
    steps,
    plies: 2 * steps,
    ranking: { mover: 0, ties: [] },
    positions: [],
    exact,
    nodes: 0,
  };
}

/**
 * A fake engine, clock and scheduler: each step of a study takes `stepMs` on the clock, and
 * finishes after `exactAt` steps if given; the tasks scheduled run only when the test says.
 */
function fakeWorld(stepMs: number, exactAt?: number) {
  let time = 0;
  const tasks: (() => void)[] = [];
  const posted: FromAnalyst[] = [];
  const studies: { request: StudyRequest; freed: boolean; budgets: number[] }[] = [];
  const open = (request: StudyRequest): StudyHandle => {
    const study = { request, freed: false, budgets: [] as number[] };
    studies.push(study);
    let steps = 0;
    return {
      nextDepth(budget: number): DepthResult {
        study.budgets.push(budget);
        time += Math.min(stepMs, budget);
        if (stepMs > budget) {
          return { kind: "outOfTime" };
        }
        if (exactAt !== undefined && steps >= exactAt) {
          return { kind: "finished" };
        }
        steps += 1;
        return deepened(steps, steps === exactAt);
      },
      expand({ path }: ExpandRequest, budget: number): ExpandResult {
        expect(budget).toBe(EXPAND_MS);
        return { kind: "refused", refusal: { kind: "illegal", index: path.length } };
      },
      free() {
        study.freed = true;
      },
    };
  };
  const server = createAnalysisServer({
    open: () => Promise.resolve(open),
    post: (message) => posted.push(message),
    now: () => time,
    schedule: (task) => tasks.push(task),
  });
  return {
    server,
    posted,
    studies,
    /** Runs the tasks scheduled, in order, until none is left. */
    run(): void {
      for (let task = tasks.shift(); task !== undefined; task = tasks.shift()) {
        task();
        expect(posted.length).toBeLessThan(100);
      }
    },
    /** Runs the next task only. */
    step(): void {
      tasks.shift()?.();
    },
  };
}

/** The kinds of the answers posted, with their study's number. */
function kinds(posted: readonly FromAnalyst[]): string[] {
  return posted.map((message) =>
    message.kind === "depth"
      ? `${String(message.id)} ${message.result.kind}${message.result.kind === "deepened" ? ` ${String(message.result.steps)}` : ""}`
      : `${String(message.id)} ${message.kind}`,
  );
}

describe("the analysis server", () => {
  it("deepens a study step by step, each with the time left, until its time is spent", async () => {
    const world = fakeWorld(300);
    await world.server.hear({ kind: "study", id: 1, request: REQUEST, budgetMs: 1000 });
    world.run();
    expect(kinds(world.posted)).toEqual([
      "1 deepened 1",
      "1 deepened 2",
      "1 deepened 3",
      "1 outOfTime",
    ]);
    expect(world.studies[0]?.budgets).toEqual([1000, 700, 400, 100]);
    expect(world.studies[0]?.request).toEqual(REQUEST);
  });

  it("stops deepening at an exact step", async () => {
    const world = fakeWorld(10, 2);
    await world.server.hear({ kind: "study", id: 1, request: REQUEST, budgetMs: 1000 });
    world.run();
    expect(kinds(world.posted)).toEqual(["1 deepened 1", "1 deepened 2"]);
  });

  it("answers an expansion between two steps, before the next step", async () => {
    const world = fakeWorld(300);
    await world.server.hear({ kind: "study", id: 1, request: REQUEST, budgetMs: 1000 });
    world.step();
    await world.server.hear({ kind: "expand", id: 1, path: [3, 4] });
    await world.server.hear({ kind: "expand", id: 2, path: [5] });
    world.run();
    expect(kinds(world.posted)).toEqual([
      "1 deepened 1",
      "1 expanded",
      "1 deepened 2",
      "1 deepened 3",
      "1 outOfTime",
    ]);
    expect(world.posted[1]).toEqual({
      kind: "expanded",
      id: 1,
      path: [3, 4],
      result: { kind: "refused", refusal: { kind: "illegal", index: 2 } },
    });
  });

  it("ends a study at a new one or at a stop, answering nothing more about it", async () => {
    const world = fakeWorld(300);
    await world.server.hear({ kind: "study", id: 1, request: REQUEST, budgetMs: 1000 });
    world.step();
    await world.server.hear({ kind: "study", id: 2, request: REQUEST, budgetMs: 1000 });
    expect(world.studies[0]?.freed).toBe(true);
    world.step();
    await world.server.hear({ kind: "stop", id: 1 });
    await world.server.hear({ kind: "expand", id: 1, path: [0] });
    world.step();
    await world.server.hear({ kind: "stop", id: 2 });
    expect(world.studies[1]?.freed).toBe(true);
    world.run();
    expect(kinds(world.posted)).toEqual(["1 deepened 1", "2 deepened 1", "2 deepened 2"]);
  });

  it("answers a failure of the engine about the study it was asked", async () => {
    const posted: FromAnalyst[] = [];
    const server = createAnalysisServer({
      open: () => Promise.reject(new Error("no WebAssembly")),
      post: (message) => posted.push(message),
      now: () => 0,
      schedule: (task) => {
        task();
      },
    });
    await server.hear({ kind: "study", id: 7, request: REQUEST, budgetMs: 1000 });
    expect(posted).toEqual([{ kind: "failed", id: 7, message: "no WebAssembly" }]);
  });
});
