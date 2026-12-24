//! The explicit evaluation of a position, from the point of view of one player.
//!
//! A position is *decided* for a player when the game is over, or when the player is out (under
//! Elimination, a player who is out never moves again and cannot win, so the game is lost for
//! them though it goes on). A decided position is scored exactly ([`Score::Won`],
//! [`Score::Lost`], or a draw at 0), from the engine's
//! [`End::outcome`](chain_reaction_engine::game::End::outcome) and [`Game::out`]: whatever the
//! end rule, the engine alone says whether and how a game ended, and who is out. Any other
//! position is estimated by [`evaluate`], a function of the board alone (not of whose turn it
//! is, nor of the history, nor of the end rule), as a weighted sum of three terms. For a player `p`, call a vertex
//! *critical* if it holds one chip fewer than its degree, so that one more chip makes it fire;
//! an empty vertex is never critical.
//!
//! - **Material:** `p`'s chips minus the chips of the opponent with the most, weighted by
//!   [`CHIP`]. The game is won on chips, so this is the main term.
//! - **Safe critical vertices:** each critical vertex of `p` with no critical enemy neighbour
//!   counts [`SAFE_CRITICAL`]: it is a threat (a chip there fires it and captures its
//!   neighbours) that no enemy can defuse by firing into it first.
//! - **Vulnerable critical vertices:** each critical vertex of `p` with a critical enemy
//!   neighbour counts [`VULNERABLE`] against: the enemy can fire into it and capture it.
//!
//! The weights are reasoned, not tuned to the benchmarks (see the preamble on Goodhart's law); a
//! chip is worth 2, so that the other terms can be worth half a chip. They were reasoned for a
//! game won on chips; the estimate is the same under every end rule, which is a limit: under
//! Misère, for instance, a critical vertex is also a way to lose.

use std::collections::BTreeMap;

use chain_reaction_engine::board::Board;
use chain_reaction_engine::game::{Game, Outcome, Status};
use chain_reaction_engine::graph::Graph;
use chain_reaction_engine::player::{Player, Players};

/// The weight of one chip of material.
pub const CHIP: i64 = 2;

/// The bonus for a safe critical vertex: half a chip. It may capture its neighbours, but it is
/// a threat, not yet chips.
pub const SAFE_CRITICAL: i64 = 1;

/// The penalty for a vulnerable critical vertex: a chip and a half. Its capture would cost at
/// least its chip and give the captor at least two more (theirs fires into it), but whether the
/// enemy takes it depends on what else is on the board.
pub const VULNERABLE: i64 = 3;

/// The value of a position to a player. The order is the player's preference: a loss, then any
/// estimate (worse to better), then a win.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Score {
    /// The game is over and someone else won, or the player is out.
    Lost,
    /// The position is not decided, and this is [`evaluate`]'s estimate; or it is drawn, at 0.
    Estimate(i64),
    /// The game is over and the player won.
    Won,
}

/// The exact score of `game` for `player`, if the position is decided for them (see the module
/// documentation): the game is over, or `player` is out and so has lost.
#[must_use]
pub fn exact<G: Graph + Clone>(game: &Game<G>, player: Player) -> Option<Score> {
    match game.status() {
        Status::Over { end, .. } => Some(match end.outcome() {
            Outcome::Won(winner) if winner == player => Score::Won,
            Outcome::Won(_) => Score::Lost,
            Outcome::Drawn => Score::Estimate(0),
        }),
        Status::ToMove { .. } => game.out().any(|p| p == player).then_some(Score::Lost),
    }
}

/// The score of `game` for `player`: exact if the position is decided for them, estimated
/// otherwise.
#[must_use]
pub fn score<G: Graph + Clone>(game: &Game<G>, player: Player) -> Score {
    exact(game, player).unwrap_or_else(|| {
        Score::Estimate(evaluate(
            game.setup().graph(),
            game.setup().players(),
            game.board(),
            player,
        ))
    })
}

/// The estimate of a board for `player`: the weighted sum of the module documentation.
#[must_use]
pub fn evaluate<G: Graph>(
    graph: &G,
    players: Players,
    board: &Board<G::Vertex>,
    player: Player,
) -> i64 {
    let best_opponent = players
        .all()
        .filter(|&q| q != player)
        .map(|q| board.chips_of(q))
        .max()
        .unwrap_or(0);
    let material = count(board.chips_of(player)) - count(best_opponent);

    // The critical vertices and their owners.
    let critical: BTreeMap<G::Vertex, Player> = board
        .stacks()
        .filter(|&(v, stack)| stack.chips.get() + 1 == graph.degree(v))
        .map(|(v, stack)| (v, stack.owner))
        .collect();
    let threatened = |v: G::Vertex| {
        graph
            .neighbours(v)
            .any(|u| critical.get(&u).is_some_and(|&owner| owner != player))
    };
    let (vulnerable, safe): (Vec<G::Vertex>, Vec<G::Vertex>) = critical
        .iter()
        .filter(|&(_, &owner)| owner == player)
        .map(|(&v, _)| v)
        .partition(|&v| threatened(v));

    CHIP * material + SAFE_CRITICAL * count(safe.len()) - VULNERABLE * count(vulnerable.len())
}

/// A number of chips or vertices as a signed count, saturating: no board comes near `i64::MAX`.
fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}
