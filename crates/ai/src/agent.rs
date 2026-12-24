//! Agents: what chooses a move, given a game in which someone is to move.

use chain_reaction_engine::game::{Game, Status};
use chain_reaction_engine::graph::Graph;
use chain_reaction_engine::player::Player;
use rand::SeedableRng;

use crate::nonempty::NonEmpty;

/// The random number generator every agent draws from: the `ChaCha8` stream cipher, seeded
/// explicitly.
///
/// Its stream for a seed is fixed by the algorithm and does not depend on the platform, so a game
/// played in the browser replays natively.
pub type SeededRng = rand_chacha::ChaCha8Rng;

/// The generator for a seed.
#[must_use]
pub fn seeded(seed: u64) -> SeededRng {
    SeededRng::seed_from_u64(seed)
}

/// A game in which a player is to move, with every move they may make and the game it leads to.
///
/// Only [`Turn::of`] creates one, from a game that is not over; such a game always has a legal
/// move (the engine passes over the players who have none, and ends the game when nobody has).
#[derive(Clone, Debug)]
pub struct Turn<'g, G: Graph> {
    game: &'g Game<G>,
    player: Player,
    moves: NonEmpty<(G::Vertex, Game<G>)>,
}

impl<'g, G: Graph + Clone> Turn<'g, G> {
    /// The turn of the player to move in `game`, or `None` if the game is over.
    ///
    /// Its moves are the engine's legal moves, in the order the engine lists them, each with the
    /// game after it.
    #[must_use]
    pub fn of(game: &'g Game<G>) -> Option<Self> {
        let player = match game.status() {
            Status::ToMove { player, .. } => *player,
            Status::Over { .. } => return None,
        };
        // The engine accepts every move it reports as legal, so nothing is dropped here.
        let moves = NonEmpty::new(
            game.legal_moves()
                .filter_map(|v| game.play(v).ok().map(|(after, _)| (v, after))),
        )?;
        Some(Self {
            game,
            player,
            moves,
        })
    }
}

impl<G: Graph> Turn<'_, G> {
    /// The game.
    #[must_use]
    pub fn game(&self) -> &Game<G> {
        self.game
    }

    /// The player to move.
    #[must_use]
    pub fn player(&self) -> Player {
        self.player
    }

    /// The legal moves, each with the game after it.
    #[must_use]
    pub fn moves(&self) -> &NonEmpty<(G::Vertex, Game<G>)> {
        &self.moves
    }
}

/// Something that chooses a move.
///
/// **Law** (checked by a property test for every agent of the [`roster`](crate::roster), on
/// random games under every end rule, over small grids, hexagonal grids and grids with holes):
///
/// - *legality:* the vertex returned is one of the turn's [moves](Turn::moves), which are the
///   engine's legal moves;
/// - *determinism:* the vertex returned depends only on the turn and the state of the generator,
///   so the same seed gives the same choice.
///
/// An agent sees only the game (through the turn); it keeps no hidden state between calls. So a
/// game between agents replays from its seed. A search under a time budget breaks determinism,
/// since what it finds in the time depends on the machine; it is therefore not an agent (see
/// [`Search`](crate::search::Search)), and its games replay only from their recorded moves.
pub trait Agent<G: Graph> {
    /// The move to make in `turn`, drawing any randomness from `rng`.
    fn choose(&self, turn: &Turn<'_, G>, rng: &mut SeededRng) -> G::Vertex;
}
