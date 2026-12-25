// The start screen's last choices (the setup, which seat the player takes against the computer,
// and whether reactions are previewed), kept in the browser's storage for the next visit, since
// the URL carries no setup; and the last local game, saved (saved-game.ts), with, per tab in
// `sessionStorage`, which local game the tab shows (saved-game.ts `Shown`). Storage may be missing
// or refuse to work (a private window, blocked site data, a full quota), and what it holds is
// untrusted: it is read as text and parsed (the setup by `parseSetup` in `setup.ts`, which falls
// back to the defaults field by field; the game by `restoreGame`, which takes it whole or not at
// all). The item `chain-reaction.online-game` is reserved for the saved online game
// (docs/design/online-resume.md).

import type { Setup } from "./engine";
import { previewText } from "./preview";
import { setupText } from "./setup";
import { type YouPlay, youPlayText } from "./you-play";

/**
 * The text kept in `storage` under `item` (read only inside this function, since merely reading
 * `window.localStorage` may throw); empty, so that the choice takes its default, if none can be
 * read.
 */
function keptText(storage: () => Storage, item: string): string {
  try {
    return storage().getItem(item) ?? "";
  } catch {
    return "";
  }
}

/**
 * Keeps `text` in `storage` under `item`, if it can be kept (otherwise the next visit starts from
 * the default); whether it was kept.
 */
function keepText(storage: () => Storage, item: string, text: string): boolean {
  try {
    storage().setItem(item, text);
    return true;
  } catch {
    // No storage: the next visit starts from the default.
    return false;
  }
}

/** The storage item that holds the setup. */
const SETUP_ITEM = "chain-reaction.setup";

/** The setup kept in `storage`, as text; empty, so that every field takes its default, if none. */
export function keptSetupText(storage: () => Storage): string {
  return keptText(storage, SETUP_ITEM);
}

/** Keeps `setup` in `storage`, if it can be kept. */
export function keepSetup(storage: () => Storage, setup: Setup): void {
  keepText(storage, SETUP_ITEM, setupText(setup));
}

/** The storage item that holds the seat the player takes against the computer. */
const YOU_PLAY_ITEM = "chain-reaction.you-play";

/** The seat kept in `storage`, as text; empty if none can be read. */
export function keptYouPlayText(storage: () => Storage): string {
  return keptText(storage, YOU_PLAY_ITEM);
}

/** Keeps `choice` in `storage`, if it can be kept. */
export function keepYouPlay(storage: () => Storage, choice: YouPlay): void {
  keepText(storage, YOU_PLAY_ITEM, youPlayText(choice));
}

/** The storage item that holds whether reactions are previewed. */
const PREVIEW_ITEM = "chain-reaction.preview";

/** Whether reactions are previewed, as kept in `storage`, as text; empty if none can be read. */
export function keptPreviewText(storage: () => Storage): string {
  return keptText(storage, PREVIEW_ITEM);
}

/** Keeps whether reactions are previewed in `storage`, if it can be kept. */
export function keepPreview(storage: () => Storage, enabled: boolean): void {
  keepText(storage, PREVIEW_ITEM, previewText(enabled));
}

/** The storage item that holds the saved game [ref:saved-game-format]. */
const GAME_ITEM = "chain-reaction.game";

/** The saved game kept in `storage`, as text; empty if none can be read. */
export function keptGameText(storage: () => Storage): string {
  return keptText(storage, GAME_ITEM);
}

/** Keeps `text`, a saved game, in `storage`, if it can be kept; whether it was kept. */
export function keepGameText(storage: () => Storage, text: string): boolean {
  return keepText(storage, GAME_ITEM, text);
}

/** The session's item that records which local game the tab shows (saved-game.ts `shownText`). */
const SHOWN_ITEM = "chain-reaction.shown";

/** Which local game the tab showed last, as `session` records it; empty if nothing can be read. */
export function keptShownText(session: () => Storage): string {
  return keptText(session, SHOWN_ITEM);
}

/** Records in `session` which local game the tab shows (`text`), if it can. */
export function keepShownText(session: () => Storage, text: string): void {
  keepText(session, SHOWN_ITEM, text);
}
