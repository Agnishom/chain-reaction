module

public import ChainReaction.Abelian
public import ChainReaction.Divergence

/-!
# Owners

Chain Reaction is chip-firing plus *owners*: each nonempty vertex is owned by the player whose
chips it holds. This file adds owners on top of the chip counts of `ChainReaction.Firing`, for
players of an arbitrary type `P` (any number of players), in the terminology of
`docs/glossary.md`.

* A *board* `b : Board P V` is a configuration `b.chips` together with an owner
  `b.owner v : Option P` for each vertex; it is *well formed* when exactly the empty vertices have
  no owner (`Board.WellFormed`).
* *Firing* `v` on a board (`Board.fire`) moves the chips as `fire` does, and each neighbour of `v`
  becomes owned by the owner of `v` (a *capture* if it had another owner). If `v` is left with no
  chips, it becomes empty.
* A *move* of player `p` at `v` (`Board.IsMove`, `Board.play`): `p` adds a chip at a vertex that is
  empty or `p`'s, which becomes `p`'s (`Board.addChip`), and a legal firing sequence stabilizes the
  chips. The chips of a board follow the configuration exactly (`Board.chips_fireAll`), so every
  theorem about chip counts applies.

The main theorem, `Board.owner_fireAll_addChip`, gives the owners during a move in closed form.
Start from a board whose chips are stable, let `p` add a chip at `v`, and fire a legal sequence
`vs`. Call a vertex *reached* (`Reached`) when it is `v`, fires in `vs`, or is a neighbour of a
vertex that fires. Then afterwards

* a reached vertex is empty if it holds no chips, and `p`'s otherwise,
* every other vertex keeps its owner.

The reason is that only reached vertices can be unstable (the others keep the chips they had on
the stable board), and by induction all reached vertices are `p`'s, so every vertex that fires
is `p`'s when it fires (`Board.owner_eq_of_unstable`): **only the mover's chips move.**

Consequences:

* **The order of firing does not affect the game** (`Board.play_eq_of_isMove`): the formula
  depends on `vs` only through which vertices fire, and two stabilizations fire the same vertices
  (`Stabilizes.perm`), so they end on the same board, owners included.
* **A diverging move leaves only the mover's chips** (`Board.eventually_owner_eq`): on a connected
  graph an infinite stabilization fires every vertex (`exists_forall_mem_range_map`), after which
  every chip on the board is `p`'s. Not every vertex need be `p`'s, since some may be empty (see
  `ChainReaction.Counterexamples`).

The only hypothesis is that the board is stable before the move, as it is between moves. (It
implies that every vertex has positive degree, `Stable.degree_pos`; for the empty board, at the
start of a game, the two are equivalent, and true on the graphs of the rules by
`degree_pos_of_connected`.) An example below shows that, from an unstable board, another player's
vertex can fire during `p`'s move.

Sequences of moves, that is games, are in `ChainReaction.Game`.
-/

@[expose] public section

namespace ChainReaction

open Finset SimpleGraph

/-- A board of Chain Reaction: the chips on each vertex, and the owner of each vertex. -/
@[ext] structure Board (P V : Type*) where
  /-- The number of chips on each vertex. -/
  chips : Configuration V
  /-- The owner of each vertex: the player whose chips it holds, or `none` if it is empty. -/
  owner : V → Option P

variable {P V : Type*}

namespace Board

/-- A board is well formed when exactly the empty vertices have no owner. -/
def WellFormed (b : Board P V) : Prop := ∀ v, b.owner v = none ↔ b.chips v = 0

/-- Well-formedness is decidable over a finite vertex type. -/
instance [Fintype V] (b : Board P V) : Decidable b.WellFormed :=
  inferInstanceAs (Decidable (∀ _, _))

/-- The empty board, at the start of a game. -/
def empty : Board P V := ⟨0, fun _ => none⟩

/-- The empty board has no chips. -/
@[simp, grind =] theorem chips_empty : (empty : Board P V).chips = 0 := rfl

/-- The empty board has no owners. -/
@[simp, grind =] theorem owner_empty (v : V) : (empty : Board P V).owner v = none := rfl

/-- The empty board is well formed. -/
theorem wellFormed_empty : (empty : Board P V).WellFormed := by simp [WellFormed]

/-- Player `p` may add a chip at `v` when `v` is empty or already `p`'s. -/
def CanAdd (b : Board P V) (p : P) (v : V) : Prop := b.owner v = none ∨ b.owner v = some p

/-- Whether a player may add a chip at a vertex is decidable. -/
instance [DecidableEq P] (b : Board P V) (p : P) (v : V) : Decidable (b.CanAdd p v) :=
  inferInstanceAs (Decidable (_ ∨ _))

/-- Boards over a finite vertex type have decidable equality. -/
instance [Fintype V] [DecidableEq P] : DecidableEq (Board P V) := fun a b =>
  decidable_of_iff (a.chips = b.chips ∧ a.owner = b.owner) Board.ext_iff.symm

variable [DecidableEq V]

/-- Player `p` adds a chip at `v`, which becomes `p`'s. -/
def addChip (b : Board P V) (p : P) (v : V) : Board P V where
  chips := b.chips + Pi.single v 1
  owner := Function.update b.owner v (some p)

/-- Adding a chip at `v` adds one chip there. -/
@[simp, grind =] theorem chips_addChip_self (b : Board P V) (p : P) (v : V) :
    (b.addChip p v).chips v = b.chips v + 1 := by
  simp [addChip]

/-- Adding a chip at `v` leaves the other vertices' chips alone. -/
@[simp, grind =] theorem chips_addChip_of_ne {b : Board P V} {p : P} {u v : V} (h : u ≠ v) :
    (b.addChip p v).chips u = b.chips u := by
  simp [addChip, h]

/-- Adding a chip at `v` makes `v` the mover's. -/
@[simp, grind =] theorem owner_addChip_self (b : Board P V) (p : P) (v : V) :
    (b.addChip p v).owner v = some p := by
  simp [addChip]

/-- Adding a chip at `v` leaves the other vertices' owners alone. -/
@[simp, grind =] theorem owner_addChip_of_ne {b : Board P V} {p : P} {u v : V} (h : u ≠ v) :
    (b.addChip p v).owner u = b.owner u := by
  simp [addChip, h]

variable [Fintype V] (G : SimpleGraph V) [DecidableRel G.Adj]

/-- Firing `v` on a board: the chips move as in `fire`, each neighbour of `v` becomes owned by
the owner of `v` (a capture, if it had another owner), and `v` becomes empty if no chips are left
on it. -/
def fire (b : Board P V) (v : V) : Board P V where
  chips := ChainReaction.fire G b.chips v
  owner u :=
    if G.Adj v u then b.owner v
    else if u = v ∧ ChainReaction.fire G b.chips v v = 0 then none
    else b.owner u

/-- Fire the vertices of a sequence on a board from left to right. -/
def fireAll (b : Board P V) (vs : List V) : Board P V := vs.foldl (fire G) b

variable {G}

/-- The chips of a board fire as a configuration does. -/
@[simp, grind =] theorem chips_fire (b : Board P V) (v : V) :
    (b.fire G v).chips = ChainReaction.fire G b.chips v := rfl

/-- Firing `v` makes its neighbours the owner of `v`'s. -/
@[simp, grind =] theorem owner_fire_of_adj {b : Board P V} {v u : V} (h : G.Adj v u) :
    (b.fire G v).owner u = b.owner v := by
  simp [fire, h]

/-- Firing `v` empties `v` if it has no chips left, and leaves its owner alone otherwise. -/
@[simp, grind =] theorem owner_fire_self (b : Board P V) (v : V) :
    (b.fire G v).owner v = if b.chips v ≤ G.degree v then none else b.owner v := by
  simp [fire, Nat.sub_eq_zero_iff_le]

/-- Firing `v` leaves the owners of the vertices other than `v` and its neighbours alone. -/
@[simp, grind =] theorem owner_fire_of_ne_of_not_adj {b : Board P V} {v u : V} (hne : u ≠ v)
    (hadj : ¬ G.Adj v u) : (b.fire G v).owner u = b.owner u := by
  simp [fire, hne, hadj]

/-- Firing nothing leaves the board alone. -/
@[simp, grind =] theorem fireAll_nil (b : Board P V) : b.fireAll G [] = b := rfl

/-- Firing `xs ++ ys` fires `xs`, then `ys`. -/
@[simp, grind =] theorem fireAll_append (b : Board P V) (xs ys : List V) :
    b.fireAll G (xs ++ ys) = (b.fireAll G xs).fireAll G ys := by
  simp [fireAll]

/-- Firing a single vertex. -/
@[simp, grind =] theorem fireAll_singleton (b : Board P V) (v : V) :
    b.fireAll G [v] = b.fire G v := rfl

/-- **The chips of a board follow the configuration:** firing a sequence on a board moves its
chips exactly as `ChainReaction.fireAll` does. -/
@[simp, grind =] theorem chips_fireAll (b : Board P V) (vs : List V) :
    (b.fireAll G vs).chips = ChainReaction.fireAll G b.chips vs := by
  induction vs generalizing b <;> simp_all [fireAll]

variable (G)

/-- A move of player `p` at `v`, stabilized by the firing sequence `vs`: `p` may add a chip at
`v`, and `vs` stabilizes the chips afterwards. -/
def IsMove (b : Board P V) (p : P) (v : V) (vs : List V) : Prop :=
  b.CanAdd p v ∧ Stabilizes G (b.addChip p v).chips vs

/-- Whether a move is legal is decidable. -/
instance [DecidableEq P] (b : Board P V) (p : P) (v : V) (vs : List V) :
    Decidable (b.IsMove G p v vs) :=
  inferInstanceAs (Decidable (_ ∧ _))

/-- The board after player `p` adds a chip at `v` and fires `vs`. -/
def play (b : Board P V) (p : P) (v : V) (vs : List V) : Board P V :=
  (b.addChip p v).fireAll G vs

end Board

/-! ## The vertices a move reaches -/

variable (G : SimpleGraph V)

/-- A move that adds a chip at `v` and fires `vs` *reaches* `u` when `u` is `v`, fires, or is a
neighbour of a vertex that fires. -/
def Reached (v : V) (vs : List V) (u : V) : Prop := u = v ∨ ∃ w ∈ vs, w = u ∨ G.Adj w u

/-- Whether a move reaches a vertex is decidable. -/
instance [DecidableEq V] [DecidableRel G.Adj] (v : V) (vs : List V) (u : V) :
    Decidable (Reached G v vs u) :=
  inferInstanceAs (Decidable (_ ∨ _))

variable {G}

/-- With no firings, a move reaches only the vertex where the chip is added. -/
@[simp, grind =] theorem reached_nil {v u : V} : Reached G v [] u ↔ u = v := by
  simp [Reached]

/-- Firing `w` as well reaches `w` and its neighbours. -/
@[simp, grind =] theorem reached_append_singleton {v w u : V} {vs : List V} :
    Reached G v (vs ++ [w]) u ↔ Reached G v vs u ∨ w = u ∨ G.Adj w u := by
  simp only [Reached, List.mem_append, List.mem_singleton]
  grind

/-- Which vertices a move reaches depends only on which vertices fire. -/
theorem reached_congr {v : V} {vs ws : List V} (h : ∀ w, w ∈ vs ↔ w ∈ ws) (u : V) :
    Reached G v vs u ↔ Reached G v ws u := by
  simp [Reached, h]

/-- A move in which every vertex fires reaches every vertex. -/
theorem reached_of_forall_mem {v : V} {vs : List V} (h : ∀ w, w ∈ vs) (u : V) :
    Reached G v vs u :=
  .inr ⟨u, h u, .inl rfl⟩

variable [DecidableEq V] [Fintype V] [DecidableRel G.Adj]

/-- A vertex that a move does not reach keeps the chips it had before the chip was added. -/
theorem fireAll_addChip_apply_of_not_reached {b : Board P V} {p : P} {v u : V} {vs : List V}
    (h : ¬ Reached G v vs u) : fireAll G (b.addChip p v).chips vs u = b.chips u := by
  simp only [Reached, not_or, not_exists, not_and] at h
  rw [fireAll_apply_of_not_mem (fun hu => (h.2 u hu).1 rfl) fun w hw => (h.2 w hw).2,
    Board.chips_addChip_of_ne h.1]

/-! ## Only the mover's chips move -/

namespace Board

variable {b : Board P V} {p : P} {v : V}

/-- During a move from a stable board, only vertices the move reaches can be unstable: the
others hold the chips they had on the stable board. -/
theorem reached_of_unstable (hs : Stable G b.chips) {vs : List V} {u : V}
    (hu : Unstable G (ChainReaction.fireAll G (b.addChip p v).chips vs) u) : Reached G v vs u := by
  by_contra h
  rw [unstable_iff, fireAll_addChip_apply_of_not_reached h] at hu
  exact absurd (hs u) (by omega)

/-- The closed formula below gives `p` at a reached vertex that is unstable (a vertex of positive
threshold, so it holds chips). -/
private theorem ite_reached_eq_some {vs : List V} {c : Configuration V} {u : V} {o : Option P}
    (hr : Reached G v vs u) (hu : Unstable G c u) (hdeg : 0 < G.degree u) :
    (if Reached G v vs u then if c u = 0 then none else some p else o) = some p := by
  rw [unstable_iff] at hu
  simp only [hr, ↓reduceIte, ite_eq_right_iff, reduceCtorEq, imp_false]
  omega

/-- **The owners during a move.** Start from a board whose chips are stable, let `p` add a chip
at `v`, and fire a legal sequence `vs`. Then each vertex the move reaches is empty if it holds no
chips and `p`'s otherwise, and every other vertex keeps its owner. -/
theorem owner_fireAll_addChip (hs : Stable G b.chips)
    {vs : List V} (hl : Legal G (b.addChip p v).chips vs) (u : V) :
    ((b.addChip p v).fireAll G vs).owner u =
      if Reached G v vs u then
        if ChainReaction.fireAll G (b.addChip p v).chips vs u = 0 then none else some p
      else b.owner u := by
  induction vs using List.reverseRecOn generalizing u with
  | nil => by_cases h : u = v <;> simp [h]
  | append_singleton vs w ih =>
    rw [legal_append, legal_singleton] at hl
    have hw := hl.2
    -- The vertex `w` that fires is reached, nonempty, hence `p`'s.
    have hwp : ((b.addChip p v).fireAll G vs).owner w = some p := by
      rw [ih hl.1, ite_reached_eq_some (reached_of_unstable hs hw) hw (hs.degree_pos w)]
    rw [unstable_iff] at hw
    rw [fireAll_append, fireAll_singleton, ChainReaction.fireAll_append,
      ChainReaction.fireAll_singleton]
    by_cases hadj : G.Adj w u
    · simp [hadj, hwp]
    by_cases hu : u = w
    · subst hu
      simp [hwp, Nat.sub_eq_zero_iff_le]
    · simp [owner_fire_of_ne_of_not_adj hu hadj, ih hl.1, fire_of_ne_of_not_adj hu hadj, hadj,
        Ne.symm hu]

/-- **Only the mover's chips move.** During a move of `p` from a stable board, every vertex
that may fire (that is unstable after a legal sequence) is `p`'s. -/
theorem owner_eq_of_unstable (hs : Stable G b.chips)
    {vs : List V} (hl : Legal G (b.addChip p v).chips vs) {w : V}
    (hw : Unstable G (ChainReaction.fireAll G (b.addChip p v).chips vs) w) :
    ((b.addChip p v).fireAll G vs).owner w = some p := by
  rw [owner_fireAll_addChip hs hl,
    ite_reached_eq_some (reached_of_unstable hs hw) hw (hs.degree_pos w)]

/-- Every vertex that fires during a move from a stable board is the mover's when it fires. -/
theorem owner_eq_of_legal_append (hs : Stable G b.chips)
    {ys zs : List V} {w : V} (hl : Legal G (b.addChip p v).chips (ys ++ w :: zs)) :
    ((b.addChip p v).fireAll G ys).owner w = some p := by
  rw [legal_append, legal_cons] at hl
  exact owner_eq_of_unstable hs hl.1 hl.2.1

/-- A move from a stable, well-formed board keeps the board well formed. -/
theorem WellFormed.fireAll_addChip (hwf : b.WellFormed) (hs : Stable G b.chips)
    {vs : List V} (hl : Legal G (b.addChip p v).chips vs) :
    ((b.addChip p v).fireAll G vs).WellFormed := fun u => by
  rw [owner_fireAll_addChip hs hl, chips_fireAll]
  by_cases hr : Reached G v vs u
  · by_cases h0 : ChainReaction.fireAll G (b.addChip p v).chips vs u = 0 <;> simp [hr, h0]
  · simp [hr, fireAll_addChip_apply_of_not_reached hr, hwf u]

/-! ## The order of firing does not affect the game -/

/-- **The order of firing does not affect the game.** Two stabilizations of the same move from
a stable board end on the same board, owners included. -/
theorem fireAll_addChip_eq_of_stabilizes (hs : Stable G b.chips)
    {xs ys : List V} (hx : Stabilizes G (b.addChip p v).chips xs)
    (hy : Stabilizes G (b.addChip p v).chips ys) :
    (b.addChip p v).fireAll G xs = (b.addChip p v).fireAll G ys := by
  have hc := hx.fireAll_eq hy
  ext1
  · simpa using hc
  · funext u
    simp only [owner_fireAll_addChip hs hx.1, owner_fireAll_addChip hs hy.1, hc,
      reached_congr (G := G) (v := v) (fun w => (hx.perm hy).mem_iff)]

/-- The result of a move does not depend on the stabilizing sequence. -/
theorem play_eq_of_isMove (hs : Stable G b.chips)
    {xs ys : List V} (hx : b.IsMove G p v xs) (hy : b.IsMove G p v ys) :
    b.play G p v xs = b.play G p v ys :=
  fireAll_addChip_eq_of_stabilizes hs hx.2 hy.2

/-! ## The first move -/

omit [DecidableEq V] in
/-- The empty board is stable iff every vertex has positive degree. -/
theorem stable_empty_chips_iff : Stable G (empty : Board P V).chips ↔ ∀ u, 0 < G.degree u := by
  simp [stable_iff]

omit [DecidableEq V] in
/-- The empty board is stable when every vertex has positive degree. -/
theorem stable_empty_chips (hdeg : ∀ u, 0 < G.degree u) : Stable G (empty : Board P V).chips :=
  stable_empty_chips_iff.mpr hdeg

/-- **The first move leaves only the mover's chips.** During a move of `p` on the empty board,
after any legal sequence, every nonempty vertex is `p`'s: the vertices the move has not reached
are still empty. -/
theorem owner_fireAll_addChip_empty (hdeg : ∀ u, 0 < G.degree u) {vs : List V}
    (hl : Legal G ((empty : Board P V).addChip p v).chips vs) {u : V}
    (hu : (((empty : Board P V).addChip p v).fireAll G vs).chips u ≠ 0) :
    (((empty : Board P V).addChip p v).fireAll G vs).owner u = some p := by
  rw [chips_fireAll] at hu
  rw [owner_fireAll_addChip (stable_empty_chips hdeg) hl]
  by_cases hr : Reached G v vs u
  · simp [hr, hu]
  · exact absurd (fireAll_addChip_apply_of_not_reached hr) hu

/-! ## Diverging moves -/

/-- After a legal sequence of a move in which every vertex has fired, every chip on the board is
the mover's: each nonempty vertex is `p`'s. -/
theorem owner_eq_of_forall_mem (hs : Stable G b.chips)
    {vs : List V} (hl : Legal G (b.addChip p v).chips vs) (hall : ∀ w, w ∈ vs) {u : V}
    (hu : ((b.addChip p v).fireAll G vs).chips u ≠ 0) :
    ((b.addChip p v).fireAll G vs).owner u = some p := by
  rw [chips_fireAll] at hu
  simp [owner_fireAll_addChip hs hl, reached_of_forall_mem hall, hu]

/-- **A diverging move leaves only the mover's chips.** On a connected graph, along an infinite
legal sequence `s` of a move of `p` from a stable board, there is a time after which every chip
on the board is `p`'s. -/
theorem eventually_owner_eq (hG : G.Connected) (hs : Stable G b.chips)
    {s : ℕ → V} (hsq : ∀ n, Legal G (b.addChip p v).chips ((List.range n).map s)) :
    ∃ N, ∀ n ≥ N, ∀ u, ((b.addChip p v).fireAll G ((List.range n).map s)).chips u ≠ 0 →
      ((b.addChip p v).fireAll G ((List.range n).map s)).owner u = some p := by
  obtain ⟨N, hN⟩ := exists_forall_mem_range_map hG hsq
  exact ⟨N, fun n hn _ => owner_eq_of_forall_mem hs (hsq n) fun w => mem_range_map_of_le (hN w) hn⟩

/-- If the stabilization of a move from a stable board diverges, on a connected graph, then some
legal sequence fires every vertex and leaves only `p`'s chips. -/
theorem exists_owner_eq_of_diverges (hG : G.Connected) (hs : Stable G b.chips)
    (hd : Diverges G (b.addChip p v).chips) :
    ∃ vs, Legal G (b.addChip p v).chips vs ∧ (∀ w, w ∈ vs) ∧
      ∀ u, ((b.addChip p v).fireAll G vs).chips u ≠ 0 →
        ((b.addChip p v).fireAll G vs).owner u = some p := by
  obtain ⟨vs, hl, hall⟩ := (diverges_iff_exists_legal_forall_mem hG).mp hd
  exact ⟨vs, hl, hall, fun _ => owner_eq_of_forall_mem hs hl hall⟩

end Board

end ChainReaction

/-! ## Examples -/

namespace ChainReaction

open SimpleGraph Board

/-- Two players, for the examples. -/
inductive Player
  /-- The first player. -/
  | A
  /-- The second player. -/
  | B
  deriving DecidableEq, Repr

open Player

/-! ### The vertices a move reaches

On the 2 × 2 grid, a move at `(0, 0)` that fires `(0, 0)` reaches `(1, 0)`, a neighbour of the
vertex fired, but not the opposite corner `(1, 1)`; with no firing it reaches only `(0, 0)`. -/

example : Reached (grid 2 2) (0, 0) [(0, 0)] (1, 0) ∧ ¬ Reached (grid 2 2) (0, 0) [(0, 0)] (1, 1) ∧
    ¬ Reached (grid 2 2) (0, 0) [] (0, 1) := by decide

/-! ### A capture on the 2 × 2 grid

`A` holds one chip at `(0, 0)` and `B` one at `(0, 1)`; every vertex has threshold two. `A` adds a
chip at `(0, 0)`, which fires and captures `(0, 1)`; then `(0, 1)` fires, as `A`'s, and leaves
`(0, 0)` again with one chip. -/

/-- One chip of `A` at `(0, 0)` and one of `B` at `(0, 1)`, on the 2 × 2 grid. -/
def captureBoard : Board Player (Fin 2 × Fin 2) where
  chips := ![![1, 1], ![0, 0]] |> Function.uncurry
  owner := ![![some A, some B], ![none, none]] |> Function.uncurry

example : captureBoard.WellFormed := by decide
example : Stable (grid 2 2) captureBoard.chips := by decide
example : captureBoard.IsMove (grid 2 2) A (0, 0) [(0, 0), (0, 1)] := by decide
-- `B` may not add a chip at `A`'s vertex.
example : ¬ captureBoard.CanAdd B (0, 0) := by decide
-- The capture: after `(0, 0)` fires, `(0, 1)` is `A`'s, with two chips.
example : ((captureBoard.addChip A (0, 0)).fireAll (grid 2 2) [(0, 0)]).owner (0, 1) = some A ∧
    ((captureBoard.addChip A (0, 0)).fireAll (grid 2 2) [(0, 0)]).chips (0, 1) = 2 := by decide
-- The end of the move: `B` has no chips left.
example : captureBoard.play (grid 2 2) A (0, 0) [(0, 0), (0, 1)] =
    ⟨![![1, 0], ![1, 1]] |> Function.uncurry,
      ![![some A, none], ![some A, some A]] |> Function.uncurry⟩ := by decide
-- The closed formula, at the captured vertex.
example : (captureBoard.play (grid 2 2) A (0, 0) [(0, 0), (0, 1)]).owner (0, 1) = none :=
  (owner_fireAll_addChip (by decide) (by decide) _).trans (by decide)

/-! ### Beyond a stable board

From an unstable board, another player's vertex may fire during a move: on `K₂`, `B`'s chip at
`1` is already unstable when `A` adds a chip at `0`, and `1` fires as `B`'s. -/

/-- On `K₂`, an unstable chip of `B` at `1`. -/
def unstableBoard : Board Player (Fin 2) := ⟨![0, 1], ![none, some B]⟩

example : ¬ Stable K₂ unstableBoard.chips := by decide
example : Legal K₂ (unstableBoard.addChip A 0).chips [1] ∧
    ((unstableBoard.addChip A 0).fireAll K₂ []).owner 1 = some B := by decide


end ChainReaction
