//! The binding of playing against the computer: [`computer_move`] answers with the move of the
//! `Search` agent of `chain-reaction-ai`, searched under a time budget measured on the browser's
//! clock, [`BrowserClock`]. See `docs/design/play-vs-computer.md`.
//!
//! The web UI calls it in a Web Worker, which loads its own instance of this module, so that the
//! search never blocks the page. A request is untrusted input: its setup and its history are
//! replayed through the engine by [`Replica::from_record`], as a record received over the network
//! is, and a request that is not a game in which someone is to move is answered with a
//! [`ComputerError`], never searched and never thrown.

use std::cell::Cell;
use std::num::NonZeroU32;
use std::time::Duration;

use chain_reaction_ai::agent::{Turn, seeded};
use chain_reaction_ai::budget::{Budget, Clock};
use chain_reaction_ai::search::Search;
use chain_reaction_protocol::record::{Record, Replica};
use tsify::{Ts, Tsify};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::interface::Vertex;
use crate::interface::computer::{ComputerError, ComputerRequest, ComputerResult};

#[wasm_bindgen]
extern "C" {
    /// `performance.now()`: the milliseconds since the time origin of the page or the worker,
    /// on a monotonic clock.
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn performance_now() -> f64;
}

/// The browser's clock: `performance.now()`, in a page or a Web Worker. Only in a browser:
/// elsewhere, reading it panics, as calling any import of JavaScript does outside WebAssembly.
///
/// It keeps its latest reading, so that it obeys the law of [`Clock`] (time never decreases)
/// whatever the browser reports.
#[derive(Debug, Default)]
pub struct BrowserClock {
    latest: Cell<Duration>,
}

impl Clock for BrowserClock {
    /// The time since the origin of the page or the worker, and never less than at the last
    /// reading. A reading that is not a time (not a number, or negative, which the standard
    /// rules out) is taken as the end of time: a broken clock ends the search at once rather than
    /// letting it run without a limit.
    fn elapsed(&self) -> Duration {
        let reading =
            Duration::try_from_secs_f64(performance_now() / 1000.0).unwrap_or(Duration::MAX);
        let latest = self.latest.get().max(reading);
        self.latest.set(latest);
        latest
    }
}

/// The search chose a cell that is not a cell of the board. This cannot happen, since the search
/// chooses among the engine's legal moves, which are cells of the board; but the types do not
/// say so, and the binding throws it as a fault rather than hiding it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OffBoard;

/// The move of the `Search` agent in the game that `request` describes, searched for at most
/// `request.budget_ms` milliseconds on `clock` (plus the cost of one expansion), with its ties
/// broken by `request.seed`; or why there is none: the setup is rejected, a move of the history
/// is not allowed (the first one), or the game is over.
///
/// Under a deterministic clock, the answer is a function of the request: the same request gives
/// the same move. On the browser's clock, the depth reached, and so the move, depends on the
/// machine.
///
/// # Errors
///
/// [`OffBoard`], which cannot happen (see there).
pub fn computer_move<C: Clock>(
    request: &ComputerRequest,
    clock: C,
) -> Result<ComputerResult, OffBoard> {
    let record = Record {
        setup: request.setup.clone().into(),
        moves: request.history.iter().copied().map(Into::into).collect(),
    };
    let replica = match Replica::from_record(&record) {
        Ok(replica) => replica,
        Err(error) => {
            return Ok(ComputerResult::Rejected {
                error: error.into(),
            });
        }
    };
    let Some(turn) = Turn::of(replica.game()) else {
        return Ok(ComputerResult::Rejected {
            error: ComputerError::GameOver,
        });
    };
    let search = Search {
        budget: Budget::Time {
            limit: Duration::from_millis(u64::from(request.budget_ms)),
            clock,
        },
        max_depth: NonZeroU32::MAX,
    };
    let analysis = search.analyse(&turn, &mut seeded(u64::from(request.seed)));
    let vertex = replica.rules().vertex(analysis.best).ok_or(OffBoard)?;
    Ok(ComputerResult::Chosen {
        vertex: Vertex::from(vertex),
        depth: analysis.depth.get(),
        nodes: u32::try_from(analysis.nodes).unwrap_or(u32::MAX),
    })
}

/// The computer's move in the game that `request` describes, searched on the browser's clock,
/// or why there is none. A semantic failure (a rejected setup, an illegal history, a game that
/// is over) is a value of the result.
///
/// # Errors
///
/// If a value does not convert, or if the search chose a cell off the board, which cannot happen
/// ([`OffBoard`]).
#[wasm_bindgen(js_name = computerMove)]
pub fn computer_move_js(request: &Ts<ComputerRequest>) -> Result<Ts<ComputerResult>, JsError> {
    let result = computer_move(&request.to_rust()?, BrowserClock::default())
        .map_err(|OffBoard| JsError::new("the search chose a cell that is not on the board"))?;
    Ok(result.into_ts()?)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use chain_reaction_ai::budget::Clock;
    use proptest::prelude::*;
    use proptest::sample::Index;

    use super::computer_move;
    use crate::interface::computer::{ComputerError, ComputerRequest, ComputerResult};
    use crate::interface::{
        EndRule, GameView, HorizonResult, MoveError, PlayResult, RestartResult, Setup, Status,
        Vertex, number,
    };
    use crate::tests::{any_setups, boards};
    use crate::{Game, horizon_limits};

    /// A clock that advances by a millisecond each time it is read: time that passes as the
    /// search works, deterministically.
    #[derive(Default)]
    pub(crate) struct Ticking(Cell<Duration>);

    impl Clock for Ticking {
        fn elapsed(&self) -> Duration {
            let now = self.0.get() + Duration::from_millis(1);
            self.0.set(now);
            now
        }
    }

    /// The setups the protocol accepts, on boards up to 5 × 5 of every kind, for 2 to 4 players,
    /// under every end rule the players allow (a fixed horizon within the board's).
    pub(crate) fn setups() -> impl Strategy<Value = Setup> {
        (2u32..=5, 2u32..=5, 2u32..=4)
            .prop_flat_map(|(rows, cols, players)| {
                (boards(rows, cols), 0usize..5, any::<Index>())
                    .prop_map(move |(board, rule, at)| (rows, cols, players, board, rule, at))
            })
            .prop_map(|(rows, cols, players, board, rule, at)| {
                let horizon = match horizon_limits(rows, cols, board.clone()) {
                    HorizonResult::Allowed { moves, .. } => {
                        moves.min + number_at(at, moves.max - moves.min + 1)
                    }
                    HorizonResult::Rejected { error } => panic!("a rejected board: {error:?}"),
                };
                let end_rule = match (rule, players) {
                    (0, _) => EndRule::Elimination,
                    (1, _) | (3, 3..) | (4, ..=2) => EndRule::MostChips,
                    (2, _) => EndRule::FixedHorizon { moves: horizon },
                    (3, _) => EndRule::Misere,
                    _ => EndRule::OneOwner,
                };
                Setup {
                    rows,
                    cols,
                    players,
                    board,
                    end_rule,
                }
            })
    }

    /// The position `at` picks among `count` positions.
    fn number_at(at: Index, count: u32) -> u32 {
        u32::try_from(at.index(usize::try_from(count).unwrap())).unwrap()
    }

    /// A game of `setup` after playing, while someone is to move, the legal move each choice
    /// picks; and its history.
    pub(crate) fn play(
        setup: &Setup,
        choices: impl IntoIterator<Item = Index>,
    ) -> (Game, Vec<Vertex>) {
        let mut game = Game::new().unwrap();
        let RestartResult::Started { .. } = game.restart(setup.clone()) else {
            panic!("a rejected setup: {setup:?}");
        };
        let mut history = Vec::new();
        for choice in choices {
            let Status::ToMove { legal, .. } = game.view().status else {
                break;
            };
            let vertex = *choice.get(&legal);
            let PlayResult::Played { .. } = game.play(vertex) else {
                panic!("a legal move is rejected");
            };
            history.push(vertex);
        }
        (game, history)
    }

    fn request(setup: &Setup, history: &[Vertex], seed: u32, budget_ms: u32) -> ComputerRequest {
        ComputerRequest {
            setup: setup.clone(),
            history: history.to_vec(),
            seed,
            budget_ms,
        }
    }

    /// The legal moves of the player to move in `view`, if someone is.
    pub(crate) fn legal(view: &GameView) -> Option<&[Vertex]> {
        match &view.status {
            Status::ToMove { legal, .. } => Some(legal),
            Status::Over { .. } => None,
        }
    }

    proptest! {
        /// In a game in which someone is to move, the computer chooses one of their legal moves,
        /// and on a deterministic clock the same request gets the same move; in a game that is
        /// over, it has none, and says so.
        #[test]
        fn the_computer_plays_a_legal_move_determined_by_the_request(
            setup in setups(),
            choices in proptest::collection::vec(any::<Index>(), 0..24),
            seed: u32,
            budget_ms in 0u32..=20,
        ) {
            let (game, history) = play(&setup, choices);
            let asked = request(&setup, &history, seed, budget_ms);
            let answer = computer_move(&asked, Ticking::default()).unwrap();
            match (legal(&game.view()), answer) {
                (Some(legal), ComputerResult::Chosen { vertex, depth, .. }) => {
                    prop_assert!(legal.contains(&vertex), "{vertex:?} is not one of {legal:?}");
                    prop_assert!(depth >= 1);
                    prop_assert_eq!(computer_move(&asked, Ticking::default()).unwrap(), answer);
                }
                (None, ComputerResult::Rejected { error: ComputerError::GameOver }) => {}
                (legal, answer) => {
                    return Err(TestCaseError::fail(format!("{answer:?} for {legal:?}")));
                }
            }
        }

        /// Once a game is over, whatever the end rule that ended it, the computer has no move.
        #[test]
        fn a_finished_game_has_no_move(
            setup in setups(),
            choices in proptest::collection::vec(any::<Index>(), 1..8),
            seed: u32,
        ) {
            // Every game ends within the turn bound, so cycling the choices ends it.
            let (game, history) = play(&setup, choices.iter().copied().cycle());
            prop_assert!(legal(&game.view()).is_none());
            prop_assert_eq!(
                computer_move(&request(&setup, &history, seed, 5), Ticking::default()).unwrap(),
                ComputerResult::Rejected { error: ComputerError::GameOver }
            );
        }

        /// A history with a move that is not allowed is reported at the first such move, for the
        /// reason the engine gives for it, whatever follows; nothing is searched. The one
        /// difference is the protocol's order of checks, by which the history is replayed: a
        /// vertex off the board is reported as such even once the game is over.
        #[test]
        fn an_illegal_history_is_reported_at_its_first_illegal_move(
            setup in setups(),
            choices in proptest::collection::vec(any::<Index>(), 0..24),
            bad: Index,
            after in proptest::collection::vec(0u32..40, 0..4),
            seed: u32,
        ) {
            let (mut game, mut history) = play(&setup, choices);
            let index = u32::try_from(history.len()).unwrap();
            let view = game.view();
            let on_board = number(view.cells.len());
            // Every vertex that is not a legal move here, beyond the board included, and why the
            // engine rejects it (a rejected move changes nothing).
            let rejected: Vec<(Vertex, _)> = (0..on_board + 3)
                .map(Vertex)
                .filter(|vertex| !legal(&view).is_some_and(|legal| legal.contains(vertex)))
                .map(|vertex| match game.play(vertex) {
                    PlayResult::Rejected { .. } if vertex.0 >= on_board => {
                        (vertex, MoveError::NotAVertex)
                    }
                    PlayResult::Rejected { error } => (vertex, error),
                    PlayResult::Played { .. } => panic!("{vertex:?} is played but not legal"),
                })
                .collect();
            let &(vertex, error) = bad.get(&rejected);
            history.push(vertex);
            history.extend(after.into_iter().map(Vertex));
            prop_assert_eq!(
                computer_move(&request(&setup, &history, seed, 5), Ticking::default()).unwrap(),
                ComputerResult::Rejected { error: ComputerError::Illegal { index, error } }
            );
        }

        /// The computer answers a game of any setup exactly when the setup is accepted, and
        /// otherwise reports why it is rejected, as starting a game of it does.
        #[test]
        fn a_rejected_setup_is_reported(setup in any_setups(), seed: u32) {
            let answer = computer_move(&request(&setup, &[], seed, 0), Ticking::default()).unwrap();
            match (Game::new().unwrap().restart(setup.clone()), answer) {
                (RestartResult::Started { view }, ComputerResult::Chosen { vertex, .. }) => {
                    prop_assert!(legal(&view).is_some_and(|legal| legal.contains(&vertex)));
                }
                (
                    RestartResult::Rejected { error },
                    ComputerResult::Rejected { error: ComputerError::Setup { error: reported } },
                ) => prop_assert_eq!(reported, error),
                (started, answer) => {
                    return Err(TestCaseError::fail(format!("{answer:?} for {started:?}")));
                }
            }
        }
    }
}
