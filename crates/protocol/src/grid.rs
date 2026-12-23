//! Games on a board of `rows × cols` cells: a setup of the board, the players and the end rule
//! within the limits the game offers, and the numbering of the board's vertices in row-major
//! order. See `docs/design/boards.md` and `docs/design/end-rules.md`.
//!
//! A [`Setup`] is plain data, as it comes from the UI or the network; [`Rules`] is a setup that
//! was checked, with the engine's setup built from it. Only [`Rules::new`] makes one.
//!
//! The three kinds of [`Board`] are played on graphs of three types of the engine: the square
//! [`Grid`], the square grid with holes (an [`Induced`] subgraph of it) and the [`HexGrid`].
//! [`BoardGraph`] is their sum, a [`Graph`] whose vertices are [`Cell`]s, so that a game on any
//! board has one type, and the rows and columns of its cells stay at hand for the UI.

use std::collections::BTreeSet;

use chain_reaction_engine::game;
use chain_reaction_engine::graph::{
    Cell, ConnectedGraph, Graph, GraphError, Grid, HexGrid, Induced,
};
use chain_reaction_engine::player::{Player, Players, PlayersError};
use serde::{Deserialize, Serialize};

/// The kind of board: which cells of the `rows × cols` rectangle are vertices, and which of them
/// are adjacent.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Board {
    /// The square grid: each cell is adjacent to the cells above, below, left and right of it.
    Classic,
    /// The square grid without some of its cells, the holes: two remaining cells are adjacent
    /// when they are adjacent in the grid. The holes are listed in increasing order.
    Holes(Vec<Hole>),
    /// The hexagonal grid: odd rows are shifted right by half a cell, and each cell is adjacent to
    /// the cells that touch it, up to six.
    Hexagon,
}

/// When a game ends, and who wins: the engine's [`game::EndRule`], on the wire.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EndRule {
    /// A player who owns no chips once they have moved is out; the last player left wins.
    Elimination,
    /// Nobody is put out; when nobody can add a chip, the player with the most chips wins.
    MostChips,
    /// Once every player has moved, the game ends as soon as one player owns every chip. For
    /// three or more players.
    OneOwner,
    /// The game ends after `moves` moves, from 1 to the longest game on the board; the player
    /// with the most chips wins.
    FixedHorizon {
        /// The number of moves.
        moves: u32,
    },
    /// Most chips, except that the mover of a stabilization that never ends loses. For two
    /// players only.
    Misere,
}

impl From<EndRule> for game::EndRule {
    fn from(rule: EndRule) -> Self {
        match rule {
            EndRule::Elimination => Self::Elimination,
            EndRule::MostChips => Self::MostChips,
            EndRule::OneOwner => Self::OneOwner,
            // A `u32` fits in a `usize` on the targets we build for; were it not to, the
            // saturated value is out of range, and rejected as such.
            EndRule::FixedHorizon { moves } => Self::FixedHorizon {
                moves: usize::try_from(moves).unwrap_or(usize::MAX),
            },
            EndRule::Misere => Self::Misere,
        }
    }
}

/// What a game is played on, by how many, and how it ends. Not yet checked.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Setup {
    /// The number of rows.
    pub rows: u32,
    /// The number of columns.
    pub cols: u32,
    /// The number of players.
    pub players: u32,
    /// The kind of board.
    pub board: Board,
    /// The end rule.
    pub end_rule: EndRule,
}

/// An inclusive range of allowed values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// The least allowed value.
    pub min: u32,
    /// The greatest allowed value.
    pub max: u32,
}

impl Bounds {
    /// Whether `n` is allowed.
    #[must_use]
    pub fn contains(self, n: u32) -> bool {
        (self.min..=self.max).contains(&n)
    }
}

/// The setups a game may have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The allowed numbers of rows.
    pub rows: Bounds,
    /// The allowed numbers of columns.
    pub cols: Bounds,
    /// The allowed numbers of players.
    pub players: Bounds,
}

/// The setups the game offers: 2 to 12 rows and columns, and 2 to 6 players. They bound what a
/// peer can make another peer compute.
pub const LIMITS: Limits = Limits {
    rows: Bounds { min: 2, max: 12 },
    cols: Bounds { min: 2, max: 12 },
    players: Bounds { min: 2, max: 6 },
};

/// Why a setup is rejected.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupError {
    /// The number of rows is outside [`LIMITS`].
    RowsOutOfRange,
    /// The number of columns is outside [`LIMITS`].
    ColsOutOfRange,
    /// The number of players is outside [`LIMITS`].
    PlayersOutOfRange,
    /// The board has fewer than two cells.
    TooFewVertices,
    /// The board is not connected.
    Disconnected,
    /// There are fewer than two players.
    TooFewPlayers,
    /// Misère is for two players only.
    MisereNeedsTwoPlayers,
    /// One owner is for three or more players.
    OneOwnerNeedsThreePlayers,
    /// A fixed horizon is from 1 to `longest` moves.
    HorizonOutOfRange {
        /// The greatest horizon allowed: the longest game on the board.
        longest: u32,
    },
    /// A hole is not a cell of the grid.
    HoleOutOfRange,
    /// The holes are not in increasing order: one is listed twice, or out of order.
    HolesOutOfOrder,
}

impl From<GraphError> for SetupError {
    fn from(error: GraphError) -> Self {
        match error {
            GraphError::TooFewVertices => Self::TooFewVertices,
            GraphError::Disconnected => Self::Disconnected,
        }
    }
}

impl From<game::SetupError> for SetupError {
    fn from(error: game::SetupError) -> Self {
        match error {
            game::SetupError::MisereNeedsTwoPlayers => Self::MisereNeedsTwoPlayers,
            game::SetupError::OneOwnerNeedsThreePlayers => Self::OneOwnerNeedsThreePlayers,
            // The longest game on a board within `LIMITS` has fewer than 700 moves (627 on the
            // largest hexagonal board).
            game::SetupError::HorizonOutOfRange { longest } => Self::HorizonOutOfRange {
                longest: u32::try_from(longest).unwrap_or(u32::MAX),
            },
        }
    }
}

impl From<PlayersError> for SetupError {
    fn from(error: PlayersError) -> Self {
        match error {
            PlayersError::TooFew => Self::TooFewPlayers,
        }
    }
}

/// A vertex of a board: its position among the board's cells in row-major order. On a classic
/// board, the cell at `row` and `col` is at `row · cols + col`; on a board with holes, the holes
/// are skipped.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Vertex(pub u32);

/// A hole of a board with holes: a cell of the full `rows × cols` grid, numbered in row-major
/// order over the whole grid (the cell at `row` and `col` is `row · cols + col`). It is not a
/// [`Vertex`], which numbers only the cells left: a hole before a cell shifts the cell's vertex
/// but not its hole number.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hole(pub u32);

/// How the cells of a board are laid out, and so which of them are adjacent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tiling {
    /// Squares in rows and columns.
    Square,
    /// Hexagons, odd rows shifted right by half a cell.
    Hexagonal,
}

/// The graph of a [`Board`]: the engine's graph for each kind. Only [`board_graph`] builds one
/// for the protocol, from a board it checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardGraph {
    /// [`Board::Classic`].
    Classic(Grid),
    /// [`Board::Holes`]: the subgraph of the grid induced by the cells that are not holes.
    Holes(Induced<Grid>),
    /// [`Board::Hexagon`].
    Hexagon(HexGrid),
}

impl BoardGraph {
    /// How the cells are laid out.
    #[must_use]
    pub fn tiling(&self) -> Tiling {
        match self {
            Self::Classic(_) | Self::Holes(_) => Tiling::Square,
            Self::Hexagon(_) => Tiling::Hexagonal,
        }
    }
}

/// An iterator that is one of three: what [`BoardGraph`]'s methods return, one per kind of board.
enum OneOf<A, B, C> {
    Classic(A),
    Holes(B),
    Hexagon(C),
}

impl<T, A, B, C> Iterator for OneOf<A, B, C>
where
    A: Iterator<Item = T>,
    B: Iterator<Item = T>,
    C: Iterator<Item = T>,
{
    type Item = T;

    fn next(&mut self) -> Option<T> {
        match self {
            Self::Classic(iter) => iter.next(),
            Self::Holes(iter) => iter.next(),
            Self::Hexagon(iter) => iter.next(),
        }
    }
}

/// Each method is the graph's own, so the laws of [`Graph`] hold since they hold for each of
/// the engine's graphs. The vertices come in row-major order on every board.
impl Graph for BoardGraph {
    type Vertex = Cell;

    fn vertices(&self) -> impl Iterator<Item = Cell> {
        match self {
            Self::Classic(graph) => OneOf::Classic(graph.vertices()),
            Self::Holes(graph) => OneOf::Holes(graph.vertices()),
            Self::Hexagon(graph) => OneOf::Hexagon(graph.vertices()),
        }
    }

    fn neighbours(&self, cell: Cell) -> impl Iterator<Item = Cell> {
        match self {
            Self::Classic(graph) => OneOf::Classic(graph.neighbours(cell)),
            Self::Holes(graph) => OneOf::Holes(graph.neighbours(cell)),
            Self::Hexagon(graph) => OneOf::Hexagon(graph.neighbours(cell)),
        }
    }

    fn degree(&self, cell: Cell) -> usize {
        match self {
            Self::Classic(graph) => graph.degree(cell),
            Self::Holes(graph) => graph.degree(cell),
            Self::Hexagon(graph) => graph.degree(cell),
        }
    }

    fn contains(&self, cell: Cell) -> bool {
        match self {
            Self::Classic(graph) => graph.contains(cell),
            Self::Holes(graph) => graph.contains(cell),
            Self::Hexagon(graph) => graph.contains(cell),
        }
    }
}

/// The number of rows or columns, if it is allowed.
pub(crate) fn dimension(n: u32, allowed: Bounds, error: SetupError) -> Result<usize, SetupError> {
    allowed
        .contains(n)
        .then(|| usize::try_from(n).ok())
        .flatten()
        .ok_or(error)
}

/// The cells of `grid` that `holes` name, if each is a cell of it, and they are in increasing
/// order.
fn holes(grid: Grid, holes: &[Hole]) -> Result<BTreeSet<Cell>, SetupError> {
    if !holes.is_sorted_by(|a, b| a < b) {
        return Err(SetupError::HolesOutOfOrder);
    }
    holes
        .iter()
        .map(|&Hole(index)| {
            usize::try_from(index)
                .ok()
                .and_then(|index| grid.cell(index / grid.cols(), index % grid.cols()))
                .ok_or(SetupError::HoleOutOfRange)
        })
        .collect()
}

/// The board of a setup: `rows × cols` cells of the kind `board`, checked to be within
/// [`LIMITS`], with its holes (if any) cells of the grid listed in increasing order, and connected
/// with at least two cells. The minimum degree and the symmetry of a random board
/// ([`crate::random`]) are not required.
///
/// # Errors
///
/// If the number of rows or columns is outside [`LIMITS`], a hole is not a cell of the grid, the
/// holes are not in increasing order, or the cells left are fewer than two or not connected; the
/// first of these, in this order.
pub fn board_graph(
    rows: u32,
    cols: u32,
    board: &Board,
) -> Result<ConnectedGraph<BoardGraph>, SetupError> {
    let rows = dimension(rows, LIMITS.rows, SetupError::RowsOutOfRange)?;
    let cols = dimension(cols, LIMITS.cols, SetupError::ColsOutOfRange)?;
    let graph = match board {
        Board::Classic => BoardGraph::Classic(Grid::new(rows, cols)),
        Board::Holes(cells) => {
            let grid = Grid::new(rows, cols);
            BoardGraph::Holes(Induced::without(grid, &holes(grid, cells)?))
        }
        Board::Hexagon => BoardGraph::Hexagon(HexGrid::new(rows, cols)),
    };
    Ok(ConnectedGraph::new(graph)?)
}

/// A setup within [`LIMITS`], with the engine's setup and the board's cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    setup: Setup,
    engine: game::Setup<BoardGraph>,
    /// The cells in row-major order, which is their order as [`Cell`]s: the position of a cell
    /// in this list is its [`Vertex`].
    cells: Vec<Cell>,
}

impl Rules {
    /// Checks a setup.
    ///
    /// # Errors
    ///
    /// If the setup is outside [`LIMITS`], its board is rejected ([`board_graph`]), or the engine
    /// rejects it: the first reason found, checking the board (its rows and columns first), the
    /// number of players and then the end rule.
    pub fn new(setup: Setup) -> Result<Self, SetupError> {
        let graph = board_graph(setup.rows, setup.cols, &setup.board)?;
        let players = u8::try_from(setup.players)
            .ok()
            .filter(|&count| LIMITS.players.contains(u32::from(count)))
            .ok_or(SetupError::PlayersOutOfRange)?;
        let players = Players::new(players)?;
        let cells = graph.vertices().collect();
        let engine = game::Setup::new(graph, players, setup.end_rule.into())?;
        Ok(Self {
            setup,
            engine,
            cells,
        })
    }

    /// The setup.
    #[must_use]
    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    /// The engine's setup.
    #[must_use]
    pub fn engine(&self) -> &game::Setup<BoardGraph> {
        &self.engine
    }

    /// The cells, in the order of their vertices.
    #[must_use]
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// The cell of a vertex, if there is one.
    #[must_use]
    pub fn cell(&self, vertex: Vertex) -> Option<Cell> {
        usize::try_from(vertex.0)
            .ok()
            .and_then(|index| self.cells.get(index))
            .copied()
    }

    /// The vertex of a cell, if it is a cell of the board (not a hole, nor outside it).
    #[must_use]
    pub fn vertex(&self, cell: Cell) -> Option<Vertex> {
        // The cells are sorted. There are at most `rows · cols` ≤ 144 of them, so the position
        // fits in a `u32`.
        self.cells
            .binary_search(&cell)
            .ok()
            .and_then(|index| u32::try_from(index).ok())
            .map(Vertex)
    }

    /// The player numbered `index` in turn order, if there is one.
    #[must_use]
    pub fn player(&self, index: u32) -> Option<Player> {
        self.engine
            .players()
            .all()
            .find(|player| u32::from(player.index()) == index)
    }

    /// The number of players.
    #[must_use]
    pub fn player_count(&self) -> usize {
        self.engine.players().all().count()
    }

    /// A game with no moves yet.
    #[must_use]
    pub fn start(&self) -> game::Game<BoardGraph> {
        game::Game::new(self.engine.clone())
    }
}
