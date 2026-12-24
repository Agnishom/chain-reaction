// The outcome bar of the analysis panel (docs/design/analysis-mode.md): a tug of war between you
// and the others. A score becomes how far the bar leans your way, from 0 (the others have it all)
// to 1 (you have it all), so that the bar reads at a glance; the spread of a move's replies, its
// risk, becomes a range on the bar. Pure, so that the panel only paints it.

import type { Score, Spread } from "./engine";

/** A part of the bar, from `from` to `to`, both in [0, 1] and `from ≤ to`. */
export interface Span {
  readonly from: number;
  readonly to: number;
}

/** The bar of a move: where its marker sits, the range of its replies, and whether it is decided. */
export interface Bar {
  /** How far the bar leans your way, in [0, 1]: ½ is even. */
  readonly lean: number;
  /** The range of the outcomes of the replies, if measured and not a single point. */
  readonly range: Span | undefined;
  /** Whether the outcome is decided: won or lost for you, the bar all one colour. */
  readonly decided: "won" | "lost" | undefined;
}

/**
 * How far a score leans your way, in [0, 1]: 1 for a win, 0 for a loss, and an estimate `e`
 * squashed as ½ + ½ · e / (|e| + `scale`), which is ½ at 0, odd about it, increasing, and never
 * reaches 0 or 1, so that only a decided outcome fills the bar. `scale` is the estimate at which
 * the bar is three quarters yours (see `scaleFor`).
 */
export function lean(score: Score, scale: number): number {
  switch (score.kind) {
    case "won":
      return 1;
    case "lost":
      return 0;
    case "estimate":
      return 0.5 + (0.5 * score.value) / (Math.abs(score.value) + Math.max(scale, 1));
  }
}

/**
 * The scale of the bars of a board of `cells` cells: a quarter of the cells, at least 4, so that a
 * lead of an eighth of the board's cells in chips (the estimate counts two per chip) leans the
 * bar three quarters your way on any board, and the few chips a move gains or gives away in the
 * middle of a game move the marker visibly.
 */
export function scaleFor(cells: number): number {
  return Math.max(cells / 4, 4);
}

/** The bar of a move scored `score` whose replies spread over `spread`. */
export function barOf(score: Score, spread: Spread, scale: number): Bar {
  const decided = score.kind === "won" || score.kind === "lost" ? score.kind : undefined;
  const range = ((): Span | undefined => {
    switch (spread.kind) {
      case "unmeasured":
        return undefined;
      case "measured": {
        const [a, b] = [lean(spread.worst, scale), lean(spread.best, scale)];
        return a === b ? undefined : { from: Math.min(a, b), to: Math.max(a, b) };
      }
    }
  })();
  return { lean: lean(score, scale), range, decided };
}
