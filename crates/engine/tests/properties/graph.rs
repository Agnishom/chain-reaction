//! The laws of `Graph` for every implementation, the shapes of the hexagonal grid and of induced
//! subgraphs, and what `ConnectedGraph` accepts.

use std::collections::BTreeSet;
use std::fmt::Debug;

use chain_reaction_engine::graph::{
    AdjacencyGraph, Cell, ConnectedGraph, Graph, GraphError, Grid, HexGrid, Induced, NotAVertex,
};
use proptest::collection::vec;
use proptest::prelude::*;

use crate::support::{arbitrary_graphs, connected_graphs, grids};

/// Checks the laws of [`Graph`] on one graph; `others` are values of the vertex type that may or
/// may not be vertices, for the containment law.
fn graph_laws<G: Graph>(
    g: &G,
    others: impl IntoIterator<Item = G::Vertex>,
) -> Result<(), TestCaseError> {
    let vertices: Vec<G::Vertex> = g.vertices().collect();
    let set: BTreeSet<G::Vertex> = vertices.iter().copied().collect();
    prop_assert_eq!(set.len(), vertices.len(), "a vertex is listed twice");
    for &v in &vertices {
        prop_assert!(g.contains(v), "a vertex is not contained");
        let neighbours: Vec<G::Vertex> = g.neighbours(v).collect();
        let distinct: BTreeSet<G::Vertex> = neighbours.iter().copied().collect();
        prop_assert_eq!(
            distinct.len(),
            neighbours.len(),
            "a neighbour is listed twice"
        );
        prop_assert_eq!(g.degree(v), neighbours.len());
        for &u in &neighbours {
            prop_assert!(u != v, "a vertex is its own neighbour");
            prop_assert!(set.contains(&u), "a neighbour is not a vertex");
            prop_assert!(
                g.neighbours(u).any(|w| w == v),
                "adjacency is not symmetric"
            );
        }
    }
    for v in others {
        prop_assert_eq!(g.contains(v), set.contains(&v), "containment law");
    }
    Ok(())
}

/// Cells of a `rows × cols` array of cells and of the two rows and columns beyond it, some of
/// them outside it.
fn cells_around(rows: usize, cols: usize) -> Vec<Cell> {
    Grid::new(rows + 2, cols + 2).vertices().collect()
}

/// The subgraphs of `graph` induced by any of its sets of vertices.
fn induced<G: Graph + Clone + Debug>(graph: G) -> impl Strategy<Value = Induced<G>> {
    let vertices: Vec<G::Vertex> = graph.vertices().collect();
    vec(any::<bool>(), vertices.len()).prop_map(move |keep| {
        let kept = vertices
            .iter()
            .zip(keep)
            .filter(|&(_, keep)| keep)
            .map(|(&v, _)| v)
            .collect();
        Induced::new(graph.clone(), kept).unwrap()
    })
}

/// Subgraphs of square grids of at most `max` rows and columns.
fn induced_grids(max: usize) -> impl Strategy<Value = Induced<Grid>> {
    (0..=max, 0..=max).prop_flat_map(|(rows, cols)| induced(Grid::new(rows, cols)))
}

/// Subgraphs of hexagonal grids of at most `max` rows and columns.
fn induced_hex_grids(max: usize) -> impl Strategy<Value = Induced<HexGrid>> {
    (0..=max, 0..=max).prop_flat_map(|(rows, cols)| induced(HexGrid::new(rows, cols)))
}

/// Whether `u` and `v` are adjacent in `g`.
fn adjacent<G: Graph>(g: &G, u: G::Vertex, v: G::Vertex) -> bool {
    g.neighbours(u).any(|w| w == v)
}

/// The degrees of the cells of a graph on cells, row by row, as a picture.
fn degrees<G: Graph<Vertex = Cell>>(g: &G, rows: usize, cols: usize) -> Vec<Vec<Option<usize>>> {
    let all = Grid::new(rows, cols);
    (0..rows)
        .map(|row| {
            (0..cols)
                .map(|col| {
                    let cell = all.cell(row, col).unwrap();
                    g.contains(cell).then(|| g.degree(cell))
                })
                .collect()
        })
        .collect()
}

/// Nodes of a graph with three more vertices, some of them outside `graph`.
fn nodes_around(graph: &AdjacencyGraph) -> Vec<<AdjacencyGraph as Graph>::Vertex> {
    AdjacencyGraph::new(graph.vertices().count() + 3, [])
        .unwrap()
        .vertices()
        .collect()
}

/// Whether a graph is connected, by the transitive closure of its adjacency relation
/// (Floyd–Warshall), independently of `ConnectedGraph`.
fn connected_by_closure(g: &AdjacencyGraph) -> bool {
    let n = g.vertices().count();
    let mut reach: Vec<Vec<bool>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| i == j || g.neighbours(g.node(i).unwrap()).any(|u| u.index() == j))
                .collect()
        })
        .collect();
    for k in 0..n {
        for i in 0..n {
            for j in 0..n {
                reach[i][j] = reach[i][j] || (reach[i][k] && reach[k][j]);
            }
        }
    }
    reach.iter().all(|row| row.iter().all(|&r| r))
}

proptest! {
    #[test]
    fn grids_are_graphs(rows in 0usize..8, cols in 0usize..8) {
        let grid = Grid::new(rows, cols);
        graph_laws(&grid, cells_around(rows, cols))?;
    }

    #[test]
    fn hex_grids_are_graphs(rows in 0usize..8, cols in 0usize..8) {
        graph_laws(&HexGrid::new(rows, cols), cells_around(rows, cols))?;
    }

    #[test]
    fn induced_grids_are_graphs(g in induced_grids(7)) {
        graph_laws(&g, cells_around(g.graph().rows(), g.graph().cols()))?;
    }

    #[test]
    fn induced_hex_grids_are_graphs(g in induced_hex_grids(7)) {
        graph_laws(&g, cells_around(g.graph().rows(), g.graph().cols()))?;
    }

    #[test]
    fn induced_adjacency_graphs_are_graphs(
        g in arbitrary_graphs(8).prop_flat_map(induced),
    ) {
        graph_laws(&g, nodes_around(g.graph()))?;
    }

    #[test]
    fn adjacency_graphs_are_graphs(g in arbitrary_graphs(8)) {
        graph_laws(&g, nodes_around(&g))?;
    }

    #[test]
    fn connected_grids_are_graphs(g in grids(8)) {
        graph_laws(&g, cells_around(g.graph().rows(), g.graph().cols()))?;
    }

    #[test]
    fn connected_adjacency_graphs_are_graphs(g in connected_graphs(10)) {
        graph_laws(&g, nodes_around(g.graph()))?;
    }

    /// Handshake lemma: the degrees add up to twice the number of edges, and a grid has
    /// `rows·(cols−1)` horizontal and `cols·(rows−1)` vertical edges.
    #[test]
    fn grid_degrees_sum_to_twice_the_edges(rows in 1usize..12, cols in 1usize..12) {
        let g = Grid::new(rows, cols);
        let degree_sum: usize = g.vertices().map(|v| g.degree(v)).sum();
        prop_assert_eq!(degree_sum, 2 * (rows * (cols - 1) + cols * (rows - 1)));
    }

    /// Two cells of a hexagonal grid are adjacent exactly when their hexagons share a side, that
    /// is, when their centres are one cell width apart. Measured in half cell widths, the centre
    /// of the cell in row `r` and column `c` lies `2c + (r mod 2)` across (odd rows are shifted
    /// right by half a cell) and `r·√3` down, so the squared distance between two centres is
    /// `dx² + 3·dr²`, which is 4 exactly at unit distance.
    #[test]
    fn hex_cells_are_adjacent_exactly_at_unit_distance(rows in 0usize..8, cols in 0usize..8) {
        let g = HexGrid::new(rows, cols);
        let across = |cell: Cell| 2 * cell.col() + cell.row() % 2;
        for u in g.vertices() {
            for v in g.vertices() {
                let dx = across(u).abs_diff(across(v));
                let dr = u.row().abs_diff(v.row());
                prop_assert_eq!(adjacent(&g, u, v), dx * dx + 3 * dr * dr == 4, "{:?} {:?}", u, v);
            }
        }
    }

    /// Handshake lemma: a hexagonal grid has `rows·(cols−1)` edges within rows, and `2·cols − 1`
    /// between each pair of adjacent rows (each cell of the upper row touches two cells below,
    /// but one cell at the end of the row touches only one).
    #[test]
    fn hex_grid_degrees_sum_to_twice_the_edges(rows in 1usize..12, cols in 1usize..12) {
        let g = HexGrid::new(rows, cols);
        let degree_sum: usize = g.vertices().map(|v| g.degree(v)).sum();
        prop_assert_eq!(degree_sum, 2 * (rows * (cols - 1) + (rows - 1) * (2 * cols - 1)));
    }

    /// Away from the border, every cell of a hexagonal grid has six neighbours.
    #[test]
    fn interior_hex_cells_have_six_neighbours(rows in 0usize..10, cols in 0usize..10) {
        let g = HexGrid::new(rows, cols);
        for cell in g.vertices() {
            let inside = |i: usize, n: usize| 0 < i && i + 1 < n;
            let interior = inside(cell.row(), rows) && inside(cell.col(), cols);
            if interior {
                prop_assert_eq!(g.degree(cell), 6);
            }
        }
    }

    /// An induced subgraph has the kept vertices, and two of them are adjacent exactly when they
    /// are adjacent in the whole graph.
    #[test]
    fn induced_subgraphs_keep_the_edges_between_kept_vertices(
        g in arbitrary_graphs(8).prop_flat_map(induced),
    ) {
        let kept: BTreeSet<_> = g.vertices().collect();
        let whole: BTreeSet<_> = g.graph().vertices().collect();
        prop_assert!(kept.is_subset(&whole));
        for &u in &kept {
            for &v in &kept {
                prop_assert_eq!(adjacent(&g, u, v), adjacent(g.graph(), u, v));
            }
        }
    }

    /// `Induced::new` accepts exactly the sets of vertices of the graph, and otherwise names the
    /// least value that is not a vertex.
    #[test]
    fn induced_accepts_exactly_sets_of_vertices(
        (rows, cols, kept) in (0usize..6, 0usize..6).prop_flat_map(|(rows, cols)| {
            let around = cells_around(rows, cols);
            let n = around.len();
            (Just(rows), Just(cols), proptest::sample::subsequence(around, 0..=n))
        }),
    ) {
        let grid = Grid::new(rows, cols);
        let kept: BTreeSet<Cell> = kept.into_iter().collect();
        let expected = kept
            .iter()
            .find(|&&cell| cell.row() >= rows || cell.col() >= cols)
            .map_or(Ok(()), |&vertex| Err(NotAVertex { vertex }));
        prop_assert_eq!(Induced::new(grid, kept).map(|_| ()), expected);
    }

    /// `Induced::without` keeps exactly the vertices of the graph that are not removed, whatever
    /// values are removed (vertices of the graph or not).
    #[test]
    fn induced_without_keeps_the_vertices_not_removed(
        (rows, cols, removed) in (0usize..6, 0usize..6).prop_flat_map(|(rows, cols)| {
            let around = cells_around(rows, cols);
            let n = around.len();
            (Just(rows), Just(cols), proptest::sample::subsequence(around, 0..=n))
        }),
    ) {
        let grid = Grid::new(rows, cols);
        let removed: BTreeSet<Cell> = removed.into_iter().collect();
        let g = Induced::without(grid, &removed);
        for cell in cells_around(rows, cols) {
            prop_assert_eq!(g.contains(cell), grid.contains(cell) && !removed.contains(&cell));
        }
        prop_assert_eq!(g.vertices().count(), grid.vertices().filter(|c| !removed.contains(c)).count());
    }

    /// `ConnectedGraph` accepts exactly the connected graphs with at least two vertices.
    #[test]
    fn connected_graph_accepts_exactly_connected_graphs(g in arbitrary_graphs(8)) {
        let expected = if g.vertices().count() < 2 {
            Err(GraphError::TooFewVertices)
        } else if connected_by_closure(&g) {
            Ok(())
        } else {
            Err(GraphError::Disconnected)
        };
        prop_assert_eq!(ConnectedGraph::new(g).map(|_| ()), expected);
    }

    /// Every grid with a row and a column is connected, so it is accepted exactly when it has two
    /// cells.
    #[test]
    fn connected_graph_accepts_grids_of_two_cells(rows in 0usize..7, cols in 0usize..7) {
        let expected = if rows * cols >= 2 { Ok(()) } else { Err(GraphError::TooFewVertices) };
        prop_assert_eq!(ConnectedGraph::new(Grid::new(rows, cols)).map(|_| ()), expected);
    }
}

/// The degrees of the corners, the edges and the interior of a hexagonal grid. Even rows are not
/// shifted, so their first cell touches one cell in each adjacent row and their last cell two;
/// odd rows are the other way round.
#[test]
fn hex_grid_degrees() {
    let g = HexGrid::new(4, 5);
    assert_eq!(
        degrees(&g, 4, 5),
        [
            [2, 4, 4, 4, 3],
            [5, 6, 6, 6, 3],
            [3, 6, 6, 6, 5],
            [3, 4, 4, 4, 2],
        ]
        .map(|row| row.map(Some).to_vec())
        .to_vec(),
    );
}

/// The degrees of a square grid with a hole: the cells next to the hole lose a neighbour.
#[test]
fn induced_degrees_next_to_a_hole() {
    let grid = Grid::new(4, 4);
    let hole = grid.cell(1, 1).unwrap();
    let g = Induced::new(grid, grid.vertices().filter(|&cell| cell != hole).collect()).unwrap();
    assert_eq!(
        degrees(&g, 4, 4),
        [
            [Some(2), Some(2), Some(3), Some(2)],
            [Some(2), None, Some(3), Some(3)],
            [Some(3), Some(3), Some(4), Some(3)],
            [Some(2), Some(3), Some(3), Some(2)],
        ],
    );
}

/// The 3 × 3 grid without its centre is a cycle of eight cells: every cell has two neighbours,
/// and the board is still connected.
#[test]
fn a_grid_without_its_centre_is_a_cycle() {
    let grid = Grid::new(3, 3);
    let centre = grid.cell(1, 1).unwrap();
    let g = Induced::new(
        grid,
        grid.vertices().filter(|&cell| cell != centre).collect(),
    )
    .unwrap();
    assert!(g.vertices().all(|cell| g.degree(cell) == 2));
    assert!(ConnectedGraph::new(g).is_ok());
}
