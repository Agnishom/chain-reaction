//! Properties of random games: firing, captures, the stopping test, the reaction after a move
//! that never ends, the end of the game, skipping and replay. Each is checked on random grids, hexagonal grids, grids with holes and random
//! connected graphs (`on_random_games`), with two to four players, under every end rule unless
//! it is about one, against the reference implementation in `support` where one applies. The
//! properties of each end rule are in `end_rules`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Debug;
use std::hash::Hash;

use chain_reaction_engine::game::{
    End, EndRule, Game, MoveError, Outcome, Setup, Status, longest_game,
};
use chain_reaction_engine::graph::Graph;
use chain_reaction_engine::player::Player;
use chain_reaction_engine::stabilization::{Settling, Wave};
use proptest::prelude::*;
use proptest::sample::Index;

use crate::support::{
    by_most_chips, config, edges, fire, fire_all, on_random_games, permute, random_game, setups,
    setups_under_every_rule, unstable,
};

/// The bounds a property is checked under.
trait Vertex: Hash + Debug {}
impl<V: Hash + Debug> Vertex for V {}

/// A move adds exactly one chip, at its vertex, which becomes the mover's; every wave keeps the
/// number of chips, fires exactly the vertices unstable before it, all of them the mover's, and
/// changes owners only to the mover; its captures are exactly the vertices whose owner changes
/// from one player to another; and it ends on the board reached by firing its vertices literally,
/// one after another, in a random order.
fn conservation_and_only_the_mover_moves<G: Graph + Clone + Debug>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError>
where
    G::Vertex: Vertex,
{
    let graph = setup.graph().clone();
    for m in random_game(setup, choices) {
        let mover = m.report.mover();
        let before = config(&graph, m.before.board());
        let placed = config(&graph, m.report.placed());
        let v = *m.report.vertex();
        prop_assert_eq!(m.report.placed().total(), m.before.board().total() + 1);
        prop_assert_eq!(placed[&v], (before[&v].0 + 1, Some(mover)));
        prop_assert!(
            graph
                .vertices()
                .filter(|&u| u != v)
                .all(|u| placed[&u] == before[&u])
        );

        let boards = std::iter::once(m.report.placed())
            .chain(m.report.stabilization().waves().iter().map(Wave::after));
        for (board, wave) in boards.zip(m.report.stabilization().waves()) {
            let prev = config(&graph, board);
            let next = config(&graph, wave.after());
            prop_assert_eq!(wave.after().total(), board.total());
            let fired: Vec<G::Vertex> = wave.fired().iter().copied().collect();
            prop_assert_eq!(&fired, &unstable(&graph, &prev));
            prop_assert!(fired.iter().all(|u| prev[u].1 == Some(mover)));
            let mut captured = BTreeSet::new();
            for u in graph.vertices() {
                match (prev[&u].1, next[&u].1) {
                    (_, None) => {}
                    (old, Some(new)) => {
                        prop_assert!(
                            old == Some(new) || new == mover,
                            "an owner changes to another player"
                        );
                        if old.is_some_and(|old| old != new) {
                            captured.insert(u);
                        }
                    }
                }
            }
            prop_assert_eq!(wave.captured(), &captured);
            prop_assert_eq!(next, fire_all(&graph, &prev, &permute(&fired, choices)));
        }
    }
    Ok(())
}

/// A stabilization that ends agrees with firing unstable vertices one at a time in a random order
/// until the board is stable: the same board, owners included, and the same odometer.
fn waves_agree_with_sequential_orders<G: Graph + Clone + Debug>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError>
where
    G::Vertex: Vertex,
{
    let graph = setup.graph().clone();
    for m in random_game(setup, choices) {
        let stabilization = m.report.stabilization();
        let Settling::Stable(stable) = stabilization.settling() else {
            continue;
        };
        let mut board = config(&graph, m.report.placed());
        let mut odometer: BTreeMap<G::Vertex, usize> = BTreeMap::new();
        for choice in choices.iter().cycle() {
            let unstable = unstable(&graph, &board);
            if unstable.is_empty() {
                break;
            }
            let v = unstable[choice.index(unstable.len())];
            board = fire(&graph, &board, v);
            *odometer.entry(v).or_default() += 1;
            prop_assert!(
                odometer.values().sum::<usize>() < 1_000_000,
                "no end in sight"
            );
        }
        prop_assert_eq!(board, config(&graph, stable.board()));
        let mut waves_odometer: BTreeMap<G::Vertex, usize> = BTreeMap::new();
        for v in stabilization.waves().iter().flat_map(Wave::fired) {
            *waves_odometer.entry(*v).or_default() += 1;
        }
        prop_assert_eq!(odometer, waves_odometer);
    }
    Ok(())
}

/// The stopping test agrees with brute force: following the boards of successive waves until one
/// is stable or one repeats (the orbit of a deterministic map on finitely many boards).
fn stopping_test_agrees_with_cycle_detection<G: Graph + Clone + Debug>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError>
where
    G::Vertex: Vertex,
{
    let graph = setup.graph().clone();
    for m in random_game(setup, choices) {
        let mut seen = HashSet::new();
        let mut board = config(&graph, m.report.placed());
        let endless = loop {
            let unstable = unstable(&graph, &board);
            if unstable.is_empty() {
                break false;
            }
            if !seen.insert(board.clone()) {
                break true;
            }
            board = fire_all(&graph, &board, &unstable);
        };
        let settling = m.report.stabilization().settling();
        prop_assert_eq!(
            endless,
            matches!(settling, Settling::Endless(_)),
            "{:?}",
            settling
        );
    }
    Ok(())
}

/// The reaction after a game ends because its last move never ends continues the move's waves
/// exactly where the stabilization stops reporting them: it starts on the board of the last wave
/// reported, which the game ended on, and each of its waves fires exactly the vertices unstable
/// on the board before it, at least one, and ends where firing them literally does. It keeps the
/// number of chips; every vertex that holds chips is the mover's, so nothing is captured. There is
/// a reaction exactly after a game that ended so. It does not end: it gives `3n` waves, past the
/// point where every vertex has fired again, each checked.
fn the_reaction_continues_the_waves<G: Graph + Clone + Debug>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError>
where
    G::Vertex: Vertex,
{
    let graph = setup.graph().clone();
    let n = graph.vertices().count();
    for m in random_game(setup, choices) {
        prop_assert!(m.before.reaction().is_none());
        let stabilization = m.report.stabilization();
        let endless = matches!(
            m.after.status(),
            Status::Over {
                end: End::Endless { .. },
                ..
            }
        );
        let Some(reaction) = m.after.reaction() else {
            prop_assert!(!endless, "no reaction after an endless move");
            continue;
        };
        prop_assert!(endless, "a reaction after a game that did not end so");
        let mover = m.report.mover();
        let last = stabilization.waves().last().map(Wave::after);
        prop_assert_eq!(last, Some(m.after.board()));
        let chips = m.report.placed().total();
        let mut board = config(&graph, m.after.board());
        prop_assert!(
            board
                .values()
                .all(|&(_, owner)| owner.is_none_or(|o| o == mover))
        );
        let mut count = 0;
        for wave in reaction.take(3 * n) {
            count += 1;
            let fired: Vec<G::Vertex> = wave.fired().iter().copied().collect();
            prop_assert!(!fired.is_empty(), "a wave fires no vertex");
            prop_assert_eq!(&fired, &unstable(&graph, &board));
            let next = config(&graph, wave.after());
            prop_assert_eq!(&next, &fire_all(&graph, &board, &fired));
            prop_assert_eq!(wave.after().total(), chips);
            prop_assert!(
                next.values()
                    .all(|&(_, owner)| owner.is_none_or(|o| o == mover)),
                "a vertex holds another player's chips"
            );
            prop_assert!(wave.captured().is_empty());
            board = next;
        }
        prop_assert_eq!(count, 3 * n, "the reaction ended");
    }
    Ok(())
}

/// Under Most chips, a game ends within `2m − n + 1` moves, and only its last move never ends: the
/// mover wins. Every move that leaves more than `2m − n` chips never ends. No game ends because
/// nobody can add a chip.
fn most_chips_games_end_within_the_turn_bound<G: Graph + Clone + Debug>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError>
where
    G::Vertex: Vertex,
{
    let n = setup.graph().vertices().count();
    let bound = 2 * edges(setup.graph()) - n;
    let moves = random_game(setup, choices);
    prop_assert!(moves.len() <= bound + 1);
    let (last, init) = moves.split_last().unwrap();
    for m in init {
        prop_assert!(matches!(
            m.report.stabilization().settling(),
            Settling::Stable(_)
        ));
    }
    for m in &moves {
        if m.report.placed().total() > bound {
            prop_assert!(matches!(
                m.report.stabilization().settling(),
                Settling::Endless(_)
            ));
        }
    }
    prop_assert!(matches!(
        last.report.stabilization().settling(),
        Settling::Endless(_)
    ));
    prop_assert!(last.report.skipped().is_empty());
    prop_assert!(
        matches!(
            last.after.status(),
            Status::Over { end: End::Endless { winner, mover }, .. }
                if *winner == last.report.mover() && *mover == last.report.mover()
        ),
        "{:?}",
        last.after.status()
    );
    Ok(())
}

/// The legal moves are the vertices that are empty or the mover's, every other vertex is
/// rejected as another player's, nothing is accepted once the game is over, the player to move is
/// never out, and the players skipped after a move are exactly those, in turn order after the
/// mover and passing over the players who are out, who may not add a chip anywhere, up to the
/// next player.
fn legal_moves_and_skips<G: Graph + Clone + Debug>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError>
where
    G::Vertex: Vertex,
{
    let graph = setup.graph().clone();
    let players = setup.players();
    let moves = random_game(setup, choices);
    for m in &moves {
        let Status::ToMove { player, .. } = m.before.status() else {
            return Err(TestCaseError::fail("a move was made after the game ended"));
        };
        let board = config(&graph, m.before.board());
        let may_add = |p, v: G::Vertex| board[&v].1.is_none_or(|owner| owner == p);
        let legal: Vec<G::Vertex> = m.before.legal_moves().collect();
        let expected: Vec<G::Vertex> = graph.vertices().filter(|&v| may_add(*player, v)).collect();
        prop_assert_eq!(&legal, &expected);
        for v in graph.vertices().filter(|&v| !may_add(*player, v)) {
            let owner = board[&v].1.unwrap();
            prop_assert_eq!(
                m.before.play(v).map(|_| ()),
                Err(MoveError::OccupiedByOther { owner })
            );
        }

        if let Status::ToMove { player: next, .. } = m.after.status() {
            let after = config(&graph, m.after.board());
            let may_add = |p| {
                graph
                    .vertices()
                    .any(|v| after[&v].1.is_none_or(|owner| owner == p))
            };
            let out: BTreeSet<_> = m.after.out().collect();
            prop_assert!(!out.contains(next), "the player to move is out");
            let order: Vec<_> = players
                .after(m.report.mover())
                .filter(|p| !out.contains(p))
                .collect();
            let skipped = m.report.skipped();
            prop_assert_eq!(&order[..skipped.len()], skipped);
            prop_assert_eq!(order[skipped.len()], *next);
            prop_assert!(skipped.iter().all(|&p| !may_add(p)));
            prop_assert!(may_add(*next));
        }
    }
    let over = &moves.last().unwrap().after;
    for v in graph.vertices() {
        prop_assert_eq!(over.play(v).map(|_| ()), Err(MoveError::GameOver));
    }
    Ok(())
}

/// Under every rule, a game ends within `2m − n + 1` moves ([`longest_game`]), and every move
/// before the last ends on a stable board, after which the mover owns a chip (so some player can
/// add one). Every move that leaves more than `2m − n` chips never ends. The game ends by an
/// endless stabilization exactly when its last move never ends: its mover wins, or the other
/// player under Misère. No game ends because nobody can add a chip.
fn every_rule_ends_a_game_within_the_turn_bound<G: Graph + Clone + Debug>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError>
where
    G::Vertex: Vertex,
{
    let n = setup.graph().vertices().count();
    let bound = 2 * edges(setup.graph()) - n;
    prop_assert_eq!(longest_game(setup.graph()), bound + 1);
    let rule = setup.end_rule();
    let players = setup.players();
    let moves = random_game(setup, choices);
    prop_assert!(moves.len() <= bound + 1);
    let (last, init) = moves.split_last().unwrap();
    for m in init {
        let Settling::Stable(stable) = m.report.stabilization().settling() else {
            return Err(TestCaseError::fail("a move before the last never ends"));
        };
        prop_assert!(stable.board().chips_of(m.report.mover()) > 0);
        prop_assert!(
            matches!(m.after.status(), Status::ToMove { .. }),
            "a game ends before its last move"
        );
    }
    for m in &moves {
        if m.report.placed().total() > bound {
            prop_assert!(matches!(
                m.report.stabilization().settling(),
                Settling::Endless(_)
            ));
        }
    }
    let Status::Over { end, .. } = last.after.status() else {
        return Err(TestCaseError::fail("the game is not over"));
    };
    let endless = matches!(last.report.stabilization().settling(), Settling::Endless(_));
    prop_assert!(!matches!(end, End::NoOneCanPlace { .. }), "{:?}", end);
    prop_assert_eq!(endless, matches!(end, End::Endless { .. }), "{:?}", end);
    if let End::Endless { winner, mover } = end {
        let expected = match rule {
            EndRule::Misere => players.all().find(|&p| p != *mover).unwrap(),
            EndRule::Elimination
            | EndRule::MostChips
            | EndRule::OneOwner
            | EndRule::FixedHorizon { .. } => *mover,
        };
        prop_assert_eq!(*mover, last.report.mover());
        prop_assert_eq!(*winner, expected);
    }
    Ok(())
}

/// The outcome of a finished game, read through `End::outcome` whatever the end, agrees with the
/// final board: a game decided by its board (a horizon, or nobody able to place) goes to the
/// player with the most chips, or is drawn; a game won by elimination or by owning every chip goes
/// to the only owner of chips on the board; an endless last move wins for its mover, or under
/// Misère for the other player. A winner is never out.
fn the_outcome_agrees_with_the_final_board<G: Graph + Clone + Debug>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError>
where
    G::Vertex: Vertex,
{
    let players = setup.players();
    let rule = setup.end_rule();
    let last = random_game(setup, choices).pop().unwrap();
    let Status::Over { end, board } = last.after.status() else {
        return Err(TestCaseError::fail("the game is not over"));
    };
    let outcome = end.outcome();
    if let Outcome::Won(winner) = outcome {
        prop_assert!(last.after.out().all(|p| p != winner), "{:?}", end);
    }
    let owners: BTreeSet<Player> = board.stacks().map(|(_, stack)| stack.owner).collect();
    let mover = last.report.mover();
    match end {
        End::Horizon { .. } | End::NoOneCanPlace { .. } => {
            prop_assert_eq!(outcome, by_most_chips(players, board));
        }
        End::Eliminated { .. } | End::OneOwner { .. } => {
            let Outcome::Won(winner) = outcome else {
                return Err(TestCaseError::fail("a game with one owner left is drawn"));
            };
            prop_assert_eq!(owners, BTreeSet::from([winner]));
        }
        End::Endless { .. } => {
            let expected = match rule {
                EndRule::Misere => players.next(mover),
                EndRule::Elimination
                | EndRule::MostChips
                | EndRule::OneOwner
                | EndRule::FixedHorizon { .. } => mover,
            };
            prop_assert_eq!(outcome, Outcome::Won(expected));
        }
    }
    Ok(())
}

/// Replaying the history of a game from its setup gives the same game.
fn replay_reproduces_the_game<G: Graph + Clone + Debug + PartialEq>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError>
where
    G::Vertex: Vertex,
{
    let moves = random_game(setup.clone(), choices);
    let (last, init) = moves.split_last().unwrap();
    for m in init {
        let replayed = Game::replay(setup.clone(), m.after.history().iter().copied());
        prop_assert_eq!(replayed.as_ref(), Ok(&m.after));
    }
    let replayed = Game::replay(setup, last.after.history().iter().copied());
    prop_assert_eq!(replayed.as_ref(), Ok(&last.after));
    Ok(())
}

on_random_games!(
    setups_under_every_rule;
    conservation_and_only_the_mover_moves,
    waves_agree_with_sequential_orders,
    every_rule_ends_a_game_within_the_turn_bound,
    legal_moves_and_skips,
    the_outcome_agrees_with_the_final_board,
    replay_reproduces_the_game,
    the_reaction_continues_the_waves,
);
on_random_games!(setups_under_every_rule; small stopping_test_agrees_with_cycle_detection);
on_random_games!(setups; most_chips_games_end_within_the_turn_bound);
