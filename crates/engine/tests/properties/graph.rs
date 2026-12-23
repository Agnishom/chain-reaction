//! The laws of `Graph` for every implementation, and what `ConnectedGraph` accepts.

use std::collections::BTreeSet;

use chain_reaction_engine::graph::{AdjacencyGraph, ConnectedGraph, Graph, GraphError, Grid};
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

/// Cells of a grid two rows and columns larger, some of them outside `grid`.
fn cells_around(grid: Grid) -> Vec<<Grid as Graph>::Vertex> {
    Grid::new(grid.rows() + 2, grid.cols() + 2)
        .vertices()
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
        graph_laws(&grid, cells_around(grid))?;
    }

    #[test]
    fn adjacency_graphs_are_graphs(g in arbitrary_graphs(8)) {
        graph_laws(&g, nodes_around(&g))?;
    }

    #[test]
    fn connected_grids_are_graphs(g in grids(8)) {
        graph_laws(&g, cells_around(*g.graph()))?;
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
