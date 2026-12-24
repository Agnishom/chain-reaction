//! The data types of playing against the computer: what the binding of [`crate::computer`] takes
//! and reports. They follow the rules of the [parent module](super) [ref:wasm-interface-types].

use chain_reaction_protocol::record;
use serde::{Deserialize, Serialize};
use tsify::Tsify;

use super::{MoveError, Setup, SetupError, Vertex};

/// What the computer is asked: a move in the game of `setup` after the moves of `history`, with
/// its randomness drawn from `seed`, within a time budget.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ComputerRequest {
    /// The setup of the game.
    pub setup: Setup,
    /// The vertices at which chips were added, in order.
    pub history: Vec<Vertex>,
    /// The seed of the search's generator: the ties between equally good moves are broken by
    /// it.
    pub seed: u32,
    /// How long the search may take, in milliseconds. It may overrun by the cost of one
    /// expansion; at 0 it still makes its first, shallowest search.
    pub budget_ms: u32,
}

/// Why the computer has no move to make.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ComputerError {
    /// The setup is rejected.
    Setup {
        /// Why.
        error: SetupError,
    },
    /// The move at `index` (from 0) of the history is not allowed.
    Illegal {
        /// The position of the move in the history.
        index: u32,
        /// Why.
        error: MoveError,
    },
    /// The game the history leads to is over: nobody is to move.
    GameOver,
}

impl From<record::RecordError> for ComputerError {
    fn from(error: record::RecordError) -> Self {
        match error {
            record::RecordError::Setup(error) => Self::Setup {
                error: error.into(),
            },
            record::RecordError::Illegal { index, error } => Self::Illegal {
                index,
                error: error.into(),
            },
        }
    }
}

/// The computer's move, or why it has none.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ComputerResult {
    /// The move chosen: one of the legal moves of the player to move.
    Chosen {
        /// The vertex at which the computer adds a chip.
        vertex: Vertex,
        /// The depth of the deepest search that completed within the budget, for diagnosis.
        depth: u32,
        /// The nodes the search played (moves played through the engine), for diagnosis.
        nodes: u32,
    },
    /// The request is not a game in which someone is to move; nothing was searched.
    Rejected {
        /// Why.
        error: ComputerError,
    },
}
