+++
title = "First decisions on the rules"
date = 2026-12-23
tags = ["rules", "decisions", "theory"]
+++

# First decisions on the rules

## Decided by the owner

Written into the rules in the [preamble](../../preamble.md):

- **One orb per turn.**
- **Skipping.** A player who cannot place an orb anywhere is skipped. The game ends when no player
  can place an orb.
- **Chain reactions that never stop** end the game. If the chain reaction enters a loop in which
  every vertex has the same owner, that owner wins; otherwise the game is a draw.
- The usual game's rule (eliminate players without orbs; end as soon as one player owns every
  orb) is to be compared with this one later.

Left open on purpose: **the order of toppling.** The owner will decide after exploring it.

## Consequences (argued informally; to be proved in Lean)

Setting: a connected graph with at least two vertices, so that every vertex has degree at least 1.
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

Point 3 also bears on the order of toppling: the colours after a chain reaction are determined by
which vertices toppled. Whether that set depends on the order is the abelian property, which the
owner wants to explore.

## Assumptions to confirm

- Graphs are connected with at least two vertices. A vertex of degree 0 would be unstable even
  when empty, and topple forever without effect.
