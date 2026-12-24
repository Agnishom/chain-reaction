// The messages between the page and the Web Worker that analyses positions for the analysis mode
// (analysis.worker.ts), beside the computer's own worker (docs/design/analysis-mode.md). Both
// sides are built together from this module, so the messages are trusted to have these types; the
// request itself is checked by the engine in the worker, as untrusted input.

import type { AnalysisRequest, AnalysisResult } from "./engine";

/** What the page asks the worker: the ranked moves for `request`, answered with the same `id`. */
export interface ToAnalyst {
  readonly kind: "rank";
  readonly id: number;
  readonly request: AnalysisRequest;
}

/** What the worker answers a request with. */
export type FromAnalyst =
  /** The engine's answer: the moves ranked, or why there are none. */
  | { readonly kind: "answered"; readonly id: number; readonly result: AnalysisResult }
  /** The worker failed to answer: its engine did not load, or the binding threw. */
  | { readonly kind: "failed"; readonly id: number; readonly message: string };
