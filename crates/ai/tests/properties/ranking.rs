//! The ranking of every move: one entry per legal move, each valued for the viewer as plain
//! minimax values the game after it, in the order the player to move prefers; for the player to
//! move, its first move is alpha-beta's; a final ranking stays the same one depth deeper; and the
//! ranking is a function of the seed and the budget, within the budget, and deepens as the budget
//! grows.

use std::num::NonZeroU32;

use chain_reaction_ai::agent::{Turn, seeded};
use chain_reaction_ai::search::ranking::{Ranking, rank};
use chain_reaction_ai::search::{Certainty, Value, alpha_beta};
use chain_reaction_engine::graph::Cell;
use chain_reaction_engine::player::Player;
use proptest::prelude::*;
use proptest::sample::Index;

use crate::search::{minimax, on_two_by_three, small_setups};
use crate::support::{choices, position};

/// Whether a ranking would be the same one depth deeper: every line ended, or every value is a
/// win or a loss.
fn is_final(ranking: &Ranking<Cell>) -> bool {
    ranking.certainty == Certainty::Exact || ranking.moves.iter().all(|m| m.value.is_decisive())
}

proptest! {
    /// For any viewer, a ranking lists every legal move once, each with the depth-`(d − 1)`
    /// minimax value for the viewer of the game after it, `d` being the depth reached, plies
    /// counted from the position ranked; best first for the player to move (the greatest value
    /// if it is the viewer, the least otherwise); within its budget; and the same for the same
    /// seed and budget. A final ranking has the same values one depth deeper.
    #[test]
    fn a_ranking_values_every_move_for_the_viewer(
        setup in small_setups(),
        choices in choices(),
        at: Index,
        viewer: Index,
        nodes in prop_oneof![0u64..50, 0u64..3000],
        seed: u64,
    ) {
        let game = position(setup, &choices, at);
        let turn = Turn::of(&game).unwrap();
        let players: Vec<Player> = game.setup().players().all().collect();
        let viewer = *viewer.get(&players);
        let ranking = rank(&turn, viewer, nodes, &mut seeded(seed));
        prop_assert!(ranking.nodes <= nodes);
        prop_assert_eq!(&rank(&turn, viewer, nodes, &mut seeded(seed)), &ranking);

        let mut ranked: Vec<Cell> = ranking.moves.iter().map(|m| m.vertex).collect();
        ranked.sort_unstable();
        let mut legal: Vec<Cell> = game.legal_moves().collect();
        legal.sort_unstable();
        prop_assert_eq!(ranked, legal);

        let below = ranking.depth.get() - 1;
        for ranked in ranking.moves.iter() {
            let after = game.play(ranked.vertex).unwrap().0;
            prop_assert_eq!(ranked.value, minimax(&after, viewer, below, 1));
            if is_final(&ranking) {
                prop_assert_eq!(ranked.value, minimax(&after, viewer, below + 1, 1));
            }
        }
        let values: Vec<Value> = ranking.moves.iter().map(|m| m.value).collect();
        let ordered = values.windows(2).all(|pair| {
            if turn.player() == viewer { pair[0] >= pair[1] } else { pair[0] <= pair[1] }
        });
        prop_assert!(ordered, "{values:?} are not best first for {:?}", turn.player());
    }

    /// For the player to move, the first move of a ranking to depth `d` is the move alpha-beta
    /// chooses at depth `d` with the same seed, with the root's value: both take the first move in
    /// the search order with the greatest value.
    #[test]
    fn the_first_move_for_the_mover_is_alpha_betas(
        setup in small_setups(),
        choices in choices(),
        at: Index,
        nodes in 0u64..3000,
        seed: u64,
    ) {
        let game = position(setup, &choices, at);
        let turn = Turn::of(&game).unwrap();
        let ranking = rank(&turn, turn.player(), nodes, &mut seeded(seed));
        let chosen = alpha_beta(&turn, ranking.depth, &mut seeded(seed));
        prop_assert_eq!(ranking.moves.head().vertex, chosen.best);
        prop_assert_eq!(ranking.moves.head().value, chosen.value);
    }

    /// A greater budget reaches at least the same depth: each depth costs the same whatever the
    /// budget, and the deepening stops only at a final ranking or a depth that does not fit.
    #[test]
    fn a_greater_budget_reaches_no_shallower(
        setup in small_setups(),
        choices in choices(),
        at: Index,
        viewer: Index,
        nodes in 0u64..2000,
        more in 0u64..2000,
        seed: u64,
    ) {
        let game = position(setup, &choices, at);
        let turn = Turn::of(&game).unwrap();
        let players: Vec<Player> = game.setup().players().all().collect();
        let viewer = *viewer.get(&players);
        let less = rank(&turn, viewer, nodes, &mut seeded(seed));
        let greater = rank(&turn, viewer, nodes + more, &mut seeded(seed));
        prop_assert!(greater.depth >= less.depth);
        if is_final(&less) {
            prop_assert_eq!(greater.depth, less.depth);
            prop_assert_eq!(greater.moves, less.moves);
        }
    }
}

/// On the 2×3 grid, the position where only the middle of the bottom row wins at once, for the
/// first player, who is to move. Ranked for the mover, it comes first, won in one move; ranked for
/// the other player, it comes first too, as the move the paranoid search expects of the mover,
/// lost in one move.
#[test]
fn the_win_in_one_is_first_for_either_viewer() {
    let (grid, game) = on_two_by_three(&[(1, 2), (1, 1), (1, 2), (1, 0), (0, 1), (0, 0)]);
    let turn = Turn::of(&game).unwrap();
    let mover = turn.player();
    let other = game.setup().players().all().find(|&p| p != mover).unwrap();
    let win = grid.cell(1, 1).unwrap();
    for nodes in [0, 1000] {
        let mine = rank(&turn, mover, nodes, &mut seeded(0));
        assert_eq!(mine.moves.head().vertex, win);
        assert_eq!(mine.moves.head().value, Value::Won { ply: 1 });
        let theirs = rank(&turn, other, nodes, &mut seeded(0));
        assert_eq!(theirs.moves.head().vertex, win);
        assert_eq!(theirs.moves.head().value, Value::Lost { ply: 1 });
    }
    assert!(rank(&turn, mover, 1000, &mut seeded(0)).depth > NonZeroU32::MIN);
}
