// Which seat the player takes in a game against the computer: a seat (the first is 0) or a
// random one, drawn afresh for each game. The start screen offers it beside *Against the
// computer* (see docs/design/play-vs-computer.md), and the browser keeps it with the other
// choices (see `kept-setup.ts`); what is kept is untrusted, so it is parsed.

import type { Player } from "./engine";

/** The seat the player takes: a seat, counted from 0, or `"random"`. */
export type YouPlay = Player | "random";

/** The choice before any is made: the first seat. */
export const FIRST: YouPlay = 0;

const NAMES = ["First", "Second", "Third", "Fourth", "Fifth", "Sixth"];

/** What the start screen calls `choice`. */
export function youPlayName(choice: YouPlay): string {
  return choice === "random" ? "Random" : (NAMES[choice] ?? `Seat ${String(choice + 1)}`);
}

/** The choices offered with `players` players: each seat, then random. */
export function youPlayChoices(players: number): readonly YouPlay[] {
  return [...Array.from({ length: players }, (_, seat) => seat), "random"];
}

/** `choice` as the game takes it: a seat that does not exist (too few players) is the first. */
export function offered(choice: YouPlay, players: number): YouPlay {
  return choice === "random" || choice < players ? choice : FIRST;
}

/**
 * The seat the player takes in a game of `players` players: the choice, or with random, one
 * drawn from `draw` (as the game's seed is).
 */
export function seatOf(choice: YouPlay, players: number, draw: () => number): Player {
  const asked = offered(choice, players);
  return asked === "random" ? draw() % players : asked;
}

/** `choice` as kept in storage. */
export function youPlayText(choice: YouPlay): string {
  return String(choice);
}

/** The choice that `text` holds, or the first seat if it holds none. */
export function parseYouPlay(text: string): YouPlay {
  if (text === "random") {
    return "random";
  }
  return /^\d{1,2}$/.test(text) ? Number(text) : FIRST;
}
