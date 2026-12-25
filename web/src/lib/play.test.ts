import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { arbitrarySize, gameView, setupOf } from "./arbitraries.test-support";
import { createMatch } from "./match.svelte";
import { type YouPlay, offered, seatOf, youPlayChoices } from "./you-play";
import { type Connect, type Heard, createComputer } from "./computer.svelte";
import type { GameHandle, GameView, MoveReport, Player, Setup, Snapshot, Vertex } from "./engine";
import type { Lobby, QrMatrix } from "./net";
import { joinFragment } from "./link";
import { type MoveRequest, type MoveSource, localSeat } from "./moves.svelte";
import type { Hosted, Joined, Network } from "./network";
import type { Session, SessionEvent } from "./online.svelte";
import {
  type ComputerPlayer,
  type Display,
  type GameId,
  type LocalMode,
  type Mode,
  type Screen,
  computerSeats,
  createPlay,
  hostChoices,
  reloadSafe,
  screenOf,
} from "./play.svelte";
import type { Finished } from "./review";

const SETUP: Setup = setupOf({ rows: 4, cols: 5, players: 3 });
/** The game that the host of every joined game reports. */
const HOSTS_GAME = { setup: setupOf({ rows: 2, cols: 3, players: 2 }), moves: [0, 5, 1] };

/**
 * A session that reports `events`, each once it is in (a promise is in once it resolves), then
 * waits; and whether it was closed.
 */
function scriptedSession(events: readonly (SessionEvent | Promise<SessionEvent>)[]) {
  const queue = [...events];
  let closed = false;
  const session: Session = {
    next: () => {
      const event = queue.shift();
      return event === undefined ? new Promise(() => undefined) : Promise.resolve(event);
    },
    submit: () => Promise.resolve({ kind: "accepted" }),
    close: () => {
      closed = true;
      return Promise.resolve();
    },
  };
  return {
    session,
    get closed() {
      return closed;
    },
  };
}

/** The host's first state, of its game `HOSTS_GAME`. */
const HOSTS_STATE: SessionEvent = {
  kind: "state",
  seats: [{ kind: "remote", connected: true }, { kind: "here" }],
  record: HOSTS_GAME,
};

/** A guest's session of the host's game `HOSTS_GAME`, whose first state comes with `state`. */
function guestSession(state: Promise<SessionEvent>) {
  return scriptedSession([{ kind: "connection", connection: { kind: "connected" } }, state]);
}

/** A fake QR code of `text`, which tells which text it is of by its width. */
function fakeQr(text: string): QrMatrix {
  return { width: text.length, modules: [] };
}

/** How the network answers a call: with a session, with the bindings' refusal, or by failing. */
type Outcome = "ok" | "refused" | "fault";

/**
 * A network that answers each call as `upcoming` says when the call is made, but only once the
 * test releases it; and the sessions and lobbies it saw. The host's first state to a guest who
 * joined is also released by the test, as an answer of its own.
 */
function controlledNetwork() {
  const pending: (() => void)[] = [];
  const sessions: ReturnType<typeof scriptedSession>[] = [];
  const lobbies: Lobby[] = [];
  const control = { upcoming: "ok" as Outcome };

  function later<T>(answer: () => Promise<T>): Promise<T> {
    return new Promise((resolve) => {
      pending.push(() => {
        resolve(answer());
      });
    });
  }

  const network: Network = {
    host(lobby) {
      lobbies.push(lobby);
      const outcome = control.upcoming;
      return later((): Promise<Hosted> => {
        switch (outcome) {
          case "ok": {
            const scripted = scriptedSession([]);
            sessions.push(scripted);
            return Promise.resolve({
              kind: "opened",
              session: scripted.session,
              ticket: "abc",
              qr: fakeQr,
            });
          }
          case "refused":
            return Promise.resolve({ kind: "failed", error: { kind: "offline" } });
          case "fault":
            return Promise.reject(new Error("no bindings"));
        }
      });
    },
    join() {
      const outcome = control.upcoming;
      return later((): Promise<Joined> => {
        switch (outcome) {
          case "ok": {
            const scripted = guestSession(later(() => Promise.resolve(HOSTS_STATE)));
            sessions.push(scripted);
            return Promise.resolve({ kind: "joined", session: scripted.session });
          }
          case "refused":
            return Promise.resolve({ kind: "failed", error: { kind: "badTicket" } });
          case "fault":
            return Promise.reject(new Error("no bindings"));
        }
      });
    },
  };

  return {
    network,
    control,
    sessions,
    lobbies,
    /** Answers the pending call (or first state) at `index` (modulo their number), if any. */
    answer(index: number): void {
      const [release] = pending.splice(index % Math.max(pending.length, 1), 1);
      release?.();
    },
    get pending(): number {
      return pending.length;
    },
  };
}

/** A computer whose every move, in a game of seed `seed`, is at the vertex `seed`. */
function seedPlayer(seed: number): MoveSource {
  return () => Promise.resolve(seed);
}

/** What a seat is asked in these tests: none of it matters to play. */
const REQUEST: MoveRequest = {
  setup: SETUP,
  history: [],
  view: gameView(
    SETUP,
    [],
    { kind: "over", end: { kind: "noOneCanPlace", outcome: { kind: "drawn" } } },
    0,
  ),
  player: 0,
  legal: [],
};

/** The `n`th game id drawn in these tests. */
function idOf(n: number): GameId {
  return n.toString(16).padStart(16, "0");
}

/** Game ids drawn in turn, from the first. */
function gameIds(): () => GameId {
  let drawn = 0;
  return () => {
    drawn += 1;
    return idOf(drawn);
  };
}

/**
 * Play over `network`, recording the games it starts (or not, while `engine.rejects`), with a
 * computer that plays its game's seed (`seedPlayer`) and counts the times it was stopped, and
 * seeds and game ids drawn in turn from 1.
 */
function playOver(network: Network) {
  const restarts: (readonly [Setup, readonly Vertex[]])[] = [];
  const engine = { rejects: false };
  const local = localSeat();
  let seeds = 0;
  let stops = 0;
  let cancels = 0;
  const play = createPlay({
    local,
    network,
    restart: (setup, history) => {
      if (engine.rejects) {
        return "rejected";
      }
      restarts.push([setup, history]);
      return "started";
    },
    link: (ticket) => `https://example.org/#join=${ticket}`,
    computer: {
      source: seedPlayer,
      stop: () => {
        stops += 1;
      },
      cancel: () => {
        cancels += 1;
      },
    },
    drawSeed: () => {
      seeds += 1;
      return seeds;
    },
    drawGameId: gameIds(),
  });
  return {
    play,
    restarts,
    engine,
    local,
    /** How many times the computer was stopped. */
    get stops(): number {
      return stops;
    },
    /** How many times the computer's move was cancelled. */
    get cancels(): number {
      return cancels;
    },
  };
}

function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

/** What the player does: a choice of mode, or the network answering a call or sending a state. */
type Step =
  | { readonly kind: "playHere"; readonly setup: Setup }
  | {
      readonly kind: "computer";
      readonly setup: Setup;
      readonly youPlay: YouPlay;
      readonly display: Display;
    }
  | { readonly kind: "home" }
  | {
      readonly kind: "host";
      readonly setup: Setup;
      readonly youPlay: YouPlay;
      readonly outcome: Outcome;
    }
  | { readonly kind: "join"; readonly ticket: string; readonly outcome: Outcome }
  | { readonly kind: "answer"; readonly index: number };

/** A choice of mode. */
type Choice = Exclude<Step, { kind: "answer" }>;

/** A seat chosen on the start screen, which may not exist in the game: or random. */
const arbitraryYouPlay: fc.Arbitrary<YouPlay> = fc.oneof(
  fc.constant<YouPlay>("random"),
  fc.nat({ max: 7 }),
);

const arbitraryOutcome = fc.constantFrom<Outcome>("ok", "refused", "fault");

const arbitraryStep: fc.Arbitrary<Step> = fc.oneof(
  arbitrarySize.map((size): Step => ({ kind: "playHere", setup: setupOf(size) })),
  fc.record({
    kind: fc.constant("computer" as const),
    setup: arbitrarySize.map(setupOf),
    youPlay: arbitraryYouPlay,
    display: fc.constantFrom<Display>("game", "analysis"),
  }),
  fc.constant<Step>({ kind: "home" }),
  fc.record({
    kind: fc.constant("host" as const),
    setup: arbitrarySize.map(setupOf),
    youPlay: arbitraryYouPlay,
    outcome: arbitraryOutcome,
  }),
  fc.record({
    kind: fc.constant("join" as const),
    ticket: fc.string({ minLength: 1, maxLength: 4 }),
    outcome: arbitraryOutcome,
  }),
  fc.record({ kind: fc.constant("answer" as const), index: fc.nat({ max: 7 }) }),
);

/** The mode that `choice` leads to, once the network has answered. */
function settledMode(choice: Choice): { kind: Mode["kind"]; screen: Screen } {
  switch (choice.kind) {
    case "playHere":
      return { kind: "hotSeat", screen: "game" };
    case "computer":
      return { kind: "computer", screen: "game" };
    case "home":
      return { kind: "start", screen: "start" };
    case "host":
      return choice.outcome === "ok"
        ? { kind: "hosting", screen: "game" }
        : { kind: "failed", screen: "start" };
    case "join":
      return choice.outcome === "ok"
        ? { kind: "guest", screen: "game" }
        : { kind: "failed", screen: "game" };
  }
}

/** The games that `choice` starts, once the network has answered. */
function settledRestarts(choice: Choice): (readonly [Setup, readonly Vertex[]])[] {
  switch (choice.kind) {
    case "playHere":
    case "computer":
      return [[choice.setup, []]];
    case "home":
      return [];
    case "host":
      return choice.outcome === "ok" ? [[choice.setup, []]] : [];
    case "join":
      return choice.outcome === "ok" ? [[HOSTS_GAME.setup, HOSTS_GAME.moves]] : [];
  }
}

/** Whether `mode` holds a session. */
function inSession(mode: Mode): boolean {
  return mode.kind === "hosting" || mode.kind === "guest";
}

describe("play", () => {
  it("opens on the start screen", () => {
    const { play } = playOver(controlledNetwork().network);
    expect(play.mode).toEqual({ kind: "start" });
    expect(screenOf(play.mode)).toBe("start");
    expect(play.fragment).toBe("");
  });

  it(
    "ends in the mode of the last choice, whatever the network answers and when, " +
      "and leaves every session but the current one closed",
    async () => {
      await fc.assert(
        fc.property(fc.array(arbitraryStep, { maxLength: 10 }), async (steps) => {
          const net = controlledNetwork();
          const played = playOver(net.network);
          const { play, restarts, local } = played;
          let last: Choice | undefined;
          let restartsBefore = 0;
          const unclosed = () => net.sessions.filter((session) => !session.closed).length;

          for (const step of steps) {
            const before = restarts.length;
            const leavesComputer = step.kind !== "answer" && play.mode.kind === "computer";
            const stopsBefore = played.stops;
            switch (step.kind) {
              case "answer":
                net.answer(step.index);
                break;
              case "playHere":
                play.playHere(step.setup);
                expect(play.mode.kind).toBe("hotSeat");
                expect(reloadSafe(play.mode)).toBe(false);
                break;
              case "computer":
                play.againstComputer(step.setup, step.youPlay, step.display);
                expect(play.mode.kind).toBe("computer");
                expect(reloadSafe(play.mode)).toBe(false);
                break;
              case "home":
                play.home();
                expect(play.mode.kind).toBe("start");
                expect(reloadSafe(play.mode)).toBe(true);
                break;
              case "host":
                net.control.upcoming = step.outcome;
                void play.host(step.setup, step.youPlay);
                expect(play.mode.kind).toBe("opening");
                expect(screenOf(play.mode)).toBe("start");
                // The start screen, but a game is being opened: an update must not reload it.
                expect(reloadSafe(play.mode)).toBe(false);
                break;
              case "join":
                net.control.upcoming = step.outcome;
                void play.join(step.ticket);
                expect(play.mode.kind).toBe("joining");
                expect(screenOf(play.mode)).toBe("game");
                expect(reloadSafe(play.mode)).toBe(false);
                break;
            }
            if (step.kind !== "answer") {
              last = step;
              restartsBefore = before;
            }
            // Leaving a game against the computer, for whatever comes next, stops the computer.
            if (leavesComputer) {
              expect(played.stops).toBeGreaterThan(stopsBefore);
            }
            await flush();
            // A session that was left, even before it was opened, is closed.
            expect(unclosed()).toBe(inSession(play.mode) ? 1 : 0);
          }

          while (net.pending > 0) {
            net.answer(0);
            await flush();
          }

          if (last === undefined) {
            expect(play.mode.kind).toBe("start");
          } else {
            const expected = settledMode(last);
            expect(play.mode.kind).toBe(expected.kind);
            expect(screenOf(play.mode)).toBe(expected.screen);
            // Safe exactly on the idle start screen: never in a game, nor after a failed join.
            expect(reloadSafe(play.mode)).toBe(
              play.mode.kind === "start" ||
                (play.mode.kind === "failed" && play.mode.failure.kind === "open"),
            );
            // Only the last choice starts games: the attempts it abandoned do not.
            expect(restarts.slice(restartsBefore)).toEqual(settledRestarts(last));
            expect(play.fragment).toBe(last.kind === "join" ? joinFragment(last.ticket) : "");
          }
          expect(unclosed()).toBe(inSession(play.mode) ? 1 : 0);
          // Against the computer, you play one seat, and the computer every other.
          if (play.mode.kind === "computer") {
            const { you } = play.mode;
            const players = Array.from(
              { length: last?.kind === "computer" ? last.setup.players : 0 },
              (_, i) => i,
            );
            expect(you).toBeLessThan(players.length);
            for (const player of players) {
              expect(play.source(player) === local.source).toBe(player === you);
            }
            if (
              last?.kind === "computer" &&
              last.youPlay !== "random" &&
              last.youPlay < players.length
            ) {
              expect(you).toBe(last.youPlay);
            }
          }
          // One player per device: the host takes one seat, and every other is open.
          for (const lobby of net.lobbies) {
            expect(lobby.seats.filter((seat) => seat.kind === "here")).toHaveLength(1);
            expect(lobby.seats.filter((seat) => seat.kind === "open")).toHaveLength(
              lobby.setup.players - 1,
            );
          }
        }),
      );
    },
  );

  it(
    "against the computer, seats you in the seat you chose and the computer in every other, " +
      "with a fresh seed for each game, shown with the analysis panel or not as chosen, until home",
    async () => {
      const net = controlledNetwork();
      const { play, restarts, local } = playOver(net.network);
      const signal = new AbortController().signal;
      /** The seed of the game whose computer plays `player`'s moves, if the computer does. */
      const seedOf = async (player: number): Promise<number | undefined> => {
        const source = play.source(player);
        return source === local.source ? undefined : source(REQUEST, signal);
      };

      let game = 0;
      for (const setup of [SETUP, HOSTS_GAME.setup, SETUP]) {
        for (const you of youPlayChoices(setup.players).filter((choice) => choice !== "random")) {
          // Shown with the analysis panel or not, which changes nothing else.
          const display: Display = game % 2 === 0 ? "game" : "analysis";
          play.againstComputer(setup, you, display);
          game += 1;
          expect(play.mode).toEqual({
            kind: "computer",
            game: idOf(game),
            seed: game,
            you,
            display,
          });
          expect(screenOf(play.mode)).toBe("game");
          expect(play.fragment).toBe("");
          expect(restarts.at(-1)).toEqual([setup, []]);
          expect(play.seats(setup.players)).toEqual(computerSeats(setup.players, you));
          const players = Array.from({ length: setup.players }, (_, player) => player);
          expect(await Promise.all(players.map(seedOf))).toEqual(
            players.map((player) => (player === you ? undefined : game)),
          );
        }
      }
      expect(restarts).toHaveLength(game);

      play.home();
      expect(play.mode.kind).toBe("start");
      expect(play.source(1)).toBe(local.source);
      expect(play.seats(2)).toBeUndefined();
    },
  );

  it("draws a random seat for each game from the same source as the seed", async () => {
    const net = controlledNetwork();
    const { play } = playOver(net.network);
    // The source draws 1, 2, 3, ...: the seed first, then the seat (modulo the players).
    for (let game = 0; game < 6; game += 1) {
      play.againstComputer(SETUP, "random");
      const seed = 2 * game + 1;
      expect(play.mode).toEqual({
        kind: "computer",
        game: idOf(game + 1),
        seed,
        you: (seed + 1) % SETUP.players,
        display: "game",
      });
    }
    await fc.assert(
      fc.property(fc.nat(), fc.integer({ min: 2, max: 6 }), (drawn, players) => {
        expect(seatOf("random", players, () => drawn)).toBe(drawn % players);
      }),
    );
  });

  it("falls back to the first seat when the players are fewer than the seat chosen", async () => {
    await fc.assert(
      fc.property(fc.nat({ max: 7 }), fc.integer({ min: 2, max: 6 }), (seat, players) => {
        const expected = seat < players ? seat : 0;
        expect(offered(seat, players)).toBe(expected);
        expect(seatOf(seat, players, () => 99)).toBe(expected);
      }),
    );
  });

  it("starts with the computer's move, unprompted, when you play second", async () => {
    const net = controlledNetwork();
    const local = localSeat();
    const asked: { player: Player; seat: string }[] = [];
    let moves = 0;
    const snapshot = (): Snapshot => ({ contents: [], players: [] });
    const status = (): GameView["status"] => ({
      kind: "toMove",
      player: moves % 2,
      legal: [0, 1],
    });
    let setup = SETUP;
    const view = (): GameView => gameView(setup, [], status(), moves);
    const game: GameHandle = {
      view,
      setup: () => setup,
      reaction: () => undefined,
      restart(next) {
        setup = next;
        moves = 0;
        return { kind: "started", view: view() };
      },
      play(vertex) {
        const mover = moves % 2;
        moves += 1;
        const report: MoveReport = {
          mover,
          vertex,
          placed: snapshot(),
          waves: [],
          settling: { kind: "stable" },
          eliminated: [],
          skipped: [],
          view: view(),
        };
        return { kind: "played", report };
      },
    };
    const computer: ComputerPlayer = {
      source: () => (request) => {
        asked.push({ player: request.player, seat: "computer" });
        return Promise.resolve(0);
      },
      stop: () => undefined,
      cancel: () => undefined,
    };
    let draws = 0;
    const play = createPlay({
      local: {
        ...local,
        source: (request) => {
          asked.push({ player: request.player, seat: "you" });
          return new Promise(() => undefined);
        },
      },
      network: net.network,
      restart: (next, history) => match.newGame(next, history).kind,
      link: (ticket) => ticket,
      computer,
      drawSeed: () => {
        draws += 1;
        return draws;
      },
      drawGameId: gameIds(),
    });
    const match = createMatch({
      game,
      seat: (player) => play.source(player),
      motion: () => "reduced",
      sleep: () => Promise.resolve(),
    });

    play.againstComputer(setupOf({ rows: 3, cols: 3, players: 2 }), 1);
    await flush();
    // No click: the computer (first seat) moved, and then you (second) are asked.
    expect(asked).toEqual([
      { player: 0, seat: "computer" },
      { player: 1, seat: "you" },
    ]);
  });

  it("starts each game against the computer without the last game's fault", async () => {
    // Workers that fail every request, and those started.
    const started: { closed: boolean }[] = [];
    const connect: Connect = (hear: (heard: Heard) => void) => {
      const worker = { closed: false };
      started.push(worker);
      return {
        send(message) {
          queueMicrotask(() => {
            hear({ kind: "failed", id: message.id, message: "no engine" });
          });
        },
        close() {
          worker.closed = true;
        },
      };
    };
    const computer = createComputer({ connect, sleep: () => Promise.resolve() });
    const local = localSeat();
    let signal = new AbortController();
    const play = createPlay({
      local,
      network: controlledNetwork().network,
      restart: () => {
        // As the match does, a new game abandons the last one.
        signal.abort(new Error("abandoned"));
        signal = new AbortController();
        return "started";
      },
      link: (ticket) => ticket,
      computer,
      drawSeed: () => 1,
      drawGameId: gameIds(),
    });
    for (const leave of [
      () => {
        play.againstComputer(SETUP, 0);
      },
      () => {
        play.home();
      },
    ]) {
      play.againstComputer(SETUP, 0);
      void play
        .source(1)({ ...REQUEST, legal: [0] }, signal.signal)
        .catch(() => undefined);
      await flush();
      expect(computer.fault).toEqual({ kind: "failed", message: "no engine" });
      leave();
      expect(computer.fault).toBeUndefined();
      expect(started.every((worker) => worker.closed)).toBe(true);
    }
  });

  it(
    "takes moves back against the computer: cancels its move and rebuilds the game from the " +
      "moves left, in the same mode; and does nothing in any other mode",
    async () => {
      const net = controlledNetwork();
      const played = playOver(net.network);
      const { play, restarts } = played;
      play.againstComputer(SETUP, 0, "analysis");
      const mode = play.mode;
      const stops = played.stops;
      play.rewind(SETUP, [4, 0]);
      expect(play.mode).toBe(mode);
      expect(played.cancels).toBe(1);
      // The computer is not stopped: only its move is cancelled.
      expect(played.stops).toBe(stops);
      expect(restarts).toEqual([
        [SETUP, []],
        [SETUP, [4, 0]],
      ]);
      play.playHere(SETUP);
      play.rewind(SETUP, [4]);
      play.home();
      play.rewind(SETUP, [4]);
      void play.host(SETUP, 0);
      await flush();
      play.rewind(SETUP, [4]);
      expect(played.cancels).toBe(1);
      expect(restarts.filter(([, history]) => history.length > 0)).toEqual([[SETUP, [4, 0]]]);
    },
  );

  it(
    "opens the review of a finished game: leaves an online game (closed, nothing more to send), " +
      "stops the computer, and goes back to a local game as it was",
    async () => {
      const net = controlledNetwork();
      const played = playOver(net.network);
      const { play, restarts } = played;
      const finished: Finished = {
        setup: SETUP,
        moves: [4, 0],
        movers: [0, 1],
        end: { kind: "oneOwner", winner: 0 },
      };

      // From a game against the computer: the computer stops, and going back restores the mode.
      play.againstComputer(SETUP, 1, "analysis");
      const game = play.mode;
      const stops = played.stops;
      play.review(finished, 1);
      expect(play.mode).toEqual({ kind: "review", game: finished, you: 1, back: game });
      expect(screenOf(play.mode)).toBe("game");
      expect(reloadSafe(play.mode)).toBe(false);
      expect(play.fragment).toBe("");
      expect(play.seats(2)).toBeUndefined();
      expect(played.stops).toBe(stops + 1);
      play.leaveReview();
      expect(play.mode).toBe(game);

      // From hot-seat play: the same, and no game is started by either.
      play.playHere(SETUP);
      const hotSeat = play.mode;
      const games = restarts.length;
      play.review(finished, undefined);
      play.leaveReview();
      expect(play.mode).toBe(hotSeat);
      expect(restarts.length).toBe(games);

      // From an online game: its session is closed, and leaving the review goes home.
      const opening = play.host(SETUP, 0);
      net.answer(0);
      await opening;
      expect(play.mode.kind).toBe("hosting");
      play.review(finished, 0);
      expect(net.sessions.every((session) => session.closed)).toBe(true);
      expect(play.online).toBeUndefined();
      expect(play.mode).toMatchObject({ kind: "review", back: undefined });
      play.resume();
      expect(play.mode.kind).toBe("review");
      play.leaveReview();
      expect(play.mode.kind).toBe("start");
      // Outside a review, leaving one does nothing.
      play.leaveReview();
      expect(play.mode.kind).toBe("start");
    },
  );

  it(
    "makes each local game a game of its own, which taking moves back, a review and leaving it " +
      "keep",
    async () => {
      await fc.assert(
        fc.property(
          fc.array(fc.constantFrom("hotSeat", "computer", "rewind", "review", "home"), {
            maxLength: 12,
          }),
          (steps) => {
            const { play } = playOver(controlledNetwork().network);
            const seen = new Set<GameId>();
            for (const step of steps) {
              const before = play.mode;
              switch (step) {
                case "hotSeat":
                  play.playHere(SETUP);
                  break;
                case "computer":
                  play.againstComputer(SETUP, 0);
                  break;
                case "rewind":
                  play.rewind(SETUP, [4]);
                  break;
                case "review":
                  play.review(
                    {
                      setup: SETUP,
                      moves: [4],
                      movers: [0],
                      end: { kind: "noOneCanPlace", outcome: { kind: "drawn" } },
                    },
                    undefined,
                  );
                  play.leaveReview();
                  break;
                case "home":
                  play.home();
                  break;
              }
              const after = play.mode;
              const started = step === "hotSeat" || step === "computer";
              if (after.kind === "hotSeat" || after.kind === "computer") {
                // A new game has an id never seen; any other step keeps the mode, its id with it.
                expect(seen.has(after.game)).toBe(!started);
                seen.add(after.game);
                if (!started) {
                  expect(after).toBe(before);
                }
              }
            }
          },
        ),
      );
    },
  );

  it(
    "reopens a saved game in its mode, with its id, seed, seat and display, from its moves, " +
      "the computer playing with the saved seed",
    async () => {
      await fc.assert(
        fc.property(
          fc.oneof(
            fc.constant<LocalMode>({ kind: "hotSeat", game: idOf(99) }),
            fc.record({
              kind: fc.constant("computer" as const),
              game: fc.constant(idOf(98)),
              seed: fc.nat(),
              you: fc.nat({ max: SETUP.players - 1 }),
              display: fc.constantFrom<Display>("game", "analysis"),
            }),
          ),
          fc.array(fc.nat({ max: 19 }), { minLength: 1, maxLength: 6 }),
          async (saved, moves) => {
            const { play, restarts, local } = playOver(controlledNetwork().network);
            play.againstComputer(SETUP, 0);
            expect(play.reopen(saved, SETUP, moves)).toBe(true);
            expect(play.mode).toBe(saved);
            expect(restarts.at(-1)).toEqual([SETUP, moves]);
            if (saved.kind === "computer") {
              const other = (saved.you + 1) % SETUP.players;
              expect(play.source(saved.you)).toBe(local.source);
              expect(await play.source(other)(REQUEST, new AbortController().signal)).toBe(
                saved.seed,
              );
            }
          },
        ),
      );
    },
  );

  it("goes back to the start screen when the engine rejects the setup of a local game", () => {
    const { play, engine, restarts } = playOver(controlledNetwork().network);
    const saved: LocalMode = { kind: "hotSeat", game: idOf(99) };
    for (const start of [
      () => {
        play.playHere(SETUP);
      },
      () => {
        play.againstComputer(SETUP, 0, "analysis");
      },
      () => {
        expect(play.reopen(saved, SETUP, [4])).toBe(false);
      },
    ]) {
      play.playHere(SETUP);
      engine.rejects = true;
      start();
      engine.rejects = false;
      // No mode is left over a game the engine did not start (the match still holds the last).
      expect(play.mode).toEqual({ kind: "start" });
    }
    expect(restarts).toHaveLength(3);
  });

  it("seats you in the seat chosen against the computer, which plays every other seat", () => {
    expect(computerSeats(3, 0)).toEqual([
      { kind: "here" },
      { kind: "computer" },
      { kind: "computer" },
    ]);
    expect(computerSeats(3, 1)).toEqual([
      { kind: "computer" },
      { kind: "here" },
      { kind: "computer" },
    ]);
    expect(computerSeats(3, 2)).toEqual([
      { kind: "computer" },
      { kind: "computer" },
      { kind: "here" },
    ]);
  });

  it("opens a game with the host in the seat chosen and the others open", async () => {
    expect(hostChoices(3, 0)).toEqual([{ kind: "here" }, { kind: "open" }, { kind: "open" }]);
    expect(hostChoices(3, 1)).toEqual([{ kind: "open" }, { kind: "here" }, { kind: "open" }]);
    expect(hostChoices(3, 2)).toEqual([{ kind: "open" }, { kind: "open" }, { kind: "here" }]);
    await fc.assert(
      fc.property(fc.integer({ min: 2, max: 6 }), fc.nat({ max: 5 }), (players, any) => {
        const you = any % players;
        const choices = hostChoices(players, you);
        expect(choices).toHaveLength(players);
        choices.forEach((choice, seat) => {
          expect(choice.kind).toBe(seat === you ? "here" : "open");
        });
      }),
    );
  });

  it("hosts in the seat chosen, and draws a random one for each hosted game from the source", async () => {
    const net = controlledNetwork();
    const { play } = playOver(net.network);
    for (const you of youPlayChoices(SETUP.players).filter((choice) => choice !== "random")) {
      const opening = play.host(SETUP, you);
      net.answer(0);
      await opening;
      expect(net.lobbies.at(-1)?.seats).toEqual(hostChoices(SETUP.players, you));
    }
    // The source draws 1, 2, 3, ...: a hosted game draws one seat (no seed), modulo the players.
    for (let game = 0; game < 6; game += 1) {
      const opening = play.host(SETUP, "random");
      net.answer(0);
      await opening;
      expect(net.lobbies.at(-1)?.seats).toEqual(
        hostChoices(SETUP.players, (game + 1) % SETUP.players),
      );
    }
    // A seat the game does not have is the first.
    const opening = play.host(SETUP, 7);
    net.answer(0);
    await opening;
    expect(net.lobbies.at(-1)?.seats).toEqual(hostChoices(SETUP.players, 0));
  });

  it("as a guest, starts the host's game from its first record, and leaves it for home", async () => {
    const net = controlledNetwork();
    const { play, restarts } = playOver(net.network);
    const joining = play.join("ticket");
    expect(play.fragment).toBe("#join=ticket");
    net.answer(0);
    await flush();
    expect(play.mode.kind).toBe("guest");
    expect(restarts).toEqual([]);
    net.answer(0);
    await joining;
    expect(play.mode.kind).toBe("guest");
    expect(restarts).toEqual([[HOSTS_GAME.setup, HOSTS_GAME.moves]]);
    expect(play.online?.seats).toEqual([{ kind: "remote", connected: true }, { kind: "here" }]);

    play.home();
    expect(net.sessions.every((session) => session.closed)).toBe(true);
    expect(play.mode.kind).toBe("start");
    expect(play.fragment).toBe("");
  });

  it("as a host, starts a fresh game and gives the link to it", async () => {
    const net = controlledNetwork();
    const { play, restarts } = playOver(net.network);
    const opening = play.host(SETUP, 0);
    net.answer(0);
    await opening;
    const link = "https://example.org/#join=abc";
    expect(play.mode).toMatchObject({ kind: "hosting", link, qr: fakeQr(link) });
    expect(play.fragment).toBe("");
    expect(restarts).toEqual([[SETUP, []]]);
  });

  it("shows why a game could not be opened on the start screen", async () => {
    const net = controlledNetwork();
    net.control.upcoming = "fault";
    const { play } = playOver(net.network);
    const opening = play.host(SETUP, 0);
    net.answer(0);
    await opening;
    expect(play.mode).toEqual({
      kind: "failed",
      failure: { kind: "open", error: { kind: "fault", message: "no bindings" } },
    });
    expect(screenOf(play.mode)).toBe("start");
  });

  it("starts no game from the first record of a game it left before the record came", async () => {
    for (const leave of ["home", "playHere"] as const) {
      const net = controlledNetwork();
      const { play, restarts } = playOver(net.network);
      const joining = play.join("ticket");
      net.answer(0);
      await flush();
      expect(play.mode.kind).toBe("guest");
      if (leave === "home") {
        play.home();
      } else {
        play.playHere(SETUP);
      }
      // The host's first state comes after the guest left.
      net.answer(0);
      await joining;
      await flush();
      expect(play.mode.kind).toBe(leave === "home" ? "start" : "hotSeat");
      expect(restarts).toEqual(leave === "home" ? [] : [[SETUP, []]]);
      expect(net.sessions.every((session) => session.closed)).toBe(true);
    }
  });

  it(
    "as the page goes away, leaves every session and starts no game, whatever the network " +
      "answers after; shown again, a guest joins again, and a host goes home",
    async () => {
      await fc.assert(
        fc.property(
          fc.array(arbitraryStep, { maxLength: 8 }),
          fc.array(fc.nat({ max: 7 }), { maxLength: 4 }),
          async (steps, answers) => {
            const net = controlledNetwork();
            const { play, restarts } = playOver(net.network);
            for (const step of steps) {
              switch (step.kind) {
                case "answer":
                  net.answer(step.index);
                  break;
                case "playHere":
                  play.playHere(step.setup);
                  break;
                case "computer":
                  play.againstComputer(step.setup, step.youPlay, step.display);
                  break;
                case "home":
                  play.home();
                  break;
                case "host":
                  net.control.upcoming = step.outcome;
                  void play.host(step.setup, step.youPlay);
                  break;
                case "join":
                  net.control.upcoming = step.outcome;
                  void play.join(step.ticket);
                  break;
              }
              await flush();
            }

            play.close();
            const left = play.mode;
            const games = restarts.length;
            const ticket = play.fragment;
            for (const index of answers) {
              net.answer(index);
              await flush();
            }
            await flush();
            expect(net.sessions.every((session) => session.closed)).toBe(true);
            expect(restarts.length).toBe(games);
            // The mode stays, so that the page's address still brings a guest back.
            expect(play.mode).toBe(left);

            net.control.upcoming = "ok";
            play.resume();
            switch (left.kind) {
              case "start":
              case "hotSeat":
              case "computer":
              case "failed":
              case "review":
                expect(play.mode).toBe(left);
                break;
              case "opening":
              case "hosting":
                expect(play.mode.kind).toBe("start");
                break;
              case "joining":
              case "guest":
                expect(play.mode).toEqual({ kind: "joining", ticket: left.ticket });
                expect(play.fragment).toBe(ticket);
                break;
            }
          },
        ),
      );
    },
  );

  it("drops the failure of closing a game it left", async () => {
    const failing: Session = {
      next: () => new Promise(() => undefined),
      submit: () => Promise.resolve({ kind: "accepted" }),
      close: () => Promise.reject(new Error("could not close")),
    };
    const network: Network = {
      host: () => Promise.resolve({ kind: "opened", session: failing, ticket: "abc", qr: fakeQr }),
      join: () => Promise.resolve({ kind: "failed", error: { kind: "badTicket" } }),
    };
    const { play } = playOver(network);
    await play.host(SETUP, 0);
    // An unhandled rejection would fail the test run.
    play.close();
    play.home();
    await flush();
    expect(play.mode.kind).toBe("start");
  });
});
