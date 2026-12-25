// Whether the saved game, opened in this tab, is played in another tab too (docs/design/
// mobile-pwa.md, "Phone essentials: decided"). The tabs of the app talk over a BroadcastChannel
// (main.ts; none where the browser has none, and then nothing is told): a tab that opens the saved
// game (straight back into it, or by Resume) asks who plays it, and every tab that shows that game
// answers it, by its id. The tab that asked then says so in one line, and plays on: the last tab to
// save wins. The logic is a pure state machine (`step`); the channel is injected (`createPresence`).

import type { GameId } from "./play.svelte";
import { isGameId } from "./saved-game";

/** A tab's id: 64 random bits in hex, drawn as a game's id is (`drawGameId`). */
export type TabId = string;

/** What one tab tells the others. */
export type PresenceMessage =
  /** The tab `from` opened the game `game`: who else plays it? */
  | { readonly kind: "asking"; readonly game: GameId; readonly from: TabId }
  /** This tab plays the game `game`: the answer to the tab `to`, which asked. */
  | { readonly kind: "playing"; readonly game: GameId; readonly to: TabId };

/** Whether this tab was told that another plays its game. */
export type Told =
  /** It did not ask: the game started here, or the notice was dismissed. */
  | "unasked"
  /** It asked, and no tab has answered yet. */
  | "asked"
  /** Another tab plays the game too: the notice is shown. */
  | "elsewhere";

/** What this tab knows. */
export type Presence =
  /** No local game is shown here. */
  | { readonly kind: "away" }
  /** The local game `game` is shown here. */
  | { readonly kind: "playing"; readonly game: GameId; readonly told: Told };

/** What this tab learns, or does. */
export type PresenceEvent =
  /** The local game shown here is now `game`, if any (a change of mode). */
  | { readonly kind: "shown"; readonly game: GameId | undefined }
  /** The saved game `game` was opened here. */
  | { readonly kind: "opened"; readonly game: GameId }
  /** Another tab said `message`. */
  | { readonly kind: "heard"; readonly message: PresenceMessage }
  /** The player dismissed the notice. */
  | { readonly kind: "dismissed" };

/** A next state, and what to tell the other tabs, if anything. */
type Step = readonly [Presence, PresenceMessage | undefined];

/** The game shown in `presence`, if any. */
function playedIn(presence: Presence): GameId | undefined {
  switch (presence.kind) {
    case "away":
      return undefined;
    case "playing":
      return presence.game;
  }
}

/**
 * The next state of the tab `self` after `event`, and what to tell the other tabs. Only the tab
 * that asked about a game is told that another plays it; every tab that shows the game answers it.
 */
export function step(self: TabId, presence: Presence, event: PresenceEvent): Step {
  const game = playedIn(presence);
  switch (event.kind) {
    case "shown":
      if (event.game === game) {
        return [presence, undefined];
      }
      return [
        event.game === undefined
          ? { kind: "away" }
          : { kind: "playing", game: event.game, told: "unasked" },
        undefined,
      ];
    case "opened":
      return [
        { kind: "playing", game: event.game, told: "asked" },
        { kind: "asking", game: event.game, from: self },
      ];
    case "heard":
      return heard(self, presence, event.message);
    case "dismissed":
      // The question ends with the dismiss, even while its answers are on their way, so that a late
      // answer does not bring the notice back.
      return [presence.kind === "playing" ? { ...presence, told: "unasked" } : presence, undefined];
  }
}

/** The next state of the tab `self` after another tab said `message`. */
function heard(self: TabId, presence: Presence, message: PresenceMessage): Step {
  if (presence.kind !== "playing" || presence.game !== message.game) {
    return [presence, undefined];
  }
  switch (message.kind) {
    case "asking":
      return [presence, { kind: "playing", game: presence.game, to: message.from }];
    case "playing":
      // An answer to another tab's question is not one to this tab's.
      return [
        presence.told === "asked" && message.to === self
          ? { ...presence, told: "elsewhere" }
          : presence,
        undefined,
      ];
  }
}

/** Every kind of message. */
const MESSAGE_KINDS = ["asking", "playing"] as const satisfies readonly PresenceMessage["kind"][];

/**
 * The message that `data` is, if it is one: what comes over the channel is untrusted (another
 * page of the same site may use a channel of the same name).
 */
export function parsePresenceMessage(data: unknown): PresenceMessage | undefined {
  if (typeof data !== "object" || data === null) {
    return undefined;
  }
  const kind = MESSAGE_KINDS.find((known) => known === Reflect.get(data, "kind"));
  const game: unknown = Reflect.get(data, "game");
  if (kind === undefined || !isGameId(game)) {
    return undefined;
  }
  switch (kind) {
    case "asking": {
      const from: unknown = Reflect.get(data, "from");
      return isGameId(from) ? { kind, game, from } : undefined;
    }
    case "playing": {
      const to: unknown = Reflect.get(data, "to");
      return isGameId(to) ? { kind, game, to } : undefined;
    }
  }
}

/** The tab's presence, as the game screen shows it. */
export interface PresenceTracker {
  /** Whether another tab plays the game opened here: the notice is shown. */
  readonly elsewhere: boolean;
  send(event: PresenceEvent): void;
}

/** The presence of this tab, `self`, which tells the others with `post`. */
export function createPresence(
  self: TabId,
  post: (message: PresenceMessage) => void,
): PresenceTracker {
  let current = $state.raw<Presence>({ kind: "away" });

  return {
    get elsewhere() {
      return current.kind === "playing" && current.told === "elsewhere";
    },
    send(event) {
      const [next, message] = step(self, current, event);
      current = next;
      if (message !== undefined) {
        post(message);
      }
    },
  };
}
