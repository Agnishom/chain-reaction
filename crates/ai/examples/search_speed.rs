//! How fast the search plays nodes: searches positions of games between Greedy players on a grid
//! (9×6 by default), with two players, under a node budget, and prints the depth reached and the
//! nodes played per second.
//!
//! The games are played under Most chips, the rule under which the figures of
//! `docs/algorithm-results.md` were measured: no player is put out, so games run long and the
//! late positions exist. The rate measures the search and the engine, not the rule.
//!
//! ```text
//! cargo run -p chain-reaction-ai --release --example search_speed [NODES] [ROWSxCOLS]
//! ```
//!
//! A position is left out if its game ends before it.

use std::time::Instant;

use chain_reaction_ai::agent::{Agent, Turn, seeded};
use chain_reaction_ai::greedy::Greedy;
use chain_reaction_ai::search::Search;
use chain_reaction_engine::game::{EndRule, Game, Setup};
use chain_reaction_engine::graph::{ConnectedGraph, Grid};
use chain_reaction_engine::player::Players;

/// The positions searched: after these many moves of a game between Greedy players.
const PLIES: [usize; 7] = [2, 6, 12, 24, 40, 60, 80];

/// The seeds of those games.
const SEEDS: std::ops::Range<u64> = 0..4;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let nodes = args
        .first()
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(20_000);
    let (rows, cols) = args
        .get(1)
        .and_then(|arg| arg.split_once('x'))
        .and_then(|(rows, cols)| Some((rows.parse().ok()?, cols.parse().ok()?)))
        .unwrap_or((9, 6));
    let setup = ConnectedGraph::new(Grid::new(rows, cols))
        .ok()
        .zip(Players::new(2).ok())
        .and_then(|(graph, players)| Setup::new(graph, players, EndRule::MostChips).ok());
    let Some(setup) = setup else {
        eprintln!("usage: search_speed [NODES] [ROWSxCOLS], a grid of at least two cells");
        return;
    };
    println!("{rows}×{cols}, 2 players, {nodes} nodes per search");
    let search = Search::with_nodes(nodes);
    let (total_nodes, total_seconds) = SEEDS
        .flat_map(|seed| PLIES.map(|plies| (seed, plies)))
        .filter_map(|(seed, plies)| {
            let game = greedy_game(setup.clone(), plies, seed)?;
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
