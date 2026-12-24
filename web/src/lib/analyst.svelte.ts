// The analysis mode's analyst: it keeps the game tree of the position the player is to move in
// (analysis-tree.ts), and asks its own Web Worker (analysis.worker.ts) for the ranked moves of the
// nodes the tree wants, one at a time, so that the panel fills as the answers come and a node
// expanded later is asked for after those before it. The worker is the analysis mode's own,
// beside the computer's: a ranking cannot be interrupted once it runs, so sharing the computer's
// worker would delay its move by the ranking in progress. Once the player has moved, nothing more
// is asked about the position left (`freeze`), so that the analysis takes no time from the
// computer's search. A failure of the worker is shown, never ignored: nothing more is asked until
// the next position. See docs/design/analysis-mode.md.

import type { FromAnalyst, ToAnalyst } from "./analysis-protocol";
import { analysisErrorText } from "./analysis-text";
import {
  type Children,
  type Command,
  type Path,
  type Tree,
  answered,
  apply,
  asked,
  treeAt,
  wanted,
} from "./analysis-tree";
import type { Channel, Connect, Crashed } from "./computer.svelte";
import type { AnalysisResult, Player, Setup, Vertex } from "./engine";
import { messageOf } from "./online.svelte";

/**
 * The nodes the search may play for each position analysed: a fixed budget, so that the scores
 * are the same on every machine. Twice the arena's `search` (10,000), as a ranking values every
 * move exactly; it reaches depth 3 on 5 × 5 and depth 2 on 9 × 6 (docs/algorithm.md).
 */
export const ANALYSIS_NODES = 20_000;

/** A position to analyse: the game of `setup` after `history`, from `viewer`'s point of view. */
export interface Position {
  readonly setup: Setup;
  readonly history: readonly Vertex[];
  readonly viewer: Player;
}

/** What the analyst needs. */
export interface AnalystOptions {
  /** Starts the worker; called at the first request, and again after the worker failed. */
  readonly connect: Connect<ToAnalyst, FromAnalyst>;
  /** The nodes per position; `ANALYSIS_NODES` by default. */
  readonly nodes?: number;
}

/** What is known of a node's children, from the engine's answer. */
export function childrenOf(result: AnalysisResult): Children {
  switch (result.kind) {
    case "ranked":
      return { kind: "ranked", mover: result.mover, moves: result.moves };
    case "rejected":
      return {
        kind: "failed",
        message: `It could not be analysed: ${analysisErrorText(result.error)}`,
      };
  }
}

/** The analyst, asking a worker that `options.connect` starts. */
export function createAnalyst(options: AnalystOptions) {
  const { connect } = options;
  const nodes = options.nodes ?? ANALYSIS_NODES;

  let tree = $state.raw<Tree | undefined>();
  /** Why the worker failed, if it did since the position was shown. */
  let failure = $state.raw<string | undefined>();
  /** The position shown, and its number, until it is left (frozen) or the analysis stops. */
  let shown: { readonly position: Position; readonly number: number } | undefined;
  let numbered = 0;
  /** The channel to the worker, once started, until it fails or the analysis stops. */
  let channel: Channel<ToAnalyst> | undefined;
  /** The request in flight, if any: its id, and the position and node it asks about. */
  let flight: { readonly id: number; readonly number: number; readonly path: Path } | undefined;
  let nextId = 0;

  /** Stops the worker, if any; the request in flight, if any, is never answered. */
  function release(): void {
    channel?.close();
    channel = undefined;
    flight = undefined;
  }

  /**
   * Records that the node at `path` of position `number` has `children`, unless that position is
   * no longer shown: the tree of a position left stays as it was.
   */
  function learn(number: number, path: Path, children: Children): void {
    if (tree !== undefined && shown?.number === number) {
      tree = answered(tree, number, path, children);
    }
  }

  /** Gives up the worker after it failed with `message`, as the answer of the request in flight. */
  function giveUp(message: string): void {
    const lost = flight;
    release();
    failure = message;
    if (lost !== undefined) {
      learn(lost.number, lost.path, { kind: "failed", message });
    }
  }

  /** Handles what the worker of `from` says, unless that worker was given up. */
  function hear(from: Channel<ToAnalyst>, heard: FromAnalyst | Crashed): void {
    if (from !== channel) {
      return;
    }
    switch (heard.kind) {
      case "answered": {
        const answer = flight;
        if (answer?.id !== heard.id) {
          return;
        }
        flight = undefined;
        // An answer about a position since left is stale: `answered` ignores it.
        learn(answer.number, answer.path, childrenOf(heard.result));
        pump();
        break;
      }
      case "failed":
      case "crashed":
        giveUp(heard.message);
        break;
    }
  }

  /** The channel to the worker, started if need be. */
  function open(): Channel<ToAnalyst> {
    if (channel !== undefined) {
      return channel;
    }
    const opened = connect((heard) => {
      hear(opened, heard);
    });
    channel = opened;
    return opened;
  }

  /** Asks for the next node the tree wants, unless a request is in flight or the worker failed. */
  function pump(): void {
    if (
      flight !== undefined ||
      failure !== undefined ||
      tree === undefined ||
      shown === undefined
    ) {
      return;
    }
    const path = wanted(tree);
    if (path === undefined) {
      return;
    }
    const { position, number } = shown;
    tree = asked(tree, path);
    const id = nextId;
    nextId += 1;
    flight = { id, number, path };
    try {
      open().send({
        kind: "rank",
        id,
        request: {
          setup: position.setup,
          history: [...position.history, ...path],
          viewer: position.viewer,
          nodes,
        },
      });
    } catch (error: unknown) {
      // A worker that cannot be started, or sent a request, has failed like one that crashed.
      giveUp(messageOf(error));
    }
  }

  return {
    /** The tree of the position shown, if any. */
    get tree(): Tree | undefined {
      return tree;
    },

    /** Why the worker failed, if it did since the position was shown. */
    get failure(): string | undefined {
      return failure;
    },

    /**
     * Shows the tree of `position`, afresh: after each real move, the panel starts again from
     * the position on the board. A request in flight about the last position is answered, and
     * its answer ignored.
     */
    show(position: Position): void {
      numbered += 1;
      shown = { position, number: numbered };
      failure = undefined;
      tree = treeAt(numbered);
      pump();
    },

    /** Does the player's `command` to the tree, asking for what it then wants. */
    act(command: Command): void {
      if (tree !== undefined) {
        tree = apply(tree, command);
        pump();
      }
    },

    /**
     * Leaves the position shown, once the player has moved: its tree stays as it is, and nothing
     * more is asked or learnt about it. The request in flight, if any, runs to its end, as a
     * ranking cannot be interrupted, and its answer is ignored.
     */
    freeze(): void {
      shown = undefined;
    },

    /** Stops the analysis: the worker stops, and there is no tree until the next position. */
    stop(): void {
      release();
      shown = undefined;
      tree = undefined;
      failure = undefined;
    },
  };
}

/** The analyst. */
export type Analyst = ReturnType<typeof createAnalyst>;
