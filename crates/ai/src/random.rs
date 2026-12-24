//! The first baseline: a uniformly random legal move.

use chain_reaction_engine::graph::Graph;

use crate::agent::{Agent, SeededRng, Turn};

/// Plays a legal move chosen uniformly at random.
#[derive(Clone, Copy, Debug, Default)]
pub struct Random;

impl<G: Graph> Agent<G> for Random {
    fn choose(&self, turn: &Turn<'_, G>, rng: &mut SeededRng) -> G::Vertex {
        turn.moves().choose(rng).0
    }
}
