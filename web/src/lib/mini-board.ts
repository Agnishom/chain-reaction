// A board in miniature, as the analysis panel draws it (docs/design/analysis-mode.md): the same
// cells, tints and chips as the board, but as a handful of SVG paths (the cells, then per player
// the cells they own, those about to fire and their chips) instead of elements per cell, so that
// many mini boards stay cheap to draw. Pure: the panel's MiniBoard.svelte only paints the paths.

import { chipRadius, slotsOf } from "./chips";
import type { CellView, Content, Player, Vertex } from "./engine";
import { type TilingKind, centre, extent, outline } from "./layout";
import { identity, glyphPathAt } from "./players";

/** Where a cell is, and its threshold. */
export type Place = Pick<CellView, "vertex" | "row" | "col" | "threshold">;

/** The shape of a board: what every mini board of a game shares. */
export interface Shape {
  readonly rows: number;
  readonly cols: number;
  readonly tiling: TilingKind;
  /** The cells, in the order of the vertices. */
  readonly cells: readonly Place[];
}

/** A path per player. */
export interface Painted {
  readonly player: Player;
  readonly d: string;
}

/** A mini board's paths, in the units of `layout.ts` (adjacent cells' centres 1 apart). */
export interface MiniGeometry {
  readonly width: number;
  readonly height: number;
  /** Every cell's outline. */
  readonly cells: string;
  /** The cells each player owns, tinted in their colour. */
  readonly owned: readonly Painted[];
  /** The cells each player owns one chip short of their threshold: one more chip fires them. */
  readonly full: readonly Painted[];
  /** Each player's chips, in their glyph. */
  readonly chips: readonly Painted[];
  /** The cells that just fired (during a mini board's reaction), if any; empty otherwise. */
  readonly fired: string;
  /** The cell of the move that led to the board, ringed, if any; empty otherwise. */
  readonly placed: string;
}

/** How much of its box a cell's outline fills: gaps between cells, as on the board. */
const CELL_SCALE = 0.9;
/** How much larger chips are drawn than on the board, so that they read at a small size. */
const CHIP_SCALE = 1.3;

/** `paths` grouped by player, in order of the players. */
function byPlayer(paths: readonly { player: Player; d: string }[]): readonly Painted[] {
  const players = [...new Set(paths.map((path) => path.player))].sort((a, b) => a - b);
  return players.map((player) => ({
    player,
    d: paths
      .filter((path) => path.player === player)
      .map((path) => path.d)
      .join(""),
  }));
}

/** The chips of a cell holding `chips` of `owner`'s chips, below its threshold, as one path. */
function chipsOf(place: Place, tiling: TilingKind, owner: Player, chips: number): string {
  const slots = slotsOf(Math.max(place.threshold - 1, 0));
  const radius = (CHIP_SCALE * chipRadius(slots.length)) / 100;
  const { x, y } = centre(place, tiling);
  const glyph = identity(owner).glyph;
  return slots
    .slice(0, chips)
    .map(([sx, sy]) => glyphPathAt(glyph, x + (sx - 50) / 100, y + (sy - 50) / 100, radius))
    .join("");
}

/**
 * The mini board of `shape` holding `contents` (in the order of the vertices), with the cell of
 * `placed` ringed and the cells of `fired` lit, if any. A vertex holding as many chips as its
 * threshold or more (unstable, in the middle of a reaction) shows its slots full.
 */
export function miniBoard(
  shape: Shape,
  contents: readonly Content[],
  placed: Vertex | undefined,
  fired: ReadonlySet<Vertex> = new Set(),
): MiniGeometry {
  const { rows, cols, tiling, cells } = shape;
  const size = extent(rows, cols, tiling);
  const owned = cells.flatMap((place) => {
    const content = contents[place.vertex];
    return content?.kind === "owned" ? [{ place, owner: content.owner, chips: content.chips }] : [];
  });
  const shapeOf = (place: Place): string => outline(place, tiling, CELL_SCALE);
  const placedCell = cells.find((place) => place.vertex === placed);
  return {
    width: size.x,
    height: size.y,
    cells: cells.map(shapeOf).join(""),
    owned: byPlayer(owned.map(({ place, owner }) => ({ player: owner, d: shapeOf(place) }))),
    full: byPlayer(
      owned
        .filter(({ place, chips }) => chips === place.threshold - 1)
        .map(({ place, owner }) => ({ player: owner, d: shapeOf(place) })),
    ),
    chips: byPlayer(
      owned.map(({ place, owner, chips }) => ({
        player: owner,
        d: chipsOf(place, tiling, owner, chips),
      })),
    ),
    fired: cells
      .filter((place) => fired.has(place.vertex))
      .map(shapeOf)
      .join(""),
    placed: placedCell === undefined ? "" : outline(placedCell, tiling, 1.04),
  };
}

/** The mini boards drawn so far, by contents, then by the ringed vertex: each board once. */
const drawn = new WeakMap<readonly Content[], Map<Vertex | undefined, MiniGeometry>>();

/**
 * `miniBoard(shape, contents, placed)`, remembered by `contents` (which the analysis never
 * changes once reported): a board scrolled out of view and back is not drawn again. The shape is
 * the game's, the same for every board of a tree.
 */
export function rememberedBoard(
  shape: Shape,
  contents: readonly Content[],
  placed: Vertex | undefined,
): MiniGeometry {
  const known = drawn.get(contents) ?? new Map<Vertex | undefined, MiniGeometry>();
  drawn.set(contents, known);
  const found = known.get(placed);
  if (found !== undefined) {
    return found;
  }
  const made = miniBoard(shape, contents, placed);
  known.set(placed, made);
  return made;
}
