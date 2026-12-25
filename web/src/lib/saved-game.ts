// The local game saved in this browser, so that a reload, a closed tab or a killed app loses
// nothing (docs/design/mobile-pwa.md, "Phone essentials: decided"; docs/design/online-resume.md,
// "As built: local games"). A hot-seat game or one against the computer is saved after every move
// (an undo included, back to no move) in one storage item (kept-setup.ts), with its mode: its id,
// and against the computer the seed, your seat and the display. The save is replaced only at the
// first move made here in the next local game (against the computer, yours), so that a mistaken
// Home, New game or Again loses nothing; hosts and guests never write it. It records whether the
// player left the game (for the start screen, or another game), and each tab records in its
// session which game it showed: a page opened again goes straight back into an unfinished game
// only if it showed that game when it went away, or, in a new session (a new tab, a killed app), if
// the player had not left it.
//
// The text is untrusted, as anything in storage, and `restoreGame` takes it whole or not at all: it
// reads it as JSON and checks each field's type, then asks that the record written again be exactly
// the text (so no field was defaulted, clamped or added, and no number written otherwise), that the
// save is not expired, and that the engine replays its moves.

import type { GameView, Player, Setup, Vertex } from "./engine";
import type { IconName } from "./icons";
import type { Display, GameId, LocalMode, Mode } from "./play.svelte";
import { setupText } from "./setup";

/**
 * The version of the saved game's text, its first field [tag:saved-game-format]: a JSON object,
 * its keys in this order, `version`, `game` (the id), `kind` ("hotSeat" or "computer"), against
 * the computer `seed`, `you` and `display`, then `setup` (as `setupText` writes it), `moves`,
 * `left` and `savedAt` (milliseconds since the epoch). A change of the format changes the version;
 * a save of another version is not restored. A change of the rules is not guarded: an old save
 * would replay under the new rules (the owner's choice).
 */
export const SAVED_VERSION = 1;

/** How long a save is kept: 7 days, after which it is passed over in silence. */
export const SAVED_TTL_MS = 7 * 24 * 60 * 60 * 1000;

/** A local game, as saved. */
export interface SavedGame {
  /** Its mode: its id, and against the computer the seed, your seat and the display. */
  readonly mode: LocalMode;
  readonly setup: Setup;
  /** The moves made, in order: none once every move was undone. */
  readonly moves: readonly Vertex[];
  /** Whether the player left the game, for the start screen or another game. */
  readonly left: boolean;
}

/**
 * The local game shown in `mode`, if one is: played, or reviewed from its end (the match keeps the
 * game a review was opened from). Online games are not local.
 */
export function localOf(mode: Mode): LocalMode | undefined {
  switch (mode.kind) {
    case "hotSeat":
    case "computer":
      return mode;
    case "review":
      return mode.back;
    case "start":
    case "opening":
    case "hosting":
    case "joining":
    case "guest":
    case "failed":
      return undefined;
  }
}

/** The id of the local game shown in `mode`, if one is (`localOf`). */
export function gameOf(mode: Mode): GameId | undefined {
  return localOf(mode)?.game;
}

/**
 * The save of the local game shown in `mode` (`localOf`), of `setup` after `history`, if one is
 * shown: online games are not saved here. Whether it is saved now is `keeping`'s choice.
 */
export function savedOf(
  mode: Mode,
  setup: Setup,
  history: readonly Vertex[],
): SavedGame | undefined {
  const local = localOf(mode);
  return local === undefined ? undefined : { mode: local, setup, moves: history, left: false };
}

/**
 * Whether a player at this device made one of the moves of the local game `mode`, made by
 * `movers` in order: any move of a hot-seat game, and against the computer, yours (the computer
 * moves on its own before your first turn, if you do not play first).
 */
export function movedHere(mode: LocalMode, movers: readonly Player[]): boolean {
  switch (mode.kind) {
    case "hotSeat":
      return movers.length > 0;
    case "computer":
      return movers.includes(mode.you);
  }
}

/** The text of `saved`, saved at `savedAt` [ref:saved-game-format]. */
export function savedText(saved: SavedGame, savedAt: number): string {
  const { mode } = saved;
  const against = ((): object => {
    switch (mode.kind) {
      case "hotSeat":
        return {};
      case "computer":
        return { seed: mode.seed, you: mode.you, display: mode.display };
    }
  })();
  return JSON.stringify({
    version: SAVED_VERSION,
    game: mode.game,
    kind: mode.kind,
    ...against,
    setup: setupText(saved.setup),
    moves: saved.moves,
    left: saved.left,
    savedAt,
  });
}

/** What the saved text gives back. */
export type Restored =
  /** Nothing is saved, or storage cannot be read. */
  | { readonly kind: "none" }
  /** The save is older than `SAVED_TTL_MS`: passed over in silence. */
  | { readonly kind: "expired" }
  /**
   * Something is saved that cannot be restored: not a save, a save of another version, or one
   * whose setup or moves the engine rejects.
   */
  | { readonly kind: "broken" }
  /** The game saved at `savedAt`; `over` if it is finished. */
  | {
      readonly kind: "saved";
      readonly game: SavedGame;
      readonly savedAt: number;
      readonly over: boolean;
    };

/** What `restoreGame` asks of the engine. */
export interface Restoring {
  /** The time now, in milliseconds since the epoch. */
  readonly now: number;
  /** The setup that a text writes, offered (`parseSetup`, with any defaults). */
  readonly setupOf: (text: string) => Setup;
  /** The views of the game of `setup` after each prefix of `moves`, if they are accepted. */
  readonly replay: (setup: Setup, moves: readonly Vertex[]) => readonly GameView[] | undefined;
}

/** Every kind of local game, as the text names them. */
const LOCAL_KINDS = ["hotSeat", "computer"] as const satisfies readonly LocalMode["kind"][];

/** Every display of a game against the computer. */
const DISPLAYS = ["game", "analysis"] as const satisfies readonly Display[];

/** The form of a game's id: 64 bits, in hex. */
const GAME_ID = /^[0-9a-f]{16}$/;

/** Whether `value` is a game's id. */
export function isGameId(value: unknown): value is GameId {
  return typeof value === "string" && GAME_ID.test(value);
}

/** A fresh id for a local game, from the browser's randomness: called at the edge (main.ts). */
export function drawGameId(): GameId {
  return Array.from(crypto.getRandomValues(new Uint32Array(2)), (word) =>
    word.toString(16).padStart(8, "0"),
  ).join("");
}

/** Whether `value` is a whole number in [0, `below`): a vertex, a seed or a seat. */
function isNatBelow(value: unknown, below: number): value is number {
  return typeof value === "number" && Number.isInteger(value) && 0 <= value && value < below;
}

/** The numbers that the engine takes as 32-bit words. */
const WORDS = 2 ** 32;

/** Whether `value` is a list of moves, each a 32-bit word (the engine's vertex). */
function isMoves(value: unknown): value is readonly Vertex[] {
  return Array.isArray(value) && value.every((vertex) => isNatBelow(vertex, WORDS));
}

/** The fields of `value`, if it is a JSON object. */
function fieldsOf(value: unknown): ReadonlyMap<string, unknown> | undefined {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? // A JSON object's fields are its own enumerable string keys.
      new Map(Object.entries(value as Record<string, unknown>))
    : undefined;
}

/** The mode of a save of `kind`, with its id `game`, for a game of `players`, if it is one. */
function modeOf(
  kind: unknown,
  game: GameId,
  fields: ReadonlyMap<string, unknown>,
  players: number,
): LocalMode | undefined {
  const known = LOCAL_KINDS.find((local) => local === kind);
  switch (known) {
    case "hotSeat":
      return { kind: known, game };
    case "computer": {
      const seed = fields.get("seed");
      const you = fields.get("you");
      const display = DISPLAYS.find((shown) => shown === fields.get("display"));
      return isNatBelow(seed, WORDS) && isNatBelow(you, players) && display !== undefined
        ? { kind: known, game, seed, you, display }
        : undefined;
    }
    case undefined:
      return undefined;
  }
}

/** The save that `json` holds, with its time, if every field has its type; not yet checked whole. */
function decode(
  json: unknown,
  setupOf: (text: string) => Setup,
): { readonly game: SavedGame; readonly savedAt: number } | undefined {
  const fields = fieldsOf(json);
  if (fields?.get("version") !== SAVED_VERSION) {
    return undefined;
  }
  const game = fields.get("game");
  const setup = fields.get("setup");
  const moves = fields.get("moves");
  const left = fields.get("left");
  const savedAt = fields.get("savedAt");
  if (
    !isGameId(game) ||
    typeof setup !== "string" ||
    !isMoves(moves) ||
    typeof left !== "boolean" ||
    !isNatBelow(savedAt, Number.MAX_SAFE_INTEGER)
  ) {
    return undefined;
  }
  const parsed = setupOf(setup);
  const mode = modeOf(fields.get("kind"), game, fields, parsed.players);
  return mode === undefined ? undefined : { game: { mode, setup: parsed, moves, left }, savedAt };
}

/** The JSON value that `text` writes, if it writes one. */
function parseJson(text: string): unknown {
  try {
    const value: unknown = JSON.parse(text);
    return value;
  } catch {
    return undefined;
  }
}

/**
 * The game that `text` saves, if it is a save written by `savedText` exactly, not expired at
 * `restoring.now` (a save from the future is taken), whose setup and moves the engine accepts.
 * Total: whatever the text, nothing throws.
 */
export function restoreGame(text: string, restoring: Restoring): Restored {
  if (text === "") {
    return { kind: "none" };
  }
  const decoded = decode(parseJson(text), restoring.setupOf);
  if (decoded === undefined || savedText(decoded.game, decoded.savedAt) !== text) {
    return { kind: "broken" };
  }
  if (restoring.now - decoded.savedAt > SAVED_TTL_MS) {
    return { kind: "expired" };
  }
  const last = restoring.replay(decoded.game.setup, decoded.game.moves)?.at(-1);
  return last === undefined
    ? { kind: "broken" }
    : { kind: "saved", ...decoded, over: last.status.kind === "over" };
}

/**
 * The later of two restorations, `stored` (from storage, which every tab writes) and `own` (this
 * page's copy of its last save, for when storage is blocked): a save over none, the newer of two
 * saves (`stored` if they tie); without a save, what storage gave.
 */
export function latest(stored: Restored, own: Restored): Restored {
  if (own.kind !== "saved") {
    return stored;
  }
  return stored.kind === "saved" && stored.savedAt >= own.savedAt ? stored : own;
}

/**
 * What a tab showed when it went away, as its session records it (`sessionStorage`, which a
 * reload keeps and a new tab or a killed app does not).
 */
export type Shown =
  /** Nothing is recorded: a new session. */
  | { readonly kind: "unknown" }
  /** The local game `game` was shown, or none (the start screen, an online game). */
  | { readonly kind: "known"; readonly game: GameId | undefined };

/** The record of a tab that shows the local game `game`, or none. */
export function shownText(game: GameId | undefined): string {
  return game ?? "none";
}

/** What `text` records: unknown if it is not a record that `shownText` writes (none is). */
export function parseShown(text: string): Shown {
  if (text === "none") {
    return { kind: "known", game: undefined };
  }
  return isGameId(text) ? { kind: "known", game: text } : { kind: "unknown" };
}

/**
 * The game that a page opened goes straight back into, if any: the saved game, if it is
 * unfinished and the player was in it when the page went away, as the tab recorded (`shown`), or,
 * without a record, if the player had not left it.
 */
export function reopened(restored: Restored, shown: Shown): SavedGame | undefined {
  if (restored.kind !== "saved" || restored.over) {
    return undefined;
  }
  const { game } = restored;
  switch (shown.kind) {
    case "unknown":
      return game.left ? undefined : game;
    case "known":
      return shown.game === game.mode.game ? game : undefined;
  }
}

/** What the start screen offers for the saved game: to resume it, or, finished, its review. */
export interface Offer {
  readonly kind: "resume" | "last";
  /** The icon of the game's mode, as the start screen's choices show it. */
  readonly icon: IconName;
  /** The name of the game's mode, as the start screen's choices name it: what the icon shows. */
  readonly name: string;
}

/** The icon of a local game's mode, as the start screen's choices show it. */
function iconOf(mode: LocalMode): IconName {
  switch (mode.kind) {
    case "hotSeat":
      return "here";
    case "computer":
      switch (mode.display) {
        case "game":
          return "computer";
        case "analysis":
          return "tree";
      }
  }
}

/** The name of a local game's mode, as the start screen's choices name it. */
function nameOf(mode: LocalMode): string {
  switch (mode.kind) {
    case "hotSeat":
      return "Hot-seat";
    case "computer":
      switch (mode.display) {
        case "game":
          return "Against the computer";
        case "analysis":
          return "Analyse against the computer";
      }
  }
}

/** What the start screen offers for what was restored, if anything. */
export function offerOf(restored: Restored): Offer | undefined {
  switch (restored.kind) {
    case "saved":
      return {
        kind: restored.over ? "last" : "resume",
        icon: iconOf(restored.game.mode),
        name: nameOf(restored.game.mode),
      };
    case "none":
    case "expired":
    case "broken":
      return undefined;
  }
}

/** A save: a game, and when it was saved. */
export interface Save {
  readonly game: SavedGame;
  /** Milliseconds since the epoch. */
  readonly savedAt: number;
}

/** The save in `restored`, if there is one of the game `game`. */
function saveOf(restored: Restored, game: GameId): Save | undefined {
  return restored.kind === "saved" && restored.game.mode.game === game
    ? { game: restored.game, savedAt: restored.savedAt }
    : undefined;
}

/** What a page does to the save, when what it shows changes. */
export interface Keeping {
  /** This page's copy of its last save, afterwards: it stands in for storage, if blocked. */
  readonly own: Save | undefined;
  /** What it writes to storage, if anything. */
  readonly store: Save | undefined;
}

/** What `keeping` is told. */
export interface Showing {
  /** The save in storage, read afresh: read only if needed. */
  readonly stored: () => Restored;
  /** This page's copy of its last save, if it saved one. */
  readonly own: Save | undefined;
  /** The save of the game shown, if any (`savedOf`). */
  readonly shown: SavedGame | undefined;
  /** The player who made each of its moves, in order (the match's `movers`). */
  readonly movers: readonly Player[];
  /** The time now, in milliseconds since the epoch. */
  readonly now: number;
}

/**
 * What becomes of the save when the page shows `shown`. The game shown is saved now if a player
 * here made one of its moves (`movedHere`), or if it is the game saved (in this page, or in
 * storage): an undo back to no move is saved, but a new game replaces nothing until a player here
 * moves in it, not even at the computer's first move. Otherwise, once the page has left the game
 * of its last save (for the start screen, or another game that does not replace it yet), that
 * game is marked left: the newer copy of it, this page's or storage's (whose moves another tab may
 * have saved since), at the time it was saved, so that a later save by another tab stays the
 * latest. Storage is marked only if it still holds that game.
 */
export function keeping({ stored, own, shown, movers, now }: Showing): Keeping {
  if (
    shown !== undefined &&
    (movedHere(shown.mode, movers) ||
      own?.game.mode.game === shown.mode.game ||
      saveOf(stored(), shown.mode.game) !== undefined)
  ) {
    const save = { game: shown, savedAt: now };
    return { own: save, store: save };
  }
  // Here the page shows no game of its last save's id.
  if (own === undefined || own.game.left) {
    return { own, store: undefined };
  }
  const there = saveOf(stored(), own.game.mode.game);
  const newer = there !== undefined && there.savedAt >= own.savedAt ? there : own;
  const marked = { game: { ...newer.game, left: true }, savedAt: newer.savedAt };
  return { own: marked, store: there === undefined ? undefined : marked };
}

/**
 * The save in storage, `stored`, marked not left, if it is of the game `game` that the page shows
 * and was marked left (by another tab that left it): what a page writes as it goes away (hidden,
 * or unloaded), so that a killed app goes straight back into the game it showed. The moves and the
 * time are storage's: the last tab to save wins.
 */
export function markedShown(stored: Restored, game: GameId | undefined): Save | undefined {
  const there = game === undefined ? undefined : saveOf(stored, game);
  return there?.game.left === true
    ? { game: { ...there.game, left: false }, savedAt: there.savedAt }
    : undefined;
}

/** A problem with saving games, reported in one line until dismissed. */
export type SaveNotice =
  /** Something is saved that cannot be restored. */
  | "unrestorable"
  /** Storage refused the game. */
  | "unsaved"
  /** The game opened here is played in another tab too. */
  | "elsewhere";

/** The line that reports `notice`. */
export function saveNoticeText(notice: SaveNotice): string {
  switch (notice) {
    case "unrestorable":
      return "The saved game could not be restored.";
    case "unsaved":
      return "The game could not be saved in this browser.";
    case "elsewhere":
      return "This game is open in another tab.";
  }
}
