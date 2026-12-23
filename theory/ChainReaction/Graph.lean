module

-- Mathlib's graphs are to replace `Graph` below (see the `lean-graphs` item in the devlog).
public import Mathlib.Combinatorics.SimpleGraph.Basic

/-!
# Graphs

Chain Reaction is played on a finite graph. A vertex is unstable once it holds at least as many
chips as it has neighbours: the degree of a vertex is its *threshold*. See `docs/glossary.md`
for the terminology.

Vertices are `Fin g.size`, and each vertex carries an explicit list of neighbours.
-/

@[expose] public section

namespace ChainReaction

/-- A finite graph on the vertices `Fin size`, given by adjacency lists. -/
structure Graph where
  /-- Number of vertices. -/
  size : Nat
  /-- The neighbours of each vertex. -/
  adj : Fin size → List (Fin size)

namespace Graph

/-- The degree of a vertex: its number of neighbours, which is also its threshold. -/
def degree (g : Graph) (v : Fin g.size) : Nat :=
  (g.adj v).length

/-- The `rows × cols` grid graph. The cell in row `r` and column `c` is vertex `r * cols + c`,
and it is adjacent to the cells directly above, below, left and right of it. -/
def grid (rows cols : Nat) : Graph where
  size := rows * cols
  adj v :=
    let r := v.val / cols
    let c := v.val % cols
    let up := if r > 0 then [(r - 1, c)] else []
    let down := [(r + 1, c)]
    let left := if c > 0 then [(r, c - 1)] else []
    let right := [(r, c + 1)]
    (up ++ down ++ left ++ right).filterMap fun (r', c') =>
      if h : r' < rows ∧ c' < cols ∧ r' * cols + c' < rows * cols then
        some ⟨r' * cols + c', h.2.2⟩
      else
        none

end Graph

end ChainReaction

/-! ## Examples -/

namespace ChainReaction.Graph

-- On a 3×3 grid: corners have degree 2, edge cells 3, the centre 4.
#guard (grid 3 3).degree ⟨0, by decide⟩ == 2
#guard (grid 3 3).degree ⟨1, by decide⟩ == 3
#guard (grid 3 3).degree ⟨4, by decide⟩ == 4

-- Kernel-checked: no cell of a 3×4 grid has more than four neighbours.
example : ∀ v, (grid 3 4).degree v ≤ 4 := by decide

end ChainReaction.Graph

end
