import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { arbitrarySize, gameView, setupOf } from "./arbitraries.test-support";
import { type Connect, type Heard, createComputer } from "./computer.svelte";
import type { Lobby, Setup, Vertex } from "./engine";
import { joinFragment } from "./link";
import { type MoveRequest, type MoveSource, localSeat } from "./moves.svelte";
import type { Hosted, Joined, Network } from "./network";
import type { Session, SessionEvent } from "./online.svelte";
import {
  type Mode,
  type Screen,
  YOU,
  computerSeats,
  createPlay,
  hostChoices,
  screenOf,
} from "./play.svelte";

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
            return Promise.resolve({ kind: "opened", session: scripted.session, ticket: "abc" });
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

/**
 * Play over `network`, recording the games it starts, with a computer that plays its game's seed
 * (`seedPlayer`) and counts the times it was stopped, and seeds drawn in turn from 1.
 */
function playOver(network: Network) {
  const restarts: (readonly [Setup, readonly Vertex[]])[] = [];
  const local = localSeat();
  let seeds = 0;
  let stops = 0;
  const play = createPlay({
    local,
    network,
    restart: (setup, history) => {
      restarts.push([setup, history]);
    },
    link: (ticket) => `https://example.org/#join=${ticket}`,
    computer: {
      source: seedPlayer,
      stop: () => {
        stops += 1;
      },
    },
    drawSeed: () => {
      seeds += 1;
      return seeds;
    },
  });
  return {
    play,
    restarts,
    local,
    /** How many times the computer was stopped. */
    get stops(): number {
      return stops;
    },
  };
}

function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

/** What the player does: a choice of mode, or the network answering a call or sending a state. */
type Step =
  | { readonly kind: "playHere"; readonly setup: Setup }
  | { readonly kind: "computer"; readonly setup: Setup }
  | { readonly kind: "home" }
  | { readonly kind: "host"; readonly setup: Setup; readonly outcome: Outcome }
  | { readonly kind: "join"; readonly ticket: string; readonly outcome: Outcome }
  | { readonly kind: "answer"; readonly index: number };

/** A choice of mode. */
type Choice = Exclude<Step, { kind: "answer" }>;

const arbitraryOutcome = fc.constantFrom<Outcome>("ok", "refused", "fault");

const arbitraryStep: fc.Arbitrary<Step> = fc.oneof(
  arbitrarySize.map((size): Step => ({ kind: "playHere", setup: setupOf(size) })),
  arbitrarySize.map((size): Step => ({ kind: "computer", setup: setupOf(size) })),
  fc.constant<Step>({ kind: "home" }),
  fc.record({
    kind: fc.constant("host" as const),
    setup: arbitrarySize.map(setupOf),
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
                break;
              case "computer":
                play.againstComputer(step.setup);
                expect(play.mode.kind).toBe("computer");
                break;
              case "home":
                play.home();
                expect(play.mode.kind).toBe("start");
                break;
              case "host":
                net.control.upcoming = step.outcome;
                void play.host(step.setup);
                expect(play.mode.kind).toBe("opening");
                expect(screenOf(play.mode)).toBe("start");
                break;
              case "join":
                net.control.upcoming = step.outcome;
                void play.join(step.ticket);
                expect(play.mode.kind).toBe("joining");
                expect(screenOf(play.mode)).toBe("game");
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
            // Only the last choice starts games: the attempts it abandoned do not.
            expect(restarts.slice(restartsBefore)).toEqual(settledRestarts(last));
            expect(play.fragment).toBe(last.kind === "join" ? joinFragment(last.ticket) : "");
          }
          expect(unclosed()).toBe(inSession(play.mode) ? 1 : 0);
          // Against the computer, you play the first seat, and the computer every other.
          if (play.mode.kind === "computer") {
            expect(play.source(YOU)).toBe(local.source);
            expect(play.source(YOU + 1)).not.toBe(local.source);
          }
          // One player per device: the host takes the first seat, and every other is open.
          for (const lobby of net.lobbies) {
            expect(lobby.seats).toEqual(hostChoices(lobby.setup.players));
          }
        }),
      );
    },
  );

  it(
    "against the computer, seats you first and the computer in every other seat, " +
      "with a fresh seed for each game, until home",
    async () => {
      const net = controlledNetwork();
      const { play, restarts, local } = playOver(net.network);
      const signal = new AbortController().signal;
      /** The seed of the game whose computer plays `player`'s moves, if the computer does. */
      const seedOf = async (player: number): Promise<number | undefined> => {
        const source = play.source(player);
        return source === local.source ? undefined : source(REQUEST, signal);
      };

      for (const [game, setup] of [SETUP, HOSTS_GAME.setup, SETUP].entries()) {
        play.againstComputer(setup);
        const seed = game + 1;
        expect(play.mode).toEqual({ kind: "computer", seed });
        expect(screenOf(play.mode)).toBe("game");
        expect(play.fragment).toBe("");
        expect(restarts.at(-1)).toEqual([setup, []]);
        expect(play.seats(setup.players)).toEqual(computerSeats(setup.players));
        const players = Array.from({ length: setup.players }, (_, player) => player);
        expect(await Promise.all(players.map(seedOf))).toEqual(
          players.map((player) => (player === YOU ? undefined : seed)),
        );
      }
      expect(restarts).toHaveLength(3);

      play.home();
      expect(play.mode.kind).toBe("start");
      expect(play.source(1)).toBe(local.source);
      expect(play.seats(2)).toBeUndefined();
    },
  );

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
      },
      link: (ticket) => ticket,
      computer,
      drawSeed: () => 1,
    });
    for (const leave of [
      () => {
        play.againstComputer(SETUP);
      },
      () => {
        play.home();
      },
    ]) {
      play.againstComputer(SETUP);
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

  it("seats you first against the computer, which plays every other seat", () => {
    expect(computerSeats(3)).toEqual([
      { kind: "here" },
      { kind: "computer" },
      { kind: "computer" },
    ]);
  });

  it("opens a game with the host in the first seat and the others open", () => {
    expect(hostChoices(3)).toEqual([{ kind: "here" }, { kind: "open" }, { kind: "open" }]);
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
    const opening = play.host(SETUP);
    net.answer(0);
    await opening;
    expect(play.mode).toMatchObject({ kind: "hosting", link: "https://example.org/#join=abc" });
    expect(play.fragment).toBe("");
    expect(restarts).toEqual([[SETUP, []]]);
  });

  it("shows why a game could not be opened on the start screen", async () => {
    const net = controlledNetwork();
    net.control.upcoming = "fault";
    const { play } = playOver(net.network);
    const opening = play.host(SETUP);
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
                  play.againstComputer(step.setup);
                  break;
                case "home":
                  play.home();
                  break;
                case "host":
                  net.control.upcoming = step.outcome;
                  void play.host(step.setup);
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
      host: () => Promise.resolve({ kind: "opened", session: failing, ticket: "abc" }),
      join: () => Promise.resolve({ kind: "failed", error: { kind: "badTicket" } }),
    };
    const { play } = playOver(network);
    await play.host(SETUP);
    // An unhandled rejection would fail the test run.
    play.close();
    play.home();
    await flush();
    expect(play.mode.kind).toBe("start");
  });
});
