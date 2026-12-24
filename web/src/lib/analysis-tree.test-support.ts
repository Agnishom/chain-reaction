// A made-up game tree for the tests of the analysis tree and its outline: rankings that do not
// rely on the rules, and the analyst's way of answering what the tree wants.

import * as fc from "fast-check";
import { expect } from "vitest";
import {
  type Children,
  type Command,
  type MoveView,
  type Path,
  type Tree,
  answered,
  apply,
  asked,
  keyOf,
  treeAt,
  wanted,
} from "./analysis-tree";
import { outline } from "./tree-outline";

/** The steps of the made-up study. */
const STEPS = 1;

/** A made-up board for each node, so that moves can be told apart by their board. */
const boards = new Map<string, MoveView["board"]>();
export function boardAt(path: Path): MoveView["board"] {
  const key = keyOf(path);
  const known = boards.get(key) ?? { contents: [], players: [] };
  boards.set(key, known);
  return known;
}

/**
 * A made-up game, as the analysis worker would rank it: from the node at `path`, some moves (more
 * than `BEST` at some nodes), made by the player of the parity of the depth, in runs of equal
 * scores of one to three moves, some of which end the game, ranked at `steps` steps. The tree
 * must not rely on the rules, so the tests do not either.
 */
export function ranking(path: Path, steps = STEPS): Children {
  const seed = path.reduce((sum, vertex) => sum + vertex + 1, 0);
  const count = 2 + ((seed * 7) % 9);
  // A new run starts after a move unless the seed says otherwise: runs of one to three moves.
  const ties = Array.from({ length: count }, (_, vertex) => vertex).reduce<number[]>(
    (runs, vertex) => [
      ...runs,
      vertex === 0 ? 0 : (runs.at(-1) ?? 0) + ((seed + vertex) % 3 === 0 ? 0 : 1),
    ],
    [],
  );
  const moves = ties.map((tie, vertex): MoveView => ({
    vertex,
    score: { kind: "estimate", value: 100 - tie },
    board: boardAt([...path, vertex]),
    next: (vertex + path.length) % 4 === 3 ? overNext : { kind: "toMove", player: path.length % 2 },
    effect: { explosions: 0, captured: 0, settling: { kind: "stable" } },
    line: [],
    spread: { kind: "unmeasured" },
    tie,
  }));
  return { kind: "ranked", mover: path.length % 2, moves, source: { kind: "ranking", steps } };
}

const overNext: MoveView["next"] = {
  kind: "over",
  end: { kind: "eliminated", winner: 0 },
};

/**
 * `tree` once the study has ranked the origin (if it had not), and every node the tree wants is
 * asked for and answered, one at a time, as the analyst does.
 */
export function settle(tree: Tree): { tree: Tree; asked: readonly Path[] } {
  const all: Path[] = [];
  let current =
    tree.children.get(keyOf([]))?.kind === "ranked"
      ? tree
      : answered(tree, tree.position, [], ranking([]));
  for (let path = wanted(current); path !== undefined; path = wanted(current)) {
    all.push(path);
    current = answered(asked(current, path), current.position, path, ranking(path));
    expect(all.length).toBeLessThan(500);
  }
  return { tree: current, asked: all };
}

/** Whether the node at `path` is drawn: some item of the outline leads to it. */
export function drawn(tree: Tree, path: Path): boolean {
  return outline(tree).some((item) => item.kind === "move" && keyOf(item.path) === keyOf(path));
}

/** A command on one of the items shown in `tree`, picked by `pick`. */
export function commandOn(tree: Tree, pick: number, kind: Command["kind"]): Command {
  const items = outline(tree);
  const item = items[pick % Math.max(items.length, 1)];
  if (item === undefined) {
    return { kind: "expand", path: [] };
  }
  switch (kind) {
    case "openTie":
    case "closeTie":
      return item.kind === "tie"
        ? { kind, path: item.path, tie: item.tie }
        : { kind, path: item.path.slice(0, -1), tie: 0 };
    case "expand":
    case "collapse":
    case "showAll":
    case "focus":
      return { kind, path: item.path };
  }
}

export const arbitraryCommands = fc.array(
  fc.record({
    pick: fc.nat(),
    kind: fc.constantFrom<Command["kind"]>(
      "expand",
      "collapse",
      "showAll",
      "openTie",
      "closeTie",
      "focus",
    ),
  }),
  { maxLength: 12 },
);

/** `tree` after `commands`, each settled. */
export function played(commands: readonly { pick: number; kind: Command["kind"] }[]): Tree {
  return commands.reduce(
    (tree, { pick, kind }) => settle(apply(tree, commandOn(tree, pick, kind))).tree,
    settle(treeAt(1)).tree,
  );
}
