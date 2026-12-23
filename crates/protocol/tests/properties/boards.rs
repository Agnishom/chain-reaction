//! Boards: a setup is accepted exactly when its board and end rule are allowed, its vertices are
//! the cells left in row-major order, and random boards keep the promises of
//! `chain_reaction_protocol::random`.
//!
//! The checks rest on an oracle of their own, on rows and columns: which cells are adjacent on
//! each tiling (on the hexagonal one, by the distance between the centres of the cells), whether
//! cells are connected, the half-turn. They do not use the engine's graphs, so that a wrong graph
//! or a wrong check shows.

use std::collections::BTreeSet;

use chain_reaction_engine::graph::{Graph, Grid};
use chain_reaction_protocol::grid::{
    Board, EndRule, Hole, LIMITS, Rules, Setup, SetupError, Tiling, Vertex,
};
use chain_reaction_protocol::random::{
    DENSE_FROM, MIN_DEGREE, hole_bounds, orbits, random_board, search,
};
use proptest::prelude::*;
use proptest::sample::subsequence;

use crate::support::{any_setups, end_rules, setups};

/// A cell, as a row and a column.
type Spot = (u32, u32);

/// Whether two cells are adjacent on a tiling. On the square tiling, they are next to each other
/// in a row or a column. On the hexagonal one, odd rows are shifted right by half a cell, and
/// cells are adjacent when their centres are at distance one: in units of half a cell across and
/// of a row down, a centre is at `(2c + r mod 2, r)`, rows are `√3 / 2` cells apart, so the
/// distance is one when `dx² + 3 dr² = 4`.
fn adjacent(tiling: Tiling, (r1, c1): Spot, (r2, c2): Spot) -> bool {
    let (r1, c1, r2, c2) = (i64::from(r1), i64::from(c1), i64::from(r2), i64::from(c2));
    match tiling {
        Tiling::Square => (r1 - r2).abs() + (c1 - c2).abs() == 1,
        Tiling::Hexagonal => {
            let (x1, x2) = (2 * c1 + r1 % 2, 2 * c2 + r2 % 2);
            (x1 - x2).pow(2) + 3 * (r1 - r2).pow(2) == 4
        }
    }
}

/// The cells of a `rows × cols` grid in row-major order.
fn spots(rows: u32, cols: u32) -> Vec<Spot> {
    (0..rows)
        .flat_map(|r| (0..cols).map(move |c| (r, c)))
        .collect()
}

/// The neighbours of `spot` among `cells`.
fn neighbours(tiling: Tiling, cells: &[Spot], spot: Spot) -> usize {
    cells
        .iter()
        .filter(|&&other| adjacent(tiling, spot, other))
        .count()
}

/// Whether `cells` are connected (and there is at least one).
fn connected(tiling: Tiling, cells: &[Spot]) -> bool {
    let Some(&first) = cells.first() else {
        return false;
    };
    let mut reached = BTreeSet::from([first]);
    let mut frontier = vec![first];
    while let Some(spot) = frontier.pop() {
        for &other in cells {
            if adjacent(tiling, spot, other) && reached.insert(other) {
                frontier.push(other);
            }
        }
    }
    reached.len() == cells.len()
}

/// The cells left of a `rows × cols` grid without the holes at `holes` (positions in row-major
/// order).
fn left(rows: u32, cols: u32, holes: &[Hole]) -> Vec<Spot> {
    spots(rows, cols)
        .into_iter()
        .filter(|&(r, c)| !holes.contains(&Hole(r * cols + c)))
        .collect()
}

/// Whether the board left without `holes` is fair: connected, with at least [`MIN_DEGREE`]
/// neighbours per cell.
fn fair(rows: u32, cols: u32, holes: &[Hole]) -> bool {
    let cells = left(rows, cols, holes);
    connected(Tiling::Square, &cells)
        && cells
            .iter()
            .all(|&spot| neighbours(Tiling::Square, &cells, spot) >= MIN_DEGREE)
}

/// The image of a cell under the half-turn about the centre of the grid.
fn image(rows: u32, cols: u32, Hole(index): Hole) -> Hole {
    let (r, c) = (index / cols, index % cols);
    Hole((rows - 1 - r) * cols + (cols - 1 - c))
}

/// The least and the most holes a random board may have: 15 % and 30 % of the cells, rounded
/// inwards.
fn bounds(rows: u32, cols: u32) -> (usize, usize) {
    let cells = usize::try_from(rows * cols).unwrap();
    ((cells * 15).div_ceil(100), cells * 30 / 100)
}

/// The holes of a board, if it has any.
fn holes_of(board: &Board) -> &[Hole] {
    match board {
        Board::Holes(cells) => cells,
        Board::Classic | Board::Hexagon => &[],
    }
}

/// The reason, if any, that a setup is rejected, found by the oracle: the rows, the columns,
/// the order and the range of the holes, the cells left, the players, and the end rule.
fn rejection(setup: &Setup) -> Option<SetupError> {
    let Setup {
        rows,
        cols,
        players,
        board,
        end_rule,
    } = setup;
    let (rows, cols, players) = (*rows, *cols, *players);
    if !LIMITS.rows.contains(rows) {
        return Some(SetupError::RowsOutOfRange);
    }
    if !LIMITS.cols.contains(cols) {
        return Some(SetupError::ColsOutOfRange);
    }
    let holes = holes_of(board);
    if holes.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Some(SetupError::HolesOutOfOrder);
    }
    if holes.iter().any(|&Hole(index)| index >= rows * cols) {
        return Some(SetupError::HoleOutOfRange);
    }
    let tiling = tiling(board);
    let cells = left(rows, cols, holes);
    if cells.len() < 2 {
        return Some(SetupError::TooFewVertices);
    }
    if !connected(tiling, &cells) {
        return Some(SetupError::Disconnected);
    }
    if !LIMITS.players.contains(players) {
        return Some(SetupError::PlayersOutOfRange);
    }
    let degrees: usize = cells
        .iter()
        .map(|&spot| neighbours(tiling, &cells, spot))
        .sum();
    let longest = u32::try_from(degrees - cells.len() + 1).unwrap();
    match *end_rule {
        EndRule::Misere if players > 2 => Some(SetupError::MisereNeedsTwoPlayers),
        EndRule::OneOwner if players < 3 => Some(SetupError::OneOwnerNeedsThreePlayers),
        EndRule::FixedHorizon { moves } if !(1..=longest).contains(&moves) => {
            Some(SetupError::HorizonOutOfRange { longest })
        }
        EndRule::Elimination
        | EndRule::MostChips
        | EndRule::OneOwner
        | EndRule::FixedHorizon { .. }
        | EndRule::Misere => None,
    }
}

/// The tiling of a board.
fn tiling(board: &Board) -> Tiling {
    match board {
        Board::Classic | Board::Holes(_) => Tiling::Square,
        Board::Hexagon => Tiling::Hexagonal,
    }
}

/// Setups on small grids with holes: any cells, in order or not, so that some boards fall apart
/// or keep fewer than two cells.
fn holed_setups() -> impl Strategy<Value = Setup> {
    (2u32..=4, 2u32..=4, 2u32..=4, any::<bool>())
        .prop_flat_map(|(rows, cols, players, shuffled)| {
            let all: Vec<Hole> = (0..rows * cols + 2).map(Hole).collect();
            let n = all.len();
            let holes = subsequence(all, 0..=n);
            let holes = if shuffled {
                holes.prop_shuffle().boxed()
            } else {
                holes.boxed()
            };
            (Just((rows, cols, players)), holes, end_rules(players, 24))
        })
        .prop_map(|((rows, cols, players), holes, end_rule)| Setup {
            rows,
            cols,
            players,
            board: Board::Holes(holes),
            end_rule,
        })
}

proptest! {
    /// A setup is accepted exactly when the oracle finds no reason to reject it, and otherwise
    /// rejected for the first reason it finds. An accepted setup's vertices are the cells left,
    /// in row-major order, each with as many neighbours as the oracle counts; `cell` and `vertex`
    /// are inverse.
    #[test]
    fn setups_are_accepted_exactly_when_allowed(
        setup in prop_oneof![any_setups(), setups(), holed_setups()],
    ) {
        let expected = rejection(&setup);
        match Rules::new(setup.clone()) {
            Err(error) => prop_assert_eq!(Some(error), expected),
            Ok(rules) => {
                prop_assert_eq!(expected, None);
                prop_assert_eq!(rules.setup(), &setup);
                let tiling = tiling(&setup.board);
                let cells = left(setup.rows, setup.cols, holes_of(&setup.board));
                let got: Vec<Spot> = rules
                    .cells()
                    .iter()
                    .map(|cell| (u32::try_from(cell.row()).unwrap(), u32::try_from(cell.col()).unwrap()))
                    .collect();
                prop_assert_eq!(&got, &cells);
                let graph = rules.engine().graph();
                prop_assert_eq!(graph.graph().tiling(), tiling);
                for (index, &cell) in (0u32..).zip(rules.cells()) {
                    prop_assert_eq!(rules.cell(Vertex(index)), Some(cell));
                    prop_assert_eq!(rules.vertex(cell), Some(Vertex(index)));
                    let spot = got[usize::try_from(index).unwrap()];
                    prop_assert_eq!(graph.degree(cell), neighbours(tiling, &cells, spot));
                }
                let count = u32::try_from(cells.len()).unwrap();
                prop_assert_eq!(rules.cell(Vertex(count)), None);
                // The holes and the cells beyond the board have no vertex.
                let around = Grid::new(usize::try_from(setup.rows + 1).unwrap(), usize::try_from(setup.cols + 1).unwrap());
                for cell in around.vertices() {
                    let spot = (u32::try_from(cell.row()).unwrap(), u32::try_from(cell.col()).unwrap());
                    prop_assert_eq!(rules.vertex(cell).is_some(), cells.contains(&spot));
                }
            }
        }
    }

    /// A random board keeps its promises: it is valid with the holes in increasing order, the
    /// holes are symmetric under the half-turn and fair, at most 30 % of the cells, and at least
    /// 15 % on grids of at least [`DENSE_FROM`] rows and columns; it has no holes exactly when no
    /// single orbit of the half-turn can be removed; and it is the same for the same seed.
    #[test]
    fn random_boards_keep_their_promises(
        rows in LIMITS.rows.min..=LIMITS.rows.max,
        cols in LIMITS.cols.min..=LIMITS.cols.max,
        seed in any::<u32>(),
        players in LIMITS.players.min..=LIMITS.players.max,
        rule in any::<proptest::sample::Index>(),
    ) {
        let board = random_board(rows, cols, seed).unwrap();
        prop_assert_eq!(&random_board(rows, cols, seed).unwrap(), &board);
        let Board::Holes(holes) = &board else {
            return Err(TestCaseError::fail(format!("not a board with holes: {board:?}")));
        };
        prop_assert!(holes.windows(2).all(|pair| pair[0] < pair[1]), "{:?}", holes);
        for &hole in holes {
            prop_assert!(holes.contains(&image(rows, cols, hole)), "{:?} is not symmetric", holes);
        }
        prop_assert!(fair(rows, cols, holes), "{:?} is not fair", holes);
        let (least, most) = bounds(rows, cols);
        prop_assert!(holes.len() <= most);
        if rows >= DENSE_FROM && cols >= DENSE_FROM {
            prop_assert!(holes.len() >= least, "{} holes of {}", holes.len(), rows * cols);
        }
        let removable = spots(rows, cols).into_iter().any(|(r, c)| {
            let cell = Hole(r * cols + c);
            let orbit: BTreeSet<Hole> = [cell, image(rows, cols, cell)].into();
            let orbit: Vec<Hole> = orbit.into_iter().collect();
            orbit.len() <= most && fair(rows, cols, &orbit)
        });
        prop_assert_eq!(holes.is_empty(), !removable);

        // Valid with any players and any end rule allowed for them.
        let rules = [
            EndRule::Elimination,
            EndRule::MostChips,
            if players == 2 { EndRule::Misere } else { EndRule::OneOwner },
            EndRule::FixedHorizon { moves: 1 },
        ];
        let end_rule = rules[rule.index(rules.len())];
        let setup = Setup { rows, cols, players, board: board.clone(), end_rule };
        prop_assert!(Rules::new(setup).is_ok());
    }

    /// Outside the limits there is no board.
    #[test]
    fn no_random_board_outside_the_limits(
        rows in prop_oneof![Just(0u32), Just(1), LIMITS.rows.max + 1..=u32::MAX],
        cols in LIMITS.cols.min..=LIMITS.cols.max,
        seed in any::<u32>(),
        transpose in any::<bool>(),
    ) {
        if transpose {
            prop_assert_eq!(random_board(cols, rows, seed), Err(SetupError::ColsOutOfRange));
        } else {
            prop_assert_eq!(random_board(rows, cols, seed), Err(SetupError::RowsOutOfRange));
        }
    }
}

/// The search that a random board falls back on depends on the size alone, so it is run here on
/// every size: its holes are symmetric, fair and at most 30 % of the cells, and at least 15 % on
/// grids of at least [`DENSE_FROM`] rows and columns. This makes the density of random boards a
/// guarantee rather than a likelihood. (On 2 × 9, a narrower grid, it reaches 15 % too.)
#[test]
fn the_fallback_search_reaches_the_density_on_every_size() {
    for rows in LIMITS.rows.min..=LIMITS.rows.max {
        for cols in LIMITS.cols.min..=LIMITS.cols.max {
            let grid = Grid::new(
                usize::try_from(rows).unwrap(),
                usize::try_from(cols).unwrap(),
            );
            let (least, most) = hole_bounds(grid);
            assert_eq!((least, most), bounds(rows, cols));
            let holes: Vec<Hole> = search(grid, &orbits(grid), least, most)
                .into_iter()
                .map(|cell| Hole(u32::try_from(cell.row() * grid.cols() + cell.col()).unwrap()))
                .collect();
            for &hole in &holes {
                assert!(holes.contains(&image(rows, cols, hole)));
            }
            assert!(fair(rows, cols, &holes), "{rows} × {cols}: {holes:?}");
            assert!(holes.len() <= most);
            if (rows >= DENSE_FROM && cols >= DENSE_FROM) || (rows, cols) == (2, 9) {
                assert!(holes.len() >= least, "{rows} × {cols}: {holes:?}");
            }
        }
    }
}

/// The small grids of the documentation hold no holes, whatever the seed.
#[test]
fn small_grids_hold_no_holes() {
    for (rows, cols) in [(2, 2), (2, 3), (3, 2), (2, 4)] {
        for seed in 0..32 {
            assert_eq!(random_board(rows, cols, seed), Ok(Board::Holes(Vec::new())));
        }
    }
}

/// The seed matters: on every grid of at least [`DENSE_FROM`] rows and columns, a few seeds give
/// more than one board.
#[test]
fn seeds_give_different_boards() {
    for rows in DENSE_FROM..=LIMITS.rows.max {
        for cols in DENSE_FROM..=LIMITS.cols.max {
            let boards: BTreeSet<Vec<Hole>> = (0..16)
                .map(|seed| holes_of(&random_board(rows, cols, seed).unwrap()).to_vec())
                .collect();
            assert!(boards.len() > 1, "{rows} × {cols}: one board");
        }
    }
}
