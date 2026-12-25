// How this device plays: not yet (the start screen), hot-seat, against the computer (with or
// without the analysis panel), or online as the host or a guest of a game, one player per device.
// It decides where each seat's moves come from (the board, the computer, or the session), and
// starts the match's games: a fresh one when hot-seat play or a game against the computer begins
// or a game is opened, the host's game, replayed without animation, when a guest joins, a game
// against the computer rebuilt from the moves left when moves are taken back (`rewind`), and the
// saved game, replayed without animation, when it is opened again (`reopen`). See
// docs/design/online.md, docs/design/play-vs-computer.md, docs/design/analysis-mode.md and
// docs/design/mobile-pwa.md.

import type { Player, RestartResult, Setup, Vertex } from "./engine";
import { joinFragment } from "./link";
import type { LocalSeat, MoveSource } from "./moves.svelte";
import type { JoinError, OpenError, QrMatrix, SeatChoice } from "./net";
import type { Hosted, Joined, Network } from "./network";
import { type Online, type Seat, createOnline, messageOf } from "./online.svelte";
import type { Finished } from "./review";
import { type YouPlay, seatOf } from "./you-play";

/**
 * How a game against the computer is shown: the game alone, or with the analysis panel beside it,
 * the game tree of the position the player is to move in.
 */
export type Display = "game" | "analysis";

/**
 * Which game a local game is, drawn afresh when it starts: kept when it is saved and opened again,
 * and when its moves are taken back, so that tabs can tell whether they play the same game.
 */
export type GameId = string;

/** What this device is doing. */
export type Mode =
  /** The start screen: the mode is yet to be chosen. */
  | { readonly kind: "start" }
  /** Every player is at this device, in the game `game`. */
  | { readonly kind: "hotSeat"; readonly game: GameId }
  /**
   * The player `you` is at this device, and the computer plays every other, in the game `game`,
   * with the seeds of its moves derived from the game's `seed`; with `display` "analysis", the
   * game tree is shown beside the board (docs/design/analysis-mode.md).
   */
  | {
      readonly kind: "computer";
      readonly game: GameId;
      readonly seed: number;
      readonly you: Player;
      readonly display: Display;
    }
  /** A game is being opened for guests. */
  | { readonly kind: "opening" }
  /**
   * This device hosts a game, which guests join with `link`, also shown as the QR code `qr` if it
   * fits in one.
   */
  | {
      readonly kind: "hosting";
      readonly online: Online;
      readonly link: string;
      readonly qr: QrMatrix | undefined;
    }
  /** A game is being joined with `ticket`. */
  | { readonly kind: "joining"; readonly ticket: string }
  /** This device is a guest of the game of `ticket`. */
  | { readonly kind: "guest"; readonly online: Online; readonly ticket: string }
  /** A game could not be opened or joined. */
  | { readonly kind: "failed"; readonly failure: Failure }
  /**
   * A finished game, reviewed at this device (docs/design/analysis-mode.md, "Analysing a finished
   * game"): `you`, the player here if one seat was this device's, takes the chart's side; `back`
   * is the mode the review was opened from, to go back to, in hot-seat play and against the
   * computer (an online game was left when its review opened).
   */
  | {
      readonly kind: "review";
      readonly game: Finished;
      readonly you: Player | undefined;
      readonly back: LocalMode | undefined;
    };

/** A game whose players are all at this device: hot-seat, or against the computer. */
export type LocalMode = Extract<Mode, { kind: "hotSeat" | "computer" }>;

/** A failure of the bindings themselves, with their message. */
export interface Fault {
  readonly kind: "fault";
  readonly message: string;
}

/**
 * The module of online play could not be loaded: the page is offline, or the site was deployed
 * again since the page was loaded, and the file it names is gone (see network.ts).
 */
export interface NotLoaded {
  readonly kind: "notLoaded";
}

/** Why a game could not be opened: the module was not loaded, the bindings' reason, or their fault. */
export type OpenFailure = OpenError | Fault | NotLoaded;

/** Why a game could not be joined: the module was not loaded, the bindings' reason, or their fault. */
export type JoinFailure = JoinError | Fault | NotLoaded;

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

/** The computer, as play uses it. */
export interface ComputerPlayer {
  /** Its moves in a game of seed `seed`. */
  source(seed: number): MoveSource;
  /** Leaves the game in progress: the computer stops thinking, and forgets why it could not move. */
  stop(): void;
  /**
   * Abandons the move it is thinking of, if any, as moves are taken back: its search stops, and
   * it forgets why it could not move.
   */
  cancel(): void;
}

/** What play needs. */
export interface PlayOptions {
  /** The players at this device. */
  readonly local: LocalSeat;
  /** How games are opened and joined. */
  readonly network: Network;
  /**
   * Starts a game with `setup`, with the moves of `history` already made, if the engine accepts
   * the setup; otherwise the game in progress goes on.
   */
  readonly restart: (setup: Setup, history: readonly Vertex[]) => RestartResult["kind"];
  /** The link that joins with `ticket`. */
  readonly link: (ticket: string) => string;
  /** The computer, which plays every seat but the player's in a game against it. */
  readonly computer: ComputerPlayer;
  /** A fresh seed for a game against the computer. */
  readonly drawSeed: () => number;
  /** A fresh id for a local game. */
  readonly drawGameId: () => GameId;
}

/** The ticket of the game a guest is joining, or failed to join, in `mode`. */
function ticketOf(mode: Mode): string | undefined {
  switch (mode.kind) {
    case "joining":
    case "guest":
      return mode.ticket;
    case "failed":
      return mode.failure.kind === "join" ? mode.failure.ticket : undefined;
    case "start":
    case "hotSeat":
    case "computer":
    case "opening":
    case "hosting":
    case "review":
      return undefined;
  }
}

/** What the page shows: the start screen, or the game. */
export type Screen = "start" | "game";

/**
 * What the page shows in `mode`. The start screen stays while a game is being opened, and
 * shows why it could not be; a game being joined (from a link, which skips the start screen) is
 * shown as a game.
 */
export function screenOf(mode: Mode): Screen {
  switch (mode.kind) {
    case "start":
    case "opening":
      return "start";
    case "failed":
      return mode.failure.kind === "open" ? "start" : "game";
    case "hotSeat":
    case "computer":
    case "hosting":
    case "joining":
    case "guest":
    case "review":
      return "game";
  }
}

/**
 * Whether reloading the page in `mode` loses nothing: only on the start screen, idle (a game being
 * opened is not, though the start screen shows it). Guards the update of the page to a new build
 * (update.svelte.ts).
 */
export function reloadSafe(mode: Mode): boolean {
  switch (mode.kind) {
    case "start":
      return true;
    case "failed":
      return mode.failure.kind === "open";
    case "opening":
    case "hotSeat":
    case "computer":
    case "hosting":
    case "joining":
    case "guest":
    case "review":
      return false;
  }
}

/**
 * The seats of a game opened online: one player per device, so the host's is `you` and the rest
 * are open, for guests to take in the order they join.
 */
export function hostChoices(players: number, you: Player): SeatChoice[] {
  return Array.from({ length: players }, (_, player) => ({
    kind: player === you ? "here" : "open",
  }));
}

/** Who plays a seat, as the scoreboard shows it: a seat of an online game, or the computer. */
export type ShownSeat = Seat | { readonly kind: "computer" };

/** The seats of a game against the computer: `you` here, the computer in every other. */
export function computerSeats(players: number, you: Player): ShownSeat[] {
  return Array.from({ length: players }, (_, player) => ({
    kind: player === you ? "here" : "computer",
  }));
}

/** Play at this device, on the start screen until a mode is chosen or a game is joined. */
export function createPlay(options: PlayOptions) {
  const { local, network, restart, link, computer, drawSeed, drawGameId } = options;
  let mode = $state.raw<Mode>({ kind: "start" });
  /** Aborted when this device leaves the game in progress, or the attempt to reach one. */
  let leaving = new AbortController();

  /** The online game in progress, if any. */
  function online(): Online | undefined {
    switch (mode.kind) {
      case "hosting":
      case "guest":
        return mode.online;
      case "start":
      case "hotSeat":
      case "computer":
      case "opening":
      case "joining":
      case "failed":
      case "review":
        return undefined;
    }
  }

  /**
   * Begins an attempt to reach a game, leaving the game in progress (online, or against the
   * computer): what the attempt is abandoned by.
   */
  function attempt(next: Mode): AbortSignal {
    closeLeft(online());
    computer.stop();
    leaving.abort();
    leaving = new AbortController();
    mode = next;
    return leaving.signal;
  }

  /**
   * Enters the local mode `next` with a game of `setup` and `history`; back to the start screen
   * if the engine rejects the setup, so that no mode is left over a game it did not start.
   * Whether the game started.
   */
  function enter(next: LocalMode, setup: Setup, history: readonly Vertex[]): boolean {
    attempt(next);
    switch (restart(setup, history)) {
      case "started":
        return true;
      case "rejected":
        mode = { kind: "start" };
        return false;
    }
  }

  /** Joins the game of `ticket`; once the host reports it, plays it from where it is. */
  async function join(ticket: string): Promise<void> {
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

    /**
     * Who plays each of a game's `players` seats, where the scoreboard marks them: online, and
     * against the computer.
     */
    seats(players: number): readonly ShownSeat[] | undefined {
      switch (mode.kind) {
        case "hosting":
        case "guest":
          return mode.online.seats;
        case "computer":
          return computerSeats(players, mode.you);
        case "start":
        case "hotSeat":
        case "opening":
        case "joining":
        case "failed":
        case "review":
          return undefined;
      }
    },

    /** Where `player`'s moves come from. */
    source(player: Player): MoveSource {
      switch (mode.kind) {
        case "hosting":
        case "guest":
          return mode.online.source(player);
        case "computer":
          return player === mode.you ? local.source : computer.source(mode.seed);
        case "start":
        case "hotSeat":
        case "opening":
        case "joining":
        case "failed":
        case "review":
          return local.source;
      }
    },

    /**
     * Starts a hot-seat game of `setup`, leaving the online game or the attempt, if any. Also how
     * a hot-seat game is played again: each game is a game of its own.
     */
    playHere(setup: Setup): void {
      enter({ kind: "hotSeat", game: drawGameId() }, setup, []);
    },

    /**
     * Starts a game of `setup` against the computer, with a fresh seed and the player in the seat
     * `youPlay` chooses (a random one is drawn afresh, after the seed, from `drawSeed`), shown as
     * `display` says (the game alone by default), leaving the game in progress (online or not) or
     * the attempt, if any. Also how a game against the computer is played again.
     */
    againstComputer(setup: Setup, youPlay: YouPlay, display: Display = "game"): void {
      const seed = drawSeed();
      const you = seatOf(youPlay, setup.players, drawSeed);
      enter({ kind: "computer", game: drawGameId(), seed, you, display }, setup, []);
    },

    /**
     * Opens a saved game again (saved-game.ts): its mode, its id and seed with it, and the game of
     * `setup` with `moves` already made, shown at once, without animation; the computer then moves
     * if it is its turn. Leaves the game in progress, as any change of mode does. Whether the game
     * opened: if the engine rejects the setup, the start screen.
     */
    reopen(saved: LocalMode, setup: Setup, moves: readonly Vertex[]): boolean {
      return enter(saved, setup, moves);
    },

    /**
     * Opens a game of `setup` for guests, with the seat `youPlay` chooses here (a random one is
     * drawn from `drawSeed`) and the others open.
     */
    async host(setup: Setup, youPlay: YouPlay): Promise<void> {
      const signal = attempt({ kind: "opening" });
      const you = seatOf(youPlay, setup.players, drawSeed);
      const lobby = { setup, seats: hostChoices(setup.players, you) };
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
          const shown = link(hosted.ticket);
          mode = { kind: "hosting", online: game, link: shown, qr: hosted.qr(shown) };
          restart(lobby.setup, []);
          break;
        }
        case "failed":
          mode = { kind: "failed", failure: { kind: "open", error: hosted.error } };
          break;
      }
    },

    join,

    /**
     * Takes moves back in a game against the computer (docs/design/analysis-mode.md, the Undo
     * bullet): the computer's search, if it is thinking, is cancelled, and the game of `setup` is
     * rebuilt by replaying `history`, the moves left, through the engine. The mode stays, its
     * seed with it. Outside a game against the computer, nothing happens.
     */
    rewind(setup: Setup, history: readonly Vertex[]): void {
      if (mode.kind !== "computer") {
        return;
      }
      computer.cancel();
      restart(setup, history);
    },

    /**
     * Opens the review of `finished`, the game just over (docs/design/analysis-mode.md,
     * "Analysing a finished game"), with `you` the player here, if one seat was this device's.
     * The game in progress is left as any change of mode leaves it: an online session is closed,
     * so that nothing more is sent, and the computer stops. From hot-seat play or a game against
     * the computer, the review can go back to the game (`leaveReview`); the match keeps it.
     */
    review(finished: Finished, you: Player | undefined): void {
      const left = mode;
      const back = left.kind === "hotSeat" || left.kind === "computer" ? left : undefined;
      attempt({ kind: "review", game: finished, you, back });
    },

    /**
     * Leaves the review: back to the game it was opened from, over as it was, in hot-seat play
     * and against the computer; to the start screen otherwise.
     */
    leaveReview(): void {
      if (mode.kind === "review") {
        mode = mode.back ?? { kind: "start" };
      }
    },

    /**
     * Goes back to the start screen, leaving the online game, the computer's (whose worker
     * stops) or the attempt to reach one, if any. The game in progress is abandoned when the next
     * one starts.
     */
    home(): void {
      attempt({ kind: "start" });
    },

    /**
     * Leaves the online game and abandons the attempt to reach one, if any, as the page goes
     * away: its peers are told at once. The mode stays, so that the page's address still brings
     * a guest back to its game; a page that is shown again calls `resume`. A game against the
     * computer is not left: a page that is unloaded takes the computer's worker with it, and one
     * kept in the back/forward cache is frozen with it, to go on when shown again.
     */
    close(): void {
      closeLeft(online());
      leaving.abort();
      leaving = new AbortController();
    },

    /**
     * Comes back to the page after `close`, when it is shown again (from the back/forward
     * cache): a guest joins its game again, and a game hosted here, which guests can no longer
     * reach, is left for the start screen.
     */
    resume(): void {
      switch (mode.kind) {
        case "start":
        case "hotSeat":
        case "computer":
        case "failed":
        case "review":
          break;
        case "opening":
        case "hosting":
          attempt({ kind: "start" });
          break;
        case "joining":
        case "guest":
          void join(mode.ticket);
          break;
      }
    },
  };
}

/** Play at this device. */
export type Play = ReturnType<typeof createPlay>;
