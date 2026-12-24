//! Random boards: a square grid with holes, generated from a seed (`docs/design/boards.md`).
//!
//! [`random_board`] is a pure function of the size and the seed: the randomness is a seeded
//! generator (`ChaCha8`, the one generator of the project), and the seed comes from the caller (the
//! UI draws it), so the engine has no hidden randomness. Messages carry the board itself, not the
//! seed, so a game never depends on the version of the generator.
//!
//! **Definitions.** The *half-turn* about the centre of a `rows × cols` grid maps the cell at
//! `(r, c)` to the cell at `(rows − 1 − r, cols − 1 − c)`. Its *orbits* ([`orbits`]) are the pairs
//! of a cell and its image, and, on a grid with an odd number of rows and of columns, the centre
//! cell alone. A set of holes is *symmetric* when it is a union of orbits, and *fair* ([`fair`])
//! when the board left is connected and each of its cells has at least [`MIN_DEGREE`]
//! neighbours (a cell with one neighbour would fire on a single chip). Let `least` and `most` be
//! [`REMOVED_PERCENT`] of the `rows · cols` cells, rounded inwards (up and down).
//!
//! **What it promises,** for a size within [`LIMITS`] (each checked by a test):
//!
//! - *Validity:* the result is a [`Board::Holes`] that [`board_graph`] accepts, with the holes in
//!   increasing order.
//! - The holes are symmetric and fair, and there are at most `most` of them.
//! - *Density:* on every grid with at least [`DENSE_FROM`] rows and as many columns, there are at
//!   least `least` holes. On a narrower grid there may be fewer.
//! - *Small grids:* there are no holes exactly when no single orbit can be removed (the board
//!   left would not be fair, or more than `most` cells would go): the board is then the full
//!   grid. This is the case of the 2 × 2 and 2 × 3 grids, for instance.
//!
//! **How.** The generator draws a target number of holes from `least` to `most`, shuffles the
//! orbits, and goes through them in that order, removing an orbit when the holes stay fair and at
//! most `most`, until the target is reached (`carve`). Each step keeps the holes fair, so
//! whatever it ends with is. Should an attempt end below `least`, it tries again with another
//! shuffle, up to [`ATTEMPTS`] times. If all fall short, it searches depth first, through the
//! orbits in row-major order, among the sets of holes that grow one orbit at a time and stay fair
//! at each step, for the first with at least `least` holes, or else a largest ([`search`]). That
//! search depends on the size alone, so a test runs it on every size within [`LIMITS`], and
//! checks that it ends quickly and reaches `least` on the grids that [`DENSE_FROM`] promises.

use std::collections::BTreeSet;
use std::iter;
use std::ops::ControlFlow;

use chain_reaction_engine::graph::{Cell, ConnectedGraph, Graph, Grid, Induced};
use rand::seq::SliceRandom;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[cfg(doc)]
use crate::grid::board_graph;
use crate::grid::{Board, Bounds, Hole, LIMITS, SetupError, dimension};

/// The share of the cells that a random board removes, in percent: from 15 % to 30 %.
pub const REMOVED_PERCENT: Bounds = Bounds { min: 15, max: 30 };

/// The least number of neighbours of a cell of a random board.
pub const MIN_DEGREE: usize = 2;

/// The least number of rows and of columns from which a random board always removes at least
/// [`REMOVED_PERCENT`]`.min` percent of the cells. Some narrower grids hold as many holes too
/// (2 × 9, for instance), but not all of them (2 × 4 holds none).
pub const DENSE_FROM: u32 = 3;

/// The number of shuffles tried before the exhaustive search.
pub const ATTEMPTS: usize = 8;

/// The least and the most holes on `grid`: [`REMOVED_PERCENT`] of its cells, rounded inwards.
#[must_use]
pub fn hole_bounds(grid: Grid) -> (usize, usize) {
    // At most 144 · 30 cells: no overflow.
    let share = |percent: u32| grid.rows() * grid.cols() * usize::try_from(percent).unwrap_or(0);
    (
        share(REMOVED_PERCENT.min).div_ceil(100),
        share(REMOVED_PERCENT.max) / 100,
    )
}

/// A random board of `rows × cols` cells: a square grid with holes, as the [module
/// documentation](self) describes, determined by `seed`.
///
/// # Errors
///
/// If the number of rows or columns is outside [`LIMITS`], on which no board is valid.
pub fn random_board(rows: u32, cols: u32, seed: u32) -> Result<Board, SetupError> {
    let grid = Grid::new(
        dimension(rows, LIMITS.rows, SetupError::RowsOutOfRange)?,
        dimension(cols, LIMITS.cols, SetupError::ColsOutOfRange)?,
    );
    let (least, most) = hole_bounds(grid);
    let mut rng = ChaCha8Rng::seed_from_u64(u64::from(seed));
    let target = rng.random_range(least..=most.max(least));
    let orbits = orbits(grid);
    let found = iter::repeat_with(|| {
        let mut order = orbits.clone();
        order.shuffle(&mut rng);
        carve(grid, &order, target, most)
    })
    .take(ATTEMPTS)
    .find(|holes| holes.len() >= least);
    let holes = found.unwrap_or_else(|| search(grid, &orbits, least, most));
    Ok(Board::Holes(
        holes
            .iter()
            // At most 144 cells: the position fits in a `u32`.
            .map(|cell| {
                Hole(u32::try_from(cell.row() * grid.cols() + cell.col()).unwrap_or(u32::MAX))
            })
            .collect(),
    ))
}

/// The orbits of the half-turn about the centre of `grid`, in row-major order of their first
/// cell: each cell with its image.
#[must_use]
pub fn orbits(grid: Grid) -> Vec<BTreeSet<Cell>> {
    grid.vertices()
        .filter_map(|cell| {
            let image = grid.cell(grid.rows() - 1 - cell.row(), grid.cols() - 1 - cell.col())?;
            (cell <= image).then(|| BTreeSet::from([cell, image]))
        })
        .collect()
}

/// Whether `holes` are fair on `grid`: the board left is connected, and each of its cells has at
/// least [`MIN_DEGREE`] neighbours.
#[must_use]
pub fn fair(grid: Grid, holes: &BTreeSet<Cell>) -> bool {
    let board = Induced::without(grid, holes);
    board
        .vertices()
        .all(|cell| board.degree(cell) >= MIN_DEGREE)
        && ConnectedGraph::new(board).is_ok()
}

/// The holes made by going through `orbits` in order, removing each while there are fewer than
/// `target` holes, if the holes stay fair and at most `most`.
fn carve(grid: Grid, orbits: &[BTreeSet<Cell>], target: usize, most: usize) -> BTreeSet<Cell> {
    orbits.iter().fold(BTreeSet::new(), |holes, orbit| {
        if holes.len() >= target {
            return holes;
        }
        grow(grid, &holes, orbit, most).unwrap_or(holes)
    })
}

/// `holes` with `orbit`, if they are fair and at most `most`.
fn grow(
    grid: Grid,
    holes: &BTreeSet<Cell>,
    orbit: &BTreeSet<Cell>,
    most: usize,
) -> Option<BTreeSet<Cell>> {
    (holes.len() + orbit.len() <= most)
        .then(|| holes.union(orbit).copied().collect())
        .filter(|more| fair(grid, more))
}

/// The first set of at least `least` and at most `most` holes, depth first through `orbits`
/// (with each orbit before without it), among the sets that grow from none one orbit at a time
/// and stay fair at each step; if there is none, a largest of them with at most `most` holes.
/// Exhaustive among those sets, so exponential in the number of orbits in the worst case; it is
/// used only once `carve` fell short, and a test checks that it ends quickly on every size
/// within [`LIMITS`].
#[must_use]
pub fn search(grid: Grid, orbits: &[BTreeSet<Cell>], least: usize, most: usize) -> BTreeSet<Cell> {
    /// Extends `holes` with some of `orbits`: breaks with the first that reaches `least`, or
    /// goes on with the largest.
    fn go(
        grid: Grid,
        holes: BTreeSet<Cell>,
        orbits: &[BTreeSet<Cell>],
        least: usize,
        most: usize,
    ) -> ControlFlow<BTreeSet<Cell>, BTreeSet<Cell>> {
        if holes.len() >= least {
            return ControlFlow::Break(holes);
        }
        let Some((orbit, rest)) = orbits.split_first() else {
            return ControlFlow::Continue(holes);
        };
        let with = match grow(grid, &holes, orbit, most) {
            Some(more) => go(grid, more, rest, least, most)?,
            None => BTreeSet::new(),
        };
        let without = go(grid, holes, rest, least, most)?;
        ControlFlow::Continue(if with.len() >= without.len() {
            with
        } else {
            without
        })
    }
    let (ControlFlow::Break(holes) | ControlFlow::Continue(holes)) =
        go(grid, BTreeSet::new(), orbits, least, most);
    holes
}
