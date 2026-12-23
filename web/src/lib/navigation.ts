// Keyboard navigation in a grid, following the WAI-ARIA grid pattern: arrows move by one cell,
// Home and End go to the ends of the row, and Ctrl+Home and Ctrl+End to the first and last cells.

/** A cell's position in a grid. */
export interface Position {
  readonly row: number;
  readonly col: number;
}

/** The size of a grid; both are at least 1. */
export interface Size {
  readonly rows: number;
  readonly cols: number;
}

/** A move of the focus. */
export type Navigation =
  "up" | "down" | "left" | "right" | "rowStart" | "rowEnd" | "first" | "last";

/** The navigation a key press asks for, if any. */
export function navigationOf(event: {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
}): Navigation | undefined {
  const toCorner = event.ctrlKey || event.metaKey;
  switch (event.key) {
    case "ArrowUp":
      return "up";
    case "ArrowDown":
      return "down";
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

/** `value` clamped to `0 … count − 1`. */
function clampIndex(value: number, count: number): number {
  return Math.min(Math.max(value, 0), count - 1);
}

/** `position` clamped into a grid of `size`, for instance after the grid shrank. */
export function clamp(position: Position, size: Size): Position {
  return { row: clampIndex(position.row, size.rows), col: clampIndex(position.col, size.cols) };
}

/** Where the focus goes from `from` on `navigation`; it stays at an edge it would cross. */
export function navigate(from: Position, navigation: Navigation, size: Size): Position {
  const { row, col } = clamp(from, size);
  const to = ((): Position => {
    switch (navigation) {
      case "up":
        return { row: row - 1, col };
      case "down":
        return { row: row + 1, col };
      case "left":
        return { row, col: col - 1 };
      case "right":
        return { row, col: col + 1 };
      case "rowStart":
        return { row, col: 0 };
      case "rowEnd":
        return { row, col: size.cols - 1 };
      case "first":
        return { row: 0, col: 0 };
      case "last":
        return { row: size.rows - 1, col: size.cols - 1 };
    }
  })();
  return clamp(to, size);
}
