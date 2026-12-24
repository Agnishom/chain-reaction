//! The binding of the analysis mode (`docs/design/analysis-mode.md`): [`analyse`] answers with
//! every legal move of a position, each with the search's value of the game after it for a
//! viewer, and the board it leads to, so that the UI can draw it. It ranks the moves with
//! `chain_reaction_ai::search::ranking::rank` under a fixed node budget, with a fixed seed, so
//! that the same request gets the same answer on every machine.
//!
//! The web UI calls it in a Web Worker of its own, beside the computer's, so that an analysis
//! never delays the computer's move. A request is untrusted input: its setup and history are
//! replayed through the engine by [`Replica::from_record`], as the computer's are, and a request
//! that is not a game in which someone is to move, or whose viewer is not one of its players, is
//! answered with an [`AnalysisError`], never searched and never thrown.

use chain_reaction_ai::agent::{Turn, seeded};
use chain_reaction_ai::search::ranking::rank;
use chain_reaction_engine::game;
use chain_reaction_protocol::record::{Record, Replica};
use tsify::{Ts, Tsify};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::Cells;
use crate::interface::Vertex;
use crate::interface::analysis::{
    AnalysisError, AnalysisRequest, AnalysisResult, Next, RankedMove,
};

/// The seed of the ranking's generator, which orders moves of equal value: fixed, so that an
/// analysis is reproducible.
pub const ANALYSIS_SEED: u64 = 0;

/// The ranking reported a move that is not one of the position's moves, or not a cell of the
/// board. This cannot happen, since the ranking lists the engine's legal moves, which are cells of
/// the board; but the types do not say so, and the binding throws it as a fault rather than
/// hiding it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Misranked;

/// Every move of the game that `request` describes, ranked best first for the player to move,
/// each with its score for `request.viewer`, searched within `request.nodes` nodes, and the board
/// it leads to; or why there are none: the setup is rejected, a move of the history is not
/// allowed (the first one), the game is over, or the viewer is not a player. A function of the
/// request.
///
/// # Errors
///
/// [`Misranked`], which cannot happen (see there).
pub fn analyse(request: &AnalysisRequest) -> Result<AnalysisResult, Misranked> {
    let rejected = |error| Ok(AnalysisResult::Rejected { error });
    let record = Record {
        setup: request.setup.clone().into(),
        moves: request.history.iter().copied().map(Into::into).collect(),
    };
    let replica = match Replica::from_record(&record) {
        Ok(replica) => replica,
        Err(error) => return rejected(error.into()),
    };
    let rules = replica.rules();
    let Some(viewer) = rules.player(request.viewer.0) else {
        return rejected(AnalysisError::NotAPlayer);
    };
    let Some(turn) = Turn::of(replica.game()) else {
        return rejected(AnalysisError::GameOver);
    };
    let ranking = rank(
        &turn,
        viewer,
        u64::from(request.nodes),
        &mut seeded(ANALYSIS_SEED),
    );
    let cells = Cells::of(rules);
    let moves = ranking
        .moves
        .iter()
        .map(|ranked| {
            let (_, after) = turn
                .moves()
                .iter()
                .find(|(vertex, _)| *vertex == ranked.vertex)
                .ok_or(Misranked)?;
            let vertex = rules.vertex(ranked.vertex).ok_or(Misranked)?;
            Ok(RankedMove {
                vertex: Vertex::from(vertex),
                score: ranked.value.into(),
                board: cells.snapshot(after.board()),
                next: match after.status() {
                    game::Status::ToMove { player, .. } => Next::ToMove {
                        player: (*player).into(),
                    },
                    game::Status::Over { end, .. } => Next::Over { end: (*end).into() },
                },
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(AnalysisResult::Ranked {
        mover: turn.player().into(),
        moves,
        depth: ranking.depth.get(),
        nodes: u32::try_from(ranking.nodes).unwrap_or(u32::MAX),
    })
}

/// Every move of the game that `request` describes, ranked and scored for its viewer, or why
/// there are none. A semantic failure (a rejected setup, an illegal history, a game that is over,
/// a viewer who is not a player) is a value of the result.
///
/// # Errors
///
/// If a value does not convert, or if the ranking reported a move off the board, which cannot
/// happen ([`Misranked`]).
#[wasm_bindgen(js_name = analyse)]
pub fn analyse_js(request: &Ts<AnalysisRequest>) -> Result<Ts<AnalysisResult>, JsError> {
    let result = analyse(&request.to_rust()?)
        .map_err(|Misranked| JsError::new("the analysis ranked a move that is not on the board"))?;
    Ok(result.into_ts()?)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use proptest::sample::Index;

    use super::analyse;
    use crate::Game;
    use crate::computer::tests::{legal, play, setups};
    use crate::interface::analysis::{AnalysisError, AnalysisRequest, AnalysisResult, Next, Score};
    use crate::interface::{
        End, Outcome, PlayResult, Player, RestartResult, Setup, Snapshot, Status, Vertex,
    };
    use crate::tests::any_setups;

    fn request(setup: &Setup, history: &[Vertex], viewer: u32, nodes: u32) -> AnalysisRequest {
        AnalysisRequest {
            setup: setup.clone(),
            history: history.to_vec(),
            viewer: Player(viewer),
            nodes,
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

    proptest! {
        /// In a game in which someone is to move, the analysis lists each of their legal moves
        /// once, with the board and the status the engine reports after it; a move that ends the
        /// game is scored won in one move for its winner's point of view and lost in one for the
        /// others'; and the same request gets the same answer.
        #[test]
        fn every_move_is_ranked_with_the_board_it_leads_to(
            setup in setups(),
            choices in proptest::collection::vec(any::<Index>(), 0..24),
            viewer: Index,
            nodes in 0u32..2000,
        ) {
            let (game, history) = play(&setup, choices);
            let viewer = u32::try_from(viewer.index(usize::try_from(setup.players).unwrap())).unwrap();
            let asked = request(&setup, &history, viewer, nodes);
            let answer = analyse(&asked).unwrap();
            prop_assert_eq!(&analyse(&asked).unwrap(), &answer);
            let view = game.view();
            let (Status::ToMove { player, legal }, AnalysisResult::Ranked { mover, moves, .. }) =
                (&view.status, &answer)
            else {
                prop_assert!(legal(&view).is_none(), "{answer:?} for {view:?}");
                prop_assert_eq!(answer, AnalysisResult::Rejected { error: AnalysisError::GameOver });
                return Ok(());
            };
            prop_assert_eq!(mover, player);
            let mut ranked: Vec<Vertex> = moves.iter().map(|m| m.vertex).collect();
            ranked.sort_unstable();
            prop_assert_eq!(&ranked, legal);
            for ranked in moves {
                let PlayResult::Played { report } = game.preview(ranked.vertex) else {
                    panic!("a legal move is rejected");
                };
                let after = &report.view;
                let board = Snapshot {
                    contents: after.cells.iter().map(|cell| cell.content).collect(),
                    players: after.players.clone(),
                };
                prop_assert_eq!(&ranked.board, &board);
                match (&after.status, ranked.next) {
                    (Status::ToMove { player, .. }, Next::ToMove { player: next }) => {
                        prop_assert_eq!(*player, next);
                    }
                    (Status::Over { end }, Next::Over { end: next }) => {
                        prop_assert_eq!(*end, next);
                        let expected = match winner(*end) {
                            Some(won) if won == Player(viewer) => Score::Won { moves: 1 },
                            Some(_) => Score::Lost { moves: 1 },
                            None => Score::Estimate { value: 0 },
                        };
                        prop_assert_eq!(ranked.score, expected);
                    }
                    (status, next) => {
                        return Err(TestCaseError::fail(format!("{next:?} for {status:?}")));
                    }
                }
            }
        }

        /// A finished game, a viewer who is not a player and a rejected setup are reported, and
        /// nothing is searched.
        #[test]
        fn what_cannot_be_analysed_is_reported(
            setup in setups(),
            choices in proptest::collection::vec(any::<Index>(), 1..8),
            beyond in 0u32..4,
            any_setup in any_setups(),
        ) {
            // Every game ends within the turn bound, so cycling the choices ends it.
            let (_, history) = play(&setup, choices.iter().copied().cycle());
            prop_assert_eq!(
                analyse(&request(&setup, &history, 0, 100)).unwrap(),
                AnalysisResult::Rejected { error: AnalysisError::GameOver }
            );
            prop_assert_eq!(
                analyse(&request(&setup, &[], setup.players + beyond, 100)).unwrap(),
                AnalysisResult::Rejected { error: AnalysisError::NotAPlayer }
            );
            let answer = analyse(&request(&any_setup, &[], 0, 0)).unwrap();
            match (Game::new().unwrap().restart(any_setup.clone()), answer) {
                (RestartResult::Started { .. }, AnalysisResult::Ranked { .. }) => {}
                (
                    RestartResult::Rejected { error },
                    AnalysisResult::Rejected { error: AnalysisError::Setup { error: reported } },
                ) => prop_assert_eq!(reported, error),
                (started, answer) => {
                    return Err(TestCaseError::fail(format!("{answer:?} for {started:?}")));
                }
            }
        }
    }
}
