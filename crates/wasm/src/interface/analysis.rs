//! The data types of the analysis of a position: what the binding of [`crate::analysis`] takes
//! and reports. They follow the rules of the [parent module](super) [ref:wasm-interface-types].

use chain_reaction_ai::search;
use chain_reaction_protocol::record;
use serde::{Deserialize, Serialize};
use tsify::Tsify;

use super::{End, MoveError, Player, Setup, SetupError, Snapshot, Vertex};

/// What is asked: every move of the game of `setup` after the moves of `history`, each valued
/// for the player `viewer`, by a search of at most `nodes` nodes.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisRequest {
    /// The setup of the game.
    pub setup: Setup,
    /// The vertices at which chips were added, in order.
    pub history: Vec<Vertex>,
    /// The player whose point of view the scores take: who need not be the player to move.
    pub viewer: Player,
    /// The nodes the search may play (moves played through the engine): a fixed budget, so that
    /// the same request gets the same answer on every machine.
    pub nodes: u32,
}

/// The search's value of the game after a move, for the viewer. A count of moves counts every
/// player's, from the move valued, which is the first.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Score {
    /// The viewer wins within `moves` moves, whatever the others play.
    Won {
        /// The moves, at least 1.
        moves: u32,
    },
    /// The viewer loses (someone else wins, or the viewer is out) within `moves` moves, if the
    /// others play against them.
    Lost {
        /// The moves, at least 1.
        moves: u32,
    },
    /// The evaluation, in half chips, for the viewer, at the search's horizon; or 0 for a draw.
    Estimate {
        /// Greater is better for the viewer.
        value: i32,
    },
}

impl From<search::Value> for Score {
    fn from(value: search::Value) -> Self {
        match value {
            search::Value::Won { ply } => Self::Won { moves: ply },
            search::Value::Lost { ply } => Self::Lost { moves: ply },
            search::Value::Estimate(estimate) => Self::Estimate {
                // Estimates are counts of chips and vertices, far within an `i32`.
                value: i32::try_from(estimate).unwrap_or(if estimate < 0 {
                    i32::MIN
                } else {
                    i32::MAX
                }),
            },
        }
    }
}

/// What follows a move: someone's turn, or the end of the game.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Next {
    /// The player to move after it.
    ToMove {
        /// Who.
        player: Player,
    },
    /// The game is over.
    Over {
        /// Why it ended, and who won.
        end: End,
    },
}

/// A move of the position analysed, its score, and the board it leads to.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RankedMove {
    /// The vertex at which the player to move adds a chip.
    pub vertex: Vertex,
    /// The search's value of the game after it, for the viewer.
    pub score: Score,
    /// The board after the move, once stabilized (where the last wave left it, if the move never
    /// ends).
    pub board: Snapshot,
    /// What follows it.
    pub next: Next,
}

/// Why a position cannot be analysed.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AnalysisError {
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
    /// The viewer is not a player of the setup.
    NotAPlayer,
}

impl From<record::RecordError> for AnalysisError {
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

/// The moves of a position, ranked, or why there are none.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AnalysisResult {
    /// Every legal move once, best first for the player to move: the greatest score for the
    /// viewer if the viewer is to move, the least otherwise (the search assumes that the others
    /// play against the viewer).
    Ranked {
        /// The player to move.
        mover: Player,
        /// The moves.
        moves: Vec<RankedMove>,
        /// The depth the search reached: each score is its game searched one move less deep.
        depth: u32,
        /// The nodes the search played, for diagnosis.
        nodes: u32,
    },
    /// The request is not a game in which someone is to move, or its viewer is not a player;
    /// nothing was searched.
    Rejected {
        /// Why.
        error: AnalysisError,
    },
}
