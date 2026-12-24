//! Strategies of `proptest` for the interface's values, for the tests of the two WebAssembly
//! modules; with the `arbitrary` feature, which only their dev-dependencies turn on.

use chain_reaction_protocol::random;
use proptest::prelude::*;

use crate::{Board, EndRule, Hole, Setup};

/// Every end rule, with horizons from 0 to past the longest game on the largest board.
pub fn end_rules() -> impl Strategy<Value = EndRule> {
    prop_oneof![
        Just(EndRule::Elimination),
        Just(EndRule::MostChips),
        Just(EndRule::OneOwner),
        Just(EndRule::Misere),
        prop_oneof![0u32..=24, 0u32..=700].prop_map(|moves| EndRule::FixedHorizon { moves }),
    ]
}

/// Any setup, within the limits or not: any board (classic, hexagonal, a random board, or
/// holes anywhere, in order or not), any number of players, and any end rule and horizon.
pub fn any_setups() -> impl Strategy<Value = Setup> {
    let holes = (proptest::collection::vec(0u32..64, 0..8), any::<bool>()).prop_map(
        |(mut cells, sorted)| {
            if sorted {
                cells.sort_unstable();
            }
            Board::Holes {
                cells: cells.into_iter().map(Hole).collect(),
            }
        },
    );
    let size = (0u32..16, 0u32..16);
    (size, prop_oneof![0u32..9, 2u32..=4], end_rules()).prop_flat_map(
        move |((rows, cols), players, end_rule)| {
            let board = prop_oneof![
                Just(Board::Classic),
                Just(Board::Hexagon),
                any::<u32>().prop_map(move |seed| random::random_board(rows, cols, seed)
                    .map_or(Board::Classic, Board::from)),
                holes.clone(),
            ];
            board.prop_map(move |board| Setup {
                rows,
                cols,
                players,
                board,
                end_rule,
            })
        },
    )
}
