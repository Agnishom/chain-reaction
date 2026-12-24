// The analysis mode's analyst: it keeps the game tree of the position on the board
// (analysis-tree.ts), filled from the study of the position the player is to move in, in its own
// Web Worker (analysis.worker.ts). The worker deepens the study step by step for about a second
// (`ANALYSIS_MS`), answering after each step; the analyst merges each answer into the tree, so the
// panel grows as the study deepens ("looking N moves ahead"), and asks for the moves of the nodes
// the player expands, one at a time. The worker sends each position of the tree once, and each
// step only the scores and lines, so that the page does little work per answer.
//
// The worker is the analysis mode's own, beside the computer's, so that a study never delays the
// computer's move. Once the player has moved, the study of the position left is stopped, and the
// tree follows the game: each move made on the board re-roots it at the node the move leads to
// (`played`), keeping what is known below it, so that the panel does not start again from
// nothing; the next study fills in what is missing (`show`). The tree of each position left is
// kept, so that taking moves back (the analysis mode's undo) shows the tree the position had,
// again filled in by its next study. An answer about a position left is ignored. A failure of the worker is shown, never ignored: nothing more is asked until the next
// position. See docs/design/analysis-mode.md.

import type { FromAnalyst, ToAnalyst } from "./analysis-protocol";
import { analysisErrorText, refusalText } from "./analysis-text";
import {
  type Children,
  type Command,
  type Path,
  type Tree,
  answered,
  apply,
  asked,
  fromRanking,
  keyOf,
  lined,
  reroot,
  revisit,
  treeAt,
  wanted,
} from "./analysis-tree";
import type { Channel, Connect, Crashed } from "./computer.svelte";
import type {
  DepthResult,
  ExpandResult,
  Player,
  Ranking,
  Setup,
  TreePosition,
  Vertex,
} from "./engine";
import { messageOf } from "./online.svelte";

/**
 * How long each position is studied, in milliseconds: the owner's "about a second". The scores at
 * a given depth are the same on every machine; only how deep a second reaches depends on it
 * (docs/algorithm.md).
 */
export const ANALYSIS_MS = 1000;

/** A position to analyse: the game of `setup` after `history`, from `viewer`'s point of view. */
export interface Position {
  readonly setup: Setup;
  readonly history: readonly Vertex[];
  readonly viewer: Player;
}

/** How far the study of the position shown has got. */
export interface Progress {
  /** The steps of the deepest ranking so far (each from a turn of the viewer to the next); 0 before. */
  readonly steps: number;
  /** The moves of its longest line: how many moves ahead it looked. */
  readonly plies: number;
  /** Whether it is still deepening. */
  readonly thinking: boolean;
}

/** What the analyst needs. */
export interface AnalystOptions {
  /** Starts the worker; called at the first position, and again after the worker failed. */
  readonly connect: Connect<ToAnalyst, FromAnalyst>;
  /** How long each position is studied, in milliseconds; `ANALYSIS_MS` by default. */
  readonly budgetMs?: number;
}

/** Whether the moves of `short` begin those of `long`. */
function prefix(short: readonly Vertex[], long: readonly Vertex[]): boolean {
  return short.length <= long.length && short.every((vertex, index) => long[index] === vertex);
}

/**
 * Whether two setups are the same game's: compared by value, since the match's setup is a fresh
 * object when the game is rebuilt (moves were taken back). A setup is plain data.
 */
function sameSetup(a: Setup, b: Setup): boolean {
  return a === b || JSON.stringify(a) === JSON.stringify(b);
}

/** The analyst, asking a worker that `options.connect` starts. */
export function createAnalyst(options: AnalystOptions) {
  const { connect } = options;
  const budgetMs = options.budgetMs ?? ANALYSIS_MS;

  let tree = $state.raw<Tree | undefined>();
  let progress = $state.raw<Progress | undefined>();
  /** Why the worker failed, if it did since the position was shown. */
  let failure = $state.raw<string | undefined>();
  /** The position studied, and its number (the study's), until it is left or the analysis stops. */
  let shown: { readonly position: Position; readonly number: number } | undefined;
  let numbered = 0;
  /**
   * The game the tree is of, and the moves to its origin, the position on the board: so that a
   * move made on the board re-roots the tree, and a position of another game starts a new one.
   */
  let origin = $state.raw<
    | {
        readonly setup: Position["setup"];
        readonly viewer: Player;
        readonly history: readonly Vertex[];
      }
    | undefined
  >();
  /**
   * The positions of the tree the study reported, by key: each comes once, and never changes.
   * Not state: the tree holds what the panel shows of them.
   */
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  const positions = new Map<string, TreePosition>();
  /**
   * The trees of the earlier positions of the game, back to the first one shown, each kept as it
   * was when the board moved on from it, with the positions its study reported: so that taking
   * moves back shows the tree the position had (`revisit`). Each entry's moves are a prefix of the
   * next's, and of the origin's. Not state: nothing shows them.
   */
  let trail: {
    readonly history: readonly Vertex[];
    readonly tree: Tree;
    readonly positions: ReadonlyMap<string, TreePosition>;
  }[] = [];
  /** The channel to the worker, once started, until it fails or the analysis stops. */
  let channel: Channel<ToAnalyst> | undefined;
  /** The node whose moves are asked for, if any. */
  let flight: Path | undefined;

  /** Stops the worker, if any; nothing more is heard from it. */
  function release(): void {
    channel?.close();
    channel = undefined;
    flight = undefined;
  }

  /** The position the study reported at `path`. */
  function lookup(path: Path): TreePosition | undefined {
    return positions.get(keyOf(path));
  }

  /**
   * Records the positions an answer reported. A position known already is kept as it is, the
   * same object, so that the moves that show it keep theirs too (see `answered`).
   */
  function record(reported: readonly TreePosition[]): void {
    for (const position of reported) {
      const key = keyOf(position.path);
      if (!positions.has(key)) {
        positions.set(key, position);
      }
    }
  }

  /** The positions known below the node `moves` lead to, re-keyed from it. */
  function rerootPositions(moves: readonly Vertex[]): void {
    const kept = [...positions.values()].flatMap((position) =>
      position.path.length > moves.length &&
      moves.every((vertex, index) => position.path[index] === vertex)
        ? [{ ...position, path: position.path.slice(moves.length) }]
        : [],
    );
    positions.clear();
    for (const position of kept) {
      positions.set(keyOf(position.path), position);
    }
  }

  /**
   * Moves the tree's origin to the position after `history` of `setup`, for `viewer`, numbered
   * `number`: re-rooted at the node of the moves made since, if the tree is of the same game and
   * view and `history` extends its own (the tree left is kept on the trail); back to the tree an
   * earlier position had, if `history` is a prefix of its own and that position is on the trail
   * (moves were taken back); afresh otherwise.
   */
  function follow(
    setup: Position["setup"],
    viewer: Player,
    history: readonly Vertex[],
    number: number,
  ): void {
    const known = origin;
    const grown = tree;
    const game =
      known !== undefined &&
      grown !== undefined &&
      known.viewer === viewer &&
      sameSetup(known.setup, setup);
    if (game && prefix(known.history, history)) {
      const moves = history.slice(known.history.length);
      if (moves.length > 0) {
        // A copy, never changed: not state.
        // eslint-disable-next-line svelte/prefer-svelte-reactivity
        trail.push({ history: known.history, tree: grown, positions: new Map(positions) });
      }
      rerootPositions(moves);
      tree = reroot(grown, moves, number);
    } else if (game && prefix(history, known.history)) {
      const earlier = trail.find((entry) => entry.history.length === history.length);
      trail = trail.filter((entry) => entry.history.length < history.length);
      positions.clear();
      if (earlier === undefined) {
        tree = treeAt(number);
      } else {
        for (const [key, position] of earlier.positions) {
          positions.set(key, position);
        }
        tree = revisit(earlier.tree, number);
      }
    } else {
      trail = [];
      positions.clear();
      tree = treeAt(number);
    }
    origin = { setup, viewer, history: [...history] };
  }

  /** Records what `ranking`, of the node at `path` at `steps` steps, says, in the tree. */
  function learnRanking(number: number, path: Path, ranking: Ranking, steps: number): void {
    if (tree === undefined) {
      return;
    }
    const { node, lines } = fromRanking(path, ranking, steps, lookup);
    tree = lines.reduce(
      (grown, line) => lined(grown, number, line.path, line.children),
      answered(tree, number, path, node),
    );
  }

  /** Records that the node at `path` of position `number` has `children`. */
  function learn(number: number, path: Path, children: Children): void {
    if (tree !== undefined) {
      tree = answered(tree, number, path, children);
    }
  }

  /** Records a step of the study of position `number`. */
  function deepened(number: number, result: DepthResult): void {
    switch (result.kind) {
      case "deepened":
        record(result.positions);
        learnRanking(number, [], result.ranking, result.steps);
        progress = { steps: result.steps, plies: result.plies, thinking: !result.exact };
        break;
      case "outOfTime":
      case "finished":
        progress = { steps: progress?.steps ?? 0, plies: progress?.plies ?? 0, thinking: false };
        break;
      case "rejected":
        learn(number, [], {
          kind: "failed",
          message: `It could not be analysed: ${analysisErrorText(result.error)}`,
        });
        progress = { steps: 0, plies: 0, thinking: false };
        break;
    }
  }

  /** Records the answer about the node at `path` of position `number`. */
  function expanded(number: number, path: Path, result: ExpandResult): void {
    switch (result.kind) {
      case "expanded":
        record(result.positions);
        learnRanking(number, path, result.ranking, result.steps);
        break;
      case "outOfTime":
        learn(number, path, { kind: "failed", message: "It took too long to look further here." });
        break;
      case "refused":
        learn(number, path, { kind: "failed", message: refusalText(result.refusal) });
        break;
      case "rejected":
        learn(number, path, {
          kind: "failed",
          message: `It could not be analysed: ${analysisErrorText(result.error)}`,
        });
        break;
    }
  }

  /** Gives up the worker after it failed with `message`, as the answer of what was waiting. */
  function giveUp(message: string): void {
    const lost = flight;
    const number = shown?.number;
    release();
    failure = message;
    progress = progress === undefined ? undefined : { ...progress, thinking: false };
    if (number !== undefined) {
      if (lost !== undefined) {
        learn(number, lost, { kind: "failed", message });
      }
      if (tree?.children.get(keyOf([]))?.kind === "waiting") {
        learn(number, [], { kind: "failed", message });
      }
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
    // An answer about a position since left is stale.
    const number = shown?.number;
    if (heard.id !== number) {
      return;
    }
    switch (heard.kind) {
      case "depth":
        deepened(number, heard.result);
        break;
      case "expanded":
        if (flight !== undefined && keyOf(flight) === keyOf(heard.path)) {
          flight = undefined;
        }
        expanded(number, heard.path, heard.result);
        break;
      case "failed":
        giveUp(heard.message);
        return;
    }
    pump();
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
    tree = asked(tree, path);
    flight = path;
    send({ kind: "expand", id: shown.number, path });
  }

  /**
   * Leaves the position studied, once the player has moved: its study stops (after the step in
   * progress, which cannot be interrupted), its tree stays as it is, and nothing more is asked or
   * learnt about it.
   */
  function freeze(): void {
    if (shown !== undefined && channel !== undefined) {
      send({ kind: "stop", id: shown.number });
    }
    shown = undefined;
    flight = undefined;
    progress = progress === undefined ? undefined : { ...progress, thinking: false };
  }

  return {
    /** The tree of the position shown, if any. */
    get tree(): Tree | undefined {
      return tree;
    },

    /** How far the study of the position shown has got, if there is one. */
    get progress(): Progress | undefined {
      return progress;
    },

    /** Why the worker failed, if it did since the position was shown. */
    get failure(): string | undefined {
      return failure;
    },

    /**
     * The moves from the start of the game to the tree's origin, the position on the board: the
     * panel keys its nodes by the moves from the start, so that a node keeps its key when the
     * tree is re-rooted.
     */
    get history(): readonly Vertex[] {
      return origin?.history ?? [];
    },

    /**
     * Shows the tree of `position`, which the player is to move in, and starts its study: the
     * tree is re-rooted from the last position shown if `position` follows it in the same game,
     * keeping what is known; it is the tree `position` had, if moves were taken back to it and the
     * analyst still has it; and it starts afresh otherwise. The worker ends any study before it.
     */
    show(position: Position): void {
      numbered += 1;
      shown = { position, number: numbered };
      failure = undefined;
      flight = undefined;
      follow(position.setup, position.viewer, position.history, numbered);
      progress = { steps: 0, plies: 0, thinking: true };
      send({
        kind: "study",
        id: numbered,
        request: {
          setup: position.setup,
          history: [...position.history],
          viewer: position.viewer,
        },
        budgetMs,
      });
    },

    /**
     * Follows the moves made on the board, `moves`, after the tree's origin, while no study runs
     * (it was stopped when the player moved): the tree is re-rooted at the node they lead to, if it
     * is known, so that the panel follows the game without starting again.
     */
    played(moves: readonly Vertex[]): void {
      const known = origin;
      if (known === undefined || tree === undefined || moves.length === 0) {
        return;
      }
      freeze();
      numbered += 1;
      follow(known.setup, known.viewer, [...known.history, ...moves], numbered);
      progress = undefined;
    },

    /** Does the player's `command` to the tree, asking for what it then wants. */
    act(command: Command): void {
      if (tree !== undefined) {
        tree = apply(tree, command);
        pump();
      }
    },

    freeze,

    /** Stops the analysis: the worker stops, and there is no tree until the next position. */
    stop(): void {
      release();
      shown = undefined;
      origin = undefined;
      tree = undefined;
      progress = undefined;
      failure = undefined;
      positions.clear();
      trail = [];
    },
  };
}

/** The analyst. */
export type Analyst = ReturnType<typeof createAnalyst>;
