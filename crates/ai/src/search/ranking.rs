//! Ranking: the search's value of every move of a position, for any player, under a node budget.
//!
//! The analysis mode of the web app (`docs/design/analysis-mode.md`) shows, for a position, every
//! legal move with the value of the game it leads to, seen by one player, the *viewer*, who need
//! not be the player to move. [`rank`] computes them with the machinery of [`Search`](super::Search),
//! with the viewer as its root player:
//!
//! - **Values** are those of the search ([`Value`]), for the viewer, with plies counted from the
//!   position ranked: a move that wins at once is worth [`Value::Won`]` { ply: 1 }`.
//! - **The paranoid reduction** is the search's: positions where the viewer is to move are max
//!   nodes, all others min nodes.
//! - **At depth `d`**, the value of each move is the depth-`(d − 1)` minimax value of the game
//!   after it, computed exactly: each move is searched in the full window, not in the window
//!   `(best so far, +∞)` that [`Search`](super::Search) uses at its root, which only bounds the
//!   moves that cannot be chosen. So a ranking costs more nodes than a search to the same depth.
//! - **The order** is best first for the player to move: the greatest value for the viewer if
//!   the viewer is to move, the least otherwise (the paranoid assumption), ties kept in the search
//!   order of the root (by leaf value, best first for the player to move, ties broken by keys
//!   drawn from the generator). So when the viewer is to move, the first move of a ranking to depth `d` is the
//!   move [`alpha_beta`](super::alpha_beta) chooses at depth `d` with the same seed, and its value
//!   is the root's: alpha-beta chooses the first move in search order with the greatest value.
//! - **Iterative deepening** as in [`Search`](super::Search): depth 1 values each move as a leaf
//!   and plays no nodes; then depth 2, 3, …, each a full ranking, until the next does not fit in
//!   the budget (the one cut off is discarded) or the ranking is *final*: every line reached a
//!   decided position (exact), or every move's value is a win or a loss (decisive; see
//!   [`super`] for why a decisive value found to depth `d` stays the same deeper).
//!
//! Under a node budget the ranking is a function of the turn, the viewer, the seed and the budget.
//! It need not agree with [`Search`](super::Search) under the same budget: a ranking spends more
//! nodes per depth, so it may reach a shallower depth and so another best move.

use std::num::NonZeroU32;

use chain_reaction_engine::graph::Graph;
use chain_reaction_engine::player::Player;

use super::{Certainty, Child, Searcher, Side, Value, Window, root_children};
use crate::agent::{SeededRng, Turn};
use crate::budget::{Budget, Clock, Exhausted, Meter, Unclocked};
use crate::nonempty::NonEmpty;

/// A move and the value, for the viewer, of the game after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ranked<V> {
    /// The move.
    pub vertex: V,
    /// The value of the game after it, for the viewer, with plies counted from the position
    /// ranked.
    pub value: Value,
}

/// Every move of a position, ranked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ranking<V> {
    /// Every legal move once, best first for the player to move (see the module documentation).
    pub moves: NonEmpty<Ranked<V>>,
    /// The depth of the deepest ranking that completed: each move's value is its game's value
    /// searched to one less.
    pub depth: NonZeroU32,
    /// Whether that ranking saw the end of every line.
    pub certainty: Certainty,
    /// The nodes played, including those of a ranking cut off by the budget.
    pub nodes: u64,
}

impl<V> Ranking<V> {
    /// Whether a deeper ranking would give the same values: every line ended, or every value is
    /// a win or a loss.
    fn is_final(&self) -> bool {
        self.certainty == Certainty::Exact || self.moves.iter().all(|m| m.value.is_decisive())
    }
}

/// The moves of `turn`, each with its value for `viewer`, ranked best first for the player to
/// move, by iterative deepening under a budget of `nodes` nodes, with the ties of the search order
/// broken by `rng` (see the module documentation).
///
/// Postconditions: every legal move appears once; the nodes played are at most `nodes`; the
/// result is a function of the turn, the viewer, the state of `rng` and `nodes`.
pub fn rank<G: Graph + Clone>(
    turn: &Turn<'_, G>,
    viewer: Player,
    nodes: u64,
    rng: &mut SeededRng,
) -> Ranking<G::Vertex> {
    let children = root_children(turn, viewer, rng);
    let side = Side::of(turn.player(), viewer);
    let budget = Budget::<Unclocked>::Nodes(nodes);
    let mut searcher = Searcher::new(viewer, Meter::start(&budget));
    // Each depth that does not end the deepening plays at least one node (a move that is not
    // decided is expanded below depth 1), so the budget ends it.
    let deepest = (2..=u32::MAX)
        .filter_map(NonZeroU32::new)
        .try_fold(leaves(&children, side), |done, depth| {
            if done.is_final() {
                return Err(done);
            }
            searcher
                .every_child(&children, side, depth)
                .map_err(|Exhausted| done)
        })
        .unwrap_or_else(|done| done);
    Ranking {
        nodes: searcher.meter.spent(),
        ..deepest
    }
}

/// The ranking to depth 1, which plays no nodes: each move valued as a leaf.
fn leaves<G: Graph + Clone>(children: &NonEmpty<Child<'_, G>>, side: Side) -> Ranking<G::Vertex> {
    Ranking {
        moves: ranked(
            children.map(|child| Ranked {
                vertex: child.vertex,
                value: child.value,
            }),
            side,
        ),
        depth: NonZeroU32::MIN,
        certainty: if children.iter().all(|child| child.decided) {
            Certainty::Exact
        } else {
            Certainty::Estimated
        },
        nodes: 0,
    }
}

/// The moves with their values, best first for `side`, in search order among equals.
fn ranked<V>(moves: NonEmpty<Ranked<V>>, side: Side) -> NonEmpty<Ranked<V>> {
    moves.sorted_by(|a, b| side.order(a.value, b.value))
}

impl<C: Clock> Searcher<'_, C> {
    /// The ranking to `depth` of the moves `children` of a position where `side` is to move: the
    /// value of each, searched to `depth − 1` in the full window.
    fn every_child<G: Graph + Clone>(
        &mut self,
        children: &NonEmpty<Child<'_, G>>,
        side: Side,
        depth: NonZeroU32,
    ) -> Result<Ranking<G::Vertex>, Exhausted> {
        self.certainty = Certainty::Exact;
        let below = depth.get() - 1;
        let valued = children.try_map(|child| {
            self.value(*child, below, Window::FULL).map(|value| Ranked {
                vertex: child.vertex,
                value,
            })
        })?;
        Ok(Ranking {
            moves: ranked(valued, side),
            depth,
            certainty: self.certainty,
            nodes: self.meter.spent(),
        })
    }
}
