// Where the analysis panel draws its tree (docs/design/analysis-mode.md): left to right, the
// position on the board at the left, its moves in a column to its right, their replies further
// right. Each node sits level with its first child, so that a move's line, the first child of
// each node along it, is drawn as one straight branch and the alternatives branch off below it.
// Also the branches' curves, and the view: how the drawing is panned and zoomed in the panel, and
// which nodes are in view. Pure, so that it is tested without a browser.

import type { Item } from "./tree-outline";

/** A point of the drawing or of the panel, in pixels. */
export interface Point {
  readonly x: number;
  readonly y: number;
}

/** A rectangle: its top-left corner and its size. */
export interface Box {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

/** A size. */
export interface Size {
  readonly width: number;
  readonly height: number;
}

/** The sizes of the cards: a move or a run of equal moves, and the root, the board now. */
export interface Cards {
  readonly card: Size;
  readonly root: Size;
}

/** The width of a card, and of the root's. */
export const CARD_WIDTH = 188;
export const ROOT_WIDTH = 80;
/** The width of a card's mini board (TreeCard.svelte's first column), and the room around it. */
export const BOARD_WIDTH = 72;
const BOARD_ROOM = { x: 16, y: 30 } as const;

/**
 * The sizes of the cards for a board `width` × `height` (in cells' widths, `extent`'s units): the
 * mini board is a fixed width, so a tall board makes taller cards (up to a limit), and every card
 * is at least as tall as its words need.
 */
export function cardsFor(width: number, height: number): Cards {
  const board = Math.min(Math.max((BOARD_WIDTH * height) / Math.max(width, 1), 54), 112);
  const tall = Math.max(Math.round(board + BOARD_ROOM.y), 104);
  return { card: { width: CARD_WIDTH, height: tall }, root: { width: ROOT_WIDTH, height: tall } };
}
/** The height of the header of a run of equal moves shown one by one. */
export const TIE_HEADER = 28;
/** The height of a "show all". */
export const MORE = 34;
/** The space between columns, where the branches curve, and between the rows of a column. */
export const GAP = { x: 24, y: 14 } as const;
/**
 * The space between the root and its moves: wider, since the branches to the whole column of the
 * position's moves fan out there.
 */
export const ROOT_GAP = 44;

/** An item where it is drawn. */
export interface Placed {
  readonly item: Item;
  readonly box: Box;
}

/** A branch from a node to one of its moves. */
export interface Branch {
  /** The id of the item it leads to. */
  readonly id: string;
  /** Its curve, as an SVG path. */
  readonly d: string;
  /** Its width, in pixels: thicker for better moves. */
  readonly width: number;
  /** The player who makes the move, whose colour it takes. */
  readonly mover: number;
}

/** The tree as drawn. */
export interface Drawing {
  /** The card of the position on the board. */
  readonly root: Box;
  /** Every item, in the outline's order. */
  readonly placed: readonly Placed[];
  /** Every branch. */
  readonly branches: readonly Branch[];
  /** The box around everything drawn. */
  readonly bounds: Box;
}

/** The width of a branch to a move of rank `rank` (its run of equal moves, from 0 for the best). */
export function branchWidth(rank: number): number {
  return 4 - 0.75 * Math.min(Math.max(rank, 0), 3);
}

/**
 * A branch's curve from `from` (a parent's right edge) to `to` (a child's left edge): leaving and
 * arriving level, bending halfway.
 */
export function curve(from: Point, to: Point): string {
  const middle = (from.x + to.x) / 2;
  const f = (n: number): string => n.toFixed(1);
  return `M${f(from.x)} ${f(from.y)}C${f(middle)} ${f(from.y)} ${f(middle)} ${f(to.y)} ${f(to.x)} ${f(to.y)}`;
}

/** The right middle and the left middle of a box. */
function rightOf(box: Box): Point {
  return { x: box.x + box.width, y: box.y + box.height / 2 };
}
function leftOf(box: Box): Point {
  return { x: box.x, y: box.y + box.height / 2 };
}

/** The x of column `column` of cards of sizes `cards`, from 1 for the moves of the root, at 0. */
function columnX(cards: Cards, column: number): number {
  return cards.root.width + ROOT_GAP + (column - 1) * (cards.card.width + GAP.x);
}

/**
 * The drawing of `items`, an outline in order (see tree-outline.ts). Columns go right, one per
 * move; the moves of a node are stacked from its top down, and the node sits level with the first
 * of them. A run of equal moves shown one by one has a header, its moves stacked below it in its
 * own column; a "show all" is the last of its column.
 */
export function layout(items: readonly Item[], cards: Cards): Drawing {
  const childrenOf = new Map<string | undefined, Item[]>();
  for (const item of items) {
    childrenOf.set(item.parent, [...(childrenOf.get(item.parent) ?? []), item]);
  }
  const boxes = new Map<string, Box>();
  const branches: Branch[] = [];

  /** The box of an item drawn at the top `top` of column `column`. */
  const boxOf = (item: Item, column: number, top: number): Box => {
    switch (item.kind) {
      case "move":
        return { x: columnX(cards, column), y: top, ...cards.card };
      case "tie":
        return {
          x: columnX(cards, column),
          y: top,
          width: cards.card.width,
          height: item.open ? TIE_HEADER : cards.card.height,
        };
      case "more":
        return { x: columnX(cards, column), y: top, width: cards.card.width, height: MORE };
    }
  };

  /**
   * Draws `siblings` from `top` down in `column`, with branches from `from`, and returns the
   * bottom of what they took.
   */
  const stack = (siblings: readonly Item[], column: number, top: number, from: Box): number =>
    siblings.reduce((cursor, item, index) => {
      const bottom = place(item, column, cursor, from);
      return index === siblings.length - 1 ? bottom : bottom + GAP.y;
    }, top);

  /** Draws `item` at `top` in `column`, its branch from `from`, and returns its bottom. */
  const place = (item: Item, column: number, top: number, from: Box): number => {
    const box = boxOf(item, column, top);
    boxes.set(item.id, box);
    const children = childrenOf.get(item.id) ?? [];
    switch (item.kind) {
      case "move": {
        branches.push({
          id: item.id,
          d: curve(rightOf(from), leftOf(box)),
          width: branchWidth(item.move.tie),
          mover: item.mover,
        });
        const below = children.length === 0 ? top : stack(children, column + 1, top, box);
        return Math.max(box.y + box.height, below);
      }
      case "tie":
        if (item.open) {
          // Its moves are the node's: their branches come from the node, past the header.
          return stack(children, column, box.y + box.height + GAP.y / 2, from);
        }
        branches.push({
          id: item.id,
          d: curve(rightOf(from), leftOf(box)),
          width: branchWidth(item.tie),
          mover: item.mover,
        });
        // Closed, it shows the line of its first move, in the next column.
        return Math.max(
          box.y + box.height,
          children.length === 0 ? top : stack(children, column + 1, top, box),
        );
      case "more":
        return box.y + box.height;
    }
  };

  const root: Box = { x: 0, y: 0, ...cards.root };
  const bottom = stack(childrenOf.get(undefined) ?? [], 1, 0, root);
  const placed = items.flatMap((item) => {
    const box = boxes.get(item.id);
    return box === undefined ? [] : [{ item, box }];
  });
  const right = placed.reduce((most, { box }) => Math.max(most, box.x + box.width), root.width);
  return {
    root,
    placed,
    branches,
    bounds: { x: 0, y: 0, width: right, height: Math.max(bottom, root.height) },
  };
}

/** How the drawing is shown in the panel: a point `p` of it is at `p · scale + (x, y)`. */
export interface View {
  readonly x: number;
  readonly y: number;
  readonly scale: number;
}

/** The zoom allowed, smallest and largest. */
export const ZOOM = { min: 0.4, max: 1.6 } as const;

/** `value` moved into `[min, max]`; `min` if the interval is empty. */
function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(value, max));
}

/** Where a box of the drawing is in the panel. */
export function onScreen(box: Box, view: View): Box {
  return {
    x: box.x * view.scale + view.x,
    y: box.y * view.scale + view.y,
    width: box.width * view.scale,
    height: box.height * view.scale,
  };
}

/**
 * `view`, moved so that some of the drawing, of `bounds`, stays in the panel of size `panel`: at
 * least `keep` pixels of it each way (all of it, if it is smaller), so that panning never loses
 * the tree.
 */
export function kept(view: View, bounds: Box, panel: Point, keep = 80): View {
  const shown = onScreen(bounds, view);
  const axis = (start: number, size: number, room: number, at: number): number => {
    const least = Math.min(keep, size);
    // The drawing's start may go no further right than `room − least`, its end no further left
    // than `least`.
    return clamp(at, least - size - (start - at), room - least - (start - at));
  };
  return {
    scale: view.scale,
    x: axis(shown.x, shown.width, panel.x, view.x),
    y: axis(shown.y, shown.height, panel.y, view.y),
  };
}

/**
 * The view at `scale` that shows `box` at `anchor` of the panel of size `panel` (as fractions of
 * its width and height): the position on the board at the left, a node focused a little left of
 * the middle, so that its moves, to its right, are in view.
 */
export function centredOn(box: Box, panel: Point, scale: number, anchor: Point): View {
  return {
    scale,
    x: panel.x * anchor.x - (box.x + box.width / 2) * scale,
    y: panel.y * anchor.y - (box.y + box.height / 2) * scale,
  };
}

/**
 * The least move of `view` that brings `box` wholly into the panel of size `panel`, `pad` pixels
 * inside its edges if it fits (its top-left corner first if it does not): `view` itself if it is
 * already in, or would move by less than half a pixel on each axis, so that nothing moves
 * needlessly (a box may then sit up to half a pixel inside the pad).
 */
export function revealing(view: View, box: Box, panel: Point, pad = 12): View {
  const shown = onScreen(box, view);
  const axis = (start: number, size: number, room: number): number => {
    if (size + 2 * pad > room) {
      return pad - start;
    }
    if (start < pad) {
      return pad - start;
    }
    if (start + size > room - pad) {
      return room - pad - (start + size);
    }
    return 0;
  };
  // Less than half a pixel is no move: the view stays, and nothing glides for rounding.
  const dx = axis(shown.x, shown.width, panel.x);
  const dy = axis(shown.y, shown.height, panel.y);
  return Math.abs(dx) < 0.5 && Math.abs(dy) < 0.5
    ? view
    : { ...view, x: view.x + dx, y: view.y + dy };
}

/** `view` zoomed by `factor` about the point `at` of the panel, which stays put; within `ZOOM`. */
export function zoomed(view: View, factor: number, at: Point): View {
  const scale = clamp(view.scale * factor, ZOOM.min, ZOOM.max);
  const ratio = scale / view.scale;
  return { scale, x: at.x - (at.x - view.x) * ratio, y: at.y - (at.y - view.y) * ratio };
}

/** Whether `box` of the drawing is within `margin` pixels of the panel of size `panel`. */
export function inView(box: Box, view: View, panel: Point, margin: number): boolean {
  const shown = onScreen(box, view);
  return (
    shown.x + shown.width >= -margin &&
    shown.x <= panel.x + margin &&
    shown.y + shown.height >= -margin &&
    shown.y <= panel.y + margin
  );
}
