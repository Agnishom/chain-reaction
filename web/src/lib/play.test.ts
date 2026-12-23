import { describe, expect, it } from "vitest";
import type { Setup, Vertex } from "./engine";
import { localSeat } from "./moves.svelte";
import type { Hosted, Joined, Network } from "./network";
import type { Session, SessionEvent } from "./online.svelte";
import { createPlay, defaultChoices } from "./play.svelte";

const SETUP: Setup = { rows: 4, cols: 5, players: 3 };

/** A session that reports `events`, then waits; and whether it was closed. */
function scriptedSession(events: readonly SessionEvent[]) {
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

/** A network that answers with `hosted` and `joined`, once `release` is called. */
function fakeNetwork(hosted: Hosted, joined: Joined) {
  let release: () => void = () => undefined;
  const ready = new Promise<void>((resolve) => {
    release = resolve;
  });
  const network: Network = {
    host: async () => {
      await ready;
      return hosted;
    },
    join: async () => {
      await ready;
      return joined;
    },
  };
  return {
    network,
    release: () => {
      release();
    },
  };
}

/** Play over `network`, recording the games it starts. */
function playOver(network: Network) {
  const restarts: (readonly [Setup, readonly Vertex[]])[] = [];
  const play = createPlay({
    local: localSeat(),
    network,
    setup: () => SETUP,
    restart: (setup, history) => {
      restarts.push([setup, history]);
    },
    link: (ticket) => `https://example.org/#join=${ticket}`,
  });
  return { play, restarts };
}

function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

describe("play", () => {
  it("starts a lobby with the first seat here and the others open", () => {
    expect(defaultChoices(3)).toEqual([{ kind: "here" }, { kind: "open" }, { kind: "open" }]);
  });

  it("as a guest, starts the host's game from its first record, moves made", async () => {
    const guestSetup: Setup = { rows: 2, cols: 3, players: 2 };
    const scripted = scriptedSession([
      { kind: "connection", connection: { kind: "connected" } },
      {
        kind: "state",
        seats: [{ kind: "remote", connected: true }, { kind: "here" }],
        record: { setup: guestSetup, moves: [0, 5, 1] },
      },
    ]);
    const fake = fakeNetwork(
      { kind: "failed", error: { kind: "offline" } },
      { kind: "joined", session: scripted.session },
    );
    const { play, restarts } = playOver(fake.network);
    const joining = play.join("ticket");
    expect(play.mode.kind).toBe("joining");
    expect(play.fragment).toBe("#join=ticket");
    fake.release();
    await joining;
    expect(play.mode.kind).toBe("guest");
    expect(play.fragment).toBe("#join=ticket");
    expect(restarts).toEqual([[guestSetup, [0, 5, 1]]]);
    expect(play.online?.seats).toEqual([{ kind: "remote", connected: true }, { kind: "here" }]);

    play.leave();
    expect(scripted.closed).toBe(true);
    expect(play.mode.kind).toBe("hotSeat");
    expect(play.fragment).toBe("");
    expect(restarts.at(-1)).toEqual([SETUP, []]);
  });

  it("as a host, starts a fresh game and gives the link to it", async () => {
    const scripted = scriptedSession([]);
    const fake = fakeNetwork(
      { kind: "opened", session: scripted.session, ticket: "abc" },
      { kind: "failed", error: { kind: "badTicket" } },
    );
    const { play, restarts } = playOver(fake.network);
    const opening = play.host(defaultChoices(SETUP.players));
    expect(play.mode.kind).toBe("opening");
    fake.release();
    await opening;
    expect(play.mode).toMatchObject({ kind: "hosting", link: "https://example.org/#join=abc" });
    expect(play.fragment).toBe("");
    expect(restarts).toEqual([[SETUP, []]]);
  });

  it("closes a game that opens after it was left", async () => {
    const scripted = scriptedSession([]);
    const fake = fakeNetwork(
      { kind: "opened", session: scripted.session, ticket: "abc" },
      { kind: "failed", error: { kind: "badTicket" } },
    );
    const { play, restarts } = playOver(fake.network);
    const opening = play.host(defaultChoices(SETUP.players));
    play.leave();
    fake.release();
    await opening;
    await flush();
    expect(scripted.closed).toBe(true);
    expect(play.mode.kind).toBe("hotSeat");
    expect(restarts).toEqual([[SETUP, []]]);
  });

  it("shows a failing network as a failure, and goes back to hot-seat play from it", async () => {
    const network: Network = {
      host: () => Promise.reject(new Error("no bindings")),
      join: () => Promise.reject(new Error("no bindings")),
    };
    const { play, restarts } = playOver(network);
    await play.host(defaultChoices(SETUP.players));
    expect(play.mode).toEqual({
      kind: "failed",
      failure: { kind: "open", error: { kind: "fault", message: "no bindings" } },
    });
    play.hotSeat();
    expect(play.mode.kind).toBe("hotSeat");
    await play.join("ticket");
    expect(play.mode).toEqual({
      kind: "failed",
      failure: {
        kind: "join",
        error: { kind: "fault", message: "no bindings" },
        ticket: "ticket",
      },
    });
    expect(play.fragment).toBe("#join=ticket");
    expect(restarts).toEqual([]);
  });

  it("drops the failure of closing a game it left", async () => {
    const failing: Session = {
      next: () => new Promise(() => undefined),
      submit: () => Promise.resolve({ kind: "accepted" }),
      close: () => Promise.reject(new Error("could not close")),
    };
    const fake = fakeNetwork(
      { kind: "opened", session: failing, ticket: "abc" },
      { kind: "failed", error: { kind: "badTicket" } },
    );
    const { play } = playOver(fake.network);
    const opening = play.host(defaultChoices(SETUP.players));
    fake.release();
    await opening;
    // An unhandled rejection would fail the test run.
    play.close();
    play.leave();
    await flush();
    expect(play.mode.kind).toBe("hotSeat");
  });

  it("shows why a game could not be joined, and keeps its link", async () => {
    const fake = fakeNetwork(
      { kind: "failed", error: { kind: "offline" } },
      { kind: "failed", error: { kind: "badTicket" } },
    );
    const { play, restarts } = playOver(fake.network);
    const joining = play.join("nonsense");
    fake.release();
    await joining;
    expect(play.mode).toEqual({
      kind: "failed",
      failure: { kind: "join", error: { kind: "badTicket" }, ticket: "nonsense" },
    });
    expect(play.fragment).toBe("#join=nonsense");
    expect(restarts).toEqual([]);
  });
});
