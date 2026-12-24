import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import {
  BEST,
  type Children,
  type Command,
  type Item,
  type Path,
  type Tree,
  answered,
  apply,
  asked,
  items,
  keyAction,
  keyOf,
  moveAt,
  moveId,
  openable,
  refocus,
  type Spot,
  spotShown,
  trail,
  treeAt,
  wanted,
} from "./analysis-tree";
import type { RankedMove } from "./engine";

/**
 * A made-up game, as the analysis worker would rank it: from the node at `path`, some moves (more
 * than `BEST` at some nodes), made by the player of the parity of the depth, some of which end
 * the game. The tree must not rely on the rules, so the tests do not either.
 */
function ranking(path: Path): Children {
  const count = 2 + ((path.reduce((sum, vertex) => sum + vertex + 1, 0) * 7) % 7);
  const moves = Array.from({ length: count }, (_, vertex): RankedMove => ({
    vertex,
    score: { kind: "estimate", value: count - vertex },
    board: { contents: [], players: [] },
    next: (vertex + path.length) % 4 === 3 ? overNext : { kind: "toMove", player: path.length % 2 },
  }));
  return { kind: "ranked", mover: path.length % 2, moves };
}

const overNext: RankedMove["next"] = {
  kind: "over",
  end: { kind: "eliminated", winner: 0 },
};

/** `tree` once every node it wants is asked for and answered, one at a time, as the analyst does. */
function settle(tree: Tree): { tree: Tree; asked: readonly Path[] } {
  const all: Path[] = [];
  let current = tree;
  for (let path = wanted(current); path !== undefined; path = wanted(current)) {
    all.push(path);
    current = answered(asked(current, path), current.position, path, ranking(path));
    expect(all.length).toBeLessThan(500);
  }
  return { tree: current, asked: all };
}

/** The moves of `item`s, by path, in order. */
function moveItems(shown: readonly Item[]): Extract<Item, { kind: "move" }>[] {
  return shown.flatMap((item) => (item.kind === "move" ? [item] : []));
}

/** Whether `path` is shown: every node from the panel's root down to its parent is expanded. */
function visible(tree: Tree, path: Path): boolean {
  if (path.length <= tree.focus.length) {
    return keyOf(path) === keyOf(tree.focus);
  }
  return Array.from({ length: path.length - tree.focus.length }, (_, i) =>
    path.slice(0, tree.focus.length + i),
  ).every((ancestor) => tree.expanded.has(keyOf(ancestor)));
}

/** A command on one of the moves shown in `tree`, or on its root, picked by `pick`. */
function commandOn(tree: Tree, pick: number, kind: Command["kind"]): Command {
  const paths = [tree.focus, ...moveItems(items(tree)).map((item) => item.path)];
  return { kind, path: paths[pick % paths.length] ?? [] };
}

const arbitraryCommands = fc.array(
  fc.record({
    pick: fc.nat(),
    kind: fc.constantFrom<Command["kind"]>("expand", "collapse", "showAll", "focus"),
  }),
  { maxLength: 12 },
);

describe("the analysis tree", () => {
  it("opens two levels deep: the moves of the position, and the best replies to its best", () => {
    const { tree, asked: paths } = settle(treeAt(1));
    const root = ranking([]);
    expect(root.kind).toBe("ranked");
    if (root.kind !== "ranked") {
      return;
    }
    const best = root.moves.slice(0, BEST);
    const opened = best.filter((move) => move.next.kind === "toMove").map((move) => [move.vertex]);
    // The root first, then its best moves in order: nothing else is asked for.
    expect(paths).toEqual([[], ...opened]);
    const shown = items(tree);
    expect(
      moveItems(shown)
        .filter((item) => item.level === 1)
        .map((item) => item.path),
    ).toEqual(best.map((move) => [move.vertex]));
    for (const item of moveItems(shown).filter((item) => item.level === 2)) {
      expect(opened.map(keyOf)).toContain(keyOf(item.path.slice(0, 1)));
    }
    // A position with more than the best few moves offers the rest.
    expect(shown.some((item) => item.kind === "more")).toBe(root.moves.length > BEST);
  });

  it(
    "asks for exactly the shown nodes that are expanded and open, one at a time, whatever the " +
      "player does, and shows every known move of them in the panel's order",
    async () => {
      await fc.assert(
        fc.property(arbitraryCommands, (commands) => {
          let { tree } = settle(treeAt(1));
          const ever = new Set(tree.children.keys());
          for (const { pick, kind } of commands) {
            const before = new Set(tree.expanded);
            const settled = settle(apply(tree, commandOn(tree, pick, kind)));
            tree = settled.tree;
            for (const path of settled.asked) {
              // Only shown, expanded, open nodes, never asked twice.
              expect(visible(tree, path)).toBe(true);
              expect(tree.expanded.has(keyOf(path))).toBe(true);
              expect(openable(tree, path)).toBe(true);
              expect(ever.has(keyOf(path))).toBe(false);
              ever.add(keyOf(path));
            }
            // A collapse asks nothing; only an expansion or a focus opens nodes.
            if (kind === "collapse") {
              expect(settled.asked).toEqual([]);
            }
            if (kind !== "focus") {
              expect(
                [...tree.expanded].filter((key) => !before.has(key)).length,
              ).toBeLessThanOrEqual(kind === "expand" ? 1 : 0);
            }
            expect(wanted(tree)).toBeUndefined();
            // Every item shown is a move of a ranked, shown, expanded node, at its depth.
            for (const item of moveItems(items(tree))) {
              const parent = item.path.slice(0, -1);
              expect(visible(tree, item.path)).toBe(true);
              expect(tree.children.get(keyOf(parent))?.kind).toBe("ranked");
              expect(item.level).toBe(item.path.length - tree.focus.length);
              expect(item.move).toEqual(moveAt(tree, item.path));
            }
          }
        }),
      );
    },
  );

  it("focuses a move: it becomes the root, opened two levels deep, with a trail back", async () => {
    await fc.assert(
      fc.property(arbitraryCommands, fc.nat(), (commands, pick) => {
        let { tree } = settle(treeAt(1));
        for (const { pick: at, kind } of commands) {
          tree = settle(apply(tree, commandOn(tree, at, kind))).tree;
        }
        const target = commandOn(tree, pick, "focus").path;
        const focused = settle(apply(tree, { kind: "focus", path: target })).tree;
        if (!openable(tree, target)) {
          expect(focused).toEqual(tree);
          return;
        }
        expect(focused.focus).toEqual(target);
        // The trail runs from the position on the board to the focus, through each move.
        const crumbs = trail(focused);
        expect(crumbs.map((crumb) => crumb.path)).toEqual(
          Array.from({ length: target.length + 1 }, (_, length) => target.slice(0, length)),
        );
        expect(crumbs[0]?.move).toBeUndefined();
        for (const crumb of crumbs.slice(1)) {
          expect(crumb.move?.vertex).toBe(crumb.path.at(-1));
        }
        // Its moves are the panel's first level, and its best few open moves are expanded.
        const children = focused.children.get(keyOf(target));
        expect(children?.kind).toBe("ranked");
        if (children?.kind !== "ranked") {
          return;
        }
        const first = moveItems(items(focused)).filter((item) => item.level === 1);
        expect(first.map((item) => item.path)).toEqual(
          (focused.all.has(keyOf(target)) ? children.moves : children.moves.slice(0, BEST)).map(
            (move) => [...target, move.vertex],
          ),
        );
        for (const item of first.slice(0, BEST).filter((item) => item.openable)) {
          expect(item.expanded).toBe(true);
        }
        // A breadcrumb zooms back out: the origin's tree is the one before, still known.
        const back = apply(focused, { kind: "focus", path: [] });
        expect(back.focus).toEqual([]);
        expect(wanted(back)).toBeUndefined();
      }),
    );
  });

  it("starts afresh for a new position, and ignores answers about the last one", async () => {
    await fc.assert(
      fc.property(arbitraryCommands, (commands) => {
        let { tree } = settle(treeAt(1));
        for (const { pick, kind } of commands) {
          tree = settle(apply(tree, commandOn(tree, pick, kind))).tree;
        }
        // The answer to a request made before the board moved on comes after it did.
        const pending = wanted(apply(tree, commandOn(tree, 0, "showAll"))) ?? [];
        const next = treeAt(2);
        expect(next.focus).toEqual([]);
        expect(next.children.size).toBe(0);
        expect(wanted(next)).toEqual([]);
        expect(answered(next, 1, pending, ranking(pending))).toBe(next);
        expect(answered(next, 1, [], ranking([]))).toBe(next);
        expect(settle(next).tree.children.get(keyOf([]))).toEqual(ranking([]));
      }),
    );
  });
});

describe("the analysis tree's keys", () => {
  it("follow the WAI-ARIA tree pattern", async () => {
    await fc.assert(
      fc.property(arbitraryCommands, fc.nat(), (commands, pick) => {
        let { tree } = settle(treeAt(1));
        for (const { pick: at, kind } of commands) {
          tree = settle(apply(tree, commandOn(tree, at, kind))).tree;
        }
        const shown = items(tree);
        const index = pick % shown.length;
        const item = shown[index];
        if (item === undefined) {
          return;
        }
        const press = (key: string) => keyAction(shown, item.id, key);
        expect(press("ArrowDown")).toEqual(
          shown[index + 1] === undefined ? {} : { to: shown[index + 1]?.id },
        );
        expect(press("ArrowUp")).toEqual(
          shown[index - 1] === undefined ? {} : { to: shown[index - 1]?.id },
        );
        expect(press("Home")).toEqual({ to: shown[0]?.id });
        expect(press("End")).toEqual({ to: shown.at(-1)?.id });
        expect(press("x")).toBeUndefined();
        const parent = item.kind === "move" ? item.path.slice(0, -1) : item.parent;
        const toParent = item.level > 1 ? { to: moveId(parent) } : {};
        switch (item.kind) {
          case "more":
            expect(press("Enter")).toEqual({ command: { kind: "showAll", path: item.parent } });
            expect(press("ArrowLeft")).toEqual(toParent);
            expect(press("ArrowRight")).toEqual({});
            expect(press("f")).toEqual({});
            break;
          case "move":
            if (!item.openable) {
              expect(press("Enter")).toEqual({});
              expect(press("ArrowRight")).toEqual({});
              expect(press("ArrowLeft")).toEqual(toParent);
              expect(press("F")).toEqual({});
            } else if (item.expanded) {
              expect(press("Enter")).toEqual({ command: { kind: "collapse", path: item.path } });
              expect(press("ArrowLeft")).toEqual({
                command: { kind: "collapse", path: item.path },
              });
              // Right moves to the first child, which follows it.
              expect(press("ArrowRight")).toEqual({ to: shown[index + 1]?.id });
              expect(shown[index + 1]?.level).toBe(item.level + 1);
              expect(press("F")).toEqual({ command: { kind: "focus", path: item.path } });
            } else {
              expect(press("Enter")).toEqual({ command: { kind: "expand", path: item.path } });
              expect(press("ArrowRight")).toEqual({ command: { kind: "expand", path: item.path } });
              expect(press("ArrowLeft")).toEqual(toParent);
              expect(press("f")).toEqual({ command: { kind: "focus", path: item.path } });
            }
            break;
        }
        // A parent that the focus moves to is an item shown.
        const left = press("ArrowLeft");
        if (left?.to !== undefined) {
          expect(shown.some((shownItem) => shownItem.id === left.to)).toBe(true);
        }
      }),
    );
  });
});

/**
 * The trees the panel shows after `command` on `tree`, as the analyst does it: the command, with
 * the node it then wants asked for, then each answer in turn, with the next node asked for.
 */
function afterCommand(tree: Tree, command: Command): readonly Tree[] {
  const shown: Tree[] = [];
  let current = apply(tree, command);
  for (let path = wanted(current); ; path = wanted(current)) {
    shown.push(path === undefined ? current : asked(current, path));
    if (path === undefined) {
      return shown;
    }
    current = answered(asked(current, path), current.position, path, ranking(path));
    expect(shown.length).toBeLessThan(500);
  }
}

/** Every place the keyboard focus can be in the panel showing `tree`. */
function spotsOf(tree: Tree): readonly Spot[] {
  const shown = items(tree);
  return [
    ...shown.map((item): Spot => ({ kind: "item", id: item.id })),
    ...(tree.focus.length > 0
      ? trail(tree).map((crumb): Spot => ({ kind: "crumb", path: crumb.path }))
      : []),
    ...(shown.length === 0 ? [{ kind: "waiting", root: tree.focus } satisfies Spot] : []),
  ];
}

/** Where the focus ends up from `at` through the trees `shown`, in turn, from `tree`. */
function follow(tree: Tree, shown: readonly Tree[], at: Spot): Spot {
  let before = tree;
  let place = at;
  for (const after of shown) {
    const to = refocus(before, after, place);
    // It stays exactly where it is still shown, and otherwise goes to a place shown.
    expect(to === undefined).toBe(spotShown(after, place));
    if (to !== undefined) {
      expect(spotShown(after, to)).toBe(true);
      place = to;
    }
    before = after;
  }
  return place;
}

describe("the analysis panel's focus", () => {
  it(
    "stays where it still is shown, and otherwise goes to a place shown, whatever the player " +
      "does, as the answers come: it is never dropped, and it waits only for an answer",
    async () => {
      await fc.assert(
        fc.property(arbitraryCommands, fc.nat(), (commands, at) => {
          let tree = settle(treeAt(1)).tree;
          for (const { pick, kind } of commands) {
            const spots = spotsOf(tree);
            const spot = spots[at % spots.length];
            if (spot === undefined) {
              throw new Error("the panel shows no place for the focus");
            }
            // A command the panel can give: on one of its moves.
            const moves = moveItems(items(tree));
            const on = moves[pick % moves.length];
            if (on === undefined) {
              throw new Error("the panel shows no move");
            }
            const shown = afterCommand(tree, { kind, path: on.path });
            expect(follow(tree, shown, spot).kind).not.toBe("waiting");
            tree = shown.at(-1) ?? tree;
          }
        }),
      );
    },
  );

  it(
    "goes from a move focused before its replies are known to the new root's first move, " +
      "through its area while they are asked for; and from the origin's crumb to its first move",
    async () => {
      await fc.assert(
        fc.property(arbitraryCommands, fc.nat(), (commands, pick) => {
          let tree = settle(treeAt(1)).tree;
          for (const { pick: on, kind } of commands) {
            tree = settle(apply(tree, commandOn(tree, on, kind))).tree;
          }
          const unknown = moveItems(items(tree)).filter(
            (item) => item.openable && !tree.children.has(keyOf(item.path)),
          );
          const item = unknown[pick % unknown.length];
          if (item === undefined) {
            return;
          }
          const press = keyAction(items(tree), item.id, "F");
          expect(press).toEqual({ command: { kind: "focus", path: item.path } });
          const shown = afterCommand(tree, { kind: "focus", path: item.path });
          const [first, ...rest] = shown;
          if (first === undefined) {
            throw new Error("a focus shows a tree");
          }
          expect(refocus(tree, first, { kind: "item", id: item.id })).toEqual({
            kind: "waiting",
            root: item.path,
          });
          const focused = shown.at(-1) ?? first;
          expect(follow(first, rest, { kind: "waiting", root: item.path })).toEqual({
            kind: "item",
            id: items(focused)[0]?.id,
          });
          // The origin's crumb goes with the trail.
          const back = afterCommand(focused, { kind: "focus", path: [] });
          expect(follow(focused, back, { kind: "crumb", path: [] })).toEqual({
            kind: "item",
            id: items(back.at(-1) ?? focused)[0]?.id,
          });
        }),
      );
    },
  );

  it('goes from a "show all" to the first move it shows', async () => {
    await fc.assert(
      fc.property(arbitraryCommands, fc.nat(), (commands, pick) => {
        let tree = settle(treeAt(1)).tree;
        for (const { pick: on, kind } of commands) {
          tree = settle(apply(tree, commandOn(tree, on, kind))).tree;
        }
        const mores = items(tree).filter((item) => item.kind === "more");
        const more = mores[pick % mores.length];
        if (more === undefined) {
          return;
        }
        const shown = afterCommand(tree, { kind: "showAll", path: more.parent });
        const place = follow(tree, shown, { kind: "item", id: more.id });
        const parent = tree.children.get(keyOf(more.parent));
        expect(parent?.kind).toBe("ranked");
        if (parent?.kind === "ranked") {
          expect(place).toEqual({
            kind: "item",
            id: moveId([...more.parent, parent.moves[BEST]?.vertex ?? -1]),
          });
        }
      }),
    );
  });
});
