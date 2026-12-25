// Tabs telling each other which game they play: a tab that opens a game is told exactly when
// another tab plays it too, and no other tab is told anything, whatever the tabs do and in whatever
// order their messages arrive.

import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { GameId } from "./play.svelte";
import {
  type Presence,
  type PresenceEvent,
  type PresenceMessage,
  type TabId,
  parsePresenceMessage,
  step,
} from "./presence.svelte";

const GAMES: readonly GameId[] = ["000000000000000a", "000000000000000b"];
const TABS = 3;
/** The tabs' ids. */
const ids: readonly TabId[] = ["00000000000000f0", "00000000000000f1", "00000000000000f2"];

/** What one of the tabs does, or the channel delivering one of the messages in flight. */
type Action =
  | { readonly kind: "show"; readonly tab: number; readonly game: GameId | undefined }
  | { readonly kind: "open"; readonly tab: number; readonly game: GameId }
  | { readonly kind: "dismiss"; readonly tab: number }
  | { readonly kind: "deliver"; readonly index: number };

const arbitraryTab = fc.nat({ max: TABS - 1 });
const arbitraryGame = fc.constantFrom(...GAMES);
const arbitraryAction: fc.Arbitrary<Action> = fc.oneof(
  fc.record({
    kind: fc.constant("show" as const),
    tab: arbitraryTab,
    game: fc.option(arbitraryGame, { nil: undefined }),
  }),
  fc.record({ kind: fc.constant("open" as const), tab: arbitraryTab, game: arbitraryGame }),
  fc.record({ kind: fc.constant("dismiss" as const), tab: arbitraryTab }),
  fc.record({ kind: fc.constant("deliver" as const), index: fc.nat() }),
);

/** The game a tab shows. */
function gameIn(presence: Presence): GameId | undefined {
  return presence.kind === "playing" ? presence.game : undefined;
}

/** Whether a tab says that another plays its game. */
function told(presence: Presence): boolean {
  return presence.kind === "playing" && presence.told === "elsewhere";
}

/**
 * Tabs that talk over a channel: each message is delivered to every other tab, when the action
 * `deliver` picks it (`immediate`: at once, in order).
 */
function tabs(immediate: boolean) {
  const states: Presence[] = Array.from({ length: TABS }, () => ({ kind: "away" }));
  const inFlight: { from: number; to: number; message: PresenceMessage }[] = [];
  /** For each game, the tabs that have shown it. */
  const shown = new Map<GameId, Set<number>>();
  /**
   * Whether each tab asked about the game it shows: it opened it, and has since neither dismissed
   * the notice nor shown another game.
   */
  const asked: boolean[] = Array.from({ length: TABS }, () => false);
  /** The game each tab shows, as it was told to. */
  const showing: (GameId | undefined)[] = Array.from({ length: TABS }, () => undefined);

  function deliver(index: number): void {
    const [letter] = inFlight.splice(index % Math.max(inFlight.length, 1), 1);
    if (letter !== undefined) {
      send(letter.to, { kind: "heard", message: letter.message });
    }
  }

  function send(tab: number, event: PresenceEvent): void {
    const [next, message] = step(ids[tab] ?? "", states[tab] ?? { kind: "away" }, event);
    states[tab] = next;
    const game = gameIn(next);
    if (game !== undefined) {
      shown.set(game, new Set([...(shown.get(game) ?? []), tab]));
    }
    if (message !== undefined) {
      for (let to = 0; to < TABS; to += 1) {
        if (to !== tab) {
          inFlight.push({ from: tab, to, message });
        }
      }
    }
    while (immediate && inFlight.length > 0) {
      deliver(0);
    }
  }

  return { states, inFlight, shown, asked, showing, send, deliver };
}

/** Plays `action` on `channel`. */
function act(channel: ReturnType<typeof tabs>, action: Action): void {
  switch (action.kind) {
    case "show":
      if (channel.showing[action.tab] !== action.game) {
        channel.asked[action.tab] = false;
      }
      channel.showing[action.tab] = action.game;
      channel.send(action.tab, { kind: "shown", game: action.game });
      break;
    case "open":
      channel.asked[action.tab] = true;
      channel.showing[action.tab] = action.game;
      channel.send(action.tab, { kind: "opened", game: action.game });
      break;
    case "dismiss":
      channel.asked[action.tab] = false;
      channel.send(action.tab, { kind: "dismissed" });
      break;
    case "deliver":
      channel.deliver(action.index);
      break;
  }
}

describe("presence", () => {
  it("tells a tab that another plays its game only if it asked, and another has shown it", async () => {
    await fc.assert(
      fc.property(fc.array(arbitraryAction, { maxLength: 40 }), (actions) => {
        const channel = tabs(false);
        for (const action of actions) {
          act(channel, action);
          channel.states.forEach((state, tab) => {
            const game = gameIn(state);
            if (told(state) && game !== undefined) {
              // Only the tab that opened the game is told, until it dismisses or moves on ...
              expect(channel.asked[tab]).toBe(true);
              // ... and only if another tab showed it.
              const others = [...(channel.shown.get(game) ?? [])].filter((other) => other !== tab);
              expect(others.length).toBeGreaterThan(0);
            }
          });
        }
      }),
    );
  });

  it(
    "tells a tab that opens a game another tab shows, once the messages arrive, until it " +
      "is dismissed or the tab shows another game",
    async () => {
      await fc.assert(
        fc.property(
          fc.array(arbitraryAction, { maxLength: 30 }),
          arbitraryTab,
          arbitraryGame,
          (before, tab, game) => {
            const channel = tabs(true);
            for (const action of before) {
              act(channel, action);
            }
            const others = channel.states.some(
              (state, other) => other !== tab && gameIn(state) === game,
            );
            const toldBefore = channel.states.map(told);
            channel.send(tab, { kind: "opened", game });
            expect(told(channel.states[tab] ?? { kind: "away" })).toBe(others);
            // The tabs that answered are told nothing.
            channel.states.forEach((state, other) => {
              if (other !== tab) {
                expect(told(state)).toBe(toldBefore[other]);
              }
            });
            // Showing the same game again changes nothing; dismissing, or another game, ends it.
            channel.send(tab, { kind: "shown", game });
            expect(told(channel.states[tab] ?? { kind: "away" })).toBe(others);
            channel.send(tab, { kind: "dismissed" });
            expect(told(channel.states[tab] ?? { kind: "away" })).toBe(false);
          },
        ),
      );
    },
  );

  it("reads only messages it sends, from whatever comes over the channel", async () => {
    await fc.assert(
      fc.property(
        fc.oneof(
          fc.anything(),
          fc.record({
            kind: fc.constantFrom("asking", "playing"),
            game: fc.oneof(fc.string(), fc.constantFrom(...GAMES)),
            from: fc.oneof(fc.string(), fc.constantFrom(...ids)),
          }),
          fc.record({
            kind: fc.constantFrom("asking", "playing"),
            game: fc.oneof(fc.string(), fc.constantFrom(...GAMES)),
            to: fc.oneof(fc.string(), fc.constantFrom(...ids)),
          }),
        ),
        (data) => {
          const message = parsePresenceMessage(data);
          if (message !== undefined) {
            expect(message).toEqual(data);
          }
        },
      ),
    );
    for (const message of GAMES.flatMap((game): PresenceMessage[] =>
      ids.flatMap((tab): PresenceMessage[] => [
        { kind: "asking", game, from: tab },
        { kind: "playing", game, to: tab },
      ]),
    )) {
      expect(parsePresenceMessage(structuredClone(message))).toEqual(message);
    }
  });
});
