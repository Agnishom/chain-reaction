//! Generators of setups, seats and random games, shared by the properties.

use chain_reaction_protocol::grid::{Rules, Setup, Vertex};
use chain_reaction_protocol::host::SeatChoice;
use chain_reaction_protocol::record::Replica;
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;

/// Small grids, of 2 to 4 rows and columns, with 2 to 4 players: games stay short, and every
/// rule (captures, skips, endless stabilizations) still shows.
pub fn rules() -> impl Strategy<Value = Rules> {
    (2u32..=4, 2u32..=4, 2u32..=4).prop_map(|(rows, cols, players)| {
        Rules::new(Setup {
            rows,
            cols,
            players,
        })
        .unwrap()
    })
}

/// A choice of seats per player, here or open.
pub fn seat_choices(players: usize) -> impl Strategy<Value = Vec<SeatChoice>> {
    vec(
        prop_oneof![Just(SeatChoice::Here), Just(SeatChoice::Open)],
        players,
    )
}

/// The choices of a random game: each move picks among the legal moves with the next index.
pub fn choices() -> impl Strategy<Value = Vec<Index>> {
    vec(any::<Index>(), 0..48)
}

/// The vertices at which the player to move may add a chip; none once the game is over.
pub fn legal(replica: &Replica) -> Vec<Vertex> {
    let rules = replica.rules();
    replica
        .game()
        .legal_moves()
        .map(|cell| rules.vertex(cell))
        .collect()
}

/// The number of vertices.
pub fn vertex_count(rules: &Rules) -> u32 {
    u32::try_from(rules.cells().len()).unwrap()
}

/// The vertices at which the player to move may not add a chip, including a few that are not
/// vertices at all; every vertex once the game is over.
pub fn illegal(replica: &Replica) -> Vec<Vertex> {
    let legal = legal(replica);
    (0..vertex_count(replica.rules()) + 3)
        .map(Vertex)
        .filter(|vertex| !legal.contains(vertex))
        .collect()
}

/// The game reached by playing a legal move per choice, picked with it, until the choices run out
/// or the game is over.
pub fn random_game(rules: Rules, choices: &[Index]) -> Replica {
    choices.iter().fold(Replica::new(rules), |replica, choice| {
        let legal = legal(&replica);
        if legal.is_empty() {
            replica
        } else {
            replica.play(legal[choice.index(legal.len())]).unwrap()
        }
    })
}
