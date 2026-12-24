// The reaction preview on the page (docs/design/reaction-preview.md): takes the local seat's
// picks, decides with `preview.ts` what to preview and which move to make, and plays the preview
// as frames, the same animation as a real move (see timeline.ts). The board shows them faded,
// with Explode and Cancel over it. With reduced motion, a preview is its final board at once; a
// move that never ends is previewed up to its declared end, where it holds. Its animation can be
// skipped to that final board, as a real move's can.

import type { PlayResult, Vertex } from "./engine";
import type { Frame } from "./frame";
import { type Sleep, sleep } from "./match.svelte";
import type { MoveRequest } from "./moves.svelte";
import { type Action, type Preview, act, current } from "./preview";
import { type Motion, type Step, timeline } from "./timeline";

/** What a previewer needs. */
export interface PreviewerOptions {
  /** What a move at a vertex would do, from the engine, without making it. */
  readonly trial: (vertex: Vertex) => PlayResult;
  /** Makes a move: the local seat's pick. */
  readonly pick: (vertex: Vertex) => void;
  /** The move the local seat waits for, if a player here is to move. */
  readonly request: () => MoveRequest | undefined;
  /** Whether to animate with reduced motion; asked at each preview. */
  readonly motion: () => Motion;
  /** Whether reactions are previewed at first (the start screen's option, as kept). */
  readonly enabled: boolean;
  /** The clock; `sleep` by default. */
  readonly sleep?: Sleep;
}

/** The previews of the moves of the players here. */
export function createPreviewer(options: PreviewerOptions) {
  const { trial, pick, request, motion } = options;
  const wait = options.sleep ?? sleep;

  let enabled = $state(options.enabled);
  /** The preview last made; shown while it answers the local seat's request. */
  let preview = $state.raw<Preview | undefined>();
  /** The picture of the preview shown. */
  let frame = $state.raw<Frame | undefined>();
  /** Aborted when the preview being played is dropped. */
  let playing = new AbortController();

  /** Whether the preview shown is being played, before it holds on its final board. */
  let animating = $state(false);
  /** The final board of the preview shown, on which it holds. */
  let ending: Frame | undefined;

  /** Plays `steps`, then holds on `final`, unless `signal` is aborted. */
  async function play(steps: readonly Step[], final: Frame, signal: AbortSignal): Promise<void> {
    for (const step of steps) {
      if (signal.aborted) {
        return;
      }
      frame = step.frame;
      await wait(step.duration, signal);
    }
    if (!signal.aborted) {
      frame = final;
      animating = false;
    }
  }

  /** Stops the preview being played, if any. */
  function stop(): void {
    playing.abort();
    playing = new AbortController();
    animating = false;
  }

  /** Shows `next`, dropping the preview shown. */
  function show(next: Preview | undefined): void {
    stop();
    preview = next;
    frame = undefined;
    ending = undefined;
    if (next !== undefined) {
      const { steps, final } = timeline(next.report, "full");
      ending = final;
      if (motion() === "full") {
        animating = true;
        void play(steps, final, playing.signal);
      } else {
        frame = final;
      }
    }
  }

  return {
    /** Whether reactions are previewed. Turned off, the preview shown is dropped. */
    get enabled(): boolean {
      return enabled;
    },
    set enabled(on: boolean) {
      enabled = on;
      if (!on) {
        show(undefined);
      }
    },
    /** The preview shown, if any: of a move that the local seat waits for. */
    get preview(): Preview | undefined {
      return current(preview, request());
    },
    /** Whether the preview shown is being played; it can then be skipped. */
    get animating(): boolean {
      return current(preview, request()) !== undefined && animating;
    },
    /** Skips the rest of the preview being played, to its final board. */
    skip(): void {
      if (animating) {
        stop();
        frame = ending;
      }
    },
    /** The picture of the preview shown, if any. */
    get frame(): Frame | undefined {
      return current(preview, request()) === undefined ? undefined : frame;
    },
    /** Takes the player's `action`: shows its preview, or makes its move, or both, or neither. */
    act(action: Action): void {
      const outcome = act(preview, action, { enabled, request: request(), trial });
      if (outcome.preview !== preview) {
        show(outcome.preview);
      }
      if (outcome.move !== undefined) {
        pick(outcome.move);
      }
    },
  };
}

/** The previews of the moves of the players here. */
export type Previewer = ReturnType<typeof createPreviewer>;
