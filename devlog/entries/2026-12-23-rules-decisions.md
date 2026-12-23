+++
title = "First decisions on the rules"
date = 2026-12-23
tags = ["rules", "decisions", "theory"]
items = ["toppling-order", "compare-end-rules", "engine-early-end", "thm-someone-can-place", "thm-turn-bound", "thm-only-mover-moves", "thm-infinite-topples-all", "thm-no-draws", "thm-early-end", "toppling-bound"]
+++

# First decisions on the rules

## Decided by the owner

Written into the rules in the [preamble](../../preamble.md):

- **One orb per turn.**
- **Skipping.** A player who cannot place an orb anywhere is skipped. The game ends when no player
  can place an orb.
- **Chain reactions that never stop** end the game. If the chain reaction enters a loop in which
  every vertex has the same owner, that owner wins; otherwise the game is a draw.
- **Graphs** are connected, with at least two vertices.
- The usual game's rule (eliminate players without orbs; end as soon as one player owns every
  orb) is to be compared with this one later.

Left open on purpose: **the order of toppling** ([item](../plan.md#toppling-order)). The owner
will decide after exploring it.

Not a rule, but part of the theory and the implementation: **ending early.** Once the outcome is
determined, for instance when every vertex has the same owner, the implementation may end the
game, so that players are spared the tail of a decided game. Each such shortcut must come with a
theorem that it does not change the outcome (see 6 to 8 below). The statements below are not
rules either: they are to be proved.

## Consequences (argued informally; to be proved in Lean)

Setting: a connected graph with at least two vertices (as the rules require), so that every
vertex has degree at least 1.
Write $n = |V|$, $m = |E|$, and $N$ for the total number of orbs on the board. Placing adds one orb
and toppling moves orbs without creating or destroying any, so after $t$ turns, $N = t$.

1. **Someone can always place.** If a vertex is empty, every player can place there. Otherwise
   every vertex has an owner, who can place on it. So "no player can place" never happens, and
   the game ends only through a chain reaction that never stops.
2. **That happens within $2m - n + 1$ turns.** A stable board has at most $\deg v - 1$ orbs on each
   vertex $v$, so $N \le \sum_v (\deg v - 1) = 2m - n$. Once a placement makes $N = 2m - n + 1$,
   no stable board is reachable and the chain reaction cannot stop.
3. **Only the mover's orbs move.** Suppose red moves, on a stable board. Red places on an empty or
   red vertex, which is then red. A vertex becomes unstable only by receiving orbs, and by
   induction every orb that moves during red's chain reaction is red, so every vertex that
   receives one becomes red. Hence every vertex that topples is red.
4. **A chain reaction that never stops topples every vertex infinitely often.** Suppose vertex $v$
   topples only finitely often. After its last toppling, $v$ only receives orbs, and it can hold
   at most $N$, so each neighbour of $v$ topples only finitely often too. By connectedness, every
   vertex topples finitely often, so the chain reaction is finite. (This is a standard lemma of
   chip-firing, due to Björner, Lovász and Shor, 1991, recalled from memory; the argument above
   is self-contained. It needs no fairness assumption on the order, because $N$ is fixed.)
5. **So there are no draws.** By 3 and 4, in a chain reaction by red that never stops, every
   vertex receives a red orb, after which every vertex is red, and stays red. The game is a win
   for the mover. Since the winner then owns every orb, it agrees with the "most orbs" rule.

Together: **every game ends in a win, for the player whose move starts a chain reaction that never
stops, within $2m - n + 1$ turns.**

### Ending early when every vertex has one owner

6. **It does not change the outcome.** Suppose every vertex is red, possibly mid-reaction. Only red
   vertices can topple, so every vertex stays red. Afterwards no vertex is empty and none belongs
   to another player, so every other player is skipped for the rest of the game. Red keeps
   placing, and by 2 and 5 the game ends in a win for red.
7. **On a stable board it is the same as "at most one player can place"**: an empty vertex lets
   everyone place, so at most one player can place exactly when every vertex has one owner.
8. **It makes every chain reaction finite.** By 3 to 5, a chain reaction that would never stop
   reaches a board where every vertex is the mover's after finitely many topplings, and the game
   ends there. So the engine can run a chain reaction until the board is stable or has one owner,
   and never needs to detect a loop. (A bound on the number of topplings is still to be found.)

Point 3 also bears on the order of toppling: the colours after a chain reaction are determined by
which vertices toppled. Whether that set depends on the order is the abelian property, which the
owner wants to explore.
