//! How fast the search plays nodes: searches positions of games between Greedy players on a 9×6
//! grid, under a node budget, and prints the nodes played per second.
//!
//! ```text
//! cargo run -p chain-reaction-ai --release --example search_speed [NODES]
//! ```

use std::time::Instant;

use chain_reaction_ai::agent::{Agent, Turn, seeded};
use chain_reaction_ai::greedy::Greedy;
use chain_reaction_ai::search::Search;
use chain_reaction_engine::game::{Game, Setup};
use chain_reaction_engine::graph::{ConnectedGraph, Grid};
use chain_reaction_engine::player::Players;

/// The positions searched: after these many moves of a game between Greedy players.
const PLIES: [usize; 4] = [4, 12, 24, 40];

/// The seeds of those games.
const SEEDS: std::ops::Range<u64> = 0..4;

fn main() {
    let nodes = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(20_000);
    let (Ok(graph), Ok(players)) = (ConnectedGraph::new(Grid::new(9, 6)), Players::new(2)) else {
        eprintln!("a 9×6 grid with two players is a valid setup");
        return;
    };
    let search = Search::with_nodes(nodes);
    let (total_nodes, total_seconds) = SEEDS
        .flat_map(|seed| PLIES.map(|plies| (seed, plies)))
        .filter_map(|(seed, plies)| {
            let game = greedy_game(Setup { graph: graph.clone(), players }, plies, seed)?;
            let turn = Turn::of(&game)?;
            let start = Instant::now();
            let analysis = search.analyse(&turn, &mut seeded(seed));
            let seconds = start.elapsed().as_secs_f64();
            println!(
                "seed {seed} ply {plies:>2}: depth {} {:>8} nodes in {seconds:.3}s, {:>9.0} nodes/s",
                analysis.depth,
                analysis.nodes,
                nodes_per_second(analysis.nodes, seconds)
            );
            Some((analysis.nodes, seconds))
        })
        .fold((0, 0.0), |(n, s), (dn, ds)| (n + dn, s + ds));
    println!(
        "total: {total_nodes} nodes in {total_seconds:.3}s, {:.0} nodes/s",
        nodes_per_second(total_nodes, total_seconds)
    );
}

/// The game after `plies` moves of Greedy against Greedy from `seed`, if it lasts that long.
fn greedy_game(setup: Setup<Grid>, plies: usize, seed: u64) -> Option<Game<Grid>> {
    let mut rng = seeded(seed);
    (0..plies).try_fold(Game::new(setup), |game, _| {
        let turn = Turn::of(&game)?;
        let vertex = Greedy.choose(&turn, &mut rng);
        game.play(vertex).ok().map(|(after, _)| after)
    })
}

// A count of nodes is far below 2^52, so the conversion is exact.
#[allow(clippy::cast_precision_loss)]
fn nodes_per_second(nodes: u64, seconds: f64) -> f64 {
    nodes as f64 / seconds
}
