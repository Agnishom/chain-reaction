//! Generators of graphs, setups and random games, and a reference implementation of firing that
//! follows the rules literally, independently of the engine.

use std::collections::BTreeMap;

use chain_reaction_engine::board::{Board, Content};
use chain_reaction_engine::game::{Game, MoveReport, Setup};
use chain_reaction_engine::graph::{AdjacencyGraph, ConnectedGraph, Graph, Grid};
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

/// Setups on the given graphs, with two to four players.
pub fn setups<G: std::fmt::Debug>(
    graphs: impl Strategy<Value = ConnectedGraph<G>>,
) -> impl Strategy<Value = Setup<G>> {
    (graphs, players()).prop_map(|(graph, players)| Setup { graph, players })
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
