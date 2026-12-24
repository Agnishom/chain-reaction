import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { gameView, setupOf } from "./arbitraries.test-support";
import type { Player, Setup, Vertex } from "./engine";
import type { GameRecord, GuestUpdate, HostUpdate } from "./net";
import { type MoveRequest, localSeat } from "./moves.svelte";
import {
  type Connection,
  type Seat,
  type Session,
  type SessionEvent,
  type Submission,
  createOnline,
  guestEvent,
  hostEvent,
} from "./online.svelte";

const SETUP: Setup = setupOf({ rows: 3, cols: 3, players: 3 });
/** Every vertex of the board: the fake game ignores the rules. */
const ALL: readonly Vertex[] = Array.from({ length: SETUP.rows * SETUP.cols }, (_, v) => v);

/** A record of `SETUP` with `moves`. */
function record(moves: readonly Vertex[]): GameRecord {
  return { setup: SETUP, moves: [...moves] };
}

/** What a match asks a seat for: the move of `player` after the first `ply` moves. */
function request(player: Player, ply: number): MoveRequest {
  const view = gameView(
    SETUP,
    ALL.map(() => ({ kind: "empty" })),
    { kind: "toMove", player, legal: [...ALL] },
    ply,
  );
  // Online seats go by the number of moves made, not by the moves themselves.
  return { setup: SETUP, history: Array.from({ length: ply }, () => 0), view, player, legal: ALL };
}

/**
 * A session whose events the test pushes, and whose submissions it answers with `answer` (by
 * default, accepting them).
 */
function fakeSession(answer: (vertex: Vertex, ply: number) => Submission = accept) {
  const queue: SessionEvent[] = [];
  let waiting: ((event: SessionEvent) => void) | undefined;
  const submissions: (readonly [Vertex, number])[] = [];
  let closed = false;
  const session: Session = {
    next() {
      const event = queue.shift();
      return event === undefined
        ? new Promise((resolve) => {
            waiting = resolve;
          })
        : Promise.resolve(event);
    },
    submit(vertex, ply) {
      submissions.push([vertex, ply]);
      // An answer that throws is a session that fails: its promise rejects.
      return new Promise((resolve) => {
        resolve(answer(vertex, ply));
      });
    },
    close() {
      closed = true;
      return Promise.resolve();
    },
  };
  return {
    session,
    submissions,
    get closed() {
      return closed;
    },
    push(event: SessionEvent): void {
      const resolve = waiting;
      waiting = undefined;
      if (resolve === undefined) {
        queue.push(event);
      } else {
        resolve(event);
      }
    },
  };
}

function accept(): Submission {
  return { kind: "accepted" };
}

/** Lets every pending promise and timer run. */
function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

/** A promise's outcome so far. */
function settled<T>(promise: Promise<T>): { readonly value: () => T | undefined } {
  let value: T | undefined;
  promise.then(
    (result) => {
      value = result;
    },
    () => undefined,
  );
  return { value: () => value };
}

const here: Seat = { kind: "here" };
const remote: Seat = { kind: "remote", connected: true };
const open: Seat = { kind: "open" };

/** A game: seats here or remote, and its moves, each with how often the host refuses it first. */
const arbitraryGame = fc.record({
  seats: fc.array(fc.constantFrom(here, remote), {
    minLength: SETUP.players,
    maxLength: SETUP.players,
  }),
  turns: fc.array(
    fc.record({
      player: fc.integer({ min: 0, max: SETUP.players - 1 }),
      vertex: fc.constantFrom(...ALL),
      refusals: fc.integer({ min: 0, max: 2 }),
    }),
    { maxLength: 10 },
  ),
});

describe("online play", () => {
  it("serves each seat exactly the confirmed move at its ply, a pick here first", async () => {
    await fc.assert(
      fc.property(arbitraryGame, async ({ seats, turns }) => {
        let refusals = 0;
        const fake = fakeSession((): Submission => {
          if (refusals === 0) {
            return accept();
          }
          refusals -= 1;
          return { kind: "refused", problem: { kind: "notSent" } };
        });
        const local = localSeat();
        const online = createOnline(fake.session, local, { kind: "hosting" });
        fake.push({ kind: "state", seats, record: record([]) });
        const moves: Vertex[] = [];
        const signal = new AbortController().signal;
        for (const turn of turns) {
          const ply = moves.length;
          const served = settled(online.source(turn.player)(request(turn.player, ply), signal));
          await flush();
          if (seats[turn.player]?.kind === "here") {
            refusals = turn.refusals;
            // Each refused pick is reported and taken again; then the accepted one is sent.
            for (let attempt = 0; attempt <= turn.refusals; attempt += 1) {
              expect(local.request?.view.moves).toBe(ply);
              local.pick(turn.vertex);
              await flush();
            }
            expect(fake.submissions.slice(-turn.refusals - 1)).toEqual(
              Array.from({ length: turn.refusals + 1 }, () => [turn.vertex, ply]),
            );
          } else {
            // A remote player's move is never picked here.
            expect(local.request).toBeUndefined();
          }
          // Nothing is served before the session confirms it.
          expect(served.value()).toBeUndefined();
          moves.push(turn.vertex);
          fake.push({ kind: "state", seats, record: record(moves) });
          await flush();
          expect(served.value()).toBe(turn.vertex);
          expect(local.request).toBeUndefined();
        }
        const picked = turns.filter((turn) => seats[turn.player]?.kind === "here");
        expect(fake.submissions).toHaveLength(
          picked.reduce((sum, turn) => sum + turn.refusals + 1, 0),
        );
        expect(online.notices.map((notice) => notice.problem)).toEqual(
          picked
            .flatMap((turn) => Array.from({ length: turn.refusals }, () => ({ kind: "notSent" })))
            .slice(-5),
        );
      }),
      { numRuns: 60 },
    );
  });

  it("takes no pick before the game starts, and one once no seat is open", async () => {
    const fake = fakeSession();
    const local = localSeat();
    const online = createOnline(fake.session, local, { kind: "hosting" });
    fake.push({ kind: "state", seats: [here, open, open], record: record([]) });
    void online.source(0)(request(0, 0), new AbortController().signal);
    await flush();
    expect(online.started).toBe(false);
    expect(local.request).toBeUndefined();
    fake.push({ kind: "state", seats: [here, remote, open], record: record([]) });
    await flush();
    expect(local.request).toBeUndefined();
    fake.push({ kind: "state", seats: [here, remote, remote], record: record([]) });
    await flush();
    expect(online.started).toBe(true);
    expect(local.request?.player).toBe(0);
  });

  it("gives up a pick when the move is confirmed first", async () => {
    const fake = fakeSession();
    const local = localSeat();
    const online = createOnline(fake.session, local, { kind: "connected" });
    fake.push({ kind: "state", seats: [here, remote, remote], record: record([]) });
    const served = settled(online.source(0)(request(0, 0), new AbortController().signal));
    await flush();
    expect(local.request).toBeDefined();
    fake.push({ kind: "state", seats: [here, remote, remote], record: record([4]) });
    await flush();
    expect(served.value()).toBe(4);
    expect(local.request).toBeUndefined();
    expect(fake.submissions).toEqual([]);
  });

  it("takes a pick again when the host rejects the move sent", async () => {
    const fake = fakeSession();
    const local = localSeat();
    const online = createOnline(fake.session, local, { kind: "connected" });
    fake.push({ kind: "state", seats: [remote, here, remote], record: record([0]) });
    const served = settled(online.source(1)(request(1, 1), new AbortController().signal));
    await flush();
    local.pick(2);
    await flush();
    expect(local.request).toBeUndefined();
    const reason = { kind: "stale" } as const;
    fake.push({ kind: "problem", problem: { kind: "rejected", ply: 1, vertex: 2, reason } });
    await flush();
    expect(online.notices.map((notice) => notice.problem)).toEqual([
      { kind: "rejected", ply: 1, vertex: 2, reason },
    ]);
    local.pick(3);
    await flush();
    fake.push({ kind: "state", seats: [remote, here, remote], record: record([0, 3]) });
    await flush();
    expect(fake.submissions).toEqual([
      [2, 1],
      [3, 1],
    ]);
    expect(served.value()).toBe(3);
  });

  it("as a host in the second seat, is asked only for its own seat, after the guest's first move", async () => {
    const fake = fakeSession();
    const local = localSeat();
    const online = createOnline(fake.session, local, { kind: "hosting" });
    const signal = new AbortController().signal;
    const seats = [open, here];
    const setup = { ...SETUP, players: 2 };
    fake.push({ kind: "state", seats, record: { setup, moves: [] } });
    const first = settled(online.source(0)(request(0, 0), signal));
    await flush();
    // The seat of the guest, still open, is not asked of this device.
    expect(local.request).toBeUndefined();
    fake.push({ kind: "state", seats: [remote, here], record: { setup, moves: [] } });
    await flush();
    // The game has started: the first seat is the guest's, whose move this device waits for.
    expect(local.request).toBeUndefined();
    expect(first.value()).toBeUndefined();
    fake.push({ kind: "state", seats: [remote, here], record: { setup, moves: [4] } });
    await flush();
    expect(first.value()).toBe(4);
    // The match now asks the host's own seat, which is the second.
    const second = settled(online.source(1)(request(1, 1), signal));
    await flush();
    expect(local.request?.view.moves).toBe(1);
    local.pick(5);
    await flush();
    expect(fake.submissions).toEqual([[5, 1]]);
    // The move is served once the host confirms it.
    fake.push({ kind: "state", seats: [remote, here], record: { setup, moves: [4, 5] } });
    await flush();
    expect(second.value()).toBe(5);
  });

  it("waits for the connection and the host's state to pick, and picks again after a loss", async () => {
    const fake = fakeSession();
    const local = localSeat();
    const online = createOnline(fake.session, local, { kind: "connecting" });
    const seats = [here, remote];
    const state: SessionEvent = {
      kind: "state",
      seats,
      record: { ...record([]), setup: { ...SETUP, players: 2 } },
    };
    void online.source(0)(request(0, 0), new AbortController().signal);
    fake.push({ kind: "connection", connection: { kind: "connected" } });
    await flush();
    // Connected, but the host's game has not arrived.
    expect(local.request).toBeUndefined();
    fake.push(state);
    await flush();
    expect(online.seats).toEqual(seats);
    local.pick(1);
    await flush();
    expect(local.request).toBeUndefined();
    const lost: Connection = { kind: "reconnecting", attempt: 1, cause: { kind: "dropped" } };
    fake.push({ kind: "connection", connection: lost });
    await flush();
    // Not connected: no move can be sent, and no remote player is known to be connected.
    expect(local.request).toBeUndefined();
    expect(online.seats).toEqual([here, { kind: "remote", connected: false }]);
    fake.push({ kind: "connection", connection: { kind: "connected" } });
    await flush();
    // Reconnected: the move sent may have been played meanwhile, which the host's next state
    // tells. Until it comes, nothing is picked.
    expect(local.request).toBeUndefined();
    fake.push(state);
    await flush();
    // The move sent never arrived: it is picked again.
    expect(local.request?.view.moves).toBe(0);
    expect(fake.submissions).toEqual([[1, 0]]);
  });

  it("does not offer a move that the host played while this device was reconnecting", async () => {
    const fake = fakeSession();
    const local = localSeat();
    const online = createOnline(fake.session, local, { kind: "connecting" });
    const seats = [here, remote];
    const setup = { ...SETUP, players: 2 };
    fake.push({ kind: "connection", connection: { kind: "connected" } });
    fake.push({ kind: "state", seats, record: { setup, moves: [] } });
    const served = settled(online.source(0)(request(0, 0), new AbortController().signal));
    await flush();
    local.pick(4);
    await flush();
    fake.push({
      kind: "connection",
      connection: { kind: "reconnecting", attempt: 1, cause: { kind: "timedOut" } },
    });
    fake.push({ kind: "connection", connection: { kind: "connected" } });
    await flush();
    expect(local.request).toBeUndefined();
    // The host had played the move.
    fake.push({ kind: "state", seats, record: { setup, moves: [4] } });
    await flush();
    expect(served.value()).toBe(4);
    expect(fake.submissions).toEqual([[4, 0]]);
  });

  it("reports a session whose submission fails, and takes the pick again", async () => {
    const fake = fakeSession(() => {
      throw new Error("the bindings broke");
    });
    const local = localSeat();
    const online = createOnline(fake.session, local, { kind: "hosting" });
    fake.push({ kind: "state", seats: [here, remote, remote], record: record([]) });
    void online.source(0)(request(0, 0), new AbortController().signal);
    await flush();
    local.pick(2);
    await flush();
    expect(online.notices.map((notice) => notice.problem)).toEqual([
      { kind: "fault", message: "the bindings broke" },
    ]);
    expect(local.request?.view.moves).toBe(0);
  });

  it("reports a confirmed move that the match asks for again, and serves it no more", async () => {
    const fake = fakeSession();
    const online = createOnline(fake.session, localSeat(), { kind: "hosting" });
    fake.push({ kind: "state", seats: [remote, remote, remote], record: record([5]) });
    const abandon = new AbortController();
    await expect(online.source(0)(request(0, 0), abandon.signal)).resolves.toBe(5);
    const again = online.source(0)(request(0, 0), abandon.signal);
    await flush();
    expect(online.notices.map((notice) => notice.problem)).toEqual([
      { kind: "divergence", ply: 0 },
    ]);
    abandon.abort(new Error("abandoned"));
    await expect(again).rejects.toThrow("abandoned");
  });

  it("stops waiting once the game is abandoned", async () => {
    const fake = fakeSession();
    const local = localSeat();
    const online = createOnline(fake.session, local, { kind: "hosting" });
    fake.push({ kind: "state", seats: [here, remote, remote], record: record([]) });
    const abandon = new AbortController();
    const waiting = online.source(0)(request(0, 0), abandon.signal);
    await flush();
    expect(local.request).toBeDefined();
    abandon.abort(new Error("abandoned"));
    await expect(waiting).rejects.toThrow("abandoned");
    expect(local.request).toBeUndefined();
  });

  it("shows every problem reported, and the fault of a failing session", async () => {
    const problems = [
      { kind: "host", problem: { kind: "violation", violation: { kind: "malformed" } } },
      { kind: "peer", peer: "abc", violation: { kind: "truncated" } },
    ] as const;
    const fake = fakeSession();
    const online = createOnline(fake.session, localSeat(), { kind: "hosting" });
    problems.forEach((problem) => {
      fake.push({ kind: "problem", problem });
    });
    await flush();
    expect(online.notices.map((notice) => notice.problem)).toEqual(problems);
    const first = online.notices[0];
    if (first !== undefined) {
      online.dismiss(first.id);
    }
    expect(online.notices.map((notice) => notice.problem)).toEqual(problems.slice(1));

    const failing = createOnline(
      { ...fake.session, next: () => Promise.reject(new Error("broken")) },
      localSeat(),
      { kind: "hosting" },
    );
    await flush();
    expect(failing.notices.map((notice) => notice.problem)).toEqual([
      { kind: "fault", message: "broken" },
    ]);
  });

  it("resolves the first record once a state arrives", async () => {
    const fake = fakeSession();
    const online = createOnline(fake.session, localSeat(), { kind: "connecting" });
    const first = settled(online.firstRecord(new AbortController().signal));
    fake.push({ kind: "connection", connection: { kind: "connected" } });
    await flush();
    expect(first.value()).toBeUndefined();
    fake.push({ kind: "state", seats: [remote, here, remote], record: record([1, 2]) });
    await flush();
    expect(first.value()).toEqual(record([1, 2]));
  });
});

describe("session updates", () => {
  it("make a guest's own seat the one here, and the host's players remote", () => {
    const update: GuestUpdate = {
      kind: "state",
      seats: [
        { kind: "host" },
        { kind: "you" },
        { kind: "guest", connected: false },
        { kind: "open" },
      ],
      record: record([]),
      newMoves: [],
    };
    expect(guestEvent(update)).toEqual({
      kind: "state",
      seats: [remote, here, { kind: "remote", connected: false }, open],
      record: record([]),
    });
  });

  it("make the host's guests remote, and its end a closed connection", () => {
    const update: HostUpdate = {
      kind: "changed",
      seats: [{ kind: "here" }, { kind: "guest", peer: "p", connected: true }, { kind: "open" }],
      record: record([]),
    };
    expect(hostEvent(update)).toEqual({
      kind: "state",
      seats: [here, remote, open],
      record: record([]),
    });
    expect(hostEvent({ kind: "ended" })).toEqual({
      kind: "connection",
      connection: { kind: "closed" },
    });
  });
});
