//! The match runner: a game is a function of its seed, and a tournament's tallies account for
//! every game exactly once.

use chain_reaction_ai::agent::Agent;
use chain_reaction_ai::arena::{Tournament, play};
use chain_reaction_ai::roster::Named;
use chain_reaction_engine::game::{Game, Setup, Status};
use chain_reaction_engine::graph::Grid;
use chain_reaction_engine::player::Players;
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::{Index, subsequence};

use crate::support::{grids, quick_agents};

proptest! {
    /// A game between random seats of agents is the same for the same seed, and its record is a
    /// game the engine accepts, ending with the recorded outcome.
    #[test]
    fn a_game_is_determined_by_its_seed_and_replays(
        graph in grids(4),
        seats in vec(any::<Index>(), 2..=4),
        seed: u64,
    ) {
        let agents = quick_agents();
        let seats: Vec<&dyn Agent<Grid>> =
            seats.iter().map(|i| agents[i.index(agents.len())].value.as_ref()).collect();
        let record = play(&graph, &seats, seed).unwrap();
        prop_assert_eq!(&play(&graph, &seats, seed).unwrap(), &record);
        let setup = Setup { graph, players: record.players };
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
        let tournament = Tournament {
            boards: &boards,
            player_counts: &player_counts,
            lineup: &lineup,
            seeds: 0..seeds,
        };
        let matchups = tournament.run().unwrap();
        let n = lineup.len();
        // One matchup per board and set of `k` agents out of `n`.
        let expected: usize = boards.len()
            * counts.iter().map(|&k| choose(n, usize::from(k))).sum::<usize>();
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
            lineup: &lineup,
            seeds: 0..seeds,
        };
        let fixtures = tournament.fixtures();
        let mut games: Vec<_> = fixtures
            .iter()
            .map(|fixture| (fixture, tournament.play(fixture).unwrap()))
            .collect();
        for (i, j) in swaps {
            let n = games.len();
            games.swap(i.index(n), j.index(n));
        }
        let tally = tournament.tally(games.iter().map(|(fixture, record)| (*fixture, record)));
        prop_assert_eq!(tally, tournament.run().unwrap());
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
