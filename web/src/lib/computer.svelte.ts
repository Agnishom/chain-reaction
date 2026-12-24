// The computer as a move source: it sends each request to the Web Worker in which the engine
// searches (computer.worker.ts), and answers with the vertex the worker chose. The match plays
// that vertex through the page's engine like any other. A failure of the worker, or an answer
// that is not one of the legal moves, is shown as the computer's fault, never ignored. Each game
// against the computer has its own worker, started at its first move and stopped when the game is
// left. See docs/design/play-vs-computer.md.

import type { FromComputer, ToComputer } from "./computer-protocol";
import type { ComputerError, ComputerRequest, ComputerResult, Vertex } from "./engine";
import { type Sleep, sleep } from "./match.svelte";
import type { MoveSource } from "./moves.svelte";
import { messageOf } from "./online.svelte";

/** How long the computer searches a move, in milliseconds. */
export const BUDGET_MS = 500;

/** The least time the computer takes over a move, in milliseconds, so that it can be seen. */
export const MINIMUM_MS = 300;

/** That a worker failed, outside any answer of its own. */
export interface Crashed {
  readonly kind: "crashed";
  readonly message: string;
}

/** What the page hears from the computer's worker: one of its messages, or that it failed. */
export type Heard = FromComputer | Crashed;

/** A channel to a worker that is sent messages of type `To`: what the page uses of it. */
export interface Channel<To = ToComputer> {
  /** Sends the worker a request. */
  send(message: To): void;
  /** Stops the worker: nothing more is heard from it. */
  close(): void;
}

/**
 * Starts a worker, whose messages (of type `From`) and failures go to `hear`, and opens a channel
 * to it. The computer's by default; the analysis mode's worker has its own messages.
 */
export type Connect<To = ToComputer, From = FromComputer> = (
  hear: (heard: From | Crashed) => void,
) => Channel<To>;

/** Why the computer did not move. */
export type ComputerFault =
  /** The engine in the worker refused the game it was sent. */
  | { readonly kind: "refused"; readonly error: ComputerError }
  /**
   * The worker could not answer: it could not be started or sent the request, its engine did not
   * load, it threw, or the worker failed.
   */
  | { readonly kind: "failed"; readonly message: string }
  /** The worker chose `vertex`, which is not one of the legal moves the page's engine reported. */
  | { readonly kind: "illegal"; readonly vertex: Vertex };

/** What the computer needs. */
export interface ComputerOptions {
  /**
   * Starts the worker; called at the first request of a game, and again after the worker failed.
   */
  readonly connect: Connect;
  /** How long a move is searched, in milliseconds; `BUDGET_MS` by default. */
  readonly budgetMs?: number;
  /** The least time a move takes, in milliseconds; `MINIMUM_MS` by default. */
  readonly minimumMs?: number;
  /** The clock; `sleep` by default. */
  readonly sleep?: Sleep;
}

/** What a request comes to: the engine's answer, or the worker's failure. */
type Answer =
  | { readonly kind: "answered"; readonly result: ComputerResult }
  | { readonly kind: "failed"; readonly message: string };

/** `h` with its high bits folded onto its low ones, by `shift`: a bijection of the 32-bit words. */
function fold(h: number, shift: number): number {
  return (h ^ (h >>> shift)) >>> 0;
}

/**
 * The finalizer of MurmurHash3: a bijection of the 32-bit words (each step, a fold or a product
 * with an odd constant, is invertible) that scatters nearby words far apart.
 */
function mix(word: number): number {
  return fold(Math.imul(fold(Math.imul(fold(word >>> 0, 16), 0x85ebca6b), 13), 0xc2b2ae35), 16);
}

/**
 * The seed of the move after `moves` moves in a game of seed `game`: a 32-bit word. For a given
 * game it differs at every move, and at a given move it differs from game to game, since it is a
 * bijection of each argument.
 */
export function moveSeed(game: number, moves: number): number {
  return mix((game ^ mix(moves)) >>> 0);
}

/** A fresh seed for a game, from the browser's randomness: the randomness stays at the edge. */
export function drawGameSeed(): number {
  return crypto.getRandomValues(new Uint32Array(1))[0] ?? 0;
}

/** A promise that never resolves, and rejects with `signal.reason` once `signal` is aborted. */
function untilAborted(signal: AbortSignal): Promise<never> {
  return new Promise((_resolve, reject) => {
    if (signal.aborted) {
      reject(signal.reason as Error);
      return;
    }
    signal.addEventListener(
      "abort",
      () => {
        reject(signal.reason as Error);
      },
      { once: true },
    );
  });
}

/** The computer, playing in a worker that `options.connect` starts. */
export function createComputer(options: ComputerOptions) {
  const { connect } = options;
  const budgetMs = options.budgetMs ?? BUDGET_MS;
  const minimumMs = options.minimumMs ?? MINIMUM_MS;
  const wait = options.sleep ?? sleep;

  let fault = $state.raw<ComputerFault | undefined>();
  /** The channel to the worker, once it is started, until it fails. */
  let channel: Channel | undefined;
  /** The requests sent and not yet answered, by id. Not state: nothing shows them. */
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  const waiting = new Map<number, (answer: Answer) => void>();
  let nextId = 0;

  /**
   * Stops the worker, if any, and forgets the requests in flight, which it will no longer answer:
   * returns what they were waiting for.
   */
  function release(): ((answer: Answer) => void)[] {
    channel?.close();
    channel = undefined;
    const settles = [...waiting.values()];
    waiting.clear();
    return settles;
  }

  /**
   * Gives up the worker after it failed with `message`: a worker that failed is not trusted again
   * (its engine may not have loaded, or may have trapped). Every request in flight fails, and the
   * next request starts another worker.
   */
  function giveUp(message: string): void {
    for (const settle of release()) {
      settle({ kind: "failed", message });
    }
  }

  /** Handles what the worker of `from` says, unless that worker was given up. */
  function hear(from: Channel, heard: Heard): void {
    if (from !== channel) {
      return;
    }
    switch (heard.kind) {
      case "answered": {
        // An answer to a request that was abandoned is no longer waited for, and is dropped.
        const settle = waiting.get(heard.id);
        waiting.delete(heard.id);
        settle?.(heard);
        break;
      }
      case "failed":
      case "crashed":
        giveUp(heard.message);
        break;
    }
  }

  /** The channel to the worker, started if need be. */
  function open(): Channel {
    if (channel !== undefined) {
      return channel;
    }
    const opened: Channel = connect((heard) => {
      hear(opened, heard);
    });
    channel = opened;
    return opened;
  }

  /**
   * Sends `request` to the worker, and resolves with the answer; or rejects with
   * `signal.reason` once `signal` is aborted, after which the answer is dropped. (The worker
   * searches each move to its end, within its budget, so a request cannot be stopped there.)
   */
  function ask(request: ComputerRequest, signal: AbortSignal): Promise<Answer> {
    return new Promise((resolve, reject) => {
      if (signal.aborted) {
        reject(signal.reason as Error);
        return;
      }
      const id = nextId;
      nextId += 1;
      const abandon = (): void => {
        waiting.delete(id);
        reject(signal.reason as Error);
      };
      waiting.set(id, (answer) => {
        signal.removeEventListener("abort", abandon);
        resolve(answer);
      });
      signal.addEventListener("abort", abandon, { once: true });
      try {
        open().send({ kind: "choose", id, request });
      } catch (error: unknown) {
        // A worker that cannot be started, or sent a request, has failed like one that crashed.
        giveUp(messageOf(error));
      }
    });
  }

  /** The vertex of `answer`, one of `legal`, or the computer's fault, which it reports. */
  function chosen(answer: Answer, legal: readonly Vertex[]): Vertex | ComputerFault {
    switch (answer.kind) {
      case "failed":
        return answer;
      case "answered":
        switch (answer.result.kind) {
          case "chosen": {
            // The page's engine would reject any other vertex, and the same request would get
            // the same answer: asked again, the computer would never move.
            const { vertex } = answer.result;
            return legal.includes(vertex) ? vertex : { kind: "illegal", vertex };
          }
          case "rejected":
            return { kind: "refused", error: answer.result.error };
        }
    }
  }

  return {
    /** Why the computer could not move in the game in progress, if it could not. */
    get fault(): ComputerFault | undefined {
      return fault;
    },

    /**
     * Leaves the game in progress: its worker is stopped (a search in progress with it), its
     * requests in flight are never answered (they reject when their game is abandoned), and its
     * fault is forgotten. The next request starts another worker.
     */
    stop(): void {
      release();
      fault = undefined;
    },

    /**
     * Abandons the move it is thinking of, if any, as moves are taken back: a worker with a
     * request in flight is stopped, its search with it (the next request starts another; an idle
     * worker is kept), and its fault, of a position no longer on the board, is forgotten. The
     * request rejects when its game is abandoned, as the game is rebuilt.
     */
    cancel(): void {
      if (waiting.size > 0) {
        release();
      }
      fault = undefined;
    },

    /**
     * The computer's moves in a game of seed `game`. The seed of each move derives from the
     * game's and the number of moves made (`moveSeed`). The source resolves with the vertex the
     * worker chose, no sooner than `minimumMs` after it was asked, and rejects once `signal` is
     * aborted. If the computer cannot move, it reports why as its `fault`, which stays until the
     * game is left (`stop`), and waits until the game is abandoned.
     */
    source(game: number): MoveSource {
      return async ({ setup, history, legal }, signal) => {
        const request: ComputerRequest = {
          setup,
          history: [...history],
          seed: moveSeed(game, history.length),
          budgetMs,
        };
        const [answer] = await Promise.all([ask(request, signal), wait(minimumMs, signal)]);
        // The wait ends early when the game is abandoned; its answer, or its fault, is not wanted.
        if (signal.aborted) {
          throw signal.reason as Error;
        }
        const move = chosen(answer, legal);
        if (typeof move === "number") {
          return move;
        }
        fault = move;
        return untilAborted(signal);
      };
    },
  };
}

/** The computer. */
export type Computer = ReturnType<typeof createComputer>;

/**
 * Starts workers made by `create`, and hears their messages and failures: the computer's, or the
 * analysis mode's, whose messages are of the types `To` and `From`.
 */
export function workerConnect<To = ToComputer, From = FromComputer>(
  create: () => Worker,
): Connect<To, From> {
  return (hear) => {
    const worker = create();
    // The worker is built with the page, from its protocol module: its messages have its types.
    worker.addEventListener("message", (event: MessageEvent<From>) => {
      hear(event.data);
    });
    worker.addEventListener("error", (event) => {
      // A worker that failed to load gives a plain event, with no message.
      const message = (event as Partial<ErrorEvent>).message ?? "";
      hear({ kind: "crashed", message: message === "" ? "its worker failed" : message });
    });
    worker.addEventListener("messageerror", () => {
      hear({ kind: "crashed", message: "a message from its worker could not be read" });
    });
    return {
      send(message) {
        worker.postMessage(message);
      },
      close() {
        worker.terminate();
      },
    };
  };
}

/** Why the engine refused a game, in words. */
function refusalText(error: ComputerError): string {
  switch (error.kind) {
    case "setup":
      return "it does not accept this board";
    case "illegal":
      return `move ${String(error.index + 1)} of the game is not allowed`;
    case "gameOver":
      return "the game is over";
  }
}

/** Why the computer did not move, in words. */
export function faultText(fault: ComputerFault): string {
  switch (fault.kind) {
    case "refused":
      return `The computer could not move: ${refusalText(fault.error)}`;
    case "failed":
      return `The computer failed: ${fault.message}`;
    case "illegal":
      return "The computer failed: it chose a move that is not allowed";
  }
}
