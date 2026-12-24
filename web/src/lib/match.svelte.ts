// A match: a game in progress, its seats, and the animation of its moves. It asks the seat of the
// player to move for a move, plays it through the engine, then plays back what the move did,
// wave by wave. A move that never ends goes on behind the game-over banner: its reaction, wave
// after wave from the engine's cursor, until it is stopped (docs/design/endless-animation.md).
// It holds no game logic: whose turn it is, and when the game is over, come from the engine's
// status.

import type {
  End,
  GameHandle,
  GameView,
  MoveReport,
  Player,
  RestartResult,
  Setup,
  Vertex,
} from "./engine";
import { type Frame, restingFrame } from "./frame";
import type { MoveSource } from "./moves.svelte";
import { type Motion, reactionStep, timeline } from "./timeline";

/** What a match is doing. */
export type Phase =
  /** Waiting for `player`'s seat to choose one of `legal`. */
  | { readonly kind: "awaiting"; readonly player: Player; readonly legal: readonly Vertex[] }
  /** Showing what a move did (just played, or replayed). */
  | { readonly kind: "animating"; readonly report: MoveReport }
  /** The game is over: why, and who won. */
  | { readonly kind: "over"; readonly end: End };

/** The winner of a game that ended so, if anyone won. */
export function winnerOf(end: End): Player | undefined {
  switch (end.kind) {
    case "endless":
    case "eliminated":
    case "oneOwner":
      return end.winner;
    case "noOneCanPlace":
    case "horizon":
      switch (end.outcome.kind) {
        case "won":
          return end.outcome.player;
        case "drawn":
          return undefined;
      }
  }
}

/** Waits `ms` milliseconds, or until `signal` is aborted, whichever comes first. */
export type Sleep = (ms: number, signal: AbortSignal) => Promise<void>;

/** A `Sleep` on the browser's clock. */
export const sleep: Sleep = (ms, signal) =>
  new Promise((resolve) => {
    if (signal.aborted) {
      resolve();
      return;
    }
    const done = (): void => {
      clearTimeout(timer);
      signal.removeEventListener("abort", done);
      resolve();
    };
    const timer = setTimeout(done, ms);
    signal.addEventListener("abort", done, { once: true });
  });

/** Waits until the page is shown, or until `signal` is aborted: at once if either holds. */
export type Shown = (signal: AbortSignal) => Promise<void>;

/** A `Shown` on the browser's document: it is shown when it is not hidden. */
export const pageShown: Shown = (signal) =>
  new Promise((resolve) => {
    if (signal.aborted || !document.hidden) {
      resolve();
      return;
    }
    const done = (): void => {
      document.removeEventListener("visibilitychange", change);
      signal.removeEventListener("abort", done);
      resolve();
    };
    const change = (): void => {
      if (!document.hidden) {
        done();
      }
    };
    document.addEventListener("visibilitychange", change);
    signal.addEventListener("abort", done, { once: true });
  });

/** What a match needs. */
export interface MatchOptions {
  /** The game, already started. */
  readonly game: GameHandle;
  /** Where each player's moves come from. */
  readonly seat: (player: Player) => MoveSource;
  /** Whether to animate with reduced motion; asked at each move, and at each wave of a reaction. */
  readonly motion: () => Motion;
  /** The clock; `sleep` by default. */
  readonly sleep?: Sleep;
  /** Whether the page is shown, which a reaction waits for; `pageShown` by default. */
  readonly shown?: Shown;
}

/** The phase that the status of `view` calls for, outside an animation. */
function restingPhase(view: GameView): Phase {
  const { status } = view;
  switch (status.kind) {
    case "toMove":
      return { kind: "awaiting", player: status.player, legal: status.legal };
    case "over":
      return { kind: "over", end: status.end };
  }
}

/** A match on `options.game`. Nothing happens until `start` is called. */
export function createMatch(options: MatchOptions) {
  const { game, seat, motion } = options;
  const wait = options.sleep ?? sleep;
  const shown = options.shown ?? pageShown;

  let setup = $state.raw(game.setup());
  const initial = game.view();
  let view = $state.raw(initial);
  let frame = $state.raw<Frame>(restingFrame(initial));
  let phase = $state.raw<Phase>(restingPhase(initial));
  let last = $state.raw<MoveReport | undefined>();
  /** The moves made in the game in progress, in order: the game is `setup` after them. */
  let history = $state.raw<readonly Vertex[]>([]);
  /** The player who made each move of `history`, as the engine reported it. */
  let movers = $state.raw<readonly Player[]>([]);

  /** Aborted when the game in progress is abandoned. */
  let abandon = new AbortController();
  /** Aborted to skip the animation in progress, the reaction after it included. */
  let skipping: AbortController | undefined;
  /** Whether the reaction of a move that never ends is being shown, behind the banner. */
  let reacting = $state.raw(false);
  /** The animation in progress, or the last one, the reaction after it included. */
  let playback: Promise<void> = Promise.resolve();
  /** The loop of turns of the game in progress. */
  let loop: Promise<void> = Promise.resolve();

  /**
   * Plays back what `report` did, up to the board it rests on, unless the game is abandoned
   * (`signal`) or the animation is stopped (`stop`).
   */
  async function animate(
    report: MoveReport,
    signal: AbortSignal,
    stop: AbortSignal,
  ): Promise<void> {
    const { steps, final } = timeline(report, motion());
    phase = { kind: "animating", report };
    for (const step of steps) {
      if (stop.aborted) {
        break;
      }
      frame = step.frame;
      await wait(step.duration, stop);
    }
    if (!signal.aborted) {
      frame = final;
      phase = restingPhase(view);
    }
  }

  /**
   * Shows the reaction after `report`, if its move never ends: waves from a fresh cursor, one at
   * a time and only while the page is shown, until `stop` is aborted or motion is no longer full
   * (asked before each wave, since the reaction has no end). Each wave is computed when it is
   * shown, so memory stays constant. Then `skip`, the animation's own, is done with.
   */
  async function react(
    report: MoveReport,
    stop: AbortSignal,
    skip: AbortController,
  ): Promise<void> {
    /** Whether the next wave is to be shown. */
    const going = (): boolean => !stop.aborted && motion() === "full";
    const cursor = going() && report.settling.kind === "endless" ? game.reaction() : undefined;
    if (cursor !== undefined) {
      reacting = true;
      try {
        // A loop, not a recursion: an endless chain of promises would grow without bound.
        for (;;) {
          await shown(stop);
          const wave = going() ? cursor.next() : undefined;
          if (wave === undefined) {
            break;
          }
          const step = reactionStep(wave, report.vertex);
          frame = step.frame;
          await wait(step.duration, stop);
        }
      } finally {
        cursor.free();
      }
    }
    if (skipping === skip) {
      skipping = undefined;
      reacting = false;
    }
  }

  /**
   * Starts playing back `report`, unless the game is abandoned (`signal`); settles once the
   * board rests, while the reaction after it, if any, goes on as part of the playback.
   */
  function show(report: MoveReport, signal: AbortSignal): Promise<void> {
    const skip = new AbortController();
    skipping = skip;
    reacting = false;
    const stop = AbortSignal.any([signal, skip.signal]);
    const rested = animate(report, signal, stop);
    playback = rested.then(() => react(report, stop, skip));
    return rested;
  }

  /** Plays the game's turns until it is over or abandoned (`signal`). */
  async function turns(signal: AbortSignal): Promise<void> {
    // A function, so that the type checker does not take the flag to be constant across awaits.
    const abandoned = (): boolean => signal.aborted;
    const { status } = view;
    switch (status.kind) {
      case "over":
        phase = restingPhase(view);
        return;
      case "toMove": {
        const { player, legal } = status;
        phase = { kind: "awaiting", player, legal };
        const vertex = await seat(player)({ setup, history, view, player, legal }, signal).catch(
          (error: unknown) => {
            if (signal.aborted) {
              return undefined;
            }
            throw error;
          },
        );
        if (vertex === undefined || abandoned()) {
          return;
        }
        // A replay in progress gives way to the move.
        skipping?.abort();
        await playback;
        if (abandoned()) {
          return;
        }
        const result = game.play(vertex);
        switch (result.kind) {
          case "rejected":
            // The seat is asked again.
            break;
          case "played":
            history = [...history, vertex];
            movers = [...movers, result.report.mover];
            view = result.report.view;
            last = result.report;
            await show(result.report, signal);
            break;
        }
        return abandoned() ? undefined : turns(signal);
      }
    }
  }

  return {
    /** The setup of the game in progress. */
    get setup(): Setup {
      return setup;
    },
    /** The state of the game, as the engine reports it. */
    get view(): GameView {
      return view;
    },
    /** The board as currently shown, which lags behind `view` during an animation. */
    get frame(): Frame {
      return frame;
    },
    get phase(): Phase {
      return phase;
    },
    /** Whether the reaction of a move that never ends goes on, behind the banner. */
    get reacting(): boolean {
      return reacting;
    },
    /** What the last move did, if a move was made. */
    get last(): MoveReport | undefined {
      return last;
    },
    /** The moves made in the game in progress, in order: the game is its setup after them. */
    get history(): readonly Vertex[] {
      return history;
    },
    /** The player who made each move of `history`, as the engine reported it. */
    get movers(): readonly Player[] {
      return movers;
    },
    /** Settles when the game in progress is over or abandoned. */
    get done(): Promise<void> {
      return loop;
    },

    /** Starts playing the game's turns. */
    start(): void {
      loop = turns(abandon.signal);
    },

    /**
     * Abandons the game in progress and starts a new one with `setup` (by default the same), if
     * the engine accepts it; otherwise the game in progress goes on. The new game begins with
     * `moves` already made, shown at once, without animation (a game joined over
     * the network); it stops short at a move the engine rejects, which its seat is then asked
     * for.
     */
    newGame(next: Setup = setup, moves: readonly Vertex[] = []): RestartResult {
      const result = game.restart(next);
      switch (result.kind) {
        case "started": {
          abandon.abort();
          abandon = new AbortController();
          setup = game.setup();
          let report: MoveReport | undefined;
          const made: Vertex[] = [];
          const by: Player[] = [];
          for (const vertex of moves) {
            const played = game.play(vertex);
            if (played.kind === "rejected") {
              break;
            }
            made.push(vertex);
            by.push(played.report.mover);
            report = played.report;
          }
          history = made;
          movers = by;
          view = report?.view ?? result.view;
          last = report;
          frame = restingFrame(view);
          phase = restingPhase(view);
          loop = turns(abandon.signal);
          break;
        }
        case "rejected":
          break;
      }
      return result;
    },

    /**
     * Plays back the last move again, unless an animation is in progress; a reaction in progress
     * gives way to it, and starts again afresh after it.
     */
    replay(): void {
      if (last !== undefined && phase.kind !== "animating") {
        skipping?.abort();
        void show(last, abandon.signal);
      }
    },

    /**
     * Skips to the end of the animation in progress, where a move that never ends stops; a
     * reaction in progress stops on the board it shows.
     */
    skip(): void {
      skipping?.abort();
    },
  };
}

/** A match. */
export type Match = ReturnType<typeof createMatch>;
