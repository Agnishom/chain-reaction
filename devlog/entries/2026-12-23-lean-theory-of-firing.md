+++
title = "The Lean theory of firing, moves and owners"
date = 2026-12-23
tags = ["theory", "lean"]
items = ["lean-graphs", "lean-rules", "thm-only-mover-moves", "thm-infinite-fires-all", "thm-turn-bound", "thm-order-independence", "thm-endless-test", "thm-waves", "counterexamples-rules", "thm-early-end", "firing-order"]
+++

# The Lean theory of firing, moves and owners

The findings of [the previous entry](2026-12-23-endless-rule-and-hotseat-decisions.md) are now
theorems in `theory/` (about 2,600 lines; no `sorry`, no `native_decide`; the main theorems use
only the axioms `propext`, `Classical.choice` and `Quot.sound`). Written by a workflow of agents
(a foundation, four files in parallel, then owners and counterexamples), reviewed for
faithfulness to the rules and for hygiene; all 19 review findings were fixed.

## Definitions

- `Graph.lean`: graphs are Mathlib's `SimpleGraph`; thresholds are degrees; the grid is
  `pathGraph m □ pathGraph n`, with its adjacency, degrees and connectivity characterised.
- `Firing.lean`: configurations `V → ℕ`; firing; legal firing sequences in any order;
  `Stabilizes` (a legal sequence that ends stable) and `Diverges` (an infinite legal sequence).
  The key lemma is the odometer formula: after a legal sequence, the chips on `u` are
  `c u + Σ_{w ~ u} #w − deg u · #u`, where `#w` counts the firings of `w`.
- `Owners.lean`: boards (chips and owners), adding a chip, firing with captures (a vertex that
  fires down to no chips becomes empty), moves. `Game.lean`: games as sequences of moves.

## Theorems

- **The order of firing does not matter** (`Abelian.lean`). Least action: a stabilization fires
  each vertex at least as often as any legal sequence. Hence any two stabilizations are
  permutations of each other with the same result, and a configuration either diverges or
  stabilizes, never both (Björner, Lovász and Shor, 1991). With owners: two stabilizations of a
  move give the same board (`Board.play_eq_of_isMove`).
- **Only the mover's chips move,** with a closed form for the owners after a move: a vertex the
  move reaches is the mover's or empty; others keep their owner.
- **The engine's test is exact** (`Divergence.lean`): a finite stabilization leaves a vertex
  unfired; on a connected graph an endless one fires every vertex infinitely often; so a
  stabilization diverges exactly when some legal sequence fires every vertex. In a diverging
  move, from some point on every chip is the mover's.
- **Waves** (`Waves.lean`) are a legal order, and on a connected graph they reach a stable
  configuration or fire every vertex within finitely many waves.
- **Turn bound** (`TurnBound.lean`, `Game.lean`): a stable configuration has at most 2m − n
  chips; after 2m − n moves every move diverges, whoever makes it and wherever.
- **Counterexamples** (`Counterexamples.lean`): on the 1×2 grid, the first move never stabilizes
  and a vertex is always empty; on the 3×3 grid, every vertex becomes A's and B still wins, which
  refutes the early end outright.

## Open

[Some player can always place](../plan.md#thm-someone-can-place) (and with it
[no draws](../plan.md#thm-no-draws)) is the remaining theorem from the first decisions.
[Testing the theory against the engine](../plan.md#theory-vs-engine) waits for the engine.
