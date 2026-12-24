// Which moves are previewed, and which move is made (docs/design/reaction-preview.md), as a
// pure function of the player's actions: tested here on a fake engine, whose moves spread or not
// as a test says, and in previewer.test.ts on the real one.

import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { gameView } from "./arbitraries.test-support";
import type { MoveReport, PlayResult, Vertex } from "./engine";
import type { MoveRequest } from "./moves.svelte";
import { type Action, type Preview, act, previewKey, spreads } from "./preview";

/** The cells of the fake board. */
const CELLS = 9;
const SIZE = { rows: 3, cols: 3, players: 2 };

/** A request of a player here, for one of `legal`; a new object each time, as a match makes. */
function requestOf(legal: readonly Vertex[]): MoveRequest {
  const view = gameView(
    SIZE,
    Array.from({ length: CELLS }, () => ({ kind: "empty" }) as const),
    { kind: "toMove", player: 0, legal: [...legal] },
  );
  return {
    setup: { ...SIZE, board: { kind: "classic" }, endRule: { kind: "mostChips" } },
    history: [],
    view,
    player: 0,
    legal,
  };
}

/** What a move at `vertex` does in the fake engine: only it fires, or `others` fire too. */
function reportOf(vertex: Vertex, others: readonly Vertex[]): MoveReport {
  const { view } = requestOf([]);
  const snapshot = { contents: view.cells.map((cell) => cell.content), players: view.players };
  return {
    mover: 0,
    vertex,
    placed: snapshot,
    waves: [
      { fired: [vertex], captured: [], after: snapshot },
      ...(others.length === 0 ? [] : [{ fired: [...others], captured: [], after: snapshot }]),
    ],
    settling: { kind: "stable" },
    eliminated: [],
    skipped: [],
    view,
  };
}

/** A fake engine: which vertices it rejects, and which set off a reaction that spreads. */
interface Engine {
  readonly rejected: ReadonlySet<Vertex>;
  readonly spreading: ReadonlySet<Vertex>;
}

function trialOf(engine: Engine): (vertex: Vertex) => PlayResult {
  return (vertex) =>
    engine.rejected.has(vertex)
      ? { kind: "rejected", error: { kind: "notAVertex" } }
      : {
          kind: "played",
          report: reportOf(vertex, engine.spreading.has(vertex) ? [(vertex + 1) % CELLS] : []),
        };
}

const arbitraryVertex = fc.nat(CELLS - 1);
const arbitrarySet = fc.uniqueArray(arbitraryVertex).map((vertices) => new Set(vertices));

const arbitraryEngine: fc.Arbitrary<Engine> = fc.record({
  rejected: arbitrarySet,
  spreading: arbitrarySet,
});

/** What happens between the player's actions: the seat is asked anew, or stops waiting. */
type Step =
  | { readonly kind: "action"; readonly action: Action }
  /** The match asks the seat here for a move again (the game moved on, or a new one began). */
  | { readonly kind: "asked"; readonly legal: readonly Vertex[] }
  /** The seat here stops waiting: the computer or a remote player is to move. */
  | { readonly kind: "elsewhere" };

const arbitraryStep: fc.Arbitrary<Step> = fc.oneof(
  {
    weight: 3,
    arbitrary: arbitraryVertex.map((vertex): Step => ({
      kind: "action",
      action: { kind: "pick", vertex },
    })),
  },
  { weight: 1, arbitrary: fc.constant<Step>({ kind: "action", action: { kind: "explode" } }) },
  { weight: 1, arbitrary: fc.constant<Step>({ kind: "action", action: { kind: "cancel" } }) },
  {
    weight: 1,
    arbitrary: fc.uniqueArray(arbitraryVertex).map((legal): Step => ({ kind: "asked", legal })),
  },
  { weight: 1, arbitrary: fc.constant<Step>({ kind: "elsewhere" }) },
);

/** One action taken: what was shown before, and what it led to. */
interface Taken {
  readonly action: Action;
  readonly request: MoveRequest | undefined;
  readonly before: Preview | undefined;
  readonly after: Preview | undefined;
  readonly move: Vertex | undefined;
}

/** Runs `steps` from a seat asked for one of `legal`, and returns the actions taken. */
function run(engine: Engine, enabled: boolean, legal: readonly Vertex[], steps: readonly Step[]) {
  const trial = trialOf(engine);
  let request: MoveRequest | undefined = requestOf(legal);
  let preview: Preview | undefined;
  const taken: Taken[] = [];
  for (const step of steps) {
    switch (step.kind) {
      case "asked":
        request = requestOf(step.legal);
        break;
      case "elsewhere":
        request = undefined;
        break;
      case "action": {
        const before = preview;
        const outcome = act(preview, step.action, { enabled, request, trial });
        preview = outcome.preview;
        taken.push({ action: step.action, request, before, after: preview, move: outcome.move });
        break;
      }
    }
  }
  return taken;
}

const arbitraryRun = fc.record({
  engine: arbitraryEngine,
  enabled: fc.boolean(),
  legal: fc.uniqueArray(arbitraryVertex, { minLength: 1 }),
  steps: fc.array(arbitraryStep, { maxLength: 30 }),
});

describe("the reaction preview", () => {
  it("previews exactly the moves where a cell other than the one played fires", async () => {
    await fc.assert(
      fc.property(arbitraryVertex, fc.uniqueArray(arbitraryVertex), (vertex, others) => {
        expect(spreads(reportOf(vertex, others))).toBe(others.some((other) => other !== vertex));
      }),
    );
  });

  it("previews a pick of a player here, while enabled, exactly when its reaction spreads", async () => {
    await fc.assert(
      fc.property(arbitraryRun, ({ engine, enabled, legal, steps }) => {
        for (const { action, request, after, move } of run(engine, enabled, legal, steps)) {
          if (action.kind !== "pick" || request === undefined) {
            continue;
          }
          const { vertex } = action;
          if (!request.legal.includes(vertex)) {
            continue;
          }
          const previewed = enabled && !engine.rejected.has(vertex) && engine.spreading.has(vertex);
          // Previewed, or made at once: never both, never neither.
          expect(after === undefined ? move : after.report.vertex).toBe(vertex);
          expect(after !== undefined).toBe(previewed);
          expect(move === undefined).toBe(previewed);
        }
      }),
    );
  });

  it("makes on Explode exactly the move previewed, as the engine computed it", async () => {
    await fc.assert(
      fc.property(arbitraryRun, ({ engine, enabled, legal, steps }) => {
        const trial = trialOf(engine);
        for (const { action, request, before, after, move } of run(engine, enabled, legal, steps)) {
          // A preview answers the seat's request, with the engine's report of its move.
          if (after !== undefined) {
            expect(after.request).toBe(request);
            expect(trial(after.report.vertex)).toEqual({ kind: "played", report: after.report });
          }
          if (action.kind === "explode") {
            const shown = before?.request === request ? before : undefined;
            expect(move).toBe(shown?.report.vertex);
            expect(after).toBeUndefined();
          }
        }
      }),
    );
  });

  it("makes no move on Cancel, and shows no preview after it", async () => {
    await fc.assert(
      fc.property(arbitraryRun, ({ engine, enabled, legal, steps }) => {
        for (const { action, after, move } of run(engine, enabled, legal, steps)) {
          if (action.kind === "cancel") {
            expect(move).toBeUndefined();
            expect(after).toBeUndefined();
          }
        }
      }),
    );
  });

  it("drops the preview for another cell, which it then previews or plays", async () => {
    await fc.assert(
      fc.property(arbitraryRun, ({ engine, enabled, legal, steps }) => {
        for (const { action, request, before, after, move } of run(engine, enabled, legal, steps)) {
          if (
            action.kind === "pick" &&
            before !== undefined &&
            before.request === request &&
            request.legal.includes(action.vertex)
          ) {
            expect(after === before).toBe(false);
            expect(after?.report.vertex ?? move).toBe(action.vertex);
          }
        }
      }),
    );
  });

  it("does nothing while no player here is to move: the computer's or a remote player's turn", async () => {
    await fc.assert(
      fc.property(arbitraryRun, ({ engine, enabled, legal, steps }) => {
        for (const { request, after, move } of run(engine, enabled, legal, steps)) {
          if (request === undefined) {
            expect(after).toBeUndefined();
            expect(move).toBeUndefined();
          }
        }
      }),
    );
  });

  it("previews nothing when the option is off, and plays every legal pick at once", async () => {
    await fc.assert(
      fc.property(arbitraryRun, ({ engine, legal, steps }) => {
        for (const { action, request, after, move } of run(engine, false, legal, steps)) {
          expect(after).toBeUndefined();
          if (action.kind === "pick" && request?.legal.includes(action.vertex) === true) {
            expect(move).toBe(action.vertex);
          }
        }
      }),
    );
  });

  it("forgets a preview once the seat is asked again", async () => {
    await fc.assert(
      fc.property(arbitraryEngine, arbitraryVertex, (engine, vertex) => {
        const trial = trialOf(engine);
        const first = requestOf([vertex]);
        const { preview } = act(
          undefined,
          { kind: "pick", vertex },
          {
            enabled: true,
            request: first,
            trial,
          },
        );
        const again = requestOf([vertex]);
        expect(act(preview, { kind: "explode" }, { enabled: true, request: again, trial })).toEqual(
          { preview: undefined, move: undefined },
        );
      }),
    );
  });
});

describe("the keys of a preview", () => {
  const arbitraryKey = fc.record({
    key: fc.oneof(fc.constantFrom("Enter", " ", "Escape", "Tab", "ArrowDown"), fc.string()),
    repeat: fc.boolean(),
  });

  it("Escape cancels; Enter and Space make the move, unless a control takes them", async () => {
    await fc.assert(
      fc.property(arbitraryKey, fc.boolean(), ({ key }, own) => {
        const pressed = previewKey({ key, repeat: false }, own);
        switch (key) {
          case "Escape":
            expect(pressed).toEqual({ kind: "cancel" });
            break;
          case "Enter":
          case " ":
            expect(pressed).toEqual(own ? "pass" : { kind: "explode" });
            break;
          default:
            expect(pressed).toBe("pass");
        }
      }),
    );
  });

  it("blocks a held Enter or Space, which would press Explode unseen", async () => {
    await fc.assert(
      fc.property(fc.constantFrom("Enter", " "), fc.boolean(), (key, own) => {
        // The Explode button takes the focus when the preview starts, so the press that picked
        // the cell, held, repeats on it: own, as a control's.
        expect(previewKey({ key, repeat: true }, own)).toBe("block");
      }),
    );
  });

  it("never makes the move on a repeated key", async () => {
    await fc.assert(
      fc.property(arbitraryKey, fc.boolean(), ({ key }, own) => {
        expect(previewKey({ key, repeat: true }, own)).not.toEqual({ kind: "explode" });
      }),
    );
  });
});
