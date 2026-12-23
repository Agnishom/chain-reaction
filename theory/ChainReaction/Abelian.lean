module

public import ChainReaction.Firing
public import Mathlib.Algebra.Order.BigOperators.Group.Finset

/-!
# The abelian property

Stabilization leaves the order of firing free: any unstable vertex may fire next. This file shows
that, for chip counts, the choice does not matter, on any finite graph `G` (connected or not):

* **Least action** (`Stabilizes.count_le`): if `xs` stabilizes `c`, then no legal sequence from
  `c` fires any vertex more often than `xs` does. In other words, every legal sequence is a
  sub-multiset of `xs` (`Stabilizes.subperm`), and so is at most as long (`Stabilizes.length_le`).
* **Uniqueness** (`Stabilizes.perm`, `Stabilizes.fireAll_eq`): two stabilizing sequences are
  permutations of each other. They have the same odometer, and so end in the same stable
  configuration.
* **Termination** (`Stabilizes.exists_stabilizes_append`): if `c` stabilizes at all, any legal
  sequence, chosen however, can be continued until it stabilizes `c`; firing cannot go on forever
  (`Stabilizes.not_diverges`).
* **Dichotomy** (`diverges_iff_not_exists_stabilizes`): stabilization of `c` either diverges or
  terminates, never both.

The heart is the step `count_lt_of_unstable`, which compares chip counts through the odometer
formula `fireAll_apply_eq`. Suppose a legal sequence `ys` has fired each vertex no more often than
the stabilizing `xs`, and `v` is unstable after `ys`. If `v` had fired equally often in both, then
`v` would hold no more chips after `ys` than after `xs` (its neighbours fired no more often), and
after `xs` it holds fewer than its threshold: a contradiction. So `v` has fired strictly less often
in `ys`, and firing it once more keeps `ys` below `xs`.

These are classical results: the dichotomy is due to Björner, Lovász and Shor (*Chip-firing games
on graphs*, 1991), and the least action principle in this form to Fey, Levine and Peres (*Growth
rates and explosions in sandpiles*, 2010). The proofs here are self-contained.
-/

@[expose] public section

namespace ChainReaction

open Finset SimpleGraph
open scoped List

variable {V : Type*} [Fintype V] [DecidableEq V] {G : SimpleGraph V} [DecidableRel G.Adj]
  {c : Configuration V} {xs ys : List V}

/-! ## Least action -/

/-- **The key step.** Let `xs` stabilize `c`, and let the legal sequence `ys` fire every vertex
no more often than `xs`. Then a vertex `v` that is unstable after `ys` has fired strictly less
often in `ys` than in `xs`. -/
theorem count_lt_of_unstable (hx : Stabilizes G c xs) (hy : Legal G c ys)
    (hle : ∀ u, ys.count u ≤ xs.count u) {v : V} (hv : Unstable G (fireAll G c ys) v) :
    ys.count v < xs.count v := by
  by_contra! hge
  have heq : ys.count v = xs.count v := (hle v).antisymm hge
  have hy' := fireAll_apply_eq hy v
  have hx' := fireAll_apply_eq hx.1 v
  have hsum : ∑ w ∈ G.neighborFinset v, (ys.count w : ℤ) ≤
      ∑ w ∈ G.neighborFinset v, (xs.count w : ℤ) :=
    sum_le_sum fun w _ => by exact_mod_cast hle w
  have hstable := hx.2 v
  rw [unstable_iff] at hv
  rw [heq] at hy'
  omega

/-- **Least action.** If `xs` stabilizes `c`, no legal sequence from `c` fires any vertex more
often than `xs` does. -/
theorem Stabilizes.count_le (hx : Stabilizes G c xs) (hy : Legal G c ys) (u : V) :
    ys.count u ≤ xs.count u := by
  induction ys using List.reverseRecOn generalizing u with
  | nil => simp
  | append_singleton ys v ih =>
    rw [legal_append, legal_singleton] at hy
    have hlt := count_lt_of_unstable hx hy.1 (ih hy.1) hy.2
    simp only [List.count_append, List.count_singleton, beq_iff_eq]
    split_ifs with h
    · subst h; omega
    · simpa using ih hy.1 u

/-- Least action, as multisets: a legal sequence is a sub-multiset of any stabilizing one. -/
theorem Stabilizes.subperm (hx : Stabilizes G c xs) (hy : Legal G c ys) : ys <+~ xs :=
  List.subperm_ext_iff.2 fun u _ => hx.count_le hy u

/-- No legal sequence is longer than a stabilizing one. -/
theorem Stabilizes.length_le (hx : Stabilizes G c xs) (hy : Legal G c ys) :
    ys.length ≤ xs.length :=
  (hx.subperm hy).length_le

/-! ## Uniqueness -/

/-- **Uniqueness of the odometer.** Two sequences that stabilize `c` are permutations of each
other: each vertex fires equally often in both. -/
theorem Stabilizes.perm (hx : Stabilizes G c xs) (hy : Stabilizes G c ys) : xs ~ ys :=
  (hy.subperm hx.1).antisymm (hx.subperm hy.1)

/-- **The abelian property.** Two sequences that stabilize `c` end in the same stable
configuration. -/
theorem Stabilizes.fireAll_eq (hx : Stabilizes G c xs) (hy : Stabilizes G c ys) :
    fireAll G c xs = fireAll G c ys :=
  fireAll_eq_of_perm hx.1 hy.1 (hx.perm hy)

/-- Two sequences that stabilize `c` have the same length. -/
theorem Stabilizes.length_eq (hx : Stabilizes G c xs) (hy : Stabilizes G c ys) :
    xs.length = ys.length :=
  (hx.perm hy).length_eq

/-! ## Termination and the dichotomy -/

/-- **Termination.** If `c` stabilizes, every legal sequence from `c` can be continued until it
stabilizes `c`: firing unstable vertices in any order always stabilizes. (By least action, the
continuation is at most `xs.length - ys.length` long.) -/
theorem Stabilizes.exists_stabilizes_append {ys : List V} (hx : Stabilizes G c xs)
    (hy : Legal G c ys) :
    ∃ zs, Stabilizes G c (ys ++ zs) := by
  by_cases hs : Stable G (fireAll G c ys)
  · exact ⟨[], by simpa [Stabilizes] using ⟨hy, hs⟩⟩
  · obtain ⟨v, hv⟩ := not_stable_iff_exists_unstable.mp hs
    have hl : Legal G c (ys ++ [v]) := legal_append.2 ⟨hy, legal_singleton.2 hv⟩
    have hlen := hx.length_le hl
    obtain ⟨zs, hzs⟩ := hx.exists_stabilizes_append hl
    exact ⟨v :: zs, by simpa using hzs⟩
termination_by xs.length - ys.length
decreasing_by simp only [List.length_append, List.length_singleton] at hlen ⊢; omega

/-- If `c` stabilizes, stabilization of `c` does not diverge: no infinite sequence is legal. -/
theorem Stabilizes.not_diverges (hx : Stabilizes G c xs) : ¬ Diverges G c := fun hd => by
  obtain ⟨s, hs⟩ := diverges_iff.1 hd
  simpa using hx.length_le (hs (xs.length + 1))

/-- **The dichotomy** (Björner, Lovász and Shor): stabilization of `c` diverges iff no sequence
stabilizes `c`. (The `←` direction is `diverges_of_forall_not_stabilizes`.) -/
theorem diverges_iff_not_exists_stabilizes : Diverges G c ↔ ¬ ∃ xs, Stabilizes G c xs :=
  ⟨fun hd ⟨_, hx⟩ => hx.not_diverges hd, fun h =>
    diverges_of_forall_not_stabilizes fun ys hy => h ⟨ys, hy⟩⟩

end ChainReaction

/-! ## Examples -/

namespace ChainReaction

open SimpleGraph
open scoped List

/-! ### The path on four vertices

On `0 — 1 — 2 — 3`, with one chip at each end, both ends are unstable. Either may fire first; both
orders stabilize, as permutations of each other, at the same configuration. -/

example : Stabilizes (pathGraph 4) ![1, 0, 0, 1] [0, 3] ∧
    Stabilizes (pathGraph 4) ![1, 0, 0, 1] [3, 0] ∧
    fireAll (pathGraph 4) ![1, 0, 0, 1] [0, 3] = ![0, 1, 1, 0] := by decide
example : fireAll (pathGraph 4) ![1, 0, 0, 1] [0, 3] = fireAll (pathGraph 4) ![1, 0, 0, 1] [3, 0] :=
  Stabilizes.fireAll_eq (by decide) (by decide)
example : ([0, 3] : List (Fin 4)) ~ [3, 0] := Stabilizes.perm (G := pathGraph 4)
  (c := ![1, 0, 0, 1]) (by decide) (by decide)
-- Least action: the legal sequence `[3]` fires nothing more often than `[0, 3]`.
example : ([3] : List (Fin 4)) <+~ [0, 3] :=
  Stabilizes.subperm (G := pathGraph 4) (c := ![1, 0, 0, 1]) (by decide) (by decide)
-- Without legality, least action fails: firing `0` twice fires it more often than `[0, 3]`, but
-- vertex `0` holds no chip the second time.
example : ¬ Legal (pathGraph 4) ![1, 0, 0, 1] [0, 0] := by decide

/-! ### Divergence and termination -/

-- On `P₃`, a chip at an end stabilizes, so stabilization does not diverge.
example : ¬ Diverges P₃ ![1, 0, 0] := Stabilizes.not_diverges (xs := [0]) (by decide)
-- On `K₂`, a single chip passes back and forth forever, so nothing stabilizes it.
example : ¬ ∃ xs, Stabilizes K₂ ![1, 0] xs :=
  diverges_iff_not_exists_stabilizes.1 <|
    diverges_of_fireAll_eq (vs := [0, 1]) (by simp) (by decide) (by decide)
-- Two chips on `P₃` never settle either.
example : ¬ ∃ xs, Stabilizes P₃ ![0, 2, 0] xs :=
  diverges_iff_not_exists_stabilizes.1 <|
    diverges_of_fireAll_eq (vs := [1, 0, 2]) (by simp) (by decide) (by decide)

end ChainReaction
