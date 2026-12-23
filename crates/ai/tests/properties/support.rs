//! Generators of grids, setups and random games.

use chain_reaction_ai::agent::Agent;
use chain_reaction_ai::roster::{Named, by_name};
use chain_reaction_engine::game::{Game, Setup};
use chain_reaction_engine::graph::{ConnectedGraph, Grid};
use chain_reaction_engine::player::Players;
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;

/// Grids with at most `max` rows and columns, and at least two cells.
pub fn grids(max: usize) -> impl Strategy<Value = ConnectedGraph<Grid>> {
    (1..=max, 1..=max).prop_filter_map("a grid needs two cells", |(rows, cols)| {
        ConnectedGraph::new(Grid::new(rows, cols)).ok()
    })
}

/// Two to four players.
pub fn players() -> impl Strategy<Value = Players> {
    (2u8..=4).prop_map(|count| Players::new(count).unwrap())
}

/// Setups on grids with at most `max` rows and columns, with two to four players.
pub fn setups(max: usize) -> impl Strategy<Value = Setup<Grid>> {
    (grids(max), players()).prop_map(|(graph, players)| Setup { graph, players })
}

/// The choices of a random game: each move picks among the legal moves with the next index,
/// cycling through them.
pub fn choices() -> impl Strategy<Value = Vec<Index>> {
    vec(any::<Index>(), 1..64)
}

/// Every game along a random game played to its end, from the start to the end.
pub fn random_game(setup: Setup<Grid>, choices: &[Index]) -> Vec<Game<Grid>> {
    let mut games = vec![Game::new(setup)];
    for choice in choices.iter().cycle() {
        let game = games.last().unwrap();
        let legal: Vec<_> = game.legal_moves().collect();
        if legal.is_empty() {
            break;
        }
        let (after, _) = game.play(legal[choice.index(legal.len())]).unwrap();
        games.push(after);
        assert!(games.len() < 100_000, "the game does not end");
    }
    games
}

/// A position of a random game, picked by `at` among those where someone is to move.
pub fn position(setup: Setup<Grid>, choices: &[Index], at: Index) -> Game<Grid> {
    let mut games = random_game(setup, choices);
    // The last game is over; every game before it has someone to move.
    games.pop();
    let i = at.index(games.len());
    games.swap_remove(i)
}

/// One agent of each kind of the roster, the search with a budget small enough that whole
/// tournaments of them stay quick.
pub fn quick_agents() -> Vec<Named<Box<dyn Agent<Grid>>>> {
    ["random", "greedy", "search:64"]
        .into_iter()
        .map(|name| by_name(name).unwrap())
        .collect()
}
