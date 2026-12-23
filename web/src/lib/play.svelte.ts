// How this device plays: hot-seat, or online as the host or a guest of a game. It decides where
// each seat's moves come from (the board, or the session), and starts the match's games: a fresh
// one when a game is opened or left, and the host's game, replayed without animation, when a
// guest joins. See docs/design/online.md.

import type { JoinError, OpenError, Player, SeatChoice, Setup, Vertex } from "./engine";
import { joinFragment } from "./link";
import type { LocalSeat, MoveSource } from "./moves.svelte";
import type { Hosted, Joined, Network } from "./network";
import { type Online, createOnline, messageOf } from "./online.svelte";

/** What this device is doing. */
export type Mode =
  /** Every player is at this device. */
  | { readonly kind: "hotSeat" }
  /** A game is being opened for guests. */
  | { readonly kind: "opening" }
  /** This device hosts a game, which guests join with `link`. */
  | { readonly kind: "hosting"; readonly online: Online; readonly link: string }
  /** A game is being joined with `ticket`. */
  | { readonly kind: "joining"; readonly ticket: string }
  /** This device is a guest of the game of `ticket`. */
  | { readonly kind: "guest"; readonly online: Online; readonly ticket: string }
  /** A game could not be opened or joined. */
  | { readonly kind: "failed"; readonly failure: Failure };

/** A failure of the bindings themselves, with their message. */
export interface Fault {
  readonly kind: "fault";
  readonly message: string;
}

/** Why a game could not be opened: the reason the bindings gave, or their fault. */
export type OpenFailure = OpenError | Fault;

/** Why a game could not be joined: the reason the bindings gave, or their fault. */
export type JoinFailure = JoinError | Fault;

/** Why a game could not be opened or joined. */
export type Failure =
  | { readonly kind: "open"; readonly error: OpenFailure }
  | { readonly kind: "join"; readonly error: JoinFailure; readonly ticket: string };

/** What a rejected promise of the bindings says. */
function faultOf(error: unknown): Fault {
  return { kind: "fault", message: messageOf(error) };
}

/**
 * Closes a session that this device has left. A failure has nowhere to be shown, since the
 * game is no longer on screen, and leaving has happened either way; so it is dropped.
 */
function closeLeft(session: { close(): Promise<void> } | undefined): void {
  session?.close().catch(() => undefined);
}

/** What play needs. */
export interface PlayOptions {
  /** The players at this device. */
  readonly local: LocalSeat;
  /** How games are opened and joined. */
  readonly network: Network;
  /** The setup of the game in progress. */
  readonly setup: () => Setup;
  /** Starts a game with `setup`, with the moves of `history` already made. */
  readonly restart: (setup: Setup, history: readonly Vertex[]) => void;
  /** The link that joins with `ticket`. */
  readonly link: (ticket: string) => string;
}

/** The ticket of the game a guest is joining, or failed to join, in `mode`. */
function ticketOf(mode: Mode): string | undefined {
  switch (mode.kind) {
    case "joining":
    case "guest":
      return mode.ticket;
    case "failed":
      return mode.failure.kind === "join" ? mode.failure.ticket : undefined;
    case "hotSeat":
    case "opening":
    case "hosting":
      return undefined;
  }
}

/** The seat choices a lobby starts with: the first player here, the others open. */
export function defaultChoices(players: number): SeatChoice[] {
  return Array.from({ length: players }, (_, player) => ({
    kind: player === 0 ? "here" : "open",
  }));
}

/** Play at this device, in hot-seat mode until a game is opened or joined. */
export function createPlay(options: PlayOptions) {
  const { local, network, setup, restart, link } = options;
  let mode = $state.raw<Mode>({ kind: "hotSeat" });
  /** Aborted when this device leaves the game in progress, or the attempt to reach one. */
  let leaving = new AbortController();

  /** The online game in progress, if any. */
  function online(): Online | undefined {
    switch (mode.kind) {
      case "hosting":
      case "guest":
        return mode.online;
      case "hotSeat":
      case "opening":
      case "joining":
      case "failed":
        return undefined;
    }
  }

  /** Begins an attempt to reach a game: what it is abandoned by. */
  function attempt(next: Mode): AbortSignal {
    closeLeft(online());
    leaving.abort();
    leaving = new AbortController();
    mode = next;
    return leaving.signal;
  }

  return {
    get mode(): Mode {
      return mode;
    },
    /** The online game in progress, if any. */
    get online(): Online | undefined {
      return online();
    },
    /** The URL fragment that brings this device back to its game: a guest's join link. */
    get fragment(): string {
      const ticket = ticketOf(mode);
      return ticket === undefined ? "" : joinFragment(ticket);
    },

    /** Where `player`'s moves come from. */
    source(player: Player): MoveSource {
      return online()?.source(player) ?? local.source;
    },

    /** Opens a game of the setup in progress for guests, with the seats as chosen. */
    async host(seats: readonly SeatChoice[]): Promise<void> {
      const signal = attempt({ kind: "opening" });
      const lobby = { setup: setup(), seats: [...seats] };
      const hosted = await network
        .host(lobby)
        .catch((error: unknown): Hosted => ({ kind: "failed", error: faultOf(error) }));
      if (signal.aborted) {
        if (hosted.kind === "opened") {
          closeLeft(hosted.session);
        }
        return;
      }
      switch (hosted.kind) {
        case "opened": {
          const game = createOnline(hosted.session, local, { kind: "hosting" });
          mode = { kind: "hosting", online: game, link: link(hosted.ticket) };
          restart(lobby.setup, []);
          break;
        }
        case "failed":
          mode = { kind: "failed", failure: { kind: "open", error: hosted.error } };
          break;
      }
    },

    /** Joins the game of `ticket`; once the host reports it, plays it from where it is. */
    async join(ticket: string): Promise<void> {
      const signal = attempt({ kind: "joining", ticket });
      const joined = await network
        .join(ticket)
        .catch((error: unknown): Joined => ({ kind: "failed", error: faultOf(error) }));
      if (signal.aborted) {
        if (joined.kind === "joined") {
          closeLeft(joined.session);
        }
        return;
      }
      switch (joined.kind) {
        case "joined": {
          const game = createOnline(joined.session, local, { kind: "connecting" });
          mode = { kind: "guest", online: game, ticket };
          const record = await game.firstRecord(signal).catch(() => undefined);
          if (record !== undefined) {
            restart(record.setup, record.moves);
          }
          break;
        }
        case "failed":
          mode = { kind: "failed", failure: { kind: "join", error: joined.error, ticket } };
          break;
      }
    },

    /** Leaves the online game, if any, for a fresh hot-seat game of the same setup. */
    leave(): void {
      attempt({ kind: "hotSeat" });
      restart(setup(), []);
    },

    /**
     * Goes back to hot-seat play, leaving the online game or the attempt to reach one, if any,
     * and keeping the game on the board. For a new hot-seat game after a game failed to open.
     */
    hotSeat(): void {
      attempt({ kind: "hotSeat" });
    },

    /** Leaves the online game, if any, as the page goes away: its peers are told at once. */
    close(): void {
      closeLeft(online());
    },
  };
}

/** Play at this device. */
export type Play = ReturnType<typeof createPlay>;
