// Taking moves back in the analysis mode, on the real engine: random games, through the engine and
// through the match, which rebuilds the game from the moves left. These tests load the engine's
// WebAssembly module.

import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { arbitrarySize, setupOf } from "./arbitraries.test-support";
import { type GameView, type Player, type Setup, type Vertex, loadEngine } from "./engine";
import { type Shown, type Sleep, createMatch } from "./match.svelte";
import type { MoveSource } from "./moves.svelte";
import { isUndoKey, undoneAnnouncement, undoneLength } from "./undo";
// The module, inlined as a `data:` URL, since the tests run outside a browser. [ref:wasm-output]
import wasm from "./wasm/chain_reaction_wasm_bg.wasm?inline";

const engine = await loadEngine("", wasm);
const { game } = engine;

/** A clock on which no time passes. */
const instant: Sleep = () => Promise.resolve();
/** A page always shown. */
const always: Shown = () => Promise.resolve();

/** Lets every pending promise and timer run. */
function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

/** A game played: its setup, you, and its moves, each with its mover, and the view it ends on. */
interface Played {
  readonly setup: Setup;
  readonly you: Player;
  readonly history: readonly Vertex[];
  readonly movers: readonly Player[];
  readonly view: GameView;
}

/** The game of `setup` after `moves`, played through the engine: its view and each move's mover. */
function replay(setup: Setup, moves: readonly Vertex[]): { view: GameView; movers: Player[] } {
  const started = game.restart(setup);
  if (started.kind !== "started") {
    throw new Error("the engine rejected the setup");
  }
  let view = started.view;
  const movers: Player[] = [];
  for (const vertex of moves) {
    const played = game.play(vertex);
    if (played.kind !== "played") {
      throw new Error(`the engine rejected the move at ${String(vertex)}`);
    }
    movers.push(played.report.mover);
    view = played.report.view;
  }
  return { view, movers };
}

/** A random game, up to `choices.length` moves, each a legal one picked by an index. */
const arbitraryPlayed: fc.Arbitrary<Played> = fc
  .record({
    size: arbitrarySize,
    seat: fc.nat(),
    choices: fc.array(fc.nat(), { maxLength: 40 }),
  })
  .map(({ size, seat, choices }) => {
    const setup = setupOf(size);
    const started = game.restart(setup);
    if (started.kind !== "started") {
      throw new Error("the engine rejected the setup");
    }
    let view = started.view;
    const history: Vertex[] = [];
    const movers: Player[] = [];
    for (const choice of choices) {
      if (view.status.kind !== "toMove") {
        break;
      }
      const { legal } = view.status;
      const vertex = legal[choice % legal.length];
      if (vertex === undefined) {
        break;
      }
      const played = game.play(vertex);
      if (played.kind !== "played") {
        throw new Error("the engine rejected a legal move");
      }
      history.push(vertex);
      movers.push(played.report.mover);
      view = played.report.view;
    }
    return { setup, you: seat % size.players, history, movers, view };
  });

describe("taking moves back", () => {
  it(
    "goes back to your previous turn, taking back your last move and every reply after it; " +
      "then the same moves give the same game",
    async () => {
      await fc.assert(
        fc.property(arbitraryPlayed, ({ setup, you, history, movers, view }) => {
          const left = undoneLength(movers, you);
          if (left === undefined) {
            expect(movers).not.toContain(you);
            return;
          }
          expect(left).toBeLessThan(history.length);
          expect(movers[left]).toBe(you);
          expect(movers.slice(left + 1)).not.toContain(you);
          // The game rebuilt from the moves left: you are to move, never the computer.
          const back = replay(setup, history.slice(0, left));
          expect(back.view.status).toMatchObject({ kind: "toMove", player: you });
          expect(back.movers).toEqual(movers.slice(0, left));
          // The same moves again: the same game.
          expect(replay(setup, history).view).toEqual(view);
        }),
      );
    },
  );

  it("can be repeated back to the first time you were to move, and no further", async () => {
    await fc.assert(
      fc.property(arbitraryPlayed, ({ setup, you, history, movers }) => {
        let length = history.length;
        const reached: number[] = [];
        for (;;) {
          const left = undoneLength(movers.slice(0, length), you);
          if (left === undefined) {
            break;
          }
          expect(left).toBeLessThan(length);
          reached.push(left);
          length = left;
        }
        // One stop per move of yours, each your turn; the last, your first turn.
        expect(reached).toHaveLength(movers.filter((mover) => mover === you).length);
        for (const at of reached) {
          expect(replay(setup, history.slice(0, at)).view.status).toMatchObject({
            kind: "toMove",
            player: you,
          });
        }
        if (reached.length > 0) {
          expect(reached.at(-1)).toBe(movers.indexOf(you));
        }
      }),
      { numRuns: 50 },
    );
  });

  it(
    "rebuilds the match from the moves left, on your turn, and the same moves made again " +
      "give the same game",
    async () => {
      await fc.assert(
        fc.property(arbitraryPlayed, async ({ setup, you, history, movers, view }) => {
          // Every seat plays the game's moves in turn; then waits.
          const seat = (): MoveSource => (request) =>
            new Promise((resolve) => {
              const vertex = history[request.history.length];
              if (vertex !== undefined) {
                resolve(vertex);
              }
            });
          const match = createMatch({
            game,
            seat,
            motion: () => "reduced",
            sleep: instant,
            shown: always,
          });
          match.newGame(setup, []);
          await flush();
          expect(match.history).toEqual(history);
          expect(match.movers).toEqual(movers);
          const left = undoneLength(match.movers, you);
          if (left === undefined) {
            return;
          }
          // Taken back: as `play.rewind` does, the game is rebuilt from the moves left.
          match.newGame(match.setup, match.history.slice(0, left));
          expect(match.history).toEqual(history.slice(0, left));
          expect(match.movers).toEqual(movers.slice(0, left));
          expect(match.phase).toMatchObject({ kind: "awaiting", player: you });
          // The seats make the same moves again.
          await flush();
          expect(match.history).toEqual(history);
          expect(match.movers).toEqual(movers);
          expect(match.view).toEqual(view);
        }),
        { numRuns: 50 },
      );
    },
  );

  it("is announced differently by each undo in a row, which leaves fewer moves", async () => {
    await fc.assert(
      fc.property(arbitraryPlayed, ({ you, movers }) => {
        // The undos in a row from the end of the game, each announced after the last.
        const said: string[] = [];
        let length = movers.length;
        for (;;) {
          const left = undoneLength(movers.slice(0, length), you);
          if (left === undefined) {
            break;
          }
          said.push(undoneAnnouncement(length - left, left));
          length = left;
        }
        for (const [at, text] of said.entries()) {
          expect(text).not.toBe(said[at - 1]);
        }
      }),
      { numRuns: 50 },
    );
    expect(undoneAnnouncement(1, 0)).toBe("Took back 1 move, back to move 1.");
    expect(undoneAnnouncement(2, 3)).toBe("Took back 2 moves, back to move 4.");
  });

  it("is asked for by Ctrl+Z or Cmd+Z, without Shift or Alt", () => {
    const stroke = {
      key: "z",
      code: "KeyZ",
      ctrlKey: false,
      metaKey: false,
      shiftKey: false,
      altKey: false,
    };
    expect(isUndoKey({ ...stroke, ctrlKey: true })).toBe(true);
    expect(isUndoKey({ ...stroke, metaKey: true })).toBe(true);
    expect(isUndoKey({ ...stroke, key: "Z", ctrlKey: true })).toBe(true);
    expect(isUndoKey(stroke)).toBe(false);
    expect(isUndoKey({ ...stroke, ctrlKey: true, shiftKey: true })).toBe(false);
    expect(isUndoKey({ ...stroke, metaKey: true, altKey: true })).toBe(false);
    expect(isUndoKey({ ...stroke, key: "y", code: "KeyY", ctrlKey: true })).toBe(false);
    // AZERTY: its Z is where a US layout has W, and its W where a US layout has Z.
    expect(isUndoKey({ ...stroke, key: "z", code: "KeyW", ctrlKey: true })).toBe(true);
    expect(isUndoKey({ ...stroke, key: "w", code: "KeyZ", ctrlKey: true })).toBe(false);
    // Russian and Greek: the key where a US layout has Z.
    expect(isUndoKey({ ...stroke, key: "я", ctrlKey: true })).toBe(true);
    expect(isUndoKey({ ...stroke, key: "ζ", metaKey: true })).toBe(true);
    expect(isUndoKey({ ...stroke, key: "Я", ctrlKey: true, shiftKey: true })).toBe(false);
  });

  it("is asked for by the key where a US layout has Z when the key pressed is not ASCII", async () => {
    const nonAscii = fc
      .integer({ min: 0x80, max: 0x10ffff })
      .filter((point) => point < 0xd800 || point > 0xdfff)
      .map((point) => String.fromCodePoint(point));
    const ascii = fc
      .integer({ min: 0x20, max: 0x7e })
      .map((point) => String.fromCodePoint(point))
      .filter((key) => key.toLowerCase() !== "z");
    const code = fc.constantFrom("KeyZ", "KeyX", "KeyW", "KeyY", "Digit2", "Semicolon");
    const held = { ctrlKey: true, metaKey: false, shiftKey: false, altKey: false };
    await fc.assert(
      fc.property(nonAscii, code, (key, at) => {
        expect(isUndoKey({ ...held, key, code: at })).toBe(at === "KeyZ");
      }),
    );
    // A Latin layout's other keys, where a US layout has Z (Dvorak's ";", AZERTY's "w"): not Z.
    await fc.assert(
      fc.property(ascii, code, (key, at) => {
        expect(isUndoKey({ ...held, key, code: at })).toBe(false);
      }),
    );
  });
});
