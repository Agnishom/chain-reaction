// What the analysis panel says, in words (docs/design/analysis-mode.md): scores from the
// player's point of view, and why a position could not be analysed. Each function lists every
// case, so that a new kind of score or error in the interface is a compile error here.

import type { AnalysisError, Score } from "./engine";

/** The minus sign, which reads better beside a number than a hyphen. */
const MINUS = "\u2212";

/**
 * A score as the panel shows it, from the player's point of view: "wins in 2" or "loses in 3"
 * for a decided value (the moves count every player's, the one scored first), otherwise the
 * estimate as a signed number ("+4", "−2", "0").
 */
export function scoreText(score: Score): string {
  switch (score.kind) {
    case "won":
      return `wins in ${String(score.moves)}`;
    case "lost":
      return `loses in ${String(score.moves)}`;
    case "estimate":
      return score.value > 0
        ? `+${String(score.value)}`
        : score.value < 0
          ? `${MINUS}${String(-score.value)}`
          : "0";
  }
}

/** A score in words, for the accessible name of a move. */
export function scoreWords(score: Score): string {
  const moves = (count: number): string => `${String(count)} ${count === 1 ? "move" : "moves"}`;
  switch (score.kind) {
    case "won":
      return `you win within ${moves(score.moves)}`;
    case "lost":
      return `you lose within ${moves(score.moves)}`;
    case "estimate":
      return `estimate ${scoreText(score)}`;
  }
}

/** Whether a score is good, bad or even for the player, for its colour. */
export type Tone = "good" | "bad" | "even";

/** The tone of a score. */
export function toneOf(score: Score): Tone {
  switch (score.kind) {
    case "won":
      return "good";
    case "lost":
      return "bad";
    case "estimate":
      return score.value > 0 ? "good" : score.value < 0 ? "bad" : "even";
  }
}

/** Why a position could not be analysed, in words. */
export function analysisErrorText(error: AnalysisError): string {
  switch (error.kind) {
    case "setup":
      return "the engine does not accept this board";
    case "illegal":
      return `move ${String(error.index + 1)} of the line is not allowed`;
    case "gameOver":
      return "the game is over";
    case "notAPlayer":
      return "you are not a player of this game";
  }
}

/** The letters that name the columns of a board, as on a chessboard: more than the setup limits allow. */
const COLUMNS = "abcdefghijklmnopqrstuvwxyz";

/**
 * A cell's short name, as on a chessboard: its column as a letter, from "a" at the left, and its
 * row as a number, from 1 at the top ("b3" is the second column of the third row).
 */
export function cellName({ row, col }: { readonly row: number; readonly col: number }): string {
  return `${COLUMNS.charAt(col)}${String(row + 1)}`;
}
