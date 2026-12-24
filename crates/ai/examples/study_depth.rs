//! How deep the study of a position gets in a time budget: studies positions of games between
//! Greedy players on a grid (9×6 by default), with two players, deepening step by step as the
//! analysis mode does, each depth with the time left, and prints the steps completed, the
//! longest line and the time of each depth.
//!
//! The games are played under Elimination, the rule of the start screen. The viewer is the
//! player to move, as in the analysis mode; the first 5 moves of each ranking get spreads.
//!
//! ```text
//! cargo run -p chain-reaction-ai --release --example study_depth [MILLISECONDS] [ROWSxCOLS]
//! ```
//!
//! A position is left out if its game ends before it.

use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use chain_reaction_ai::agent::{Agent, Turn, seeded};
use chain_reaction_ai::budget::{Budget, SystemClock};
use chain_reaction_ai::greedy::Greedy;
use chain_reaction_ai::search::study::Study;
use chain_reaction_engine::game::{EndRule, Game, Setup};
use chain_reaction_engine::graph::{ConnectedGraph, Grid};
use chain_reaction_engine::player::Players;

/// The positions studied: after these many moves of a game between Greedy players.
const PLIES: [usize; 5] = [2, 6, 12, 24, 40];

/// The seeds of those games.
const SEEDS: std::ops::Range<u64> = 0..3;

/// The moves of each ranking that get a spread, as in the browser.
const SPREADS: usize = 5;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let budget = Duration::from_millis(
        args.first()
            .and_then(|arg| arg.parse().ok())
            .unwrap_or(1000),
    );
    let (rows, cols) = args
        .get(1)
        .and_then(|arg| arg.split_once('x'))
        .and_then(|(rows, cols)| Some((rows.parse().ok()?, cols.parse().ok()?)))
        .unwrap_or((9, 6));
    let setup = ConnectedGraph::new(Grid::new(rows, cols))
        .ok()
        .zip(Players::new(2).ok())
        .and_then(|(graph, players)| Setup::new(graph, players, EndRule::Elimination).ok());
    let Some(setup) = setup else {
        eprintln!("usage: study_depth [MILLISECONDS] [ROWSxCOLS], a grid of at least two cells");
        return;
    };
    println!(
        "{rows}×{cols}, 2 players, {} ms per position",
        budget.as_millis()
    );
    for (seed, plies) in SEEDS.flat_map(|seed| PLIES.map(|plies| (seed, plies))) {
        let Some(game) = greedy_game(setup.clone(), plies, seed) else {
            continue;
        };
        let Some(turn) = Turn::of(&game) else {
            continue;
        };
        let study = Study::new(&turn, turn.player(), &mut seeded(0));
        let clock = SystemClock::new();
        let start = Instant::now();
        let depths: Vec<String> = (1..=u32::MAX)
            .filter_map(NonZeroU32::new)
            .map_while(|steps| {
                let left = budget.checked_sub(start.elapsed())?;
                let began = Instant::now();
                let ranking = study
                    .rank(steps, &Budget::Time { limit: left, clock }, SPREADS)
                    .ok()?;
                let longest = ranking.moves().map(|m| m.line.len() + 1).max()?;
                Some((
                    ranking.is_final(),
                    format!(
                        "{steps} step(s), {longest} plies, {} ms",
                        began.elapsed().as_millis()
                    ),
                ))
            })
            .scan(false, |done, (is_final, text)| {
                (!*done).then(|| {
                    *done = is_final;
                    text
                })
            })
            .collect();
        println!(
            "seed {seed} ply {plies:>2}: {} moves; {}",
            turn.moves().iter().count(),
            depths.join("; ")
        );
    }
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
