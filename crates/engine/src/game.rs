//! A game: its setup and its history, with the status derived from them.
//!
//! The rules, as in `preamble.md`: the players take turns, in order, to add a chip at a vertex
//! that is empty or their own, and the board is then stabilized.
//!
//! - If the stabilization never ends, the game ends and the mover wins.
//! - Otherwise the next player is the first one in turn order after the mover who may add a chip
//!   somewhere; the players passed over are skipped. If nobody may, the game ends, won by the
//!   player with the most chips, or drawn on a tie (both believed unreachable).
//!
//! A game ends after at most `2m − n + 1` moves on a graph with `n` vertices and `m` edges: a
//! stable board holds at most `2m − n` chips, a move adds one chip and a stabilization that ends
//! keeps their number, so at most `2m − n` moves end in a stable board (Lean:
//! `Board.Plays.length_add_card_le`), and after them every move never ends
//! (`Board.Plays.diverges_addChip`, both in `theory/ChainReaction/Game.lean`).

use crate::board::{AddChipError, Board, Placed, Stable};
use crate::graph::{ConnectedGraph, Graph};
use crate::player::{Player, Players};
use crate::stabilization::{self, Settling, Stabilization};

/// What a game is played on, and by whom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup<G> {
    /// The graph.
    pub graph: ConnectedGraph<G>,
    /// The players.
    pub players: Players,
}

/// The result of a game that is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The player won.
    Won(Player),
    /// Nobody won.
    Drawn,
}

/// Why a game ended, and its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The last move's stabilization never ends; its mover wins.
    Endless {
        /// The mover of the last move.
        winner: Player,
    },
    /// No player may add a chip anywhere; the player with the most chips wins.
    NoOneCanPlace {
        /// Who won, if anyone.
        outcome: Outcome,
    },
}

impl End {
    /// The result of the game, whatever the reason it ended.
    #[must_use]
    pub fn outcome(self) -> Outcome {
        match self {
            Self::Endless { winner } => Outcome::Won(winner),
            Self::NoOneCanPlace { outcome } => outcome,
        }
    }
}

/// The status of a game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status<V> {
    /// `player` is to add a chip to the stable board `position`.
    ToMove {
        /// The player to move.
        player: Player,
        /// The board.
        position: Stable<V>,
    },
    /// The game is over.
    Over {
        /// Why the game ended, and who won.
        end: End,
        /// The board the game ended on; not stable if the last stabilization never ends.
        board: Board<V>,
    },
}

/// Why a move is not allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveError {
    /// The game is over.
    GameOver,
    /// The vertex is not a vertex of the graph.
    NotAVertex,
    /// The vertex holds chips of another player.
    OccupiedByOther {
        /// The other player.
        owner: Player,
    },
}

impl From<AddChipError> for MoveError {
    fn from(error: AddChipError) -> Self {
        match error {
            AddChipError::NotAVertex => Self::NotAVertex,
            AddChipError::OccupiedByOther { owner } => Self::OccupiedByOther { owner },
        }
    }
}

/// A move of a history that is not allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplayError {
    /// The position of the move in the history, from 0.
    pub index: usize,
    /// Why it is not allowed.
    pub error: MoveError,
}

/// What a move did: the chip added, the stabilization, and the players skipped after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveReport<V> {
    placed: Placed<V>,
    stabilization: Stabilization<V>,
    skipped: Vec<Player>,
}

impl<V> MoveReport<V> {
    /// The player who moved.
    #[must_use]
    pub fn mover(&self) -> Player {
        self.placed.mover()
    }

    /// The vertex at which the chip was added.
    #[must_use]
    pub fn vertex(&self) -> &V {
        self.placed.vertex()
    }

    /// The board just after the chip was added, before any vertex fired.
    #[must_use]
    pub fn placed(&self) -> &Board<V> {
        self.placed.board()
    }

    /// The stabilization that followed.
    #[must_use]
    pub fn stabilization(&self) -> &Stabilization<V> {
        &self.stabilization
    }

    /// The players skipped before the next turn, in turn order: those after the mover who may
    /// not add a chip anywhere, up to the next player who may. Empty if the game is over.
    #[must_use]
    pub fn skipped(&self) -> &[Player] {
        &self.skipped
    }
}

/// A game of Chain Reaction: a setup and the moves made, with the status they lead to.
///
/// Only [`Game::new`], [`Game::play`] and [`Game::replay`] build one, so the status is always the
/// one the history leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game<G: Graph> {
    setup: Setup<G>,
    history: Vec<G::Vertex>,
    status: Status<G::Vertex>,
}

impl<G: Graph + Clone> Game<G> {
    /// A game with no moves yet: the first player is to move on the empty board.
    #[must_use]
    pub fn new(setup: Setup<G>) -> Self {
        let player = setup.players.first();
        Self {
            setup,
            history: Vec::new(),
            status: Status::ToMove {
                player,
                position: Stable::empty(),
            },
        }
    }

    /// The game reached by playing `moves` in order from the start.
    ///
    /// # Errors
    ///
    /// If a move is not allowed: the first such move, and why.
    pub fn replay(
        setup: Setup<G>,
        moves: impl IntoIterator<Item = G::Vertex>,
    ) -> Result<Self, ReplayError> {
        moves
            .into_iter()
            .enumerate()
            .try_fold(Self::new(setup), |game, (index, v)| {
                game.play(v)
                    .map(|(game, _)| game)
                    .map_err(|error| ReplayError { index, error })
            })
    }

    /// The player to move adds a chip at `v`; returns the game after the move, and what the move
    /// did.
    ///
    /// # Errors
    ///
    /// If the game is over, `v` is not a vertex of the graph, or `v` holds another player's
    /// chips.
    pub fn play(&self, v: G::Vertex) -> Result<(Self, MoveReport<G::Vertex>), MoveError> {
        let (mover, position) = match &self.status {
            Status::ToMove { player, position } => (*player, position),
            Status::Over { .. } => return Err(MoveError::GameOver),
        };
        let placed = position.add_chip(&self.setup.graph, mover, v)?;
        let stabilization = stabilization::stabilize(&self.setup.graph, &placed);
        let (status, skipped) = match stabilization.settling() {
            Settling::Stable(stable) => self.next_turn(mover, stable.clone()),
            Settling::Endless(board) => (
                Status::Over {
                    end: End::Endless { winner: mover },
                    board: board.clone(),
                },
                Vec::new(),
            ),
        };
        let game = Self {
            setup: self.setup.clone(),
            history: self.history.iter().copied().chain([v]).collect(),
            status,
        };
        let report = MoveReport {
            placed,
            stabilization,
            skipped,
        };
        Ok((game, report))
    }

    /// The status after a move of `mover` that ends on `position`, and the players skipped.
    fn next_turn(
        &self,
        mover: Player,
        position: Stable<G::Vertex>,
    ) -> (Status<G::Vertex>, Vec<Player>) {
        let players = self.setup.players;
        let may_add = |p: Player| position.legal_moves(&self.setup.graph, p).next().is_some();
        match players.after(mover).find(|&p| may_add(p)) {
            Some(player) => {
                let skipped = players.after(mover).take_while(|&p| p != player).collect();
                (Status::ToMove { player, position }, skipped)
            }
            None => (
                Status::Over {
                    end: End::NoOneCanPlace {
                        outcome: most_chips(players, position.board()),
                    },
                    board: position.board().clone(),
                },
                Vec::new(),
            ),
        }
    }

    /// The setup.
    #[must_use]
    pub fn setup(&self) -> &Setup<G> {
        &self.setup
    }

    /// The moves made, in order.
    #[must_use]
    pub fn history(&self) -> &[G::Vertex] {
        &self.history
    }

    /// The status.
    #[must_use]
    pub fn status(&self) -> &Status<G::Vertex> {
        &self.status
    }

    /// The current board.
    #[must_use]
    pub fn board(&self) -> &Board<G::Vertex> {
        match &self.status {
            Status::ToMove { position, .. } => position.board(),
            Status::Over { board, .. } => board,
        }
    }

    /// The vertices at which the player to move may add a chip, in the order of vertices; none if
    /// the game is over.
    pub fn legal_moves(&self) -> impl Iterator<Item = G::Vertex> + '_ {
        let to_move = match &self.status {
            Status::ToMove { player, position } => Some((*player, position)),
            Status::Over { .. } => None,
        };
        to_move
            .into_iter()
            .flat_map(|(player, position)| position.legal_moves(&self.setup.graph, player))
    }
}

/// The player with the most chips, or a draw if several have the most.
fn most_chips<V: Copy + Ord>(players: Players, board: &Board<V>) -> Outcome {
    let most = players.all().map(|p| board.chips_of(p)).max();
    let mut leaders = players.all().filter(|&p| Some(board.chips_of(p)) == most);
    match (leaders.next(), leaders.next()) {
        (Some(player), None) => Outcome::Won(player),
        (Some(_), Some(_)) | (None, _) => Outcome::Drawn,
    }
}
