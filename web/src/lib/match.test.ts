import * as fc from "fast-check";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { type Size, arbitrarySize, gameView, setupOf } from "./arbitraries.test-support";
import type {
  End,
  GameHandle,
  GameView,
  MoveReport,
  Player,
  Setup,
  Snapshot,
  Status,
  Vertex,
  Wave,
} from "./engine";
import { type Frame, restingFrame } from "./frame";
import { type Shown, type Sleep, createMatch } from "./match.svelte";
import type { MoveRequest, MoveSource } from "./moves.svelte";
import { type Motion, REACTION_WAVE_MS, reactionStep, timeline } from "./timeline";

/** A turn of a scripted game: who is to move, and how many illegal moves their seat tries. */
interface Turn {
  readonly player: Player;
  readonly rejections: number;
}

/** The vertices every player may play in the fake game. */
const LEGAL: readonly Vertex[] = [0, 1];
const ILLEGAL: Vertex = 99;
/** A game that ends in a draw. */
const DRAWN: End = { kind: "noOneCanPlace", outcome: { kind: "drawn" } };

/**
 * A fake engine that follows a script of turns, ignoring the rules: the UI must take whose turn
 * it is from the status alone. Turns may skip players. Each move's board is distinct.
 */
function scriptedGame(size: Size, script: readonly Turn[], end: End) {
  let setup: Setup = setupOf(size);
  let index = 0;
  let plays = 0;

  const snapshot = (at: number): Snapshot => ({
    contents: Array.from({ length: setup.rows * setup.cols }, () => ({
      kind: "owned",
      owner: at % setup.players,
      chips: at + 1,
    })),
    players: Array.from({ length: setup.players }, (_, player) => ({ player, chips: at })),
  });
  const status = (at: number): Status => {
    const turn = script[at];
    return turn === undefined
      ? { kind: "over", end }
      : { kind: "toMove", player: turn.player, legal: [...LEGAL] };
  };
  const view = (): GameView => gameView(setup, snapshot(index).contents, status(index), index);

  const game: GameHandle = {
    view,
    setup: () => setup,
    reaction: () => undefined,
    restart(next) {
      setup = next;
      index = 0;
      return { kind: "started", view: view() };
    },
    play(vertex) {
      const turn = script[index];
      if (turn === undefined) {
        return { kind: "rejected", error: { kind: "gameOver" } };
      }
      if (!LEGAL.includes(vertex)) {
        return { kind: "rejected", error: { kind: "notAVertex" } };
      }
      plays += 1;
      const placed = snapshot(index);
      index += 1;
      const report: MoveReport = {
        mover: turn.player,
        vertex,
        placed,
        waves: [
          { fired: [vertex], captured: [], after: placed },
          { fired: [], captured: [vertex], after: snapshot(index) },
        ],
        settling: { kind: "stable" },
        eliminated: [],
        skipped: [],
        view: view(),
      };
      return { kind: "played", report };
    },
  };
  return {
    game,
    get plays() {
      return plays;
    },
    get index() {
      return index;
    },
  };
}

/** A clock on which no time passes. */
const instant: Sleep = () => Promise.resolve();

/** A clock that never moves on: every wait lasts until it is aborted. */
const stopped: Sleep = (_, signal) =>
  new Promise((resolve) => {
    signal.addEventListener(
      "abort",
      () => {
        resolve();
      },
      { once: true },
    );
  });

/** Lets every pending promise and timer run. */
function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

/** A seat that waits until its game is abandoned. */
function hanging(signals: AbortSignal[]): MoveSource {
  return (_, signal) => {
    signals.push(signal);
    return new Promise((_resolve, reject) => {
      signal.addEventListener(
        "abort",
        () => {
          reject(signal.reason as Error);
        },
        { once: true },
      );
    });
  };
}

const arbitraryGame = arbitrarySize.chain((size) =>
  fc.record({
    size: fc.constant(size),
    script: fc.array(
      fc.record({
        player: fc.integer({ min: 0, max: size.players - 1 }),
        rejections: fc.integer({ min: 0, max: 2 }),
      }),
      { maxLength: 12 },
    ),
    end: fc.oneof(
      fc
        .integer({ min: 0, max: size.players - 1 })
        .map((winner): End => ({ kind: "endless", winner, mover: winner })),
      fc.constant(DRAWN),
      fc
        .integer({ min: 0, max: size.players - 1 })
        .map((player): End => ({ kind: "noOneCanPlace", outcome: { kind: "won", player } })),
    ),
  }),
);

describe("a match", () => {
  it(
    "asks exactly the players whom the status names, until the game is over, " +
      "each with the game's setup and the moves made",
    async () => {
      await fc.assert(
        fc.property(arbitraryGame, async ({ size, script, end }) => {
          const fake = scriptedGame(size, script, end);
          const asked: Player[] = [];
          const made: Vertex[] = [];
          let rejected = 0;
          const seat =
            (player: Player): MoveSource =>
            (request) => {
              asked.push(player);
              // The seat asked is the one whose turn the status says it is.
              expect(fake.game.view().status).toMatchObject({ kind: "toMove", player });
              expect(request.player).toBe(player);
              // The game is its setup and its history: the moves the engine took, in order.
              expect(request.setup).toEqual(setupOf(size));
              expect(request.history).toEqual(made);
              const turn = script[fake.index];
              if (turn !== undefined && rejected < turn.rejections) {
                rejected += 1;
                return Promise.resolve(ILLEGAL);
              }
              rejected = 0;
              const vertex = request.legal[fake.index % request.legal.length] ?? ILLEGAL;
              made.push(vertex);
              return Promise.resolve(vertex);
            };
          const match = createMatch({
            game: fake.game,
            seat,
            motion: () => "full",
            sleep: instant,
          });
          match.start();
          await match.done;

          expect(asked).toEqual(
            script.flatMap((turn) =>
              Array.from({ length: turn.rejections + 1 }, () => turn.player),
            ),
          );
          expect(fake.plays).toBe(script.length);
          expect(match.phase).toEqual({ kind: "over", end });
          expect(match.frame).toEqual(restingFrame(fake.game.view(), match.last?.vertex));
        }),
        { numRuns: 50 },
      );
    },
  );

  it("abandons a game waiting for a move when a new one starts", async () => {
    const size = { rows: 2, cols: 3, players: 2 };
    const fake = scriptedGame(size, [{ player: 1, rejections: 0 }], DRAWN);
    const signals: AbortSignal[] = [];
    const match = createMatch({
      game: fake.game,
      seat: () => hanging(signals),
      motion: () => "full",
      sleep: instant,
    });
    match.start();
    await flush();
    const abandoned = match.done;

    const next = setupOf({ rows: 3, cols: 4, players: 3 });
    expect(match.newGame(next).kind).toBe("started");
    await abandoned;
    await flush();

    expect(signals.map((signal) => signal.aborted)).toEqual([true, false]);
    expect(fake.plays).toBe(0);
    expect(match.setup).toEqual(next);
    expect(match.phase).toEqual({ kind: "awaiting", player: 1, legal: LEGAL });
    expect(match.frame).toEqual(restingFrame(fake.game.view()));
  });

  it("abandons an animation when a new game starts, and shows nothing of it afterwards", async () => {
    const size = { rows: 2, cols: 2, players: 2 };
    const fake = scriptedGame(
      size,
      [
        { player: 0, rejections: 0 },
        { player: 1, rejections: 0 },
      ],
      DRAWN,
    );
    const signals: AbortSignal[] = [];
    let first = true;
    const seat: MoveSource = (request, signal) => {
      if (first) {
        first = false;
        return Promise.resolve(request.legal[0] ?? ILLEGAL);
      }
      return hanging(signals)(request, signal);
    };
    const match = createMatch({
      game: fake.game,
      seat: () => seat,
      motion: () => "full",
      sleep: stopped,
    });
    match.start();
    await flush();
    expect(match.phase.kind).toBe("animating");
    const abandoned = match.done;

    expect(match.newGame(setupOf({ rows: 3, cols: 3, players: 2 })).kind).toBe("started");
    await abandoned;
    await flush();

    const fresh = restingFrame(fake.game.view());
    expect(match.frame).toEqual(fresh);
    expect(match.last).toBeUndefined();
    expect(match.phase).toEqual({ kind: "awaiting", player: 0, legal: LEGAL });
    expect(fake.plays).toBe(1);
    expect(signals).toHaveLength(1);
  });

  it("starts a game with a history played at once, up to its first move the engine rejects", async () => {
    await fc.assert(
      fc.property(
        arbitraryGame,
        fc.array(fc.constantFrom(...LEGAL, ILLEGAL), { maxLength: 14 }),
        async ({ size, script, end }, history) => {
          const requests: MoveRequest[] = [];
          const seat: MoveSource = (request, signal) => {
            requests.push(request);
            return hanging([])(request, signal);
          };
          const game = scriptedGame(size, script, end);
          const replayed = createMatch({
            game: game.game,
            seat: () => seat,
            motion: () => "full",
            sleep: stopped,
          });
          // The moves the engine takes: up to the first it rejects, or the end of the game.
          const stop = history.findIndex(
            (vertex, ply) => ply >= script.length || vertex === ILLEGAL,
          );
          const played = stop === -1 ? history : history.slice(0, stop);

          expect(replayed.newGame(setupOf(size), history).kind).toBe("started");
          await flush();
          expect(game.index).toBe(played.length);
          expect(replayed.view.moves).toBe(played.length);
          expect(replayed.last?.vertex).toBe(played.at(-1));
          expect(replayed.last?.mover).toBe(script[played.length - 1]?.player);
          // Shown at once, without animation.
          expect(replayed.frame).toEqual(restingFrame(game.game.view()));
          const next = script[played.length];
          if (next === undefined) {
            expect(replayed.phase).toEqual({ kind: "over", end });
            expect(requests).toEqual([]);
          } else {
            expect(replayed.phase).toEqual({ kind: "awaiting", player: next.player, legal: LEGAL });
            expect(
              requests.map((request) => [request.player, request.view.moves, request.history]),
            ).toEqual([[next.player, played.length, played]]);
          }
        },
      ),
      { numRuns: 50 },
    );
  });

  it("skips and replays animations, and a move ends a replay", async () => {
    const size = { rows: 2, cols: 2, players: 2 };
    const fake = scriptedGame(
      size,
      [
        { player: 0, rejections: 0 },
        { player: 1, rejections: 0 },
        { player: 0, rejections: 0 },
      ],
      DRAWN,
    );
    const moves: ((vertex: Vertex) => void)[] = [];
    const seat: MoveSource = () =>
      new Promise((resolve) => {
        moves.push(resolve);
      });
    const match = createMatch({
      game: fake.game,
      seat: () => seat,
      motion: () => "full",
      sleep: stopped,
    });
    match.start();
    await flush();
    moves[0]?.(0);
    await flush();
    expect(match.phase.kind).toBe("animating");

    match.skip();
    await flush();
    expect(match.phase).toEqual({ kind: "awaiting", player: 1, legal: LEGAL });
    expect(match.frame).toEqual(restingFrame(fake.game.view(), 0));

    match.replay();
    expect(match.phase).toMatchObject({ kind: "animating", report: { mover: 0 } });
    moves[1]?.(1);
    await flush();
    expect(match.phase).toMatchObject({ kind: "animating", report: { mover: 1, vertex: 1 } });
    expect(fake.plays).toBe(2);
  });
});

/** A cursor of `endlessGame`: how many waves it gave, and whether it was freed. */
interface Cursor {
  given: number;
  freed: boolean;
}

/** The vertex every move of `endlessGame` is made at. */
const MOVE: Vertex = 0;

/**
 * A fake engine whose first move never ends: its report has two waves, and each cursor on its
 * reaction goes on with waves 3, 4, … , each with a board of its own.
 */
function endlessGame() {
  const size = { rows: 2, cols: 2, players: 2 };
  let setup = setupOf(size);
  let over = false;
  const cursors: Cursor[] = [];
  const end: End = { kind: "endless", winner: 0, mover: 0 };
  const cells = size.rows * size.cols;
  const snapshot = (at: number): Snapshot => ({
    contents: Array.from({ length: cells }, () => ({ kind: "owned", owner: 0, chips: at + 1 })),
    players: [
      { player: 0, chips: cells * (at + 1) },
      { player: 1, chips: 0 },
    ],
  });
  const wave = (at: number): Wave => ({ fired: [at % cells], captured: [], after: snapshot(at) });
  const view = (): GameView =>
    over
      ? gameView(size, snapshot(2).contents, { kind: "over", end }, 1)
      : gameView(size, snapshot(0).contents, { kind: "toMove", player: 0, legal: [MOVE] });
  /** The report of the move at `vertex`, once it is made. */
  const report = (vertex: Vertex): MoveReport => ({
    mover: 0,
    vertex,
    placed: snapshot(0),
    waves: [wave(1), wave(2)],
    settling: { kind: "endless" },
    eliminated: [],
    skipped: [],
    view: view(),
  });
  const game: GameHandle = {
    view,
    setup: () => setup,
    restart(next) {
      setup = next;
      over = false;
      return { kind: "started", view: view() };
    },
    play(vertex) {
      if (over) {
        return { kind: "rejected", error: { kind: "gameOver" } };
      }
      over = true;
      return { kind: "played", report: report(vertex) };
    },
    reaction() {
      if (!over) {
        return undefined;
      }
      const cursor: Cursor = { given: 0, freed: false };
      cursors.push(cursor);
      return {
        next: () => {
          expect(cursor.freed).toBe(false);
          cursor.given += 1;
          return wave(2 + cursor.given);
        },
        free: () => {
          cursor.freed = true;
        },
      };
    },
  };
  return { game, cursors, wave, report };
}

/** A page whose visibility the test sets. */
function page() {
  let hidden = false;
  let waiting: (() => void)[] = [];
  const shown: Shown = (signal) =>
    hidden && !signal.aborted
      ? new Promise((resolve) => {
          waiting.push(resolve);
          signal.addEventListener("abort", () => {
            resolve();
          });
        })
      : Promise.resolve();
  return {
    shown,
    hide(): void {
      hidden = true;
    },
    show(): void {
      hidden = false;
      waiting.forEach((resolve) => {
        resolve();
      });
      waiting = [];
    },
  };
}

describe("the reaction of a move that never ends", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  /** A match on `endlessGame`, on the fake clock, whose only move is made at once. */
  function endlessMatch(motion: Motion = "full", visibility = page()) {
    const fake = endlessGame();
    /** The motion the player asks for, which they may change at any time. */
    let asked = motion;
    const match = createMatch({
      game: fake.game,
      seat: () => () => Promise.resolve(MOVE),
      motion: () => asked,
      shown: visibility.shown,
    });
    match.start();
    /** How long the move animates until the banner. */
    const declared = timeline(fake.report(MOVE), motion).steps.reduce(
      (sum, step) => sum + step.duration,
      0,
    );
    /** The step of the reaction's wave `k`, from 1. */
    const step = (k: number) => reactionStep(fake.wave(2 + k), MOVE);
    /** Changes the motion the player asks for. */
    const ask = (next: Motion): void => {
      asked = next;
    };
    return { fake, match, declared, step, ask };
  }

  /** The frames shown at each wave of the reaction, from the `k`-th, for `count` waves. */
  async function frames(
    match: { readonly frame: Frame },
    step: (k: number) => { frame: Frame; duration: number },
    from: number,
    count: number,
  ): Promise<Frame[]> {
    const shown: Frame[] = [];
    for (let k = from; k < from + count; k += 1) {
      shown.push(match.frame);
      await vi.advanceTimersByTimeAsync(step(k).duration);
    }
    return shown;
  }

  it("declares the end at the usual moment, then goes on wave after wave at a steady pace", async () => {
    const { fake, match, declared, step } = endlessMatch();
    await vi.advanceTimersByTimeAsync(0);
    expect(match.phase.kind).toBe("animating");
    expect(fake.cursors).toHaveLength(0);

    await vi.advanceTimersByTimeAsync(declared);
    // The banner: the game is over, as at the end of any move, and the turns are done.
    expect(match.phase).toEqual({ kind: "over", end: { kind: "endless", winner: 0, mover: 0 } });
    let done = false;
    void match.done.then(() => {
      done = true;
    });
    await vi.advanceTimersByTimeAsync(0);
    expect(done).toBe(true);
    expect(match.reacting).toBe(true);
    expect(fake.cursors).toHaveLength(1);

    // Each wave from the cursor is shown for its duration, one at a time.
    const shown = await frames(match, step, 1, 200);
    expect(shown).toEqual(Array.from({ length: 200 }, (_, i) => step(i + 1).frame));
    expect(step(1).duration).toBe(REACTION_WAVE_MS);
    expect(fake.cursors[0]?.given).toBe(201);
    expect(match.phase.kind).toBe("over");
    expect(vi.getTimerCount()).toBe(1);
  });

  it("stops on the board it shows when skipped, with nothing left running", async () => {
    const { fake, match, declared, step } = endlessMatch();
    await vi.advanceTimersByTimeAsync(declared);
    await frames(match, step, 1, 10);
    const stopped = match.frame;

    match.skip();
    await vi.advanceTimersByTimeAsync(0);
    expect(match.reacting).toBe(false);
    expect(match.frame).toBe(stopped);
    expect(vi.getTimerCount()).toBe(0);
    expect(fake.cursors.map((cursor) => cursor.freed)).toEqual([true]);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(match.frame).toBe(stopped);
    expect(fake.cursors[0]?.given).toBe(11);
  });

  it("is not shown when the move is skipped before its end", async () => {
    const { fake, match } = endlessMatch();
    await vi.advanceTimersByTimeAsync(200);
    match.skip();
    await vi.advanceTimersByTimeAsync(10_000);
    expect(match.phase.kind).toBe("over");
    expect(match.frame).toEqual(restingFrame(fake.game.view(), MOVE));
    expect(match.reacting).toBe(false);
    expect(fake.cursors).toHaveLength(0);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("starts again from a fresh cursor when the move is replayed, which stops the old one", async () => {
    const { fake, match, declared, step } = endlessMatch();
    await vi.advanceTimersByTimeAsync(declared);
    await frames(match, step, 1, 5);

    match.replay();
    expect(match.phase.kind).toBe("animating");
    expect(match.reacting).toBe(false);
    await vi.advanceTimersByTimeAsync(0);
    expect(fake.cursors.map((cursor) => cursor.freed)).toEqual([true]);
    await vi.advanceTimersByTimeAsync(declared);
    expect(match.phase.kind).toBe("over");
    expect(match.reacting).toBe(true);
    expect(fake.cursors).toHaveLength(2);
    const shown = await frames(match, step, 1, 20);
    expect(shown).toEqual(Array.from({ length: 20 }, (_, i) => step(i + 1).frame));
    expect(fake.cursors.map((cursor) => cursor.given)).toEqual([6, 21]);
    expect(vi.getTimerCount()).toBe(1);
  });

  it("ends when a new game starts, with nothing left running", async () => {
    const { fake, match, declared, step } = endlessMatch();
    await vi.advanceTimersByTimeAsync(declared);
    await frames(match, step, 1, 5);

    expect(match.newGame().kind).toBe("started");
    await vi.advanceTimersByTimeAsync(0);
    expect(match.reacting).toBe(false);
    expect(fake.cursors.map((cursor) => cursor.freed)).toEqual([true]);
    // The new game's first move, made at once, is animated; nothing of the old reaction shows.
    expect(match.phase.kind).toBe("animating");
    expect(match.view.moves).toBe(1);
    await vi.advanceTimersByTimeAsync(declared);
    expect(fake.cursors).toHaveLength(2);
    expect(fake.cursors[0]?.given).toBe(6);
  });

  it("pauses while the page is hidden", async () => {
    const visibility = page();
    const { fake, match, declared, step } = endlessMatch("full", visibility);
    await vi.advanceTimersByTimeAsync(declared);
    await frames(match, step, 1, 5);

    visibility.hide();
    await vi.advanceTimersByTimeAsync(step(6).duration);
    const paused = match.frame;
    const given = fake.cursors[0]?.given;
    await vi.advanceTimersByTimeAsync(60_000);
    expect(match.frame).toBe(paused);
    expect(fake.cursors[0]?.given).toBe(given);
    expect(vi.getTimerCount()).toBe(0);
    expect(match.reacting).toBe(true);

    visibility.show();
    await vi.advanceTimersByTimeAsync(0);
    expect(fake.cursors[0]?.given).toBe((given ?? 0) + 1);
    expect(vi.getTimerCount()).toBe(1);
  });

  it("stops on the board it shows once the player asks for reduced motion", async () => {
    const { fake, match, declared, step, ask } = endlessMatch();
    await vi.advanceTimersByTimeAsync(declared);
    await frames(match, step, 1, 10);
    const stopped = match.frame;

    ask("reduced");
    await vi.advanceTimersByTimeAsync(step(11).duration);
    expect(match.reacting).toBe(false);
    expect(match.frame).toBe(stopped);
    expect(vi.getTimerCount()).toBe(0);
    expect(fake.cursors.map((cursor) => cursor.freed)).toEqual([true]);
    expect(fake.cursors[0]?.given).toBe(11);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(match.frame).toBe(stopped);
    expect(match.phase.kind).toBe("over");
  });

  it("is not shown with reduced motion: the move stops at its declared end", async () => {
    const { fake, match, declared } = endlessMatch("reduced");
    await vi.advanceTimersByTimeAsync(declared);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(match.phase.kind).toBe("over");
    expect(match.frame).toEqual(restingFrame(fake.game.view(), MOVE));
    expect(match.reacting).toBe(false);
    expect(fake.cursors).toHaveLength(0);
    expect(vi.getTimerCount()).toBe(0);
  });
});
