//! Graphs on which Chain Reaction is played.
//!
//! A vertex is unstable once it holds at least as many chips as it has neighbours: the degree of a
//! vertex is its threshold. See `docs/glossary.md` for the terminology.
//!
//! The rules need a connected graph with at least two vertices. [`ConnectedGraph`] establishes
//! this once, when the graph is built, so that nothing else checks it again.

use std::collections::BTreeSet;
use std::fmt::Debug;

/// A finite, undirected graph without self-loops.
///
/// Laws, checked by property tests for every implementation:
///
/// - *symmetry:* `u` is a neighbour of `v` if and only if `v` is a neighbour of `u`;
/// - *irreflexivity:* no vertex is its own neighbour;
/// - *closure:* every neighbour of a vertex is itself among [`Graph::vertices`];
/// - *no repeats:* [`Graph::vertices`] and [`Graph::neighbours`] list each vertex once;
/// - *containment:* [`Graph::contains`]`(v)` holds exactly when `v` is among
///   [`Graph::vertices`];
/// - *degree:* [`Graph::degree`]`(v)` is the number of neighbours of `v`.
///
/// A value of type `Vertex` need not be a vertex of a given graph (a cell of a large grid is not
/// a cell of a small one); [`Graph::contains`] tells.
pub trait Graph {
    /// The type of vertices. The order is used for determinism only (sets and maps of vertices
    /// are traversed in it); the rules do not depend on it.
    type Vertex: Copy + Ord + Debug;

    /// Every vertex of the graph, each exactly once.
    fn vertices(&self) -> impl Iterator<Item = Self::Vertex>;

    /// The neighbours of a vertex, each exactly once. Meaningful only for a vertex of the graph.
    fn neighbours(&self, v: Self::Vertex) -> impl Iterator<Item = Self::Vertex>;

    /// The degree of a vertex: its number of neighbours, which is also its threshold.
    fn degree(&self, v: Self::Vertex) -> usize {
        self.neighbours(v).count()
    }

    /// Whether `v` is a vertex of this graph.
    fn contains(&self, v: Self::Vertex) -> bool {
        self.vertices().any(|u| u == v)
    }
}

/// The `rows × cols` grid graph: each cell is adjacent to the cells directly above, below, left
/// and right of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    rows: usize,
    cols: usize,
}

/// A cell of a particular [`Grid`]. Only [`Grid::cell`] creates one, so it is in bounds for the
/// grid that made it; [`Graph::contains`] tells whether it is in bounds for another.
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

    /// The cells in row-major order: the first row from left to right, then the second, and so
    /// on.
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

    fn contains(&self, cell: Cell) -> bool {
        self.cell(cell.row, cell.col).is_some()
    }
}

/// A vertex of an [`AdjacencyGraph`]: one of `0, 1, …, n − 1`. Only [`AdjacencyGraph::node`]
/// creates one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Node(usize);

impl Node {
    /// The node's index, between 0 and the number of vertices of its graph, exclusive.
    #[must_use]
    pub fn index(self) -> usize {
        self.0
    }
}

/// An arbitrary graph on the vertices `0, 1, …, n − 1`, given by its edges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdjacencyGraph {
    /// The neighbours of each vertex, by index.
    neighbours: Vec<BTreeSet<Node>>,
}

/// Why a list of edges does not describe a graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeError {
    /// An edge joins a vertex to itself.
    SelfLoop {
        /// The vertex.
        vertex: usize,
    },
    /// An edge has an endpoint that is not one of the vertices `0, …, n − 1`.
    OutOfRange {
        /// The endpoint.
        vertex: usize,
    },
}

impl AdjacencyGraph {
    /// The graph on the vertices `0, …, n − 1` with the given edges. An edge may be listed more
    /// than once, in either direction.
    ///
    /// # Errors
    ///
    /// If an edge is a self-loop, or has an endpoint outside `0, …, n − 1`.
    pub fn new(
        n: usize,
        edges: impl IntoIterator<Item = (usize, usize)>,
    ) -> Result<Self, EdgeError> {
        edges
            .into_iter()
            .try_fold(vec![BTreeSet::new(); n], |mut neighbours, (u, v)| {
                if u == v {
                    return Err(EdgeError::SelfLoop { vertex: u });
                }
                let out_of_range = |vertex| EdgeError::OutOfRange { vertex };
                neighbours.get(v).ok_or(out_of_range(v))?;
                neighbours
                    .get_mut(u)
                    .ok_or(out_of_range(u))?
                    .insert(Node(v));
                neighbours
                    .get_mut(v)
                    .ok_or(out_of_range(v))?
                    .insert(Node(u));
                Ok(neighbours)
            })
            .map(|neighbours| Self { neighbours })
    }

    /// The vertex with the given index, if there is one.
    #[must_use]
    pub fn node(&self, index: usize) -> Option<Node> {
        (index < self.neighbours.len()).then_some(Node(index))
    }
}

impl Graph for AdjacencyGraph {
    type Vertex = Node;

    fn vertices(&self) -> impl Iterator<Item = Node> {
        (0..self.neighbours.len()).map(Node)
    }

    fn neighbours(&self, v: Node) -> impl Iterator<Item = Node> {
        self.neighbours.get(v.0).into_iter().flatten().copied()
    }

    fn contains(&self, v: Node) -> bool {
        v.0 < self.neighbours.len()
    }
}

/// A connected graph with at least two vertices: a graph the rules allow.
///
/// Only [`ConnectedGraph::new`] creates one. Every vertex of such a graph has degree at least
/// one, so the empty configuration is stable, and every stabilization on it either ends or fires
/// every vertex (see [`crate::stabilization`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectedGraph<G>(G);

/// Why a graph is not one the rules allow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphError {
    /// The graph has fewer than two vertices.
    TooFewVertices,
    /// Some vertex cannot be reached from another.
    Disconnected,
}

impl<G: Graph> ConnectedGraph<G> {
    /// Checks that `graph` is connected and has at least two vertices.
    ///
    /// # Errors
    ///
    /// If it has fewer than two vertices, or is not connected.
    pub fn new(graph: G) -> Result<Self, GraphError> {
        let (Some(first), Some(_)) = (graph.vertices().next(), graph.vertices().nth(1)) else {
            return Err(GraphError::TooFewVertices);
        };
        let reached = reachable(&graph, first);
        if graph.vertices().all(|v| reached.contains(&v)) {
            Ok(Self(graph))
        } else {
            Err(GraphError::Disconnected)
        }
    }

    /// The underlying graph.
    #[must_use]
    pub fn graph(&self) -> &G {
        &self.0
    }
}

/// The vertices reachable from `start`, by depth-first search.
fn reachable<G: Graph>(graph: &G, start: G::Vertex) -> BTreeSet<G::Vertex> {
    // The visited set and the stack are local; the function is pure.
    let mut seen = BTreeSet::from([start]);
    let mut stack = vec![start];
    while let Some(v) = stack.pop() {
        stack.extend(graph.neighbours(v).filter(|&u| seen.insert(u)));
    }
    seen
}

impl<G: Graph> Graph for ConnectedGraph<G> {
    type Vertex = G::Vertex;

    fn vertices(&self) -> impl Iterator<Item = G::Vertex> {
        self.0.vertices()
    }

    fn neighbours(&self, v: G::Vertex) -> impl Iterator<Item = G::Vertex> {
        self.0.neighbours(v)
    }

    fn degree(&self, v: G::Vertex) -> usize {
        self.0.degree(v)
    }

    fn contains(&self, v: G::Vertex) -> bool {
        self.0.contains(v)
    }
}
