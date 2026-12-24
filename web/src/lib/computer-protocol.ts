// The messages between the page and the Web Worker in which the computer searches its moves
// (computer.worker.ts). Both sides are built together from this module, so the messages are
// trusted to have these types; the request itself is checked by the engine in the worker, as
// untrusted input.

import type { ComputerRequest, ComputerResult } from "./engine";

/** What the page asks the worker: the move for `request`, answered with the same `id`. */
export interface ToComputer {
  readonly kind: "choose";
  readonly id: number;
  readonly request: ComputerRequest;
}

/** What the worker answers a request with. */
export type FromComputer =
  /** The engine's answer: the move chosen, or why there is none. */
  | { readonly kind: "answered"; readonly id: number; readonly result: ComputerResult }
  /** The worker failed to answer: its engine did not load, or the binding threw. */
  | { readonly kind: "failed"; readonly id: number; readonly message: string };
