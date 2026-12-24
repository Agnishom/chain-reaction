// Taking moves back in the analysis mode (docs/design/analysis-mode.md, the Undo bullet): one
// undo goes back to your previous turn, taking back your last move and every reply after it, and
// it can be repeated back to the first time you were to move. The game is then rebuilt by
// replaying the moves left through the engine (`play.rewind`), so it is exactly the earlier
// position.

import type { Player } from "./engine";

/**
 * How many of a game's moves are left when `you` take back your last move and the replies after
 * it, given the player who made each move, in order (`movers`, as the engine reported them): the
 * moves before your last one, after which you were to move. Undefined if you have not moved, so
 * that there is nothing to take back.
 */
export function undoneLength(movers: readonly Player[], you: Player): number | undefined {
  const last = movers.lastIndexOf(you);
  return last < 0 ? undefined : last;
}

/**
 * What a screen reader announces after an undo took back `taken` moves, leaving `left`, before
 * whose turn it is: the move to be made next, so that each undo in a row is announced, since each
 * leaves fewer moves (a live region says nothing when its text does not change).
 */
export function undoneAnnouncement(taken: number, left: number): string {
  return `Took back ${String(taken)} ${taken === 1 ? "move" : "moves"}, back to move ${String(left + 1)}.`;
}

/** A key pressed, as far as `isUndoKey` looks at it. */
export interface Keystroke {
  readonly key: string;
  readonly code: string;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly shiftKey: boolean;
  readonly altKey: boolean;
}

/**
 * Whether `stroke` is the key Z: the layout's Z, or, when the key pressed is not an ASCII character
 * (a Cyrillic or Greek letter, say), the key where a US layout has Z (`code`), as browsers do for
 * their own shortcuts. Otherwise the layout wins: AZERTY's Z, not its W where a US layout has Z.
 */
function isZ({ key, code }: Keystroke): boolean {
  const point = key.codePointAt(0);
  if (point !== undefined && point > 0x7f && key.length === (point > 0xffff ? 2 : 1)) {
    return code === "KeyZ";
  }
  return key.toLowerCase() === "z";
}

/** Whether `stroke` asks to undo: Ctrl+Z, or Cmd+Z on a Mac, without Shift (redo) or Alt. */
export function isUndoKey(stroke: Keystroke): boolean {
  return isZ(stroke) && (stroke.ctrlKey || stroke.metaKey) && !stroke.shiftKey && !stroke.altKey;
}
