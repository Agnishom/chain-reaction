// The review's rater (docs/design/analysis-mode.md, "Analysing a finished game"): it rates each
// move of a finished game against the best move the study of its position found, for the player
// who made it. Rating every move takes one study per position, so it runs in the background, in a
// Web Worker of its own (an instance of analysis.worker.ts, beside the review's analyst, whose
// study of the position shown it never delays), one position at a time: the one selected first,
// if it is not rated yet, then the rest in order (`nextToRate`). Each step of a study updates the
// position's rating, so ratings appear early and firm up as the study deepens; a position is done
// once its study stops (out of time, finished, or exact). Nothing it does changes the game. A
// failure of the worker is shown, and nothing more is rated until the next review.

import type { FromAnalyst, ToAnalyst } from "./analysis-protocol";
import { analysisErrorText } from "./analysis-text";
import { ANALYSIS_MS } from "./analyst.svelte";
import type { Channel, Connect, Crashed } from "./computer.svelte";
import type { DepthResult } from "./engine";
import { messageOf } from "./online.svelte";
import { type Finished, type Judged, judged, nextToRate } from "./review";

/**
 * How long each position is studied for its rating, in milliseconds: as long as the analysis
 * studies a position, so that a rating and the panel's study of the same position usually reach
 * the same depth, where their scores agree (docs/algorithm.md).
 */
export const RATING_MS = ANALYSIS_MS;

/** What is known of the rating of a position's move. */
export type Mark =
  /** Judged by the study's deepest ranking so far, at `steps` steps; `final` once it stopped. */
  | {
      readonly kind: "rated";
      readonly judged: Judged;
      readonly steps: number;
      readonly final: boolean;
    }
  /** It could not be rated. */
  | { readonly kind: "failed"; readonly message: string };

/** Where the rating of a move stands, as the review shows it. */
export type Standing =
  /** Judged, for now or for good. */
  | { readonly kind: "rated"; readonly judged: Judged }
  /** Not yet: it is being rated, or waits its turn. */
  | { readonly kind: "pending" }
  /** It will not be: its rating failed, or the worker did before it was reached. */
  | { readonly kind: "unrated"; readonly message: string };

/**
 * Where the rating of a move stands, from its `mark` and the worker's `failure`, if any: a move
 * the worker failed before rating is never rated, not pending (nothing more is rated after a
 * failure of the worker).
 */
export function standingOf(mark: Mark | undefined, failure: string | undefined): Standing {
  if (mark?.kind === "rated") {
    return { kind: "rated", judged: mark.judged };
  }
  if (mark?.kind === "failed") {
    return { kind: "unrated", message: mark.message };
  }
  return failure === undefined
    ? { kind: "pending" }
    : { kind: "unrated", message: "It was not rated." };
}

/** What the rater needs. */
export interface RaterOptions {
  /** Starts the worker; called at the first position rated, and again for a new review. */
  readonly connect: Connect<ToAnalyst, FromAnalyst>;
  /** How long each position is studied, in milliseconds; `RATING_MS` by default. */
  readonly budgetMs?: number;
}

/** Whether a position's rating is settled: its study stopped, or it failed. */
function settled(mark: Mark | undefined): boolean {
  return mark !== undefined && (mark.kind === "failed" || mark.final);
}

/** The rater, asking a worker that `options.connect` starts. */
export function createRater(options: RaterOptions) {
  const { connect } = options;
  const budgetMs = options.budgetMs ?? RATING_MS;

  /** The game rated, if any. */
  let game: Finished | undefined;
  /** What is known of each move's rating, by position. */
  let marks = $state.raw<readonly (Mark | undefined)[]>([]);
  /** Why the worker failed, if it did in this review. */
  let failure = $state.raw<string | undefined>();
  /** The position selected in the review, rated first if it is not yet. */
  let selected = 0;
  /** The position being studied, and the number of its study, if any. */
  let current: { readonly index: number; readonly id: number } | undefined;
  let numbered = 0;
  /** The channel to the worker, once started, until it fails or the review ends. */
  let channel: Channel<ToAnalyst> | undefined;

  /** Stops the worker, if any; nothing more is heard from it. */
  function release(): void {
    channel?.close();
    channel = undefined;
    current = undefined;
  }

  /** Records `mark` for position `index`. */
  function mark(index: number, value: Mark): void {
    marks = marks.map((known, at) => (at === index ? value : known));
  }

  /** Gives up the worker after it failed with `message`. */
  function giveUp(message: string): void {
    release();
    failure = message;
  }

  /** Ends the study of the position in flight, its rating as it is, and rates the next. */
  function settle(index: number): void {
    const known = marks[index];
    mark(
      index,
      known?.kind === "rated"
        ? { ...known, final: true }
        : (known ?? { kind: "failed", message: "It took too long to rate this move." }),
    );
    current = undefined;
    pump();
  }

  /** Records a step of the study of position `index`. */
  function deepened(index: number, result: DepthResult): void {
    switch (result.kind) {
      case "deepened": {
        const played = game?.moves[index];
        const verdict = played === undefined ? undefined : judged(result.ranking, played);
        if (verdict === undefined) {
          // Cannot happen: a ranking lists every legal move, the one played among them.
          mark(index, { kind: "failed", message: "The move played was not among those studied." });
          current = undefined;
          pump();
          return;
        }
        mark(index, { kind: "rated", judged: verdict, steps: result.steps, final: false });
        if (result.exact) {
          // The worker stops deepening after an exact step, and says nothing more.
          settle(index);
        }
        return;
      }
      case "outOfTime":
      case "finished":
        settle(index);
        return;
      case "rejected":
        mark(index, {
          kind: "failed",
          message: `It could not be rated: ${analysisErrorText(result.error)}`,
        });
        current = undefined;
        pump();
        return;
    }
  }

  /** Handles what the worker of `from` says, unless that worker was given up. */
  function hear(from: Channel<ToAnalyst>, heard: FromAnalyst | Crashed): void {
    if (from !== channel) {
      return;
    }
    if (heard.kind === "crashed") {
      giveUp(heard.message);
      return;
    }
    const flight = current;
    if (heard.id !== flight?.id) {
      return;
    }
    switch (heard.kind) {
      case "depth":
        deepened(flight.index, heard.result);
        return;
      case "expanded":
        // The rater asks for no expansion.
        return;
      case "failed":
        giveUp(heard.message);
        return;
    }
  }

  /** Sends the worker `message`, started if need be; a failure to is the worker's failure. */
  function send(message: ToAnalyst): void {
    try {
      if (channel === undefined) {
        const opened = connect((heard) => {
          hear(opened, heard);
        });
        channel = opened;
      }
      channel.send(message);
    } catch (error: unknown) {
      giveUp(messageOf(error));
    }
  }

  /** Starts the study of the next position to rate, unless one is in flight or the worker failed. */
  function pump(): void {
    const rated = game;
    if (current !== undefined || failure !== undefined || rated === undefined) {
      return;
    }
    const index = nextToRate(marks.map(settled), selected);
    const viewer = index === undefined ? undefined : rated.movers[index];
    if (index === undefined || viewer === undefined) {
      return;
    }
    numbered += 1;
    current = { index, id: numbered };
    send({
      kind: "study",
      id: numbered,
      request: { setup: rated.setup, history: rated.moves.slice(0, index), viewer },
      budgetMs,
    });
  }

  /** Stops rating: the worker stops, and nothing is known until the next review. */
  function stop(): void {
    release();
    game = undefined;
    marks = [];
    failure = undefined;
    selected = 0;
  }

  return {
    /** What is known of each move's rating, by position (the board before the move). */
    get marks(): readonly (Mark | undefined)[] {
      return marks;
    },

    /** How many moves are rated for good. */
    get done(): number {
      return marks.filter(settled).length;
    },

    /** Why the worker failed, if it did in this review. */
    get failure(): string | undefined {
      return failure;
    },

    /** Starts rating the moves of `finished`, from the first, ending any review before. */
    start(finished: Finished): void {
      stop();
      game = finished;
      marks = finished.moves.map(() => undefined);
      pump();
    },

    /**
     * Says which position is selected in the review: it is rated next, if it is not yet, once the
     * study in flight (if any) stops.
     */
    select(index: number): void {
      selected = index;
      pump();
    },

    stop,
  };
}

/** The rater. */
export type Rater = ReturnType<typeof createRater>;
