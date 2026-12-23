//! WebAssembly bindings of the Chain Reaction engine, for hot-seat play on a grid.
//!
//! This crate only translates between JavaScript and the engine; it holds no game logic. A
//! [`Game`] handle holds the engine's game; everything it takes and returns is plain data, of the
//! types in [`interface`], whose TypeScript declarations are generated. Untrusted input (a setup,
//! a vertex) is parsed into the engine's types here, once; a semantic error (a setup out of the
//! limits, an illegal move) comes back as a value of a union, never as an exception.

#![forbid(unsafe_code)]

pub mod interface;

use std::collections::BTreeSet;

use chain_reaction_engine::board::Board;
use chain_reaction_engine::game;
use chain_reaction_engine::graph::{Cell, ConnectedGraph, Graph, Grid};
use chain_reaction_engine::player::Players;
use tsify::{Ts, Tsify};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::interface::{
    Bounds, CellView, GameView, MoveReport, PlayResult, PlayerView, RestartResult, Setup,
    SetupError, SetupLimits, Snapshot, Status, Vertex, Wave, number,
};

/// The setup a new page starts with: 9 rows, 6 columns and 2 players.
pub const DEFAULT_SETUP: Setup = Setup {
    rows: 9,
    cols: 6,
    players: 2,
};

/// The setups the hot-seat game offers: 2 to 12 rows and columns, and 2 to 6 players.
pub const SETUP_LIMITS: SetupLimits = SetupLimits {
    rows: Bounds { min: 2, max: 12 },
    cols: Bounds { min: 2, max: 12 },
    players: Bounds { min: 2, max: 6 },
};

/// The setup a new page starts with.
///
/// # Errors
///
/// If the value does not convert.
#[wasm_bindgen(js_name = defaultSetup)]
pub fn default_setup() -> Result<Ts<Setup>, JsError> {
    Ok(DEFAULT_SETUP.into_ts()?)
}

/// The setups the hot-seat game offers.
///
/// # Errors
///
/// If the value does not convert.
#[wasm_bindgen(js_name = setupLimits)]
pub fn setup_limits() -> Result<Ts<SetupLimits>, JsError> {
    Ok(SETUP_LIMITS.into_ts()?)
}

/// A cell of the board, where it is shown, and its threshold.
struct Place {
    cell: Cell,
    vertex: Vertex,
    row: u32,
    col: u32,
    threshold: u32,
}

/// A hot-seat game on a grid.
#[wasm_bindgen]
pub struct Game {
    setup: Setup,
    /// The cells in row-major order: the position of a cell in this list is its [`Vertex`].
    places: Vec<Place>,
    /// The engine's game.
    engine: game::Game<Grid>,
}

impl Game {
    /// Parses a setup and starts a game with it.
    fn start(setup: Setup) -> Result<Self, SetupError> {
        let limits = SETUP_LIMITS;
        let dimension = |n: u32, allowed: Bounds, error: SetupError| {
            allowed
                .contains(n)
                .then(|| usize::try_from(n).ok())
                .flatten()
                .ok_or(error)
        };
        let rows = dimension(
            setup.rows,
            limits.rows,
            SetupError::RowsOutOfRange {
                allowed: limits.rows,
            },
        )?;
        let cols = dimension(
            setup.cols,
            limits.cols,
            SetupError::ColsOutOfRange {
                allowed: limits.cols,
            },
        )?;
        let players = u8::try_from(setup.players)
            .ok()
            .filter(|&count| limits.players.contains(u32::from(count)))
            .ok_or(SetupError::PlayersOutOfRange {
                allowed: limits.players,
            })?;
        let graph = ConnectedGraph::new(Grid::new(rows, cols))?;
        let players = Players::new(players)?;
        let places = graph
            .vertices()
            .zip(0..)
            .map(|(cell, index)| Place {
                cell,
                vertex: Vertex(index),
                row: number(cell.row()),
                col: number(cell.col()),
                threshold: number(graph.degree(cell)),
            })
            .collect();
        Ok(Self {
            setup,
            places,
            engine: game::Game::new(game::Setup { graph, players }),
        })
    }

    /// The cell of a vertex, if there is one.
    fn cell(&self, vertex: Vertex) -> Option<Cell> {
        usize::try_from(vertex.0)
            .ok()
            .and_then(|index| self.places.get(index))
            .map(|place| place.cell)
    }

    /// The vertices of some cells, in increasing order.
    fn vertices(&self, cells: &BTreeSet<Cell>) -> Vec<Vertex> {
        self.places
            .iter()
            .filter(|place| cells.contains(&place.cell))
            .map(|place| place.vertex)
            .collect()
    }

    /// Every player in turn order, with their chips on a board.
    fn players(&self, board: &Board<Cell>) -> Vec<PlayerView> {
        self.engine
            .setup()
            .players
            .all()
            .map(|player| PlayerView {
                player: player.into(),
                chips: number(board.chips_of(player)),
            })
            .collect()
    }

    /// What every vertex holds on a board, in the order of vertices, and each player's chips.
    fn snapshot(&self, board: &Board<Cell>) -> Snapshot {
        Snapshot {
            contents: self
                .places
                .iter()
                .map(|place| board.content(place.cell).into())
                .collect(),
            players: self.players(board),
        }
    }

    /// What a move at `vertex` did.
    fn report(&self, vertex: Vertex, report: &game::MoveReport<Cell>) -> MoveReport {
        let stabilization = report.stabilization();
        MoveReport {
            mover: report.mover().into(),
            vertex,
            placed: self.snapshot(report.placed()),
            waves: stabilization
                .waves()
                .iter()
                .map(|wave| Wave {
                    fired: self.vertices(wave.fired()),
                    captured: self.vertices(wave.captured()),
                    after: self.snapshot(wave.after()),
                })
                .collect(),
            settling: stabilization.settling().into(),
            skipped: report.skipped().iter().map(|&p| p.into()).collect(),
            view: self.view(),
        }
    }
}

/// The plain Rust interface of a game, which the bindings below wrap.
impl Game {
    /// A game with the default setup, [`DEFAULT_SETUP`].
    ///
    /// # Errors
    ///
    /// None: the default setup is within the limits (a test checks it).
    pub fn new() -> Result<Self, SetupError> {
        Self::start(DEFAULT_SETUP)
    }

    /// Starts a new game with `setup`, if it is within the limits; otherwise the game in progress
    /// goes on.
    pub fn restart(&mut self, setup: Setup) -> RestartResult {
        match Self::start(setup) {
            Ok(game) => {
                *self = game;
                RestartResult::Started { view: self.view() }
            }
            Err(error) => RestartResult::Rejected { error },
        }
    }

    /// The setup of the game in progress.
    #[must_use]
    pub fn setup(&self) -> Setup {
        self.setup
    }

    /// The state of the game.
    #[must_use]
    pub fn view(&self) -> GameView {
        let board = self.engine.board();
        let status = match self.engine.status() {
            game::Status::ToMove { player, .. } => Status::ToMove {
                player: (*player).into(),
                legal: self.vertices(&self.engine.legal_moves().collect()),
            },
            game::Status::Over { end, .. } => Status::Over { end: (*end).into() },
        };
        GameView {
            rows: self.setup.rows,
            cols: self.setup.cols,
            cells: self
                .places
                .iter()
                .map(|place| CellView {
                    vertex: place.vertex,
                    row: place.row,
                    col: place.col,
                    threshold: place.threshold,
                    content: board.content(place.cell).into(),
                })
                .collect(),
            players: self.players(board),
            status,
        }
    }

    /// The player to move adds a chip at `vertex`. If the move is allowed, the game moves on and
    /// the result reports what the move did; otherwise nothing changes. The errors are the
    /// engine's, in its order: once the game is over, every move is rejected as such.
    pub fn play(&mut self, vertex: Vertex) -> PlayResult {
        let played = match (self.engine.status(), self.cell(vertex)) {
            (game::Status::Over { .. }, _) => Err(game::MoveError::GameOver),
            (game::Status::ToMove { .. }, None) => Err(game::MoveError::NotAVertex),
            (game::Status::ToMove { .. }, Some(cell)) => self.engine.play(cell),
        };
        match played {
            Ok((engine, report)) => {
                self.engine = engine;
                PlayResult::Played {
                    report: self.report(vertex, &report),
                }
            }
            Err(error) => PlayResult::Rejected {
                error: error.into(),
            },
        }
    }
}

/// The bindings. Values cross the boundary as [`Ts`], converted here: a value that does not
/// convert (JavaScript that ignores the declared types) is thrown as an error, after the function
/// has returned, so nothing leaks.
#[wasm_bindgen]
impl Game {
    /// A game with the default setup.
    ///
    /// # Errors
    ///
    /// None in practice: the default setup is within the limits (a test checks it).
    #[wasm_bindgen(constructor)]
    pub fn new_js() -> Result<Game, JsError> {
        Self::new()
            .map_err(|error| JsError::new(&format!("the default setup is rejected: {error:?}")))
    }

    /// Starts a new game with `setup`, if it is within the limits; otherwise the game in progress
    /// goes on.
    ///
    /// # Errors
    ///
    /// If a value does not convert.
    #[wasm_bindgen(js_name = restart)]
    pub fn restart_js(&mut self, setup: &Ts<Setup>) -> Result<Ts<RestartResult>, JsError> {
        Ok(self.restart(setup.to_rust()?).into_ts()?)
    }

    /// The setup of the game in progress.
    ///
    /// # Errors
    ///
    /// If a value does not convert.
    #[wasm_bindgen(js_name = setup)]
    pub fn setup_js(&self) -> Result<Ts<Setup>, JsError> {
        Ok(self.setup().into_ts()?)
    }

    /// The state of the game.
    ///
    /// # Errors
    ///
    /// If a value does not convert.
    #[wasm_bindgen(js_name = view)]
    pub fn view_js(&self) -> Result<Ts<GameView>, JsError> {
        Ok(self.view().into_ts()?)
    }

    /// The player to move adds a chip at `vertex`. If the move is allowed, the game moves on and
    /// the result reports what the move did; otherwise nothing changes.
    ///
    /// # Errors
    ///
    /// If a value does not convert.
    #[wasm_bindgen(js_name = play)]
    pub fn play_js(&mut self, vertex: &Ts<Vertex>) -> Result<Ts<PlayResult>, JsError> {
        Ok(self.play(vertex.to_rust()?).into_ts()?)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use proptest::prelude::*;
    use proptest::sample::Index;

    use super::{DEFAULT_SETUP, Game, SETUP_LIMITS};
    use crate::interface::{
        CellView, Content, End, GameView, MoveError, MoveReport, PlayResult, Player, PlayerView,
        RestartResult, Settling, Setup, Snapshot, Status, Vertex,
    };

    // The checks below rest on the rules alone, applied to the interface's data: they do not use
    // the engine, so that a wrong conversion between the engine and the interface shows.

    /// A cell's owner and chips, if it holds any.
    fn stack(content: Content) -> Option<(Player, u32)> {
        match content {
            Content::Empty => None,
            Content::Owned { owner, chips } => Some((owner, chips)),
        }
    }

    /// The chips of a cell.
    fn chips(content: Content) -> u32 {
        stack(content).map_or(0, |(_, chips)| chips)
    }

    /// The vertices next to a cell of a `view`'s grid: above, below, left and right.
    fn neighbours(view: &GameView, cell: &CellView) -> Vec<usize> {
        let (row, col) = (i64::from(cell.row), i64::from(cell.col));
        let (rows, cols) = (i64::from(view.rows), i64::from(view.cols));
        [(-1, 0), (1, 0), (0, -1), (0, 1)]
            .into_iter()
            .map(|(dr, dc)| (row + dr, col + dc))
            .filter(|&(r, c)| (0..rows).contains(&r) && (0..cols).contains(&c))
            .map(|(r, c)| usize::try_from(r * cols + c).unwrap())
            .collect()
    }

    /// Every player of `view` in turn order, with their chips in `contents`.
    fn chip_counts(view: &GameView, contents: &[Content]) -> Vec<PlayerView> {
        view.players
            .iter()
            .map(|&PlayerView { player, .. }| PlayerView {
                player,
                chips: contents
                    .iter()
                    .filter_map(|&content| stack(content))
                    .filter(|&(owner, _)| owner == player)
                    .map(|(_, chips)| chips)
                    .sum(),
            })
            .collect()
    }

    /// The vertices that hold at least their threshold in chips.
    fn unstable(view: &GameView, contents: &[Content]) -> Vec<Vertex> {
        view.cells
            .iter()
            .zip(contents)
            .filter(|&(cell, &content)| chips(content) >= cell.threshold)
            .map(|(cell, _)| cell.vertex)
            .collect()
    }

    /// Fires `fired` one after another, literally: each loses its threshold in chips, and becomes
    /// empty at none; each of its neighbours gains a chip and becomes the firing vertex's owner.
    fn fire(view: &GameView, contents: &[Content], fired: &[Vertex]) -> Vec<Content> {
        let mut contents = contents.to_vec();
        for &Vertex(v) in fired {
            let v = usize::try_from(v).unwrap();
            let cell = &view.cells[v];
            let (owner, held) = stack(contents[v]).unwrap();
            let left = held.checked_sub(cell.threshold).unwrap();
            contents[v] = if left == 0 {
                Content::Empty
            } else {
                Content::Owned { owner, chips: left }
            };
            for w in neighbours(view, cell) {
                contents[w] = Content::Owned {
                    owner,
                    chips: chips(contents[w]) + 1,
                };
            }
        }
        contents
    }

    /// The vertices whose owner changed from one player to another between two boards.
    fn captured(view: &GameView, before: &[Content], after: &[Content]) -> Vec<Vertex> {
        view.cells
            .iter()
            .zip(before.iter().zip(after))
            .filter(|&(_, (&old, &new))| match (stack(old), stack(new)) {
                (Some((old, _)), Some((new, _))) => old != new,
                (Some(_) | None, None) | (None, Some(_)) => false,
            })
            .map(|(cell, _)| cell.vertex)
            .collect()
    }

    /// The contents of every cell of a view.
    fn contents(view: &GameView) -> Vec<Content> {
        view.cells.iter().map(|cell| cell.content).collect()
    }

    /// Whether `player` may add a chip somewhere in `contents`: a cell is empty or theirs.
    fn may_add(contents: &[Content], player: Player) -> bool {
        contents
            .iter()
            .any(|&content| stack(content).is_none_or(|(owner, _)| owner == player))
    }

    /// The report of a move by `mover` at `vertex` from `before` agrees with the rules: the chip
    /// is added; each wave fires exactly the unstable vertices, captures exactly the vertices
    /// that change owner, and ends where firing its vertices literally does; the waves stop at a
    /// stable board or once every vertex has fired, whichever comes first; every snapshot counts
    /// the players' chips; the players skipped are those after the mover who may not add a chip,
    /// up to the next player; and the game is over exactly after an endless stabilization, won
    /// by the mover.
    fn check_report(
        before: &GameView,
        mover: Player,
        vertex: Vertex,
        report: &MoveReport,
    ) -> Result<(), TestCaseError> {
        let check_snapshot = |snapshot: &Snapshot| -> Result<(), TestCaseError> {
            prop_assert_eq!(&snapshot.players, &chip_counts(before, &snapshot.contents));
            Ok(())
        };
        prop_assert_eq!(report.mover, mover);
        prop_assert_eq!(report.vertex, vertex);

        let mut placed = contents(before);
        let v = usize::try_from(vertex.0).unwrap();
        placed[v] = Content::Owned {
            owner: mover,
            chips: chips(placed[v]) + 1,
        };
        prop_assert_eq!(&report.placed.contents, &placed);
        check_snapshot(&report.placed)?;

        let cells = before.cells.len();
        let mut board = &report.placed;
        let mut fired = BTreeSet::new();
        for wave in &report.waves {
            let unstable = unstable(before, &board.contents);
            prop_assert!(!unstable.is_empty(), "a wave on a stable board");
            prop_assert!(fired.len() < cells, "a wave after every vertex fired");
            prop_assert_eq!(&wave.fired, &unstable);
            let next = fire(before, &board.contents, &wave.fired);
            prop_assert_eq!(&wave.after.contents, &next);
            prop_assert_eq!(
                &wave.captured,
                &captured(before, &board.contents, &wave.after.contents)
            );
            check_snapshot(&wave.after)?;
            fired.extend(wave.fired.iter().copied());
            board = &wave.after;
        }
        let all_fired = fired.len() == cells;
        match report.settling {
            Settling::Stable => {
                prop_assert!(!all_fired);
                prop_assert!(unstable(before, &board.contents).is_empty());
            }
            Settling::Endless => prop_assert!(all_fired),
        }
        prop_assert_eq!(&board.contents, &contents(&report.view));
        prop_assert_eq!(&board.players, &report.view.players);

        let order: Vec<Player> = before
            .players
            .iter()
            .map(|p| p.player)
            .cycle()
            .skip_while(|&p| p != mover)
            .skip(1)
            .take(before.players.len())
            .collect();
        match &report.view.status {
            Status::ToMove { player, .. } => {
                prop_assert_eq!(report.settling, Settling::Stable);
                let skipped = report.skipped.len();
                prop_assert_eq!(&order[..skipped], &report.skipped[..]);
                prop_assert_eq!(order[skipped], *player);
                prop_assert!(may_add(&board.contents, *player));
                for &p in &report.skipped {
                    prop_assert!(!may_add(&board.contents, p));
                }
            }
            Status::Over { end } => {
                prop_assert_eq!(report.settling, Settling::Endless);
                prop_assert!(report.skipped.is_empty());
                prop_assert_eq!(*end, End::Endless { winner: mover });
            }
        }
        Ok(())
    }

    #[test]
    fn the_default_setup_starts_a_game() {
        let game = Game::new().unwrap();
        assert_eq!(game.setup(), DEFAULT_SETUP);
    }

    proptest! {
        /// A setup is accepted exactly when it is within the limits, and a rejected setup leaves
        /// the game in progress alone.
        #[test]
        fn setups_are_accepted_within_the_limits(rows in 0u32..16, cols in 0u32..16, players in 0u32..9) {
            let mut game = Game::new().unwrap();
            let before = game.view();
            let setup = Setup { rows, cols, players };
            let within = SETUP_LIMITS.rows.contains(rows)
                && SETUP_LIMITS.cols.contains(cols)
                && SETUP_LIMITS.players.contains(players);
            match game.restart(setup) {
                RestartResult::Started { view } => {
                    prop_assert!(within);
                    prop_assert_eq!(game.setup(), setup);
                    prop_assert_eq!(view, game.view());
                }
                RestartResult::Rejected { .. } => {
                    prop_assert!(!within);
                    prop_assert_eq!(game.view(), before);
                }
            }
        }

        /// Through the interface, in random games: the cells are laid out in row-major order,
        /// with their number of neighbours as threshold; the view counts the players' chips; a
        /// vertex is legal exactly when it is empty or the mover's, and every other vertex is
        /// rejected as another player's; every report agrees with the rules (`check_report`) and
        /// leads to the game's view; and once the game is over, every move is rejected as such.
        #[test]
        fn random_games_through_the_interface(
            rows in 2u32..=5,
            cols in 2u32..=5,
            players in 2u32..=4,
            choices in proptest::collection::vec(any::<Index>(), 1..32),
        ) {
            let mut game = Game::new().unwrap();
            let RestartResult::Started { view } = game.restart(Setup { rows, cols, players }) else {
                return Err(TestCaseError::fail("a setup within the limits is rejected"));
            };
            prop_assert_eq!(
                view.players.iter().map(|p| p.player).collect::<Vec<_>>(),
                (0..players).map(Player).collect::<Vec<_>>()
            );
            let cells = u32::try_from(view.cells.len()).unwrap();
            prop_assert_eq!(cells, rows * cols);
            let mut view = view;
            for choice in choices.iter().cycle() {
                for (index, cell) in (0u32..).zip(&view.cells) {
                    prop_assert_eq!(cell.vertex, Vertex(index));
                    prop_assert_eq!(cell.row * cols + cell.col, index);
                    prop_assert_eq!(cell.threshold, u32::try_from(neighbours(&view, cell).len()).unwrap());
                }
                prop_assert_eq!(&view.players, &chip_counts(&view, &contents(&view)));

                let Status::ToMove { player, legal } = view.status.clone() else {
                    for v in 0..=cells {
                        prop_assert_eq!(game.play(Vertex(v)), PlayResult::Rejected { error: MoveError::GameOver });
                    }
                    break;
                };
                let expected: Vec<Vertex> = view
                    .cells
                    .iter()
                    .filter(|cell| stack(cell.content).is_none_or(|(owner, _)| owner == player))
                    .map(|cell| cell.vertex)
                    .collect();
                prop_assert_eq!(&legal, &expected);
                for cell in &view.cells {
                    if let Content::Owned { owner, .. } = cell.content && owner != player {
                        prop_assert_eq!(
                            game.play(cell.vertex),
                            PlayResult::Rejected { error: MoveError::OccupiedByOther { owner } }
                        );
                    }
                }
                prop_assert_eq!(game.play(Vertex(cells)), PlayResult::Rejected { error: MoveError::NotAVertex });

                let vertex = legal[choice.index(legal.len())];
                let PlayResult::Played { report } = game.play(vertex) else {
                    return Err(TestCaseError::fail("a legal vertex is rejected"));
                };
                check_report(&view, player, vertex, &report)?;
                prop_assert_eq!(&report.view, &game.view());
                view = report.view;
            }
        }
    }
}
