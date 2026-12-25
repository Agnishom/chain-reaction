// What the analysis panel says, in words (docs/design/analysis-mode.md): scores from the
// player's point of view, and why a position could not be analysed. Each function lists every
// case, so that a new kind of score or error in the interface is a compile error here.

import type { AnalysisError, Effect, Refusal, Score, Spread } from "./engine";
import { type Rating, isBest } from "./review";

/** The minus sign, which reads better beside a number than a hyphen. */
const MINUS = "\u2212";

/**
 * A score as the panel shows it, from the player's point of view: "wins in 2" or "loses in 3"
 * for a decided value (the moves count every player's, the one scored first), otherwise where the
 * player stands in chips, as the cards' other words count ("3½ chips ahead", "1 chip behind",
 * "even"), never the evaluation's bare number.
 */
export function scoreText(score: Score): string {
  switch (score.kind) {
    case "won":
      return `wins in ${String(score.moves)}`;
    case "lost":
      return `loses in ${String(score.moves)}`;
    case "estimate":
      return score.value === 0
        ? "even"
        : `${chipsText(score.value)} ${score.value > 0 ? "ahead" : "behind"}`;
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
      return `you are ${scoreText(score)}`;
  }
}

/**
 * An outcome as its card's tooltip and the analysis panel's strip say it: the score for you, and
 * the spread of the replies, if measured ("For you: 1 chip ahead · replies from even to 3 chips
 * ahead").
 */
export function outcomeText(score: Score, spread: Spread): string {
  const replies =
    spread.kind === "measured"
      ? ` · replies from ${scoreText(spread.worst)} to ${scoreText(spread.best)}`
      : "";
  return `For you: ${scoreText(score)}${replies}`;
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

/** Why a node of the tree cannot be expanded, in words. */
export function refusalText(refusal: Refusal): string {
  switch (refusal.kind) {
    case "illegal":
      return `move ${String(refusal.index + 1)} of the line is not allowed`;
    case "decided":
      return "nothing can change the outcome here";
  }
}

/**
 * How far the study looked, in words: "looking 4 moves ahead" once a step is done, the moves
 * counting every player's; "thinking…" before.
 */
export function progressText(plies: number): string {
  return plies === 0
    ? "thinking…"
    : `looking ${String(plies)} ${plies === 1 ? "move" : "moves"} ahead`;
}

/** `count` of `noun`, in the singular for one: "1 move", "3 moves". */
function counted(count: number, noun: string): string {
  return `${String(count)} ${noun}${count === 1 ? "" : "s"}`;
}

/**
 * An estimate's difference in chips, in words: the evaluation counts two per chip (see
 * docs/algorithm.md), so an odd difference is a half ("1½ chips", "½ chip").
 */
export function chipsText(difference: number): string {
  const whole = Math.floor(Math.abs(difference) / 2);
  const half = Math.abs(difference) % 2 === 1 ? "½" : "";
  const amount = whole === 0 && half !== "" ? half : `${String(whole)}${half}`;
  return `${amount} ${Math.abs(difference) <= 2 ? "chip" : "chips"}`;
}

/**
 * How good a move is for the player who makes it, `mover`, next to the best of the moves there,
 * `best` (both scores are for `viewer`, the others playing against the viewer): "best", or what it
 * gives away ("−3 chips", "misses the win"); a decided move says so ("wins in 2", "loses in 3",
 * the moves counting every player's, the one scored first). So the words read the same whoever
 * moves, while the outcome bar shows who is ahead.
 */
export function relativeText(score: Score, best: Score, forViewer: boolean): string {
  const win = forViewer ? "won" : "lost";
  switch (score.kind) {
    case "won":
    case "lost":
      return `${score.kind === win ? "wins" : "loses"} in ${String(score.moves)}`;
    case "estimate":
      switch (best.kind) {
        case "estimate": {
          const given = forViewer ? best.value - score.value : score.value - best.value;
          return given <= 0 ? "best" : `${MINUS}${chipsText(given)}`;
        }
        case "won":
        case "lost":
          return best.kind === win ? "misses the win" : "best";
      }
  }
}

/** What a move does, in the game's words, or nothing for a quiet move. */
export function effectText(effect: Effect): string | undefined {
  switch (effect.settling.kind) {
    case "endless":
      return "endless!";
    case "stable":
      return effect.captured > 0
        ? `captures ${String(effect.captured)}`
        : effect.explosions > 0
          ? `sets off ${counted(effect.explosions, "explosion")}`
          : undefined;
  }
}

/** A run of moves of the same value, in words. */
export function tieText(count: number): string {
  return `${String(count)} equally good moves`;
}

/** The letters that name the columns of a board, as on a chessboard: more than the setup limits allow. */
const COLUMNS = "abcdefghijklmnopqrstuvwxyz";

/** A column's name, as on a chessboard: a letter, from "a" at the left. */
export function columnName(col: number): string {
  return COLUMNS.charAt(col);
}

/** A row's name: a number, from 1 at the top. */
export function rowName(row: number): string {
  return String(row + 1);
}

/**
 * A cell's short name, as on a chessboard: its column's name and its row's ("b3" is the second
 * column of the third row). The board shows the same names along its edges in the analysis mode.
 */
export function cellName({ row, col }: { readonly row: number; readonly col: number }): string {
  return `${columnName(col)}${rowName(row)}`;
}

/** `count` plies, in words: "1 move", "3 moves" (every player's moves count). */
function plies(count: number): string {
  return counted(count, "move");
}

/**
 * How a move played in a finished game compares with the best there, as the review shows it
 * beside the move: "best", "only move", or what it gave away ("−5 chips", "missed a win in 3").
 */
export function ratingText(rating: Rating): string {
  switch (rating.kind) {
    case "only":
      return "only move";
    case "best":
      return "best";
    case "chips":
      return `${MINUS}${chipsText(rating.given)}`;
    case "missedWin":
      return `missed a win in ${String(rating.moves)}`;
    case "slowerWin":
      return `slower win: in ${String(rating.moves)}, not ${String(rating.fastest)}`;
    case "intoLoss":
      return `walked into a loss in ${String(rating.moves)}`;
    case "quickerLoss":
      return `lost sooner: in ${String(rating.moves)}, not ${String(rating.longest)}`;
  }
}

/** The same in words, for a screen reader: no signs. */
export function ratingWords(rating: Rating): string {
  switch (rating.kind) {
    case "only":
      return "the only move";
    case "best":
      return "the best move";
    case "chips":
      return `gave away ${chipsText(rating.given)}`;
    case "missedWin":
      return `missed a win within ${plies(rating.moves)}`;
    case "slowerWin":
      return `wins within ${plies(rating.moves)}, where ${plies(rating.fastest)} ${rating.fastest === 1 ? "was" : "were"} enough`;
    case "intoLoss":
      return `walked into a loss within ${plies(rating.moves)}`;
    case "quickerLoss":
      return `loses within ${plies(rating.moves)}, where it could have lasted ${plies(rating.longest)}`;
  }
}

/** A move played in a finished game, as the review says it. */
export interface MoveSaid {
  /** Who made it, at the start of a sentence ("Vermilion circle"). */
  readonly mover: string;
  /** Its cell's name. */
  readonly cell: string;
  /**
   * How it compares with the best there, with the best move's cell, once rated; or that it is not
   * rated yet, or will not be (its rating failed, or the rater's worker did).
   */
  readonly rated:
    | { readonly kind: "rated"; readonly rating: Rating; readonly best: string }
    | { readonly kind: "pending" }
    | { readonly kind: "unrated" };
}

/**
 * Where the review stands, for a screen reader: the position selected, `index` of a game of
 * `count` moves, with the move played from it, or the end, which `result` says ("Draw.").
 */
export function reviewStepText(
  index: number,
  count: number,
  move: MoveSaid | undefined,
  result: string,
): string {
  if (move === undefined || index >= count) {
    return `The end, after ${plies(count)}: ${result}`;
  }
  const head = `Move ${String(index + 1)} of ${String(count)}: ${move.mover} played ${move.cell}`;
  switch (move.rated.kind) {
    case "pending":
      return `${head}, not yet rated.`;
    case "unrated":
      return `${head}, not rated.`;
    case "rated":
      break;
  }
  const { rating, best } = move.rated;
  return isBest(rating)
    ? `${head}, ${ratingWords(rating)}.`
    : `${head}, ${ratingWords(rating)}; best was ${best}.`;
}
