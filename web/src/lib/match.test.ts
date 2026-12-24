import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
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
} from "./engine";
import { restingFrame } from "./frame";
import { type Sleep, createMatch } from "./match.svelte";
import type { MoveRequest, MoveSource } from "./moves.svelte";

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
