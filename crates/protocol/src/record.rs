//! A game as its setup and its history, and [`Replica`]: a game whose record was checked with the
//! engine.
//!
//! A [`Record`] is plain data, as it comes from the network. A peer never adopts a record because
//! it received it: it builds a [`Replica`] by replaying it ([`Replica::from_record`]), or checks
//! that it extends the replica it has ([`Replica::extend`]). Either way every move is played by
//! the engine, so a replica's history is legal by construction.

use chain_reaction_engine::game::{self, Game};
use chain_reaction_engine::player::Player;
use serde::{Deserialize, Serialize};

use crate::grid::{BoardGraph, Rules, Setup, SetupError, Vertex};

/// A game: its setup and the moves made, in order. Not yet checked.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The setup.
    pub setup: Setup,
    /// The vertices at which chips were added, in order.
    pub moves: Vec<Vertex>,
}

/// Why a move is not allowed.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum IllegalMove {
    /// The game is over.
    GameOver,
    /// There is no such vertex.
    NotAVertex,
    /// The vertex holds the chips of another player, numbered `owner` in turn order.
    OccupiedByOther {
        /// The other player's number.
        owner: u32,
    },
}

impl From<game::MoveError> for IllegalMove {
    fn from(error: game::MoveError) -> Self {
        match error {
            game::MoveError::GameOver => Self::GameOver,
            game::MoveError::NotAVertex => Self::NotAVertex,
            game::MoveError::OccupiedByOther { owner } => Self::OccupiedByOther {
                owner: u32::from(owner.index()),
            },
        }
    }
}

/// Why a record is not a game.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordError {
    /// The setup is rejected.
    Setup(SetupError),
    /// The move at `index` (from 0) is not allowed.
    Illegal {
        /// The position of the move in the history.
        index: u32,
        /// Why.
        error: IllegalMove,
    },
}

/// Why a record does not extend a replica.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Divergence {
    /// The record has another setup.
    OtherSetup,
    /// The record has fewer moves than the replica.
    Shorter,
    /// The record has another move at `index`, which the replica already has.
    Rewritten {
        /// The position of the move in the history.
        index: u32,
    },
    /// A new move of the record is not allowed.
    Illegal {
        /// The position of the move in the history.
        index: u32,
        /// Why.
        error: IllegalMove,
    },
}

/// A position in a history, as the protocol counts: a `u32`. A history is at most `2m − n + 1`
/// moves long (see `chain_reaction_engine::game`), far below `u32::MAX`; the conversion saturates.
fn position(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

/// A game whose every move was played by the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replica {
    rules: Rules,
    game: Game<BoardGraph>,
    moves: Vec<Vertex>,
}

impl Replica {
    /// A game with no moves yet.
    #[must_use]
    pub fn new(rules: Rules) -> Self {
        let game = rules.start();
        Self {
            rules,
            game,
            moves: Vec::new(),
        }
    }

    /// Replays a record.
    ///
    /// # Errors
    ///
    /// If its setup is rejected, or one of its moves is not allowed: the first such move.
    pub fn from_record(record: &Record) -> Result<Self, RecordError> {
        let rules = Rules::new(record.setup.clone()).map_err(RecordError::Setup)?;
        Self::new(rules)
            .play_all(0, &record.moves)
            .map_err(|(index, error)| RecordError::Illegal {
                index: position(index),
                error,
            })
    }

    /// Plays `moves` in order, the first being the move at `start` of the history; or the
    /// position in the history of the first move that is not allowed, and why.
    fn play_all(self, start: usize, moves: &[Vertex]) -> Result<Self, (usize, IllegalMove)> {
        moves
            .iter()
            .enumerate()
            .try_fold(self, |replica, (offset, &vertex)| {
                replica
                    .play(vertex)
                    .map_err(|error| (start + offset, error))
            })
    }

    /// The record of the game.
    #[must_use]
    pub fn record(&self) -> Record {
        Record {
            setup: self.rules.setup().clone(),
            moves: self.moves.clone(),
        }
    }

    /// The rules.
    #[must_use]
    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    /// The engine's game.
    #[must_use]
    pub fn game(&self) -> &Game<BoardGraph> {
        &self.game
    }

    /// The moves made, in order.
    #[must_use]
    pub fn moves(&self) -> &[Vertex] {
        &self.moves
    }

    /// The number of moves made.
    #[must_use]
    pub fn ply(&self) -> u32 {
        position(self.moves.len())
    }

    /// The player to move, unless the game is over.
    #[must_use]
    pub fn to_move(&self) -> Option<Player> {
        match self.game.status() {
            game::Status::ToMove { player, .. } => Some(*player),
            game::Status::Over { .. } => None,
        }
    }

    /// The player to move adds a chip at `vertex`.
    ///
    /// # Errors
    ///
    /// If the move is not allowed.
    pub fn play(&self, vertex: Vertex) -> Result<Self, IllegalMove> {
        let cell = self.rules.cell(vertex).ok_or(IllegalMove::NotAVertex)?;
        let (game, _) = self.game.play(cell)?;
        Ok(Self {
            rules: self.rules.clone(),
            game,
            moves: self.moves.iter().copied().chain([vertex]).collect(),
        })
    }

    /// The replica that `record` describes, if it extends this one: it has the same setup, the
    /// moves of this replica come first in it, and its further moves are allowed. A record equal
    /// to this replica's extends it.
    ///
    /// # Errors
    ///
    /// If the record does not extend this replica: the first reason found, in the order of
    /// [`Divergence`]'s variants.
    pub fn extend(&self, record: &Record) -> Result<Self, Divergence> {
        if record.setup != *self.rules.setup() {
            return Err(Divergence::OtherSetup);
        }
        let (old, new) = record
            .moves
            .split_at_checked(self.moves.len())
            .ok_or(Divergence::Shorter)?;
        if let Some(index) = old.iter().zip(&self.moves).position(|(a, b)| a != b) {
            return Err(Divergence::Rewritten {
                index: position(index),
            });
        }
        self.clone()
            .play_all(self.moves.len(), new)
            .map_err(|(index, error)| Divergence::Illegal {
                index: position(index),
                error,
            })
    }
}
