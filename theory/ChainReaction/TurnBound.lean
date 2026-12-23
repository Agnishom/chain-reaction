module

public import ChainReaction.Firing
public import Mathlib.Combinatorics.SimpleGraph.DegreeSum

/-!
# The turn bound

A stable configuration has fewer chips than its threshold at every vertex, so it holds at most
`G.degree v - 1` chips at `v`, and at most `∑ v, (G.degree v - 1)` chips in all
(`total_le_of_stable`). By the handshake lemma, `∑ v, G.degree v = 2m`, where `m` is the number
of edges; with `n` the number of vertices, a stable configuration `c` satisfies

  `c.total + n ≤ 2m`

(`total_add_card_le_of_stable`, with no hypothesis on the graph). When no vertex is isolated, as
on a connected graph with two or more vertices, this says that `c` holds at most `2m - n` chips.

Legal firing conserves the total number of chips (`total_fireAll`), so a configuration with more
than `2m - n` chips cannot be stabilized (`not_stabilizes_of_lt_total`), and its stabilization
diverges (`diverges_of_lt_total`, by `diverges_of_forall_not_stabilizes`).

In Chain Reaction each move adds one chip, so after `t` moves from the empty board there are `t`
chips: no game has more than `2m - n` moves whose stabilization ends, and a move made after
`2m - n` moves diverges. These statements about moves are in `ChainReaction.Game`.

The bound is attained: on the 3 × 3 grid, one chip fewer than the threshold at every cell is a
stable configuration of exactly `2m - n = 15` chips. It is not a characterisation: stabilization
may diverge with fewer chips (an example on the 2 × 2 grid at the bound is at the end, and one on
the 3 × 3 grid below it, a move from a stable board, is in `ChainReaction.Divergence`).
-/

@[expose] public section

namespace ChainReaction

open Finset SimpleGraph

variable {V : Type*} [Fintype V] {G : SimpleGraph V} [DecidableRel G.Adj]

/-! ## Stable configurations hold at most `2m - n` chips -/

variable (G) in
/-- One chip fewer than the threshold at every vertex: the largest stable configuration. -/
def maxStable : Configuration V := fun v => G.degree v - 1

/-- `maxStable G` holds one chip fewer than the threshold at `v`. -/
@[simp, grind =] theorem maxStable_apply (v : V) : maxStable G v = G.degree v - 1 := rfl

/-- In a stable configuration, each vertex holds at most its threshold minus one. -/
theorem Stable.le_maxStable {c : Configuration V} (h : Stable G c) : c ≤ maxStable G :=
  fun v => by have := h v; simp only [maxStable_apply]; omega

/-- `maxStable G` is stable iff no vertex is isolated: a vertex of threshold zero is unstable in
every configuration. -/
theorem stable_maxStable_iff : Stable G (maxStable G) ↔ ∀ v, 0 < G.degree v :=
  forall_congr' fun v => by simp only [maxStable_apply]; omega

/-- **A stable configuration holds at most `∑ v, (G.degree v - 1)` chips.** -/
theorem total_le_of_stable {c : Configuration V} (h : Stable G c) :
    c.total ≤ ∑ v, (G.degree v - 1) :=
  sum_le_sum fun v _ => h.le_maxStable v

/-- **A stable configuration holds at most `2m - n` chips**, stated without subtraction: its
chips and its vertices number at most twice its edges. -/
theorem total_add_card_le_of_stable [DecidableEq V] {c : Configuration V} (h : Stable G c) :
    c.total + Fintype.card V ≤ 2 * #G.edgeFinset := by
  rw [← sum_degrees_eq_twice_card_edges, Configuration.total, Fintype.card_eq_sum_ones,
    ← sum_add_distrib]
  exact sum_le_sum fun v _ => h v

/-! ## Beyond the bound, stabilization diverges -/

variable [DecidableEq V]

/-- **A configuration with more than `2m - n` chips cannot be stabilized**: legal firing
conserves the number of chips, and no stable configuration holds that many. -/
theorem not_stabilizes_of_lt_total {c : Configuration V}
    (hc : 2 * #G.edgeFinset < c.total + Fintype.card V) (vs : List V) :
    ¬ Stabilizes G c vs := fun ⟨hl, hs⟩ => by
  have := total_add_card_le_of_stable hs
  rw [total_fireAll hl] at this
  omega

/-- **The turn bound.** Stabilization of a configuration with more than `2m - n` chips
diverges. -/
theorem diverges_of_lt_total {c : Configuration V}
    (hc : 2 * #G.edgeFinset < c.total + Fintype.card V) : Diverges G c :=
  diverges_of_forall_not_stabilizes (not_stabilizes_of_lt_total hc)

end ChainReaction

/-! ## Examples -/

namespace ChainReaction

open SimpleGraph

/-! ### The 3 × 3 grid

Twelve edges and nine cells: `2m - n = 15`. One chip fewer than the threshold everywhere (one in
each corner, two on each side, three in the centre) is stable and attains the bound. -/

example : (grid 3 3).edgeFinset.card = 12 := by decide
example : Stable (grid 3 3) (maxStable (grid 3 3)) := by decide
example : (maxStable (grid 3 3)).total = 15 := by decide
example : (maxStable (grid 3 3)).total + Fintype.card (Fin 3 × Fin 3) =
    2 * (grid 3 3).edgeFinset.card := by decide
-- One more chip, anywhere, and stabilization diverges.
example : ∀ x, Diverges (grid 3 3) (maxStable (grid 3 3) + Pi.single x 1) :=
  fun x => diverges_of_lt_total (by revert x; decide)

/-! ### The complete graph on two vertices

One edge and two vertices: `2m - n = 0`. Only the empty configuration is stable, and a single
chip diverges (compare the example in `ChainReaction.Firing`). -/

example : Stable K₂ (maxStable K₂) ∧ maxStable K₂ = 0 := by decide
example : (maxStable K₂).total + Fintype.card (Fin 2) = 2 * K₂.edgeFinset.card := by decide
example : Diverges K₂ ![1, 0] := diverges_of_lt_total (by decide)

/-! ### An isolated vertex

A vertex with no neighbours has threshold zero, so it is unstable in every configuration, and
`maxStable` is not stable (`stable_maxStable_iff`). The rules exclude such boards. -/

example : ¬ Stable (⊥ : SimpleGraph (Fin 1)) (maxStable ⊥) := by decide

/-! ### At the bound, stabilization may still diverge

The 2 × 2 grid is a 4-cycle: four edges and four cells, `2m - n = 4`, threshold two everywhere.
Two chips on each of two opposite corners do not exceed the bound, yet they pass around the
cycle forever. (On the 4-cycle, `m = 2m - n`; an example strictly below the bound, on the 3 × 3
grid, is in `ChainReaction.Divergence`.) -/

example : Configuration.total (fun x : Fin 2 × Fin 2 => if x.1 = x.2 then 2 else 0) +
    Fintype.card (Fin 2 × Fin 2) = 2 * (grid 2 2).edgeFinset.card := by decide
example : Diverges (grid 2 2) (fun x => if x.1 = x.2 then 2 else 0) :=
  diverges_of_fireAll_eq (vs := [(0, 0), (1, 1), (0, 1), (1, 0)]) (by simp) (by decide)
    (by decide)

end ChainReaction
