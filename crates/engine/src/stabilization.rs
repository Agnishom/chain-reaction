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

use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::num::NonZeroUsize;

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

/// Stabilizes the board of a move by firing waves, with the stopping test of the module
/// documentation.
///
/// Postconditions: each wave fires exactly the vertices unstable on the board before it; the
/// board is stable after the last wave exactly when the stabilization settles as
/// [`Settling::Stable`]; otherwise every vertex of the graph is among the fired vertices of some
/// wave.
pub(crate) fn stabilize<G: Graph>(
    graph: &ConnectedGraph<G>,
    placed: &Placed<G::Vertex>,
) -> Stabilization<G::Vertex> {
    let mover = placed.mover();
    // The waves so far, the vertices fired so far, and the board they reached: local state of a
    // loop whose termination rests on a theorem (see the module documentation).
    let mut waves = Vec::new();
    let mut fired = BTreeSet::new();
    let mut board = placed.board().clone();
    loop {
        match board.stability(graph) {
            Stability::Stable(stable) => {
                return Stabilization {
                    waves,
                    settling: Settling::Stable(stable),
                };
            }
            Stability::Unstable(unstable) => {
                let wave = fire_wave(graph, &unstable, mover);
                fired.extend(wave.fired.iter().copied());
                board = wave.after.clone();
                waves.push(wave);
                if graph.vertices().all(|v| fired.contains(&v)) {
                    return Stabilization {
                        waves,
                        settling: Settling::Endless(board),
                    };
                }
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
/// [`Placed`] guarantees the move starts from a stable board. A vertex that fires down to no chips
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
