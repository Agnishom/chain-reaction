// The saved game on the real engine: a save reads back as the game it saves, the parse takes a
// text only if it is exactly a save, a restored game is the game that was played, and the save
// follows the pages: the last game shown with a move made here, marked left once the page shows
// another, the latest save in every tab, and a page reopened goes back into the game it showed.
// These tests load the engine's WebAssembly module [ref:saved-game-format].

import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { Setup, Vertex } from "./engine";
import { loadEngine, replay } from "./engine";
import { arbitraryGame } from "./games.test-support";
import { createMatch } from "./match.svelte";
import { type MoveRequest, type MoveSource, localSeat } from "./moves.svelte";
import { createOnline } from "./online.svelte";
import type { Display, GameId, LocalMode, Mode } from "./play.svelte";
import {
  type Restored,
  SAVED_TTL_MS,
  type Save,
  type SavedGame,
  type Shown,
  drawGameId,
  gameOf,
  isGameId,
  keeping,
  latest,
  markedShown,
  offerOf,
  parseShown,
  reopened,
  restoreGame,
  savedOf,
  savedText,
  shownText,
} from "./saved-game";
import { parseSetup, setupText } from "./setup";
import type { Finished } from "./review";
import { DEFAULTS, arbitrarySetup } from "./setup.test-support";
// The module, inlined as a `data:` URL, since the tests run outside a browser. [ref:wasm-output]
import wasm from "./wasm/chain_reaction_wasm_bg.wasm?inline";

const { game, limits, boards } = await loadEngine("", wasm);

/** Two defaults that differ in every field: a field that takes its default shows. */
const OTHER_DEFAULTS: Setup = {
  rows: 3,
  cols: 4,
  players: 5,
  board: { kind: "hexagon" },
  endRule: { kind: "mostChips" },
};

/** Restores `text` at `now`, with the engine. */
function restore(text: string, now: number): Restored {
  return restoreGame(text, {
    now,
    setupOf: (setup) => parseSetup(setup, DEFAULTS, limits, boards),
    replay,
  });
}

const arbitraryId: fc.Arbitrary<GameId> = fc.stringMatching(/^[0-9a-f]{16}$/);

/** The mode of a local game of `players`. */
function arbitraryLocalMode(players: number): fc.Arbitrary<LocalMode> {
  return fc.oneof(
    fc.record({ kind: fc.constant("hotSeat" as const), game: arbitraryId }),
    fc.record({
      kind: fc.constant("computer" as const),
      game: arbitraryId,
      seed: fc.nat({ max: 2 ** 32 - 1 }),
      you: fc.nat({ max: players - 1 }),
      display: fc.constantFrom<Display>("game", "analysis"),
    }),
  );
}

/** A game played on the engine, of any setup the start screen offers (perhaps without a move). */
const arbitraryPlayed = arbitraryGame(game, arbitrarySetup, 12);

/** A save of a game played on the engine, with whether it is over, and its board's cells. */
const arbitrarySaved: fc.Arbitrary<{ saved: SavedGame; over: boolean; cells: number }> =
  arbitraryPlayed.chain(({ setup, moves, views }) =>
    fc.record({
      saved: fc.record({
        mode: arbitraryLocalMode(setup.players),
        setup: fc.constant(setup),
        moves: fc.constant(moves),
        left: fc.boolean(),
      }),
      over: fc.constant(views.at(-1)?.status.kind === "over"),
      cells: fc.constant(views[0]?.cells.length ?? 0),
    }),
  );

/** What a tab may have recorded of the game it showed. */
const arbitraryShown = (game: GameId): fc.Arbitrary<Shown> =>
  fc.constantFrom<Shown>(
    { kind: "unknown" },
    { kind: "known", game: undefined },
    { kind: "known", game },
    { kind: "known", game: game === "ffffffffffffffff" ? "0000000000000000" : "ffffffffffffffff" },
  );

/** A time, in milliseconds since the epoch. */
const arbitraryTime = fc.integer({ min: 0, max: 2 ** 45 });

describe("the saved game", () => {
  it("reads back as the game it saves, while it is not expired", async () => {
    await fc.assert(
      fc.property(
        arbitrarySaved,
        arbitraryTime,
        fc.integer({ min: -(2 ** 40), max: SAVED_TTL_MS }),
        ({ saved, over }, savedAt, age) => {
          const restored = restore(savedText(saved, savedAt), savedAt + age);
          expect(restored).toEqual({ kind: "saved", game: saved, savedAt, over });
          // The start screen offers to resume it, or its review once it is over.
          expect(offerOf(restored)?.kind).toBe(over ? "last" : "resume");
        },
      ),
    );
  });

  it("expires, in silence, once older than its time to live", async () => {
    await fc.assert(
      fc.property(
        arbitrarySaved,
        arbitraryTime,
        fc.integer({ min: 1, max: 2 ** 40 }),
        ({ saved }, savedAt, late) => {
          expect(restore(savedText(saved, savedAt), savedAt + SAVED_TTL_MS + late)).toEqual({
            kind: "expired",
          });
        },
      ),
    );
  });

  /** A save's fields, changed by `change`, written as JSON again. */
  const changed = (saved: SavedGame, change: (fields: Record<string, unknown>) => void): string => {
    const fields = JSON.parse(savedText(saved, 1000)) as Record<string, unknown>;
    change(fields);
    return JSON.stringify(fields);
  };

  /** A text that may be a save, a save changed, or anything else. */
  const arbitraryText: fc.Arbitrary<string> = fc.oneof(
    fc.string(),
    fc.json(),
    arbitrarySaved.map(({ saved }) => savedText(saved, 1000)),
    fc
      .tuple(arbitrarySaved, fc.string(), fc.jsonValue())
      .map(([{ saved }, key, value]) => changed(saved, (fields) => (fields[key] = value))),
    fc
      .tuple(arbitrarySaved, fc.jsonValue())
      .chain(([{ saved }, value]) =>
        fc
          .constantFrom(
            "version",
            "game",
            "kind",
            "seed",
            "you",
            "display",
            "setup",
            "moves",
            "left",
            "savedAt",
          )
          .map((key) => changed(saved, (fields) => (fields[key] = value))),
      ),
    fc.tuple(arbitrarySaved, fc.nat()).map(([{ saved }, index]) =>
      changed(saved, (fields) => {
        const keys = Object.keys(fields);
        Reflect.deleteProperty(fields, keys[index % keys.length] ?? "");
      }),
    ),
  );

  it("is taken only if it is exactly a save whose moves the engine replays; nothing throws", async () => {
    await fc.assert(
      fc.property(arbitraryText, (text) => {
        const restored = restore(text, 1000);
        switch (restored.kind) {
          case "saved":
            expect(savedText(restored.game, restored.savedAt)).toBe(text);
            expect(replay(restored.game.setup, restored.game.moves)).toBeDefined();
            break;
          case "none":
            expect(text).toBe("");
            break;
          case "expired":
          case "broken":
            break;
        }
      }),
    );
  });

  it("is broken when a field is changed in a way the format does not allow", async () => {
    await fc.assert(
      fc.property(arbitrarySaved, ({ saved, cells }) => {
        const { players } = saved.setup;
        // Each change, and the bounds first among them: one past the last seat, seed and cell.
        const mutations: readonly ((fields: Record<string, unknown>) => void)[] = [
          (fields) => (fields.you = players),
          (fields) => (fields.seed = 2 ** 32),
          (fields) => (fields.moves = [...saved.moves, cells]),
          (fields) => (fields.version = 2),
          (fields) => (fields.extra = 1),
          (fields) => (fields.moves = [-1]),
          (fields) => (fields.moves = [1.5]),
          (fields) => (fields.moves = [2 ** 32]),
          (fields) => (fields.moves = ["3"]),
          (fields) => (fields.you = -1),
          (fields) => (fields.seed = -1),
          (fields) => (fields.display = "panel"),
          (fields) => (fields.kind = "guest"),
          (fields) => (fields.game = "not an id"),
          (fields) => (fields.left = 0),
          (fields) => (fields.savedAt = "1000"),
          (fields) => (fields.setup = `${String(fields.setup)}&rows=99`),
          (fields) => (fields.setup = "rows=99"),
          (fields) => (fields.setup = "rows=4&cols=4&players=2&board=classic&rule=elimination&x=1"),
        ];
        const computer: SavedGame = {
          ...saved,
          mode: { kind: "computer", game: "0123456789abcdef", seed: 1, you: 0, display: "game" },
        };
        // The save as it is reads back, so that each change is what breaks it.
        expect(
          restore(
            changed(computer, () => undefined),
            1000,
          ).kind,
        ).toBe("saved");
        for (const mutation of mutations) {
          expect(restore(changed(computer, mutation), 1000).kind).toBe("broken");
        }
      }),
      { numRuns: 50 },
    );
  });

  it("is broken when it is not JSON, or not written as the format writes it", async () => {
    expect(restore("{", 1000).kind).toBe("broken");
    await fc.assert(
      fc.property(arbitrarySaved, ({ saved }) => {
        const text = savedText(saved, 1000);
        expect(restore(` ${text}`, 1000).kind).toBe("broken");
        expect(restore(JSON.stringify(JSON.parse(text), null, 1), 1000).kind).toBe("broken");
      }),
    );
  });

  it("writes every setup the engine accepts, as the engine reports it, so that it reads back", async () => {
    await fc.assert(
      fc.property(arbitrarySetup, (setup) => {
        fc.pre(game.restart(setup).kind === "started");
        const accepted = game.setup();
        // No field falls back to a default: the defaults differ in every field.
        for (const defaults of [DEFAULTS, OTHER_DEFAULTS]) {
          const parsed = parseSetup(setupText(accepted), defaults, limits, boards);
          expect(parsed).toEqual(accepted);
          expect(setupText(parsed)).toBe(setupText(accepted));
        }
      }),
    );
  });

  it("restores the game that was played: the same position, history and player asked", async () => {
    const { game: other } = await loadEngine("", wasm);
    /** A match on `handle` whose seats play `moves` in turn, then wait; and what each was asked. */
    const matchOf = (handle: typeof game, moves: readonly Vertex[]) => {
      const asked: MoveRequest[] = [];
      let next = 0;
      const seat: MoveSource = (request) => {
        asked.push(request);
        const vertex = moves[next];
        next += 1;
        return vertex === undefined ? new Promise(() => undefined) : Promise.resolve(vertex);
      };
      const match = createMatch({
        game: handle,
        seat: () => seat,
        motion: () => "reduced",
        sleep: () => Promise.resolve(),
        shown: () => Promise.resolve(),
      });
      return { match, asked };
    };
    const overIn = (match: ReturnType<typeof createMatch>): boolean => match.phase.kind === "over";
    const settled = async (done: () => boolean): Promise<void> => {
      for (let i = 0; i < 1000 && !done(); i += 1) {
        await new Promise((resolve) => setTimeout(resolve, 0));
      }
    };
    await fc.assert(
      fc.property(arbitraryPlayed, async ({ setup, moves }) => {
        const played = matchOf(game, moves);
        played.match.newGame(setup, []);
        await settled(
          () =>
            played.match.history.length === moves.length &&
            (overIn(played.match) || played.asked.length > moves.length),
        );
        const restored = matchOf(other, []);
        restored.match.newGame(setup, moves);
        await settled(() => overIn(restored.match) || restored.asked.length > 0);
        expect(restored.match.view).toEqual(played.match.view);
        expect(restored.match.history).toEqual(played.match.history);
        expect(restored.match.movers).toEqual(played.match.movers);
        expect(restored.match.phase).toEqual(played.match.phase);
        expect(restored.match.last).toEqual(played.match.last);
        expect(restored.asked.at(-1)).toEqual(
          overIn(played.match) ? undefined : played.asked.at(-1),
        );
      }),
      { numRuns: 30 },
    );
  });

  it("draws ids that the format takes", () => {
    for (let i = 0; i < 100; i += 1) {
      expect(isGameId(drawGameId())).toBe(true);
    }
  });
});

describe("the save of what the page shows", () => {
  const setup = DEFAULTS;
  /** A trivial online session, which never reports anything. */
  const online = createOnline(
    {
      next: () => new Promise(() => undefined),
      submit: () => Promise.resolve({ kind: "accepted" }),
      close: () => Promise.resolve(),
    },
    localSeat(),
    { kind: "hosting" },
  );
  const local: LocalMode = { kind: "hotSeat", game: "00000000000000aa" };
  const finished: Finished = {
    setup,
    moves: [0],
    movers: [0],
    end: { kind: "eliminated", winner: 0 },
  };
  const modes: readonly Mode[] = [
    { kind: "start" },
    local,
    { kind: "computer", game: "00000000000000bb", seed: 7, you: 1, display: "analysis" },
    { kind: "opening" },
    { kind: "hosting", online, link: "", qr: undefined },
    { kind: "joining", ticket: "t" },
    { kind: "guest", online, ticket: "t" },
    { kind: "failed", failure: { kind: "open", error: { kind: "offline" } } },
    { kind: "review", game: finished, you: 0, back: local },
    { kind: "review", game: finished, you: 0, back: undefined },
  ];

  it("is of a local game, played or reviewed from its end, and of nothing else", async () => {
    await fc.assert(
      fc.property(
        fc.constantFrom(...modes),
        fc.array(fc.nat({ max: 53 }), { maxLength: 4 }),
        (mode, history) => {
          const saved = savedOf(mode, setup, history);
          const shown = gameOf(mode);
          if (shown === undefined) {
            // Online games and the start screen leave the save as it is.
            expect(saved).toBeUndefined();
          } else {
            expect(saved?.mode.game).toBe(shown);
            expect(saved?.moves).toBe(history);
            expect(saved?.left).toBe(false);
          }
        },
      ),
    );
  });

  /**
   * What the player does in one of the tabs (a new game: hot-seat, without `you`, or against the
   * computer, as `you`; a move, by whoever is to move, the computer included), or storage starting
   * or ceasing to refuse writes.
   */
  type Action =
    | { readonly kind: "newGame"; readonly tab: number; readonly you: number | undefined }
    | {
        readonly kind: "move" | "undo" | "home" | "resume" | "hide";
        readonly tab: number;
      }
    | { readonly kind: "refuse"; readonly refuse: boolean };

  const TABS = 2;

  /** The players of every game, who move in turn: against the computer, you are one of them. */
  const PLAYERS = 2;

  /** Who made each of `moves`, in turn. */
  const moversOf = (moves: readonly Vertex[]): number[] => moves.map((_, i) => i % PLAYERS);

  /** Runs enough to reach the rarer sequences (a refused write, then Home, in the same game). */
  const RUNS = { numRuns: 300 };

  /** The actions of the tabs; with `refusals`, storage may refuse writes for a while. */
  const arbitraryActions = (refusals: boolean): fc.Arbitrary<Action[]> =>
    fc.array(
      fc.oneof(
        {
          weight: 1,
          arbitrary: fc.record({
            kind: fc.constant("newGame" as const),
            tab: fc.nat({ max: TABS - 1 }),
            you: fc.option(fc.nat({ max: PLAYERS - 1 }), { nil: undefined }),
          }),
        },
        {
          weight: 5,
          arbitrary: fc.record({
            kind: fc.constantFrom(
              "move" as const,
              "move" as const,
              "move" as const,
              "undo" as const,
              "home" as const,
              "resume" as const,
              "hide" as const,
            ),
            tab: fc.nat({ max: TABS - 1 }),
          }),
        },
        {
          weight: 1,
          arbitrary: fc.record({
            kind: fc.constant("refuse" as const),
            refuse: refusals ? fc.boolean() : fc.constant(false),
          }),
        },
      ),
      { maxLength: 40, size: "medium" },
    );

  /**
   * A page: the game it shows (its id, your seat against the computer, and its moves), its own
   * copy, and its session's record.
   */
  interface Page {
    shown:
      | { readonly game: GameId; readonly you: number | undefined; readonly moves: Vertex[] }
      | undefined;
    own: Save | undefined;
    record: string;
    /** The last save this page made. */
    last: Save | undefined;
  }

  /** What a save in storage, or a page's copy, gives back (none of these games is over). */
  const restoredOf = (save: Save | undefined): Restored =>
    save === undefined
      ? { kind: "none" }
      : { kind: "saved", game: save.game, savedAt: save.savedAt, over: false };

  /**
   * Tabs that share one storage, each doing what App and main.ts do: after each action of a tab,
   * it records the game it shows and keeps the save (`keeping`); hidden, it confirms the game it
   * shows (`markedShown`); Resume opens its last game. `check` runs after every action.
   */
  function play(
    actions: readonly Action[],
    check: (world: {
      readonly action: Action;
      readonly tabs: readonly Page[];
      readonly stored: Save | undefined;
      readonly refusing: boolean;
      /** Every save of a game shown, by its time, which is its identity. */
      readonly saves: ReadonlyMap<number, Save>;
      /** The last save made, by any tab. */
      readonly latestSave: Save | undefined;
      readonly lastGame: (page: Page) => Restored;
    }) => void,
  ): void {
    const tabs: Page[] = Array.from({ length: TABS }, () => ({
      shown: undefined,
      own: undefined,
      // Each opens on the start screen, which it records at once.
      record: shownText(undefined),
      last: undefined,
    }));
    let stored: Save | undefined;
    let refusing = false;
    let now = 0;
    let ids = 0;
    let latestSave: Save | undefined;
    const saves = new Map<number, Save>();
    /** The games in which a player here has made a move. */
    const moved = new Set<GameId>();
    const lastGame = (page: Page): Restored => latest(restoredOf(stored), restoredOf(page.own));
    const write = (save: Save): void => {
      if (!refusing) {
        stored = save;
      }
    };
    for (const action of actions) {
      now += 1;
      const page = action.kind === "refuse" ? undefined : tabs[action.tab];
      switch (action.kind) {
        case "refuse":
          refusing = action.refuse;
          break;
        case "newGame":
          ids += 1;
          // An id of the format, as `drawGameId` draws them.
          if (page !== undefined) {
            page.shown = { game: ids.toString(16).padStart(16, "0"), you: action.you, moves: [] };
          }
          break;
        case "move":
          if (page?.shown !== undefined) {
            // Against the computer, only your moves are made here.
            const mover = page.shown.moves.length % PLAYERS;
            if (page.shown.you === undefined || page.shown.you === mover) {
              moved.add(page.shown.game);
            }
            page.shown.moves.push(page.shown.moves.length);
          }
          break;
        case "undo":
          page?.shown?.moves.pop();
          break;
        case "home":
          if (page !== undefined) {
            page.shown = undefined;
          }
          break;
        case "resume": {
          const last = page === undefined ? { kind: "none" as const } : lastGame(page);
          if (page !== undefined && page.shown === undefined && last.kind === "saved") {
            const { mode } = last.game;
            page.shown = {
              game: mode.game,
              you: mode.kind === "computer" ? mode.you : undefined,
              moves: [...last.game.moves],
            };
          }
          break;
        }
        case "hide": {
          const confirmed = markedShown(restoredOf(stored), page?.shown?.game);
          if (confirmed !== undefined) {
            write(confirmed);
          }
          break;
        }
      }
      if (page !== undefined && action.kind !== "hide") {
        const mode: Mode =
          page.shown === undefined
            ? { kind: "start" }
            : page.shown.you === undefined
              ? { kind: "hotSeat", game: page.shown.game }
              : {
                  kind: "computer",
                  game: page.shown.game,
                  seed: 0,
                  you: page.shown.you,
                  display: "game",
                };
        page.record = shownText(gameOf(mode));
        const moves = [...(page.shown?.moves ?? [])];
        const shown = savedOf(mode, setup, moves);
        const kept = keeping({
          stored: () => restoredOf(stored),
          own: page.own,
          shown,
          movers: moversOf(moves),
          now,
        });
        // A game shown is saved now exactly if a player here has made a move in it (an undo back
        // to none included): a new game replaces nothing until then, not even at the computer's
        // first move, so that a mistaken New game or Again loses nothing.
        const saving = shown !== undefined && moved.has(shown.mode.game);
        expect(kept.own?.savedAt === now).toBe(saving);
        if (saving) {
          expect(kept.own).toEqual({ game: shown, savedAt: now });
          expect(kept.store).toEqual(kept.own);
          saves.set(now, { game: shown, savedAt: now });
          latestSave = kept.own;
          page.last = kept.own;
        }
        // A mark keeps the time of the save it marks.
        expect(kept.store === undefined || saves.has(kept.store.savedAt)).toBe(true);
        page.own = kept.own;
        if (kept.store !== undefined) {
          write(kept.store);
        }
      }
      check({ action, tabs, stored, refusing, saves, latestSave, lastGame });
    }
  }

  /** The id and moves of a save, which a mark (left or not) does not change. */
  const played = (save: { readonly game: SavedGame } | undefined) =>
    save === undefined ? undefined : { game: save.game.mode.game, moves: save.game.moves };

  it(
    "is the last game of each page in which a player here moved, marked left exactly while the " +
      "page shows no game of its id",
    async () => {
      await fc.assert(
        fc.property(arbitraryActions(true), (actions) => {
          play(actions, ({ tabs, saves }) => {
            for (const page of tabs) {
              if (page.own !== undefined) {
                // The page's copy is a save made, by it or by another tab (marked left with the
                // moves storage holds), no older than its own last.
                expect(played(page.own)).toEqual(played(saves.get(page.own.savedAt)));
                expect(page.own.savedAt).toBeGreaterThanOrEqual(page.last?.savedAt ?? 0);
                expect(page.own.game.left).toBe(page.shown?.game !== page.own.game.mode.game);
              }
            }
          });
        }),
        RUNS,
      );
    },
  );

  it("is, in every tab, the last save made in any tab", async () => {
    await fc.assert(
      fc.property(arbitraryActions(false), (actions) => {
        play(actions, ({ tabs, latestSave, lastGame }) => {
          for (const page of tabs) {
            const last = lastGame(page);
            expect(last.kind === "saved" ? played(last) : undefined).toEqual(played(latestSave));
          }
        });
      }),
      RUNS,
    );
  });

  it("is, where storage refuses writes, never older than the tab's own last save", async () => {
    await fc.assert(
      fc.property(arbitraryActions(true), (actions) => {
        play(actions, ({ tabs, saves, lastGame }) => {
          for (const page of tabs) {
            const last = lastGame(page);
            if (page.last !== undefined) {
              expect(last.kind).toBe("saved");
            }
            if (last.kind === "saved") {
              expect(played(last)).toEqual(played(saves.get(last.savedAt)));
              expect(last.savedAt).toBeGreaterThanOrEqual(page.last?.savedAt ?? 0);
            }
          }
        });
      }),
      RUNS,
    );
  });

  it(
    "brings a reloaded tab back into the game it showed, and no other; a killed app, into the " +
      "game a tab showed as it was hidden",
    async () => {
      await fc.assert(
        fc.property(arbitraryActions(true), (actions) => {
          play(actions, ({ action, tabs, stored, refusing }) => {
            for (const page of tabs) {
              // A reload keeps the session's record.
              const reloaded = reopened(restoredOf(stored), parseShown(page.record));
              const back = stored !== undefined && page.shown?.game === stored.game.mode.game;
              expect(reloaded?.mode.game).toBe(back ? page.shown?.game : undefined);
            }
            if (action.kind === "hide" && !refusing) {
              // A killed app has no session: the save says whether the player was in the game.
              const page = tabs[action.tab];
              const killed = reopened(restoredOf(stored), { kind: "unknown" });
              if (stored !== undefined && page?.shown?.game === stored.game.mode.game) {
                expect(killed?.mode.game).toBe(page.shown.game);
              }
            }
          });
        }),
        RUNS,
      );
    },
  );

  it("goes straight back only into an unfinished game the tab was in when it went away", async () => {
    await fc.assert(
      fc.property(
        arbitrarySaved.chain(({ saved, over }) =>
          fc.tuple(fc.constant(saved), fc.constant(over), arbitraryShown(saved.mode.game)),
        ),
        ([saved, over, shown]) => {
          const restored: Restored = { kind: "saved", game: saved, savedAt: 0, over };
          const back = ((): boolean => {
            switch (shown.kind) {
              case "unknown":
                // A new session: the save says whether the player was in the game.
                return !saved.left;
              case "known":
                // The tab recorded the game it showed.
                return shown.game === saved.mode.game;
            }
          })();
          expect(reopened(restored, shown)).toEqual(!over && back ? saved : undefined);
          for (const kind of ["none", "expired", "broken"] as const) {
            expect(reopened({ kind }, shown)).toBeUndefined();
          }
        },
      ),
    );
  });

  it("reads back a tab's record of the game it showed, and nothing else", async () => {
    await fc.assert(
      fc.property(fc.option(arbitraryId, { nil: undefined }), fc.string(), (game, text) => {
        expect(parseShown(shownText(game))).toEqual({ kind: "known", game });
        const parsed = parseShown(text);
        if (parsed.kind === "known") {
          expect(shownText(parsed.game)).toBe(text);
        }
      }),
    );
    expect(parseShown("")).toEqual({ kind: "unknown" });
  });

  it("confirms only the save of the game shown, marked left, keeping its moves and time", async () => {
    await fc.assert(
      fc.property(arbitrarySaved, arbitraryId, arbitraryTime, ({ saved }, other, savedAt) => {
        const stored: Restored = { kind: "saved", game: saved, savedAt, over: false };
        expect(markedShown(stored, saved.mode.game)).toEqual(
          saved.left ? { game: { ...saved, left: false }, savedAt } : undefined,
        );
        expect(markedShown(stored, undefined)).toBeUndefined();
        fc.pre(other !== saved.mode.game);
        expect(markedShown(stored, other)).toBeUndefined();
        for (const kind of ["none", "expired", "broken"] as const) {
          expect(markedShown({ kind }, saved.mode.game)).toBeUndefined();
        }
      }),
    );
  });

  it("is the newer of storage's and the page's own, a save before none", async () => {
    const arbitraryRestored: fc.Arbitrary<Restored> = fc.oneof(
      fc.constantFrom<Restored>({ kind: "none" }, { kind: "expired" }, { kind: "broken" }),
      fc.tuple(arbitrarySaved, arbitraryTime).map(([{ saved, over }, savedAt]): Restored => ({
        kind: "saved",
        game: saved,
        savedAt,
        over,
      })),
    );
    await fc.assert(
      fc.property(arbitraryRestored, arbitraryRestored, (stored, own) => {
        const chosen = latest(stored, own);
        const saves = [stored, own].flatMap((r) => (r.kind === "saved" ? [r.savedAt] : []));
        if (saves.length === 0) {
          // Without a save, what storage says: a broken save is still reported.
          expect(chosen).toBe(stored);
        } else {
          expect(chosen.kind === "saved" ? chosen.savedAt : undefined).toBe(Math.max(...saves));
        }
      }),
    );
  });
});
