//! The match runner: games between seats of agents, and tournaments over fixed boards, numbers of
//! players, seat orders and seeds, with their results aggregated.
//!
//! Everything here is deterministic: a game is a function of its graph, its end rule, its seats
//! and its seed, and a tournament of its boards, player counts, end rule, lineup and seeds. Games
//! are played through the engine, which decides when each ends and who won, under any end rule.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Add, Range};

use chain_reaction_engine::game::{EndRule, Game, Outcome, Setup, SetupError, Status};
use chain_reaction_engine::graph::{ConnectedGraph, Graph};
use chain_reaction_engine::player::{Player, Players, PlayersError};

use crate::agent::{Agent, Turn, seeded};
use crate::roster::Named;

/// A game played to its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record<V> {
    /// The players, one per seat.
    pub players: Players,
    /// The moves, in order.
    pub history: Vec<V>,
    /// The result.
    pub outcome: Outcome,
}

/// Why a game between seats of agents could not be played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayError<V> {
    /// There are fewer than two seats.
    TooFewSeats,
    /// There are more seats than players a game can number (255).
    TooManySeats,
    /// The end rule does not allow the game: Misère with more than two players, One owner with
    /// two, or a fixed horizon longer than the longest game on the board.
    Setup(SetupError),
    /// An agent broke its law: it chose a vertex that is not a legal move.
    Illegal {
        /// The position of the move in the history, from 0.
        index: usize,
        /// The player whose agent chose it.
        player: Player,
        /// The vertex chosen.
        vertex: V,
    },
    /// The engine reports a player to move without a legal move, or a player without a seat.
    /// Neither can happen: the engine passes over players without a move, and the players are
    /// numbered from the seats.
    Inconsistent,
}

/// Plays a game on `graph` under `end_rule` with one player per seat, in seat order, from the
/// generator for `seed`; every agent draws from that one generator, in the order of the moves.
///
/// The game ends: it has at most `2m − n + 1` moves on a graph with `n` vertices and `m` edges,
/// under every end rule (see `chain_reaction_engine::game`).
///
/// # Errors
///
/// If there are fewer than two seats or more than 255, the end rule does not allow the game, or
/// an agent chooses an illegal move.
pub fn play<G: Graph + Clone>(
    graph: &ConnectedGraph<G>,
    end_rule: EndRule,
    seats: &[&dyn Agent<G>],
    seed: u64,
) -> Result<Record<G::Vertex>, PlayError<G::Vertex>> {
    let count = u8::try_from(seats.len()).map_err(|_| PlayError::TooManySeats)?;
    let players = Players::new(count).map_err(|error| match error {
        PlayersError::TooFew => PlayError::TooFewSeats,
    })?;
    let setup = Setup::new(graph.clone(), players, end_rule).map_err(PlayError::Setup)?;
    let mut rng = seeded(seed);
    // The game so far; each turn replaces it by the game after the chosen move.
    let mut game = Game::new(setup);
    loop {
        if let Status::Over { end, .. } = game.status() {
            return Ok(Record {
                players,
                history: game.history().to_vec(),
                outcome: end.outcome(),
            });
        }
        let next = {
            let turn = Turn::of(&game).ok_or(PlayError::Inconsistent)?;
            let player = turn.player();
            let agent = seats
                .get(usize::from(player.index()))
                .ok_or(PlayError::Inconsistent)?;
            let vertex = agent.choose(&turn, &mut rng);
            turn.moves()
                .iter()
                .find(|(v, _)| *v == vertex)
                .map(|(_, after)| after.clone())
                .ok_or(PlayError::Illegal {
                    index: game.history().len(),
                    player,
                    vertex,
                })?
        };
        game = next;
    }
}

/// A tournament: every board, every number of players, every seat order of distinct agents of the
/// lineup, and every seed, under one end rule.
///
/// The numbers of players are a set: one listed twice is played once, so that no game is played,
/// and counted, twice. A board and a number of players that the end rule does not allow (see
/// [`Tournament::excluded`]) play no game.
///
/// A *seat order* for `k` players is a sequence of `k` distinct agents of the lineup, the first
/// seated first; so with `k` players every subset of `k` agents meets in every order. A number of
/// players larger than the lineup has no seat order, and plays no game.
pub struct Tournament<'a, G> {
    /// The boards.
    pub boards: &'a [Named<ConnectedGraph<G>>],
    /// The numbers of players.
    pub player_counts: &'a [Players],
    /// How every game ends.
    pub end_rule: EndRule,
    /// The agents.
    pub lineup: &'a [Named<&'a dyn Agent<G>>],
    /// The seeds: each seat order on each board plays one game per seed.
    pub seeds: Range<u64>,
}

/// Wins, draws and losses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// Games won.
    pub wins: u32,
    /// Games drawn: nobody won.
    pub draws: u32,
    /// Games someone else won.
    pub losses: u32,
}

impl Add for Tally {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            wins: self.wins + other.wins,
            draws: self.draws + other.draws,
            losses: self.losses + other.losses,
        }
    }
}

impl Tally {
    /// The tally of one game for `player`.
    fn of(outcome: Outcome, player: Player) -> Self {
        let one = |wins, draws, losses| Self {
            wins,
            draws,
            losses,
        };
        match outcome {
            Outcome::Won(winner) if winner == player => one(1, 0, 0),
            Outcome::Won(_) => one(0, 0, 1),
            Outcome::Drawn => one(0, 1, 0),
        }
    }
}

/// The aggregated results of the games of one set of agents on one board with one number of
/// players, over every seat order and seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matchup {
    /// The board's name.
    pub board: String,
    /// The number of players.
    pub players: usize,
    /// Each agent's name and results, in lineup order.
    pub standings: Vec<Named<Tally>>,
    /// Each agent's name and results in the games where it moved first, in lineup order.
    ///
    /// Every agent moves first in the same number of games, `games / players`, since every seat
    /// order is played with every seed.
    pub first_seat: Vec<Named<Tally>>,
    /// The number of games.
    pub games: u32,
    /// The number of games won by the player who moved first.
    pub first_player_wins: u32,
    /// The total number of moves over all games.
    pub moves: usize,
    /// The number of distinct games: of distinct pairs of a seat order and a history. Agents
    /// that break ties alike replay the same game from different seeds, and then the games are
    /// fewer independent trials than they seem.
    pub distinct_games: usize,
    /// The number of distinct openings: of distinct pairs of a seat order and the first
    /// [`OPENING`] moves of a history (all of it, if it is shorter).
    pub distinct_openings: usize,
}

/// The length of an opening, in moves, for [`Matchup::distinct_openings`]: two moves of each
/// player in a game of two.
pub const OPENING: usize = 4;

impl Matchup {
    /// The fraction of games won by the player who moved first.
    #[must_use]
    pub fn first_player_win_rate(&self) -> f64 {
        f64::from(self.first_player_wins) / f64::from(self.games)
    }

    /// The mean number of moves in a game.
    #[must_use]
    // A tournament plays far fewer than 2^52 moves, so the conversion is exact.
    #[allow(clippy::cast_precision_loss)]
    pub fn mean_length(&self) -> f64 {
        self.moves as f64 / f64::from(self.games)
    }
}

/// What one matchup has gathered so far.
#[derive(Clone, Debug)]
struct Accumulator<V> {
    /// Each agent's tally, by position in the lineup.
    tallies: BTreeMap<usize, Tally>,
    /// Each agent's tally in the games where it moved first, by position in the lineup.
    first_seat: BTreeMap<usize, Tally>,
    games: u32,
    first_player_wins: u32,
    moves: usize,
    /// The seat orders and histories of the games.
    histories: BTreeSet<(Vec<usize>, Vec<V>)>,
}

impl<V> Default for Accumulator<V> {
    fn default() -> Self {
        Self {
            tallies: BTreeMap::new(),
            first_seat: BTreeMap::new(),
            games: 0,
            first_player_wins: 0,
            moves: 0,
            histories: BTreeSet::new(),
        }
    }
}

impl<V: Ord + Clone> Accumulator<V> {
    /// Adds a game, whose seats hold the agents of `order` (by position in the lineup).
    fn record(&mut self, order: &[usize], record: &Record<V>) {
        for (player, &i) in record.players.all().zip(order) {
            let tally = self.tallies.entry(i).or_default();
            *tally = *tally + Tally::of(record.outcome, player);
            // Every agent of the matchup gets an entry, so that every agent is listed.
            let first = self.first_seat.entry(i).or_default();
            if player == record.players.first() {
                *first = *first + Tally::of(record.outcome, player);
            }
        }
        self.games += 1;
        self.first_player_wins += u32::from(record.outcome == Outcome::Won(record.players.first()));
        self.moves += record.history.len();
        self.histories
            .insert((order.to_vec(), record.history.clone()));
    }

    /// The number of distinct openings among the games.
    fn openings(&self) -> usize {
        self.histories
            .iter()
            .map(|(order, history)| (order, history.iter().take(OPENING).collect::<Vec<_>>()))
            .collect::<BTreeSet<_>>()
            .len()
    }
}

/// One game of a tournament: a board, a seat order and a seed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fixture {
    /// The board, by position in the tournament's boards.
    pub board: usize,
    /// The seats, the first seated first: agents by position in the lineup.
    pub order: Vec<usize>,
    /// The seed.
    pub seed: u64,
}

/// A board and a number of players of a tournament that its end rule does not allow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Excluded {
    /// The board's name.
    pub board: String,
    /// The number of players.
    pub players: usize,
    /// Why the end rule does not allow them.
    pub error: SetupError,
}

impl<G: Graph + Clone> Tournament<'_, G> {
    /// The numbers of players, each once, fewest first.
    fn counts(&self) -> BTreeMap<usize, Players> {
        self.player_counts
            .iter()
            .map(|&players| (players.all().count(), players))
            .collect()
    }

    /// Whether the end rule allows a game on `board` with `players`.
    fn allows(&self, board: &ConnectedGraph<G>, players: Players) -> Result<(), SetupError> {
        Setup::new(board.clone(), players, self.end_rule).map(|_| ())
    }

    /// Every pair of a board and a number of players that the end rule does not allow, with the
    /// reason, by board and then number of players: they play no game.
    #[must_use]
    pub fn excluded(&self) -> Vec<Excluded> {
        self.boards
            .iter()
            .flat_map(|board| {
                self.counts().into_iter().filter_map(move |(k, players)| {
                    self.allows(&board.value, players)
                        .err()
                        .map(|error| Excluded {
                            board: board.name.clone(),
                            players: k,
                            error,
                        })
                })
            })
            .collect()
    }

    /// Every game of the tournament: by board, number of players (each once, fewest first), seat
    /// order and seed, in that order; leaving out the boards and numbers of players that the end
    /// rule does not allow.
    #[must_use]
    pub fn fixtures(&self) -> Vec<Fixture> {
        self.boards
            .iter()
            .enumerate()
            .flat_map(|(board, graph)| {
                self.counts()
                    .into_iter()
                    .filter(|&(_, players)| self.allows(&graph.value, players).is_ok())
                    .flat_map(move |(k, _)| {
                        arrangements(self.lineup.len(), k)
                            .into_iter()
                            .flat_map(move |order| {
                                self.seeds.clone().map(move |seed| Fixture {
                                    board,
                                    order: order.clone(),
                                    seed,
                                })
                            })
                    })
            })
            .collect()
    }

    /// Plays one game of the tournament.
    ///
    /// The game depends on the fixture and on what the agents of the lineup choose, and on nothing
    /// else; so two tournaments with the same boards and equal lineups play the same game for the
    /// same fixture (see [`play`]).
    ///
    /// # Errors
    ///
    /// If the fixture names a board or an agent that the tournament does not have, the end rule
    /// does not allow the game, or an agent chooses an illegal move (see [`play`]).
    pub fn play(&self, fixture: &Fixture) -> Result<Record<G::Vertex>, PlayError<G::Vertex>> {
        let board = self
            .boards
            .get(fixture.board)
            .ok_or(PlayError::Inconsistent)?;
        let seats = fixture
            .order
            .iter()
            .map(|&i| self.lineup.get(i).map(|agent| agent.value))
            .collect::<Option<Vec<&dyn Agent<G>>>>()
            .ok_or(PlayError::Inconsistent)?;
        play(&board.value, self.end_rule, &seats, fixture.seed)
    }

    /// Aggregates the games played by board, number of players and set of agents, in that order.
    ///
    /// The result does not depend on the order of the games, so they may be played in any order,
    /// or in parallel. Games of a board the tournament does not have are left out.
    pub fn tally<'r, V: Ord + Clone + 'r>(
        &self,
        games: impl IntoIterator<Item = (&'r Fixture, &'r Record<V>)>,
    ) -> Vec<Matchup> {
        let matchups = games.into_iter().fold(
            BTreeMap::<(usize, usize, Vec<usize>), Accumulator<V>>::new(),
            |mut matchups, (fixture, record)| {
                let mut agents = fixture.order.clone();
                agents.sort_unstable();
                matchups
                    .entry((fixture.board, fixture.order.len(), agents))
                    .or_default()
                    .record(&fixture.order, record);
                matchups
            },
        );
        let named = |tallies: &BTreeMap<usize, Tally>| -> Vec<Named<Tally>> {
            tallies
                .iter()
                .filter_map(|(&i, &tally)| {
                    self.lineup.get(i).map(|agent| Named {
                        name: agent.name.clone(),
                        value: tally,
                    })
                })
                .collect()
        };
        matchups
            .into_iter()
            .filter_map(|((b, k, _), acc)| {
                let board = self.boards.get(b)?;
                Some(Matchup {
                    board: board.name.clone(),
                    players: k,
                    standings: named(&acc.tallies),
                    first_seat: named(&acc.first_seat),
                    games: acc.games,
                    first_player_wins: acc.first_player_wins,
                    moves: acc.moves,
                    distinct_games: acc.histories.len(),
                    distinct_openings: acc.openings(),
                })
            })
            .collect()
    }

    /// Plays every game of the tournament in order, and aggregates the results (see
    /// [`Tournament::tally`]).
    ///
    /// # Errors
    ///
    /// If an agent chooses an illegal move (see [`play`]).
    pub fn run(&self) -> Result<Vec<Matchup>, PlayError<G::Vertex>> {
        let fixtures = self.fixtures();
        let records = fixtures
            .iter()
            .map(|fixture| self.play(fixture))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self.tally(fixtures.iter().zip(&records)))
    }
}

/// Every sequence of `k` distinct numbers below `n`, in lexicographic order.
fn arrangements(n: usize, k: usize) -> Vec<Vec<usize>> {
    (0..k).fold(vec![Vec::new()], |partial, _| {
        partial
            .iter()
            .flat_map(|prefix| {
                (0..n)
                    .filter(|i| !prefix.contains(i))
                    .map(|i| prefix.iter().copied().chain([i]).collect())
            })
            .collect()
    })
}
