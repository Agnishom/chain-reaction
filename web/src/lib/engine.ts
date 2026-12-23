// The engine, for the UI: the only module that imports the generated WebAssembly bindings
// [ref:wasm-output], whose types are generated from the interface's Rust types
// [ref:wasm-interface-types]. The rest of the UI imports the types from here.

import initWasm, {
  Game,
  NetGuest,
  NetHost,
  PeerKey,
  defaultSetup,
  setupLimits,
} from "./wasm/chain_reaction_wasm.js";
import { IDENTITIES } from "./players";
import { parseSetup } from "./setup";

export type {
  Bounds,
  CellView,
  ConnectionStatus,
  Content,
  Divergence,
  End,
  GameRecord,
  GameView,
  GuestPlayResult,
  GuestProblem,
  GuestUpdate,
  HostPlayResult,
  HostSeat,
  HostUpdate,
  JoinError,
  Lobby,
  Loss,
  MoveError,
  MoveReport,
  OpenError,
  Outcome,
  Peer,
  PlayResult,
  Player,
  PlayerView,
  ProposeError,
  RecordError,
  Rejection,
  RestartResult,
  SeatChoice,
  SeatView,
  SeatsError,
  SessionEnd,
  Settling,
  Setup,
  SetupError,
  SetupLimits,
  Snapshot,
  StateProblem,
  Status,
  Vertex,
  Violation,
  Wave,
} from "./wasm/chain_reaction_wasm.js";

/** The bindings of online play, for network.ts. */
export { NetGuest, NetHost, PeerKey };

/** What the UI uses of a game: the engine's game, or a fake one in tests. */
export type GameHandle = Pick<Game, "view" | "play" | "restart" | "setup">;

/** The engine, loaded, with a game started. */
export interface Engine {
  /** The game, started with the setup in the page's URL. */
  readonly game: GameHandle;
  /** The setups the game offers. */
  readonly limits: ReturnType<typeof setupLimits>;
}

/**
 * Loads the engine and starts a game with the setup that `text` writes (see `setup.ts`), which is
 * parsed here, once.
 */
export async function loadEngine(text: string): Promise<Engine> {
  await initWasm();
  const limits = setupLimits();
  if (limits.players.max > IDENTITIES.length) {
    throw new Error(
      `the engine allows ${String(limits.players.max)} players, but only ${String(IDENTITIES.length)} have an identity`,
    );
  }
  const game = new Game();
  const result = game.restart(parseSetup(text, defaultSetup(), limits));
  switch (result.kind) {
    case "started":
      break;
    case "rejected":
      // The engine has the last word on setups; the game with the default setup goes on.
      break;
  }
  return { game, limits };
}
