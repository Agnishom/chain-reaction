// The analysis panel's tree as an outline: the items it shows, in order, as a WAI-ARIA tree
// (docs/design/analysis-mode.md). The panel draws the same items as a node-link tree
// (tree-layout.ts); this module says which items there are, how they nest, what the keys do and
// where the keyboard focus goes when the tree changes. Pure, so that it is tested without a
// browser.
//
// The items are the moves the origin's nodes show (`shown` in analysis-tree.ts), depth first: a
// move, a run of equal moves shown as one ("3 equally good moves"), whose moves are its children
// once it is opened (until then, what its first move shows, as an example of what follows), and
// the "show all" of a node with more moves than its best few.

import {
  type Command,
  type Entry,
  type MoveView,
  type Path,
  type Tree,
  keyOf,
  moveAt,
  openable,
  shown,
  tieKey,
} from "./analysis-tree";
import type { Player, Score } from "./engine";

/** What every item has. */
interface Common {
  /** Its id, unique in the outline: from the path, so that it is kept as the tree grows. */
  readonly id: string;
  /** Its depth in the outline, from 1 for the origin's moves. */
  readonly level: number;
  /** The id of its parent item; undefined for the origin's moves. */
  readonly parent: string | undefined;
  /** Its place among its siblings, from 1, and their number. */
  readonly posinset: number;
  readonly setsize: number;
}

/** An item of the outline. */
export type Item =
  | (Common & {
      readonly kind: "move";
      /** The node the move leads to. */
      readonly path: Path;
      readonly move: MoveView;
      /** The player who makes it. */
      readonly mover: Player;
      /** The score of the best move there, for the mover: what the move is compared with. */
      readonly best: Score;
      /** Whether someone is to move after it, so that it has moves of its own. */
      readonly openable: boolean;
      /** Whether it shows its best few moves, or only its line. */
      readonly mode: "expanded" | "line";
      /** Whether it shows any move. */
      readonly showing: boolean;
      /** Whether what is known of it comes from the study of an earlier position. */
      readonly earlier: boolean;
    })
  | (Common & {
      readonly kind: "tie";
      /** The node whose moves they are. */
      readonly path: Path;
      readonly tie: number;
      readonly moves: readonly MoveView[];
      readonly mover: Player;
      readonly best: Score;
      /** Whether its moves are shown one by one. */
      readonly open: boolean;
    })
  | (Common & {
      readonly kind: "more";
      /** The node whose moves it shows. */
      readonly path: Path;
      /** How many entries it hides. */
      readonly hidden: number;
    });

/** The id of the item of the move that leads to the node at `path`. */
export function moveId(path: Path): string {
  return `m:${keyOf(path)}`;
}

/** The id of the item of the run of equal moves `tie` of the node at `path`. */
export function tieId(path: Path, tie: number): string {
  return `t:${tieKey(path, tie)}`;
}

/** The id of the "show all" item of the node at `path`. */
export function moreId(path: Path): string {
  return `a:${keyOf(path)}`;
}

/** Every item of the outline, in order: the origin's moves and what they show, depth first. */
export function outline(tree: Tree): readonly Item[] {
  /** The items of the moves of the node at `path`, under the item `parent`. */
  const under = (path: Path, level: number, parent: string | undefined): readonly Item[] => {
    const children = tree.children.get(keyOf(path));
    if (children?.kind !== "ranked" || !openable(tree, path)) {
      return [];
    }
    const { mover } = children;
    const best = children.moves[0]?.score ?? { kind: "estimate", value: 0 };
    const view = shown(tree, path, children);
    const setsize = view.entries.length + (view.hidden > 0 ? 1 : 0);
    const moveItems = (
      move: MoveView,
      level: number,
      parent: string | undefined,
      posinset: number,
      setsize: number,
    ): readonly Item[] => {
      const child = [...path, move.vertex];
      const isOpen = move.next.kind === "toMove";
      const below = isOpen ? under(child, level + 1, moveId(child)) : [];
      const item: Item = {
        kind: "move",
        id: moveId(child),
        level,
        parent,
        posinset,
        setsize,
        path: child,
        move,
        mover,
        best,
        openable: isOpen,
        mode: tree.expanded.has(keyOf(child)) ? "expanded" : "line",
        showing: below.length > 0,
        earlier: children.source.kind === "earlier",
      };
      return [item, ...below];
    };
    const entryItems = (entry: Entry, index: number): readonly Item[] => {
      switch (entry.kind) {
        case "move":
          return moveItems(entry.move, level, parent, index + 1, setsize);
        case "tie": {
          const id = tieId(path, entry.tie);
          const open = tree.ties.has(tieKey(path, entry.tie));
          const item: Item = {
            kind: "tie",
            id,
            level,
            parent,
            posinset: index + 1,
            setsize,
            path,
            tie: entry.tie,
            moves: entry.moves,
            mover,
            best,
            open,
          };
          if (open) {
            return [
              item,
              ...entry.moves.flatMap((move, at) =>
                moveItems(move, level + 1, id, at + 1, entry.moves.length),
              ),
            ];
          }
          // Closed, the run shows the line of its first move, as an example of what follows.
          const first = entry.moves[0];
          return first?.next.kind === "toMove"
            ? [item, ...under([...path, first.vertex], level + 1, id)]
            : [item];
        }
      }
    };
    const more: readonly Item[] =
      view.hidden > 0
        ? [
            {
              kind: "more",
              id: moreId(path),
              level,
              parent,
              posinset: setsize,
              setsize,
              path,
              hidden: view.hidden,
            },
          ]
        : [];
    return [...view.entries.flatMap(entryItems), ...more];
  };
  return under([], 1, undefined);
}

/** A step of the trail back to now: a node from the origin to the focus. */
export interface Crumb {
  readonly path: Path;
  /** The move that leads to it; undefined for the origin. */
  readonly move: MoveView | undefined;
}

/** The trail: every node from the origin to the focus, in order. */
export function trail(tree: Tree): readonly Crumb[] {
  return Array.from({ length: tree.focus.length + 1 }, (_, length) => {
    const path = tree.focus.slice(0, length);
    return { path, move: moveAt(tree, path) };
  });
}

/** What the player can do with an item from the keyboard, besides moving the focus. */
export type KeyCommand =
  | { readonly kind: "tree"; readonly command: Command }
  /** Makes the move of the origin at the end of `path`, one move long, on the board. */
  | { readonly kind: "play"; readonly path: Path };

/** What a key does in the tree: where the focus goes, and what is done. */
export interface KeyAction {
  /** The id of the item that takes the focus, if it moves. */
  readonly to?: string;
  /** What is done, if anything. */
  readonly command?: KeyCommand;
}

/** A command to the tree, as a key's. */
function toTree(command: Command): KeyCommand {
  return { kind: "tree", command };
}

/** What Enter does on `item`: opens or closes a node or a run, or shows all of a "show all". */
function enter(item: Item): KeyAction {
  switch (item.kind) {
    case "move":
      return item.openable
        ? {
            command: toTree({
              kind: item.mode === "expanded" ? "collapse" : "expand",
              path: item.path,
            }),
          }
        : {};
    case "tie":
      return {
        command: toTree({
          kind: item.open ? "closeTie" : "openTie",
          path: item.path,
          tie: item.tie,
        }),
      };
    case "more":
      return { command: toTree({ kind: "showAll", path: item.path }) };
  }
}

/**
 * The move P plays from `item`, as a path one move long, if any: a move of the origin; or the first
 * move of a run of the origin's equal moves, the one the search would choose among them (see
 * docs/algorithm.md).
 */
export function playOf(item: Item): Path | undefined {
  switch (item.kind) {
    case "move":
      return item.path.length === 1 ? item.path : undefined;
    case "tie": {
      const first = item.moves[0];
      return item.path.length === 0 && first !== undefined ? [first.vertex] : undefined;
    }
    case "more":
      return undefined;
  }
}

/**
 * What `key` does on the item `at` of `items`, in order, as the WAI-ARIA tree pattern says: the
 * arrows move up and down, Home and End to the first and last items; Right shows a node's best
 * few moves (it showed only its line) or opens a run, or else moves to the first child; Left
 * shows only a node's line again or closes a run, or else moves to the parent; Enter does the
 * first of these, or shows all of a "show all"; F focuses a node; P plays a move of the origin
 * (`playOf`).
 * Undefined for any other key, which the tree leaves to the page.
 */
export function keyAction(items: readonly Item[], at: string, key: string): KeyAction | undefined {
  const index = items.findIndex((item) => item.id === at);
  const item = items[index];
  if (item === undefined) {
    return undefined;
  }
  const to = (target: Item | undefined): KeyAction =>
    target === undefined ? {} : { to: target.id };
  const next = items[index + 1];
  const firstChild = (): KeyAction => to(next?.parent === item.id ? next : undefined);
  const up = (): KeyAction => (item.parent === undefined ? {} : { to: item.parent });
  switch (key) {
    case "ArrowDown":
      return to(next);
    case "ArrowUp":
      return to(items[index - 1]);
    case "Home":
      return to(items[0]);
    case "End":
      return to(items.at(-1));
    case "ArrowRight":
      switch (item.kind) {
        case "move":
          return !item.openable
            ? {}
            : item.mode === "line"
              ? { command: toTree({ kind: "expand", path: item.path }) }
              : firstChild();
        case "tie":
          return item.open
            ? firstChild()
            : { command: toTree({ kind: "openTie", path: item.path, tie: item.tie }) };
        case "more":
          return {};
      }
      break;
    case "ArrowLeft":
      switch (item.kind) {
        case "move":
          return item.openable && item.mode === "expanded"
            ? { command: toTree({ kind: "collapse", path: item.path }) }
            : up();
        case "tie":
          return item.open
            ? { command: toTree({ kind: "closeTie", path: item.path, tie: item.tie }) }
            : up();
        case "more":
          return up();
      }
      break;
    case "Enter":
      return enter(item);
    case "f":
    case "F":
      return item.kind === "move" && item.openable
        ? { command: toTree({ kind: "focus", path: item.path }) }
        : {};
    case "p":
    case "P": {
      const path = playOf(item);
      return path === undefined ? {} : { command: { kind: "play", path } };
    }
    default:
      return undefined;
  }
}

/**
 * Where the keyboard focus goes when the outline changes from `before` to `after` (by a command,
 * or an answer) while it is on the item `at`: undefined if it stays, which it does while the item
 * is shown. Otherwise, within the same position, to the item now in its place (where a "show
 * all" or a run was, the first move it shows); after a move on the board, to the first item; and
 * while there is no item yet, to `waiting`, from which it goes to the first item once there is
 * one. So the focus is never dropped from the panel.
 */
export function refocus(
  before: readonly Item[],
  after: readonly Item[],
  samePosition: boolean,
  at: string | undefined,
): { readonly kind: "item"; readonly id: string } | { readonly kind: "waiting" } | undefined {
  if (at !== undefined && after.some((item) => item.id === at)) {
    return undefined;
  }
  const index = samePosition && at !== undefined ? before.findIndex((item) => item.id === at) : 0;
  const next = after[Math.max(0, Math.min(index, after.length - 1))];
  return next === undefined ? { kind: "waiting" } : { kind: "item", id: next.id };
}
