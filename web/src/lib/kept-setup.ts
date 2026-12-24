// The start screen's last choices (the setup, and which seat the player takes against the computer), kept in the browser's storage for the next visit, since the
// URL carries no setup. Storage may be missing or refuse to work (a private window, blocked site
// data, a full quota), and what it holds is untrusted: it is read as text and parsed by
// `parseSetup` (see `setup.ts`), which falls back to the defaults field by field.

import type { Setup } from "./engine";
import { setupText } from "./setup";
import { type YouPlay, youPlayText } from "./you-play";

/** The storage item that holds the setup. */
const ITEM = "chain-reaction.setup";

/**
 * The setup kept in `storage` (read only inside this function, since merely reading
 * `window.localStorage` may throw), as text; empty, so that every field takes its default, if
 * none can be read.
 */
export function keptSetupText(storage: () => Storage): string {
  try {
    return storage().getItem(ITEM) ?? "";
  } catch {
    return "";
  }
}

/** Keeps `setup` in `storage`, if it can be kept. */
export function keepSetup(storage: () => Storage, setup: Setup): void {
  try {
    storage().setItem(ITEM, setupText(setup));
  } catch {
    // No storage: the next visit starts from the defaults.
  }
}

/** The storage item that holds the seat the player takes against the computer. */
const YOU_PLAY_ITEM = "chain-reaction.you-play";

/** The seat kept in `storage`, as text; empty if none can be read. */
export function keptYouPlayText(storage: () => Storage): string {
  try {
    return storage().getItem(YOU_PLAY_ITEM) ?? "";
  } catch {
    return "";
  }
}

/** Keeps `choice` in `storage`, if it can be kept. */
export function keepYouPlay(storage: () => Storage, choice: YouPlay): void {
  try {
    storage().setItem(YOU_PLAY_ITEM, youPlayText(choice));
  } catch {
    // No storage: the next visit starts from the first seat.
  }
}
