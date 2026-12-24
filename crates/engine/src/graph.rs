//! Graphs on which Chain Reaction is played.
//!
//! A vertex is unstable once it holds at least as many chips as it has neighbours: the degree of a
//! vertex is its threshold. See `docs/glossary.md` for the terminology.
//!
//! The graphs are the square [`Grid`], the hexagonal [`HexGrid`] and arbitrary graphs
//! ([`AdjacencyGraph`]), and the subgraph of any of them [`Induced`] by some of its vertices (a
//! grid with holes).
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

/// A reference to a graph is the same graph: the laws carry over, since every method delegates.
impl<G: Graph + ?Sized> Graph for &G {
    type Vertex = G::Vertex;

    fn vertices(&self) -> impl Iterator<Item = G::Vertex> {
        (**self).vertices()
    }

    fn neighbours(&self, v: G::Vertex) -> impl Iterator<Item = G::Vertex> {
        (**self).neighbours(v)
    }

    fn degree(&self, v: G::Vertex) -> usize {
        (**self).degree(v)
    }

    fn contains(&self, v: G::Vertex) -> bool {
        (**self).contains(v)
    }
}

/// A cell of a `rows × cols` array of cells: a [`Grid`], a [`HexGrid`], or a subgraph of one
/// (an [`Induced`] grid with holes). Only [`Grid::cell`] and [`HexGrid::cell`] create one, so it
/// is in bounds for the grid that made it; [`Graph::contains`] tells whether it is a vertex of
/// another graph.
///
/// A cell is a position, not a vertex of one particular graph, in the same way as a [`Node`]:
/// which cells are adjacent is up to the graph. The square and the hexagonal grids of the same
/// size have the same cells, and differ only in their edges, so they share this type: the types do
/// not tell a square grid's cell from a hexagonal one's. Nothing needs them to, since a cell's
/// neighbours are only ever read through a graph of which it is a vertex (a
/// [`crate::game::Game`] holds its graph with its boards). Sharing the type lets the board kinds
/// be handled alike by whatever chooses among them, and keeps rows and columns for the UI.
///
/// Cells are ordered by row, then by column: in row-major order.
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

/// The shape shared by the square and the hexagonal grids: `rows × cols` cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rectangle {
    rows: usize,
    cols: usize,
}

impl Rectangle {
    /// The cell at the given row and column, if it lies within the rectangle.
    fn cell(self, row: usize, col: usize) -> Option<Cell> {
        (row < self.rows && col < self.cols).then_some(Cell { row, col })
    }

    /// The cell `(dr, dc)` rows and columns away from `cell`, if it lies within the rectangle.
    fn step(self, cell: Cell, (dr, dc): (isize, isize)) -> Option<Cell> {
        self.cell(
            cell.row.checked_add_signed(dr)?,
            cell.col.checked_add_signed(dc)?,
        )
    }

    /// The cells in row-major order: the first row from left to right, then the second, and so
    /// on.
    fn cells(self) -> impl Iterator<Item = Cell> {
        let cols = self.cols;
        (0..self.rows).flat_map(move |row| (0..cols).map(move |col| Cell { row, col }))
    }

    /// Whether `cell` lies within the rectangle.
    fn contains(self, cell: Cell) -> bool {
        self.cell(cell.row, cell.col).is_some()
    }
}

/// The `rows × cols` grid graph: each cell is adjacent to the cells directly above, below, left
/// and right of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid(Rectangle);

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
        Self(Rectangle { rows, cols })
    }

    /// The number of rows.
    #[must_use]
    pub fn rows(self) -> usize {
        self.0.rows
    }

    /// The number of columns.
    #[must_use]
    pub fn cols(self) -> usize {
        self.0.cols
    }

    /// The cell at the given row and column, if it lies within the grid.
    #[must_use]
    pub fn cell(self, row: usize, col: usize) -> Option<Cell> {
        self.0.cell(row, col)
    }
}

impl Graph for Grid {
    type Vertex = Cell;

    /// The cells in row-major order: the first row from left to right, then the second, and so
    /// on.
    fn vertices(&self) -> impl Iterator<Item = Cell> {
        self.0.cells()
    }

    fn neighbours(&self, cell: Cell) -> impl Iterator<Item = Cell> {
        let rectangle = self.0;
        Direction::ALL
            .into_iter()
            .filter_map(move |direction| rectangle.step(cell, direction.offset()))
    }

    fn contains(&self, cell: Cell) -> bool {
        self.0.contains(cell)
    }
}

/// The `rows × cols` hexagonal grid, in offset coordinates: the rows of hexagons are staggered,
/// the odd rows (counting from 0) being shifted right by half a cell.
///
/// A cell is adjacent to the cells left and right of it in its row, and to the two cells of each
/// adjacent row that touch it. In an even row these are the cells in its own column and the
/// column to its left; in an odd row, those in its own column and the column to its right. For
/// `rows = cols = 3`:
///
/// ```text
///  (0,0) (0,1) (0,2)
///     (1,0) (1,1) (1,2)
///  (2,0) (2,1) (2,2)
/// ```
///
/// `(1,1)` touches `(0,1)`, `(0,2)`, `(2,1)` and `(2,2)`, while `(2,1)` touches `(1,0)` and
/// `(1,1)`. Adjacency is symmetric because a cell of an even row touches the cells of an odd row
/// in its column and the one to its left, exactly when they touch it in their column and the one
/// to their right. An interior cell has six neighbours; in a grid of at least two rows and
/// columns, a corner has two or three.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HexGrid(Rectangle);

/// The six directions in which a cell of a hexagonal grid has neighbours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HexDirection {
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

/// Whether a row of a hexagonal grid is shifted right by half a cell: the odd rows are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stagger {
    Unshifted,
    Shifted,
}

impl Stagger {
    /// The stagger of a row.
    fn of(row: usize) -> Self {
        if row.is_multiple_of(2) {
            Self::Unshifted
        } else {
            Self::Shifted
        }
    }

    /// The columns, relative to a cell's own, of the cells of an adjacent row that touch it:
    /// towards the west, then towards the east.
    fn touching(self) -> (isize, isize) {
        match self {
            Self::Unshifted => (-1, 0),
            Self::Shifted => (0, 1),
        }
    }
}

impl HexDirection {
    const ALL: [Self; 6] = [
        Self::East,
        Self::West,
        Self::NorthEast,
        Self::NorthWest,
        Self::SouthEast,
        Self::SouthWest,
    ];

    /// The change in row and column of one step in this direction from a row with this stagger.
    fn offset(self, stagger: Stagger) -> (isize, isize) {
        let (west, east) = stagger.touching();
        match self {
            Self::East => (0, 1),
            Self::West => (0, -1),
            Self::NorthEast => (-1, east),
            Self::NorthWest => (-1, west),
            Self::SouthEast => (1, east),
            Self::SouthWest => (1, west),
        }
    }
}

impl HexGrid {
    /// The hexagonal grid with the given numbers of rows and columns.
    #[must_use]
    pub fn new(rows: usize, cols: usize) -> Self {
        Self(Rectangle { rows, cols })
    }

    /// The number of rows.
    #[must_use]
    pub fn rows(self) -> usize {
        self.0.rows
    }

    /// The number of columns.
    #[must_use]
    pub fn cols(self) -> usize {
        self.0.cols
    }

    /// The cell at the given row and column, if it lies within the grid.
    #[must_use]
    pub fn cell(self, row: usize, col: usize) -> Option<Cell> {
        self.0.cell(row, col)
    }
}

impl Graph for HexGrid {
    type Vertex = Cell;

    /// The cells in row-major order: the first row from left to right, then the second, and so
    /// on.
    fn vertices(&self) -> impl Iterator<Item = Cell> {
        self.0.cells()
    }

    fn neighbours(&self, cell: Cell) -> impl Iterator<Item = Cell> {
        let rectangle = self.0;
        let stagger = Stagger::of(cell.row);
        HexDirection::ALL
            .into_iter()
            .filter_map(move |direction| rectangle.step(cell, direction.offset(stagger)))
    }

    fn contains(&self, cell: Cell) -> bool {
        self.0.contains(cell)
    }
}

/// The subgraph of a graph induced by some of its vertices: the vertices kept, two of them
/// adjacent exactly when they are adjacent in the whole graph. Mathlib calls it
/// `SimpleGraph.induce`.
///
/// A grid with holes is the subgraph of a [`Grid`] induced by the cells that are not holes. The
/// degree of a vertex, its threshold, counts only its kept neighbours, so a cell next to a hole
/// fires sooner. Induced subgraphs inherit the laws of [`Graph`]: symmetry and irreflexivity from
/// the whole graph, closure because only kept neighbours are listed.
///
/// Only [`Induced::new`] creates one, so the kept vertices are vertices of the graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Induced<G: Graph> {
    graph: G,
    kept: BTreeSet<G::Vertex>,
}

/// A value of the vertex type that is not a vertex of the graph, given where one was expected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAVertex<V> {
    /// The value.
    pub vertex: V,
}

impl<G: Graph> Induced<G> {
    /// The subgraph of `graph` induced by `kept`.
    ///
    /// # Errors
    ///
    /// If one of `kept` is not a vertex of `graph`; the error names the least such.
    pub fn new(graph: G, kept: BTreeSet<G::Vertex>) -> Result<Self, NotAVertex<G::Vertex>> {
        match kept.iter().find(|&&v| !graph.contains(v)) {
            Some(&vertex) => Err(NotAVertex { vertex }),
            None => Ok(Self { graph, kept }),
        }
    }

    /// The subgraph of `graph` induced by its vertices that are not in `removed`: the graph with
    /// holes. A value in `removed` that is not a vertex of `graph` removes nothing.
    #[must_use]
    pub fn without(graph: G, removed: &BTreeSet<G::Vertex>) -> Self {
        let kept = graph.vertices().filter(|v| !removed.contains(v)).collect();
        Self { graph, kept }
    }

    /// The whole graph.
    #[must_use]
    pub fn graph(&self) -> &G {
        &self.graph
    }
}

impl<G: Graph> Graph for Induced<G> {
    type Vertex = G::Vertex;

    /// The kept vertices, in their order (for cells, row-major).
    fn vertices(&self) -> impl Iterator<Item = G::Vertex> {
        self.kept.iter().copied()
    }

    fn neighbours(&self, v: G::Vertex) -> impl Iterator<Item = G::Vertex> {
        self.graph.neighbours(v).filter(|u| self.kept.contains(u))
    }

    fn contains(&self, v: G::Vertex) -> bool {
        self.kept.contains(&v)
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
