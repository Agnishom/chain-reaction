//! Generators of graphs, setups and random games, a reference implementation of firing that
//! follows the rules literally, independently of the engine, and the macro that checks a property
//! on random games.

use std::collections::BTreeMap;

use chain_reaction_engine::board::{Board, Content};
use chain_reaction_engine::game::{EndRule, Game, MoveReport, Outcome, Setup, longest_game};
use chain_reaction_engine::graph::{AdjacencyGraph, ConnectedGraph, Graph, Grid, HexGrid, Induced};
use chain_reaction_engine::player::{Player, Players};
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

/// Grids with holes, connected: grids with at most `max` rows and columns, each cell kept with
/// probability 4/5, those whose kept cells are connected and at least two.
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

/// Random connected graphs on 2 to `max` vertices: a random spanning tree (each vertex after the
/// first joined to an earlier one) plus up to `n` random extra edges.
pub fn connected_graphs(max: usize) -> impl Strategy<Value = ConnectedGraph<AdjacencyGraph>> {
    (2..=max)
        .prop_flat_map(|n| {
            (
                Just(n),
                vec(any::<Index>(), n - 1),
                vec((any::<Index>(), any::<Index>()), 0..=n),
            )
        })
        .prop_map(|(n, parents, extra)| {
            let tree = parents
                .iter()
                .enumerate()
                .map(|(i, parent)| (i + 1, parent.index(i + 1)));
            let extra = extra
                .iter()
                .map(|(a, b)| (a.index(n), b.index(n)))
                .filter(|(a, b)| a != b);
            let graph = AdjacencyGraph::new(n, tree.chain(extra)).unwrap();
            ConnectedGraph::new(graph).unwrap()
        })
}

/// Arbitrary graphs on at most `max` vertices, connected or not.
pub fn arbitrary_graphs(max: usize) -> impl Strategy<Value = AdjacencyGraph> {
    (0..=max)
        .prop_flat_map(|n| (Just(n), vec((any::<Index>(), any::<Index>()), 0..=2 * n)))
        .prop_map(|(n, edges)| {
            let edges: Vec<(usize, usize)> = if n == 0 {
                Vec::new()
            } else {
                edges
                    .iter()
                    .map(|(a, b)| (a.index(n), b.index(n)))
                    .filter(|(a, b)| a != b)
                    .collect()
            };
            AdjacencyGraph::new(n, edges).unwrap()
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
    fn on<G: Graph>(self, graph: &ConnectedGraph<G>) -> EndRule {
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

/// Setups on the given graphs, players and end rules, those the engine allows.
pub fn setups_of<G: std::fmt::Debug + Graph>(
    graphs: impl Strategy<Value = ConnectedGraph<G>>,
    players: impl Strategy<Value = Players>,
    rules: impl Strategy<Value = Rule>,
) -> impl Strategy<Value = Setup<G>> {
    (graphs, players, rules).prop_filter_map(
        "the rule allows the players",
        |(graph, players, rule)| {
            let end_rule = rule.on(&graph);
            Setup::new(graph, players, end_rule).ok()
        },
    )
}

/// Setups on the given graphs, with two to four players, under the Most chips rule.
pub fn setups<G: std::fmt::Debug + Graph>(
    graphs: impl Strategy<Value = ConnectedGraph<G>>,
) -> impl Strategy<Value = Setup<G>> {
    setups_of(graphs, players(), Just(Rule::MostChips))
}

/// Setups on the given graphs, with two to four players, under every end rule they allow.
pub fn setups_under_every_rule<G: std::fmt::Debug + Graph>(
    graphs: impl Strategy<Value = ConnectedGraph<G>>,
) -> impl Strategy<Value = Setup<G>> {
    setups_of(graphs, players(), rules())
}

/// The choices of a random game: each move picks among the legal moves with the next index,
/// cycling through them.
pub fn choices() -> impl Strategy<Value = Vec<Index>> {
    vec(any::<Index>(), 1..64)
}

/// One move of a game: the game before, what the move did, and the game after.
pub struct Move<G: Graph> {
    pub before: Game<G>,
    pub report: MoveReport<G::Vertex>,
    pub after: Game<G>,
}

/// A random game played to its end: each move is chosen among the legal ones by the next choice.
pub fn random_game<G: Graph + Clone>(setup: Setup<G>, choices: &[Index]) -> Vec<Move<G>> {
    let mut moves: Vec<Move<G>> = Vec::new();
    let mut game = Game::new(setup);
    for choice in choices.iter().cycle() {
        let legal: Vec<G::Vertex> = game.legal_moves().collect();
        if legal.is_empty() {
            break;
        }
        let (after, report) = game
            .play(legal[choice.index(legal.len())])
            .expect("a legal move is accepted");
        moves.push(Move {
            before: game,
            report,
            after: after.clone(),
        });
        game = after;
        assert!(moves.len() < 100_000, "the game does not end");
    }
    moves
}

/// The number of edges of a graph, by the handshake lemma.
pub fn edges<G: Graph>(graph: &G) -> usize {
    graph.vertices().map(|v| graph.degree(v)).sum::<usize>() / 2
}

/// A board as the rules state it: the chips and the owner of every vertex.
pub type Config<V> = BTreeMap<V, (usize, Option<Player>)>;

/// The reference form of a board.
pub fn config<G: Graph>(graph: &G, board: &Board<G::Vertex>) -> Config<G::Vertex> {
    graph
        .vertices()
        .map(|v| {
            let content = match board.content(v) {
                Content::Empty => (0, None),
                Content::Owned(stack) => (stack.chips.get(), Some(stack.owner)),
            };
            (v, content)
        })
        .collect()
}

/// The unstable vertices of a configuration, in the order of vertices.
pub fn unstable<G: Graph>(graph: &G, config: &Config<G::Vertex>) -> Vec<G::Vertex> {
    config
        .iter()
        .filter(|&(&v, &(chips, _))| chips >= graph.degree(v))
        .map(|(&v, _)| v)
        .collect()
}

/// Fires `v`, literally as the rules say: `v` sends one chip to each neighbour, the neighbours
/// become owned by the owner of `v`, and `v` becomes empty if it has no chips left.
pub fn fire<G: Graph>(graph: &G, config: &Config<G::Vertex>, v: G::Vertex) -> Config<G::Vertex> {
    let (chips, owner) = config[&v];
    let left = chips - graph.degree(v);
    let mut next = config.clone();
    next.insert(v, (left, if left == 0 { None } else { owner }));
    for u in graph.neighbours(v) {
        let entry = next.get_mut(&u).unwrap();
        *entry = (entry.0 + 1, owner);
    }
    next
}

/// Fires the vertices of `order` one after another.
pub fn fire_all<G: Graph>(
    graph: &G,
    config: &Config<G::Vertex>,
    order: &[G::Vertex],
) -> Config<G::Vertex> {
    order
        .iter()
        .fold(config.clone(), |c, &v| fire(graph, &c, v))
}

/// Puts `vertices` in an order given by `choices`: each step takes the next choice among those
/// not yet taken.
pub fn permute<V: Copy>(vertices: &[V], choices: &[Index]) -> Vec<V> {
    let mut rest = vertices.to_vec();
    let mut order = Vec::new();
    for choice in choices.iter().cycle().take(vertices.len()) {
        order.push(rest.remove(choice.index(rest.len())));
    }
    order
}

/// The result by most chips, as the rules state it: the player with strictly more chips than
/// every other wins, and otherwise it is a draw.
pub fn by_most_chips<V: Copy + Ord>(players: Players, board: &Board<V>) -> Outcome {
    let chips = |p: Player| board.chips_of(p);
    players
        .all()
        .find(|&p| players.all().all(|q| q == p || chips(q) < chips(p)))
        .map_or(Outcome::Drawn, Outcome::Won)
}

/// Checks a property on random grids, hexagonal grids and grids with holes up to 6 × 6, random
/// connected graphs on up to 12 vertices, and random connected graphs on up to 4 vertices (where
/// four players are crowded: a player may find every vertex taken before their first move), with
/// setups from `$setups`; with `small`, on grids up to 4 × 4 and graphs on up to 7 vertices.
macro_rules! on_random_games {
    ($setups:path; $($property:ident),* $(,)?) => {
        $crate::support::on_random_games!(@ $setups, 6, 12; $($property),*);
    };
    ($setups:path; small $($property:ident),*) => {
        $crate::support::on_random_games!(@ $setups, 4, 7; $($property),*);
    };
    (@ $setups:path, $grid:expr, $graph:expr; $($property:ident),*) => {
        $(
            mod $property {
                use super::*;
                use $crate::support::{choices, connected_graphs, grids, grids_with_holes, hex_grids};

                proptest! {
                    #[test]
                    fn on_grids(setup in $setups(grids($grid)), choices in choices()) {
                        super::$property(setup, &choices)?;
                    }

                    #[test]
                    fn on_hex_grids(setup in $setups(hex_grids($grid)), choices in choices()) {
                        super::$property(setup, &choices)?;
                    }

                    #[test]
                    fn on_grids_with_holes(
                        setup in $setups(grids_with_holes($grid)),
                        choices in choices(),
                    ) {
                        super::$property(setup, &choices)?;
                    }

                    #[test]
                    fn on_graphs(setup in $setups(connected_graphs($graph)), choices in choices()) {
                        super::$property(setup, &choices)?;
                    }

                    #[test]
                    fn on_crowded_graphs(
                        setup in $setups(connected_graphs(4)),
                        choices in choices(),
                    ) {
                        super::$property(setup, &choices)?;
                    }
                }
            }
        )*
    };
}
pub(crate) use on_random_games;
