// Keyboard navigation on a board, following the WAI-ARIA grid pattern: arrows move to the next
// cell, Home and End go to the ends of the row, and Ctrl+Home and Ctrl+End to the first and last
// cells. Holes are skipped: Left and Right go to the next cell of the row, and Up and Down to the
// next row that has cells, to its cell in the same column or else to its cell nearest as drawn.
// So no row is passed over, and every cell can be reached.
//
// On hexagons (odd rows shifted right, see layout.ts), a cell has two neighbours in the row above,
// and two below. Up and Down go to the one in the same column, so that the focus zigzags straight
// up or down the board; with Shift, to the other one. So every one of the six neighbours is one
// key press away.

import { type Position, type TilingKind, centre } from "./layout";

export type { Position } from "./layout";

/** A move of the focus. */
export type Navigation =
  | "up"
  | "down"
  | "left"
  | "right"
  /** On hexagons, to the neighbour above that `up` does not go to. */
  | "upAcross"
  /** On hexagons, to the neighbour below that `down` does not go to. */
  | "downAcross"
  | "rowStart"
  | "rowEnd"
  | "first"
  | "last";

/** The navigation a key press asks for, if any. */
export function navigationOf(event: {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly shiftKey: boolean;
}): Navigation | undefined {
  const toCorner = event.ctrlKey || event.metaKey;
  switch (event.key) {
    case "ArrowUp":
      return event.shiftKey ? "upAcross" : "up";
    case "ArrowDown":
      return event.shiftKey ? "downAcross" : "down";
    case "ArrowLeft":
      return "left";
    case "ArrowRight":
      return "right";
    case "Home":
      return toCorner ? "first" : "rowStart";
    case "End":
      return toCorner ? "last" : "rowEnd";
    default:
      return undefined;
  }
}

/** A board as navigation sees it: how it is laid out, and where its cells are. */
export interface Layout {
  readonly tiling: TilingKind;
  /** The cells, in row-major order: the first, then the following rows' cells. */
  readonly cells: readonly Position[];
  /** The rows that have cells, from the top, each with its cells from the left. */
  readonly rows: readonly (readonly Position[])[];
}

/** The layout of a board of `cells` (in any order) laid out by `tiling`. */
export function layoutOf(tiling: TilingKind, cells: readonly Position[]): Layout {
  const sorted = [...cells].sort((a, b) => a.row - b.row || a.col - b.col);
  const rows = sorted.reduce<Position[][]>((lines, cell) => {
    const line = lines.at(-1);
    if (line?.[0]?.row === cell.row) {
      line.push(cell);
    } else {
      lines.push([cell]);
    }
    return lines;
  }, []);
  return { tiling, cells: sorted, rows };
}

/** Whether `a` and `b` are the same position. */
function same(a: Position, b: Position): boolean {
  return a.row === b.row && a.col === b.col;
}

/** The cell at `position` in `layout`, if there is one. */
function cellAt(layout: Layout, position: Position): Position | undefined {
  return layout.rows.find((line) => line[0]?.row === position.row)?.find((c) => same(c, position));
}

/** The cell of `candidates` nearest to `position` as drawn; the first of the nearest on a tie. */
function nearest(
  layout: Layout,
  position: Position,
  candidates: readonly Position[],
): Position | undefined {
  const at = centre(position, layout.tiling);
  const distance = (cell: Position): number => {
    const { x, y } = centre(cell, layout.tiling);
    return (x - at.x) ** 2 + (y - at.y) ** 2;
  };
  return candidates.reduce<Position | undefined>(
    (best, cell) => (best === undefined || distance(cell) < distance(best) ? cell : best),
    undefined,
  );
}

/**
 * `position` if it is a cell of `layout`, or else the cell nearest to it (for instance after the
 * board changed); undefined only on a board without cells.
 */
export function settle(position: Position, layout: Layout): Position | undefined {
  return cellAt(layout, position) ?? nearest(layout, position, layout.cells);
}

/**
 * The next cell from `from` going up (`step` −1) or down (+1), in the next row that has cells:
 * the one in the same column, or else the nearest.
 */
function vertical(layout: Layout, from: Position, step: -1 | 1): Position | undefined {
  const ahead = layout.rows.filter((line) => ((line[0]?.row ?? from.row) - from.row) * step > 0);
  const next = (step === 1 ? ahead[0] : ahead.at(-1)) ?? [];
  return next.find((cell) => cell.col === from.col) ?? nearest(layout, from, next);
}

/** On hexagons, the neighbour of `from` in the row `step` away that `vertical` does not go to. */
function across(layout: Layout, from: Position, step: -1 | 1): Position | undefined {
  switch (layout.tiling) {
    case "square":
      return vertical(layout, from, step);
    case "hexagonal":
      // The neighbours of (r, c) in rows r ± 1 are columns c and c + 1 on odd rows, c − 1 and c
      // on even rows.
      return cellAt(layout, {
        row: from.row + step,
        col: from.col + (from.row % 2 === 1 ? 1 : -1),
      });
  }
}

/**
 * Where the focus goes from `from` on `navigation`: always a cell of `layout` (`from` itself, or
 * the nearest cell if it is not one, where there is no cell to go to); undefined only on a board
 * without cells.
 */
export function navigate(
  from: Position,
  navigation: Navigation,
  layout: Layout,
): Position | undefined {
  const at = settle(from, layout);
  if (at === undefined) {
    return undefined;
  }
  const line = layout.rows.find((cells) => cells[0]?.row === at.row) ?? [];
  const to = ((): Position | undefined => {
    switch (navigation) {
      case "up":
        return vertical(layout, at, -1);
      case "down":
        return vertical(layout, at, 1);
      case "upAcross":
        return across(layout, at, -1);
      case "downAcross":
        return across(layout, at, 1);
      case "left":
        return line.filter((cell) => cell.col < at.col).at(-1);
      case "right":
        return line.find((cell) => cell.col > at.col);
      case "rowStart":
        return line[0];
      case "rowEnd":
        return line.at(-1);
      case "first":
        return layout.cells[0];
      case "last":
        return layout.cells.at(-1);
    }
  })();
  return to ?? at;
}
