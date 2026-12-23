module

public import Mathlib.Combinatorics.SimpleGraph.Prod
public import Mathlib.Combinatorics.SimpleGraph.Hasse
public import Mathlib.Combinatorics.SimpleGraph.Finite

/-!
# Graphs

Chain Reaction is played on a finite connected graph. We use Mathlib's graphs: a board is a
`G : SimpleGraph V` on a finite vertex type, with decidable equality and adjacency,

  `[Fintype V] [DecidableEq V] [DecidableRel G.Adj]`,

and the *threshold* of a vertex `v` (the number of chips at which it becomes unstable) is its
degree `G.degree v`, its number of neighbours. See `docs/glossary.md` for the terminology.

The game is usually played on a grid. The `m × n` grid is the box product of two paths,
`pathGraph m □ pathGraph n`, on the cells `Fin m × Fin n` (row, column): two cells are adjacent
when they lie in the same row in neighbouring columns, or in the same column in neighbouring rows
(`grid_adj`). Being a box product of connected graphs, a nonempty grid is connected
(`grid_connected`), and its cells have between two and four neighbours.

The rules ask for a connected graph with at least two vertices. On such a graph every threshold
is at least one (`degree_pos_of_connected`): no vertex is unstable without chips.
-/

@[expose] public section

namespace ChainReaction

open SimpleGraph

/-- The `m × n` grid graph on the cells `Fin m × Fin n` (row, column): the box product of the
path on `m` vertices (the rows) and the path on `n` vertices (the columns).

It is a `def` rather than an `abbrev`, so that instance search sees `grid m n` and uses the
decidable adjacency below, rather than looking through the box product. -/
def grid (m n : ℕ) : SimpleGraph (Fin m × Fin n) :=
  pathGraph m □ pathGraph n

variable {m n : ℕ}

/-- Two cells of a grid are adjacent iff they lie in the same row and their columns differ by
one, or in the same column and their rows differ by one. -/
theorem grid_adj {x y : Fin m × Fin n} :
    (grid m n).Adj x y ↔
      x.1 = y.1 ∧ ((x.2 : ℕ) + 1 = y.2 ∨ (y.2 : ℕ) + 1 = x.2) ∨
      x.2 = y.2 ∧ ((x.1 : ℕ) + 1 = y.1 ∨ (y.1 : ℕ) + 1 = x.1) := by
  simp only [grid, boxProd_adj, pathGraph_adj]
  tauto

/-- Adjacency in a grid is decidable, by the characterisation `grid_adj` (which evaluates well,
so that degrees on concrete grids can be computed by `decide`). -/
instance (m n : ℕ) : DecidableRel (grid m n).Adj :=
  fun _ _ => decidable_of_iff _ grid_adj.symm

/-- A grid with at least one row and one column is connected. -/
theorem grid_connected : (grid m n).Connected ↔ m ≠ 0 ∧ n ≠ 0 := by
  simp [grid]

/-- The degree of a cell in a grid is the sum of its degrees in the row path and in the column
path. -/
theorem grid_degree (x : Fin m × Fin n) :
    (grid m n).degree x = (pathGraph m).degree x.1 + (pathGraph n).degree x.2 := by
  convert degree_boxProd (G := pathGraph m) (H := pathGraph n) x
  rfl

/-- A vertex of a path has at most two neighbours. -/
private theorem pathGraph_degree_le_two (v : Fin n) : (pathGraph n).degree v ≤ 2 := by
  rw [← card_neighborFinset_eq_degree, neighborFinset_eq_filter]
  calc (Finset.univ.filter ((pathGraph n).Adj v)).card
      ≤ (Finset.univ.filter fun w : Fin n => (w : ℕ) = v + 1 ∨ (w : ℕ) + 1 = v).card :=
        Finset.card_le_card fun w => by simp [pathGraph_adj]; omega
    _ ≤ (Finset.univ.filter fun w : Fin n => (w : ℕ) = v + 1).card +
        (Finset.univ.filter fun w : Fin n => (w : ℕ) + 1 = v).card := by
        rw [Finset.filter_or]; exact Finset.card_union_le _ _
    _ ≤ 1 + 1 := by
        gcongr <;> exact Finset.card_le_one.mpr fun a ha b hb => by
          simp only [Finset.mem_filter] at ha hb; omega

/-- A cell of a grid has at most four neighbours. -/
theorem grid_degree_le_four (x : Fin m × Fin n) : (grid m n).degree x ≤ 4 := by
  have := pathGraph_degree_le_two x.1
  have := pathGraph_degree_le_two x.2
  rw [grid_degree]
  omega

/-- On a connected graph with at least two vertices, every vertex has positive degree: its
threshold is at least one. -/
theorem degree_pos_of_connected {V : Type*} [Fintype V] [Nontrivial V] {G : SimpleGraph V}
    [DecidableRel G.Adj] (hG : G.Connected) (u : V) : 0 < G.degree u :=
  hG.preconnected.degree_pos_of_nontrivial u

end ChainReaction

/-! ## Examples -/

namespace ChainReaction

open SimpleGraph

-- On a 3×3 grid: corners have degree 2, edge cells 3, the centre 4.
example : (grid 3 3).degree (0, 0) = 2 := by decide
example : (grid 3 3).degree (0, 1) = 3 := by decide
example : (grid 3 3).degree (1, 1) = 4 := by decide

-- Kernel-checked: no cell of a 3×4 grid has more than four neighbours (`grid_degree_le_four`
-- in general), and some has exactly four.
example : ∀ x, (grid 3 4).degree x ≤ 4 := by decide
example : ∃ x, (grid 3 4).degree x = 4 := by decide

-- Neighbouring cells, and cells that are not: diagonal neighbours, and the two ends of a row.
example : (grid 3 4).Adj (1, 2) (1, 3) ∧ (grid 3 4).Adj (1, 2) (2, 2) := by decide
example : ¬ (grid 3 4).Adj (1, 2) (2, 3) ∧ ¬ (grid 3 4).Adj (0, 0) (0, 3) := by decide

-- The usual board is connected; a grid without cells is not (connected graphs are nonempty).
example : (grid 6 9).Connected := grid_connected.mpr (by decide)
example : ¬ (grid 0 3).Connected := by simp [grid_connected]

-- Every threshold of a connected graph with two or more vertices is positive; a lone vertex has
-- threshold zero (the graph is connected, but not nontrivial).
example (u : Fin 2) : 0 < (⊤ : SimpleGraph (Fin 2)).degree u :=
  degree_pos_of_connected connected_top u
example : (⊤ : SimpleGraph (Fin 1)).Connected ∧ (⊤ : SimpleGraph (Fin 1)).degree 0 = 0 :=
  ⟨connected_top, by decide⟩

end ChainReaction
