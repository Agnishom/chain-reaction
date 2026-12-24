// Online play: a session (as the host, or as a guest of one) adapted to the match loop. The host
// alone orders the moves, so every seat's move source waits for the move at its ply to be in the
// session's record. A seat at this device first takes a pick on the board and submits it, then
// waits for the record to confirm it. The match then plays the confirmed move on the UI's own
// engine handle, which animates it; the match loop knows nothing of the network. See
// docs/design/online.md.
//
// This module holds no game logic and uses no bindings: a session is anything with the shape of
// `Session`, the browser's (network.ts) or a fake one in tests.

import type { Player, Vertex } from "./engine";
import type {
  ConnectionStatus,
  GameRecord,
  GuestProblem,
  GuestUpdate,
  HostSeat,
  HostUpdate,
  Peer,
  ProposeError,
  Rejection,
  SeatView,
  Violation,
} from "./net";
import type { LocalSeat, MoveRequest, MoveSource } from "./moves.svelte";

/** A seat of the game, as this device sees it. */
export type Seat =
  /** The player is at this device. */
  | { readonly kind: "here" }
  /** The player is elsewhere, connected or not. */
  | { readonly kind: "remote"; readonly connected: boolean }
  /** No one has taken the seat yet. */
  | { readonly kind: "open" };

/** This device's link to the game. */
export type Connection =
  /** This device hosts the game. */
  | { readonly kind: "hosting" }
  /** The host's session has ended. */
  | { readonly kind: "closed" }
  /** A guest's connection to the host. */
  | ConnectionStatus;

/** Something that went wrong, which is shown to the player. */
export type Problem =
  /** The host did not play a move of this device. */
  | {
      readonly kind: "rejected";
      readonly ply: number;
      readonly vertex: Vertex;
      readonly reason: Rejection;
    }
  /** The guest's own checks refused a move; it was not sent. */
  | { readonly kind: "refused"; readonly error: ProposeError }
  /** A move could not be sent: there is no connection. */
  | { readonly kind: "notSent" }
  /** What the host sent was rejected. */
  | { readonly kind: "host"; readonly problem: GuestProblem }
  /** A guest broke the protocol. */
  | { readonly kind: "peer"; readonly peer: Peer; readonly violation: Violation }
  /** The UI's engine refused the confirmed move at `ply`: the game shown diverged. */
  | { readonly kind: "divergence"; readonly ply: number }
  /** The bindings failed. */
  | { readonly kind: "fault"; readonly message: string };

/** A problem as shown, with an id to dismiss it by. */
export interface Notice {
  readonly id: number;
  readonly problem: Problem;
}

/** What a session reports, one event at a time. */
export type SessionEvent =
  /** The seats or the record changed. */
  | { readonly kind: "state"; readonly seats: readonly Seat[]; readonly record: GameRecord }
  /** The connection changed. */
  | { readonly kind: "connection"; readonly connection: Connection }
  /** Something went wrong. */
  | { readonly kind: "problem"; readonly problem: Problem }
  /** The session reports nothing more. */
  | { readonly kind: "closed" };

/** The result of submitting a move. */
export type Submission =
  /** The move went to the host; a later state confirms it, unless a rejection answers it. */
  | { readonly kind: "accepted" }
  /** The move went nowhere, for this reason. */
  | { readonly kind: "refused"; readonly problem: Problem };

/** What online play needs of a session. */
export interface Session {
  /** The next event. Called again only once the previous call has settled. */
  next(): Promise<SessionEvent>;
  /** Submits the move at `vertex` after the first `ply` moves, from a seat at this device. */
  submit(vertex: Vertex, ply: number): Promise<Submission>;
  /** Leaves the game. */
  close(): Promise<void>;
}

/** A seat as the host's session reports it, from the host's device. */
export function hostSeat(seat: HostSeat): Seat {
  switch (seat.kind) {
    case "here":
      return { kind: "here" };
    case "open":
      return { kind: "open" };
    case "guest":
      return { kind: "remote", connected: seat.connected };
  }
}

/**
 * A seat as the host tells a guest, from the guest's device. The host's own players are as
 * connected as the guest itself, which `createOnline` accounts for.
 */
export function guestSeat(seat: SeatView): Seat {
  switch (seat.kind) {
    case "host":
      return { kind: "remote", connected: true };
    case "you":
      return { kind: "here" };
    case "guest":
      return { kind: "remote", connected: seat.connected };
    case "open":
      return { kind: "open" };
  }
}

/** An update of the host's session as an event. */
export function hostEvent(update: HostUpdate): SessionEvent {
  switch (update.kind) {
    case "changed":
      return { kind: "state", seats: update.seats.map(hostSeat), record: update.record };
    case "problem":
      return {
        kind: "problem",
        problem: { kind: "peer", peer: update.peer, violation: update.violation },
      };
    case "ended":
      return { kind: "connection", connection: { kind: "closed" } };
  }
}

/** An update of a guest's session as an event. */
export function guestEvent(update: GuestUpdate): SessionEvent {
  switch (update.kind) {
    case "connection":
      return { kind: "connection", connection: update.status };
    case "state":
      return { kind: "state", seats: update.seats.map(guestSeat), record: update.record };
    case "rejected":
      return {
        kind: "problem",
        problem: {
          kind: "rejected",
          ply: update.ply,
          vertex: update.vertex,
          reason: update.reason,
        },
      };
    case "problem":
      return { kind: "problem", problem: { kind: "host", problem: update.problem } };
    case "closed":
      return { kind: "closed" };
  }
}

/** What a rejected promise says, for a notice. */
export function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** Whether moves can be submitted over `connection`. */
function isLive(connection: Connection): boolean {
  switch (connection.kind) {
    case "hosting":
    case "connected":
      return true;
    case "closed":
    case "connecting":
    case "reconnecting":
    case "ended":
      return false;
  }
}

/** The most notices shown at once; older ones give way to newer. */
const NOTICES = 5;

/** Does nothing: for the promises whose outcome another one decides. */
function ignore(): void {
  // Nothing to do.
}

/** Online play over a session. */
export interface Online {
  /** The link to the game. */
  readonly connection: Connection;
  /**
   * The seats, one per player in turn order; none before the first state. While this device is
   * not connected, no remote player is known to be.
   */
  readonly seats: readonly Seat[];
  /** The game as the session last reported it. */
  readonly record: GameRecord | undefined;
  /** Whether the game has started: there are seats, and none is open. */
  readonly started: boolean;
  /** The problems to show, oldest first. */
  readonly notices: readonly Notice[];
  /** Stops showing a notice. */
  dismiss(id: number): void;
  /** Resolves with the first record the session reports, unless `signal` is aborted first. */
  firstRecord(signal: AbortSignal): Promise<GameRecord>;
  /**
   * The move source of `player`'s seat, for the move after the first `request.view.moves`:
   * resolves with the move at that ply once the session confirms it. If the player is at this
   * device, it first takes a pick on the board, once the game has started, moves can be sent,
   * and the record is the host's (after a reconnection, once the host's next state has come),
   * and submits it; a pick that is refused (also by a failing session), rejected or lost is
   * taken again.
   */
  source(player: Player): MoveSource;
  /** Leaves the game. */
  close(): Promise<void>;
}

/**
 * Online play over `session`, whose connection starts as `connection`, with the players at this
 * device picking on the board through `local`. It reads the session's events from the start.
 */
export function createOnline(session: Session, local: LocalSeat, connection: Connection): Online {
  let link = $state.raw<Connection>(connection);
  let reported = $state.raw<readonly Seat[]>([]);
  let record = $state.raw<GameRecord | undefined>();
  let notices = $state.raw<readonly Notice[]>([]);
  let nextNotice = 0;
  /**
   * Counts what may leave a submitted move unanswered: a rejection, or a loss of the connection.
   * A seat waiting for its move to be confirmed takes a new pick when it changes.
   */
  let losses = 0;
  /** The ply of the last move served to the match. */
  let served: number | undefined;
  /**
   * Whether the record is as the host has it now, as far as this device can tell: a host's is,
   * and a guest's once a state has arrived over the connection it has. A guest that has just
   * reconnected may be behind the host (its own move may have been played meanwhile), so it
   * takes no pick until the host's next state.
   */
  let synced = connection.kind === "hosting";

  /** Checks, run after every change, of the promises that wait for a condition. */
  let waiters: readonly (() => void)[] = [];

  /**
   * Resolves with what `probe` returns once it returns anything, checked now and after every
   * change; rejects with `signal.reason` once `signal` is aborted.
   */
  function until<T>(probe: () => T | undefined, signal: AbortSignal): Promise<T> {
    return new Promise((resolve, reject) => {
      if (signal.aborted) {
        reject(signal.reason as Error);
        return;
      }
      const stop = (): void => {
        waiters = waiters.filter((waiter) => waiter !== check);
        signal.removeEventListener("abort", abort);
      };
      const check = (): void => {
        const value = probe();
        if (value !== undefined) {
          stop();
          resolve(value);
        }
      };
      const abort = (): void => {
        stop();
        reject(signal.reason as Error);
      };
      waiters = [...waiters, check];
      signal.addEventListener("abort", abort, { once: true });
      check();
    });
  }

  function changed(): void {
    // The checks that resolve remove themselves meanwhile.
    waiters.forEach((check) => {
      check();
    });
  }

  function report(problem: Problem): void {
    notices = [...notices, { id: nextNotice, problem }].slice(-NOTICES);
    nextNotice += 1;
  }

  const moves = (): readonly Vertex[] => record?.moves ?? [];
  const confirmed = (ply: number): Vertex | undefined => moves()[ply];
  const started = (): boolean =>
    reported.length > 0 && reported.every((seat) => seat.kind !== "open");
  const here = (player: Player): boolean => reported[player]?.kind === "here";

  /** Takes in an event; whether more may follow. */
  function apply(event: SessionEvent): boolean {
    switch (event.kind) {
      case "state":
        reported = event.seats;
        record = event.record;
        synced = true;
        break;
      case "connection":
        if (isLive(link) && !isLive(event.connection)) {
          losses += 1;
        }
        if (!isLive(link) && isLive(event.connection)) {
          // A new connection: the record may be behind the host's until its first state.
          synced = event.connection.kind === "hosting";
        }
        link = event.connection;
        break;
      case "problem":
        if (event.problem.kind === "rejected") {
          losses += 1;
        }
        report(event.problem);
        break;
      case "closed":
        return false;
    }
    changed();
    return true;
  }

  /** Reads the session's events until it closes. */
  async function pump(): Promise<void> {
    const event = await session.next().catch((error: unknown): SessionEvent => {
      report({ kind: "fault", message: messageOf(error) });
      return { kind: "closed" };
    });
    if (apply(event)) {
      return pump();
    }
  }
  void pump();

  /** Serves the confirmed move at `ply` to the match, unless the match asks for it again. */
  function serve(ply: number, vertex: Vertex, signal: AbortSignal): Promise<Vertex> {
    if (served === ply) {
      // The match asks again only after its engine refused the move: the game it shows is not
      // the session's. Every later move would be refused too, so the game stops here.
      report({ kind: "divergence", ply });
      changed();
      return until<Vertex>(() => undefined, signal);
    }
    served = ply;
    return Promise.resolve(vertex);
  }

  /** A pick at this device for `request`, unless the move at `ply` is confirmed first. */
  async function pick(
    request: MoveRequest,
    ply: number,
    signal: AbortSignal,
  ): Promise<Vertex | undefined> {
    const attempt = new AbortController();
    const either = AbortSignal.any([signal, attempt.signal]);
    const picking = local.source(request, either);
    const overtaken = until(() => (confirmed(ply) === undefined ? undefined : true), either);
    try {
      return await Promise.race([picking, overtaken.then(() => undefined)]);
    } finally {
      attempt.abort();
      picking.catch(ignore);
      overtaken.catch(ignore);
    }
  }

  /** What a seat waits for next. */
  type Turn = { readonly kind: "confirmed"; readonly vertex: Vertex } | { readonly kind: "pick" };

  /** The move source of `player`'s seat. */
  function source(player: Player): MoveSource {
    return async (request, signal) => {
      const ply = request.view.moves;
      for (;;) {
        const turn = await until<Turn>(() => {
          const vertex = confirmed(ply);
          if (vertex !== undefined) {
            return { kind: "confirmed", vertex };
          }
          return here(player) && started() && isLive(link) && synced ? { kind: "pick" } : undefined;
        }, signal);
        switch (turn.kind) {
          case "confirmed":
            return serve(ply, turn.vertex, signal);
          case "pick": {
            const vertex = await pick(request, ply, signal);
            if (vertex === undefined) {
              break;
            }
            const before = losses;
            const submission = await session
              .submit(vertex, ply)
              .catch((error: unknown): Submission => ({
                kind: "refused",
                problem: { kind: "fault", message: messageOf(error) },
              }));
            switch (submission.kind) {
              case "accepted":
                await until(
                  () => (confirmed(ply) !== undefined || losses !== before ? true : undefined),
                  signal,
                );
                break;
              case "refused":
                report(submission.problem);
                changed();
                break;
            }
            break;
          }
        }
      }
    };
  }

  return {
    get connection() {
      return link;
    },
    get seats() {
      return isLive(link)
        ? reported
        : reported.map((seat): Seat =>
            seat.kind === "remote" ? { kind: "remote", connected: false } : seat,
          );
    },
    get record() {
      return record;
    },
    get started() {
      return started();
    },
    get notices() {
      return notices;
    },
    dismiss(id) {
      notices = notices.filter((notice) => notice.id !== id);
    },
    firstRecord(signal) {
      return until(() => record, signal);
    },
    source,
    close() {
      return session.close();
    },
  };
}
