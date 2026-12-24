import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { arbitrarySize, gameView, setupOf } from "./arbitraries.test-support";
import type { ToComputer } from "./computer-protocol";
import {
  type ComputerFault,
  type Connect,
  type Heard,
  createComputer,
  faultText,
  moveSeed,
  workerConnect,
} from "./computer.svelte";
import type { ComputerResult, Setup, Status, Vertex } from "./engine";
import type { Sleep } from "./match.svelte";
import type { MoveRequest } from "./moves.svelte";

const SETUP: Setup = setupOf({ rows: 3, cols: 3, players: 2 });
const BUDGET_MS = 123;

/** The vertices that the tests' answers choose among. */
const VERTICES: readonly Vertex[] = Array.from({ length: 25 }, (_, vertex) => vertex);

/** What the computer is asked in a game of `setup` after `history`, where `legal` may be played. */
function request(
  history: readonly Vertex[],
  setup: Setup = SETUP,
  legal: readonly Vertex[] = VERTICES,
): MoveRequest {
  const status: Status = { kind: "toMove", player: 1, legal: [...legal] };
  return {
    setup,
    history,
    view: gameView(setup, [], status, history.length),
    player: 1,
    legal,
  };
}

/** The engine's answer: the move at `vertex`. */
function chosen(vertex: Vertex): ComputerResult {
  return { kind: "chosen", vertex, depth: 1, nodes: 0 };
}

/** A clock on which no time passes. */
const instant: Sleep = () => Promise.resolve();

/** Lets every pending promise and timer run. */
function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

/**
 * Fake workers: what the computer sends each, and a way to make each say something. Workers are
 * numbered in the order they were started. With `failing`, starting a worker, or sending it a
 * request, throws.
 */
function fakeWorkers() {
  const workers: { sent: ToComputer[]; hear: (heard: Heard) => void; closed: boolean }[] = [];
  const failing: { connect: boolean; send: boolean } = { connect: false, send: false };
  const connect: Connect = (hear) => {
    if (failing.connect) {
      throw new Error("no workers here");
    }
    const worker = { sent: [] as ToComputer[], hear, closed: false };
    workers.push(worker);
    return {
      send(message) {
        if (failing.send) {
          throw new Error("could not clone");
        }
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
    failing,
    /** The requests the latest worker was sent. */
    get sent(): readonly ToComputer[] {
      return workers.at(-1)?.sent ?? [];
    },
    /** Makes the latest worker say `heard`, or worker `index`. */
    say(heard: Heard, index = workers.length - 1): void {
      workers[index]?.hear(heard);
    },
  };
}

/** How a promise has settled so far. */
function settled<T>(promise: Promise<T>) {
  const state: { value?: T; error?: unknown; done: boolean } = { done: false };
  void promise.then(
    (value) => {
      state.value = value;
      state.done = true;
    },
    (error: unknown) => {
      state.error = error;
      state.done = true;
    },
  );
  return state;
}

describe("the seed of a move", () => {
  it("is a 32-bit word that differs at every move of a game, and from game to game", async () => {
    const u32 = fc.nat({ max: 0xffffffff });
    await fc.assert(
      fc.property(u32, u32, u32, (game, a, b) => {
        const seed = moveSeed(game, a);
        expect(Number.isInteger(seed) && seed >= 0 && seed <= 0xffffffff).toBe(true);
        expect(moveSeed(game, a)).toBe(seed);
        // Distinct moves of one game, and the same move of distinct games, get distinct seeds.
        expect(moveSeed(game, b) === seed).toBe(a === b);
        expect(moveSeed(b, a) === seed).toBe(game === b);
      }),
    );
  });
});

describe("the computer", () => {
  it(
    "asks the worker for the move of the game sent, seeded by the game and the move, and " +
      "answers each request with the worker's answer to it, in whatever order they come",
    async () => {
      await fc.assert(
        fc.property(
          fc.nat({ max: 0xffffffff }),
          fc.array(
            fc.record({
              size: arbitrarySize,
              history: fc.array(fc.nat(24), { maxLength: 6 }),
              vertex: fc.nat(24),
            }),
            { minLength: 1, maxLength: 5 },
          ),
          fc.func(fc.nat()),
          async (game, asks, order) => {
            const fake = fakeWorkers();
            const computer = createComputer({
              connect: fake.connect,
              budgetMs: BUDGET_MS,
              sleep: instant,
            });
            const signal = new AbortController().signal;
            const answers = asks.map(({ size, history }) =>
              settled(computer.source(game)(request(history, setupOf(size)), signal)),
            );
            await flush();
            // One worker, sent every request as it came.
            expect(fake.workers).toHaveLength(1);
            expect(fake.sent.map((message) => message.request)).toEqual(
              asks.map(({ size, history }) => ({
                setup: setupOf(size),
                history,
                seed: moveSeed(game, history.length),
                budgetMs: BUDGET_MS,
              })),
            );
            // The worker answers in an order of its own.
            const pending = [...fake.sent];
            while (pending.length > 0) {
              const [message] = pending.splice(order(pending.length) % pending.length, 1);
              if (message !== undefined) {
                const vertex = asks[fake.sent.indexOf(message)]?.vertex ?? -1;
                fake.say({ kind: "answered", id: message.id, result: chosen(vertex) });
              }
            }
            await flush();
            expect(answers.map((answer) => answer.value)).toEqual(asks.map((ask) => ask.vertex));
            expect(computer.fault).toBeUndefined();
          },
        ),
        { numRuns: 50 },
      );
    },
  );

  it("takes at least the minimum time over a move", async () => {
    const fake = fakeWorkers();
    const waits: { ms: number; done: () => void }[] = [];
    const sleep: Sleep = (ms) =>
      new Promise((resolve) => {
        waits.push({ ms, done: resolve });
      });
    const computer = createComputer({ connect: fake.connect, minimumMs: 250, sleep });
    const answer = settled(computer.source(7)(request([]), new AbortController().signal));
    await flush();
    fake.say({ kind: "answered", id: fake.sent[0]?.id ?? -1, result: chosen(4) });
    await flush();
    expect(waits.map((wait) => wait.ms)).toEqual([250]);
    expect(answer.done).toBe(false);
    waits[0]?.done();
    await flush();
    expect(answer.value).toBe(4);
  });

  it("rejects once the game is abandoned, drops the answer, and answers the next game", async () => {
    const fake = fakeWorkers();
    const computer = createComputer({ connect: fake.connect, sleep: instant });
    const abandon = new AbortController();
    const first = settled(computer.source(1)(request([]), abandon.signal));
    await flush();
    abandon.abort(new Error("abandoned"));
    await flush();
    expect(first.error).toEqual(new Error("abandoned"));

    const second = settled(computer.source(2)(request([3]), new AbortController().signal));
    await flush();
    const [old, next] = fake.sent;
    // The answer to the abandoned request comes late, and goes nowhere.
    fake.say({ kind: "answered", id: old?.id ?? -1, result: chosen(5) });
    fake.say({ kind: "answered", id: next?.id ?? -1, result: chosen(6) });
    await flush();
    expect(first.value).toBeUndefined();
    expect(second.value).toBe(6);
    expect(computer.fault).toBeUndefined();
  });

  it(
    "cancels the move it is thinking of: its worker stops, the request rejects with its game, " +
      "and the next starts another; an idle worker is kept, and a fault is forgotten",
    async () => {
      const fake = fakeWorkers();
      const computer = createComputer({ connect: fake.connect, sleep: instant });
      // Idle: nothing to cancel, and the worker stays.
      const first = settled(computer.source(1)(request([]), new AbortController().signal));
      await flush();
      fake.say({ kind: "answered", id: fake.sent[0]?.id ?? -1, result: chosen(0) });
      await flush();
      expect(first.value).toBe(0);
      computer.cancel();
      expect(fake.workers.map((worker) => worker.closed)).toEqual([false]);

      // Thinking: the worker stops, and the request rejects when its game is abandoned.
      const abandon = new AbortController();
      const thinking = settled(computer.source(1)(request([0, 1]), abandon.signal));
      await flush();
      computer.cancel();
      expect(fake.workers.map((worker) => worker.closed)).toEqual([true]);
      abandon.abort(new Error("abandoned"));
      await flush();
      expect(thinking.error).toEqual(new Error("abandoned"));

      // A fault of the position left is forgotten; the next request starts another worker.
      const abandonNext = new AbortController();
      const faulty = settled(computer.source(1)(request([], SETUP, [0]), abandonNext.signal));
      await flush();
      expect(fake.workers).toHaveLength(2);
      fake.say({ kind: "answered", id: fake.sent.at(-1)?.id ?? -1, result: chosen(5) });
      await flush();
      expect(computer.fault).toEqual({ kind: "illegal", vertex: 5 });
      computer.cancel();
      expect(computer.fault).toBeUndefined();
      abandonNext.abort(new Error("abandoned"));
      await flush();
      expect(faulty.error).toEqual(new Error("abandoned"));
    },
  );

  it("reports a failure as its fault, and waits until the game is abandoned", async () => {
    const failures: {
      readonly heard: (id: number) => Heard;
      readonly text: string;
      /** Whether the worker failed, and is given up; otherwise it answered, and is kept. */
      readonly failed: boolean;
    }[] = [
      {
        heard: (id) => ({ kind: "failed", id, message: "no engine" }),
        text: "The computer failed: no engine",
        failed: true,
      },
      {
        heard: () => ({ kind: "crashed", message: "out of memory" }),
        text: "The computer failed: out of memory",
        failed: true,
      },
      {
        heard: (id) => ({
          kind: "answered",
          id,
          result: {
            kind: "rejected",
            error: { kind: "illegal", index: 2, error: { kind: "notAVertex" } },
          },
        }),
        text: "The computer could not move: move 3 of the game is not allowed",
        failed: false,
      },
      {
        heard: (id) => ({
          kind: "answered",
          id,
          result: { kind: "rejected", error: { kind: "gameOver" } },
        }),
        text: "The computer could not move: the game is over",
        failed: false,
      },
      {
        // The request's only legal move is 0: the page's engine would reject 5.
        heard: (id) => ({ kind: "answered", id, result: chosen(5) }),
        text: "The computer failed: it chose a move that is not allowed",
        failed: false,
      },
    ];
    for (const { heard, text, failed } of failures) {
      const fake = fakeWorkers();
      const computer = createComputer({ connect: fake.connect, sleep: instant });
      const abandon = new AbortController();
      const answer = settled(computer.source(1)(request([], SETUP, [0]), abandon.signal));
      await flush();
      fake.say(heard(fake.sent[0]?.id ?? -1));
      await flush();
      expect(answer.done).toBe(false);
      const { fault } = computer;
      expect(fault === undefined ? undefined : faultText(fault)).toBe(text);
      expect(fake.workers.map((worker) => worker.closed)).toEqual([failed]);

      abandon.abort(new Error("abandoned"));
      await flush();
      expect(answer.error).toEqual(new Error("abandoned"));
      // The fault stays until the game is left.
      expect(computer.fault).toEqual(fault);
      computer.stop();
      expect(computer.fault).toBeUndefined();
    }
  });

  it("fails every request in flight when its worker fails, and starts another", async () => {
    const failures: ((id: number) => Heard)[] = [
      () => ({ kind: "crashed", message: "out of memory" }),
      (id) => ({ kind: "failed", id, message: "out of memory" }),
    ];
    for (const failure of failures) {
      const fake = fakeWorkers();
      const computer = createComputer({ connect: fake.connect, sleep: instant });
      const signal = new AbortController().signal;
      const answers = [
        settled(computer.source(1)(request([]), signal)),
        settled(computer.source(2)(request([1]), signal)),
      ];
      await flush();
      fake.say(failure(fake.sent[0]?.id ?? -1));
      await flush();
      expect(answers.map((answer) => answer.done)).toEqual([false, false]);
      expect(computer.fault).toEqual({ kind: "failed", message: "out of memory" });
      expect(fake.workers.map((worker) => worker.closed)).toEqual([true]);

      const next = settled(computer.source(3)(request([]), signal));
      await flush();
      expect(fake.workers).toHaveLength(2);
      // The failed worker is heard no more.
      fake.say({ kind: "answered", id: fake.workers[0]?.sent[1]?.id ?? -1, result: chosen(1) }, 0);
      fake.say({ kind: "answered", id: fake.sent[0]?.id ?? -1, result: chosen(0) });
      await flush();
      expect(answers.map((answer) => answer.done)).toEqual([false, false]);
      expect(next.value).toBe(0);
    }
  });

  it(
    "keeps each fault to the game it arose in, and settles each move with a legal vertex or the " +
      "game's abandonment, whatever goes wrong and whenever the game is left",
    async () => {
      /** What happens to a game's first request. */
      type Event =
        "legal" | "illegal" | "refused" | "failed" | "crashed" | "connectThrows" | "sendThrows";
      /** When the game is left: before the answer, during the minimum wait, or after the move. */
      type Leaving = "beforeAnswer" | "duringWait" | "after";
      const expectedFault = (event: Event): ComputerFault["kind"] | undefined => {
        switch (event) {
          case "legal":
            return undefined;
          case "illegal":
            return "illegal";
          case "refused":
            return "refused";
          case "failed":
          case "crashed":
          case "connectThrows":
          case "sendThrows":
            return "failed";
        }
      };
      await fc.assert(
        fc.property(
          fc.array(
            fc.record({
              event: fc.constantFrom<Event>(
                "legal",
                "illegal",
                "refused",
                "failed",
                "crashed",
                "connectThrows",
                "sendThrows",
              ),
              leaving: fc.constantFrom<Leaving>("beforeAnswer", "duringWait", "after"),
            }),
            { minLength: 1, maxLength: 6 },
          ),
          async (games) => {
            const fake = fakeWorkers();
            // A clock whose waits end when released, or when their game is abandoned.
            const waits: (() => void)[] = [];
            const sleep: Sleep = (_ms, signal) =>
              new Promise((resolve) => {
                waits.push(resolve);
                signal.addEventListener("abort", () => {
                  resolve();
                });
              });
            const computer = createComputer({ connect: fake.connect, sleep });
            for (const [game, { event, leaving }] of games.entries()) {
              expect(computer.fault).toBeUndefined();
              fake.failing.connect = event === "connectThrows";
              fake.failing.send = event === "sendThrows";
              const abandon = new AbortController();
              const reason = new Error(`game ${String(game)} abandoned`);
              const workersBefore = fake.workers.length;
              const answer = settled(
                computer.source(game)(request([], SETUP, [0]), abandon.signal),
              );
              await flush();
              // Each game asks a worker of its own.
              const asked = fake.workers.length > workersBefore;
              expect(asked).toBe(event !== "connectThrows");
              if (leaving === "beforeAnswer") {
                abandon.abort(reason);
                await flush();
              }
              const id = fake.sent[0]?.id ?? -1;
              switch (event) {
                case "legal":
                  fake.say({ kind: "answered", id, result: chosen(0) });
                  break;
                case "illegal":
                  fake.say({ kind: "answered", id, result: chosen(7) });
                  break;
                case "refused":
                  fake.say({
                    kind: "answered",
                    id,
                    result: { kind: "rejected", error: { kind: "gameOver" } },
                  });
                  break;
                case "failed":
                  fake.say({ kind: "failed", id, message: "no engine" });
                  break;
                case "crashed":
                  fake.say({ kind: "crashed", message: "out of memory" });
                  break;
                case "connectThrows":
                case "sendThrows":
                  break;
              }
              await flush();
              if (leaving === "duringWait") {
                abandon.abort(reason);
                await flush();
              }
              for (const release of waits.splice(0)) {
                release();
              }
              await flush();
              if (leaving === "after") {
                const fault = expectedFault(event);
                expect(computer.fault?.kind).toBe(fault);
                expect(answer.value).toBe(fault === undefined ? 0 : undefined);
                abandon.abort(reason);
                await flush();
                expect(answer.error).toBe(fault === undefined ? undefined : reason);
              } else {
                // An abandoned game gets neither a move nor a fault.
                expect(computer.fault).toBeUndefined();
                expect(answer.value).toBeUndefined();
                expect(answer.error).toBe(reason);
              }
              computer.stop();
              // Leaving the game stops its worker.
              expect(fake.workers.every((worker) => worker.closed)).toBe(true);
            }
            expect(computer.fault).toBeUndefined();
          },
        ),
        { numRuns: 100 },
      );
    },
  );
});

/** A Worker as `workerConnect` uses it: events, and what it was posted and whether it stopped. */
class FakeWorker extends EventTarget {
  readonly posted: unknown[] = [];
  terminated = false;
  postMessage(message: unknown): void {
    this.posted.push(message);
  }
  terminate(): void {
    this.terminated = true;
  }
}

describe("a worker's connection", () => {
  it("passes on its messages, reports its failures, and stops it", () => {
    const worker = new FakeWorker();
    const heard: Heard[] = [];
    // The fake has every member of Worker that workerConnect uses.
    const channel = workerConnect(() => worker as unknown as Worker)((message) => {
      heard.push(message);
    });
    const request: ToComputer = {
      kind: "choose",
      id: 3,
      request: { setup: SETUP, history: [], seed: 1, budgetMs: BUDGET_MS },
    };
    channel.send(request);
    expect(worker.posted).toEqual([request]);

    const answer: Heard = { kind: "answered", id: 3, result: chosen(2) };
    worker.dispatchEvent(new MessageEvent("message", { data: answer }));
    // A worker that failed to load gives a plain event, with no message.
    worker.dispatchEvent(new Event("error"));
    worker.dispatchEvent(Object.assign(new Event("error"), { message: "trapped" }));
    worker.dispatchEvent(new Event("messageerror"));
    expect(heard).toEqual([
      answer,
      { kind: "crashed", message: "its worker failed" },
      { kind: "crashed", message: "trapped" },
      { kind: "crashed", message: "a message from its worker could not be read" },
    ]);

    expect(worker.terminated).toBe(false);
    channel.close();
    expect(worker.terminated).toBe(true);
  });
});
