//! The search: alpha-beta computes the minimax value, also where a player is skipped; a final
//! value stays the same at greater depths; iterative deepening plays the move of alpha-beta at
//! the depth it reaches, stops only when it must, and stops at the first final value; the choice
//! is a function of the seed and the budget; and the search takes a win in one and avoids a loss
//! in two (being put out counts as a loss), on random positions under every end rule, and on
//! positions made by hand.

use std::cell::Cell as Shared;
use std::num::NonZeroU32;
use std::time::Duration;

use chain_reaction_ai::agent::{Agent, Turn, seeded};
use chain_reaction_ai::budget::{Budget, Clock};
use chain_reaction_ai::evaluation::{Score, score};
use chain_reaction_ai::greedy::Greedy;
use chain_reaction_ai::search::{Analysis, Certainty, Ply, Search, Value, alpha_beta};
use chain_reaction_engine::game::{EndRule, Game, Outcome, Setup, Status};
use chain_reaction_engine::graph::{Cell, ConnectedGraph, Grid};
use chain_reaction_engine::player::{Player, Players};
use proptest::prelude::*;
use proptest::sample::Index;

use crate::support::{choices, grids, position, random_game, setups, setups_of};

/// Setups on grids of at most 3×3, with two or three players, under every end rule: small enough
/// for plain minimax.
pub(crate) fn small_setups() -> impl Strategy<Value = Setup<Grid>> {
    setups_of(
        grids(3),
        (2u8..=3).prop_map(|count| Players::new(count).unwrap()),
    )
}

/// A setup on `grid` under Most chips, the rule of the positions made by hand below: under
/// Elimination, some of their moves would put a player out and end the game.
fn most_chips(grid: Grid, count: u8) -> Setup<Grid> {
    Setup::new(
        ConnectedGraph::new(grid).unwrap(),
        Players::new(count).unwrap(),
        EndRule::MostChips,
    )
    .unwrap()
}

/// Whether `player` is out of `game`.
fn is_out(game: &Game<Grid>, player: Player) -> bool {
    game.out().any(|p| p == player)
}

/// The paranoid minimax value of `game` for `root` searched to `depth`, `ply` moves from the
/// root: straight from the definition, with no pruning. A position is a leaf when the game is
/// over, when `root` is out, or at the horizon.
pub(crate) fn minimax(game: &Game<Grid>, root: Player, depth: u32, ply: Ply) -> Value {
    let leaf = Value::of(score(game, root), ply);
    match Turn::of(game) {
        None => leaf,
        Some(_) if depth == 0 || is_out(game, root) => leaf,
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

/// Whether `game` is lost for `player`, as the engine reports it: the game is over and someone
/// else won, or `player` is out and so can never win.
fn lost(game: &Game<Grid>, player: Player) -> bool {
    match game.status() {
        Status::Over { end, .. } => {
            matches!(end.outcome(), Outcome::Won(winner) if winner != player)
        }
        Status::ToMove { .. } => is_out(game, player),
    }
}

/// Whether the player to move in `game` loses at once by playing `v`, or gives the next player,
/// another, a move after which they have lost (the game is won by someone else, or they are
/// out).
fn refuted(game: &Game<Grid>, v: Cell) -> bool {
    let me = Turn::of(game).unwrap().player();
    let after = game.play(v).unwrap().0;
    lost(&after, me)
        || Turn::of(&after).is_some_and(|turn| {
            turn.player() != me && turn.moves().iter().any(|(_, reply)| lost(reply, me))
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
    /// Alpha-beta to depth `d` finds the minimax value of the root, and its move has that value.
    /// A final value, exact or decisive (a win or a loss), is the value at depth `d + 1` too,
    /// with the same move: what lets iterative deepening stop there.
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
        if analysis.certainty == Certainty::Exact || analysis.value.is_decisive() {
            prop_assert_eq!(minimax(&game, root, depth + 1, 0), analysis.value);
            let deeper = alpha_beta(&turn, NonZeroU32::new(depth + 1).unwrap(), &mut seeded(seed));
            prop_assert_eq!(deeper.best, analysis.best);
        }
    }

    /// Iterative deepening under any budget plays the move, and reports the value, of plain
    /// alpha-beta at the depth it reaches; it plays no more nodes than its budget; it stops
    /// short of its maximum depth only when the move is forced, the value is final (exact or
    /// decisive), or the next depth would not fit in the budget; and when it stops at a final
    /// value, that is the first depth with one, and it has spent only the nodes of the searches
    /// up to it.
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
        let is_final = |a: &Analysis<Cell>| a.certainty == Certainty::Exact || a.value.is_decisive();
        let stopped_early = analysis.depth.get() < max_depth && !forced && !is_final(&analysis);
        if stopped_early {
            let needed: u64 = (2..=analysis.depth.get() + 1).map(|d| plain(d).nodes).sum();
            prop_assert!(needed > nodes, "stopped at depth {} with {needed} ≤ {nodes} nodes", analysis.depth);
        }
        if !forced && is_final(&analysis) {
            for d in 1..analysis.depth.get() {
                prop_assert!(!is_final(&plain(d)), "depth {d} was already final");
            }
            let spent: u64 = (2..=analysis.depth.get()).map(|d| plain(d).nodes).sum();
            prop_assert_eq!(analysis.nodes, spent);
        }
    }

    /// Under a time budget, the search plays the move of alpha-beta at the depth it reaches; with
    /// some time to spend on a clock that stands still, it reaches its maximum depth (unless the
    /// move is forced or the value final), as with no budget at all.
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
        let is_final = analysis.certainty == Certainty::Exact || analysis.value.is_decisive();
        if tick == 0 && limit > 0 && !forced && !is_final {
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
    /// player win, or put it out, at once, if it has a move that does neither.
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
pub(crate) fn on_two_by_three(moves: &[(usize, usize)]) -> (Grid, Game<Grid>) {
    let grid = Grid::new(2, 3);
    let setup = most_chips(grid, 2);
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

/// The paranoid minimax value of `game` for `root` to `depth`, as [`minimax`], but wrongly taking
/// the player to move to be `seat`, and then always the next seat after the player who moved:
/// the mistake of a search that ignores skipped players.
fn next_seat_minimax(game: &Game<Grid>, root: Player, seat: Player, depth: u32, ply: Ply) -> Value {
    let leaf = Value::of(score(game, root), ply);
    match Turn::of(game) {
        None => leaf,
        Some(_) if depth == 0 || is_out(game, root) => leaf,
        Some(turn) => {
            let next = game.setup().players().after(turn.player()).next().unwrap();
            let values = turn
                .moves()
                .iter()
                .map(|(_, after)| next_seat_minimax(after, root, next, depth - 1, ply + 1));
            if seat == root {
                values.max().unwrap()
            } else {
                values.min().unwrap()
            }
        }
    }
}

/// On the 3×3 grid with three players, after these nine moves the first player is to move, with
/// two vertices empty. After some of its moves, the second player has a reply that captures every
/// chip of the third and leaves no vertex empty: the third player, who may add a chip nowhere, is
/// skipped, and the first player moves twice in a row. A search to depth 3 must take that into
/// account: alpha-beta finds the minimax value, and its move is none of those that a search
/// assuming that the next seat always moves would choose.
#[test]
fn search_follows_a_skipped_player() {
    let grid = Grid::new(3, 3);
    let setup = most_chips(grid, 3);
    let moves = [
        (0, 0),
        (1, 2),
        (2, 1),
        (0, 2),
        (1, 2),
        (0, 1),
        (2, 0),
        (2, 2),
        (2, 1),
    ];
    let game = Game::replay(setup, moves.iter().map(|&(r, c)| grid.cell(r, c).unwrap())).unwrap();
    let turn = Turn::of(&game).unwrap();
    let root = turn.player();
    let players: Vec<Player> = game.setup().players().all().collect();
    assert_eq!(root, players[0]);
    // Some move and reply skip the third player.
    let skips = turn.moves().iter().any(|(_, after)| {
        Turn::of(after).is_some_and(|reply| {
            reply.player() == players[1]
                && reply
                    .moves()
                    .iter()
                    .any(|&(v, _)| after.play(v).unwrap().1.skipped() == [players[2]])
        })
    });
    assert!(skips);
    let depth = 3;
    let value = minimax(&game, root, depth, 0);
    let next_seat = next_seat_minimax(&game, root, root, depth, 0);
    assert_ne!(value, next_seat);
    let after_root = players[1];
    let next_seat_best: Vec<Cell> = turn
        .moves()
        .iter()
        .filter(|(_, after)| next_seat_minimax(after, root, after_root, depth - 1, 1) == next_seat)
        .map(|&(v, _)| v)
        .collect();
    for seed in 0..8 {
        let analysis = alpha_beta(&turn, NonZeroU32::new(depth).unwrap(), &mut seeded(seed));
        assert_eq!(analysis.value, value);
        assert!(
            !next_seat_best.contains(&analysis.best),
            "{:?}",
            analysis.best
        );
    }
}

/// On the 3×2 grid with three players under Elimination, after these four moves the second player
/// is to move. After some of its moves the third player has a reply that puts it out while the
/// game goes on; after others no reply does, nor ends the game. Being out is lost, so the search
/// to depth 2 avoids the first, whatever its seed.
#[test]
fn search_avoids_being_put_out() {
    let grid = Grid::new(3, 2);
    let setup = Setup::new(
        ConnectedGraph::new(grid).unwrap(),
        Players::new(3).unwrap(),
        EndRule::Elimination,
    )
    .unwrap();
    let moves = [(2, 1), (0, 1), (0, 0), (2, 0)];
    let game = Game::replay(setup, moves.iter().map(|&(r, c)| grid.cell(r, c).unwrap())).unwrap();
    let turn = Turn::of(&game).unwrap();
    let me = turn.player();
    assert_eq!(me, game.setup().players().all().nth(1).unwrap());
    // Some move lets the next player put the mover out, with the game going on.
    let put_out = |v: Cell| {
        let after = game.play(v).unwrap().0;
        Turn::of(&after).is_some_and(|reply| {
            reply
                .moves()
                .iter()
                .any(|(_, next)| is_out(next, me) && matches!(next.status(), Status::ToMove { .. }))
        })
    };
    assert!(turn.moves().iter().any(|&(v, _)| put_out(v)));
    assert!(turn.moves().iter().any(|&(v, _)| !refuted(&game, v)));
    for seed in 0..64 {
        let chosen = search(u64::MAX, 2).choose(&turn, &mut seeded(seed));
        assert!(
            !refuted(&game, chosen),
            "seed {seed}: {chosen:?} is refuted"
        );
    }
}
