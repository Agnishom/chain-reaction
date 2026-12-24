//! The study of a position, against a plain minimax over steps written from the definition of
//! `chain_reaction_ai::search::study`: every move of the root, and of any node expanded, has its
//! depth-`r` value; the tree is one minimax (a node's value is its best child's); lines are legal
//! and end at a leaf with the move's value; ties are grouped exactly; spreads bracket the value
//! with the extremes of the replies; the first move for the player to move is alpha-beta's; a
//! final ranking stays the same one step deeper; and a budget either lets a ranking complete,
//! with the same result, or stops it.

use std::num::NonZeroU32;

use chain_reaction_ai::agent::{Turn, seeded};
use chain_reaction_ai::budget::{Budget, Exhausted, Unclocked};
use chain_reaction_ai::evaluation::score;
use chain_reaction_ai::search::study::{
    ExpandError, Expansion, Ranking, Reach, Studied, Study, alpha_beta_in_steps,
};
use chain_reaction_ai::search::{Certainty, Ply, Value};
use chain_reaction_engine::game::Game;
use chain_reaction_engine::graph::{Cell, Graph, Grid};
use chain_reaction_engine::player::Player;
use proptest::prelude::*;
use proptest::sample::Index;

use crate::search::{on_two_by_three, small_setups};
use crate::support::{choices, position};

/// No budget to speak of.
const UNLIMITED: Budget = Budget::Nodes(u64::MAX);

/// The horizon of a position, as the definition states it: the steps left, the plies played in
/// the current step, and the plies of a round (the number of players).
#[derive(Clone, Copy, Debug)]
struct Horizon {
    left: u32,
    plies: u32,
    round: u32,
}

impl Horizon {
    /// The horizon of the root's moves in a study to `steps` steps of `game`.
    fn first(steps: u32, game: &Game<Grid>) -> Self {
        Self {
            left: steps,
            plies: 1,
            round: u32::try_from(game.setup().players().all().count()).unwrap(),
        }
    }

    /// The horizon of the children of a position with this horizon where `mover` is to move:
    /// none at a boundary with one step left.
    fn below(self, mover: Player, viewer: Player) -> Option<Self> {
        if mover == viewer || self.plies == self.round {
            (self.left > 1).then_some(Self {
                left: self.left - 1,
                plies: 1,
                ..self
            })
        } else {
            Some(Self {
                plies: self.plies + 1,
                ..self
            })
        }
    }
}

/// Whether `game` is decided for `viewer`: over, or the viewer is out.
fn decided(game: &Game<Grid>, viewer: Player) -> bool {
    Turn::of(game).is_none() || game.out().any(|p| p == viewer)
}

/// The horizon of the children of `game`, whose own horizon is `horizon`: none if it is decided
/// or lies on the horizon.
fn children_horizon(game: &Game<Grid>, viewer: Player, horizon: Horizon) -> Option<Horizon> {
    match Turn::of(game) {
        Some(turn) if !decided(game, viewer) => horizon.below(turn.player(), viewer),
        Some(_) | None => None,
    }
}

/// The depth-`r` value of `game` for `viewer`, whose horizon is `horizon`, `ply` moves from the
/// root: straight from the definition, with no pruning.
fn minimax(game: &Game<Grid>, viewer: Player, horizon: Horizon, ply: Ply) -> Value {
    let leaf = Value::of(score(game, viewer), ply);
    match (Turn::of(game), children_horizon(game, viewer, horizon)) {
        (Some(turn), Some(below)) => {
            let values = turn
                .moves()
                .iter()
                .map(|(_, after)| minimax(after, viewer, below, ply + 1));
            if turn.player() == viewer {
                values.max().unwrap()
            } else {
                values.min().unwrap()
            }
        }
        (Some(_) | None, _) => leaf,
    }
}

/// The values of the children of `game`, whose children have the horizon `below`, `ply` moves
/// from the root.
fn children_values(game: &Game<Grid>, viewer: Player, below: Horizon, ply: Ply) -> Vec<Value> {
    Turn::of(game)
        .unwrap()
        .moves()
        .iter()
        .map(|(_, after)| minimax(after, viewer, below, ply + 1))
        .collect()
}

/// A viewer picked among the players of `game`.
fn viewer_of(game: &Game<Grid>, at: Index) -> Player {
    let players: Vec<Player> = game.setup().players().all().collect();
    *at.get(&players)
}

/// A number of steps whose plain minimax stays quick: up to 2 with two players, 1 with more.
fn steps_for(game: &Game<Grid>, more: bool) -> NonZeroU32 {
    let two = game.setup().players().all().count() == 2;
    NonZeroU32::new(if two && more { 2 } else { 1 }).unwrap()
}

/// Checks a ranking of the node `node`, `ply` moves from the root, whose children have the
/// horizon `below`, against the definition: every legal move once, each with its value, best
/// first for the player to move in exact runs of equal value; each line legal, ending at a leaf
/// with the move's value; the first `spreads` moves, and the first move of each of the first
/// `spreads` runs, with the extremes of their replies as spread.
fn check_ranking(
    ranking: &Ranking<Cell>,
    node: &Game<Grid>,
    viewer: Player,
    below: Horizon,
    ply: Ply,
    spreads: usize,
) -> Result<(), TestCaseError> {
    let turn = Turn::of(node).unwrap();
    prop_assert_eq!(ranking.mover, turn.player());
    let mut ranked: Vec<Cell> = ranking.moves().map(|m| m.vertex).collect();
    ranked.sort_unstable();
    let mut legal: Vec<Cell> = node.legal_moves().collect();
    legal.sort_unstable();
    prop_assert_eq!(ranked, legal);

    let ties: Vec<_> = ranking.ties.iter().collect();
    for tie in &ties {
        prop_assert!(tie.moves.iter().all(|m| m.value == tie.value));
    }
    let strictly_ordered = ties.windows(2).all(|pair| {
        if turn.player() == viewer {
            pair[0].value > pair[1].value
        } else {
            pair[0].value < pair[1].value
        }
    });
    prop_assert!(strictly_ordered, "the runs are not strictly best first");

    // The first move of each run, with the run's place among them.
    let heads: Vec<(usize, &Studied<Cell>)> = ranking
        .ties
        .iter()
        .enumerate()
        .map(|(run, tie)| (run, tie.moves.head()))
        .collect();
    for (index, studied) in ranking.moves().enumerate() {
        let after = node.play(studied.vertex).unwrap().0;
        prop_assert_eq!(studied.value, minimax(&after, viewer, below, ply + 1));
        check_line(studied, &after, viewer, below, ply + 1)?;
        let leads = heads
            .iter()
            .any(|&(run, head)| run < spreads && std::ptr::eq(head, studied));
        prop_assert_eq!(studied.spread.is_some(), index < spreads || leads);
        if let Some(spread) = studied.spread {
            prop_assert!(spread.worst <= studied.value && studied.value <= spread.best);
            match children_horizon(&after, viewer, below) {
                None => {
                    prop_assert_eq!(spread.worst, studied.value);
                    prop_assert_eq!(spread.best, studied.value);
                }
                Some(next) => {
                    let replies = children_values(&after, viewer, next, ply + 1);
                    prop_assert_eq!(spread.worst, *replies.iter().min().unwrap());
                    prop_assert_eq!(spread.best, *replies.iter().max().unwrap());
                    if Turn::of(&after).unwrap().player() != viewer {
                        prop_assert_eq!(spread.worst, studied.value);
                    }
                }
            }
        }
    }
    Ok(())
}

/// Checks that the line of `studied`, played from `after` (the game after the move, whose
/// horizon is `horizon`, `ply` moves from the root), is legal, passes only through positions
/// within the horizon, and ends at a leaf whose value is the move's.
fn check_line(
    studied: &Studied<Cell>,
    after: &Game<Grid>,
    viewer: Player,
    horizon: Horizon,
    ply: Ply,
) -> Result<(), TestCaseError> {
    let (end, end_horizon, end_ply) = studied.line.iter().try_fold(
        (after.clone(), horizon, ply),
        |(game, horizon, ply), &vertex| {
            let Some(below) = children_horizon(&game, viewer, horizon) else {
                return Err(TestCaseError::fail("the line goes past a leaf"));
            };
            let next = game
                .play(vertex)
                .map_err(|e| TestCaseError::fail(format!("an illegal move in the line: {e:?}")))?
                .0;
            Ok((next, below, ply + 1))
        },
    )?;
    prop_assert!(
        children_horizon(&end, viewer, end_horizon).is_none(),
        "the line stops before a leaf"
    );
    prop_assert_eq!(Value::of(score(&end, viewer), end_ply), studied.value);
    Ok(())
}

proptest! {
    /// For any viewer, the ranking of the root to 1 or 2 steps values every legal move with its
    /// depth-`r` value, in exact runs best first for the player to move, with legal lines ending
    /// at a leaf of the move's value and the spreads of the first moves; it is the same when the
    /// study is made again with the same seed; and under any node budget it is either the same or
    /// stopped.
    #[test]
    fn a_ranking_values_every_move_in_steps(
        setup in small_setups(),
        choices in choices(),
        at: Index,
        viewer: Index,
        more: bool,
        spreads in 0usize..4,
        nodes in 0u64..400,
        seed: u64,
    ) {
        let game = position(setup, &choices, at);
        let turn = Turn::of(&game).unwrap();
        let viewer = viewer_of(&game, viewer);
        let steps = steps_for(&game, more);
        let study = Study::new(&turn, viewer, &mut seeded(seed));
        let ranking = study.rank(steps, &UNLIMITED, spreads).unwrap();
        check_ranking(&ranking, &game, viewer, Horizon::first(steps.get(), &game), 0, spreads)?;
        let again = Study::new(&turn, viewer, &mut seeded(seed)).rank(steps, &UNLIMITED, spreads);
        prop_assert_eq!(again.as_ref(), Ok(&ranking));
        match study.rank(steps, &Budget::<Unclocked>::Nodes(nodes), spreads) {
            Ok(budgeted) => {
                prop_assert!(budgeted.nodes <= nodes);
                prop_assert_eq!(&budgeted.ties, &ranking.ties);
            }
            Err(Exhausted) => prop_assert!(ranking.nodes > nodes),
        }
    }

    /// Any node reached from the root by legal moves expands consistently with the tree: within
    /// the horizon, each of its moves has its depth-`r` value, its value in its parent's ranking
    /// is the best of them for the player to move, its line goes on with the first of them, and
    /// its spread is their extremes; on the horizon or below, it is studied afresh one step deep.
    /// Its reach is known without searching. The root expands as it ranks; a decided node and an
    /// illegal path are refused.
    #[test]
    fn an_expansion_is_consistent_with_the_tree(
        setup in small_setups(),
        choices in choices(),
        at: Index,
        viewer: Index,
        more: bool,
        path in proptest::collection::vec(any::<Index>(), 0..4),
        seed: u64,
    ) {
        let game = position(setup, &choices, at);
        let turn = Turn::of(&game).unwrap();
        let viewer = viewer_of(&game, viewer);
        let steps = steps_for(&game, more);
        let study = Study::new(&turn, viewer, &mut seeded(seed));
        let first = Horizon::first(steps.get(), &game);
        // A path of legal moves, with the node it reaches and the horizon of its children.
        let (path, node, horizon) = path.iter().fold(
            (Vec::new(), game.clone(), Some(first)),
            |(mut path, node, horizon), choice| {
                let legal: Vec<Cell> = node.legal_moves().collect();
                if legal.is_empty() {
                    return (path, node, horizon);
                }
                let vertex = *choice.get(&legal);
                let after = node.play(vertex).unwrap().0;
                let below = horizon.and_then(|h| match Turn::of(&after) {
                    Some(t) => h.below(t.player(), viewer),
                    None => None,
                });
                path.push(vertex);
                (path, after, below)
            },
        );
        if path.is_empty() {
            let rank = study.rank(steps, &UNLIMITED, 2).unwrap();
            let expanded = study.expand(&path, steps, &UNLIMITED, 2).unwrap();
            prop_assert_eq!(expanded, Expansion { ranking: rank, reach: Reach::Within });
            return Ok(());
        }
        let ply = Ply::try_from(path.len()).unwrap();
        let expanded = study.expand(&path, steps, &UNLIMITED, 2);
        if decided(&node, viewer) {
            prop_assert_eq!(expanded, Err(ExpandError::Decided));
            prop_assert_eq!(study.reach(&path, steps), Err(ExpandError::Decided));
            return Ok(());
        }
        let expanded = expanded.unwrap();
        // The reach is known without searching, and a node within stays within deeper.
        prop_assert_eq!(study.reach(&path, steps), Ok(expanded.reach));
        if expanded.reach == Reach::Within {
            prop_assert_eq!(study.reach(&path, steps.saturating_add(1)), Ok(Reach::Within));
        }
        let below = horizon.unwrap_or(Horizon { left: 1, plies: 1, ..first });
        prop_assert_eq!(expanded.reach, if horizon.is_some() { Reach::Within } else { Reach::Beyond });
        check_ranking(&expanded.ranking, &node, viewer, below, ply, 2)?;
        let (last, before) = path.split_last().unwrap();
        let parent = study.expand(before, steps, &UNLIMITED, usize::MAX).unwrap();
        if expanded.reach == Reach::Within && parent.reach == Reach::Within {
            let entry = parent.ranking.moves().find(|m| m.vertex == *last).unwrap();
            let best = expanded.ranking.ties.head();
            prop_assert_eq!(entry.value, best.value);
            prop_assert_eq!(entry.line.first(), Some(&best.moves.head().vertex));
            let values: Vec<Value> = expanded.ranking.moves().map(|m| m.value).collect();
            let spread = entry.spread.unwrap();
            prop_assert_eq!(spread.worst, *values.iter().min().unwrap());
            prop_assert_eq!(spread.best, *values.iter().max().unwrap());
        }
        // A move that is not legal at the node, appended to the path, is refused as such.
        let legal: Vec<Cell> = node.legal_moves().collect();
        if let Some(illegal) = game.setup().graph().vertices().find(|v| !legal.contains(v)) {
            let wrong = [path.as_slice(), &[illegal]].concat();
            prop_assert_eq!(
                study.expand(&wrong, steps, &UNLIMITED, 0),
                Err(ExpandError::Illegal { index: path.len() })
            );
            prop_assert_eq!(
                study.reach(&wrong, steps),
                Err(ExpandError::Illegal { index: path.len() })
            );
        }
    }

    /// For the player to move, the first move of a ranking to `r` steps is the move plain
    /// alpha-beta to `r` steps chooses with the same seed, with the root's value: both take the
    /// first move in the search order with the greatest value.
    #[test]
    fn the_first_move_for_the_mover_is_alpha_betas(
        setup in small_setups(),
        choices in choices(),
        at: Index,
        more: bool,
        seed: u64,
    ) {
        let game = position(setup, &choices, at);
        let turn = Turn::of(&game).unwrap();
        let steps = steps_for(&game, more);
        let ranking = Study::new(&turn, turn.player(), &mut seeded(seed))
            .rank(steps, &UNLIMITED, 0)
            .unwrap();
        let best = ranking.ties.head().moves.head();
        prop_assert_eq!((best.vertex, best.value), alpha_beta_in_steps(&turn, steps, &mut seeded(seed)));
    }

    /// A final ranking, in which no line reached the horizon, is the same one step deeper.
    #[test]
    fn a_final_ranking_stays_the_same_deeper(
        setup in small_setups(),
        choices in choices(),
        at: Index,
        viewer: Index,
        seed: u64,
    ) {
        let game = position(setup, &choices, at);
        let turn = Turn::of(&game).unwrap();
        let viewer = viewer_of(&game, viewer);
        let study = Study::new(&turn, viewer, &mut seeded(seed));
        let one = study.rank(NonZeroU32::MIN, &UNLIMITED, 2).unwrap();
        if one.is_final() {
            let two = study.rank(NonZeroU32::new(2).unwrap(), &UNLIMITED, 2).unwrap();
            prop_assert_eq!(two.certainty, Certainty::Exact);
            prop_assert_eq!(two.ties, one.ties);
        }
    }
}

/// On the 2×3 grid, the position where only the middle of the bottom row wins at once, for the
/// first player, who is to move. Studied for the mover, it comes first, won in one move, alone in
/// its run; studied for the other player, it comes first too, as the move the paranoid search
/// expects of the mover, lost in one move.
#[test]
fn the_win_in_one_is_first_for_either_viewer() {
    let (grid, game) = on_two_by_three(&[(1, 2), (1, 1), (1, 2), (1, 0), (0, 1), (0, 0)]);
    let turn = Turn::of(&game).unwrap();
    let mover = turn.player();
    let other = game.setup().players().all().find(|&p| p != mover).unwrap();
    let win = grid.cell(1, 1).unwrap();
    for steps in [1, 2] {
        let steps = NonZeroU32::new(steps).unwrap();
        let mine = Study::new(&turn, mover, &mut seeded(0))
            .rank(steps, &UNLIMITED, 1)
            .unwrap();
        let first = mine.ties.head();
        assert_eq!(first.value, Value::Won { ply: 1 });
        assert_eq!(first.moves.head().vertex, win);
        assert_eq!(first.moves.tail().len(), 0);
        assert_eq!(first.moves.head().line.len(), 0);
        let theirs = Study::new(&turn, other, &mut seeded(0))
            .rank(steps, &UNLIMITED, 1)
            .unwrap();
        assert_eq!(theirs.ties.head().value, Value::Lost { ply: 1 });
        assert_eq!(theirs.ties.head().moves.head().vertex, win);
    }
}
