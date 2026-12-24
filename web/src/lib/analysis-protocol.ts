// The messages between the page and the Web Worker that studies positions for the analysis mode
// (analysis.worker.ts, whose logic is analysis-server.ts), beside the computer's own worker
// (docs/design/analysis-mode.md). Both sides are built together from this module, so the messages
// are trusted to have these types; the request itself is checked by the engine in the worker, as
// untrusted input.
//
// A study is numbered by the page (`id`): every answer carries the number of the study it is
// about, so that the page ignores answers about a position it has left. The worker studies one
// position at a time: a new study ends the last.

import type { DepthResult, ExpandResult, StudyRequest, Vertex } from "./engine";

/** What the page asks the worker. */
export type ToAnalyst =
  /**
   * Starts the study `id` of `request`, ending any other: the worker deepens it step by step for
   * about `budgetMs` milliseconds, answering after each step.
   */
  | {
      readonly kind: "study";
      readonly id: number;
      readonly request: StudyRequest;
      readonly budgetMs: number;
    }
  /** Asks for the moves of the node at `path` of the study `id`, if it is still the worker's. */
  | { readonly kind: "expand"; readonly id: number; readonly path: readonly Vertex[] }
  /** Ends the study `id`, if it is still the worker's: nothing more is answered about it. */
  | { readonly kind: "stop"; readonly id: number };

/** What the worker answers. */
export type FromAnalyst =
  /** A step of the study `id`: a new depth, or why there is none (out of time, finished). */
  | { readonly kind: "depth"; readonly id: number; readonly result: DepthResult }
  /** The moves of the node at `path` of the study `id`, or why there are none. */
  | {
      readonly kind: "expanded";
      readonly id: number;
      readonly path: readonly Vertex[];
      readonly result: ExpandResult;
    }
  /** The worker failed to answer about the study `id`: its engine did not load, or threw. */
  | { readonly kind: "failed"; readonly id: number; readonly message: string };
