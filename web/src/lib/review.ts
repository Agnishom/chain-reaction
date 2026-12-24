// Analysing a finished game (docs/design/analysis-mode.md, "Analysing a finished game"), the pure
// part: how a move played is rated against the best move the study of its position found, which
// position is rated next, how the review steps through the game, the keys that step, and the
// chart of the advantage over the game. The review screen (Review.svelte) and the rater
// (rater.svelte.ts) only use these.
//
// A game of n moves has n + 1 positions: position i is the board before move i (0 ≤ i < n), and
// position n the board the game ended on. Each of the first n positions is rated: its study, for
// the player who was to move there, ranks every move, and the move played is compared with the
// best of the same ranking, so at the same depth.

import type { End, Player, Ranking, Score, Setup, Vertex } from "./engine";
import { lean } from "./outcome-bar";

/** A finished game, as the review reads it: its setup, its moves, and who made each, and its end. */
export interface Finished {
  readonly setup: Setup;
  readonly moves: readonly Vertex[];
  /** The player who made each move, as the engine reported it. */
  readonly movers: readonly Player[];
  readonly end: End;
}

/**
 * How a move played compares with the best move the study found there, for the player who made
 * it (the study's viewer). Decided outcomes count plies, every player's moves, from the position.
 */
export type Rating =
  /** The only legal move. */
  | { readonly kind: "only" }
  /** As good as the best. */
  | { readonly kind: "best" }
  /** An estimate `given` lower than the best's, in half chips (the evaluation counts two per chip). */
  | { readonly kind: "chips"; readonly given: number }
  /** The best won in `moves`, and the move played does not win. */
  | { readonly kind: "missedWin"; readonly moves: number }
  /** Both win, the move played in `moves`, the best sooner, in `fastest`. */
  | { readonly kind: "slowerWin"; readonly moves: number; readonly fastest: number }
  /** The move played loses in `moves`, and the best does not lose. */
  | { readonly kind: "intoLoss"; readonly moves: number }
  /** Both lose, the move played sooner, in `moves`, the best later, in `longest`. */
  | { readonly kind: "quickerLoss"; readonly moves: number; readonly longest: number };

/** A move played, judged by a ranking of its position. */
export interface Judged {
  readonly rating: Rating;
  /** The score of the best move, for the mover: the position's value. */
  readonly best: Score;
  /** The score of the move played, for the mover. */
  readonly played: Score;
  /** The first of the best moves, the one the search prefers among equals. */
  readonly bestMove: Vertex;
}

/**
 * Where `score` stands in the viewer's preference, as a pair compared in order: a loss, then
 * estimates from worse to better, then a win; a later loss is better, and a sooner win.
 */
function standing(score: Score): readonly [number, number] {
  switch (score.kind) {
    case "lost":
      return [0, score.moves];
    case "estimate":
      return [1, score.value];
    case "won":
      return [2, -score.moves];
  }
}

/** Above zero when `a` is better than `b` for the viewer, below when worse, zero when equal. */
export function preference(a: Score, b: Score): number {
  const [ka, va] = standing(a);
  const [kb, vb] = standing(b);
  return ka === kb ? va - vb : ka - kb;
}

/**
 * How `played` compares with `best`, both scores for the mover; `best` is at least as good. A
 * move scored as well as the best is "best"; otherwise what it gave away.
 */
export function compared(played: Score, best: Score): Rating {
  if (preference(played, best) >= 0) {
    return { kind: "best" };
  }
  switch (best.kind) {
    case "won":
      return played.kind === "won"
        ? { kind: "slowerWin", moves: played.moves, fastest: best.moves }
        : { kind: "missedWin", moves: best.moves };
    case "estimate":
      // Worse than an estimate: a lower estimate, or a loss.
      return played.kind === "lost"
        ? { kind: "intoLoss", moves: played.moves }
        : { kind: "chips", given: best.value - (played.kind === "estimate" ? played.value : 0) };
    case "lost":
      // Worse than a loss: only a sooner one.
      return {
        kind: "quickerLoss",
        moves: played.kind === "lost" ? played.moves : 0,
        longest: best.moves,
      };
  }
}

/**
 * The move at `played` judged by `ranking`, a ranking of its position for its mover (the viewer):
 * against the first run, the best; undefined if `played` is not one of its moves.
 */
export function judged(ranking: Ranking, played: Vertex): Judged | undefined {
  const [first] = ranking.ties;
  const bestMove = first?.moves[0];
  const tie = ranking.ties.find((run) => run.moves.some((move) => move.vertex === played));
  if (first === undefined || bestMove === undefined || tie === undefined) {
    return undefined;
  }
  const only = ranking.ties.length === 1 && first.moves.length === 1;
  return {
    rating: only ? { kind: "only" } : compared(tie.score, first.score),
    best: first.score,
    played: tie.score,
    bestMove: bestMove.vertex,
  };
}

/** Whether a rating says the move was as good as any. */
export function isBest(rating: Rating): boolean {
  return rating.kind === "best" || rating.kind === "only";
}

/**
 * The position to rate next, of those not yet rated (`done[i]` false): the one selected, if it is
 * one of them, so that the move looked at is rated first; otherwise the first. Undefined once all
 * are rated.
 */
export function nextToRate(done: readonly boolean[], selected: number): number | undefined {
  if (selected >= 0 && selected < done.length && done[selected] === false) {
    return selected;
  }
  const first = done.indexOf(false);
  return first === -1 ? undefined : first;
}

/** A step through the game. */
export type Step = "first" | "previous" | "next" | "last";

/** The position selected after `step` from `selected`, of a game with `positions` positions. */
export function stepped(selected: number, step: Step, positions: number): number {
  const last = Math.max(positions - 1, 0);
  switch (step) {
    case "first":
      return 0;
    case "previous":
      return Math.max(Math.min(selected, last) - 1, 0);
    case "next":
      return Math.min(Math.max(selected, 0) + 1, last);
    case "last":
      return last;
  }
}

/**
 * The step a key asks for in the review: ← and → a move, Home and End the first move and the end;
 * none with a modifier (Ctrl, Cmd or Alt), which the browser keeps.
 */
export function reviewKey(event: {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly altKey: boolean;
}): Step | undefined {
  if (event.ctrlKey || event.metaKey || event.altKey) {
    return undefined;
  }
  switch (event.key) {
    case "ArrowLeft":
      return "previous";
    case "ArrowRight":
      return "next";
    case "Home":
      return "first";
    case "End":
      return "last";
    default:
      return undefined;
  }
}

/** A column of the chart of the advantage: how far it leans, and in whose colour. */
export interface Column {
  /**
   * How far the position leans the chart's way, in [0, 1], ½ even; undefined while not yet rated.
   * With two players, towards the chart's player; with more, towards the player to move.
   */
  readonly lean: number | undefined;
  /** Whose colour it is drawn in: the player it leans towards (none when even). */
  readonly player: Player | undefined;
}

/** What the chart of a game is drawn from. */
export interface ChartInput {
  /** The value of each position but the last, the best score for its mover, if rated. */
  readonly values: readonly (Score | undefined)[];
  /** Who was to move at each position but the last. */
  readonly movers: readonly Player[];
  /** The number of players. */
  readonly players: number;
  /** With two players, the player the chart leans towards when up: you, or the first player. */
  readonly reference: Player;
  /** Who won, if anyone. */
  readonly winner: Player | undefined;
  /** The scale of the estimates (see `scaleFor`). */
  readonly scale: number;
}

/** A score for the other side of a duel: wins and losses swap, an estimate changes sign. */
function flipped(score: Score): Score {
  switch (score.kind) {
    case "won":
      return { kind: "lost", moves: score.moves };
    case "lost":
      return { kind: "won", moves: score.moves };
    case "estimate":
      return { kind: "estimate", value: -score.value };
  }
}

/**
 * The columns of the chart of the advantage over a game, one per position, the end included.
 * With two players it is a tug of war, up towards `reference` and down towards the other, each
 * position's value read from the side of its mover and turned to the reference's; with more, each
 * column is its mover's advantage over the others, in its colour. The last column is the result.
 */
export function chartOf(input: ChartInput): readonly Column[] {
  const { values, movers, players, reference, winner, scale } = input;
  const duel = players === 2;
  const other = reference === 0 ? 1 : 0;
  const leaning = (value: number, towards: Player, away: Player): Column => ({
    lean: value,
    player: value > 0.5 ? towards : value < 0.5 ? away : undefined,
  });
  const columns = values.map((value, index): Column => {
    const mover = movers[index];
    if (value === undefined || mover === undefined) {
      return { lean: undefined, player: undefined };
    }
    if (duel) {
      return leaning(lean(mover === reference ? value : flipped(value), scale), reference, other);
    }
    const leant = lean(value, scale);
    return { lean: leant, player: leant === 0.5 ? undefined : mover };
  });
  const end = ((): Column => {
    if (winner === undefined) {
      return { lean: 0.5, player: undefined };
    }
    if (duel) {
      return winner === reference ? leaning(1, reference, other) : leaning(0, reference, other);
    }
    return { lean: 1, player: winner };
  })();
  return [...columns, end];
}

/** The column of the chart at `x`, a fraction of its width in [0, 1], of `count` columns. */
export function columnAt(x: number, count: number): number {
  return Math.min(Math.max(Math.floor(x * count), 0), Math.max(count - 1, 0));
}

/**
 * How much a move gave away, to rank the mistakes of a game: nothing for a best move; a decided
 * outcome thrown away above any amount of chips (a win missed or a loss walked into first, then a
 * loss come sooner, then a win come later); otherwise the half chips given away.
 */
export function severity(rating: Rating): number {
  const DECIDED = 1_000_000;
  switch (rating.kind) {
    case "only":
    case "best":
      return 0;
    case "chips":
      return rating.given;
    case "slowerWin":
      return DECIDED + rating.moves - rating.fastest;
    case "quickerLoss":
      return 2 * DECIDED + rating.longest - rating.moves;
    case "missedWin":
    case "intoLoss":
      return 3 * DECIDED;
  }
}

/** A player's moves in a review, as its end sums them up. */
export interface PlayerSummary {
  readonly player: Player;
  /** The player's moves rated so far. */
  readonly rated: number;
  /** How many of those were as good as any. */
  readonly best: number;
  /** The positions of the player's worst moves, worst first, at most `most`, none of them best. */
  readonly worst: readonly number[];
}

/**
 * Each player's moves summed up, in turn order, from the ratings known (`ratings[i]` of the move
 * from position `i`, made by `movers[i]`): how many were rated, how many were best, and the worst.
 */
export function summaryOf(
  ratings: readonly (Rating | undefined)[],
  movers: readonly Player[],
  players: number,
  most = 3,
): readonly PlayerSummary[] {
  return Array.from({ length: players }, (_, player): PlayerSummary => {
    const own = ratings.flatMap((rating, index) =>
      rating !== undefined && movers[index] === player ? [{ rating, index }] : [],
    );
    const worst = own
      .filter(({ rating }) => severity(rating) > 0)
      .sort((a, b) => severity(b.rating) - severity(a.rating) || a.index - b.index)
      .slice(0, most)
      .map(({ index }) => index);
    return {
      player,
      rated: own.length,
      best: own.filter(({ rating }) => isBest(rating)).length,
      worst,
    };
  });
}
