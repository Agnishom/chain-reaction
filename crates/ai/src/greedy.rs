//! The second baseline: the move whose result evaluates best, looking one move ahead.

use chain_reaction_engine::graph::Graph;

use crate::agent::{Agent, SeededRng, Turn};
use crate::evaluation::score;

/// Plays every legal move and keeps one whose resulting game has the best
/// [`score`] for the mover; ties are broken uniformly at random.
///
/// A move that wins at once (its stabilization never ends, or nobody can move after it and the
/// mover has the most chips) scores best, so Greedy never misses a win in one move.
#[derive(Clone, Copy, Debug, Default)]
pub struct Greedy;

impl<G: Graph + Clone> Agent<G> for Greedy {
    fn choose(&self, turn: &Turn<'_, G>, rng: &mut SeededRng) -> G::Vertex {
        let mover = turn.player();
        turn.moves()
            .choose_max_by_key(|(_, after)| score(after, mover), rng)
            .0
    }
}
