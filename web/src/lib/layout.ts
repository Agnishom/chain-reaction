// Where the cells of a board are drawn. A board is laid out in a `rows × cols` rectangle, either
// as squares or as hexagons (docs/design/boards.md). Hexagons are pointy-topped, and odd rows are
// shifted right by half a cell, the engine's offset coordinates. In the plane used here, adjacent
// cells have centres at distance 1 in both tilings, so that a test can find the neighbours of a
// cell from where it is drawn alone.

import type { Board, Setup, Tiling } from "./engine";

/** A cell's position in the rectangle: its row from the top, its column from the left. */
export interface Position {
  readonly row: number;
  readonly col: number;
}

/** How cells are laid out. */
export type TilingKind = Tiling["kind"];

/** A point of the plane. */
export interface Point {
  readonly x: number;
  readonly y: number;
}

/** The height of a row of hexagons, from one row's centres to the next: √3 / 2. */
const ROW_STEP = Math.sqrt(3) / 2;
/** The distance from a hexagon's centre to its corners, for hexagons of width 1. */
const HEX_RADIUS = 1 / Math.sqrt(3);

/** The centre of the cell at `position`. */
export function centre({ row, col }: Position, tiling: TilingKind): Point {
  switch (tiling) {
    case "square":
      return { x: col + 0.5, y: row + 0.5 };
    case "hexagonal":
      return { x: col + 0.5 + (row % 2) * 0.5, y: row * ROW_STEP + HEX_RADIUS };
  }
}

/** The size of the rectangle of `rows × cols` cells, in the same units as `centre`. */
export function extent(rows: number, cols: number, tiling: TilingKind): Point {
  switch (tiling) {
    case "square":
      return { x: cols, y: rows };
    case "hexagonal":
      return { x: cols + (rows > 1 ? 0.5 : 0), y: (rows - 1) * ROW_STEP + 2 * HEX_RADIUS };
  }
}

/** The tiling of a kind of board. */
export function tilingOf(board: Board): TilingKind {
  switch (board.kind) {
    case "classic":
    case "holes":
      return "square";
    case "hexagon":
      return "hexagonal";
  }
}

/**
 * The cells of `setup`'s board in row-major order, as the engine numbers its vertices: the
 * rectangle without the holes. A hole is numbered over the whole rectangle (`row · cols + col`),
 * not as a vertex, which numbers only the cells left. For a preview of a board that is not being
 * played yet; a game's own cells come from the engine, and `layout.test.ts` checks that the two
 * agree.
 */
export function cellsOf(setup: Pick<Setup, "rows" | "cols" | "board">): Position[] {
  const { rows, cols, board } = setup;
  const holes = new Set(
    ((): readonly number[] => {
      switch (board.kind) {
        case "classic":
        case "hexagon":
          return [];
        case "holes":
          return board.cells;
      }
    })(),
  );
  return Array.from({ length: rows * cols }, (_, index) => index)
    .filter((index) => !holes.has(index))
    .map((index) => ({ row: Math.floor(index / cols), col: index % cols }));
}

/**
 * The outline of the cell at `position`, as an SVG path, scaled by `scale` about its centre (so
 * that cells drawn below 1 leave gaps between them).
 */
export function outline(position: Position, tiling: TilingKind, scale: number): string {
  const { x, y } = centre(position, tiling);
  const corners = ((): Point[] => {
    switch (tiling) {
      case "square":
        return [
          { x: -0.5, y: -0.5 },
          { x: 0.5, y: -0.5 },
          { x: 0.5, y: 0.5 },
          { x: -0.5, y: 0.5 },
        ];
      case "hexagonal":
        return Array.from({ length: 6 }, (_, i) => {
          const angle = -Math.PI / 2 + (Math.PI / 3) * i;
          return { x: HEX_RADIUS * Math.cos(angle), y: HEX_RADIUS * Math.sin(angle) };
        });
    }
  })();
  const points = corners.map(
    (corner) => `${(x + scale * corner.x).toFixed(3)} ${(y + scale * corner.y).toFixed(3)}`,
  );
  return `M${points.join("L")}Z`;
}
