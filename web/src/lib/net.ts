// Online play's WebAssembly module, for network.ts: the only module that imports its generated
// bindings [ref:wasm-output], whose types are generated from the interface's Rust types
// [ref:wasm-interface-types]. The module holds iroh and the protocol's host and guest, most of the
// app's size, so the page does not load it at start: network.ts imports this module dynamically
// the first time a game is hosted or joined (docs/design/wasm-split.md). The rest of the UI imports
// only its types, with `import type`, which leaves no import in the built code; so no other module
// may import a value from here.
//
// The engine's module (engine.ts) and this one share no Rust values: they exchange the same plain
// data (setups, records, views) that the page already uses, and each validates what it gets.

import initNet, { NetGuest, NetHost, PeerKey, qrMatrix } from "./wasm/chain_reaction_wasm_net.js";
import moduleSize from "./wasm/chain_reaction_wasm_net_bg.wasm.json";
import moduleUrl from "./wasm/chain_reaction_wasm_net_bg.wasm?url";

export type {
  ConnectionStatus,
  Divergence,
  GameRecord,
  GuestPlayResult,
  GuestProblem,
  GuestUpdate,
  HostPlayResult,
  HostSeat,
  HostUpdate,
  JoinError,
  Lobby,
  Loss,
  OpenError,
  Peer,
  ProposeError,
  QrMatrix,
  RecordError,
  Rejection,
  SeatChoice,
  SeatView,
  SeatsError,
  SessionEnd,
  StateProblem,
  Violation,
} from "./wasm/chain_reaction_wasm_net.js";

export type { NetGuest, NetHost, PeerKey };

/** The bindings of online play, loaded. */
export interface Net {
  readonly NetHost: typeof NetHost;
  readonly NetGuest: typeof NetGuest;
  readonly PeerKey: typeof PeerKey;
  /** The QR code of a text, as a matrix of modules (it throws if the text is too long). */
  readonly qrMatrix: typeof qrMatrix;
}

/**
 * Where the module of online play is fetched from, and its size in bytes as built, recorded by
 * scripts/build-wasm [ref:build-wasm]: a compressed response's Content-Length is no guide to it.
 */
export const NET_MODULE = { url: moduleUrl, bytes: moduleSize.bytes } as const;

/**
 * Loads the module of online play from `module`: a response to its fetch (network.ts follows the
 * download), or a URL; the tests, which run outside a browser, pass it inline as a `data:` URL.
 */
export async function loadNet(module: Promise<Response> | string): Promise<Net> {
  await initNet({ module_or_path: module });
  return { NetHost, NetGuest, PeerKey, qrMatrix };
}
