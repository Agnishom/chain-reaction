module

public import ChainReaction.Game
public import Mathlib.Algebra.BigOperators.Fin

/-!
# Counterexamples to two rules

Two rules that seem natural for ending the game are refuted here by concrete boards, checked by
the kernel (`decide`).

1. **"A loop in which every vertex has the same owner."** One proposed rule for a stabilization
   that never ends: if it enters a loop in which every vertex has the same owner, that owner
   wins, and otherwise the game is a draw. It misfires on the smallest board, `K₂` (the 1 × 2
   grid). The very first move diverges (`firstMoveK₂_diverges`), every chip on the board is the
   mover's, and yet at every moment one vertex is empty (`firstMoveK₂_owner`), so no state of the
   loop has every vertex owned by one player. The rule would call a draw a game that the mover
   has plainly won. (What is true is `Board.eventually_owner_eq`: every *chip* is the mover's.)

2. **"Once every vertex has the same owner, the game is over."** The devlog claimed: suppose every
   vertex is red on a stable board; then every vertex stays red and every other player is skipped
   for the rest of the game, so that ending the game there does not change the outcome. Both
   parts are false.
   * *A board on which every vertex is one player's need not stay so; another player may place
     again.* On the 3 × 3 grid, `allA` is a stable board on which every vertex is `A`'s, but `A`'s
     move at the corner `(0, 0)` stabilizes (after finitely many firings) to `afterCorner`, on
     which the opposite corner `(2, 2)` is empty, so `B` may add a chip there
     (`allA_move_corner`). The board `allA` is reached in an ordinary game (`allA_reachable`).
   * *Ending the game there can change the winner.* Continuing the same game, `B` adds a chip at
     `(2, 2)`, `A` one at `(0, 1)`, and `B` again at `(2, 2)`; this move of `B` diverges, so `B`
     wins under the rule that the mover wins an endless stabilization (`allA_then_B_wins`). Had
     the game ended at `allA`, `A` would have held every chip. (`A` plays badly here; the claim
     was about every game, not only well-played ones.)

The second example uses the uniqueness theorem `Board.play_eq_of_isMove`: one explicit
stabilizing sequence, checked by `decide`, determines the board after every stabilization.
-/

@[expose] public section

namespace ChainReaction

open SimpleGraph Board Player

/-! ## A loop with an empty vertex on `K₂` -/

section K₂

variable {P : Type*} (p : P)

/-- The first move on `K₂`: player `p` adds a chip at `0` on the empty board. -/
def firstMoveK₂ : Board P (Fin 2) := (empty : Board P (Fin 2)).addChip p 0

/-- The first move on `K₂` puts one chip at `0`. -/
theorem firstMoveK₂_chips : (firstMoveK₂ p).chips = ![1, 0] := by
  funext i; fin_cases i <;> rfl

-- The chip at `0` is `p`'s.
example : (firstMoveK₂ p).owner 0 = some p ∧ (firstMoveK₂ p).owner 1 = none := by
  simp [firstMoveK₂]

/-- The first move on `K₂` diverges: the chip passes back and forth forever. -/
theorem firstMoveK₂_diverges : Diverges K₂ (firstMoveK₂ p).chips :=
  firstMoveK₂_chips p ▸ diverges_of_fireAll_eq (vs := [0, 1]) (by simp) (by decide) (by decide)

/-- **The first move on `K₂`.** After any legal firing sequence of the first move, one vertex is
empty, and every chip on the board is `p`'s. So no board along the stabilization, which never
ends, has every vertex owned by one player. -/
theorem firstMoveK₂_owner {vs : List (Fin 2)} (hl : Legal K₂ (firstMoveK₂ p).chips vs) :
    (∃ u, ((firstMoveK₂ p).fireAll K₂ vs).owner u = none) ∧
      ∀ u, ((firstMoveK₂ p).fireAll K₂ vs).chips u ≠ 0 →
        ((firstMoveK₂ p).fireAll K₂ vs).owner u = some p := by
  have hdeg (u : Fin 2) : 0 < K₂.degree u := by decide +revert
  refine ⟨?_, fun u => owner_fireAll_addChip_empty hdeg hl⟩
  -- The single chip sits on one vertex, so the other one is empty.
  have htotal : (ChainReaction.fireAll K₂ (firstMoveK₂ p).chips vs).total = 1 := by
    rw [total_fireAll hl, firstMoveK₂_chips]; decide
  have hwf : ((firstMoveK₂ p).fireAll K₂ vs).WellFormed :=
    (wellFormed_empty (P := P)).fireAll_addChip (stable_empty_chips hdeg) hl
  simp only [Configuration.total, Fin.sum_univ_two] at htotal
  by_cases h : ChainReaction.fireAll K₂ (firstMoveK₂ p).chips vs 0 = 0
  · exact ⟨0, (hwf 0).mpr (by rwa [chips_fireAll])⟩
  · exact ⟨1, (hwf 1).mpr (by rw [chips_fireAll]; omega)⟩

/-- No board along the stabilization of the first move on `K₂` has every vertex owned by a
single player. -/
theorem firstMoveK₂_not_forall_owner {vs : List (Fin 2)} (hl : Legal K₂ (firstMoveK₂ p).chips vs)
    (q : P) : ¬ ∀ u, ((firstMoveK₂ p).fireAll K₂ vs).owner u = some q := fun h => by
  obtain ⟨u, hu⟩ := (firstMoveK₂_owner p hl).1
  simp [h u] at hu

-- In particular along the infinite alternating sequence `0, 1, 0, 1, …` of `legal_K₂_alternate`.
example (n : ℕ) : ¬ ∀ u,
    ((firstMoveK₂ p).fireAll K₂ ((List.range n).map alternate)).owner u = some p :=
  firstMoveK₂_not_forall_owner p
    (firstMoveK₂_chips p ▸ legal_K₂_alternate n) p

end K₂

-- The loop: after two firings the board is back where it started, owners included, with
-- vertex `1` empty.
example : (firstMoveK₂ A).fireAll K₂ [0, 1] = firstMoveK₂ A ∧
    (firstMoveK₂ A).owner 1 = none := by decide

/-! ## A board of one owner that does not stay so, on the 3 × 3 grid

Boards are written row by row, from the top. Corners have threshold two, edge cells three and the
centre four. -/

/-- A stable board of the 3 × 3 grid on which every vertex is `A`'s:
```
A1 A2 A1
A1 A1 A2
A1 A1 A1
``` -/
def allA : Board Player (Fin 3 × Fin 3) where
  chips := Function.uncurry ![![1, 2, 1], ![1, 1, 2], ![1, 1, 1]]
  owner := fun _ => some A

/-- The board after `A` adds a chip at the corner `(0, 0)` of `allA`; the corner `(2, 2)` is
empty:
```
A1 A1 A1
A2 A3 A1
A1 A2  ·
``` -/
def afterCorner : Board Player (Fin 3 × Fin 3) where
  chips := Function.uncurry ![![1, 1, 1], ![2, 3, 1], ![1, 2, 0]]
  owner := Function.uncurry ![![some A, some A, some A], ![some A, some A, some A],
    ![some A, some A, none]]

/-- The firings of `A`'s move at `(0, 0)` on `allA`: the corner fires, then the chain runs along
the top row and down the right column. -/
def cornerFirings : List (Fin 3 × Fin 3) := [(0, 0), (0, 1), (0, 2), (1, 2), (2, 2)]

/-- `allA` is a well-formed stable board on which every vertex is `A`'s, so that `B` cannot add a
chip anywhere. -/
theorem allA_spec : allA.WellFormed ∧ Stable (grid 3 3) allA.chips ∧
    (∀ u, allA.owner u = some A) ∧ ∀ u, ¬ allA.CanAdd B u := by
  decide

/-- **A board on which every vertex is one player's need not stay so.** On the stable board
`allA`, every vertex is `A`'s. `A` may add a chip at the corner `(0, 0)`, and the stabilization of
this move ends. Every stabilization ends on the board `afterCorner`, whatever the order of firing,
and there the corner `(2, 2)` is empty, so `B` may add a chip again. (This alone does not show
that ending the game at `allA` could change the winner; `allA_then_B_wins` does.) -/
theorem allA_move_corner :
    allA.IsMove (grid 3 3) A (0, 0) cornerFirings ∧
      (∀ vs, allA.IsMove (grid 3 3) A (0, 0) vs → allA.play (grid 3 3) A (0, 0) vs = afterCorner) ∧
      afterCorner.owner (2, 2) = none ∧ afterCorner.CanAdd B (2, 2) := by
  have hmove : allA.IsMove (grid 3 3) A (0, 0) cornerFirings := by decide
  refine ⟨hmove, fun vs hvs => ?_, by decide, by decide⟩
  rw [play_eq_of_isMove (by decide) hvs hmove]
  decide

/-! ### `allA` is reachable, and `B` can still win

A game is a sequence of moves, each a player, the vertex where they add a chip, and a firing
sequence that stabilizes the board (by `Board.play_eq_of_isMove`, any other stabilizing sequence
gives the same boards). The turn order is the usual one: `A` and `B` alternate, and a player who
cannot add a chip anywhere is skipped. In the game below the movers alternate `A`, `B`, …, `A`, so
no one is skipped (each mover could move, since each move is legal); after the eleventh move every
vertex is `A`'s, so `B` is skipped and it is `A`'s turn again: `allA_move_corner` follows. The
game then goes on, `B`, `A`, `B`, and `B`'s second move diverges (`allA_then_B_wins`). -/

/-- A game on the 3 × 3 grid from the empty board that reaches `allA`. -/
def gameToAllA : List (GameMove Player (Fin 3 × Fin 3)) :=
  [(A, (0, 2), []), (B, (2, 1), []), (A, (1, 2), []), (B, (0, 1), []), (A, (0, 2), [(0, 2)]),
    (B, (2, 1), []), (A, (1, 1), []), (B, (0, 2), []), (A, (1, 1), []), (B, (2, 2), []),
    (A, (0, 1), [(0, 1), (0, 2), (1, 2), (1, 1), (2, 1), (2, 2)])]

/-- **`allA` is reachable.** From the empty 3 × 3 board, `A` and `B` alternately make the eleven
legal moves of `gameToAllA`, which end on `allA`. -/
theorem allA_reachable :
    gameToAllA.map (·.1) = [A, B, A, B, A, B, A, B, A, B, A] ∧
      empty.Plays (grid 3 3) gameToAllA ∧ empty.playAll (grid 3 3) gameToAllA = allA := by
  decide

-- The last move of the game can be stabilized in other orders, with the same result.
example : (allA.addChip A (0, 0)).fireAll (grid 3 3) cornerFirings = afterCorner := by decide
example :
    let b := empty.playAll (grid 3 3) gameToAllA.dropLast
    b.IsMove (grid 3 3) A (0, 1) [(0, 1), (0, 2), (1, 2), (2, 2), (2, 1), (1, 1)] ∧
      b.play (grid 3 3) A (0, 1) [(0, 1), (0, 2), (1, 2), (2, 2), (2, 1), (1, 1)] = allA := by
  decide

/-- The game continues after `allA`: `B` is skipped, `A` moves at the corner `(0, 0)`, then `B`
at `(2, 2)`, then `A` at `(0, 1)`. -/
def gameAfterAllA : List (GameMove Player (Fin 3 × Fin 3)) :=
  gameToAllA ++ [(A, (0, 0), cornerFirings), (B, (2, 2), []), (A, (0, 1), [])]

/-- **Ending the game once every vertex is one player's can change the winner.** The game
`gameToAllA` reaches `allA`, where every vertex is `A`'s. It continues legally with the moves of
`A`, `B` and `A` in `gameAfterAllA` (each player could move, and `B` was skipped once). Then `B`
may add a chip at `(2, 2)`, and the stabilization of that move diverges: the legal sequence below
fires every vertex (`diverges_of_legal_of_forall_mem`). By the rules `B`, the mover, wins. -/
theorem allA_then_B_wins :
    (empty.playAll (grid 3 3) gameToAllA = allA ∧ ∀ u, allA.owner u = some A) ∧
      gameAfterAllA.map (·.1) = [A, B, A, B, A, B, A, B, A, B, A, A, B, A] ∧
      empty.Plays (grid 3 3) gameAfterAllA ∧
      (empty.playAll (grid 3 3) gameAfterAllA).CanAdd B (2, 2) ∧
      Diverges (grid 3 3) ((empty.playAll (grid 3 3) gameAfterAllA).addChip B (2, 2)).chips :=
  ⟨⟨allA_reachable.2.2, allA_spec.2.2.1⟩, by decide, by decide, by decide,
    diverges_of_legal_of_forall_mem
      (ys := [(2, 2), (2, 1), (1, 1), (0, 1), (0, 0), (0, 2), (1, 0), (1, 2), (2, 0)])
      (by decide) (by decide)⟩

end ChainReaction
