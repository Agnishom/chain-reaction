//! The match runner: a game is a function of its seed, under every end rule; a tournament plays
//! each game once, leaving out exactly the games its end rule does not allow, and its tallies
//! account for every game exactly once, crediting each result to the agent that played it.

use chain_reaction_ai::agent::Agent;
use std::collections::BTreeSet;

use chain_reaction_ai::arena::{Fixture, PlayError, Tournament, play};
use chain_reaction_ai::roster::Named;
use chain_reaction_engine::game::{Game, Outcome, Setup, Status};
use chain_reaction_engine::graph::Grid;
use chain_reaction_engine::player::Players;
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::{Index, subsequence};

use crate::support::{grids, quick_agents, rules};

proptest! {
    /// A game between random seats of agents, under any end rule, is the same for the same seed,
    /// and its record is a game the engine accepts, ending with the recorded outcome; it cannot
    /// be played exactly when the engine refuses its setup.
    #[test]
    fn a_game_is_determined_by_its_seed_and_replays(
        graph in grids(4),
        seats in vec(any::<Index>(), 2..=4),
        rule in rules(),
        seed: u64,
    ) {
        let agents = quick_agents();
        let seats: Vec<&dyn Agent<Grid>> =
            seats.iter().map(|i| agents[i.index(agents.len())].value.as_ref()).collect();
        let end_rule = rule.on(&graph);
        let players = Players::new(u8::try_from(seats.len()).unwrap()).unwrap();
        let setup = match Setup::new(graph.clone(), players, end_rule) {
            Ok(setup) => setup,
            Err(error) => {
                prop_assert_eq!(play(&graph, end_rule, &seats, seed), Err(PlayError::Setup(error)));
                return Ok(());
            }
        };
        let record = play(&graph, end_rule, &seats, seed).unwrap();
        prop_assert_eq!(&play(&graph, end_rule, &seats, seed).unwrap(), &record);
        prop_assert_eq!(record.players, players);
        let game = Game::replay(setup, record.history.iter().copied()).unwrap();
        match game.status() {
            Status::Over { end, .. } => prop_assert_eq!(end.outcome(), record.outcome),
            Status::ToMove { .. } => prop_assert!(false, "the recorded game is not over"),
        }
    }

    /// In a tournament, every matchup plays one game per seat order and seed; each agent's wins,
    /// draws and losses add up to the games; and, since a game has at most one winner, the wins
    /// of all the agents and the draws add up to the games too.
    #[test]
    fn a_tournament_accounts_for_every_game(
        boards in vec(grids(3), 1..=2),
        counts in subsequence(vec![2u8, 3], 1..=2),
        rule in rules(),
        seeds in 1u64..4,
    ) {
        let agents = quick_agents();
        let lineup: Vec<Named<&dyn Agent<Grid>>> = agents
            .iter()
            .map(|a| Named { name: a.name.clone(), value: a.value.as_ref() })
            .collect();
        let boards: Vec<_> = boards
            .into_iter()
            .enumerate()
            .map(|(i, value)| Named { name: i.to_string(), value })
            .collect();
        let player_counts: Vec<Players> =
            counts.iter().map(|&k| Players::new(k).unwrap()).collect();
        let end_rule = rule.on(&boards[0].value);
        let tournament = Tournament {
            boards: &boards,
            player_counts: &player_counts,
            end_rule,
            lineup: &lineup,
            seeds: 0..seeds,
        };
        let matchups = tournament.run().unwrap();
        let n = lineup.len();
        // One matchup per board and set of `k` agents out of `n`, where the rule allows `k`
        // players on the board.
        let expected: usize = boards
            .iter()
            .flat_map(|board| player_counts.iter().map(move |&players| (board, players)))
            .filter(|(board, players)| Setup::new(board.value.clone(), *players, end_rule).is_ok())
            .map(|(_, players)| choose(n, players.all().count()))
            .sum();
        prop_assert_eq!(matchups.len(), expected);
        for m in &matchups {
            // The seat orders of `k` distinct agents out of `k`: `k!` of them.
            let orders: u32 = (1..=u32::try_from(m.players).unwrap()).product();
            let games = orders * u32::try_from(seeds).unwrap();
            prop_assert_eq!(m.games, games);
            prop_assert_eq!(m.standings.len(), m.players);
            for s in &m.standings {
                prop_assert_eq!(s.value.wins + s.value.draws + s.value.losses, games);
            }
            let wins: u32 = m.standings.iter().map(|s| s.value.wins).sum();
            prop_assert_eq!(wins + m.standings[0].value.draws, games);
            prop_assert!(m.first_player_wins <= wins);
            // Every agent moves first in one game of `k`, and the games won by whoever moved
            // first are the first movers' wins.
            prop_assert_eq!(m.first_seat.len(), m.players);
            for (s, first) in m.standings.iter().zip(&m.first_seat) {
                prop_assert_eq!(&s.name, &first.name);
                let f = first.value;
                prop_assert_eq!(f.wins + f.draws + f.losses, games / u32::try_from(m.players).unwrap());
                prop_assert!(f.wins <= s.value.wins && f.losses <= s.value.losses);
            }
            let first_wins: u32 = m.first_seat.iter().map(|f| f.value.wins).sum();
            prop_assert_eq!(first_wins, m.first_player_wins);
        }
    }

    /// The tally of a tournament does not depend on the order in which its games were played: the
    /// games played in any order tally to what the tournament gives when it plays them in order.
    /// So games may be played in parallel.
    #[test]
    fn a_tally_does_not_depend_on_the_order_of_the_games(
        board in grids(3),
        counts in subsequence(vec![2u8, 3], 1..=2),
        rule in rules(),
        seeds in 1u64..4,
        swaps in vec((any::<Index>(), any::<Index>()), 0..32),
    ) {
        let agents = quick_agents();
        let lineup: Vec<Named<&dyn Agent<Grid>>> = agents
            .iter()
            .map(|a| Named { name: a.name.clone(), value: a.value.as_ref() })
            .collect();
        let boards = [Named { name: "board".to_owned(), value: board }];
        let player_counts: Vec<Players> =
            counts.iter().map(|&k| Players::new(k).unwrap()).collect();
        let tournament = Tournament {
            boards: &boards,
            player_counts: &player_counts,
            end_rule: rule.on(&boards[0].value),
            lineup: &lineup,
            seeds: 0..seeds,
        };
        let fixtures = tournament.fixtures();
        let mut games: Vec<_> = fixtures
            .iter()
            .map(|fixture| (fixture, tournament.play(fixture).unwrap()))
            .collect();
        // A rule that allows no game of the tournament leaves nothing to swap.
        let n = games.len();
        for (i, j) in swaps.iter().filter(|_| n > 0) {
            games.swap(i.index(n), j.index(n));
        }
        let tally = tournament.tally(games.iter().map(|(fixture, record)| (*fixture, record)));
        prop_assert_eq!(tally, tournament.run().unwrap());
    }
}

proptest! {
    /// The tally of one game credits its result to the agent in the winner's seat: that agent has
    /// one win, every other agent of the game one loss, and the win counts as one moving first
    /// exactly when the winner moved first. (Or, if the game is drawn, one draw each.)
    #[test]
    fn a_result_goes_to_the_agent_that_played_it(
        board in grids(3),
        order in subsequence(vec![0usize, 1, 2], 2..=3).prop_shuffle(),
        rule in rules(),
        seed: u64,
    ) {
        let agents = quick_agents();
        let lineup: Vec<Named<&dyn Agent<Grid>>> = agents
            .iter()
            .map(|a| Named { name: a.name.clone(), value: a.value.as_ref() })
            .collect();
        let boards = [Named { name: "board".to_owned(), value: board }];
        let player_counts = [Players::new(u8::try_from(order.len()).unwrap()).unwrap()];
        let end_rule = rule.on(&boards[0].value);
        let tournament = Tournament {
            boards: &boards,
            player_counts: &player_counts,
            end_rule,
            lineup: &lineup,
            seeds: seed..seed.saturating_add(1),
        };
        let fixture = Fixture { board: 0, order: order.clone(), seed };
        let Ok(record) = tournament.play(&fixture) else {
            prop_assert!(Setup::new(boards[0].value.clone(), player_counts[0], end_rule).is_err());
            return Ok(());
        };
        let matchups = tournament.tally([(&fixture, &record)]);
        prop_assert_eq!(matchups.len(), 1);
        let matchup = &matchups[0];
        let seat_of = |name: &str| order.iter().position(|&i| lineup[i].name == name).unwrap();
        for (standing, first) in matchup.standings.iter().zip(&matchup.first_seat) {
            let seat = seat_of(&standing.name);
            let (t, f) = (standing.value, first.value);
            match record.outcome {
                Outcome::Won(winner) => {
                    let won = usize::from(winner.index()) == seat;
                    prop_assert_eq!((t.wins, t.draws, t.losses), (u32::from(won), 0, u32::from(!won)));
                    prop_assert_eq!(f.wins, u32::from(won && seat == 0));
                }
                Outcome::Drawn => prop_assert_eq!((t.wins, t.draws, t.losses), (0, 1, 0)),
            }
            prop_assert_eq!(f.wins + f.draws + f.losses, u32::from(seat == 0));
        }
    }

    /// A tournament plays each game once: its fixtures are distinct, even when a number of
    /// players is listed more than once, and they are those of the tournament with each number
    /// listed once.
    #[test]
    fn a_tournament_plays_each_game_once(
        boards in vec(grids(3), 1..=2),
        counts in vec(2u8..=3, 1..=4),
        rule in rules(),
        seeds in 1u64..4,
    ) {
        let agents = quick_agents();
        let lineup: Vec<Named<&dyn Agent<Grid>>> = agents
            .iter()
            .map(|a| Named { name: a.name.clone(), value: a.value.as_ref() })
            .collect();
        let boards: Vec<_> = boards
            .into_iter()
            .enumerate()
            .map(|(i, value)| Named { name: i.to_string(), value })
            .collect();
        let end_rule = rule.on(&boards[0].value);
        let tournament = |counts: &[u8]| {
            let player_counts: Vec<Players> =
                counts.iter().map(|&k| Players::new(k).unwrap()).collect();
            let tournament = Tournament {
                boards: &boards,
                player_counts: &player_counts,
                end_rule,
                lineup: &lineup,
                seeds: 0..seeds,
            };
            (tournament.fixtures(), tournament.excluded())
        };
        let (fixtures, excluded) = tournament(&counts);
        let distinct: BTreeSet<&Fixture> = fixtures.iter().collect();
        prop_assert_eq!(distinct.len(), fixtures.len());
        let once: Vec<u8> = counts.iter().copied().collect::<BTreeSet<_>>().into_iter().collect();
        prop_assert_eq!((&fixtures, &excluded), (&tournament(&once).0, &tournament(&once).1));
        // Each board and number of players either plays games or is left out, not both, and is
        // left out exactly when the engine refuses its setup.
        for (b, board) in boards.iter().enumerate() {
            for &k in &once {
                let players = Players::new(k).unwrap();
                let refused = Setup::new(board.value.clone(), players, end_rule).err();
                let plays = fixtures.iter().any(|f| f.board == b && f.order.len() == usize::from(k));
                let left_out = excluded
                    .iter()
                    .find(|e| e.board == board.name && e.players == usize::from(k))
                    .map(|e| e.error);
                prop_assert_eq!(left_out, refused);
                prop_assert_eq!(plays, refused.is_none());
            }
        }
    }
}

/// The number of subsets of size `k` of a set of size `n`.
fn choose(n: usize, k: usize) -> usize {
    if k > n {
        0
    } else {
        (0..k).fold(1, |c, i| c * (n - i) / (i + 1))
    }
}
