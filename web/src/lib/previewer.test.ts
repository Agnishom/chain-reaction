// The reaction preview on the real engine (docs/design/reaction-preview.md): random actions of a
// player here, in hot-seat play and against a computer, through the previewer, the local seat
// and the match. These tests load the engine's WebAssembly module.

import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { type GameHandle, type MoveReport, type Player, type Vertex, loadEngine } from "./engine";
import { restingFrame } from "./frame";
import { type Shown, type Sleep, createMatch } from "./match.svelte";
import { type MoveRequest, type MoveSource, localSeat } from "./moves.svelte";
import { type Action, spokenOf } from "./preview";
import { createPreviewer } from "./previewer.svelte";
import { type Motion, timeline } from "./timeline";
// The module, inlined as a `data:` URL, since the tests run outside a browser. [ref:wasm-output]
import wasm from "./wasm/chain_reaction_wasm_bg.wasm?inline";

const engine = await loadEngine("", wasm);

/** A clock on which no time passes. */
const instant: Sleep = () => Promise.resolve();
/** A page always shown. */
const always: Shown = () => Promise.resolve();

/** Lets every pending promise and timer run. */
function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

/** What the player does: a pick of a legal cell or of any cell, by an index, Explode or Cancel. */
type Step =
  | { readonly kind: "legal" | "any"; readonly index: number }
  | { readonly kind: "explode" | "cancel" };

const arbitraryStep: fc.Arbitrary<Step> = fc.oneof(
  { weight: 4, arbitrary: fc.nat().map((index): Step => ({ kind: "legal", index })) },
  { weight: 1, arbitrary: fc.nat().map((index): Step => ({ kind: "any", index })) },
  { weight: 3, arbitrary: fc.constant<Step>({ kind: "explode" }) },
  { weight: 1, arbitrary: fc.constant<Step>({ kind: "cancel" }) },
);

/** The action that `step` stands for, when the seat here waits for one of `legal` on `cells`. */
function actionOf(step: Step, legal: readonly Vertex[], cells: number): Action {
  switch (step.kind) {
    case "legal":
      return { kind: "pick", vertex: legal[step.index % legal.length] ?? 0 };
    case "any":
      return { kind: "pick", vertex: step.index % cells };
    case "explode":
    case "cancel":
      return { kind: step.kind };
  }
}

const arbitraryPlay = fc.record({
  rows: fc.integer({ min: 2, max: 3 }),
  cols: fc.integer({ min: 2, max: 3 }),
  /** The computer's seat, if it plays: then the other is here. */
  computer: fc.option(fc.constantFrom<Player>(0, 1), { nil: undefined }),
  enabled: fc.boolean(),
  motion: fc.constantFrom<Motion>("full", "reduced"),
  // Long enough to build up chips: a reaction spreads only once cells are nearly full.
  steps: fc.array(arbitraryStep, { minLength: 30, maxLength: 80 }),
});

describe("the reaction preview on the engine", () => {
  it(
    "previews a spreading move of a player here and plays it on Explode as previewed; " +
      "Cancel leaves the game as it was; the computer's moves are never previewed",
    async () => {
      /** How many moves were previewed and then made, over every run. */
      let exploded = 0;
      await fc.assert(
        fc.property(arbitraryPlay, async ({ rows, cols, computer, enabled, motion, steps }) => {
          const setup = {
            rows,
            cols,
            players: 2,
            board: { kind: "classic" } as const,
            endRule: { kind: "mostChips" } as const,
          };
          const { game: real } = engine;
          /** What the engine played, in order. */
          const played: MoveReport[] = [];
          const game: GameHandle = {
            view: () => real.view(),
            setup: () => real.setup(),
            restart: (next) => real.restart(next),
            reaction: () => real.reaction(),
            play: (vertex) => {
              const result = real.play(vertex);
              if (result.kind === "played") {
                played.push(result.report);
              }
              return result;
            },
          };
          const local = localSeat();
          // The computer plays the first move it may.
          const machine: MoveSource = (request) => Promise.resolve(request.legal[0] ?? 0);
          const match = createMatch({
            game,
            seat: (player) => (player === computer ? machine : local.source),
            // Without the reaction after a move that never ends, which never ends on a clock
            // on which no time passes.
            motion: () => "reduced",
            sleep: instant,
            shown: always,
          });
          const previewer = createPreviewer({
            trial: (vertex) => real.preview(vertex),
            pick: (vertex) => {
              local.pick(vertex);
            },
            request: () => local.request,
            motion: () => motion,
            enabled,
            sleep: instant,
          });
          expect(match.newGame(setup).kind).toBe("started");
          await flush();
          for (const step of steps) {
            const request = local.request;
            if (request === undefined) {
              // The game is over: no player here is to move.
              expect(match.phase.kind).toBe("over");
              break;
            }
            expect(request.player).not.toBe(computer);
            const before = real.view();
            const shown = previewer.preview;
            const made = played.length;
            const taken = actionOf(step, request.legal, before.cells.length);
            previewer.act(taken);
            const preview = previewer.preview;
            if (preview !== undefined && preview !== shown) {
              const { steps, final } = timeline(preview.report, "full");
              // A new preview: the same animation as a real move; with reduced motion, its final
              // board at once.
              expect(previewer.frame).toEqual(motion === "full" ? steps[0]?.frame : final);
            }
            await flush();
            switch (taken.kind) {
              case "pick": {
                const legal = request.legal.includes(taken.vertex);
                const trial = real.preview(taken.vertex);
                if (!legal) {
                  expect(played.length).toBe(made);
                } else if (preview !== undefined) {
                  // Previewed: its move as the engine computes it, and the game unchanged.
                  expect(enabled).toBe(true);
                  expect(trial).toEqual({ kind: "played", report: preview.report });
                  expect(preview.report.vertex).toBe(taken.vertex);
                  expect(played.length).toBe(made);
                  expect(real.view()).toEqual(before);
                  // It holds on its final board: an endless one at its declared end.
                  expect(previewer.frame).toEqual(restingFrame(preview.report.view, taken.vertex));
                  // Its cells are announced to hold what that board holds, from the start.
                  expect(spokenOf(preview)).toEqual(previewer.frame?.contents);
                } else {
                  // Made at once: the option is off, or its reaction does not spread.
                  expect(played[made]?.vertex).toBe(taken.vertex);
                  expect(played[made]?.mover).toBe(request.player);
                }
                break;
              }
              case "explode":
                if (shown === undefined) {
                  expect(played.length).toBe(made);
                } else {
                  // Exactly the move previewed, and what the preview showed.
                  expect(played[made]).toEqual(shown.report);
                  exploded += 1;
                  expect(previewer.preview).toBeUndefined();
                }
                break;
              case "cancel":
                expect(played.length).toBe(made);
                expect(real.view()).toEqual(before);
                expect(previewer.preview).toBeUndefined();
                break;
            }
          }
        }),
        { numRuns: 80 },
      );
      // The runs reach moves whose reaction spreads.
      expect(exploded).toBeGreaterThan(0);
    },
  );
});

describe("skipping a preview", () => {
  it("shows its final board at once and holds it, with the game unchanged", async () => {
    const { game } = engine;
    const setup = {
      rows: 2,
      cols: 2,
      players: 2,
      board: { kind: "classic" } as const,
      endRule: { kind: "mostChips" } as const,
    };
    expect(game.restart(setup).kind).toBe("started");
    // On a 2 × 2 board every cell fires at two chips. After these moves, blue's second chip at 3
    // fires 3, then 1 and 2, which red's explosion left at one chip each: its reaction spreads.
    for (const vertex of [0, 3, 0]) {
      expect(game.play(vertex).kind).toBe("played");
    }
    const view = game.view();
    const request: MoveRequest = {
      setup,
      history: [0, 3, 0],
      view,
      player: 1,
      legal: [0, 1, 2, 3],
    };
    /** A clock on which time passes only when the wait is cut short. */
    const stalled: Sleep = (_ms, signal) =>
      new Promise((resolve) => {
        signal.addEventListener(
          "abort",
          () => {
            resolve();
          },
          { once: true },
        );
      });
    const picked: Vertex[] = [];
    const previewer = createPreviewer({
      trial: (vertex) => game.preview(vertex),
      pick: (vertex) => picked.push(vertex),
      request: () => request,
      motion: () => "full",
      enabled: true,
      sleep: stalled,
    });
    expect(previewer.animating).toBe(false);
    previewer.skip();
    expect(previewer.frame).toBeUndefined();

    previewer.act({ kind: "pick", vertex: 3 });
    const preview = previewer.preview;
    expect(preview).toBeDefined();
    if (preview === undefined) {
      return;
    }
    const { steps, final } = timeline(preview.report, "full");
    expect(steps.length).toBeGreaterThan(1);
    await flush();
    // The clock stands still: the preview is on its first step, until it is skipped.
    expect(previewer.animating).toBe(true);
    expect(previewer.frame).toEqual(steps[0]?.frame);
    previewer.skip();
    expect(previewer.animating).toBe(false);
    expect(previewer.frame).toEqual(final);
    await flush();
    // It holds there, still shown, and the move is not made.
    expect(previewer.frame).toEqual(final);
    expect(previewer.preview).toBe(preview);
    expect(picked).toEqual([]);
    expect(game.view()).toEqual(view);
    // Explode then makes it.
    previewer.act({ kind: "explode" });
    expect(picked).toEqual([3]);
  });
});
