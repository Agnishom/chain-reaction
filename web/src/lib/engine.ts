// The engine, for the UI: the only module that imports the generated bindings of the engine's
// WebAssembly module [ref:wasm-output], whose types are generated from the interface's Rust types
// [ref:wasm-interface-types]. The rest of the UI imports the types from here, but those of online
// play, whose module is loaded only to play online, from net.ts (docs/design/wasm-split.md).

import initWasm, {
  Game,
  Study,
  computerMove,
  defaultSetup,
  horizonLimits,
  randomBoard,
  setupLimits,
} from "./wasm/chain_reaction_wasm.js";
import type {
  ComputerRequest,
  ComputerResult,
  GameView,
  MoveReport,
  Reaction,
  Setup,
  StudyRequest,
  Vertex,
} from "./wasm/chain_reaction_wasm.js";
import { IDENTITIES } from "./players";
import { type BoardOracle, parseSetup } from "./setup";

export type {
  AnalysisError,
  Board,
  Bounds,
  CellView,
  ComputerError,
  ComputerRequest,
  ComputerResult,
  Content,
  DepthResult,
  Effect,
  End,
  EndRule,
  ExpandRequest,
  ExpandResult,
  GameView,
  Hole,
  MoveError,
  MoveReport,
  Next,
  Outcome,
  PlayResult,
  Player,
  PlayerView,
  Ranking,
  Reach,
  Refusal,
  RestartResult,
  Score,
  Settling,
  Setup,
  SetupError,
  SetupLimits,
  Snapshot,
  Spread,
  Status,
  StudiedMove,
  StudyRequest,
  Tie,
  Tiling,
  TreePosition,
  Vertex,
  Wave,
} from "./wasm/chain_reaction_wasm.js";

/**
 * What the UI uses of a reaction, the waves after a move that never ends: the engine's cursor,
 * or a fake one in tests. `free` releases the engine's memory once the reaction is no longer
 * shown.
 */
export type ReactionHandle = Pick<Reaction, "next" | "free">;

/** What the match uses of a game: the engine's game, or a fake one in tests. */
export interface GameHandle extends Pick<Game, "view" | "play" | "restart" | "setup"> {
  /** A fresh cursor on the reaction of a game that ended because its last move never ends. */
  reaction(): ReactionHandle | undefined;
}

/** The engine, loaded, with a game started. */
export interface Engine {
  /**
   * The game, started with the setup kept from the last visit; its `preview` shows a move of a
   * player here before it is made (see previewer.svelte.ts).
   */
  readonly game: GameHandle & Pick<Game, "preview">;
  /** The setups the game offers. */
  readonly limits: ReturnType<typeof setupLimits>;
  /** Random boards, and the horizons a board allows. */
  readonly boards: BoardOracle;
}

/** The engine's random boards and horizons; for a loaded engine. */
const boards: BoardOracle = {
  random: (rows, cols, seed) => {
    const result = randomBoard(rows, cols, seed);
    switch (result.kind) {
      case "board":
        return result.board;
      case "rejected":
        return undefined;
    }
  },
  horizons: (rows, cols, board) => {
    const result = horizonLimits(rows, cols, board);
    switch (result.kind) {
      case "allowed":
        return { moves: result.moves, suggested: result.suggested };
      case "rejected":
        return undefined;
    }
  },
};

/**
 * Loads the engine and starts a game with the setup that `text` writes (see `setup.ts`), which is
 * parsed here, once. The WebAssembly module is fetched from `module`, by default from next to the
 * bindings; the tests, which run outside a browser, pass it inline as a `data:` URL.
 */
export async function loadEngine(text: string, module?: string): Promise<Engine> {
  await initWasm(module === undefined ? undefined : { module_or_path: module });
  const limits = setupLimits();
  if (limits.players.max > IDENTITIES.length) {
    throw new Error(
      `the engine allows ${String(limits.players.max)} players, but only ${String(IDENTITIES.length)} have an identity`,
    );
  }
  const game = new Game();
  const result = game.restart(parseSetup(text, defaultSetup(), limits, boards));
  switch (result.kind) {
    case "started":
      break;
    case "rejected":
      // The engine has the last word on setups; the game with the default setup goes on.
      break;
  }
  return { game, limits, boards };
}

/**
 * What the last of `moves` does in the game of `setup` after the others, if they are all legal:
 * the analysis panel plays it on a card's mini board. Replayed on a game of its own, freed after,
 * so that the match's game is untouched; for a loaded engine.
 */
export function rehearse(setup: Setup, moves: readonly Vertex[]): MoveReport | undefined {
  const game = new Game();
  try {
    const last = moves.at(-1);
    if (last === undefined || game.restart(setup).kind !== "started") {
      return undefined;
    }
    const legal = moves.slice(0, -1).every((vertex) => game.play(vertex).kind === "played");
    const result = legal ? game.preview(last) : undefined;
    return result?.kind === "played" ? result.report : undefined;
  } finally {
    game.free();
  }
}

/**
 * The views of the game of `setup` after each prefix of `moves`, from none to all (one more than
 * the moves), if the setup and the moves are accepted: the review of a finished game shows the
 * board before each move. Replayed on a game of its own, freed after; for a loaded engine.
 */
export function replay(setup: Setup, moves: readonly Vertex[]): readonly GameView[] | undefined {
  const game = new Game();
  try {
    const started = game.restart(setup);
    if (started.kind !== "started") {
      return undefined;
    }
    const views: GameView[] = [started.view];
    for (const vertex of moves) {
      const played = game.play(vertex);
      if (played.kind !== "played") {
        return undefined;
      }
      views.push(played.report.view);
    }
    return views;
  } finally {
    game.free();
  }
}

/** The computer's move in the game a request describes, searched within its budget. */
export type ComputerMove = (request: ComputerRequest) => ComputerResult;

/**
 * Loads an instance of the engine for the computer, in the Web Worker that searches its moves
 * (computer.worker.ts), off the page's thread. The module is fetched from next to the bindings.
 */
export async function loadComputer(): Promise<ComputerMove> {
  await initWasm();
  return computerMove;
}

/**
 * What the analysis worker uses of a study of a position (`Study` of the bindings), or a fake one
 * in tests: one more step within a time, the moves of a node within a time, and `free`, which
 * releases the engine's memory once the study is done.
 */
export type StudyHandle = Pick<Study, "nextDepth" | "expand" | "free">;

/** Opens the study of the position a request describes, for its viewer. */
export type OpenStudy = (request: StudyRequest) => StudyHandle;

/**
 * Loads an instance of the engine for the analysis mode, in the Web Worker that studies positions
 * (analysis.worker.ts), off the page's thread. The module is fetched from next to the bindings.
 */
export async function loadAnalysis(): Promise<OpenStudy> {
  await initWasm();
  return (request) => new Study(request);
}
