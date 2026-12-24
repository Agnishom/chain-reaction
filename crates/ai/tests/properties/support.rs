//! Generators of graphs, end rules, setups and random games.

use std::fmt::Debug;

use chain_reaction_ai::agent::Agent;
use chain_reaction_ai::roster::{Named, by_name};
use chain_reaction_engine::game::{EndRule, Game, Setup, longest_game};
use chain_reaction_engine::graph::{ConnectedGraph, Graph, Grid, HexGrid, Induced};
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

/// Hexagonal grids with at most `max` rows and columns, and at least two cells.
pub fn hex_grids(max: usize) -> impl Strategy<Value = ConnectedGraph<HexGrid>> {
    (1..=max, 1..=max).prop_filter_map("a grid needs two cells", |(rows, cols)| {
        ConnectedGraph::new(HexGrid::new(rows, cols)).ok()
    })
}

/// Grids with holes: grids with at most `max` rows and columns, each cell kept with probability
/// 4/5, those whose kept cells are connected and at least two.
pub fn grids_with_holes(max: usize) -> impl Strategy<Value = ConnectedGraph<Induced<Grid>>> {
    (1..=max, 1..=max)
        .prop_flat_map(|(rows, cols)| {
            let grid = Grid::new(rows, cols);
            (Just(grid), vec(proptest::bool::weighted(0.8), rows * cols))
        })
        .prop_filter_map("the cells kept are connected", |(grid, keep)| {
            let kept = grid
                .vertices()
                .zip(keep)
                .filter(|&(_, keep)| keep)
                .map(|(cell, _)| cell)
                .collect();
            ConnectedGraph::new(Induced::new(grid, kept).unwrap()).ok()
        })
}

/// Two to four players.
pub fn players() -> impl Strategy<Value = Players> {
    (2u8..=4).prop_map(|count| Players::new(count).unwrap())
}

/// An end rule, to be fitted to a graph: a fixed horizon is picked among those the graph allows.
#[derive(Clone, Copy, Debug)]
pub enum Rule {
    Elimination,
    MostChips,
    OneOwner,
    FixedHorizon(Index),
    Misere,
}

impl Rule {
    /// The end rule on `graph`: a fixed horizon from 1 to the longest game.
    pub fn on<G: Graph>(self, graph: &ConnectedGraph<G>) -> EndRule {
        match self {
            Self::Elimination => EndRule::Elimination,
            Self::MostChips => EndRule::MostChips,
            Self::OneOwner => EndRule::OneOwner,
            Self::FixedHorizon(index) => EndRule::FixedHorizon {
                moves: 1 + index.index(longest_game(graph)),
            },
            Self::Misere => EndRule::Misere,
        }
    }
}

/// Every end rule.
pub fn rules() -> impl Strategy<Value = Rule> {
    prop_oneof![
        Just(Rule::Elimination),
        Just(Rule::MostChips),
        Just(Rule::OneOwner),
        any::<Index>().prop_map(Rule::FixedHorizon),
        Just(Rule::Misere),
    ]
}

/// Setups on the given graphs and players, under every end rule that allows them.
pub fn setups_of<G: Debug + Graph>(
    graphs: impl Strategy<Value = ConnectedGraph<G>>,
    players: impl Strategy<Value = Players>,
) -> impl Strategy<Value = Setup<G>> {
    (graphs, players, rules()).prop_filter_map(
        "the rule allows the players",
        |(graph, players, rule)| {
            let end_rule = rule.on(&graph);
            Setup::new(graph, players, end_rule).ok()
        },
    )
}

/// Setups on grids with at most `max` rows and columns, with two to four players, under every end
/// rule.
pub fn setups(max: usize) -> impl Strategy<Value = Setup<Grid>> {
    setups_of(grids(max), players())
}

/// The choices of a random game: each move picks among the legal moves with the next index,
/// cycling through them.
pub fn choices() -> impl Strategy<Value = Vec<Index>> {
    vec(any::<Index>(), 1..64)
}

/// Every game along a random game played to its end, from the start to the end.
pub fn random_game<G: Graph + Clone>(setup: Setup<G>, choices: &[Index]) -> Vec<Game<G>> {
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
pub fn position<G: Graph + Clone>(setup: Setup<G>, choices: &[Index], at: Index) -> Game<G> {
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
