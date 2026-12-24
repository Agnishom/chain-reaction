//! Stabilization in waves, and the exact test for a stabilization that never ends.
//!
//! A *wave* fires every vertex that is unstable when the wave starts, each exactly once. A vertex
//! that receives chips from others during the wave still fires only once in it; if it still holds
//! at least its degree in chips afterwards, it fires again in the next wave. Firing the vertices of
//! a wave one after another, in any order, is a legal firing sequence, since a vertex unstable at
//! the start of the wave only gains chips until it fires; so waves are a legal way to stabilize
//! (Lean: `legal_sequenceOfWaves` in `theory/ChainReaction/Waves.lean`). By the abelian property,
//! the board a stabilization ends on, owners included, does not depend on the order of firing
//! (Lean: `Board.play_eq_of_isMove` in `theory/ChainReaction/Owners.lean`).
//!
//! **The stopping test.** Waves are fired until the board is stable (the stabilization ends) or
//! every vertex of the graph has fired at least once during this stabilization (it never ends).
//! The test is exact: a stabilization that ends leaves some vertex unfired (Lean:
//! `Stabilizes.exists_not_mem`), and one in which some legal firing sequence fires every vertex
//! never ends (Lean: `diverges_iff_exists_legal_forall_mem`, both in
//! `theory/ChainReaction/Divergence.lean`). On a connected graph one of the two happens after
//! finitely many waves (Lean: `exists_runWavesUntilAllFired` in `Waves.lean`), so the loop below
//! terminates; [`ConnectedGraph`] carries that precondition.
//!
//! **The waves after the test.** A stabilization that never ends is reported up to the wave that
//! completes the test. The waves that would follow are [`Waves`], a lazy iterator that fires one
//! wave at a time from the board the test stopped on (see [`crate::game::Game::reaction`]). It
//! never ends, and holds only the board it has reached, so it runs in constant memory however
//! long it is followed. Its waves are eventually periodic, since there are finitely many boards
//! and each wave is determined by the board before it; nothing here relies on that.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::mem;
use std::num::NonZeroUsize;
use std::ops::ControlFlow;

use crate::board::{Board, Placed, Stability, Stable, Stack, Unstable};
use crate::graph::{ConnectedGraph, Graph};
use crate::player::Player;

/// One wave of a stabilization.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wave<V> {
    fired: BTreeSet<V>,
    captured: BTreeSet<V>,
    after: Board<V>,
}

impl<V> Wave<V> {
    /// The vertices that fired: those unstable when the wave started. Never empty.
    #[must_use]
    pub fn fired(&self) -> &BTreeSet<V> {
        &self.fired
    }

    /// The vertices captured in the wave: those whose owner changed from one player to another.
    #[must_use]
    pub fn captured(&self) -> &BTreeSet<V> {
        &self.captured
    }

    /// The board after the wave.
    #[must_use]
    pub fn after(&self) -> &Board<V> {
        &self.after
    }
}

/// How a stabilization settles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Settling<V> {
    /// It ends, on a stable board.
    Stable(Stable<V>),
    /// It never ends: every vertex has fired. The board is the one on which this was found.
    Endless(Board<V>),
}

/// A stabilization: its waves, and how it settles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stabilization<V> {
    waves: Vec<Wave<V>>,
    settling: Settling<V>,
}

impl<V> Stabilization<V> {
    /// The waves, in order. Empty if the board was stable to begin with.
    #[must_use]
    pub fn waves(&self) -> &[Wave<V>] {
        &self.waves
    }

    /// How the stabilization settles.
    #[must_use]
    pub fn settling(&self) -> &Settling<V> {
        &self.settling
    }
}

/// The waves of a move, fired one after another from a board reached during it, until a board
/// is stable: an iterator that ends exactly when the stabilization does, and never ends
/// otherwise.
///
/// Each wave fires exactly the vertices unstable on the board before it. Every wave fires at
/// least one vertex, keeps the number of chips, and moves only the mover's chips (see
/// [`fire_wave`]). The iterator holds the graph (or a reference to it: a reference to a graph is
/// a graph), the mover and the board reached, nothing more.
///
/// Only the engine starts one, from the board of a move: [`stabilize`] follows it from the chip
/// placed, and [`crate::game::Game::reaction`] from the board a stabilization that never ends
/// was found on. Precondition, which these establish: the board is reached by a move of `mover`
/// from a stable board, so every vertex that can fire holds the mover's chips.
#[derive(Clone, Debug)]
pub struct Waves<G: Graph> {
    graph: G,
    mover: Player,
    board: Board<G::Vertex>,
}

impl<G: Graph> Waves<G> {
    /// The waves of a move of `mover` from `board`, on `graph`; under the precondition of the
    /// type.
    pub(crate) fn new(graph: G, mover: Player, board: Board<G::Vertex>) -> Self {
        Self {
            graph,
            mover,
            board,
        }
    }

    /// Fires the next wave, or gives the stable board the waves have reached.
    fn advance(&mut self) -> ControlFlow<Stable<G::Vertex>, Wave<G::Vertex>> {
        // The board is taken, not cloned: this is the engine's hot path (every move, and every
        // position the search expands). A wave puts back the board after it. A stable board ends
        // the waves and is given away; the empty board left in its place is stable too, so the
        // iterator stays ended.
        match mem::replace(&mut self.board, Board::empty()).stability(&self.graph) {
            Stability::Stable(stable) => ControlFlow::Break(stable),
            Stability::Unstable(unstable) => {
                let wave = fire_wave(&self.graph, &unstable, self.mover);
                self.board = wave.after.clone();
                ControlFlow::Continue(wave)
            }
        }
    }
}

impl<G: Graph> Iterator for Waves<G> {
    type Item = Wave<G::Vertex>;

    fn next(&mut self) -> Option<Wave<G::Vertex>> {
        match self.advance() {
            ControlFlow::Continue(wave) => Some(wave),
            ControlFlow::Break(_) => None,
        }
    }
}

/// Stabilizes the board of a move by firing waves, with the stopping test of the module
/// documentation: it follows [`Waves`] from the chip placed until they end or every vertex has
/// fired.
///
/// Postconditions: each wave fires exactly the vertices unstable on the board before it; the
/// board is stable after the last wave exactly when the stabilization settles as
/// [`Settling::Stable`]; otherwise every vertex of the graph is among the fired vertices of some
/// wave, and the waves from the board it settles on are [`Waves`] from that board.
pub(crate) fn stabilize<G: Graph>(
    graph: &ConnectedGraph<G>,
    placed: &Placed<G::Vertex>,
) -> Stabilization<G::Vertex> {
    // The waves so far and the vertices fired so far: local state of a loop whose termination
    // rests on a theorem (see the module documentation).
    let mut next = Waves::new(graph, placed.mover(), placed.board().clone());
    let mut waves = Vec::new();
    let mut fired = BTreeSet::new();
    loop {
        match next.advance() {
            ControlFlow::Break(stable) => {
                return Stabilization {
                    waves,
                    settling: Settling::Stable(stable),
                };
            }
            ControlFlow::Continue(wave) => {
                fired.extend(wave.fired.iter().copied());
                if graph.vertices().all(|v| fired.contains(&v)) {
                    let board = wave.after.clone();
                    waves.push(wave);
                    return Stabilization {
                        waves,
                        settling: Settling::Endless(board),
                    };
                }
                waves.push(wave);
            }
        }
    }
}

/// Fires one wave of a move of `mover`: every unstable vertex loses its degree in chips, and
/// every vertex gains one chip per unstable neighbour.
///
/// A vertex that receives a chip becomes the mover's. Chips carry the owner of the vertex that
/// fires them, and during a move from a stable board every vertex that can fire is the mover's
/// (Lean: `Board.owner_eq_of_unstable` in `theory/ChainReaction/Owners.lean`); the typestate
/// [`Placed`] guarantees the move starts from a stable board, and [`Waves`] only ever starts from
/// a board of such a move. A vertex that fires down to no chips
/// becomes empty; one that keeps chips and receives none keeps its owner.
fn fire_wave<G: Graph>(
    graph: &G,
    unstable: &Unstable<G::Vertex>,
    mover: Player,
) -> Wave<G::Vertex> {
    let before = unstable.board();
    let firing = unstable.firing();
    let affected: BTreeSet<G::Vertex> = firing
        .keys()
        .flat_map(|&v| iter::once(v).chain(graph.neighbours(v)))
        .collect();
    let updates: BTreeMap<G::Vertex, Option<Stack>> = affected
        .into_iter()
        .map(|w| {
            let kept = firing.get(&w).copied().unwrap_or_else(|| before.stack(w));
            let received = graph
                .neighbours(w)
                .filter(|u| firing.contains_key(u))
                .count();
            let after = match NonZeroUsize::new(received) {
                None => kept,
                Some(received) => Some(Stack {
                    owner: mover,
                    chips: kept.map_or(received, |k| k.chips.saturating_add(received.get())),
                }),
            };
            (w, after)
        })
        .collect();
    let captured = updates
        .iter()
        .filter(|&(&w, after)| match (before.stack(w), after) {
            (Some(old), Some(new)) => old.owner != new.owner,
            (Some(_) | None, None) | (None, Some(_)) => false,
        })
        .map(|(&w, _)| w)
        .collect();
    let after = Board::from_stacks(
        before
            .stacks()
            .filter(|(v, _)| !updates.contains_key(v))
            .chain(
                updates
                    .iter()
                    .filter_map(|(&v, stack)| stack.map(|s| (v, s))),
            ),
    );
    Wave {
        fired: firing.keys().copied().collect(),
        captured,
        after,
    }
}
