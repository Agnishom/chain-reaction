//! A guest is not fooled. A tampered state (a rewritten move, another setup, an illegal move
//! appended, a shortened history, seats that do not fit, a seat opened or moved after the start)
//! is rejected, and the guest keeps its game: the honest state that follows is still accepted,
//! with the moves the guest had not seen. Before the start, the seats may change freely.

use chain_reaction_protocol::grid::{LIMITS, Rules, Setup, Vertex};
use chain_reaction_protocol::guest::{Guest, Problem, SeatsError, Update};
use chain_reaction_protocol::message::{SeatView, ToGuest};
use chain_reaction_protocol::record::{Divergence, Record, RecordError, Replica};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;

use crate::support::{any_setups, choices, illegal, random_game, rules, setups, vertex_count};

/// An honest game, the number of its moves a guest has seen, and the seats as the guest sees
/// them.
#[derive(Clone, Debug)]
struct Scenario {
    record: Record,
    seen: usize,
    seats: Vec<SeatView>,
}

impl Scenario {
    /// The state after the first `moves` moves.
    fn state(&self, moves: usize) -> ToGuest {
        ToGuest::State {
            seats: self.seats.clone(),
            record: Record {
                setup: self.record.setup.clone(),
                moves: self.record.moves[..moves].to_vec(),
            },
        }
    }

    /// A state with these moves.
    fn with_moves(&self, moves: Vec<Vertex>) -> ToGuest {
        ToGuest::State {
            seats: self.seats.clone(),
            record: Record {
                setup: self.record.setup.clone(),
                moves,
            },
        }
    }

    /// The guest after the state it has seen.
    fn guest(&self) -> Guest {
        Guest::new().receive(self.state(self.seen)).unwrap().0
    }

    /// The guest still accepts the honest state of the whole game, with the moves it had not
    /// seen.
    fn still_accepts(&self, guest: &Guest) -> Result<(), TestCaseError> {
        let (after, update) = guest
            .receive(self.state(self.record.moves.len()))
            .map_err(|problem| TestCaseError::fail(format!("{problem:?}")))?;
        prop_assert_eq!(
            update,
            Update::State {
                new_moves: self.record.moves[self.seen..].to_vec()
            }
        );
        prop_assert_eq!(
            after.table().unwrap().replica().record(),
            self.record.clone()
        );
        Ok(())
    }
}

/// Seats with exactly one of the guest's, the others at the host or other guests'.
fn seats(players: usize) -> impl Strategy<Value = Vec<SeatView>> {
    let other = prop_oneof![
        Just(SeatView::Host),
        any::<bool>().prop_map(|connected| SeatView::Guest { connected }),
    ];
    (vec(other, players - 1), any::<Index>()).prop_map(|(mut seats, you)| {
        seats.insert(you.index(seats.len() + 1), SeatView::You);
        seats
    })
}

fn scenarios() -> impl Strategy<Value = Scenario> {
    (rules(), choices(), any::<Index>()).prop_flat_map(|(rules, choices, seen)| {
        let players = rules.player_count();
        let record = random_game(rules, &choices).record();
        let seen = seen.index(record.moves.len() + 1);
        seats(players).prop_map(move |seats| Scenario {
            record: record.clone(),
            seen,
            seats,
        })
    })
}

proptest! {
    /// Rewriting a move the guest has seen.
    #[test]
    fn a_rewritten_move_is_rejected(scenario in scenarios(), at in any::<Index>(), to in any::<Index>()) {
        prop_assume!(scenario.seen > 0);
        let guest = scenario.guest();
        let index = at.index(scenario.seen);
        let mut moves = scenario.record.moves.clone();
        let others: Vec<Vertex> = (0..vertex_count(&rules_of(&scenario)) + 2)
            .map(Vertex)
            .filter(|&v| v != moves[index])
            .collect();
        moves[index] = others[to.index(others.len())];
        let index = u32::try_from(index).unwrap();
        prop_assert_eq!(
            guest.receive(scenario.with_moves(moves)),
            Err(Problem::Divergence(Divergence::Rewritten { index }))
        );
        scenario.still_accepts(&guest)?;
    }

    /// Another setup, within the limits or not, of any board and end rule, with the same moves:
    /// a whole other setup, or the same with only another board, or only another end rule.
    #[test]
    fn another_setup_is_rejected(
        scenario in scenarios(),
        other in prop_oneof![any_setups(), setups()],
        change in 0usize..3,
    ) {
        let honest = scenario.record.setup.clone();
        let setup = match change {
            0 => other,
            1 => Setup { board: other.board, ..honest },
            _ => Setup { end_rule: other.end_rule, ..honest },
        };
        prop_assume!(setup != scenario.record.setup);
        let guest = scenario.guest();
        let tampered = ToGuest::State {
            seats: scenario.seats.clone(),
            record: Record { setup, moves: scenario.record.moves.clone() },
        };
        prop_assert_eq!(guest.receive(tampered), Err(Problem::Divergence(Divergence::OtherSetup)));
        scenario.still_accepts(&guest)?;
    }

    /// Appending, after some honest moves the guest has not seen, a move that is not allowed.
    #[test]
    fn an_illegal_move_is_rejected(scenario in scenarios(), upto in any::<Index>(), pick in any::<Index>()) {
        let guest = scenario.guest();
        let at = scenario.seen + upto.index(scenario.record.moves.len() - scenario.seen + 1);
        let before = prefix(&scenario, at);
        let illegal = illegal(&before);
        let mut moves = scenario.record.moves[..at].to_vec();
        moves.push(illegal[pick.index(illegal.len())]);
        let result = guest.receive(scenario.with_moves(moves));
        let index = u32::try_from(at).unwrap();
        prop_assert!(
            matches!(result, Err(Problem::Divergence(Divergence::Illegal { index: i, .. })) if i == index),
            "{:?}", result
        );
        scenario.still_accepts(&guest)?;
    }

    /// Dropping moves the guest has seen.
    #[test]
    fn a_shorter_history_is_rejected(scenario in scenarios(), keep in any::<Index>()) {
        prop_assume!(scenario.seen > 0);
        let guest = scenario.guest();
        let moves = scenario.record.moves[..keep.index(scenario.seen)].to_vec();
        prop_assert_eq!(
            guest.receive(scenario.with_moves(moves)),
            Err(Problem::Divergence(Divergence::Shorter))
        );
        scenario.still_accepts(&guest)?;
    }

    /// A first state whose record is not a game: a move that is not allowed, or a setup outside
    /// the limits.
    #[test]
    fn a_first_state_that_is_not_a_game_is_rejected(
        scenario in scenarios(),
        at in any::<Index>(),
        pick in any::<Index>(),
        rows in prop_oneof![Just(LIMITS.rows.min - 1), Just(LIMITS.rows.max + 1)],
    ) {
        let at = at.index(scenario.record.moves.len() + 1);
        let illegal = illegal(&prefix(&scenario, at));
        let mut moves = scenario.record.moves[..at].to_vec();
        moves.push(illegal[pick.index(illegal.len())]);
        let index = u32::try_from(at).unwrap();
        let result = Guest::new().receive(scenario.with_moves(moves));
        prop_assert!(
            matches!(result, Err(Problem::Record(RecordError::Illegal { index: i, .. })) if i == index),
            "{:?}", result
        );
        let outside = ToGuest::State {
            seats: scenario.seats.clone(),
            record: Record { setup: Setup { rows, ..scenario.record.setup.clone() }, moves: Vec::new() },
        };
        prop_assert!(matches!(Guest::new().receive(outside), Err(Problem::Record(RecordError::Setup(_)))));
        let scenario = Scenario { seen: 0, ..scenario };
        scenario.still_accepts(&Guest::new())?;
    }

    /// Seats that are not one per player, or not exactly one of them the guest's, whether in the
    /// first state or a later one.
    #[test]
    fn seats_that_do_not_fit_are_rejected(
        scenario in scenarios(),
        first in any::<bool>(),
        tamper in 0usize..4,
        at in any::<Index>(),
    ) {
        let guest = if first { Guest::new() } else { scenario.guest() };
        let mut seats = scenario.seats.clone();
        let you = seats.iter().position(|&seat| seat == SeatView::You).unwrap();
        let (seats, expected) = match tamper {
            0 => {
                seats.push(SeatView::Host);
                let count = seats.len();
                (seats, SeatsError::Count { players: count - 1, seats: count })
            }
            1 => {
                seats.remove(at.index(seats.len()));
                let count = seats.len();
                (seats, SeatsError::Count { players: count + 1, seats: count })
            }
            2 => {
                seats[you] = SeatView::Host;
                (seats, SeatsError::NoneYours)
            }
            _ => {
                let other = (you + 1 + at.index(seats.len() - 1)) % seats.len();
                seats[other] = SeatView::You;
                (seats, SeatsError::SeveralYours)
            }
        };
        let tampered = ToGuest::State { seats, record: scenario.record.clone() };
        prop_assert_eq!(guest.receive(tampered), Err(Problem::Seats(expected)));
        let scenario = if first { Scenario { seen: 0, ..scenario } } else { scenario };
        scenario.still_accepts(&guest)?;
    }

    /// After the start, a seat opened again (or, once a move was made, open at all), or the
    /// guest's seat moved to another player.
    #[test]
    fn a_seat_opened_or_moved_after_the_start_is_rejected(
        scenario in scenarios(),
        first in any::<bool>(),
        moved in any::<bool>(),
        at in any::<Index>(),
    ) {
        let guest = if first { Guest::new() } else { scenario.guest() };
        let mut seats = scenario.seats.clone();
        let you = seats.iter().position(|&seat| seat == SeatView::You).unwrap();
        let other = (you + 1 + at.index(seats.len() - 1)) % seats.len();
        let moves = scenario.record.moves.is_empty();
        let expected = if moved {
            seats.swap(you, other);
            SeatsError::Moved {
                was: u32::try_from(you).unwrap(),
                now: u32::try_from(other).unwrap(),
            }
        } else {
            seats[other] = SeatView::Open;
            if moves { SeatsError::Reopened } else { SeatsError::OpenWithMoves }
        };
        let tampered = ToGuest::State { seats, record: scenario.record.clone() };
        let result = guest.receive(tampered);
        // A first state has nothing to move from or open again.
        if first && matches!(expected, SeatsError::Moved { .. } | SeatsError::Reopened) {
            prop_assert!(result.is_ok(), "{:?}", result);
        } else {
            prop_assert_eq!(result, Err(Problem::Seats(expected)));
        }
        if !first {
            scenario.still_accepts(&guest)?;
        }
    }

    /// Before the start, a guest takes whatever seat the host gives it, and seats open again: a
    /// guest who left the lobby and came back may get another seat.
    #[test]
    fn seats_change_freely_before_the_start(
        scenario in scenarios(),
        at in any::<Index>(),
        open in any::<Index>(),
    ) {
        let lobby = |seats: Vec<SeatView>| ToGuest::State {
            seats,
            record: Record { setup: scenario.record.setup.clone(), moves: Vec::new() },
        };
        let mut seats = scenario.seats.clone();
        let you = seats.iter().position(|&seat| seat == SeatView::You).unwrap();
        let other = (you + 1 + at.index(seats.len() - 1)) % seats.len();
        seats[other] = SeatView::Open;
        let (guest, _) = Guest::new().receive(lobby(seats.clone())).unwrap();
        seats.swap(you, other);
        let others: Vec<usize> = (0..seats.len()).filter(|&seat| seat != other).collect();
        seats[others[open.index(others.len())]] = SeatView::Open;
        let (guest, _) = guest.receive(lobby(seats)).unwrap();
        prop_assert_eq!(usize::from(guest.table().unwrap().you().index()), other);
    }
}

/// The rules of a scenario's game.
fn rules_of(scenario: &Scenario) -> Rules {
    Rules::new(scenario.record.setup.clone()).unwrap()
}

/// The scenario's game after its first `moves` moves.
fn prefix(scenario: &Scenario, moves: usize) -> Replica {
    Replica::from_record(&Record {
        setup: scenario.record.setup.clone(),
        moves: scenario.record.moves[..moves].to_vec(),
    })
    .unwrap()
}
