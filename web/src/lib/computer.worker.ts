// The Web Worker in which the computer searches its moves, off the page's thread
// (docs/design/play-vs-computer.md). It loads its own instance of the engine, and answers each
// request of computer-protocol.ts with the engine's answer, or with why it could not answer.
// Requests are answered one at a time, in the order they came.

import type { FromComputer, ToComputer } from "./computer-protocol";
import { loadComputer } from "./engine";

/** The engine, loading. A failure to load is answered to every request, never left unhandled. */
const computer = loadComputer();
void computer.catch(() => undefined);

/** What a failure says. */
function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** Answers a request once the engine is loaded. */
async function answer({ id, request }: ToComputer): Promise<void> {
  const answered = await computer
    .then((choose): FromComputer => ({ kind: "answered", id, result: choose(request) }))
    .catch((error: unknown): FromComputer => ({ kind: "failed", id, message: messageOf(error) }));
  postMessage(answered);
}

// The page is built with this worker, from computer-protocol.ts: its messages have its types.
addEventListener("message", (event: MessageEvent<ToComputer>) => {
  void answer(event.data);
});
