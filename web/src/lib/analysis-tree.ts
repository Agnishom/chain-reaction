// The game tree of the analysis mode, as its panel shows it (docs/design/analysis-mode.md): pure
// data and functions, so that what the panel does is tested without a worker or a browser.
//
// A node is a position reached from the tree's origin, the position on the board, by a path of
// moves. Its children are the moves of its position, ranked by the engine in the analysis worker
// and asked for on demand: a node's children are asked for once it is expanded (the panel opens
// with the origin expanded, then its best moves), one node at a time. The tree belongs to one
// position, numbered: an answer about another position, asked before the board moved on, is
// stale and ignored.

import type { Player, RankedMove, Vertex } from "./engine";

/** How many of a position's moves are shown before "show all": its best few. */
export const BEST = 5;

/** A node: the moves from the tree's origin to it, in order. The origin is the empty path. */
export type Path = readonly Vertex[];

/** A path as a key of maps and sets, and in the ids of the panel's items. */
export function keyOf(path: Path): string {
  return path.join(" ");
}

/** What is known of a node's children. */
export type Children =
  /** Asked for, not yet answered. */
  | { readonly kind: "waiting" }
  /** Every move of the node's position, best first for `mover`, the player to move there. */
  | { readonly kind: "ranked"; readonly mover: Player; readonly moves: readonly RankedMove[] }
  /** The analysis failed, and says why. */
  | { readonly kind: "failed"; readonly message: string };

/** The tree as the panel shows it. */
export interface Tree {
  /** The number of the position the tree is of: an answer about another is stale. */
  readonly position: number;
  /** What is known of each node's children, by the key of its path. */
  readonly children: ReadonlyMap<string, Children>;
  /** The nodes whose children are shown, by key. */
  readonly expanded: ReadonlySet<string>;
  /** The nodes that show all their moves, not only the best few, by key. */
  readonly all: ReadonlySet<string>;
  /** The node at the panel's root: the origin, or a node zoomed into. */
  readonly focus: Path;
}

/** What the player does to the tree. */
export type Command =
  /** Shows the node's children, asking for them if they are not known. */
  | { readonly kind: "expand"; readonly path: Path }
  /** Hides the node's children. */
  | { readonly kind: "collapse"; readonly path: Path }
  /** Shows all the node's moves. */
  | { readonly kind: "showAll"; readonly path: Path }
  /** Makes the node the panel's root, opened two levels deep. */
  | { readonly kind: "focus"; readonly path: Path };

/** The tree of the position numbered `position`: its origin at the root, expanded. */
export function treeAt(position: number): Tree {
  return {
    position,
    children: new Map(),
    expanded: new Set([keyOf([])]),
    all: new Set(),
    focus: [],
  };
}

/** The node's parent: the path without its last move. Undefined for the origin. */
function parentOf(path: Path): Path | undefined {
  return path.length === 0 ? undefined : path.slice(0, -1);
}

/** The move that leads to the node, as its parent's ranking reports it, if known. */
export function moveAt(tree: Tree, path: Path): RankedMove | undefined {
  const parent = parentOf(path);
  const ranked = parent === undefined ? undefined : tree.children.get(keyOf(parent));
  return ranked?.kind === "ranked"
    ? ranked.moves.find((move) => move.vertex === path.at(-1))
    : undefined;
}

/** Whether someone is to move at the node, so that it has children: the origin always does. */
export function openable(tree: Tree, path: Path): boolean {
  return path.length === 0 || moveAt(tree, path)?.next.kind === "toMove";
}

/** The moves of a ranked node that are shown: the best few, or all of them. */
export function shownMoves(
  tree: Tree,
  path: Path,
  children: Extract<Children, { kind: "ranked" }>,
): readonly RankedMove[] {
  return tree.all.has(keyOf(path)) ? children.moves : children.moves.slice(0, BEST);
}

/** `set` with `keys` added. */
function adding(set: ReadonlySet<string>, keys: readonly string[]): ReadonlySet<string> {
  return new Set([...set, ...keys]);
}

/** `tree` with the node at `path` expanded, and its best few moves too if they are known. */
function openedTwoDeep(tree: Tree, path: Path): Tree {
  const children = tree.children.get(keyOf(path));
  const best =
    children?.kind === "ranked"
      ? children.moves
          .slice(0, BEST)
          .map((move) => [...path, move.vertex])
          .filter((child) => openable(tree, child))
      : [];
  return { ...tree, expanded: adding(tree.expanded, [path, ...best].map(keyOf)) };
}

/**
 * The next node to ask the children of: the first shown node, in the panel's order from its root,
 * that is expanded and whose children are not known. Undefined once every shown node is known or
 * waiting.
 */
export function wanted(tree: Tree): Path | undefined {
  const visit = (path: Path): Path | undefined => {
    if (!tree.expanded.has(keyOf(path)) || !openable(tree, path)) {
      return undefined;
    }
    const children = tree.children.get(keyOf(path));
    switch (children?.kind) {
      case undefined:
        return path;
      case "waiting":
      case "failed":
        return undefined;
      case "ranked":
        return shownMoves(tree, path, children).reduce<Path | undefined>(
          (found, move) => found ?? visit([...path, move.vertex]),
          undefined,
        );
    }
  };
  return visit(tree.focus);
}

/** `tree` once the children of the node at `path` have been asked for. */
export function asked(tree: Tree, path: Path): Tree {
  return { ...tree, children: new Map([...tree.children, [keyOf(path), { kind: "waiting" }]]) };
}

/**
 * `tree` once the children of the node at `path` of the position numbered `position` are known:
 * unchanged if that is not the tree's position (a stale answer). The panel's root, once known, is
 * opened two levels deep: its best moves are expanded too.
 */
export function answered(tree: Tree, position: number, path: Path, children: Children): Tree {
  if (position !== tree.position) {
    return tree;
  }
  const known = { ...tree, children: new Map([...tree.children, [keyOf(path), children]]) };
  return keyOf(path) === keyOf(tree.focus) ? openedTwoDeep(known, path) : known;
}

/** `tree` after the player's `command`. */
export function apply(tree: Tree, command: Command): Tree {
  const key = keyOf(command.path);
  switch (command.kind) {
    case "expand":
      return openable(tree, command.path)
        ? { ...tree, expanded: adding(tree.expanded, [key]) }
        : tree;
    case "collapse":
      return {
        ...tree,
        expanded: new Set([...tree.expanded].filter((expanded) => expanded !== key)),
      };
    case "showAll":
      return { ...tree, all: adding(tree.all, [key]) };
    case "focus":
      return openable(tree, command.path)
        ? openedTwoDeep({ ...tree, focus: command.path }, command.path)
        : tree;
  }
}

/** A step of the breadcrumb trail: a node from the origin to the panel's root. */
export interface Crumb {
  readonly path: Path;
  /** The move that leads to it; undefined for the origin. */
  readonly move: RankedMove | undefined;
}

/** The breadcrumb trail: every node from the origin to the panel's root, in order. */
export function trail(tree: Tree): readonly Crumb[] {
  return Array.from({ length: tree.focus.length + 1 }, (_, length) => {
    const path = tree.focus.slice(0, length);
    return { path, move: moveAt(tree, path) };
  });
}

/** An item of the panel's tree, in the order shown: a move, or the "show all" of a node. */
export type Item =
  | {
      readonly kind: "move";
      readonly id: string;
      readonly path: Path;
      /** Its depth below the panel's root, from 1. */
      readonly level: number;
      readonly move: RankedMove;
      /** The player who makes the move. */
      readonly mover: Player;
      /** Whether it has children to show: someone is to move after it. */
      readonly openable: boolean;
      readonly expanded: boolean;
    }
  | {
      readonly kind: "more";
      readonly id: string;
      /** The node whose moves it shows. */
      readonly parent: Path;
      readonly level: number;
      /** How many of its moves are hidden. */
      readonly hidden: number;
    };

/** The id of the item of the move that leads to the node at `path`. */
export function moveId(path: Path): string {
  return `m:${keyOf(path)}`;
}

/** The id of the "show all" item of the node at `path`. */
export function moreId(path: Path): string {
  return `a:${keyOf(path)}`;
}

/** Every item of the panel's tree, in the order shown: the moves under its root, depth first. */
export function items(tree: Tree): readonly Item[] {
  const under = (path: Path, level: number): readonly Item[] => {
    const children = tree.children.get(keyOf(path));
    if (!tree.expanded.has(keyOf(path)) || children?.kind !== "ranked") {
      return [];
    }
    const shown = shownMoves(tree, path, children);
    const moves = shown.flatMap((move): Item[] => {
      const child = [...path, move.vertex];
      const item: Item = {
        kind: "move",
        id: moveId(child),
        path: child,
        level,
        move,
        mover: children.mover,
        openable: move.next.kind === "toMove",
        expanded: tree.expanded.has(keyOf(child)),
      };
      return [item, ...under(child, level + 1)];
    });
    const hidden = children.moves.length - shown.length;
    return hidden > 0
      ? [...moves, { kind: "more", id: moreId(path), parent: path, level, hidden }]
      : moves;
  };
  return under(tree.focus, 1);
}

/** Where the keyboard focus is in the panel, as far as the tree is concerned. */
export type Spot =
  /** On an item of the tree. */
  | { readonly kind: "item"; readonly id: string }
  /** On the breadcrumb of the node at `path`. */
  | { readonly kind: "crumb"; readonly path: Path }
  /**
   * On the tree's area, waiting for the moves of the panel's root at `root` to be shown: the focus
   * lands there when the item or crumb it was on goes and the root shows no move yet.
   */
  | { readonly kind: "waiting"; readonly root: Path };

/** Whether `spot` is shown in `tree`: its item listed, its crumb in the trail, or its root waiting. */
export function spotShown(tree: Tree, spot: Spot): boolean {
  switch (spot.kind) {
    case "item":
      return items(tree).some((item) => item.id === spot.id);
    case "crumb":
      // The trail is shown only away from the origin, and holds every node up to the focus.
      return (
        tree.focus.length > 0 && keyOf(spot.path) === keyOf(tree.focus.slice(0, spot.path.length))
      );
    case "waiting":
      return keyOf(spot.root) === keyOf(tree.focus) && items(tree).length === 0;
  }
}

/**
 * Where the keyboard focus goes when the panel's tree changes from `before` to `after` (by a
 * command, or an answer) while it is at `at`: undefined if it stays. It stays wherever it still
 * is shown. Otherwise, after a change of the panel's root, it goes to the root's first item;
 * within the same root, to the item now in the place of the one that went (where a "show all"
 * was, the first move it shows); and while the root shows no item yet, to `waiting`, from which
 * it goes to the first item once there is one. So the focus is never dropped from the panel.
 */
export function refocus(
  before: Tree,
  after: Tree,
  at: Spot,
): Exclude<Spot, { kind: "crumb" }> | undefined {
  if (spotShown(after, at)) {
    return undefined;
  }
  const shown = items(after);
  const sameRoot = before.position === after.position && keyOf(before.focus) === keyOf(after.focus);
  const index =
    sameRoot && at.kind === "item" ? items(before).findIndex((item) => item.id === at.id) : 0;
  const next = shown[Math.max(0, Math.min(index, shown.length - 1))];
  return next === undefined
    ? { kind: "waiting", root: after.focus }
    : { kind: "item", id: next.id };
}

/** What a key does in the panel's tree: where the focus goes, and what the tree does. */
export interface KeyAction {
  /** The id of the item that takes the focus, if it moves. */
  readonly to?: string;
  /** What the tree does, if anything. */
  readonly command?: Command;
}

/** What Enter does on `item`: opens or closes a node, or shows all the moves of a "show all". */
function enter(item: Item): KeyAction {
  switch (item.kind) {
    case "move":
      return item.openable
        ? { command: { kind: item.expanded ? "collapse" : "expand", path: item.path } }
        : {};
    case "more":
      return { command: { kind: "showAll", path: item.parent } };
  }
}

/**
 * What `key` does on the item `at` of `shown`, the items in order, as the WAI-ARIA tree pattern
 * says: the arrows move up and down, Right expands a closed node or moves to its first child, Left
 * collapses an open node or moves to its parent, Home and End move to the first and last items;
 * Enter opens or closes a node, or shows all the moves of a "show all"; F focuses a node. Undefined
 * for any other key, which the tree leaves to the page.
 */
export function keyAction(shown: readonly Item[], at: string, key: string): KeyAction | undefined {
  const index = shown.findIndex((item) => item.id === at);
  const item = shown[index];
  if (item === undefined) {
    return undefined;
  }
  const to = (target: Item | undefined): KeyAction =>
    target === undefined ? {} : { to: target.id };
  const parent = item.kind === "move" ? parentOf(item.path) : item.parent;
  const up = (): KeyAction =>
    parent !== undefined && item.level > 1 ? { to: moveId(parent) } : {};
  switch (key) {
    case "ArrowDown":
      return to(shown[index + 1]);
    case "ArrowUp":
      return to(shown[index - 1]);
    case "Home":
      return to(shown[0]);
    case "End":
      return to(shown.at(-1));
    case "ArrowRight":
      if (item.kind !== "move" || !item.openable) {
        return {};
      }
      if (!item.expanded) {
        return { command: { kind: "expand", path: item.path } };
      }
      return to(shown[index + 1]?.level === item.level + 1 ? shown[index + 1] : undefined);
    case "ArrowLeft":
      return item.kind === "move" && item.expanded
        ? { command: { kind: "collapse", path: item.path } }
        : up();
    case "Enter":
      return enter(item);
    case "f":
    case "F":
      return item.kind === "move" && item.openable
        ? { command: { kind: "focus", path: item.path } }
        : {};
    default:
      return undefined;
  }
}
