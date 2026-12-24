//! The law of agents, for every agent of the roster, under every end rule, on grids, hexagonal
//! grids and grids with holes; what Greedy promises; uniform choices and stable sorts; and the
//! evaluation's independence of how the board is drawn.

use std::fmt::Debug;

use chain_reaction_ai::agent::{Agent, Turn, seeded};
use chain_reaction_ai::evaluation::{Score, score};
use chain_reaction_ai::greedy::Greedy;
use chain_reaction_ai::nonempty::NonEmpty;
use chain_reaction_ai::roster::roster;
use chain_reaction_engine::game::{Game, Setup};
use chain_reaction_engine::graph::{Cell, ConnectedGraph, Graph, Grid};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;

use crate::support::{
    choices, grids, grids_with_holes, hex_grids, players, position, random_game, setups, setups_of,
};

/// The law of [`Agent`], for every agent of the roster: at a position of a random game, the vertex
/// chosen is a legal move, and choosing again from the same seed gives the same vertex.
fn every_agent_obeys_the_law<G: Graph + Clone + 'static>(
    setup: Setup<G>,
    choices: &[Index],
    at: Index,
    seed: u64,
) -> Result<(), TestCaseError>
where
    G::Vertex: Debug,
{
    let game = position(setup, choices, at);
    let turn = Turn::of(&game).unwrap();
    let legal: Vec<G::Vertex> = game.legal_moves().collect();
    for agent in &roster::<G>() {
        let chosen = agent.value.choose(&turn, &mut seeded(seed));
        prop_assert!(legal.contains(&chosen), "{} chose {:?}", agent.name, chosen);
        prop_assert_eq!(agent.value.choose(&turn, &mut seeded(seed)), chosen);
    }
    Ok(())
}

proptest! {
    // Every agent with its default budget, the search's being the costly one: fewer cases keep
    // the test quick.
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// The law of agents under every end rule, on grids.
    #[test]
    fn every_agent_obeys_the_law_on_grids(
        setup in setups_of(grids(4), players()),
        choices in choices(),
        at: Index,
        seed: u64,
    ) {
        every_agent_obeys_the_law(setup, &choices, at, seed)?;
    }

    /// The law of agents under every end rule, on hexagonal grids.
    #[test]
    fn every_agent_obeys_the_law_on_hex_grids(
        setup in setups_of(hex_grids(4), players()),
        choices in choices(),
        at: Index,
        seed: u64,
    ) {
        every_agent_obeys_the_law(setup, &choices, at, seed)?;
    }

    /// The law of agents under every end rule, on grids with holes.
    #[test]
    fn every_agent_obeys_the_law_on_grids_with_holes(
        setup in setups_of(grids_with_holes(4), players()),
        choices in choices(),
        at: Index,
        seed: u64,
    ) {
        every_agent_obeys_the_law(setup, &choices, at, seed)?;
    }
}

proptest! {
    /// Greedy never misses a win in one move: wherever some move wins at once, its move does.
    #[test]
    fn greedy_takes_a_win_in_one(setup in setups(4), choices in choices(), seed: u64) {
        for game in random_game(setup, &choices) {
            let Some(turn) = Turn::of(&game) else { continue };
            let mover = turn.player();
            let wins = |v: Cell| score(&game.play(v).unwrap().0, mover) == Score::Won;
            if turn.moves().iter().any(|&(v, _)| wins(v)) {
                prop_assert!(wins(Greedy.choose(&turn, &mut seeded(seed))));
            }
        }
    }

    /// A choice among the elements with the greatest key has the greatest key, and, over many
    /// seeds, every such element is chosen.
    #[test]
    fn choices_are_maximal_and_reach_every_tie(keys in vec(0u8..3, 1..8)) {
        let items = NonEmpty::new(keys.iter().copied().enumerate()).unwrap();
        let best = keys.iter().copied().max().unwrap();
        let chosen: std::collections::BTreeSet<usize> = (0..256)
            .map(|seed| items.choose_max_by_key(|&(_, k)| k, &mut seeded(seed)).0)
            .collect();
        let maximal = keys.iter().enumerate().filter(|&(_, &k)| k == best).map(|(i, _)| i);
        prop_assert!(chosen.iter().all(|&i| keys[i] == best));
        prop_assert_eq!(chosen, maximal.collect());
    }

    /// Sorting a nonempty sequence is the standard library's stable sort: elements with equal
    /// keys keep their order.
    #[test]
    fn sorting_is_stable(keys in vec(0u8..3, 1..8)) {
        let items = NonEmpty::new(keys.iter().copied().enumerate()).unwrap();
        let sorted: Vec<(usize, u8)> =
            items.sorted_by(|a, b| a.1.cmp(&b.1)).iter().copied().collect();
        let mut expected: Vec<(usize, u8)> = keys.iter().copied().enumerate().collect();
        expected.sort_by_key(|&(_, k)| k);
        prop_assert_eq!(sorted, expected);
    }

    /// The evaluation depends on the position only up to isomorphism: the same game played on the
    /// transposed grid, move for move, scores the same for every player at every move.
    #[test]
    fn evaluation_is_invariant_under_transposition(
        setup in setups(4),
        choices in choices(),
    ) {
        let grid = *setup.graph().graph();
        let transposed = Grid::new(grid.cols(), grid.rows());
        let flip = |c: Cell| transposed.cell(c.col(), c.row()).unwrap();
        let players = setup.players();
        let end_rule = setup.end_rule();
        let games = random_game(setup, &choices);
        let history = games.last().unwrap().history().to_vec();
        let mut mirror = Game::new(
            Setup::new(ConnectedGraph::new(transposed).unwrap(), players, end_rule).unwrap(),
        );
        let same = |game: &Game<Grid>, mirror: &Game<Grid>| {
            players.all().all(|p| score(game, p) == score(mirror, p))
        };
        for (game, &v) in games.iter().zip(&history) {
            prop_assert!(same(game, &mirror));
            mirror = mirror.play(flip(v)).unwrap().0;
        }
        prop_assert!(same(games.last().unwrap(), &mirror));
    }
}
