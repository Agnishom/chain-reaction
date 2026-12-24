//! The binding of the analysis mode (`docs/design/analysis-mode.md`): a [`Study`] handle holds the
//! study of one position (`chain_reaction_ai::search::study`) for a viewer, and goes one step
//! deeper at each call of [`Study::next_depth`], within the time it is given, or expands a node of
//! its tree ([`Study::expand`]). The Web Worker of the analysis drives it step by step, so that it
//! can post what each step found and stop when the position changes.
//!
//! Every answer names the positions of the tree that it mentions (the moves ranked, and the
//! positions along their lines) with their boards, what follows them and what their last move
//! did, but only those that no earlier answer of the same study reported: the handle remembers
//! them, so that each step sends the page little more than the scores and lines that changed.
//!
//! The scores at a given number of steps are a function of the request, with a fixed seed
//! ([`ANALYSIS_SEED`]) for the order of equal moves; only how many steps fit in the time depends on
//! the machine. A request is untrusted input: its setup and history are replayed through the
//! engine by [`Replica::from_record`], as the computer's are, and a request that is not a game in
//! which someone is to move, or whose viewer is not one of its players, is answered with an
//! [`AnalysisError`] at every call, never searched and never thrown. A path to expand is parsed
//! into cells here, once; a vertex off the board is an illegal move of the path.

use std::collections::BTreeSet;
use std::num::NonZeroU32;
use std::ops::ControlFlow;
use std::time::Duration;

use chain_reaction_ai::agent::{Turn, seeded};
use chain_reaction_ai::budget::{Budget, Clock};
use chain_reaction_ai::search::study::{self, ExpandError};
use chain_reaction_engine::game;
use chain_reaction_engine::graph::Cell;
use chain_reaction_engine::player::Player;
use chain_reaction_protocol::record::{Record, Replica};
use tsify::{Ts, Tsify};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::computer::BrowserClock;
use crate::interface::analysis::{
    AnalysisError, DepthResult, Effect, ExpandRequest, ExpandResult, Next, Ranking, Refusal,
    StudiedMove, StudyRequest, Tie, TreePosition,
};
use crate::interface::{Vertex, number};
use crate::{Cells, interface};

/// The seed of the study's generator, which orders moves of equal value: fixed, so that a study
/// is reproducible.
pub const ANALYSIS_SEED: u64 = 0;

/// How many moves of each ranking get their spread: the best few that the panel shows.
pub const SPREADS: usize = 5;

/// The study named a cell that is not a cell of the board, or a move that is not legal. This
/// cannot happen, since the study lists the engine's legal moves, which are cells of the board;
/// but the types do not say so, and the binding throws it as a fault rather than hiding it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Misstudied;

/// The study of a position for a viewer, step by step, or why there is none.
#[wasm_bindgen]
pub struct Study {
    studied: Result<Studied, AnalysisError>,
}

/// A position being studied.
struct Studied {
    /// The game, replayed from the request; someone is to move in it.
    replica: Replica,
    viewer: Player,
    cells: Cells,
    /// The steps of the deepest ranking completed, if any.
    steps: Option<NonZeroU32>,
    /// Whether that ranking was exact: there is nothing deeper.
    exact: bool,
    /// The paths of the positions already reported.
    reported: BTreeSet<Vec<Cell>>,
}

impl Study {
    /// The study of the game that `request` describes, for its viewer; or why there is none: the
    /// setup is rejected, a move of the history is not allowed (the first one), the game is over,
    /// or the viewer is not a player. Nothing is searched yet.
    #[must_use]
    pub fn new(request: &StudyRequest) -> Self {
        let record = Record {
            setup: request.setup.clone().into(),
            moves: request.history.iter().copied().map(Into::into).collect(),
        };
        let studied = Replica::from_record(&record)
            .map_err(AnalysisError::from)
            .and_then(|replica| {
                let rules = replica.rules();
                let viewer = rules
                    .player(request.viewer.0)
                    .ok_or(AnalysisError::NotAPlayer)?;
                if Turn::of(replica.game()).is_none() {
                    return Err(AnalysisError::GameOver);
                }
                Ok(Studied {
                    cells: Cells::of(rules),
                    replica,
                    viewer,
                    steps: None,
                    exact: false,
                    reported: BTreeSet::new(),
                })
            });
        Self { studied }
    }

    /// One more step of the study, within `limit` on `clock`: every move of the position scored
    /// to one step more than the last answer (to 1 step at the first call), with the positions it
    /// names that were not reported yet; or nothing, if the step did not complete in time or the
    /// last one was exact. Under a clock that does not advance, a function of the request and the
    /// calls before.
    ///
    /// # Errors
    ///
    /// [`Misstudied`], which cannot happen (see there).
    pub fn next_depth<C: Clock>(
        &mut self,
        limit: Duration,
        clock: C,
    ) -> Result<DepthResult, Misstudied> {
        let studied = match &mut self.studied {
            Ok(studied) => studied,
            Err(error) => return Ok(DepthResult::Rejected { error: *error }),
        };
        if studied.exact {
            return Ok(DepthResult::Finished);
        }
        let steps = studied
            .steps
            .map_or(NonZeroU32::MIN, |s| s.saturating_add(1));
        let game = studied.replica.game().clone();
        let Some(turn) = Turn::of(&game) else {
            return Ok(DepthResult::Rejected {
                error: AnalysisError::GameOver,
            });
        };
        let study = study::Study::new(&turn, studied.viewer, &mut seeded(ANALYSIS_SEED));
        let Ok(ranking) = study.rank(steps, &Budget::Time { limit, clock }, SPREADS) else {
            return Ok(DepthResult::OutOfTime);
        };
        studied.steps = Some(steps);
        studied.exact = ranking.is_final();
        let plies = ranking
            .moves()
            .map(|m| number(m.line.len()).saturating_add(1))
            .max()
            .unwrap_or(1);
        Ok(DepthResult::Deepened {
            steps: steps.get(),
            plies,
            positions: studied.report(&[], &ranking)?,
            ranking: studied.ranking(&ranking)?,
            exact: studied.exact,
            nodes: u32::try_from(ranking.nodes).unwrap_or(u32::MAX),
        })
    }

    /// The moves of the node that `path` leads to from the position, scored to the study's
    /// steps (1 before any) within `limit` on `clock`, or to as many steps as completed in that
    /// time, deepening from the fewest at which the node is within the horizon (or 1, once, if it
    /// is beyond at every depth), every attempt under the one deadline; with the positions they
    /// name that were not reported yet. Or why there are none: a move of the path is not legal (a
    /// vertex off the board included), the node is decided for the viewer, or not even one step
    /// completed in time.
    ///
    /// # Errors
    ///
    /// [`Misstudied`], which cannot happen (see there).
    pub fn expand<C: Clock>(
        &mut self,
        path: &[Vertex],
        limit: Duration,
        clock: C,
    ) -> Result<ExpandResult, Misstudied> {
        let studied = match &mut self.studied {
            Ok(studied) => studied,
            Err(error) => return Ok(ExpandResult::Rejected { error: *error }),
        };
        let refused = |refusal| Ok(ExpandResult::Refused { refusal });
        let cells = match path
            .iter()
            .zip(0..)
            .map(|(&vertex, index)| studied.cells.cell(vertex).ok_or(index))
            .collect::<Result<Vec<Cell>, u32>>()
        {
            Ok(cells) => cells,
            Err(index) => return refused(Refusal::Illegal { index }),
        };
        let game = studied.replica.game().clone();
        let Some(turn) = Turn::of(&game) else {
            return Ok(ExpandResult::Rejected {
                error: AnalysisError::GameOver,
            });
        };
        let study = study::Study::new(&turn, studied.viewer, &mut seeded(ANALYSIS_SEED));
        let deepest = studied.steps.unwrap_or(NonZeroU32::MIN);
        // The depths to try, deepening: those from 1 to the study's at which the node is within
        // the horizon, or 1 alone if it is within at none (it is beyond at every depth, and its
        // expansion is the same at each). A refusal is the same at every depth: it comes here.
        let within = (1..=deepest.get())
            .filter_map(NonZeroU32::new)
            .map(|steps| study.reach(&cells, steps).map(|reach| (steps, reach)))
            .collect::<Result<Vec<_>, _>>();
        let attempts: Vec<NonZeroU32> = match within {
            Ok(reaches) => {
                let within: Vec<NonZeroU32> = reaches
                    .iter()
                    .filter(|(_, reach)| *reach == study::Reach::Within)
                    .map(|(steps, _)| *steps)
                    .collect();
                if within.is_empty() {
                    vec![NonZeroU32::MIN]
                } else {
                    within
                }
            }
            Err(ExpandError::Illegal { index }) => {
                return refused(Refusal::Illegal {
                    index: number(index),
                });
            }
            Err(ExpandError::Decided) => return refused(Refusal::Decided),
            Err(ExpandError::Exhausted) => return Ok(ExpandResult::OutOfTime),
        };
        // Every attempt shares the one deadline, `limit` from now, up to the first that fails:
        // the deepest that completed is the answer.
        let start = clock.elapsed();
        let found = attempts
            .into_iter()
            .map(|steps| {
                let left = limit.saturating_sub(clock.elapsed().saturating_sub(start));
                let budget = Budget::Time {
                    limit: left,
                    clock: &clock,
                };
                if left.is_zero() {
                    Err(ExpandError::Exhausted)
                } else {
                    study
                        .expand(&cells, steps, &budget, SPREADS)
                        .map(|expansion| (steps, expansion))
                }
            })
            .try_fold(None, |done, attempt| match attempt {
                Ok(deeper) => ControlFlow::Continue(Some(deeper)),
                Err(error) => ControlFlow::Break((done, error)),
            });
        let found = match found {
            ControlFlow::Continue(Some(done))
            | ControlFlow::Break((Some(done), ExpandError::Exhausted)) => Ok(done),
            ControlFlow::Continue(None) => Err(ExpandError::Exhausted),
            ControlFlow::Break((_, error)) => Err(error),
        };
        match found {
            Ok((steps, expansion)) => Ok(ExpandResult::Expanded {
                path: path.to_vec(),
                steps: steps.get(),
                reach: expansion.reach.into(),
                positions: studied.report(&cells, &expansion.ranking)?,
                ranking: studied.ranking(&expansion.ranking)?,
                nodes: u32::try_from(expansion.ranking.nodes).unwrap_or(u32::MAX),
            }),
            Err(ExpandError::Exhausted) => Ok(ExpandResult::OutOfTime),
            Err(ExpandError::Illegal { index }) => refused(Refusal::Illegal {
                index: number(index),
            }),
            Err(ExpandError::Decided) => refused(Refusal::Decided),
        }
    }
}

impl Studied {
    /// The vertex of a cell.
    fn vertex(&self, cell: Cell) -> Result<Vertex, Misstudied> {
        self.replica
            .rules()
            .vertex(cell)
            .map(Vertex::from)
            .ok_or(Misstudied)
    }

    /// A ranking in the interface's terms.
    fn ranking(&self, ranking: &study::Ranking<Cell>) -> Result<Ranking, Misstudied> {
        Ok(Ranking {
            mover: ranking.mover.into(),
            ties: ranking
                .ties
                .iter()
                .map(|tie| {
                    Ok(Tie {
                        score: tie.value.into(),
                        moves: tie
                            .moves
                            .iter()
                            .map(|studied| {
                                Ok(StudiedMove {
                                    vertex: self.vertex(studied.vertex)?,
                                    score: studied.value.into(),
                                    line: studied
                                        .line
                                        .iter()
                                        .map(|&cell| self.vertex(cell))
                                        .collect::<Result<_, _>>()?,
                                    spread: studied.spread.into(),
                                })
                            })
                            .collect::<Result<_, _>>()?,
                    })
                })
                .collect::<Result<_, _>>()?,
        })
    }

    /// The positions that `ranking`, of the node at `node` (the cells from the position studied),
    /// names and that were not reported yet: the position after each move and those along its
    /// line, in that order. They are marked reported.
    fn report(
        &mut self,
        node: &[Cell],
        ranking: &study::Ranking<Cell>,
    ) -> Result<Vec<TreePosition>, Misstudied> {
        let start = node
            .iter()
            .try_fold(self.replica.game().clone(), |game, &cell| {
                game.play(cell)
                    .map(|(after, _)| after)
                    .map_err(|_| Misstudied)
            })?;
        let lines: Vec<Vec<Cell>> = ranking
            .moves()
            .map(|studied| [&[studied.vertex], studied.line.as_slice()].concat())
            .collect();
        lines.iter().try_fold(Vec::new(), |reported, line| {
            line.iter()
                .try_fold(
                    (reported, start.clone(), node.to_vec()),
                    |(mut reported, game, mut path), &cell| {
                        let (after, report) = game.play(cell).map_err(|_| Misstudied)?;
                        path.push(cell);
                        if self.reported.insert(path.clone()) {
                            reported.push(self.position(&path, &after, &report)?);
                        }
                        Ok((reported, after, path))
                    },
                )
                .map(|(reported, _, _)| reported)
        })
    }

    /// The report of the position after the moves `path`, the last of which led to `after` as
    /// `report` says.
    fn position(
        &self,
        path: &[Cell],
        after: &game::Game<chain_reaction_protocol::grid::BoardGraph>,
        report: &game::MoveReport<Cell>,
    ) -> Result<TreePosition, Misstudied> {
        let mover = report.mover();
        let before = report.placed().chips_of(mover).saturating_sub(1);
        let stabilization = report.stabilization();
        Ok(TreePosition {
            path: path
                .iter()
                .map(|&cell| self.vertex(cell))
                .collect::<Result<_, _>>()?,
            board: self.cells.snapshot(after.board()),
            next: match after.status() {
                game::Status::ToMove { player, .. } => Next::ToMove {
                    player: (*player).into(),
                },
                game::Status::Over { end, .. } => Next::Over { end: (*end).into() },
            },
            effect: Effect {
                explosions: number(
                    stabilization
                        .waves()
                        .iter()
                        .map(|wave| wave.fired().len())
                        .sum(),
                ),
                captured: number(
                    after
                        .board()
                        .chips_of(mover)
                        .saturating_sub(before)
                        .saturating_sub(1),
                ),
                settling: interface::Settling::from(stabilization.settling()),
            },
        })
    }
}

/// The bindings, on the browser's clock. Values cross the boundary as [`Ts`], converted here; a
/// semantic failure (a rejected request, a refused path) is a value of the result.
#[wasm_bindgen]
impl Study {
    /// The study of the game that `request` describes, for its viewer. Nothing is searched yet;
    /// a request that cannot be studied is answered as such at every call.
    ///
    /// # Errors
    ///
    /// If the request does not convert.
    #[wasm_bindgen(constructor)]
    pub fn new_js(request: &Ts<StudyRequest>) -> Result<Study, JsError> {
        Ok(Self::new(&request.to_rust()?))
    }

    /// One more step of the study, within `budget_ms` milliseconds.
    ///
    /// # Errors
    ///
    /// If a value does not convert, or if the study named a cell off the board, which cannot
    /// happen ([`Misstudied`]).
    #[wasm_bindgen(js_name = nextDepth)]
    pub fn next_depth_js(&mut self, budget_ms: u32) -> Result<Ts<DepthResult>, JsError> {
        let result = self
            .next_depth(
                Duration::from_millis(u64::from(budget_ms)),
                BrowserClock::default(),
            )
            .map_err(misstudied)?;
        Ok(result.into_ts()?)
    }

    /// The moves of the node that `request.path` leads to, within `budget_ms` milliseconds.
    ///
    /// # Errors
    ///
    /// If a value does not convert, or if the study named a cell off the board, which cannot
    /// happen ([`Misstudied`]).
    #[wasm_bindgen(js_name = expand)]
    pub fn expand_js(
        &mut self,
        request: &Ts<ExpandRequest>,
        budget_ms: u32,
    ) -> Result<Ts<ExpandResult>, JsError> {
        let result = self
            .expand(
                &request.to_rust()?.path,
                Duration::from_millis(u64::from(budget_ms)),
                BrowserClock::default(),
            )
            .map_err(misstudied)?;
        Ok(result.into_ts()?)
    }
}

/// The fault of [`Misstudied`], thrown.
fn misstudied(Misstudied: Misstudied) -> JsError {
    JsError::new("the study named a move that is not on the board")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::time::Duration;

    use proptest::prelude::*;
    use proptest::sample::Index;

    use super::Study;
    use crate::Game;
    use crate::computer::tests::{Ticking, legal, play, setups};
    use crate::interface::analysis::{
        AnalysisError, DepthResult, ExpandResult, Next, Reach, Refusal, Score, StudyRequest,
        TreePosition,
    };
    use crate::interface::{
        End, Outcome, PlayResult, Player, RestartResult, Setup, Snapshot, Status, Vertex,
    };
    use crate::tests::any_setups;

    /// Time enough for small boards on a clock that ticks a millisecond per reading (once per
    /// position expanded), and a bound on the work on large ones.
    const LIMIT: Duration = Duration::from_millis(500);

    fn request(setup: &Setup, history: &[Vertex], viewer: u32) -> StudyRequest {
        StudyRequest {
            setup: setup.clone(),
            history: history.to_vec(),
            viewer: Player(viewer),
        }
    }

    /// The winner of a game that ended so, if anyone won.
    fn winner(end: End) -> Option<Player> {
        match end {
            End::Endless { winner, .. } | End::Eliminated { winner } | End::OneOwner { winner } => {
                Some(winner)
            }
            End::NoOneCanPlace { outcome } | End::Horizon { outcome } => match outcome {
                Outcome::Won { player } => Some(player),
                Outcome::Drawn => None,
            },
        }
    }

    /// The chips of `player` in `snapshot`.
    fn chips(snapshot: &Snapshot, player: Player) -> u32 {
        snapshot
            .players
            .iter()
            .find(|view| view.player == player)
            .map_or(0, |view| view.chips)
    }

    /// Checks that `position` is what the engine says of playing its path in the game of `setup`
    /// after `history` (the game studied): the board, what follows and what the last move did.
    fn check_position(
        setup: &Setup,
        history: &[Vertex],
        position: &TreePosition,
    ) -> Result<(), TestCaseError> {
        let (last, before) = position.path.split_last().unwrap();
        let mut replayed = Game::new().unwrap();
        let RestartResult::Started { .. } = replayed.restart(setup.clone()) else {
            panic!("the setup was accepted once");
        };
        for &vertex in history.iter().chain(before) {
            let PlayResult::Played { .. } = replayed.play(vertex) else {
                return Err(TestCaseError::fail("a move of the path is rejected"));
            };
        }
        let PlayResult::Played { report } = replayed.preview(*last) else {
            return Err(TestCaseError::fail("the last move of the path is rejected"));
        };
        let after = &report.view;
        let board = Snapshot {
            contents: after.cells.iter().map(|cell| cell.content).collect(),
            players: after.players.clone(),
        };
        prop_assert_eq!(&position.board, &board);
        match (&after.status, position.next) {
            (Status::ToMove { player, .. }, Next::ToMove { player: next }) => {
                prop_assert_eq!(*player, next);
            }
            (Status::Over { end }, Next::Over { end: next }) => prop_assert_eq!(*end, next),
            (status, next) => {
                return Err(TestCaseError::fail(format!("{next:?} for {status:?}")));
            }
        }
        let fired: usize = report.waves.iter().map(|wave| wave.fired.len()).sum();
        prop_assert_eq!(position.effect.explosions as usize, fired);
        prop_assert_eq!(position.effect.settling, report.settling);
        prop_assert_eq!(
            position.effect.captured,
            chips(&board, report.mover) - chips(&report.placed, report.mover)
        );
        Ok(())
    }

    proptest! {
        /// In a game in which someone is to move, each step scores every legal move once, in
        /// runs best first for the player to move, one step deeper than the last; a move that
        /// ends the game is won or lost in one move for the viewer; every position named (each
        /// move, and each position along its line) is reported once over the whole study, with
        /// the board, what follows and what the move did as the engine says; and the same
        /// request gets the same answers. A node expanded within the horizon has the score of
        /// its best move, and its line goes on with that move.
        #[test]
        fn each_step_scores_every_move_and_reports_each_position_once(
            setup in setups(),
            choices in proptest::collection::vec(any::<Index>(), 0..24),
            viewer: Index,
        ) {
            let (game, history) = play(&setup, choices);
            let viewer = u32::try_from(viewer.index(usize::try_from(setup.players).unwrap())).unwrap();
            let asked = request(&setup, &history, viewer);
            let mut study = Study::new(&asked);
            let first = study.next_depth(LIMIT, Ticking::default()).unwrap();
            prop_assert_eq!(&Study::new(&asked).next_depth(LIMIT, Ticking::default()).unwrap(), &first);
            let view = game.view();
            let (Some(legal), DepthResult::Deepened { steps, ranking, positions, .. }) =
                (legal(&view), &first)
            else {
                match first {
                    DepthResult::OutOfTime => return Ok(()),
                    answer @ (DepthResult::Deepened { .. }
                    | DepthResult::Finished
                    | DepthResult::Rejected { .. }) => {
                        prop_assert!(legal(&view).is_none(), "{answer:?} for {view:?}");
                        prop_assert_eq!(answer, DepthResult::Rejected { error: AnalysisError::GameOver });
                        return Ok(());
                    }
                }
            };
            prop_assert_eq!(*steps, 1);
            let Status::ToMove { player, .. } = view.status else { unreachable!() };
            prop_assert_eq!(ranking.mover, player);
            let mut ranked: Vec<Vertex> =
                ranking.ties.iter().flat_map(|tie| tie.moves.iter().map(|m| m.vertex)).collect();
            ranked.sort_unstable();
            prop_assert_eq!(&ranked, legal);
            for tie in &ranking.ties {
                prop_assert!(!tie.moves.is_empty());
                prop_assert!(tie.moves.iter().all(|m| m.score == tie.score));
            }

            // Every position named, over this step, the next and an expansion, is reported once.
            let mut reported: BTreeSet<Vec<Vertex>> = BTreeSet::new();
            let learn = |reported: &mut BTreeSet<Vec<Vertex>>, positions: &[TreePosition]| -> Result<(), TestCaseError> {
                for position in positions {
                    prop_assert!(reported.insert(position.path.clone()), "{:?} twice", position.path);
                    check_position(&setup, &history, position)?;
                }
                Ok(())
            };
            learn(&mut reported, positions)?;
            let named = |reported: &BTreeSet<Vec<Vertex>>, node: &[Vertex], ranking: &crate::interface::analysis::Ranking| {
                ranking.ties.iter().flat_map(|tie| tie.moves.iter()).all(|m| {
                    let line: Vec<Vertex> = node.iter().copied().chain([m.vertex]).chain(m.line.iter().copied()).collect();
                    (node.len() + 1..=line.len()).all(|end| reported.contains(&line[..end]))
                })
            };
            prop_assert!(named(&reported, &[], ranking));
            for m in ranking.ties.iter().flat_map(|tie| tie.moves.iter()) {
                let position = positions.iter().find(|p| p.path == [m.vertex]).unwrap();
                if let Next::Over { end } = position.next {
                    let expected = match winner(end) {
                        Some(won) if won == Player(viewer) => Score::Won { moves: 1 },
                        Some(_) => Score::Lost { moves: 1 },
                        None => Score::Estimate { value: 0 },
                    };
                    prop_assert_eq!(m.score, expected);
                }
            }

            let best = ranking.ties[0].moves[0].clone();
            let expanded = study.expand(&[best.vertex], LIMIT, Ticking::default()).unwrap();
            match expanded {
                ExpandResult::Expanded { path, steps, reach, ranking: replies, positions, .. } => {
                    prop_assert_eq!(&path, &[best.vertex]);
                    learn(&mut reported, &positions)?;
                    prop_assert!(named(&reported, &path, &replies));
                    if steps == 1 && reach == Reach::Within {
                        prop_assert_eq!(replies.ties[0].score, best.score);
                        prop_assert_eq!(best.line.first(), Some(&replies.ties[0].moves[0].vertex));
                    }
                }
                ExpandResult::Refused { refusal: Refusal::Decided } => {
                    prop_assert!(best.line.is_empty());
                }
                ExpandResult::OutOfTime => {}
                answer @ (ExpandResult::Refused { .. } | ExpandResult::Rejected { .. }) => {
                    return Err(TestCaseError::fail(format!("{answer:?}")));
                }
            }

            match study.next_depth(LIMIT, Ticking::default()).unwrap() {
                DepthResult::Deepened { steps, ranking, positions, .. } => {
                    prop_assert_eq!(steps, 2);
                    learn(&mut reported, &positions)?;
                    prop_assert!(named(&reported, &[], &ranking));
                }
                DepthResult::Finished => {
                    let DepthResult::Deepened { exact, .. } = first else { unreachable!() };
                    prop_assert!(exact);
                }
                DepthResult::OutOfTime => {}
                answer @ DepthResult::Rejected { .. } => {
                    return Err(TestCaseError::fail(format!("{answer:?}")));
                }
            }

            prop_assert_eq!(
                study.expand(&[Vertex(10_000)], LIMIT, Ticking::default()).unwrap(),
                ExpandResult::Refused { refusal: Refusal::Illegal { index: 0 } }
            );
        }

        /// A finished game, a viewer who is not a player and a rejected setup are reported at
        /// every call, and nothing is searched.
        #[test]
        fn what_cannot_be_studied_is_reported(
            setup in setups(),
            choices in proptest::collection::vec(any::<Index>(), 1..8),
            beyond in 0u32..4,
            any_setup in any_setups(),
        ) {
            // Every game ends within the turn bound, so cycling the choices ends it.
            let (_, history) = play(&setup, choices.iter().copied().cycle());
            let rejected = |asked: &StudyRequest, error: AnalysisError| -> Result<(), TestCaseError> {
                let mut study = Study::new(asked);
                prop_assert_eq!(study.next_depth(LIMIT, Ticking::default()).unwrap(), DepthResult::Rejected { error });
                prop_assert_eq!(study.expand(&[], LIMIT, Ticking::default()).unwrap(), ExpandResult::Rejected { error });
                Ok(())
            };
            rejected(&request(&setup, &history, 0), AnalysisError::GameOver)?;
            rejected(&request(&setup, &[], setup.players + beyond), AnalysisError::NotAPlayer)?;
            match Game::new().unwrap().restart(any_setup.clone()) {
                RestartResult::Started { .. } => {}
                RestartResult::Rejected { error } => {
                    rejected(&request(&any_setup, &[], 0), AnalysisError::Setup { error })?;
                }
            }
        }
    }

    /// An expansion keeps to its time, however many depths it tries: every attempt shares one
    /// deadline. On a clock that ticks a millisecond per reading, an expansion given 30 ms after
    /// two steps of the study reads it a few times more than 30, never twice as many.
    #[test]
    fn an_expansion_keeps_to_its_time() {
        use chain_reaction_ai::budget::Clock;

        let setup = Setup {
            rows: 4,
            cols: 4,
            ..crate::DEFAULT_SETUP
        };
        let mut study = Study::new(&request(&setup, &[], 0));
        let ample = Duration::from_secs(3600);
        let DepthResult::Deepened { ranking, .. } =
            study.next_depth(ample, Ticking::default()).unwrap()
        else {
            panic!("the first step did not complete");
        };
        let DepthResult::Deepened { steps, .. } =
            study.next_depth(ample, Ticking::default()).unwrap()
        else {
            panic!("the second step did not complete");
        };
        assert_eq!(steps, 2);
        let best = ranking.ties[0].moves[0].vertex;
        let limit = Duration::from_millis(30);
        let clock = Ticking::default();
        let answer = study.expand(&[best], limit, &clock).unwrap();
        assert!(
            matches!(
                answer,
                ExpandResult::Expanded { .. } | ExpandResult::OutOfTime
            ),
            "{answer:?}"
        );
        let spent = clock.elapsed();
        assert!(spent <= limit + Duration::from_millis(8), "{spent:?}");
    }

    /// A step that does not complete in time changes nothing: with no time at all, the first step,
    /// and the expansion of the position itself, are out of time (no move of the empty 3 × 3
    /// board is decided), and the next call, with time, gives the first step.
    #[test]
    fn a_step_out_of_time_changes_nothing() {
        let setup = Setup {
            rows: 3,
            cols: 3,
            ..crate::DEFAULT_SETUP
        };
        let mut study = Study::new(&request(&setup, &[], 0));
        assert_eq!(
            study
                .next_depth(Duration::ZERO, Ticking::default())
                .unwrap(),
            DepthResult::OutOfTime
        );
        assert_eq!(
            study
                .expand(&[], Duration::ZERO, Ticking::default())
                .unwrap(),
            ExpandResult::OutOfTime
        );
        let DepthResult::Deepened { steps, .. } =
            study.next_depth(LIMIT, Ticking::default()).unwrap()
        else {
            panic!("the first step did not complete");
        };
        assert_eq!(steps, 1);
    }
}
