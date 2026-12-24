//! The data types of the analysis of a position: what the binding of [`crate::analysis`] takes
//! and reports. They follow the rules of the [parent module](super) [ref:wasm-interface-types].

use chain_reaction_ai::search;
use chain_reaction_ai::search::study;
use chain_reaction_protocol::record;
use serde::{Deserialize, Serialize};
use tsify::Tsify;

use super::{End, MoveError, Player, Settling, Setup, SetupError, Snapshot, Vertex};

/// What is studied: the game of `setup` after the moves of `history`, each move valued for the
/// player `viewer`.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StudyRequest {
    /// The setup of the game.
    pub setup: Setup,
    /// The vertices at which chips were added, in order.
    pub history: Vec<Vertex>,
    /// The player whose point of view the scores take: who need not be the player to move.
    pub viewer: Player,
}

/// A node of the study's tree to expand: the moves that lead to it from the position studied.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExpandRequest {
    /// The moves from the position studied, in order; empty for the position itself.
    pub path: Vec<Vertex>,
}

/// The study's value of the game after a move, for the viewer. A count of moves counts every
/// player's, from the position studied: a move of the position itself that wins at once wins in
/// 1.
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

/// What a move did: the explosions it set off, the chips it captured, and whether its reaction
/// never ends.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Effect {
    /// The vertices fired, counted once per firing, over every wave.
    pub explosions: u32,
    /// The chips that changed owner to the mover: the mover's chips after the move, less those
    /// before it and the chip added.
    pub captured: u32,
    /// Whether the stabilization ended or never ends.
    pub settling: Settling,
}

/// A position of the study's tree, reported once per study: the moves that lead to it from the
/// position studied, the board after the last of them, what follows, and what that move did.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TreePosition {
    /// The moves from the position studied, in order: at least one.
    pub path: Vec<Vertex>,
    /// The board after the last move, once stabilized (where the last wave left it, if the move
    /// never ends).
    pub board: Snapshot,
    /// What follows it.
    pub next: Next,
    /// What the last move did.
    pub effect: Effect,
}

/// The least and the greatest score, for the viewer, of the replies to a move, if the study
/// measured them (it does for the first few moves of a ranking).
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Spread {
    /// The extremes: `worst ≤ score ≤ best`, the move's score being `worst` when another player
    /// replies and `best` when the viewer does. Both are the score when nobody can reply within
    /// the horizon.
    Measured {
        /// The least score of a reply.
        worst: Score,
        /// The greatest score of a reply.
        best: Score,
    },
    /// Not measured.
    Unmeasured,
}

impl From<Option<study::Spread>> for Spread {
    fn from(spread: Option<study::Spread>) -> Self {
        match spread {
            Some(study::Spread { worst, best }) => Self::Measured {
                worst: worst.into(),
                best: best.into(),
            },
            None => Self::Unmeasured,
        }
    }
}

/// A move of a ranking: its score for the viewer, the moves expected after it, and its spread.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StudiedMove {
    /// The vertex at which the player to move adds a chip.
    pub vertex: Vertex,
    /// Its score for the viewer, at the study's depth.
    pub score: Score,
    /// The moves expected after it, in order, down to the end of the game or the horizon: the
    /// line along which its score is reached.
    pub line: Vec<Vertex>,
    /// The spread of its replies.
    pub spread: Spread,
}

/// A run of moves of equal score.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Tie {
    /// Their score.
    pub score: Score,
    /// The moves, at least one.
    pub moves: Vec<StudiedMove>,
}

/// Every move of a node of the study's tree, scored.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Ranking {
    /// The player to move at the node.
    pub mover: Player,
    /// Every legal move once, in runs of equal score, best first for `mover`: the greatest score
    /// for the viewer if the viewer is to move, the least otherwise (the study assumes that the
    /// others play against the viewer). Consecutive runs differ in score.
    pub ties: Vec<Tie>,
}

/// Where an expanded node lies in the tree of the study's depth.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Reach {
    /// Within the horizon: its scores are those of the study's tree, so the node's own score is
    /// that of its best move.
    Within,
    /// On the horizon or below it: its moves are studied afresh one step deep, and their scores
    /// need not agree with the node's.
    Beyond,
}

impl From<study::Reach> for Reach {
    fn from(reach: study::Reach) -> Self {
        match reach {
            study::Reach::Within => Self::Within,
            study::Reach::Beyond => Self::Beyond,
        }
    }
}

/// What one more step of a study gave.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DepthResult {
    /// The study completed one more step: every move of the position, scored to `steps` steps.
    Deepened {
        /// The steps: each runs from a turn of the viewer to the next.
        steps: u32,
        /// The moves of the longest line, the move itself included: how far ahead the study
        /// looked.
        plies: u32,
        /// The moves of the position studied.
        ranking: Ranking,
        /// The positions of the tree that this ranking names (its moves and the positions along
        /// their lines) and that no earlier answer of the study reported.
        positions: Vec<TreePosition>,
        /// Whether every line reached the end of the game, so that a deeper study would give the
        /// same: the study is over.
        exact: bool,
        /// The nodes the search played, for diagnosis.
        nodes: u32,
    },
    /// The next step did not complete in the time given: nothing changed.
    OutOfTime,
    /// The last step was exact: there is nothing deeper to study.
    Finished,
    /// The request is not a game in which someone is to move, or its viewer is not a player;
    /// nothing was searched.
    Rejected {
        /// Why.
        error: AnalysisError,
    },
}

/// Why a node cannot be expanded.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Refusal {
    /// The move at `index` (from 0) of the path is not a legal move of the position before it.
    Illegal {
        /// The position of the move in the path.
        index: u32,
    },
    /// The node is decided for the viewer (the game is over, or the viewer is out): no move
    /// changes its score.
    Decided,
}

/// The moves of a node of the study's tree, or why there are none.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ExpandResult {
    /// The node's moves, scored to `steps` steps: the study's depth (or 1 before any), or fewer
    /// if the time given ran out first.
    Expanded {
        /// The node, as asked.
        path: Vec<Vertex>,
        /// The steps of the scores.
        steps: u32,
        /// Whether the scores are those of the study's tree.
        reach: Reach,
        /// The node's moves.
        ranking: Ranking,
        /// The positions this ranking names that no earlier answer of the study reported.
        positions: Vec<TreePosition>,
        /// The nodes the search played, for diagnosis.
        nodes: u32,
    },
    /// Not even one step completed in the time given.
    OutOfTime,
    /// The node cannot be expanded.
    Refused {
        /// Why.
        refusal: Refusal,
    },
    /// The request is not a game in which someone is to move, or its viewer is not a player.
    Rejected {
        /// Why.
        error: AnalysisError,
    },
}

/// Why a position cannot be studied.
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
