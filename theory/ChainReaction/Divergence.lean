module

public import ChainReaction.Firing
public import Mathlib.Order.Filter.Cofinite
public import Mathlib.Algebra.Order.BigOperators.Group.Finset
public import Mathlib.Tactic.Linarith
public import Mathlib.Tactic.Zify

/-!
# When stabilization never ends

Stabilization of a configuration either ends, in a stable configuration, or *diverges*: some
infinite firing sequence is legal (`Diverges`). This file gives an exact test for divergence, the
one the engine uses: on a connected graph, stabilization diverges iff some legal firing sequence
fires every vertex (`diverges_iff_exists_legal_forall_mem`). The test is finite: firing unstable
vertices, in waves as the engine does, reaches a stable configuration or fires every vertex after
finitely many waves (`exists_runWavesUntilAllFired`, in `ChainReaction.Waves`).

The two halves rest on two facts about firing sequences.

* **A finite stabilization leaves some vertex unfired** (`Stabilizes.exists_not_mem`). If every
  vertex fires, take the vertex `u` whose last firing comes earliest. Every neighbour of `u`
  fires after it, giving `u` one chip each, and `u` no longer fires, so it ends with at least its
  threshold of chips (`add_degree_le_fireAll`): the end is not stable. No connectivity is needed.
* **A diverging stabilization fires every vertex infinitely often** (`infinite_setOf_eq`), on a
  connected graph, whatever the order of firing (no fairness is assumed). If `v` fires only
  finitely often, then after its last firing it only gains chips, and it never holds more than
  the total number of chips; so each neighbour of `v` fires only finitely often too
  (`eventually_ne_of_adj`). By connectivity every vertex fires only finitely often, which is
  absurd for an infinite sequence over finitely many vertices.

The first fact gives the test's `←` direction, once a sequence that does not diverge is extended
to a stabilization (`exists_stabilizes_of_not_diverges`); the second gives its `→` direction.

An infinite firing sequence is a map `s : ℕ → V`. It is legal from `c` when each of its finite
prefixes `(List.range n).map s` is (`forall_legal_range_map_iff`), and the odometer of `v` after
`n` firings is `((List.range n).map s).count v`, the number of times `k < n` with `s k = v`
(`count_range_map`).
-/

@[expose] public section

namespace ChainReaction

open Finset SimpleGraph

variable {V : Type*} [Fintype V] [DecidableEq V] {G : SimpleGraph V} [DecidableRel G.Adj]
  {c : Configuration V}

/-! ## Finite stabilizations -/

/-- A vertex that does not fire while each of its neighbours fires gains at least its threshold
of chips. -/
theorem add_degree_le_fireAll {ys : List V} {u : V} (hl : Legal G c ys) (hu : u ∉ ys)
    (hN : ∀ w, G.Adj u w → w ∈ ys) : c u + G.degree u ≤ fireAll G c ys u := by
  have h := fireAll_apply_eq hl u
  have hsum : (G.degree u : ℤ) ≤ ∑ w ∈ G.neighborFinset u, (ys.count w : ℤ) := by
    rw [← card_neighborFinset_eq_degree]
    simpa using card_nsmul_le_sum (G.neighborFinset u) (fun w => (ys.count w : ℤ)) 1 fun w hw => by
      simpa using List.count_pos_iff.mpr (hN w ((mem_neighborFinset _ _ _).mp hw))
  rw [List.count_eq_zero.mpr hu] at h
  omega

/-- In a list containing every element of a nonempty type, take the element `u` whose last
occurrence comes earliest: every other element occurs after it. -/
theorem exists_eq_append_cons_of_forall_mem {α : Type*} [Nonempty α] {xs : List α}
    (h : ∀ a, a ∈ xs) : ∃ pre u post, xs = pre ++ u :: post ∧ u ∉ post ∧ ∀ a, a ≠ u → a ∈ post := by
  induction xs with
  | nil => exact absurd (h (Classical.arbitrary α)) List.not_mem_nil
  | cons x xs ih =>
    by_cases hall : ∀ a, a ∈ xs
    · obtain ⟨pre, u, post, rfl, hu, hpost⟩ := ih hall
      exact ⟨x :: pre, u, post, rfl, hu, hpost⟩
    · push Not at hall
      obtain ⟨a, ha⟩ := hall
      have hx : x ∉ xs := by grind
      exact ⟨[], x, xs, rfl, hx, fun b hb => by simpa [hb] using h b⟩

/-- **A finite stabilization leaves some vertex unfired.** Otherwise the vertex whose last
firing comes earliest receives a chip from each of its neighbours afterwards, and ends unstable.
-/
theorem Stabilizes.exists_not_mem [Nonempty V] {xs : List V} (h : Stabilizes G c xs) :
    ∃ v, v ∉ xs := by
  by_contra! hall
  obtain ⟨pre, u, post, rfl, hu, hpost⟩ := exists_eq_append_cons_of_forall_mem hall
  obtain ⟨hl, hs⟩ := h
  simp only [legal_append, legal_cons] at hl
  have := add_degree_le_fireAll hl.2.2 hu fun w hw => hpost w hw.ne'
  have := hs u
  simp only [fireAll_append, fireAll_cons] at this
  omega

/-! ## Infinite firing sequences -/

variable {s : ℕ → V}

omit [Fintype V] in
/-- The odometer of `v` after the first `n` firings of `s` counts the times `k < n` at which `v`
fires. -/
theorem count_range_map (s : ℕ → V) (n : ℕ) (v : V) :
    ((List.range n).map s).count v = #{k ∈ range n | s k = v} := by
  induction n with
  | zero => simp
  | succ n ih =>
    rw [List.range_succ, range_add_one, filter_insert]
    split_ifs with h <;> simp [ih, h]

omit [Fintype V] [DecidableEq V] in
/-- A vertex that fires among the first `N` firings of `s` fires among the first `n`, if
`N ≤ n`. -/
theorem mem_range_map_of_le {v : V} {N n : ℕ} (h : v ∈ (List.range N).map s) (hn : N ≤ n) :
    v ∈ (List.range n).map s := by
  obtain ⟨k, hk, rfl⟩ := List.mem_map.mp h
  exact List.mem_map.mpr ⟨k, List.mem_range.mpr ((List.mem_range.mp hk).trans_le hn), rfl⟩

omit [Fintype V] in
/-- The odometer of the first `n + 1` firings of a sequence. -/
@[simp] theorem count_range_succ_map (s : ℕ → V) (n : ℕ) (v : V) :
    ((List.range (n + 1)).map s).count v =
      ((List.range n).map s).count v + if s n = v then 1 else 0 := by
  simp [List.range_succ, List.count_singleton]

omit [Fintype V] in
/-- The odometer of the first `n` firings grows with `n`. -/
theorem count_range_map_mono (s : ℕ → V) (v : V) :
    Monotone fun n => ((List.range n).map s).count v := fun _ _ h => by
  simpa only [count_range_map] using card_le_card (filter_subset_filter _ (range_mono h))

omit [Fintype V] in
/-- The odometer of a vertex stays put once the vertex no longer fires. -/
theorem count_range_map_eq_of_forall_ne {v : V} {N n : ℕ} (h : ∀ k ≥ N, s k ≠ v) (hn : N ≤ n) :
    ((List.range n).map s).count v = ((List.range N).map s).count v := by
  induction n, hn using Nat.le_induction with
  | base => rfl
  | succ n hn ih => simp [ih, h n hn]

omit [Fintype V] in
/-- A vertex whose odometer stays bounded eventually stops firing: the times at which it fires
form a finite set. -/
theorem exists_forall_ne_of_count_le {v : V} {B : ℕ}
    (h : ∀ n, ((List.range n).map s).count v ≤ B) : ∃ N, ∀ n ≥ N, s n ≠ v := by
  have hfin : {k | s k = v}.Finite := by
    by_contra hinf
    -- `B + 1` times at which `v` fires all come before some `n`.
    obtain ⟨t, hts, hcard⟩ := Set.Infinite.exists_subset_card_eq hinf (B + 1)
    have hsub : t ⊆ {k ∈ range (t.sup id + 1) | s k = v} := fun k hk =>
      mem_filter.mpr ⟨mem_range.mpr (Nat.lt_succ_of_le (le_sup (f := id) hk)), hts hk⟩
    have := (card_le_card hsub).trans_eq (count_range_map s _ v).symm
    have := h (t.sup id + 1)
    omega
  obtain ⟨N, hN⟩ := hfin.bddAbove
  exact ⟨N + 1, fun n hn hsn => absurd (hN hsn) (by omega)⟩

omit [Fintype V] [DecidableEq V] in
/-- A vertex fires infinitely often iff it fires after every time. -/
theorem infinite_setOf_eq_iff {v : V} : {n | s n = v}.Infinite ↔ ∀ N, ∃ n ≥ N, s n = v := by
  rw [← Nat.frequently_atTop_iff_infinite, Filter.frequently_atTop]

/-- In an infinite legal sequence, if `v` eventually stops firing then so does each neighbour of
`v`: after its last firing, `v` gains a chip whenever a neighbour fires, and it never holds more
than the total number of chips. -/
theorem eventually_ne_of_adj (hs : ∀ n, Legal G c ((List.range n).map s)) {v w : V}
    (hvw : G.Adj v w) (hv : ∃ N, ∀ n ≥ N, s n ≠ v) : ∃ N, ∀ n ≥ N, s n ≠ w := by
  obtain ⟨N, hN⟩ := hv
  refine exists_forall_ne_of_count_le
    (B := c.total + G.degree v * ((List.range N).map s).count v) fun n => ?_
  have hmono := count_range_map_mono s w (le_max_left n N)
  have hconst := count_range_map_eq_of_forall_ne hN (le_max_right n N)
  set m := max n N
  have hodo := fireAll_apply_eq (hs m) v
  have htot : fireAll G c ((List.range m).map s) v ≤ c.total := by
    rw [← total_fireAll (hs m)]
    exact single_le_sum (fun _ _ => Nat.zero_le _) (mem_univ v)
  have hw : (((List.range m).map s).count w : ℤ) ≤
      ∑ x ∈ G.neighborFinset v, (((List.range m).map s).count x : ℤ) :=
    single_le_sum (f := fun x => (((List.range m).map s).count x : ℤ))
      (fun _ _ => Nat.cast_nonneg _) ((mem_neighborFinset _ _ _).mpr hvw)
  simp only at hmono
  rw [hconst] at hodo
  zify at htot hmono ⊢
  linarith

omit [Fintype V] [DecidableEq V] [DecidableRel G.Adj] in
/-- On a connected graph, a property of vertices that passes along edges and holds at one
vertex holds at every vertex. -/
private theorem forall_of_adj_imp (hG : G.Connected) {P : V → Prop}
    (h : ∀ v w, G.Adj v w → P v → P w) {v : V} (hv : P v) (u : V) : P u := by
  obtain ⟨p⟩ := hG.preconnected v u
  induction p with
  | nil => exact hv
  | cons hadj _ ih => exact ih (h _ _ hadj hv)

/-- **A diverging stabilization fires every vertex infinitely often**, on a connected graph,
whatever the order of firing. -/
theorem infinite_setOf_eq (hG : G.Connected) (hs : ∀ n, Legal G c ((List.range n).map s))
    (v : V) : {n | s n = v}.Infinite := by
  by_contra hfin
  rw [infinite_setOf_eq_iff] at hfin
  push Not at hfin
  choose N hN using forall_of_adj_imp hG (fun _ _ hvw => eventually_ne_of_adj hs hvw) hfin
  exact hN (s (∑ u, N u)) _ (single_le_sum (fun _ _ => Nat.zero_le _) (mem_univ _)) rfl

/-- On a connected graph, an infinite legal sequence fires every vertex within finitely many
steps. -/
theorem exists_forall_mem_range_map (hG : G.Connected)
    (hs : ∀ n, Legal G c ((List.range n).map s)) : ∃ n, ∀ v, v ∈ (List.range n).map s := by
  choose N hN using fun v => (infinite_setOf_eq hG hs v).nonempty
  refine ⟨∑ v, N v + 1, fun v => List.mem_map.mpr ⟨N v, List.mem_range.mpr ?_, hN v⟩⟩
  have := single_le_sum (fun _ _ => Nat.zero_le _) (mem_univ v) (f := N)
  omega

/-! ## The exact test -/

/-- A stabilization that does not diverge ends: some legal sequence reaches a stable
configuration (the contrapositive of `diverges_of_forall_not_stabilizes`). -/
theorem exists_stabilizes_of_not_diverges (h : ¬ Diverges G c) : ∃ zs, Stabilizes G c zs := by
  by_contra! hno
  exact h (diverges_of_forall_not_stabilizes hno)

/-- Stabilization diverges if it diverges after firing an unstable vertex. -/
theorem Diverges.of_fire {y : V} (hy : Unstable G c y) (h : Diverges G (fire G c y)) :
    Diverges G c := by
  obtain ⟨s, hs⟩ := diverges_iff.mp h
  refine diverges_iff.mpr ⟨fun | 0 => y | n + 1 => s n, fun n => ?_⟩
  cases n with
  | zero => simp
  | succ n => simpa [List.range_succ_eq_map, Function.comp_def, hy] using hs n

/-- Stabilization diverges if it diverges after a legal firing sequence. -/
theorem Diverges.of_fireAll {ys : List V} (hl : Legal G c ys) (h : Diverges G (fireAll G c ys)) :
    Diverges G c := by
  induction ys generalizing c with
  | nil => simpa using h
  | cons y ys ih => exact .of_fire hl.1 (ih hl.2 h)

/-- **A legal sequence that fires every vertex shows divergence.** Otherwise it extends to a
stabilization that fires every vertex, which `Stabilizes.exists_not_mem` rules out. -/
theorem diverges_of_legal_of_forall_mem [Nonempty V] {ys : List V} (hl : Legal G c ys)
    (hall : ∀ v, v ∈ ys) : Diverges G c := by
  by_contra h
  obtain ⟨zs, hzl, hzs⟩ := exists_stabilizes_of_not_diverges fun h' => h (h'.of_fireAll hl)
  obtain ⟨v, hv⟩ := Stabilizes.exists_not_mem (G := G) (c := c) (xs := ys ++ zs)
    ⟨legal_append.mpr ⟨hl, hzl⟩, by simpa using hzs⟩
  exact hv (List.mem_append_left _ (hall v))

/-- **The exact test for divergence.** On a connected graph, stabilization diverges iff some
legal firing sequence fires every vertex. -/
theorem diverges_iff_exists_legal_forall_mem (hG : G.Connected) :
    Diverges G c ↔ ∃ ys, Legal G c ys ∧ ∀ v, v ∈ ys := by
  have := hG.nonempty
  refine ⟨fun h => ?_, fun ⟨ys, hl, hall⟩ => diverges_of_legal_of_forall_mem hl hall⟩
  obtain ⟨s, hs⟩ := diverges_iff.mp h
  obtain ⟨n, hn⟩ := exists_forall_mem_range_map hG hs
  exact ⟨_, hs n, hn⟩

end ChainReaction

/-! ## Examples -/

namespace ChainReaction

open SimpleGraph

/-! ### A long finite stabilization on the 3 × 3 grid

Corners have threshold two, edge cells three and the centre four. On the stable board
```
0 0 1
1 2 2
1 2 1
```
a chip added at the corner `(0, 2)` sets off a stabilization that fires seven of the nine cells
(the most for a move from a stable board on this grid), yet leaves `(0, 0)` and `(0, 1)` unfired,
as `Stabilizes.exists_not_mem` demands. -/

example : Stable (grid 3 3) (Function.uncurry ![![0, 0, 1], ![1, 2, 2], ![1, 2, 1]]) := by decide
example : Stabilizes (grid 3 3) (Function.uncurry ![![0, 0, 2], ![1, 2, 2], ![1, 2, 1]])
      [(0, 2), (1, 2), (2, 2), (2, 1), (1, 1), (2, 0), (1, 0)] ∧
    ∀ v : Fin 3 × Fin 3,
      v ∉ [(0, 2), (1, 2), (2, 2), (2, 1), (1, 1), (2, 0), (1, 0)] ↔ v = (0, 0) ∨ v = (0, 1) := by
  decide
example : ∃ v : Fin 3 × Fin 3, v ∉ [(0, 2), (1, 2), (2, 2), (2, 1), (1, 1), (2, 0), (1, 0)] :=
  Stabilizes.exists_not_mem (G := grid 3 3)
    (c := Function.uncurry ![![0, 0, 2], ![1, 2, 2], ![1, 2, 1]]) (by decide)

/-! ### A diverging stabilization on `K₂`

From one chip on `K₂`, the vertices fire alternately forever: the cycle `[0, 1]` returns to the
start, so repeating it is legal forever (`legal_range_map_mod`), and, `K₂` being connected, both
vertices fire infinitely often. -/

/-- The vertices `0` and `1` of `K₂`, alternately: `0, 1, 0, 1, …`. -/
abbrev alternate (k : ℕ) : Fin 2 := ([0, 1] : List (Fin 2))[k % 2]'(Nat.mod_lt _ two_pos)

/-- Firing the vertices of `K₂` alternately, from one chip at `0`, is legal forever. -/
theorem legal_K₂_alternate (n : ℕ) : Legal K₂ ![1, 0] ((List.range n).map alternate) :=
  legal_range_map_mod (vs := [0, 1]) (by simp) (by decide) (by decide) n

example (v : Fin 2) : {n | alternate n = v}.Infinite :=
  infinite_setOf_eq connected_top legal_K₂_alternate v
-- Within two firings, both vertices have fired.
example : ∃ n, ∀ v, v ∈ (List.range n).map alternate :=
  exists_forall_mem_range_map connected_top legal_K₂_alternate

/-! ### Beyond connected graphs

On a disconnected graph, a diverging stabilization need not fire every vertex. On two disjoint
copies of `K₂`, one chip passes back and forth in the first copy forever, and the second copy
never fires. -/

/-- Two disjoint copies of `K₂`: the edges `0 — 1` and `2 — 3`. -/
def twoK₂ : SimpleGraph (Fin 4) where
  Adj i j := i ≠ j ∧ i.val / 2 = j.val / 2
  symm := ⟨fun _ _ h => ⟨h.1.symm, h.2.symm⟩⟩
  loopless := ⟨fun _ h => h.1 rfl⟩

/-- Adjacency in `twoK₂` is decidable. -/
instance : DecidableRel twoK₂.Adj := fun _ _ => inferInstanceAs (Decidable (_ ∧ _))

-- No edge leaves the first copy, so `twoK₂` is not connected.
example : ¬ twoK₂.Connected := fun h =>
  absurd (forall_of_adj_imp h (P := fun i => i.val / 2 = 0) (fun _ _ hvw hv => hvw.2 ▸ hv)
    (v := 0) rfl 2) (by decide)

example : twoK₂.degree 2 = 1 ∧ twoK₂.Adj 0 1 ∧ ¬ twoK₂.Adj 1 2 := by decide

-- Firing `0` and `1` alternately is legal forever, but vertex `2` never fires.
example : (∀ n, Legal twoK₂ ![1, 0, 0, 0]
      ((List.range n).map fun k => ([0, 1] : List (Fin 4))[k % 2]'(Nat.mod_lt _ two_pos))) ∧
    ¬ {n | ([0, 1] : List (Fin 4))[n % 2]'(Nat.mod_lt _ two_pos) = 2}.Infinite := by
  refine ⟨legal_range_map_mod (vs := [0, 1]) (by simp) (by decide) (by decide), fun h => ?_⟩
  obtain ⟨n, hn⟩ := h.nonempty
  exact absurd (hn ▸ List.getElem_mem _) (by decide : (2 : Fin 4) ∉ [0, 1])

/-! ### The test -/

-- The legal sequence `[0, 1]` fires both vertices of `K₂`.
example : Diverges K₂ ![1, 0] := diverges_of_legal_of_forall_mem (ys := [0, 1]) (by decide)
  (by decide)
-- On `P₃`, two chips cycle; the legal sequence `[1, 0, 2]` fires every vertex.
example : Diverges P₃ ![0, 2, 0] := diverges_of_legal_of_forall_mem (ys := [1, 0, 2]) (by decide)
  (by decide)
-- One chip on `P₃` does not diverge: no two firings in a row are legal, so the test fails.
example : ¬ ∃ ys, Legal P₃ ![1, 0, 0] ys ∧ ∀ v, v ∈ ys := by
  rw [← diverges_iff_exists_legal_forall_mem (connected_pathGraph.mpr (by decide))]
  rintro ⟨s, hs⟩
  have h₂ : ∀ a b : Fin 3, ¬ Legal P₃ ![1, 0, 0] [a, b] := by decide
  exact h₂ (s 0) (s 1) (by simpa [List.range_succ] using forall_legal_range_map_iff.mpr hs 2)

/-! ### Below the turn bound

On the 3 × 3 grid a stable configuration holds at most `2m - n = 15` chips
(`ChainReaction.TurnBound`), and any configuration with more diverges. A move may diverge well
before that. On the stable board
```
0 0 1
1 3 2
1 2 1
```
of eleven chips, a chip added at `(1, 2)` gives twelve chips, and its stabilization diverges: the
test finds a legal sequence that fires every cell. -/

example : Stable (grid 3 3) (Function.uncurry ![![0, 0, 1], ![1, 3, 2], ![1, 2, 1]]) := by decide
example : Configuration.total (Function.uncurry ![![0, 0, 1], ![1, 3, 3], ![1, 2, 1]]) = 12 := by
  decide
example : Diverges (grid 3 3) (Function.uncurry ![![0, 0, 1], ![1, 3, 3], ![1, 2, 1]]) :=
  diverges_of_legal_of_forall_mem
    (ys := [(1, 2), (0, 2), (1, 1), (2, 1), (2, 0), (1, 0), (2, 2), (1, 2), (2, 2), (2, 1), (1, 1),
      (0, 1), (0, 0)]) (by decide) (by decide)

end ChainReaction
