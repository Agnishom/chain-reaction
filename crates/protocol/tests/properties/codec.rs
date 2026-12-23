//! The codec: every message round-trips, a message must take all of its bytes, decoding arbitrary
//! bytes never panics, and the largest message fits in a frame.

use std::fmt::Debug;

use chain_reaction_protocol::grid::{Board, EndRule, Hole, LIMITS, Setup, Vertex};
use chain_reaction_protocol::message::{
    CodecError, Hello, MAX_FRAME, Rejection, SeatView, ToGuest, ToHost, VERSION, decode, encode,
};
use chain_reaction_protocol::record::{IllegalMove, Record};
use proptest::collection::vec;
use proptest::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::support::{any_setups, longest};

fn vertices() -> impl Strategy<Value = Vertex> {
    any::<u32>().prop_map(Vertex)
}

fn records() -> impl Strategy<Value = Record> {
    let setups = prop_oneof![
        any_setups(),
        (any::<u32>(), any::<u32>(), any::<u32>()).prop_map(|(rows, cols, players)| Setup {
            rows,
            cols,
            players,
            board: Board::Classic,
            end_rule: EndRule::Elimination,
        }),
    ];
    (setups, vec(vertices(), 0..64)).prop_map(|(setup, moves)| Record { setup, moves })
}

fn seat_views() -> impl Strategy<Value = SeatView> {
    prop_oneof![
        Just(SeatView::Host),
        Just(SeatView::You),
        any::<bool>().prop_map(|connected| SeatView::Guest { connected }),
        Just(SeatView::Open),
    ]
}

fn rejections() -> impl Strategy<Value = Rejection> {
    let illegal = prop_oneof![
        Just(IllegalMove::GameOver),
        Just(IllegalMove::NotAVertex),
        any::<u32>().prop_map(|owner| IllegalMove::OccupiedByOther { owner }),
    ];
    prop_oneof![
        Just(Rejection::NotStarted),
        Just(Rejection::NotYourTurn),
        Just(Rejection::Stale),
        illegal.prop_map(Rejection::Illegal),
    ]
}

fn to_host() -> impl Strategy<Value = ToHost> {
    prop_oneof![
        Just(ToHost::Join),
        (any::<u32>(), vertices()).prop_map(|(ply, vertex)| ToHost::Move { ply, vertex }),
    ]
}

fn to_guest() -> impl Strategy<Value = ToGuest> {
    prop_oneof![
        (vec(seat_views(), 0..8), records())
            .prop_map(|(seats, record)| ToGuest::State { seats, record }),
        Just(ToGuest::Full),
        (any::<u32>(), vertices(), rejections()).prop_map(|(ply, vertex, reason)| {
            ToGuest::Rejected {
                ply,
                vertex,
                reason,
            }
        }),
    ]
}

/// A message decodes from its encoding, and not from its encoding with a byte appended.
fn round_trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(
    message: &T,
    extra: u8,
) -> Result<(), TestCaseError> {
    let bytes = encode(message).unwrap();
    prop_assert_eq!(&decode::<T>(&bytes).unwrap(), message);
    let longer: Vec<u8> = bytes.iter().copied().chain([extra]).collect();
    prop_assert_eq!(decode::<T>(&longer), Err(CodecError::Malformed));
    Ok(())
}

proptest! {
    #[test]
    fn messages_round_trip(
        hello in any::<u32>(),
        to_host in to_host(),
        to_guest in to_guest(),
        extra in any::<u8>(),
    ) {
        round_trip(&Hello { version: hello }, extra)?;
        round_trip(&to_host, extra)?;
        round_trip(&to_guest, extra)?;
    }

    /// Decoding is total: it returns a message or an error, whatever the bytes.
    #[test]
    fn decoding_arbitrary_bytes_never_panics(bytes in vec(any::<u8>(), 0..256)) {
        let _ = decode::<Hello>(&bytes);
        let _ = decode::<ToHost>(&bytes);
        let _ = decode::<ToGuest>(&bytes);
    }
}

/// Peers of every version must read each other's [`Hello`], so its encoding is fixed: the
/// version as a variable-length integer.
#[test]
fn the_encoding_of_hello_is_fixed() {
    assert_eq!(encode(&Hello { version: 1 }).unwrap(), [1]);
    assert_eq!(
        encode(&Hello { version: VERSION }).unwrap(),
        [u8::try_from(VERSION).unwrap()]
    );
    assert_eq!(encode(&Hello { version: 300 }).unwrap(), [0xac, 0x02]);
}

/// The largest state fits in a frame, and frames larger than [`MAX_FRAME`] are refused. The state
/// bounds every real one: the most players, a hole at every cell of the largest grid, the largest
/// horizon, and the longest history a game can have on a board of that size, at the largest
/// vertex. The longest game has `2m − n + 1` moves; a hole of degree `d` takes `2d − 1` from it,
/// so the longest is on a full board.
#[test]
fn the_largest_state_fits_in_a_frame() {
    let (rows, cols) = (LIMITS.rows.max, LIMITS.cols.max);
    let vertices = rows * cols;
    let history = longest(rows, cols, &Board::Classic).max(longest(rows, cols, &Board::Hexagon));
    let state = ToGuest::State {
        seats: vec![
            SeatView::Guest { connected: true };
            usize::try_from(LIMITS.players.max).unwrap()
        ],
        record: Record {
            setup: Setup {
                rows,
                cols,
                players: LIMITS.players.max,
                board: Board::Holes((0..vertices).map(Hole).collect()),
                end_rule: EndRule::FixedHorizon { moves: u32::MAX },
            },
            moves: vec![Vertex(vertices - 1); usize::try_from(history).unwrap()],
        },
    };
    let bytes = encode(&state).unwrap();
    assert!(bytes.len() <= MAX_FRAME);
    assert_eq!(
        decode::<ToGuest>(&vec![0; MAX_FRAME + 1]),
        Err(CodecError::TooLarge)
    );
}
