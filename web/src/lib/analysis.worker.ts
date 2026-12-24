// The Web Worker that analyses positions for the analysis mode, off the page's thread and beside
// the computer's worker, so that an analysis never delays the computer's move
// (docs/design/analysis-mode.md). It loads its own instance of the engine, and answers each
// request of analysis-protocol.ts with the engine's answer, or with why it could not answer.
// Requests are answered one at a time, in the order they came.

import type { FromAnalyst, ToAnalyst } from "./analysis-protocol";
import { loadAnalysis } from "./engine";

/** The engine, loading. A failure to load is answered to every request, never left unhandled. */
const analysis = loadAnalysis();
void analysis.catch(() => undefined);

/** What a failure says. */
function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** Answers a request once the engine is loaded. */
async function answer({ id, request }: ToAnalyst): Promise<void> {
  const answered = await analysis
    .then((rank): FromAnalyst => ({ kind: "answered", id, result: rank(request) }))
    .catch((error: unknown): FromAnalyst => ({ kind: "failed", id, message: messageOf(error) }));
  postMessage(answered);
}

// The page is built with this worker, from analysis-protocol.ts: its messages have its types.
addEventListener("message", (event: MessageEvent<ToAnalyst>) => {
  void answer(event.data);
});
