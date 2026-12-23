//! The search: alpha-beta computes the minimax value; iterative deepening plays the move of
//! alpha-beta at the depth it reaches, and stops only when it must; the choice is a function of
//! the seed and the budget; and the search takes a win in one and avoids a loss in two, on random
//! positions and on positions made by hand.

use std::cell::Cell as Shared;
use std::num::NonZeroU32;
use std::time::Duration;

use chain_reaction_ai::agent::{Agent, Turn, seeded};
use chain_reaction_ai::budget::{Budget, Clock};
use chain_reaction_ai::evaluation::{Score, score};
use chain_reaction_ai::greedy::Greedy;
use chain_reaction_ai::search::{Certainty, Ply, Search, Value, alpha_beta};
use chain_reaction_engine::game::{Game, Setup};
use chain_reaction_engine::graph::{Cell, ConnectedGraph, Grid};
use chain_reaction_engine::player::{Player, Players};
use proptest::prelude::*;
use proptest::sample::Index;

use crate::support::{choices, grids, position, random_game, setups};

/// Setups on grids of at most 3×3, with two or three players: small enough for plain minimax.
fn small_setups() -> impl Strategy<Value = Setup<Grid>> {
    (grids(3), 2u8..=3).prop_map(|(graph, count)| Setup {
        graph,
        players: Players::new(count).unwrap(),
    })
}

/// The paranoid minimax value of `game` for `root` searched to `depth`, `ply` moves from the
/// root: straight from the definition, with no pruning.
fn minimax(game: &Game<Grid>, root: Player, depth: u32, ply: Ply) -> Value {
    let leaf = Value::of(score(game, root), ply);
    match Turn::of(game) {
        None => leaf,
        Some(_) if depth == 0 => leaf,
        Some(turn) => {
            let values = turn
                .moves()
                .iter()
                .map(|(_, after)| minimax(after, root, depth - 1, ply + 1));
            if turn.player() == root {
                values.max().unwrap()
            } else {
                values.min().unwrap()
            }
        }
    }
}

/// A search to at most `max_depth`, with a budget of `nodes`.
fn search(nodes: u64, max_depth: u32) -> Search {
    Search {
        budget: Budget::Nodes(nodes),
        max_depth: NonZeroU32::new(max_depth).unwrap(),
    }
}

/// Whether the player to move in `game` loses at once by playing `v`, or gives the next player,
/// another, a move after which they have lost.
fn refuted(game: &Game<Grid>, v: Cell) -> bool {
    let me = Turn::of(game).unwrap().player();
    let after = game.play(v).unwrap().0;
    score(&after, me) == Score::Lost
        || Turn::of(&after).is_some_and(|turn| {
            turn.player() != me
                && turn
                    .moves()
                    .iter()
                    .any(|(_, reply)| score(reply, me) == Score::Lost)
        })
}

/// A clock that advances by `tick` each time it is read: time that passes as the search works,
/// deterministically.
struct Ticking {
    now: Shared<Duration>,
    tick: Duration,
}

impl Clock for Ticking {
    fn elapsed(&self) -> Duration {
        let now = self.now.get() + self.tick;
        self.now.set(now);
        now
    }
}

proptest! {
    /// Alpha-beta to depth `d` finds the minimax value of the root, its move has that value,
    /// and a value it calls exact is the value at any greater depth.
    #[test]
    fn alpha_beta_is_minimax(
        setup in small_setups(),
        choices in choices(),
        at: Index,
        depth in 1u32..=4,
        seed: u64,
    ) {
        let game = position(setup, &choices, at);
        let turn = Turn::of(&game).unwrap();
        let root = turn.player();
        let analysis = alpha_beta(&turn, NonZeroU32::new(depth).unwrap(), &mut seeded(seed));
        prop_assert_eq!(analysis.value, minimax(&game, root, depth, 0));
        let chosen = game.play(analysis.best).unwrap().0;
        prop_assert_eq!(minimax(&chosen, root, depth - 1, 1), analysis.value);
        if analysis.certainty == Certainty::Exact {
            prop_assert_eq!(minimax(&game, root, depth + 1, 0), analysis.value);
        }
    }

    /// Iterative deepening under any budget plays the move, and reports the value, of plain
    /// alpha-beta at the depth it reaches; it plays no more nodes than its budget; and it stops
    /// short of its maximum depth only when the move is forced, the value is exact, or the next
    /// depth would not fit in the budget.
    #[test]
    fn deepening_is_alpha_beta_at_the_depth_it_reaches(
        setup in small_setups(),
        choices in choices(),
        at: Index,
        max_depth in 1u32..=4,
        nodes in 0u64..3000,
        seed: u64,
    ) {
        let game = position(setup, &choices, at);
        let turn = Turn::of(&game).unwrap();
        let forced = turn.moves().tail().is_empty();
        let analysis = search(nodes, max_depth).analyse(&turn, &mut seeded(seed));
        let plain = |depth: u32| alpha_beta(&turn, NonZeroU32::new(depth).unwrap(), &mut seeded(seed));
        let reached = plain(analysis.depth.get());
        prop_assert_eq!(analysis.best, reached.best);
        if !forced {
            prop_assert_eq!(analysis.value, reached.value);
            prop_assert_eq!(analysis.certainty, reached.certainty);
        }
        prop_assert!(analysis.depth.get() <= max_depth);
        prop_assert!(analysis.nodes <= nodes);
        let stopped_early = analysis.depth.get() < max_depth
            && !forced
            && analysis.certainty == Certainty::Estimated;
        if stopped_early {
            let needed: u64 = (2..=analysis.depth.get() + 1).map(|d| plain(d).nodes).sum();
            prop_assert!(needed > nodes, "stopped at depth {} with {needed} ≤ {nodes} nodes", analysis.depth);
        }
    }

    /// Under a time budget, the search plays the move of alpha-beta at the depth it reaches; with
    /// some time to spend on a clock that stands still, it reaches its maximum depth (unless the
    /// move is forced or the value exact), as with no budget at all.
    #[test]
    fn a_time_budget_is_alpha_beta_at_the_depth_it_reaches(
        setup in small_setups(),
        choices in choices(),
        at: Index,
        max_depth in 1u32..=4,
        limit in 0u64..200,
        tick in 0u64..3,
        seed: u64,
    ) {
        let game = position(setup, &choices, at);
        let turn = Turn::of(&game).unwrap();
        let forced = turn.moves().tail().is_empty();
        let clock = Ticking { now: Shared::new(Duration::ZERO), tick: Duration::from_millis(tick) };
        let timed = Search {
            budget: Budget::Time { limit: Duration::from_millis(limit), clock },
            max_depth: NonZeroU32::new(max_depth).unwrap(),
        };
        let analysis = timed.analyse(&turn, &mut seeded(seed));
        let reached = alpha_beta(&turn, analysis.depth, &mut seeded(seed));
        prop_assert_eq!(analysis.best, reached.best);
        if !forced {
            prop_assert_eq!(analysis.value, reached.value);
        }
        prop_assert!(analysis.depth.get() <= max_depth);
        if tick == 0 && limit > 0 && !forced && analysis.certainty == Certainty::Estimated {
            prop_assert_eq!(analysis.depth.get(), max_depth);
        }
    }

    /// The search's analysis, and so its move, is a function of the turn, the seed and the
    /// budget.
    #[test]
    fn search_is_determined_by_seed_and_budget(
        setup in setups(4),
        choices in choices(),
        at: Index,
        nodes in 0u64..2000,
        seed: u64,
    ) {
        let game = position(setup, &choices, at);
        let turn = Turn::of(&game).unwrap();
        let search = Search::with_nodes(nodes);
        prop_assert_eq!(
            search.analyse(&turn, &mut seeded(seed)),
            search.analyse(&turn, &mut seeded(seed))
        );
    }

    /// Under any budget, the search never misses a win in one move; budgets too small for a
    /// search to depth 2 are drawn often.
    #[test]
    fn search_takes_a_win_in_one(
        setup in setups(4),
        choices in choices(),
        nodes in prop_oneof![0u64..20, 0u64..5000],
        seed: u64,
    ) {
        for game in random_game(setup, &choices) {
            let Some(turn) = Turn::of(&game) else { continue };
            let mover = turn.player();
            let wins = |v: Cell| score(&game.play(v).unwrap().0, mover) == Score::Won;
            if turn.moves().iter().any(|&(v, _)| wins(v)) {
                prop_assert!(wins(Search::with_nodes(nodes).choose(&turn, &mut seeded(seed))));
            }
        }
    }

    /// Searching to depth 2, the search never makes a move that loses at once or lets the next
    /// player win at once, if it has a move that does neither.
    #[test]
    fn search_avoids_a_loss_in_two(setup in setups(4), choices in choices(), seed: u64) {
        for game in random_game(setup, &choices) {
            let Some(turn) = Turn::of(&game) else { continue };
            if turn.moves().iter().any(|&(v, _)| !refuted(&game, v)) {
                let chosen = search(u64::MAX, 2).choose(&turn, &mut seeded(seed));
                prop_assert!(!refuted(&game, chosen), "{:?} is refuted", chosen);
            }
        }
    }
}

/// The game reached by playing `moves`, as (row, column), on the 2×3 grid with two players.
fn on_two_by_three(moves: &[(usize, usize)]) -> (Grid, Game<Grid>) {
    let grid = Grid::new(2, 3);
    let setup = Setup {
        graph: ConnectedGraph::new(grid).unwrap(),
        players: Players::new(2).unwrap(),
    };
    let moves = moves.iter().map(|&(r, c)| grid.cell(r, c).unwrap());
    (grid, Game::replay(setup, moves).unwrap())
}

/// On the 2×3 grid, after these six moves the first player holds two chips on the middle of the
/// bottom row, one short of its degree: a chip there fires it and sets off a stabilization that
/// never ends, which the mover wins. It is the only one of the four moves that wins at once, and
/// the search plays it whatever its budget and seed.
#[test]
fn search_finds_the_win_in_one() {
    let (grid, game) = on_two_by_three(&[(1, 2), (1, 1), (1, 2), (1, 0), (0, 1), (0, 0)]);
    let turn = Turn::of(&game).unwrap();
    let mover = turn.player();
    let win = grid.cell(1, 1).unwrap();
    let winners: Vec<Cell> = turn
        .moves()
        .iter()
        .filter(|(_, after)| score(after, mover) == Score::Won)
        .map(|&(v, _)| v)
        .collect();
    assert_eq!(winners, [win]);
    for (nodes, seed) in [(0, 0), (10, 1), (1000, 2), (100_000, 3)] {
        let analysis = Search::with_nodes(nodes).analyse(&turn, &mut seeded(seed));
        assert_eq!(analysis.best, win);
        assert_eq!(analysis.value, Value::Won { ply: 1 });
    }
}

/// On the 2×3 grid, after these five moves the second player is to move, and every move but one,
/// the bottom-left corner, lets the first player win at once. Greedy, looking one move ahead,
/// falls into one of them; the search, looking two, does not.
#[test]
fn search_avoids_the_immediate_loss() {
    let (grid, game) = on_two_by_three(&[(1, 2), (1, 0), (1, 2), (1, 0), (0, 1)]);
    let turn = Turn::of(&game).unwrap();
    let safe = grid.cell(1, 0).unwrap();
    let safe_moves: Vec<Cell> = turn
        .moves()
        .iter()
        .map(|&(v, _)| v)
        .filter(|&v| !refuted(&game, v))
        .collect();
    assert_eq!(safe_moves, [safe]);
    assert!(refuted(&game, Greedy.choose(&turn, &mut seeded(0))));
    for seed in 0..8 {
        assert_eq!(
            Search::with_nodes(1000).choose(&turn, &mut seeded(seed)),
            safe
        );
    }
}
