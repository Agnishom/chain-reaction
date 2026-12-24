// Where moves come from. A match asks a move source for each move; the modes of play differ only
// in their sources: players at this computer (here), a peer over the network, or the algorithm.

import type { GameView, Player, Setup, Vertex } from "./engine";

/**
 * What a move source is asked: a move for `player`, one of `legal`, in the game `view`, which is
 * the game of `setup` after the moves of `history`.
 */
export interface MoveRequest {
  readonly setup: Setup;
  readonly history: readonly Vertex[];
  readonly view: GameView;
  readonly player: Player;
  readonly legal: readonly Vertex[];
}

/**
 * Where moves come from: resolves with the vertex at which the player adds a chip, or rejects
 * with `signal.reason` once `signal` is aborted (the game was abandoned).
 */
export type MoveSource = (request: MoveRequest, signal: AbortSignal) => Promise<Vertex>;

/** A request that a local seat waits on. */
interface Pending {
  readonly request: MoveRequest;
  readonly resolve: (vertex: Vertex) => void;
}

/** The players at this computer. */
export interface LocalSeat {
  /** Waits until a legal vertex is picked. */
  readonly source: MoveSource;
  /** The move the source waits for, if any; the board takes picks exactly then. */
  readonly request: MoveRequest | undefined;
  /** Picks `vertex`, if the source waits for a move and the vertex is legal. */
  pick(vertex: Vertex): void;
}

/** The players at this computer: moves come from picks on the board. */
export function localSeat(): LocalSeat {
  let pending = $state.raw<Pending | undefined>();
  const source: MoveSource = (request, signal) =>
    new Promise((resolve, reject) => {
      if (signal.aborted) {
        reject(signal.reason as Error);
        return;
      }
      const waiting: Pending = { request, resolve };
      pending = waiting;
      signal.addEventListener(
        "abort",
        () => {
          if (pending === waiting) {
            pending = undefined;
          }
          reject(signal.reason as Error);
        },
        { once: true },
      );
    });
  return {
    source,
    get request() {
      return pending?.request;
    },
    pick(vertex) {
      if (pending?.request.legal.includes(vertex) === true) {
        const { resolve } = pending;
        pending = undefined;
        resolve(vertex);
      }
    },
  };
}
