//! Graphs on which Chain Reaction is played.
//!
//! A vertex is unstable once it holds at least as many chips as it has neighbours: the degree of a
//! vertex is its threshold. See `docs/glossary.md` for the terminology.

/// A finite, undirected graph without self-loops.
///
/// Laws, checked by property tests for every implementation:
///
/// - *symmetry:* `u` is a neighbour of `v` if and only if `v` is a neighbour of `u`;
/// - *irreflexivity:* no vertex is its own neighbour;
/// - *closure:* every neighbour of a vertex is itself among [`Graph::vertices`].
pub trait Graph {
    /// The type of vertices.
    type Vertex: Copy + Eq;

    /// Every vertex of the graph, each exactly once.
    fn vertices(&self) -> impl Iterator<Item = Self::Vertex>;

    /// The neighbours of a vertex, each exactly once.
    fn neighbours(&self, v: Self::Vertex) -> impl Iterator<Item = Self::Vertex>;

    /// The degree of a vertex: its number of neighbours, which is also its threshold.
    fn degree(&self, v: Self::Vertex) -> usize {
        self.neighbours(v).count()
    }
}

/// The `rows × cols` grid graph: each cell is adjacent to the cells directly above, below, left
/// and right of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    rows: usize,
    cols: usize,
}

/// A cell of a particular [`Grid`]. Only [`Grid::cell`] creates one, so it is always in bounds
/// for the grid that made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cell {
    row: usize,
    col: usize,
}

impl Cell {
    /// The cell's row, counted from the top, starting at 0.
    #[must_use]
    pub fn row(self) -> usize {
        self.row
    }

    /// The cell's column, counted from the left, starting at 0.
    #[must_use]
    pub fn col(self) -> usize {
        self.col
    }
}

/// The four directions in which a cell of a grid has neighbours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    const ALL: [Self; 4] = [Self::Up, Self::Down, Self::Left, Self::Right];

    /// The change in row and column of one step in this direction.
    fn offset(self) -> (isize, isize) {
        match self {
            Self::Up => (-1, 0),
            Self::Down => (1, 0),
            Self::Left => (0, -1),
            Self::Right => (0, 1),
        }
    }
}

impl Grid {
    /// The grid with the given numbers of rows and columns.
    #[must_use]
    pub fn new(rows: usize, cols: usize) -> Self {
        Self { rows, cols }
    }

    /// The number of rows.
    #[must_use]
    pub fn rows(self) -> usize {
        self.rows
    }

    /// The number of columns.
    #[must_use]
    pub fn cols(self) -> usize {
        self.cols
    }

    /// The cell at the given row and column, if it lies within the grid.
    #[must_use]
    pub fn cell(self, row: usize, col: usize) -> Option<Cell> {
        (row < self.rows && col < self.cols).then_some(Cell { row, col })
    }

    /// The cell one step from `cell` in `direction`, if it lies within the grid.
    fn step(self, cell: Cell, direction: Direction) -> Option<Cell> {
        let (dr, dc) = direction.offset();
        self.cell(
            cell.row.checked_add_signed(dr)?,
            cell.col.checked_add_signed(dc)?,
        )
    }
}

impl Graph for Grid {
    type Vertex = Cell;

    fn vertices(&self) -> impl Iterator<Item = Cell> {
        let cols = self.cols;
        (0..self.rows).flat_map(move |row| (0..cols).map(move |col| Cell { row, col }))
    }

    fn neighbours(&self, cell: Cell) -> impl Iterator<Item = Cell> {
        let grid = *self;
        Direction::ALL
            .into_iter()
            .filter_map(move |direction| grid.step(cell, direction))
    }
}

#[cfg(test)]
mod tests {
    use super::{Graph, Grid};
    use proptest::prelude::*;

    /// Checks the laws of [`Graph`] on one graph.
    fn graph_laws<G: Graph>(g: &G) -> Result<(), TestCaseError> {
        let vertices: Vec<G::Vertex> = g.vertices().collect();
        for &v in &vertices {
            for u in g.neighbours(v) {
                prop_assert!(u != v, "a vertex is its own neighbour");
                prop_assert!(vertices.contains(&u), "a neighbour is not a vertex");
                prop_assert!(
                    g.neighbours(u).any(|w| w == v),
                    "adjacency is not symmetric"
                );
            }
        }
        Ok(())
    }

    proptest! {
        #[test]
        fn grids_are_graphs(rows in 0usize..8, cols in 0usize..8) {
            graph_laws(&Grid::new(rows, cols))?;
        }

        /// Handshake lemma: the degrees add up to twice the number of edges, and a grid has
        /// `rows·(cols−1)` horizontal and `cols·(rows−1)` vertical edges.
        #[test]
        fn grid_degrees_sum_to_twice_the_edges(rows in 1usize..12, cols in 1usize..12) {
            let g = Grid::new(rows, cols);
            let degree_sum: usize = g.vertices().map(|v| g.degree(v)).sum();
            prop_assert_eq!(degree_sum, 2 * (rows * (cols - 1) + cols * (rows - 1)));
        }
    }
}
