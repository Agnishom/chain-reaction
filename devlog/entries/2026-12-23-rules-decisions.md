+++
title = "First decisions on the rules"
date = 2026-12-23
tags = ["rules", "decisions", "theory"]
items = ["firing-order", "compare-end-rules", "engine-early-end", "thm-someone-can-place", "thm-turn-bound", "thm-only-mover-moves", "thm-infinite-fires-all", "thm-no-draws", "thm-early-end", "firing-bound"]
+++

# First decisions on the rules

## Decided by the owner

Written into the rules in the [preamble](../../preamble.md):

- **One chip per turn.**
- **Skipping.** A player who cannot place a chip anywhere is skipped. The game ends when no player
  can place a chip.
- **Stabilizations that never end** end the game. If the stabilization enters a loop in which
  every vertex has the same owner, that owner wins; otherwise the game is a draw.
- **Graphs** are connected, with at least two vertices.
- The usual game's rule (eliminate players without chips; end as soon as one player owns every
  chip) is to be compared with this one later.

Left open on purpose: **the order of firing** ([item](../plan.md#firing-order)). The owner
will decide after exploring it.

Not a rule, but part of the theory and the implementation: **ending early.** Once the outcome is
determined, for instance when every vertex has the same owner, the implementation may end the
game, so that players are spared the tail of a decided game. Each such shortcut must come with a
theorem that it does not change the outcome (see 6 to 8 below). The statements below are not
rules either: they are to be proved.

## Consequences (argued informally; to be proved in Lean)

Setting: a connected graph with at least two vertices (as the rules require), so that every
vertex has degree at least 1.
Write $n = |V|$, $m = |E|$, and $N$ for the total number of chips on the board. Placing adds one chip
and firing moves chips without creating or destroying any, so after $t$ turns, $N = t$.

1. **Someone can always place.** If a vertex is empty, every player can place there. Otherwise
   every vertex has an owner, who can place on it. So "no player can place" never happens, and
   the game ends only through a stabilization that never ends.
2. **That happens within $2m - n + 1$ turns.** A stable board has at most $\deg v - 1$ chips on each
   vertex $v$, so $N \le \sum_v (\deg v - 1) = 2m - n$. Once a placement makes $N = 2m - n + 1$,
   no stable board is reachable and the stabilization cannot end.
3. **Only the mover's chips move.** Suppose red moves, on a stable board. Red places on an empty or
   red vertex, which is then red. A vertex becomes unstable only by receiving chips, and by
   induction every chip that moves during red's stabilization is red, so every vertex that
   receives one becomes red. Hence every vertex that fires is red.
4. **A stabilization that never ends fires every vertex infinitely often.** Suppose vertex $v$
   fires only finitely often. After its last firing, $v$ only receives chips, and it can hold
   at most $N$, so each neighbour of $v$ fires only finitely often too. By connectedness, every
   vertex fires finitely often, so the stabilization is finite. (This is a standard lemma of
   chip-firing, due to Björner, Lovász and Shor, 1991, recalled from memory; the argument above
   is self-contained. It needs no fairness assumption on the order, because $N$ is fixed.)
5. **So there are no draws.** By 3 and 4, in a stabilization by red that never ends, every
   vertex receives a red chip, after which every vertex is red, and stays red. The game is a win
   for the mover. Since the winner then owns every chip, it agrees with the "most chips" rule.

Together: **every game ends in a win, for the player whose move starts a stabilization that never
stops, within $2m - n + 1$ turns.**

### Ending early when every vertex has one owner

6. **It does not change the outcome.** Suppose every vertex is red, possibly mid-reaction. Only red
   vertices can fire, so every vertex stays red. Afterwards no vertex is empty and none belongs
   to another player, so every other player is skipped for the rest of the game. Red keeps
   placing, and by 2 and 5 the game ends in a win for red.
7. **On a stable board it is the same as "at most one player can place"**: an empty vertex lets
   everyone place, so at most one player can place exactly when every vertex has one owner.
8. **It makes every stabilization finite.** By 3 to 5, a stabilization that would never end
   reaches a board where every vertex is the mover's after finitely many firings, and the game
   ends there. So the engine can run a stabilization until the board is stable or has one owner,
   and never needs to detect a loop. (A bound on the number of firings is still to be found.)

Point 3 also bears on the order of firing: the colours after a stabilization are determined by
which vertices fired. Whether that set depends on the order is the abelian property, which the
owner wants to explore.
