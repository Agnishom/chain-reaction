//! Properties of each end rule, on random games (see `docs/design/end-rules.md`), and which setups
//! each rule allows.

use std::collections::BTreeSet;
use std::fmt::Debug;

use chain_reaction_engine::board::Content;
use chain_reaction_engine::game::{End, EndRule, Game, Setup, SetupError, Status, longest_game};
use chain_reaction_engine::graph::{AdjacencyGraph, ConnectedGraph, Graph, Grid};
use chain_reaction_engine::player::{Player, Players};
use chain_reaction_engine::stabilization::Settling;
use proptest::prelude::*;
use proptest::sample::Index;

use crate::support::{
    Rule, by_most_chips, connected_graphs, edges, on_random_games, players, random_game, setups_of,
};

/// Setups under Elimination, with two to four players.
fn elimination<G: Debug + Graph>(
    graphs: impl Strategy<Value = ConnectedGraph<G>>,
) -> impl Strategy<Value = Setup<G>> {
    setups_of(graphs, players(), Just(Rule::Elimination))
}

/// Setups under Most chips, with two players.
fn most_chips_for_two<G: Debug + Graph>(
    graphs: impl Strategy<Value = ConnectedGraph<G>>,
) -> impl Strategy<Value = Setup<G>> {
    setups_of(
        graphs,
        Just(Players::new(2).unwrap()),
        Just(Rule::MostChips),
    )
}

/// Setups under One owner, with three or four players.
fn one_owner<G: Debug + Graph>(
    graphs: impl Strategy<Value = ConnectedGraph<G>>,
) -> impl Strategy<Value = Setup<G>> {
    let players = (3u8..=4).prop_map(|count| Players::new(count).unwrap());
    setups_of(graphs, players, Just(Rule::OneOwner))
}

/// Setups under a fixed horizon, with two to four players.
fn fixed_horizon<G: Debug + Graph>(
    graphs: impl Strategy<Value = ConnectedGraph<G>>,
) -> impl Strategy<Value = Setup<G>> {
    setups_of(
        graphs,
        players(),
        any::<Index>().prop_map(Rule::FixedHorizon),
    )
}

/// The owners of the chips on the board of a game.
fn owners<G: Graph + Clone>(game: &Game<G>) -> BTreeSet<Player> {
    game.setup()
        .graph()
        .vertices()
        .filter_map(|v| match game.board().content(v) {
            Content::Empty => None,
            Content::Owned(stack) => Some(stack.owner),
        })
        .collect()
}

/// Under Elimination, after each move that ends, the players out are exactly those who own no
/// chips and have moved, so never one who has not; the move put out those who were not out
/// before; a player who is out never moves; and the game ends, won by the last player left,
/// exactly when only one is left. A move that never ends wins for its mover and puts nobody out.
fn elimination_puts_out_exactly_the_players_without_chips_who_have_moved<
    G: Graph + Clone + Debug,
>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError> {
    let players = setup.players();
    let mut have_moved = BTreeSet::new();
    for m in random_game(setup, choices) {
        let mover = m.report.mover();
        let before: BTreeSet<Player> = m.before.out().collect();
        let after: BTreeSet<Player> = m.after.out().collect();
        prop_assert!(!before.contains(&mover), "a player who is out moves");
        have_moved.insert(mover);
        match m.report.stabilization().settling() {
            Settling::Stable(stable) => {
                let expected: BTreeSet<Player> = players
                    .all()
                    .filter(|&p| have_moved.contains(&p) && stable.board().chips_of(p) == 0)
                    .collect();
                prop_assert_eq!(&after, &expected);
                let put_out: Vec<Player> = after.difference(&before).copied().collect();
                prop_assert_eq!(m.report.eliminated(), &put_out[..]);
                let left: Vec<Player> = players.all().filter(|p| !after.contains(p)).collect();
                match m.after.status() {
                    Status::Over { end, .. } => {
                        prop_assert_eq!(left.len(), 1);
                        prop_assert_eq!(end, &End::Eliminated { winner: left[0] });
                    }
                    Status::ToMove { .. } => prop_assert!(left.len() >= 2),
                }
            }
            Settling::Endless(_) => {
                prop_assert_eq!(&after, &before);
                prop_assert!(m.report.eliminated().is_empty());
                prop_assert!(
                    matches!(
                        m.after.status(),
                        Status::Over { end: End::Endless { winner, .. }, .. } if *winner == mover
                    ),
                    "{:?}",
                    m.after.status()
                );
            }
        }
    }
    Ok(())
}

/// With two players, Misère is Most chips with the winner of an endless move swapped: the same
/// moves are legal, and they do the same and lead to the same status, except that the mover of a
/// move that never ends loses.
fn misere_is_most_chips_with_the_endless_winner_swapped<G: Graph + Clone + Debug>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError> {
    let players = setup.players();
    let other = |p: Player| players.all().find(|&q| q != p).unwrap();
    let misere = Setup::new(setup.graph().clone(), players, EndRule::Misere).unwrap();
    let mut game = Game::new(misere);
    for m in random_game(setup, choices) {
        let legal: Vec<G::Vertex> = game.legal_moves().collect();
        prop_assert_eq!(legal, m.before.legal_moves().collect::<Vec<_>>());
        let (next, report) = game.play(*m.report.vertex()).unwrap();
        prop_assert_eq!(&report, &m.report);
        let expected = match m.after.status() {
            Status::Over {
                end: End::Endless { winner, mover },
                board,
            } => Status::Over {
                end: End::Endless {
                    winner: other(*winner),
                    mover: *mover,
                },
                board: board.clone(),
            },
            status @ (Status::ToMove { .. } | Status::Over { .. }) => status.clone(),
        };
        prop_assert_eq!(next.status(), &expected);
        game = next;
    }
    Ok(())
}

/// Under One owner, nobody is out, and after each move that ends, the game ends exactly when
/// every player has moved and one player owns every chip, who wins. A move that never ends wins
/// for its mover.
fn one_owner_ends_exactly_when_once_all_have_moved_one_player_owns_every_chip<
    G: Graph + Clone + Debug,
>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError> {
    let count = setup.players().all().count();
    let mut have_moved = BTreeSet::new();
    for m in random_game(setup, choices) {
        let mover = m.report.mover();
        have_moved.insert(mover);
        prop_assert!(m.after.out().next().is_none(), "a player is out");
        let owners = owners(&m.after);
        match (m.report.stabilization().settling(), m.after.status()) {
            (Settling::Stable(_), Status::ToMove { .. }) => {
                prop_assert!(have_moved.len() < count || owners.len() > 1);
            }
            (Settling::Stable(_), Status::Over { end, .. }) => {
                prop_assert_eq!(have_moved.len(), count);
                prop_assert_eq!(owners.iter().copied().collect::<Vec<_>>(), vec![mover]);
                prop_assert_eq!(end, &End::OneOwner { winner: mover });
            }
            (Settling::Endless(_), status) => prop_assert!(
                matches!(status, Status::Over { end: End::Endless { winner, .. }, .. } if *winner == mover),
                "{:?}",
                status
            ),
        }
    }
    Ok(())
}

/// Under a fixed horizon of `h` moves, a game ends exactly after `h` moves, won by the player
/// with the most chips (a draw on a tie), unless a move that never ends came first, which wins
/// for its mover.
fn fixed_horizon_ends_exactly_after_its_moves<G: Graph + Clone + Debug>(
    setup: Setup<G>,
    choices: &[Index],
) -> Result<(), TestCaseError> {
    let EndRule::FixedHorizon { moves: horizon } = setup.end_rule() else {
        return Err(TestCaseError::fail("not a fixed horizon"));
    };
    let players = setup.players();
    let played = random_game(setup, choices);
    let (last, init) = played.split_last().unwrap();
    prop_assert!(
        init.iter()
            .all(|m| matches!(m.after.status(), Status::ToMove { .. })),
        "a game ends before its last move"
    );
    let Status::Over { end, board } = last.after.status() else {
        return Err(TestCaseError::fail("the game is not over"));
    };
    match last.report.stabilization().settling() {
        Settling::Stable(_) => {
            prop_assert_eq!(played.len(), horizon);
            prop_assert_eq!(
                end,
                &End::Horizon {
                    outcome: by_most_chips(players, board)
                }
            );
        }
        Settling::Endless(_) => {
            prop_assert!(played.len() <= horizon);
            let mover = last.report.mover();
            prop_assert_eq!(
                end,
                &End::Endless {
                    winner: mover,
                    mover
                }
            );
        }
    }
    Ok(())
}

on_random_games!(elimination; elimination_puts_out_exactly_the_players_without_chips_who_have_moved);
on_random_games!(most_chips_for_two; misere_is_most_chips_with_the_endless_winner_swapped);
on_random_games!(one_owner; one_owner_ends_exactly_when_once_all_have_moved_one_player_owns_every_chip);
on_random_games!(fixed_horizon; fixed_horizon_ends_exactly_after_its_moves);

/// Every end rule, with horizons from 0 to 40 moves, beyond the longest game on small graphs.
fn end_rules() -> impl Strategy<Value = EndRule> {
    prop_oneof![
        Just(EndRule::Elimination),
        Just(EndRule::MostChips),
        Just(EndRule::OneOwner),
        (0usize..=40).prop_map(|moves| EndRule::FixedHorizon { moves }),
        Just(EndRule::Misere),
    ]
}

proptest! {
    /// A setup allows Elimination and Most chips always, Misère only with two players, One owner
    /// only with three or more, and a fixed horizon from 1 to `2m − n + 1` moves.
    #[test]
    fn setups_allow_exactly_the_rules_for_their_players_and_graph(
        graph in connected_graphs(8),
        count in 2u8..=6,
        end_rule in end_rules(),
    ) {
        let players = Players::new(count).unwrap();
        let longest = 2 * edges(&graph) + 1 - graph.vertices().count();
        let expected = match end_rule {
            EndRule::Misere if count != 2 => Err(SetupError::MisereNeedsTwoPlayers),
            EndRule::OneOwner if count < 3 => Err(SetupError::OneOwnerNeedsThreePlayers),
            EndRule::FixedHorizon { moves } if moves == 0 || moves > longest => {
                Err(SetupError::HorizonOutOfRange { longest })
            }
            EndRule::Elimination
            | EndRule::MostChips
            | EndRule::Misere
            | EndRule::OneOwner
            | EndRule::FixedHorizon { .. } => Ok(()),
        };
        let setup = Setup::new(graph.clone(), players, end_rule);
        prop_assert_eq!(setup.as_ref().map(|_| ()).map_err(|error| *error), expected);
        if let Ok(setup) = setup {
            prop_assert_eq!(setup.graph(), &graph);
            prop_assert_eq!(setup.players(), players);
            prop_assert_eq!(setup.end_rule(), end_rule);
        }
    }
}

/// Four players on a triangle: once the first three have moved, every vertex is taken, so the
/// fourth is skipped before their first move. Under Elimination and under One owner, they are not
/// out for it, and the first player is to move. That move never ends (four chips, where a stable
/// board on a triangle holds at most three), and it wins for its mover.
#[test]
fn a_player_who_has_not_moved_is_skipped_not_out() {
    let triangle = AdjacencyGraph::new(3, [(0, 1), (1, 2), (0, 2)]).unwrap();
    let vertex = |i| triangle.node(i).unwrap();
    let graph = ConnectedGraph::new(triangle.clone()).unwrap();
    let players = Players::new(4).unwrap();
    let all: Vec<Player> = players.all().collect();
    for end_rule in [EndRule::Elimination, EndRule::OneOwner] {
        let setup = Setup::new(graph.clone(), players, end_rule).unwrap();
        let game = Game::replay(setup, [vertex(0), vertex(1)]).unwrap();
        let (game, report) = game.play(vertex(2)).unwrap();
        assert_eq!(report.skipped(), &[all[3]], "{end_rule:?}");
        assert!(report.eliminated().is_empty(), "{end_rule:?}");
        assert_eq!(game.out().next(), None, "{end_rule:?}");
        assert!(
            matches!(game.status(), Status::ToMove { player, .. } if *player == all[0]),
            "{end_rule:?}: {:?}",
            game.status()
        );
        let (game, report) = game.play(vertex(0)).unwrap();
        assert!(matches!(
            report.stabilization().settling(),
            Settling::Endless(_)
        ));
        assert!(
            matches!(
                game.status(),
                Status::Over { end: End::Endless { winner, mover }, .. }
                    if *winner == all[0] && *mover == all[0]
            ),
            "{end_rule:?}: {:?}",
            game.status()
        );
    }
}

/// A fixed horizon of the longest game, whose last move never ends: on a 2 × 2 grid (5 moves),
/// four moves on the four empty cells end stable, and the fifth, on a cell of the first player,
/// never ends. The game ends after its `h`-th move by the endless stabilization, won by its
/// mover, not by the horizon.
#[test]
fn an_endless_last_move_under_a_fixed_horizon_wins_for_its_mover() {
    let grid = ConnectedGraph::new(Grid::new(2, 2)).unwrap();
    let horizon = longest_game(&grid);
    assert_eq!(horizon, 5);
    let players = Players::new(2).unwrap();
    let first = players.first();
    let setup = Setup::new(grid, players, EndRule::FixedHorizon { moves: horizon }).unwrap();
    let cell = |row, col| Grid::new(2, 2).cell(row, col).unwrap();
    let game = Game::replay(setup, [cell(0, 0), cell(0, 1), cell(1, 1), cell(1, 0)]).unwrap();
    assert!(matches!(game.status(), Status::ToMove { player, .. } if *player == first));
    let (game, report) = game.play(cell(0, 0)).unwrap();
    assert_eq!(game.history().len(), horizon);
    assert!(matches!(
        report.stabilization().settling(),
        Settling::Endless(_)
    ));
    assert!(
        matches!(
            game.status(),
            Status::Over { end: End::Endless { winner, mover }, .. }
                if *winner == first && *mover == first
        ),
        "{:?}",
        game.status()
    );
}
