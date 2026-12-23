module

public import ChainReaction.Graph
public import Mathlib.Algebra.BigOperators.Ring.Finset
public import Mathlib.Tactic.Ring
public import Mathlib.Data.Fin.VecNotation

/-!
# Chip-firing

The chip counts of Chain Reaction follow chip-firing on a finite graph `G` (without a sink);
owners are added on top of this elsewhere. The notions, in the terminology of
`docs/glossary.md`:

* A *configuration* `c : Configuration V` is the number of chips on each vertex, `c : V → ℕ`.
* A vertex `v` is *unstable* in `c` when it holds at least its threshold of chips,
  `G.degree v ≤ c v`, and `c` is *stable* when no vertex is unstable.
* *Firing* `v` moves one chip from `v` to each of its neighbours: `v` loses `G.degree v` chips
  and each neighbour gains one (`fire`).
* No firing order is prescribed, so a *firing sequence* is an arbitrary list of vertices
  `vs : List V`, fired from left to right (`fireAll`). It is *legal* from `c` when each vertex is
  unstable at the moment it fires (`Legal`). A legal sequence *stabilizes* `c` when it ends in a
  stable configuration (`Stabilizes`), and stabilization *diverges* when some infinite sequence
  is legal, that is, when firing can go on forever (`Diverges`).
* The *odometer* of a sequence `vs` counts how often each vertex fires: `vs.count u`.

The main result is the *odometer formula* `fireAll_apply_eq`: after a legal sequence `vs`, the
chips at `u` are determined by the odometer alone, whatever the order of firing,

  `fireAll G c vs u = c u + ∑ w ∈ G.neighborFinset u, vs.count w - G.degree u * vs.count u`

(in `ℤ`): `u` receives a chip each time a neighbour fires, and loses `G.degree u` chips each time
it fires. Legality matters only because chip counts are natural numbers: an unstable vertex has
enough chips to fire. Consequences: legal firing conserves the total number of chips
(`total_fireAll`), and the chips at a vertex never decrease while it does not fire
(`le_fireAll_of_not_mem`).

Two ways to show divergence are proved here. If no legal sequence stabilizes `c`, firing some
unstable vertex, again and again, never stops (`diverges_of_forall_not_stabilizes`). If a legal
sequence returns to the configuration it started from, it can be repeated forever
(`legal_range_map_mod`, `diverges_of_fireAll_eq`).
-/

@[expose] public section

namespace ChainReaction

open Finset SimpleGraph

/-- A configuration: the number of chips on each vertex. -/
abbrev Configuration (V : Type*) := V → ℕ

namespace Configuration

variable {V : Type*} [Fintype V]

/-- The total number of chips of a configuration. -/
def total (c : Configuration V) : ℕ := ∑ v, c v

end Configuration

variable {V : Type*} [Fintype V] (G : SimpleGraph V) [DecidableRel G.Adj]

/-! ## Stability -/

/-- A vertex is unstable when it holds at least its threshold of chips, its degree. -/
def Unstable (c : Configuration V) (v : V) : Prop := G.degree v ≤ c v

/-- A configuration is stable when every vertex holds fewer chips than its threshold. -/
def Stable (c : Configuration V) : Prop := ∀ v, c v < G.degree v

/-- Instability is decidable. -/
instance (c : Configuration V) (v : V) : Decidable (Unstable G c v) :=
  inferInstanceAs (Decidable (_ ≤ _))

/-- Stability is decidable: `V` is finite. -/
instance (c : Configuration V) : Decidable (Stable G c) :=
  inferInstanceAs (Decidable (∀ _, _))

variable {G}

/-- Unfolds `Unstable`. -/
theorem unstable_iff {c : Configuration V} {v : V} : Unstable G c v ↔ G.degree v ≤ c v := .rfl

/-- Unfolds `Stable`. -/
theorem stable_iff {c : Configuration V} : Stable G c ↔ ∀ v, c v < G.degree v := .rfl

/-- A configuration is stable iff it has no unstable vertex. -/
theorem stable_iff_forall_not_unstable {c : Configuration V} :
    Stable G c ↔ ∀ v, ¬ Unstable G c v := by
  simp [stable_iff, unstable_iff]

/-- A configuration is not stable iff it has an unstable vertex. -/
@[simp, grind =] theorem not_stable_iff_exists_unstable {c : Configuration V} :
    ¬ Stable G c ↔ ∃ v, Unstable G c v := by
  simp [stable_iff_forall_not_unstable]

/-- On a graph with a stable configuration, every threshold is positive: a vertex of threshold
zero is unstable even without chips. -/
theorem Stable.degree_pos {c : Configuration V} (h : Stable G c) (u : V) : 0 < G.degree u :=
  (Nat.zero_le _).trans_lt (h u)

variable (G) [DecidableEq V]

/-! ## Firing a vertex -/

/-- Firing `v` moves one chip from `v` to each of its neighbours: `v` loses `G.degree v` chips,
and each neighbour of `v` gains one. (When `v` is not unstable, `v` keeps no chips rather than a
negative number; legal firing sequences never do this.) -/
def fire (c : Configuration V) (v : V) : Configuration V :=
  fun u => c u - (if u = v then G.degree v else 0) + (if G.Adj v u then 1 else 0)

variable {G}

/-- Firing `v` takes `G.degree v` chips from `v` (no neighbour fires back). -/
@[simp, grind =] theorem fire_self (c : Configuration V) (v : V) :
    fire G c v v = c v - G.degree v := by
  simp [fire]

/-- Firing `v` gives a chip to each neighbour of `v`. -/
@[simp, grind =] theorem fire_of_adj {c : Configuration V} {v u : V} (h : G.Adj v u) :
    fire G c v u = c u + 1 := by
  simp [fire, h, h.ne']

/-- Firing `v` leaves the vertices other than `v` and its neighbours alone. -/
@[simp, grind =] theorem fire_of_ne_of_not_adj {c : Configuration V} {v u : V}
    (hne : u ≠ v) (hadj : ¬ G.Adj v u) : fire G c v u = c u := by
  simp [fire, hne, hadj]

/-- Firing an unstable vertex, in `ℤ`: `u` gains a chip if it is a neighbour of `v`, and loses
`G.degree v` chips if it is `v`. -/
theorem fire_apply_intCast {c : Configuration V} {v : V} (hv : Unstable G c v) (u : V) :
    (fire G c v u : ℤ) =
      c u + (if G.Adj v u then 1 else 0) - (if u = v then (G.degree v : ℤ) else 0) := by
  rw [unstable_iff] at hv
  by_cases h : u = v <;> by_cases h' : G.Adj v u <;> simp_all

/-- Firing `w` never decreases the chips at another vertex `v`. -/
theorem le_fire_of_ne {c : Configuration V} {w v : V} (h : w ≠ v) : c v ≤ fire G c w v := by
  simp [fire, Ne.symm h]

/-- A vertex stays unstable while other vertices fire. -/
theorem Unstable.fire_of_ne {c : Configuration V} {w v : V} (hv : Unstable G c v)
    (h : w ≠ v) : Unstable G (fire G c w) v :=
  hv.trans (le_fire_of_ne h)

/-- Firing an unstable vertex conserves the total number of chips: the `G.degree v` chips that
`v` loses are those its neighbours gain. -/
@[simp] theorem total_fire {c : Configuration V} {v : V} (hv : Unstable G c v) :
    (fire G c v).total = c.total := by
  have key : ((fire G c v).total : ℤ) = c.total := by
    simp only [Configuration.total, Nat.cast_sum, fire_apply_intCast hv, sum_sub_distrib,
      sum_add_distrib, sum_boole, sum_ite_eq', mem_univ, ite_true, ← neighborFinset_eq_filter,
      card_neighborFinset_eq_degree]
    ring
  exact_mod_cast key

/-! ## Firing sequences -/

variable (G)

/-- Fire the vertices of a sequence from left to right (whether or not this is legal). -/
def fireAll (c : Configuration V) (vs : List V) : Configuration V :=
  vs.foldl (fire G) c

/-- A firing sequence is legal from `c` when each vertex is unstable at the moment it fires. -/
def Legal : Configuration V → List V → Prop
  | _, [] => True
  | c, v :: vs => Unstable G c v ∧ Legal (fire G c v) vs

/-- Legality is decidable, by firing the sequence. -/
instance decidableLegal : ∀ (c : Configuration V) (vs : List V), Decidable (Legal G c vs)
  | _, [] => inferInstanceAs (Decidable True)
  | c, v :: vs =>
    have := decidableLegal (fire G c v) vs
    inferInstanceAs (Decidable (_ ∧ _))

/-- A legal firing sequence stabilizes `c` when it ends in a stable configuration. -/
def Stabilizes (c : Configuration V) (vs : List V) : Prop :=
  Legal G c vs ∧ Stable G (fireAll G c vs)

/-- Whether a sequence stabilizes a configuration is decidable. -/
instance (c : Configuration V) (vs : List V) : Decidable (Stabilizes G c vs) :=
  inferInstanceAs (Decidable (_ ∧ _))

/-- Stabilization of `c` diverges when firing can go on forever: there is an infinite sequence
`s 0, s 1, …` of vertices in which each `s n` is unstable after `s 0, …, s (n - 1)` have
fired. -/
def Diverges (c : Configuration V) : Prop :=
  ∃ s : ℕ → V, ∀ n, Unstable G (fireAll G c ((List.range n).map s)) (s n)

variable {G}

/-- Firing nothing leaves the configuration alone. -/
@[simp, grind =] theorem fireAll_nil (c : Configuration V) : fireAll G c [] = c := rfl

/-- Firing `v :: vs` fires `v`, then `vs`. -/
@[simp, grind =] theorem fireAll_cons (c : Configuration V) (v : V) (vs : List V) :
    fireAll G c (v :: vs) = fireAll G (fire G c v) vs := rfl

/-- Firing `xs ++ ys` fires `xs`, then `ys`. -/
@[simp, grind =] theorem fireAll_append (c : Configuration V) (xs ys : List V) :
    fireAll G c (xs ++ ys) = fireAll G (fireAll G c xs) ys := by
  simp [fireAll]

/-- Firing a single vertex. -/
theorem fireAll_singleton (c : Configuration V) (v : V) : fireAll G c [v] = fire G c v := rfl

/-- The empty sequence is legal. -/
@[simp, grind .] theorem legal_nil (c : Configuration V) : Legal G c [] := trivial

/-- `v :: vs` is legal iff `v` is unstable and `vs` is legal after `v` fires. -/
@[simp, grind =] theorem legal_cons {c : Configuration V} {v : V} {vs : List V} :
    Legal G c (v :: vs) ↔ Unstable G c v ∧ Legal G (fire G c v) vs := .rfl

/-- A single firing is legal iff the vertex is unstable. -/
theorem legal_singleton {c : Configuration V} {v : V} : Legal G c [v] ↔ Unstable G c v := by
  simp

/-- A concatenation is legal iff its first part is, and its second part is legal from where the
first part ends. -/
@[simp, grind =] theorem legal_append {c : Configuration V} {xs ys : List V} :
    Legal G c (xs ++ ys) ↔ Legal G c xs ∧ Legal G (fireAll G c xs) ys := by
  induction xs generalizing c <;> simp [*, and_assoc]

/-- A sequence is legal iff each of its vertices is unstable after the vertices before it have
fired. -/
theorem legal_iff_forall_getElem {c : Configuration V} {vs : List V} :
    Legal G c vs ↔ ∀ (i : ℕ) (h : i < vs.length), Unstable G (fireAll G c (vs.take i)) vs[i] := by
  induction vs generalizing c with
  | nil => simp
  | cons v vs ih => simp only [List.length_cons, Nat.forall_lt_succ_left']; simp [ih]

/-- An infinite sequence `s` is legal from `c`, that is all its finite prefixes are, iff each
`s n` is unstable when it fires. -/
theorem forall_legal_range_map_iff {c : Configuration V} {s : ℕ → V} :
    (∀ n, Legal G c ((List.range n).map s)) ↔
      ∀ n, Unstable G (fireAll G c ((List.range n).map s)) (s n) := by
  refine ⟨fun h n => ?_, fun h n => ?_⟩
  · exact (by simpa [List.range_succ] using h (n + 1) : _ ∧ _).2
  · induction n with
    | zero => simp
    | succ n ih => simp [List.range_succ, ih, h n]

/-- The empty sequence stabilizes exactly the stable configurations. -/
@[simp] theorem stabilizes_nil {c : Configuration V} : Stabilizes G c [] ↔ Stable G c := by
  simp [Stabilizes]

/-- Stabilization diverges iff some infinite sequence has all its finite prefixes legal. -/
theorem diverges_iff {c : Configuration V} :
    Diverges G c ↔ ∃ s : ℕ → V, ∀ n, Legal G c ((List.range n).map s) :=
  exists_congr fun _ => forall_legal_range_map_iff.symm

/-- **Firing until stable.** If no legal sequence stabilizes `c`, stabilization diverges: after
any legal sequence some vertex is unstable, and firing one of them keeps the sequence legal,
forever. -/
theorem diverges_of_forall_not_stabilizes {c : Configuration V}
    (h : ∀ vs, ¬ Stabilizes G c vs) : Diverges G c := by
  obtain ⟨v₀, -⟩ := not_stable_iff_exists_unstable.mp fun hs => h [] (stabilizes_nil.mpr hs)
  have : Nonempty V := ⟨v₀⟩
  -- Fire some unstable vertex, again and again.
  let step (d : Configuration V) : Configuration V := fire G d (Classical.epsilon (Unstable G d))
  let s (n : ℕ) : V := Classical.epsilon (Unstable G (step^[n] c))
  have hfire (n : ℕ) : fireAll G c ((List.range n).map s) = step^[n] c := by
    induction n with
    | zero => rfl
    | succ n ih => simp [List.range_succ, ih, Function.iterate_succ_apply', s, step]
  -- After a legal prefix the configuration is not stable, so `s n` is unstable.
  have hu (n : ℕ) (hl : Legal G c ((List.range n).map s)) :
      Unstable G (fireAll G c ((List.range n).map s)) (s n) := by
    rw [hfire]
    exact Classical.epsilon_spec (not_stable_iff_exists_unstable.mp (hfire n ▸ (h _ ⟨hl, ·⟩)))
  have hl (n : ℕ) : Legal G c ((List.range n).map s) := by
    induction n with
    | zero => simp
    | succ n ih => simp [List.range_succ, ih, hu n ih]
  exact ⟨s, fun n => hu n (hl n)⟩

/-- **A cycle repeats forever.** If a nonempty legal sequence `vs` returns to the configuration it
started from, then repeating it, `vs[0], vs[1], …, vs[0], vs[1], …`, is legal forever. -/
theorem legal_range_map_mod {c : Configuration V} {vs : List V} (hne : vs ≠ [])
    (hl : Legal G c vs) (hc : fireAll G c vs = c) (n : ℕ) :
    Legal G c ((List.range n).map
      fun k => vs[k % vs.length]'(Nat.mod_lt _ (List.length_pos_iff.mpr hne))) := by
  have hlen : 0 < vs.length := List.length_pos_iff.mpr hne
  set s : ℕ → V := fun k => vs[k % vs.length]'(Nat.mod_lt _ hlen)
  induction n using Nat.strong_induction_on with
  | _ n ih =>
    rcases Nat.lt_or_ge n vs.length with h | h
    · have : (List.range n).map s = vs.take n :=
        List.ext_getElem (by simp; omega) fun i h₁ _ => by
          simp only [List.length_map, List.length_range] at h₁
          simp [s, Nat.mod_eq_of_lt (show i < vs.length by omega)]
      rw [this]
      rw [← List.take_append_drop n vs, legal_append] at hl
      exact hl.1
    · obtain ⟨k, rfl⟩ := Nat.exists_eq_add_of_le h
      have : (List.range (vs.length + k)).map s = vs ++ (List.range k).map s := by
        rw [List.range_add, List.map_append, List.map_map]
        congr 1
        · exact List.ext_getElem (by simp) fun i h₁ _ => by
            simp only [List.length_map, List.length_range] at h₁
            simp [s, Nat.mod_eq_of_lt h₁]
        · congr 1
          funext i
          simp [s]
      rw [this, legal_append, hc]
      exact ⟨hl, ih k (by omega)⟩

/-- If a nonempty legal sequence returns to the configuration it started from, stabilization
diverges: the sequence can be repeated forever. -/
theorem diverges_of_fireAll_eq {c : Configuration V} {vs : List V} (hne : vs ≠ [])
    (hl : Legal G c vs) (hc : fireAll G c vs = c) : Diverges G c :=
  diverges_iff.mpr ⟨_, legal_range_map_mod hne hl hc⟩

/-! ## The odometer formula -/

/-- **The odometer formula.** After a legal firing sequence `vs`, vertex `u` holds its initial
chips, plus one chip for each firing of a neighbour, minus `G.degree u` chips for each of its
own firings. The result depends only on the odometer `vs.count`, not on the order of firing. -/
theorem fireAll_apply_eq {c : Configuration V} {vs : List V} (h : Legal G c vs) (u : V) :
    (fireAll G c vs u : ℤ) =
      c u + ∑ w ∈ G.neighborFinset u, (vs.count w : ℤ) - G.degree u * vs.count u := by
  induction vs generalizing c with
  | nil => simp
  | cons v vs ih =>
    rw [legal_cons] at h
    rw [fireAll_cons, ih h.2, fire_apply_intCast h.1]
    clear ih h
    simp only [List.count_cons, beq_iff_eq, Nat.cast_add, Nat.cast_ite, Nat.cast_one,
      Nat.cast_zero, sum_add_distrib, sum_ite_eq, mem_neighborFinset, G.adj_comm u v]
    split_ifs <;> subst_vars <;> first | ring1 | simp_all

/-- Legal firing conserves the total number of chips. -/
@[simp] theorem total_fireAll {c : Configuration V} {vs : List V} (h : Legal G c vs) :
    (fireAll G c vs).total = c.total := by
  induction vs generalizing c with
  | nil => rfl
  | cons v vs ih =>
    rw [legal_cons] at h
    rw [fireAll_cons, ih h.2, total_fire h.1]

/-- Two legal firing sequences with the same odometer end in the same configuration, whatever
the order of their firings. -/
theorem fireAll_eq_of_count_eq {c : Configuration V} {vs ws : List V} (hvs : Legal G c vs)
    (hws : Legal G c ws) (h : ∀ u, vs.count u = ws.count u) : fireAll G c vs = fireAll G c ws :=
  funext fun u => by
    have h₁ := fireAll_apply_eq hvs u
    simp only [h] at h₁
    exact_mod_cast h₁.trans (fireAll_apply_eq hws u).symm

/-- Two legal orderings of the same firings end in the same configuration. -/
theorem fireAll_eq_of_perm {c : Configuration V} {vs ws : List V} (hvs : Legal G c vs)
    (hws : Legal G c ws) (h : vs.Perm ws) : fireAll G c vs = fireAll G c ws :=
  fireAll_eq_of_count_eq hvs hws fun u => h.count_eq u

/-- The chips at a vertex never decrease while it does not fire. -/
theorem le_fireAll_of_not_mem {c : Configuration V} {vs : List V} {v : V} (h : v ∉ vs) :
    c v ≤ fireAll G c vs v := by
  induction vs generalizing c with
  | nil => rfl
  | cons w vs ih =>
    simp only [List.mem_cons, not_or] at h
    exact (le_fire_of_ne (Ne.symm h.1)).trans (ih h.2)

/-- A vertex that does not fire, and none of whose neighbours fires, keeps its chips. No legality
hypothesis is needed. -/
theorem fireAll_apply_of_not_mem {c : Configuration V} {vs : List V} {u : V} (hu : u ∉ vs)
    (hadj : ∀ w ∈ vs, ¬ G.Adj w u) : fireAll G c vs u = c u := by
  induction vs generalizing c with
  | nil => rfl
  | cons w vs ih =>
    simp only [List.mem_cons, not_or, forall_eq_or_imp] at hu hadj
    rw [fireAll_cons, ih hu.2 hadj.2, fire_of_ne_of_not_adj hu.1 hadj.1]

end ChainReaction

/-! ## Examples -/

namespace ChainReaction

open SimpleGraph

/-! ### The complete graph on two vertices

`K₂` has two vertices of threshold one. A single chip passes back and forth forever: firing
returns to the initial configuration after two steps, so stabilization diverges. -/

/-- The complete graph on two vertices. -/
abbrev K₂ : SimpleGraph (Fin 2) := ⊤

example : fireAll K₂ ![1, 0] [0] = ![0, 1] := by decide
example : Legal K₂ ![1, 0] [0, 1] ∧ fireAll K₂ ![1, 0] [0, 1] = ![1, 0] := by decide
example : Diverges K₂ ![1, 0] :=
  diverges_of_fireAll_eq (vs := [0, 1]) (by simp) (by decide) (by decide)
-- Repeating the cycle `[0, 1]` is legal forever (`legal_range_map_mod`).
example (n : ℕ) :
    Legal K₂ ![1, 0]
      ((List.range n).map fun k => ([0, 1] : List (Fin 2))[k % 2]'(Nat.mod_lt _ two_pos)) :=
  legal_range_map_mod (vs := [0, 1]) (by simp) (by decide) (by decide) n
-- An illegal sequence: vertex 1 holds no chip at first.
example : ¬ Legal K₂ ![1, 0] [1] := by decide
-- With no chips at all, the configuration is already stable.
example : Stabilizes K₂ ![0, 0] [] := by decide
-- Conservation on a concrete legal sequence; without legality it fails, as chips are lost.
example : (fireAll K₂ ![1, 0] [0, 1, 0]).total = Configuration.total ![1, 0] :=
  total_fireAll (by decide)
example : (fireAll K₂ ![2, 0] [1]).total ≠ Configuration.total ![2, 0] := by decide

/-! ### The path on three vertices

The middle vertex has threshold two, the ends threshold one. -/

/-- The path on three vertices `0 — 1 — 2`. -/
abbrev P₃ : SimpleGraph (Fin 3) := pathGraph 3

-- A chip at an end moves to the middle, where it stays.
example : Stabilizes P₃ ![1, 0, 0] [0] ∧ fireAll P₃ ![1, 0, 0] [0] = ![0, 1, 0] := by decide
-- Firing an end: the middle vertex gains a chip, and the other end is untouched.
example : fireAll P₃ ![1, 1, 0] [0] = ![0, 2, 0] := by decide
-- Both ends are unstable; firing them in either order gives the same configuration
-- (`fireAll_eq_of_perm`).
example : fireAll P₃ ![1, 0, 1] [0, 2] = ![0, 2, 0] ∧ fireAll P₃ ![1, 0, 1] [2, 0] = ![0, 2, 0] :=
  by decide
-- A legal sequence that does not stabilize: the ends are unstable again after the middle fires.
example : Legal P₃ ![1, 1, 0] [0, 1] ∧ ¬ Stabilizes P₃ ![1, 1, 0] [0, 1] := by decide
-- Two chips never settle on `P₃`: they cycle through the middle and the ends.
example : Diverges P₃ ![0, 2, 0] :=
  diverges_of_fireAll_eq (vs := [1, 0, 2]) (by simp) (by decide) (by decide)
-- A legal sequence that does not return cannot be repeated: after `[0]` the chip has left.
example : Legal P₃ ![1, 0, 0] [0] ∧ fireAll P₃ ![1, 0, 0] [0] ≠ ![1, 0, 0] ∧
    ¬ Legal P₃ ![1, 0, 0] [0, 0] := by decide

/-! ### A grid

On the 2 × 2 grid every cell is a corner, of threshold two. -/

-- Two chips in a corner: firing sends one to each neighbouring cell, which is stable.
example : Stabilizes (grid 2 2) (fun x => if x = (0, 0) then 2 else 0) [(0, 0)] ∧
    fireAll (grid 2 2) (fun x => if x = (0, 0) then 2 else 0) [(0, 0)] (0, 1) = 1 := by decide

end ChainReaction
