module

public import ChainReaction.Owners
public import ChainReaction.TurnBound

/-!
# Games and the turn bound

A *game* is a sequence of moves from the empty board (`Board.Plays`, `Board.playAll`): each move
is a player, the vertex where they add a chip, and a firing sequence that stabilizes the board
(`Board.IsMove`). The order of firing inside a move does not matter (`Board.play_eq_of_isMove`),
so a game is determined by its players and vertices; the firing sequences only witness that each
stabilization ends. The turn order (players alternate, and a player who cannot add a chip is
skipped) is not part of `Board.Plays`: the results here hold for any order.

**Each move adds one chip** (`Board.total_play`): legal firing conserves chips. So after `t` moves
from the empty board there are exactly `t` chips (`Board.Plays.total_playAll_empty`), and every
board between moves is stable (`Board.Plays.stable_playAll`) and well formed
(`Board.Plays.wellFormed_playAll`).

**The turn bound.** A stable board holds at most `2m - n` chips, where `m` is the number of edges
and `n` the number of vertices (`total_add_card_le_of_stable`). Hence, on a graph without
isolated vertices (such as a connected graph with two or more vertices):

* no game has more than `2m - n` moves (`Board.Plays.length_add_card_le`), and
* after `2m - n` moves, every next move diverges, whoever makes it and wherever
  (`Board.Plays.diverges_addChip`, which needs no hypothesis on the graph).

This bounds when an endless stabilization can start: by move `2m - n + 1` at the latest, and
possibly earlier (examples in `ChainReaction.TurnBound` and `ChainReaction.Divergence`). It does
not show that the game gets that far: that some player can always add a chip
(thm-someone-can-place in the devlog) is still open, so a game might a priori end earlier because
no player can move.
-/

@[expose] public section

namespace ChainReaction

open Finset SimpleGraph

variable {P V : Type*} [Fintype V] [DecidableEq V] (G : SimpleGraph V) [DecidableRel G.Adj]

/-- The moves of a game: the player, the vertex where they add a chip, and the firing sequence
that stabilizes the board. -/
abbrev GameMove (P V : Type*) := P × V × List V

namespace Board

/-- A sequence of moves is played legally from `b` when each is a legal move on the board the
previous moves leave. -/
def Plays : Board P V → List (GameMove P V) → Prop
  | _, [] => True
  | b, (p, v, vs) :: ms => b.IsMove G p v vs ∧ (b.play G p v vs).Plays ms

/-- Whether a sequence of moves is played legally is decidable. -/
instance decidablePlays [DecidableEq P] :
    ∀ (b : Board P V) (ms : List (GameMove P V)), Decidable (b.Plays G ms)
  | _, [] => inferInstanceAs (Decidable True)
  | b, (p, v, vs) :: ms =>
    have := decidablePlays (b.play G p v vs) ms
    inferInstanceAs (Decidable (_ ∧ _))

/-- The board after a sequence of moves. -/
def playAll (b : Board P V) (ms : List (GameMove P V)) : Board P V :=
  ms.foldl (fun b m => b.play G m.1 m.2.1 m.2.2) b

variable {G}

/-- No moves are always played legally. -/
@[simp, grind .] theorem plays_nil (b : Board P V) : b.Plays G [] := trivial

/-- A sequence of moves is played legally iff its first move is legal and the rest are played
legally after it. -/
@[simp, grind =] theorem plays_cons {b : Board P V} {p : P} {v : V} {vs : List V}
    {ms : List (GameMove P V)} :
    b.Plays G ((p, v, vs) :: ms) ↔ b.IsMove G p v vs ∧ (b.play G p v vs).Plays G ms := .rfl

/-- No moves leave the board alone. -/
@[simp, grind =] theorem playAll_nil (b : Board P V) : b.playAll G [] = b := rfl

/-- The board after `m :: ms` is the board after `ms`, played after `m`. -/
@[simp, grind =] theorem playAll_cons (b : Board P V) (p : P) (v : V) (vs : List V)
    (ms : List (GameMove P V)) :
    b.playAll G ((p, v, vs) :: ms) = (b.play G p v vs).playAll G ms := rfl

/-! ## Each move adds one chip -/

/-- Adding a chip adds one chip in all. -/
@[simp] theorem total_addChip (b : Board P V) (p : P) (v : V) :
    (b.addChip p v).chips.total = b.chips.total + 1 := by
  simp [addChip, Configuration.total, sum_add_distrib]

/-- During a move, after any legal sequence, the board holds one chip more than before. -/
theorem total_fireAll_addChip {b : Board P V} {p : P} {v : V} {vs : List V}
    (hl : Legal G (b.addChip p v).chips vs) :
    ((b.addChip p v).fireAll G vs).chips.total = b.chips.total + 1 := by
  rw [chips_fireAll, total_fireAll hl, total_addChip]

/-- **Each move adds one chip.** -/
theorem total_play {b : Board P V} {p : P} {v : V} {vs : List V} (h : b.IsMove G p v vs) :
    (b.play G p v vs).chips.total = b.chips.total + 1 :=
  total_fireAll_addChip h.2.1

/-- A board after a legal move is stable. -/
theorem stable_play {b : Board P V} {p : P} {v : V} {vs : List V} (h : b.IsMove G p v vs) :
    Stable G (b.play G p v vs).chips := by
  simpa [play] using h.2.2

/-! ## Games -/

namespace Plays

/-- After legal moves, the board holds one chip more per move. -/
theorem total_playAll {b : Board P V} {ms : List (GameMove P V)} (h : b.Plays G ms) :
    (b.playAll G ms).chips.total = b.chips.total + ms.length := by
  induction ms generalizing b with
  | nil => simp
  | cons m ms ih =>
    obtain ⟨p, v, vs⟩ := m
    rw [plays_cons] at h
    rw [playAll_cons, ih h.2, total_play h.1, List.length_cons]
    omega

/-- **After `t` moves from the empty board there are `t` chips.** -/
theorem total_playAll_empty {ms : List (GameMove P V)} (h : (empty : Board P V).Plays G ms) :
    ((empty : Board P V).playAll G ms).chips.total = ms.length := by
  simpa [Configuration.total] using h.total_playAll

/-- Legal moves from a stable board leave a stable board. -/
theorem stable_playAll {b : Board P V} {ms : List (GameMove P V)} (h : b.Plays G ms)
    (hs : Stable G b.chips) : Stable G (b.playAll G ms).chips := by
  induction ms generalizing b with
  | nil => simpa using hs
  | cons m ms ih =>
    obtain ⟨p, v, vs⟩ := m
    rw [plays_cons] at h
    exact ih h.2 (stable_play h.1)

/-- Legal moves from a stable, well-formed board leave a well-formed board. -/
theorem wellFormed_playAll {b : Board P V} {ms : List (GameMove P V)} (h : b.Plays G ms)
    (hs : Stable G b.chips) (hwf : b.WellFormed) : (b.playAll G ms).WellFormed := by
  induction ms generalizing b with
  | nil => simpa using hwf
  | cons m ms ih =>
    obtain ⟨p, v, vs⟩ := m
    rw [plays_cons] at h
    exact ih h.2 (stable_play h.1) (hwf.fireAll_addChip hs h.1.2.1)

/-! ## The turn bound -/

/-- Legal moves from a stable board number at most `2m - n` minus the chips it started with. -/
theorem total_add_length_add_card_le {b : Board P V} {ms : List (GameMove P V)}
    (h : b.Plays G ms) (hs : Stable G b.chips) :
    b.chips.total + ms.length + Fintype.card V ≤ 2 * #G.edgeFinset := by
  rw [← h.total_playAll]
  exact total_add_card_le_of_stable (h.stable_playAll hs)

/-- **The turn bound.** On a graph without isolated vertices, a game has at most `2m - n`
moves. -/
theorem length_add_card_le (hdeg : ∀ u, 0 < G.degree u) {ms : List (GameMove P V)}
    (h : (empty : Board P V).Plays G ms) : ms.length + Fintype.card V ≤ 2 * #G.edgeFinset := by
  simpa [Configuration.total] using h.total_add_length_add_card_le (stable_empty_chips hdeg)

/-- **The turn bound, as divergence.** After `2m - n` moves, every next move diverges, whoever
makes it and wherever. -/
theorem diverges_addChip {ms : List (GameMove P V)}
    (h : (empty : Board P V).Plays G ms) (hlen : 2 * #G.edgeFinset ≤ ms.length + Fintype.card V)
    (p : P) (v : V) : Diverges G (((empty : Board P V).playAll G ms).addChip p v).chips :=
  diverges_of_lt_total (by rw [total_addChip, h.total_playAll_empty]; omega)

end Plays

end Board

end ChainReaction

/-! ## Examples -/

namespace ChainReaction

open SimpleGraph Board Player

/-! ### Legal and illegal games on the 2 × 2 grid

Four edges and four cells: `2m - n = 4`, threshold two everywhere. `B` may not add a chip at a
vertex of `A`. In the game below each player takes an empty cell in turn; after four moves the
board holds `2m - n = 4` chips, one per cell, and the next move diverges, wherever it is made. -/

example : ¬ empty.Plays (grid 2 2) [(A, (0, 0), []), (B, (0, 0), [])] := by decide

/-- Four moves on the 2 × 2 grid, each at an empty cell. -/
def fourMoves : List (GameMove Player (Fin 2 × Fin 2)) :=
  [(A, (0, 0), []), (B, (1, 1), []), (A, (0, 1), []), (B, (1, 0), [])]

example : empty.Plays (grid 2 2) fourMoves ∧
    (empty.playAll (grid 2 2) fourMoves).chips = fun _ => 1 := by decide
example (p : Player) (v : Fin 2 × Fin 2) :
    Diverges (grid 2 2) ((empty.playAll (grid 2 2) fourMoves).addChip p v).chips :=
  Plays.diverges_addChip (by decide) (by decide) p v
-- So no fifth move stabilizes.
example (m : GameMove Player (Fin 2 × Fin 2)) :
    ¬ empty.Plays (grid 2 2) (fourMoves ++ [m]) := fun h => by
  have := Plays.length_add_card_le (by decide) h
  have : (grid 2 2).edgeFinset.card = 4 := by decide
  simp [fourMoves] at *
  omega

/-! ### The smallest board

On `K₂`, `2m - n = 0`: no move stabilizes, and the first move diverges. -/

example (p : Player) (v : Fin 2) : Diverges K₂ ((empty : Board Player (Fin 2)).addChip p v).chips :=
  Plays.diverges_addChip (ms := []) trivial (by decide) p v

/-! ### An isolated vertex

The turn bound needs every threshold positive. On a single vertex, of threshold zero, the empty
game is legal, yet `0 + n ≤ 2m` fails. -/

example : (empty : Board Player (Fin 1)).Plays ⊥ [] ∧
    ¬ ([] : List (GameMove Player (Fin 1))).length + Fintype.card (Fin 1) ≤
      2 * (⊥ : SimpleGraph (Fin 1)).edgeFinset.card := ⟨trivial, by simp⟩

end ChainReaction
