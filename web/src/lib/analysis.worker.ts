// The Web Worker that studies positions for the analysis mode, off the page's thread and beside
// the computer's worker, so that a study never delays the computer's move
// (docs/design/analysis-mode.md). It loads its own instance of the engine; what it does with the
// page's messages (analysis-protocol.ts) is analysis-server.ts, with the worker's clock, and
// tasks scheduled after the messages that came meanwhile.

import type { ToAnalyst } from "./analysis-protocol";
import { createAnalysisServer } from "./analysis-server";
import { loadAnalysis } from "./engine";

/** The engine, loading. A failure to load is answered to every study, never left unhandled. */
const engine = loadAnalysis();
void engine.catch(() => undefined);

const server = createAnalysisServer({
  open: () => engine,
  post: (message) => {
    postMessage(message);
  },
  now: () => performance.now(),
  schedule: (task) => {
    setTimeout(task, 0);
  },
});

// The page is built with this worker, from analysis-protocol.ts: its messages have its types.
addEventListener("message", (event: MessageEvent<ToAnalyst>) => {
  void server.hear(event.data);
});
