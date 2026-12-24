import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import {
  BEST,
  type Path,
  type Tree,
  answered,
  apply,
  asked,
  fromRanking,
  keyOf,
  lined,
  moveAt,
  openable,
  reroot,
  revisit,
  shown,
  suggested,
  tieKey,
  treeAt,
  wanted,
} from "./analysis-tree";
import {
  arbitraryCommands,
  boardAt,
  commandOn,
  drawn,
  played,
  ranking,
  settle,
} from "./analysis-tree.test-support";
import type { Ranking, TreePosition } from "./engine";

describe("the analysis tree", () => {
  it("asks for nothing before the study's first step, and never for the origin", () => {
    const tree = apply(treeAt(1), { kind: "expand", path: [0] });
    expect(wanted(tree)).toBeUndefined();
    const ranked = answered(tree, 1, [], ranking([]));
    expect(wanted({ ...ranked, steps: 1 })).not.toEqual([]);
  });

  it(
    "asks for exactly the drawn nodes that are expanded and open, each once per step, whatever " +
      "the player does; a collapse or a run closed asks nothing",
    async () => {
      await fc.assert(
        fc.property(arbitraryCommands, (commands) => {
          let { tree } = settle(treeAt(1));
          const ever = new Set(tree.children.keys());
          for (const { pick, kind } of commands) {
            const command = commandOn(tree, pick, kind);
            const settled = settle(apply(tree, command));
            tree = settled.tree;
            for (const path of settled.asked) {
              expect(drawn(tree, path)).toBe(true);
              expect(tree.expanded.has(keyOf(path))).toBe(true);
              expect(openable(tree, path)).toBe(true);
              expect(ever.has(keyOf(path))).toBe(false);
              ever.add(keyOf(path));
            }
            if (kind === "collapse" || kind === "closeTie") {
              expect(settled.asked).toEqual([]);
            }
            expect(wanted(tree)).toBeUndefined();
          }
        }),
      );
    },
  );

  it(
    "shows an expanded node's best few entries, a run of equal moves as one, and any other " +
      "node its first move",
    async () => {
      await fc.assert(
        fc.property(arbitraryCommands, (commands) => {
          const tree = played(commands);
          for (const [key, children] of tree.children) {
            if (children.kind !== "ranked") {
              continue;
            }
            const path = key === "" ? [] : key.split(" ").map(Number);
            const view = shown(tree, path, children);
            if (!tree.expanded.has(key)) {
              expect(view.mode).toBe("line");
              expect(view.entries).toEqual(
                children.moves[0] === undefined ? [] : [{ kind: "move", move: children.moves[0] }],
              );
              continue;
            }
            // The entries, and those hidden, are the runs of equal moves, in order.
            const flat = view.entries.flatMap((entry) =>
              entry.kind === "move" ? [entry.move] : entry.moves,
            );
            expect(flat).toEqual(children.moves.slice(0, flat.length));
            for (const entry of view.entries) {
              if (entry.kind === "tie") {
                expect(entry.moves.length).toBeGreaterThan(1);
                expect(entry.moves.every((move) => move.tie === entry.tie)).toBe(true);
              }
            }
            expect(view.entries.length).toBeLessThanOrEqual(tree.all.has(key) ? Infinity : BEST);
            const runs = new Set(children.moves.map((move) => move.tie)).size;
            expect(view.entries.length + view.hidden).toBe(runs);
            expect(view.hidden === 0 || !tree.all.has(key)).toBe(true);
          }
        }),
      );
    },
  );

  it("ignores answers about another position", async () => {
    await fc.assert(
      fc.property(arbitraryCommands, (commands) => {
        const tree = played(commands);
        const next = treeAt(2);
        expect(answered(next, 1, [], ranking([]))).toBe(next);
        expect(answered(tree, 2, [0], ranking([0]))).toBe(tree);
        expect(lined(tree, 2, [0], ranking([0]))).toBe(tree);
      }),
    );
  });

  it(
    "shares what did not change: the same answer again keeps every move's object, and a " +
      "changed move gets a new one alone",
    () => {
      const tree = settle(treeAt(1)).tree;
      const again = answered(tree, 1, [], ranking([]));
      const before = tree.children.get(keyOf([]));
      const after = again.children.get(keyOf([]));
      expect(before?.kind === "ranked" && after?.kind === "ranked").toBe(true);
      if (before?.kind !== "ranked" || after?.kind !== "ranked") {
        return;
      }
      expect(after.moves).toBe(before.moves);
      const [first, ...rest] = after.moves;
      if (first === undefined) {
        return;
      }
      const changed = answered(again, 1, [], {
        ...after,
        moves: [
          { ...first, score: { kind: "estimate", value: -5 } },
          ...rest.map((m) => ({ ...m })),
        ],
      }).children.get(keyOf([]));
      expect(changed?.kind).toBe("ranked");
      if (changed?.kind === "ranked") {
        expect(changed.moves[0]).not.toBe(first);
        changed.moves.slice(1).forEach((move, index) => {
          expect(move).toBe(rest[index]);
        });
      }
    },
  );
});

describe("re-rooting the tree after a move on the board", () => {
  it(
    "keeps exactly what is known below the node played, from it, as coming from an earlier " +
      "study, with what was opened there; and starts its steps again",
    async () => {
      await fc.assert(
        fc.property(arbitraryCommands, fc.nat(), fc.nat(), (commands, a, b) => {
          const tree = played(commands);
          // Two moves played: one of the origin's, and one of its known replies, if any.
          const origin = tree.children.get(keyOf([]));
          const first =
            origin?.kind === "ranked" ? origin.moves[a % origin.moves.length] : undefined;
          if (first === undefined) {
            return;
          }
          const replies = tree.children.get(keyOf([first.vertex]));
          const second =
            replies?.kind === "ranked" ? replies.moves[b % replies.moves.length] : undefined;
          const moves = second === undefined ? [first.vertex] : [first.vertex, second.vertex];
          const next = reroot(tree, moves, 7);
          expect(next.position).toBe(7);
          expect(next.steps).toBe(0);
          expect(next.pending.size).toBe(0);
          expect(next.expanded.has(keyOf([]))).toBe(true);
          for (const [key, children] of tree.children) {
            const path = key === "" ? [] : key.split(" ").map(Number);
            const below = moves.every((vertex, index) => path[index] === vertex);
            const kept = next.children.get(keyOf(path.slice(moves.length)));
            if (below && children.kind === "ranked") {
              expect(kept).toEqual({ ...children, source: { kind: "earlier" } });
              expect(next.expanded.has(keyOf(path.slice(moves.length)))).toBe(
                tree.expanded.has(key) || path.length === moves.length,
              );
            }
          }
          for (const key of next.children.keys()) {
            const path = key === "" ? [] : key.split(" ").map(Number);
            const before = tree.children.get(keyOf([...moves, ...path]));
            expect(before !== undefined || key === "").toBe(true);
          }
          if (!tree.children.has(keyOf(moves))) {
            expect(next.children.get(keyOf([]))).toEqual({ kind: "waiting" });
          }
          // Nothing is asked before the new study's first step; then the nodes expanded are.
          expect(wanted(next)).toBeUndefined();
          const studied = settle(answered(next, 7, [], ranking(moves)));
          for (const path of studied.asked) {
            expect(next.expanded.has(keyOf(path))).toBe(true);
          }
          // The study of the position left is stale.
          expect(answered(next, tree.position, [], ranking([]))).toBe(next);
        }),
      );
    },
  );

  it(
    "revisits a tree kept when moves are taken back: all it knew, as coming from an earlier " +
      "study, with what was opened there and the focus back on the origin; steps from 0",
    async () => {
      await fc.assert(
        fc.property(arbitraryCommands, (commands) => {
          const tree = played(commands);
          const back = revisit(tree, 9);
          expect(back.position).toBe(9);
          expect(back.steps).toBe(0);
          expect(back.pending.size).toBe(0);
          expect(back.tried.size).toBe(0);
          expect(back.focus).toEqual([]);
          expect(back.expanded).toEqual(tree.expanded);
          expect(back.all).toEqual(tree.all);
          expect(back.ties).toEqual(tree.ties);
          expect(back.wants).toEqual(tree.wants);
          for (const [key, children] of tree.children) {
            if (children.kind === "ranked") {
              const kept = back.children.get(key);
              expect(kept).toEqual({ ...children, source: { kind: "earlier" } });
              // The moves keep their objects, so that the panel draws nothing again.
              expect(kept?.kind === "ranked" ? kept.moves : undefined).toBe(children.moves);
            }
          }
          for (const [key, children] of back.children) {
            expect(children.kind === "ranked" || (key === "" && children.kind === "waiting")).toBe(
              true,
            );
          }
          expect(wanted(back)).toBeUndefined();
          expect(answered(back, tree.position, [], ranking([]))).toBe(back);
        }),
      );
    },
  );

  it("keeps the runs opened and the focus below the node played", () => {
    const opened = settle(apply(settle(treeAt(1)).tree, { kind: "expand", path: [0] })).tree;
    const tree = apply(apply(opened, { kind: "openTie", path: [0, 1], tie: 2 }), {
      kind: "focus",
      path: [0, 1],
    });
    expect(tree.focus).toEqual([0, 1]);
    const next = reroot(tree, [0], 2);
    expect(next.ties.has(tieKey([1], 2))).toBe(true);
    expect(next.focus).toEqual([1]);
    expect(reroot(tree, [1], 3).focus).toEqual([]);
    expect(reroot(tree, [1], 3).ties.size).toBe(0);
  });
});

/** A position of a made-up study: someone is to move at every node, by the parity of its depth. */
function positionAt(path: Path): TreePosition {
  return {
    path: [...path],
    board: boardAt(path),
    next: { kind: "toMove", player: path.length % 2 },
    effect: { explosions: 0, captured: 0, settling: { kind: "stable" } },
  };
}

/** A made-up ranking of three moves, in two runs, each with a line of `length` moves. */
function lineRanking(path: Path, length: number): Ranking {
  const move = (vertex: number, value: number) => ({
    vertex,
    score: { kind: "estimate", value } as const,
    line: Array.from({ length }, (_, index) => (vertex + index + 1) % 3),
    spread: { kind: "unmeasured" } as const,
  });
  return {
    mover: path.length % 2,
    ties: [
      { score: { kind: "estimate", value: 2 }, moves: [move(0, 2), move(1, 2)] },
      { score: { kind: "estimate", value: 1 }, moves: [move(2, 1)] },
    ],
  };
}

/** `tree` once the study's `ranking` of the node at `path`, at `steps` steps, is known. */
function learnt(tree: Tree, path: Path, ranking: Ranking, steps: number): Tree {
  const { node, lines } = fromRanking(path, ranking, steps, positionAt);
  return lines.reduce(
    (grown, line) => lined(grown, tree.position, line.path, line.children),
    answered(tree, tree.position, path, node),
  );
}

describe("the analysis tree's lines and steps", () => {
  it(
    "gives each node along a move's line the move expected there, keeps it shown while the " +
      "node's every move is asked for once the player expands it, and lets a ranking replace it",
    () => {
      let tree = learnt(treeAt(1), [], lineRanking([], 4), 1);
      expect(tree.steps).toBe(1);
      const root = tree.children.get(keyOf([]));
      expect(root?.kind === "ranked" ? root.moves.map((m) => [m.vertex, m.tie]) : []).toEqual([
        [0, 0],
        [1, 0],
        [2, 1],
      ]);
      // Along the line of the first move: one child each, with the move's score.
      const along = [[0], [0, 1], [0, 1, 2]];
      along.forEach((path, index) => {
        const children = tree.children.get(keyOf(path));
        expect(children).toMatchObject({ kind: "ranked", source: { kind: "line" } });
        expect(children?.kind === "ranked" ? children.moves.map((m) => m.vertex) : []).toEqual([
          (index + 1) % 3,
        ]);
        expect(children?.kind === "ranked" ? children.moves[0]?.score : undefined).toEqual({
          kind: "estimate",
          value: 2,
        });
        // The line is drawn: each node shows the move expected after it.
        expect(drawn(tree, [...path, (index + 1) % 3])).toBe(true);
      });
      // Nothing is expanded but the origin, whose moves the study ranks: nothing is asked.
      expect(wanted(tree)).toBeUndefined();
      // Expanding a node of a line asks for its every move; the line's move stays shown.
      tree = apply(tree, { kind: "expand", path: [0, 1] });
      expect(wanted(tree)).toEqual([0, 1]);
      tree = asked(tree, [0, 1]);
      expect(wanted(tree)).toBeUndefined();
      expect(tree.children.get(keyOf([0, 1]))).toMatchObject({ source: { kind: "line" } });
      tree = learnt(tree, [0, 1], lineRanking([0, 1], 1), 1);
      expect(tree.children.get(keyOf([0, 1]))).toMatchObject({
        source: { kind: "ranking", steps: 1 },
      });
      expect(tree.pending.size).toBe(0);
      // Its own lines come from nearer than the origin's, which they replace.
      expect(tree.children.get(keyOf([0, 1, 2]))).toMatchObject({
        moves: [{ vertex: 0 }],
        source: { kind: "line", from: keyOf([0, 1]) },
      });
      expect(tree.children.get(keyOf([0, 1, 0]))).toMatchObject({ moves: [{ vertex: 1 }] });
      expect(wanted(tree)).toBeUndefined();
      // A new step of the origin leaves them, and gives the nodes beyond them its own.
      tree = learnt(tree, [], lineRanking([], 4), 1);
      expect(tree.children.get(keyOf([0, 1, 2]))).toMatchObject({
        source: { kind: "line", from: keyOf([0, 1]) },
      });
      expect(tree.children.get(keyOf([0, 1, 2, 0]))).toMatchObject({
        moves: [{ vertex: 1 }],
        source: { kind: "line", from: keyOf([]) },
      });
    },
  );

  it("asks again for the nodes ranked at a shallower step once the study goes deeper", () => {
    let tree = learnt(treeAt(1), [], lineRanking([], 3), 1);
    tree = apply(tree, { kind: "expand", path: [0, 1] });
    tree = learnt(asked(tree, [0, 1]), [0, 1], lineRanking([0, 1], 1), 1);
    expect(wanted(tree)).toBeUndefined();
    // A deeper step of the origin, with the same lines: the node stays shown, and is asked again.
    const known = tree.children.get(keyOf([0, 1]));
    tree = learnt(tree, [], lineRanking([], 3), 2);
    expect(tree.steps).toBe(2);
    expect(tree.children.get(keyOf([0, 1]))).toBe(known);
    expect(wanted(tree)).toEqual([0, 1]);
    tree = learnt(asked(tree, [0, 1]), [0, 1], lineRanking([0, 1], 1), 2);
    expect(wanted(tree)).toBeUndefined();
  });

  it(
    "asks a node once per step, even when its answer is shallower than the study, so that the " +
      "nodes after it are asked too",
    () => {
      let tree = learnt(treeAt(1), [], lineRanking([], 3), 1);
      tree = learnt(tree, [], lineRanking([], 3), 2);
      tree = apply(apply(tree, { kind: "expand", path: [0, 1] }), {
        kind: "expand",
        path: [2, 0],
      });
      expect(wanted(tree)).toEqual([0, 1]);
      // The worker had time for one step only: the answer is shallower than the study.
      tree = learnt(asked(tree, [0, 1]), [0, 1], lineRanking([0, 1], 1), 1);
      expect(tree.children.get(keyOf([0, 1]))).toMatchObject({
        source: { kind: "ranking", steps: 1 },
      });
      // It is not asked again at this step: the next node is.
      expect(wanted(tree)).toEqual([2, 0]);
      tree = learnt(asked(tree, [2, 0]), [2, 0], lineRanking([2, 0], 1), 1);
      expect(wanted(tree)).toBeUndefined();
      // Once the study goes deeper, both are asked again, once each.
      tree = learnt(tree, [], lineRanking([], 3), 3);
      expect(wanted(tree)).toEqual([0, 1]);
      tree = learnt(asked(tree, [0, 1]), [0, 1], lineRanking([0, 1], 1), 1);
      expect(wanted(tree)).toEqual([2, 0]);
    },
  );

  it(
    "drops the ranking of a node no longer expanded once the study goes deeper, so that the " +
      "origin's new line shows through it",
    () => {
      let tree = learnt(treeAt(1), [], lineRanking([], 3), 1);
      tree = apply(tree, { kind: "expand", path: [0, 1] });
      tree = learnt(asked(tree, [0, 1]), [0, 1], lineRanking([0, 1], 1), 1);
      tree = apply(tree, { kind: "collapse", path: [0, 1] });
      // At the same step, the collapsed node keeps its ranking, which agrees with the line.
      tree = learnt(tree, [], lineRanking([], 3), 1);
      expect(tree.children.get(keyOf([0, 1]))).toMatchObject({ source: { kind: "ranking" } });
      // A deeper step drops it, and its own lines: the origin's line gives it its move.
      tree = learnt(tree, [], lineRanking([], 3), 2);
      expect(tree.children.get(keyOf([0, 1]))).toMatchObject({
        moves: [{ vertex: 2 }],
        source: { kind: "line", from: "" },
      });
      expect(
        [...tree.children.values()].some(
          (known) =>
            known.kind === "ranked" &&
            known.source.kind === "line" &&
            known.source.from === keyOf([0, 1]),
        ),
      ).toBe(false);
      // A node still expanded keeps its ranking shown until it is asked again.
      tree = apply(tree, { kind: "expand", path: [0, 1] });
      tree = learnt(asked(tree, [0, 1]), [0, 1], lineRanking([0, 1], 1), 2);
      tree = learnt(tree, [], lineRanking([], 3), 3);
      expect(tree.children.get(keyOf([0, 1]))).toMatchObject({
        source: { kind: "ranking", steps: 2 },
      });
      expect(wanted(tree)).toEqual([0, 1]);
    },
  );

  it("counts the decided scores kept after a move on the board from the new origin", () => {
    const won = { kind: "won", moves: 5 } as const;
    const lost = { kind: "lost", moves: 4 } as const;
    const decided: Ranking = {
      mover: 1,
      ties: [
        {
          score: won,
          moves: [
            {
              vertex: 2,
              score: won,
              line: [],
              spread: { kind: "measured", worst: lost, best: won },
            },
          ],
        },
      ],
    };
    let tree = learnt(treeAt(1), [], lineRanking([], 3), 1);
    tree = apply(tree, { kind: "expand", path: [0, 1] });
    tree = learnt(asked(tree, [0, 1]), [0, 1], decided, 1);
    const next = reroot(tree, [0, 1], 2);
    expect(next.children.get(keyOf([]))).toMatchObject({
      source: { kind: "earlier" },
      moves: [
        {
          vertex: 2,
          score: { kind: "won", moves: 3 },
          spread: {
            kind: "measured",
            worst: { kind: "lost", moves: 2 },
            best: { kind: "won", moves: 3 },
          },
        },
      ],
    });
  });

  it("lets a line replace what an earlier study knew, and a ranking replace a line", () => {
    const tree = reroot(learnt(treeAt(1), [], lineRanking([], 4), 1), [0], 2);
    expect(tree.children.get(keyOf([]))).toMatchObject({ source: { kind: "earlier" } });
    const next = learnt(tree, [], lineRanking([0], 3), 1);
    expect(next.children.get(keyOf([1]))).toMatchObject({ source: { kind: "line", from: "" } });
    expect(moveAt(next, [0])?.vertex).toBe(0);
  });
});

describe("the moves suggested on the board", () => {
  it(
    "are whole runs of equal moves, the best first, ranked 1, 2, … with no gap, no more than " +
      "the most allowed, and stop at the first run that does not fit; a best run too long is " +
      "suggested whole and unranked, and nothing when every move is as good",
    async () => {
      await fc.assert(
        fc.property(
          fc.array(fc.integer({ min: 0, max: 30 }), { maxLength: 40 }),
          fc.integer({ min: 0, max: 8 }),
          (seeds, most) => {
            const children = ranking(seeds);
            if (children.kind !== "ranked") {
              return;
            }
            const { moves } = children;
            const shown = suggested(moves, most);
            const runs = [...new Set(moves.map((move) => move.tie))];
            const best = moves.filter((move) => move.tie === runs[0]);
            if (runs.length <= 1) {
              expect(shown).toEqual([]);
              return;
            }
            if (best.length > most) {
              expect(shown).toEqual(best.map((move) => ({ vertex: move.vertex, rank: undefined })));
              return;
            }
            expect(shown.length).toBeLessThanOrEqual(most);
            const ranks = [...new Set(shown.map((suggestion) => suggestion.rank))];
            expect(ranks).toEqual(ranks.map((_, index) => index + 1));
            // Each run shown is whole, and the runs shown are the first ones.
            ranks.forEach((rank, index) => {
              const run = moves.filter((move) => move.tie === runs[index]);
              expect(
                shown.filter((suggestion) => suggestion.rank === rank).map((s) => s.vertex),
              ).toEqual(run.map((move) => move.vertex));
            });
            // The next run, if any, would not have fitted.
            const next = runs[ranks.length];
            if (next !== undefined) {
              const after = moves.filter((move) => move.tie === next).length;
              expect(shown.length + after).toBeGreaterThan(most);
            }
          },
        ),
      );
    },
  );
});
