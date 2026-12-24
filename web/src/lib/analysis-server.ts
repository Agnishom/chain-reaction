// What the analysis worker does (analysis.worker.ts), apart from the worker itself, so that it is
// tested with a fake engine, clock and scheduler (docs/design/analysis-mode.md). It holds the
// study of one position at a time and, between the page's messages, works in small tasks: an
// expansion asked for by the page, if any is waiting, and otherwise one more step of the study,
// until the time of the study is spent, the study is finished or the page stops it. Each task
// answers at once, and the next is scheduled after the messages that came meanwhile, so that a new
// position or an expansion is heard between two steps. A step cannot be interrupted once it runs:
// it is bounded by the time left, so a study that is stopped ends within that time.

import type { FromAnalyst, ToAnalyst } from "./analysis-protocol";
import type { OpenStudy, StudyHandle, Vertex } from "./engine";

/** The time an expansion may take, in milliseconds: it deepens to the study's steps within it. */
export const EXPAND_MS = 300;

/** What the server needs. */
export interface ServerOptions {
  /** Opens the study of a position; it may throw, if the engine failed to load. */
  readonly open: () => Promise<OpenStudy>;
  /** Sends the page an answer. */
  readonly post: (message: FromAnalyst) => void;
  /** The time, in milliseconds, on a monotonic clock. */
  readonly now: () => number;
  /** Runs a task after the messages already received are handled. */
  readonly schedule: (task: () => void) => void;
}

/** The study held: its number, the engine's handle, when its time ends, and what is waiting. */
interface Session {
  readonly id: number;
  readonly study: StudyHandle;
  readonly deadline: number;
  /** The expansions asked for and not yet answered, in order. */
  readonly expansions: (readonly Vertex[])[];
  /** Whether it is still deepening: its time is not spent, and it is not finished. */
  deepening: boolean;
}

/** What a failure says. */
function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** The server: `hear` takes each message of the page, in order. */
export function createAnalysisServer(options: ServerOptions) {
  const { post, now, schedule } = options;
  let session: Session | undefined;
  /** Whether a task is scheduled. */
  let scheduled = false;
  /** The number of the latest study asked for: a study whose engine loads later is dropped. */
  let latest: number | undefined;

  /** Ends the study held, if any, releasing the engine's memory. */
  function end(): void {
    session?.study.free();
    session = undefined;
  }

  /** Gives up the study `id` after the engine failed with `error`. */
  function fail(id: number, error: unknown): void {
    if (session?.id === id) {
      end();
    }
    post({ kind: "failed", id, message: messageOf(error) });
  }

  function kick(): void {
    if (!scheduled) {
      scheduled = true;
      schedule(work);
    }
  }

  /** One task: an expansion waiting, or one more step. */
  function work(): void {
    scheduled = false;
    const held = session;
    if (held === undefined) {
      return;
    }
    const path = held.expansions.shift();
    try {
      if (path !== undefined) {
        const result = held.study.expand({ path: [...path] }, EXPAND_MS);
        post({ kind: "expanded", id: held.id, path, result });
      } else if (held.deepening) {
        const left = Math.floor(held.deadline - now());
        const result = left > 0 ? held.study.nextDepth(left) : ({ kind: "outOfTime" } as const);
        held.deepening = result.kind === "deepened" && !result.exact;
        post({ kind: "depth", id: held.id, result });
      }
    } catch (error: unknown) {
      fail(held.id, error);
      return;
    }
    if (held.expansions.length > 0 || held.deepening) {
      kick();
    }
  }

  /** Starts the study `id` of a request, once the engine is loaded, unless another came since. */
  async function start(message: Extract<ToAnalyst, { kind: "study" }>): Promise<void> {
    const { id, request, budgetMs } = message;
    try {
      const open = await options.open();
      if (latest !== id) {
        return;
      }
      const began = now();
      end();
      session = {
        id,
        study: open(request),
        deadline: began + budgetMs,
        expansions: [],
        deepening: true,
      };
      kick();
    } catch (error: unknown) {
      fail(id, error);
    }
  }

  return {
    /** Handles a message of the page. */
    hear(message: ToAnalyst): Promise<void> {
      switch (message.kind) {
        case "study":
          latest = message.id;
          end();
          return start(message);
        case "expand":
          if (session?.id === message.id) {
            session.expansions.push(message.path);
            kick();
          }
          return Promise.resolve();
        case "stop":
          if (latest === message.id) {
            latest = undefined;
          }
          if (session?.id === message.id) {
            end();
          }
          return Promise.resolve();
      }
    },
  };
}
