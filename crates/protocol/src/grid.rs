//! Games on a grid: a setup of rows, columns and players within the limits the game offers, and
//! the numbering of the grid's vertices in row-major order.
//!
//! A [`Setup`] is plain data, as it comes from the UI or the network; [`Rules`] is a setup that
//! was checked, with the engine's setup built from it. Only [`Rules::new`] makes one.

use chain_reaction_engine::game;
use chain_reaction_engine::graph::{Cell, ConnectedGraph, Graph, GraphError, Grid};
use chain_reaction_engine::player::{Player, Players, PlayersError};
use serde::{Deserialize, Serialize};

/// What a game is played on, and by how many: a grid of `rows × cols` cells. Not yet checked.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Setup {
    /// The number of rows.
    pub rows: u32,
    /// The number of columns.
    pub cols: u32,
    /// The number of players.
    pub players: u32,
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
}

impl From<GraphError> for SetupError {
    fn from(error: GraphError) -> Self {
        match error {
            GraphError::TooFewVertices => Self::TooFewVertices,
            GraphError::Disconnected => Self::Disconnected,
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

/// A vertex of a grid: its position in row-major order, the cell at `row` and `col` being at
/// `row · cols + col`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Vertex(pub u32);

/// A setup within [`LIMITS`], with the engine's setup and the grid's cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    setup: Setup,
    engine: game::Setup<Grid>,
    /// The cells in row-major order: the position of a cell in this list is its [`Vertex`].
    cells: Vec<Cell>,
}

impl Rules {
    /// Checks a setup.
    ///
    /// # Errors
    ///
    /// If the setup is outside [`LIMITS`], or the engine rejects it.
    pub fn new(setup: Setup) -> Result<Self, SetupError> {
        let dimension = |n: u32, allowed: Bounds, error: SetupError| {
            allowed
                .contains(n)
                .then(|| usize::try_from(n).ok())
                .flatten()
                .ok_or(error)
        };
        let rows = dimension(setup.rows, LIMITS.rows, SetupError::RowsOutOfRange)?;
        let cols = dimension(setup.cols, LIMITS.cols, SetupError::ColsOutOfRange)?;
        let players = u8::try_from(setup.players)
            .ok()
            .filter(|&count| LIMITS.players.contains(u32::from(count)))
            .ok_or(SetupError::PlayersOutOfRange)?;
        let graph = ConnectedGraph::new(Grid::new(rows, cols))?;
        let players = Players::new(players)?;
        let cells = graph.vertices().collect();
        Ok(Self {
            setup,
            engine: game::Setup { graph, players },
            cells,
        })
    }

    /// The setup.
    #[must_use]
    pub fn setup(&self) -> Setup {
        self.setup
    }

    /// The engine's setup.
    #[must_use]
    pub fn engine(&self) -> &game::Setup<Grid> {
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

    /// The vertex of a cell of this grid.
    #[must_use]
    pub fn vertex(&self, cell: Cell) -> Vertex {
        // A cell of this grid is at most `rows · cols` ≤ 144 from the start, so this fits.
        Vertex(
            u32::try_from(cell.row() * self.engine.graph.graph().cols() + cell.col())
                .unwrap_or(u32::MAX),
        )
    }

    /// The player numbered `index` in turn order, if there is one.
    #[must_use]
    pub fn player(&self, index: u32) -> Option<Player> {
        self.engine
            .players
            .all()
            .find(|player| u32::from(player.index()) == index)
    }

    /// The number of players.
    #[must_use]
    pub fn player_count(&self) -> usize {
        self.engine.players.all().count()
    }

    /// A game with no moves yet.
    #[must_use]
    pub fn start(&self) -> game::Game<Grid> {
        game::Game::new(self.engine.clone())
    }
}
