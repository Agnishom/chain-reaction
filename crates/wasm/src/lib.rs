//! WebAssembly bindings of the Chain Reaction engine and of online play, on a board of rows and
//! columns: classic, with holes, or hexagonal.
//!
//! This crate only translates between JavaScript and the engine or the network; it holds no game
//! logic. A [`Game`] handle holds the engine's game, which the UI plays every move on, whatever
//! its source, and gives a [`Reaction`], a cursor on the waves that go on after a move that never
//! ends; [`online`] wraps the sessions of online play. Everything they take and return is
//! plain data, of the types in [`interface`], whose TypeScript declarations are generated. Untrusted input (a setup,
//! a vertex) is parsed into the engine's types here, once (a setup by
//! [`chain_reaction_protocol::grid::Rules`], as for a game over the network); a semantic error (a
//! setup out of the limits, an illegal move) comes back as a value of a union, never as an
//! exception.

#![forbid(unsafe_code)]

pub mod analysis;
pub mod computer;
pub mod interface;
pub mod online;
pub mod qr;

use std::collections::BTreeSet;

use chain_reaction_engine::graph::{Cell, ConnectedGraph, Graph};
use chain_reaction_engine::player::Players;
use chain_reaction_engine::{board, game, stabilization};
use chain_reaction_protocol::grid::{self, BoardGraph};
use chain_reaction_protocol::random;
use tsify::{Ts, Tsify};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::interface::{
    Board, BoardResult, Bounds, CellView, EndRule, GameView, HorizonResult, MoveReport, PlayResult,
    PlayerView, RestartResult, Setup, SetupError, SetupLimits, Snapshot, Status, Tiling, Vertex,
    Wave, number,
};

/// The setup a new page starts with: 9 rows, 6 columns and 2 players, on the classic board, by
/// Elimination.
pub const DEFAULT_SETUP: Setup = Setup {
    rows: 9,
    cols: 6,
    players: 2,
    board: Board::Classic,
    end_rule: EndRule::Elimination,
};

/// The setups the game offers: those of [`grid::LIMITS`].
pub const SETUP_LIMITS: SetupLimits = SetupLimits::of(grid::LIMITS);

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

/// A random board of `rows × cols` cells, a grid with holes, determined by `seed`; or why there
/// is none (the size is outside the limits). See `chain_reaction_protocol::random`.
#[must_use]
pub fn random_board(rows: u32, cols: u32, seed: u32) -> BoardResult {
    match random::random_board(rows, cols, seed) {
        Ok(board) => BoardResult::Board {
            board: board.into(),
        },
        Err(error) => BoardResult::Rejected {
            error: error.into(),
        },
    }
}

/// A random board of `rows × cols` cells, a grid with holes, determined by `seed`; or why there
/// is none.
///
/// # Errors
///
/// If the value does not convert.
#[wasm_bindgen(js_name = randomBoard)]
pub fn random_board_js(rows: u32, cols: u32, seed: u32) -> Result<Ts<BoardResult>, JsError> {
    Ok(random_board(rows, cols, seed).into_ts()?)
}

/// The fixed horizons that a board of `rows × cols` cells of the kind `board` allows, and the
/// one to offer first; or why the board is rejected.
#[must_use]
pub fn horizon_limits(rows: u32, cols: u32, board: Board) -> HorizonResult {
    match grid::board_graph(rows, cols, &board.into()) {
        Ok(graph) => {
            let longest = number(game::longest_game(&graph));
            HorizonResult::Allowed {
                moves: Bounds {
                    min: 1,
                    max: longest,
                },
                suggested: number(graph.vertices().count()).min(longest),
            }
        }
        Err(error) => HorizonResult::Rejected {
            error: error.into(),
        },
    }
}

/// The fixed horizons that a board allows, and the one to offer first; or why the board is
/// rejected.
///
/// # Errors
///
/// If a value does not convert.
#[wasm_bindgen(js_name = horizonLimits)]
pub fn horizon_limits_js(
    rows: u32,
    cols: u32,
    board: &Ts<Board>,
) -> Result<Ts<HorizonResult>, JsError> {
    Ok(horizon_limits(rows, cols, board.to_rust()?).into_ts()?)
}

/// A cell of the board, where it is shown, and its threshold.
#[derive(Clone)]
struct Place {
    cell: Cell,
    vertex: Vertex,
    row: u32,
    col: u32,
    threshold: u32,
}

/// The cells of a board and its players: how the engine's boards and waves read in the
/// interface's terms. A [`Game`] and each [`Reaction`] hold one; [`analysis`] makes one for each
/// position it ranks.
#[derive(Clone)]
struct Cells {
    /// The cells in row-major order: the position of a cell in this list is its [`Vertex`].
    places: Vec<Place>,
    players: Players,
}

impl Cells {
    /// The cells and players of a game of `rules`.
    fn of(rules: &grid::Rules) -> Self {
        let graph = rules.engine().graph();
        Self {
            places: rules
                .cells()
                .iter()
                .zip(0..)
                .map(|(&cell, index)| Place {
                    cell,
                    vertex: Vertex(index),
                    row: number(cell.row()),
                    col: number(cell.col()),
                    threshold: number(graph.degree(cell)),
                })
                .collect(),
            players: rules.engine().players(),
        }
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
    fn players(&self, board: &board::Board<Cell>) -> Vec<PlayerView> {
        self.players
            .all()
            .map(|player| PlayerView {
                player: player.into(),
                chips: number(board.chips_of(player)),
            })
            .collect()
    }

    /// What every vertex holds on a board, in the order of vertices, and each player's chips.
    fn snapshot(&self, board: &board::Board<Cell>) -> Snapshot {
        Snapshot {
            contents: self
                .places
                .iter()
                .map(|place| board.content(place.cell).into())
                .collect(),
            players: self.players(board),
        }
    }

    /// A wave.
    fn wave(&self, wave: &stabilization::Wave<Cell>) -> Wave {
        Wave {
            fired: self.vertices(wave.fired()),
            captured: self.vertices(wave.captured()),
            after: self.snapshot(wave.after()),
        }
    }
}

/// A hot-seat game on a board.
#[wasm_bindgen]
pub struct Game {
    setup: Setup,
    tiling: Tiling,
    cells: Cells,
    /// The engine's game.
    engine: game::Game<BoardGraph>,
}

impl Game {
    /// Parses a setup and starts a game with it.
    fn start(setup: Setup) -> Result<Self, SetupError> {
        let rules = grid::Rules::new(setup.clone().into())?;
        Ok(Self {
            setup,
            tiling: rules.engine().graph().graph().tiling().into(),
            cells: Cells::of(&rules),
            engine: rules.start(),
        })
    }

    /// What a move at `vertex` did, leading to `engine`.
    fn report(
        &self,
        vertex: Vertex,
        report: &game::MoveReport<Cell>,
        engine: &game::Game<BoardGraph>,
    ) -> MoveReport {
        let stabilization = report.stabilization();
        MoveReport {
            mover: report.mover().into(),
            vertex,
            placed: self.cells.snapshot(report.placed()),
            waves: stabilization
                .waves()
                .iter()
                .map(|wave| self.cells.wave(wave))
                .collect(),
            settling: stabilization.settling().into(),
            eliminated: report.eliminated().iter().map(|&p| p.into()).collect(),
            skipped: report.skipped().iter().map(|&p| p.into()).collect(),
            view: self.view_of(engine),
        }
    }

    /// The state of `engine`, a game of this setup.
    fn view_of(&self, engine: &game::Game<BoardGraph>) -> GameView {
        let board = engine.board();
        let status = match engine.status() {
            game::Status::ToMove { player, .. } => Status::ToMove {
                player: (*player).into(),
                legal: self.cells.vertices(&engine.legal_moves().collect()),
            },
            game::Status::Over { end, .. } => Status::Over { end: (*end).into() },
        };
        GameView {
            rows: self.setup.rows,
            cols: self.setup.cols,
            tiling: self.tiling,
            cells: self
                .cells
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
            players: self.cells.players(board),
            out: engine.out().map(Into::into).collect(),
            moves: number(engine.history().len()),
            status,
        }
    }

    /// What the player to move adding a chip at `vertex` does: the result to report and, if the
    /// move is allowed, the game after it. The game itself does not change. The errors are the
    /// engine's, in its order: once the game is over, every move is rejected as such.
    fn attempt(&self, vertex: Vertex) -> (PlayResult, Option<game::Game<BoardGraph>>) {
        let played = match (self.engine.status(), self.cells.cell(vertex)) {
            (game::Status::Over { .. }, _) => Err(game::MoveError::GameOver),
            (game::Status::ToMove { .. }, None) => Err(game::MoveError::NotAVertex),
            (game::Status::ToMove { .. }, Some(cell)) => self.engine.play(cell),
        };
        match played {
            Ok((engine, report)) => (
                PlayResult::Played {
                    report: Box::new(self.report(vertex, &report, &engine)),
                },
                Some(engine),
            ),
            Err(error) => (
                PlayResult::Rejected {
                    error: error.into(),
                },
                None,
            ),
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
        self.setup.clone()
    }

    /// The state of the game.
    #[must_use]
    pub fn view(&self) -> GameView {
        self.view_of(&self.engine)
    }

    /// The player to move adds a chip at `vertex`. If the move is allowed, the game moves on and
    /// the result reports what the move did; otherwise nothing changes. The errors are the
    /// engine's, in its order: once the game is over, every move is rejected as such.
    pub fn play(&mut self, vertex: Vertex) -> PlayResult {
        let (result, next) = self.attempt(vertex);
        if let Some(engine) = next {
            self.engine = engine;
        }
        result
    }

    /// What [`Game::play`] at `vertex` would return, without making the move: the game does not
    /// change. The UI previews a move with it (docs/design/reaction-preview.md).
    #[must_use]
    pub fn preview(&self, vertex: Vertex) -> PlayResult {
        self.attempt(vertex).0
    }

    /// The reaction that goes on after the game ended because its last move never ends: a
    /// cursor on the waves after the last one reported, from the board the game ended on. `None`
    /// unless the game ended so. Each call starts a fresh cursor, which gives the same waves.
    #[must_use]
    pub fn reaction(&self) -> Option<Reaction> {
        self.engine.reaction().map(|waves| Reaction {
            cells: self.cells.clone(),
            waves,
        })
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

    /// What `play(vertex)` would return, without making the move: the game does not change.
    ///
    /// # Errors
    ///
    /// If a value does not convert.
    #[wasm_bindgen(js_name = preview)]
    pub fn preview_js(&self, vertex: &Ts<Vertex>) -> Result<Ts<PlayResult>, JsError> {
        Ok(self.preview(vertex.to_rust()?).into_ts()?)
    }

    /// The reaction that goes on after the game ended because its last move never ends, if it
    /// did: a fresh cursor on its waves.
    #[wasm_bindgen(js_name = reaction)]
    #[must_use]
    pub fn reaction_js(&self) -> Option<Reaction> {
        self.reaction()
    }
}

/// The reaction after a game that ended because its last move never ends: a cursor on the waves
/// that follow the last one reported, computed one at a time by the engine
/// ([`chain_reaction_engine::game::Game::reaction`]). It holds one board, so it runs in constant
/// memory however long it is followed, and it holds no reference to its game, which may restart
/// meanwhile.
#[wasm_bindgen]
pub struct Reaction {
    cells: Cells,
    waves: stabilization::Waves<ConnectedGraph<BoardGraph>>,
}

/// The waves, in the interface's terms. The engine never ends them, but the type says it could:
/// the end of the iterator is the end of the reaction.
impl Iterator for Reaction {
    type Item = Wave;

    fn next(&mut self) -> Option<Wave> {
        self.waves.next().map(|wave| self.cells.wave(&wave))
    }
}

#[wasm_bindgen]
impl Reaction {
    /// The next wave, computed now; `undefined` once the reaction ends, which it never does.
    ///
    /// # Errors
    ///
    /// If a value does not convert.
    #[wasm_bindgen(js_name = next)]
    pub fn next_js(&mut self) -> Result<Option<Ts<Wave>>, JsError> {
        Ok(self.next().map(|wave| wave.into_ts()).transpose()?)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use proptest::prelude::*;
    use proptest::sample::Index;

    use super::{DEFAULT_SETUP, Game, Reaction, SETUP_LIMITS, horizon_limits, random_board};
    use crate::interface::{
        Board, BoardResult, Bounds, CellView, Content, End, EndRule, GameView, Hole, HorizonResult,
        MoveError, MoveReport, Outcome, PlayResult, Player, PlayerView, RestartResult, Settling,
        Setup, SetupError, Snapshot, Status, Tiling, Vertex,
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

    /// Whether two cells are adjacent on a tiling. On the square tiling, they are next to each
    /// other in a row or a column. On the hexagonal one, odd rows are shifted right by half a
    /// cell, and cells are adjacent when their centres are at distance one: in units of half a
    /// cell across and of a row down, a centre is at `(2c + r mod 2, r)`, and rows are `√3 / 2`
    /// cells apart, so the distance is one when `dx² + 3 dr² = 4`.
    fn adjacent(tiling: Tiling, a: &CellView, b: &CellView) -> bool {
        let (r1, c1, r2, c2) = (
            i64::from(a.row),
            i64::from(a.col),
            i64::from(b.row),
            i64::from(b.col),
        );
        match tiling {
            Tiling::Square => (r1 - r2).abs() + (c1 - c2).abs() == 1,
            Tiling::Hexagonal => {
                let (x1, x2) = (2 * c1 + r1 % 2, 2 * c2 + r2 % 2);
                (x1 - x2).pow(2) + 3 * (r1 - r2).pow(2) == 4
            }
        }
    }

    /// The vertices next to a cell of a `view`'s board: the cells of the board adjacent to it.
    /// A hole is not a cell, so it is no one's neighbour.
    fn neighbours(view: &GameView, cell: &CellView) -> Vec<usize> {
        view.cells
            .iter()
            .enumerate()
            .filter(|(_, other)| adjacent(view.tiling, cell, other))
            .map(|(index, _)| index)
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

    /// The result by the most chips: the player with strictly the most wins; a tie is a draw.
    fn most_chips(players: &[PlayerView]) -> Outcome {
        let most = players.iter().map(|p| p.chips).max().unwrap();
        let mut top = players.iter().filter(|p| p.chips == most);
        match (top.next(), top.next()) {
            (Some(winner), None) => Outcome::Won {
                player: winner.player,
            },
            (Some(_), Some(_)) | (None, None | Some(_)) => Outcome::Drawn,
        }
    }

    /// The report of a move by `mover` at `vertex` from `before` agrees with the rules, as far as
    /// the board goes: the chip is added; each wave fires exactly the unstable vertices, captures
    /// exactly the vertices that change owner, and ends where firing its vertices literally does;
    /// the waves stop at a stable board or once every vertex has fired, whichever comes first;
    /// every snapshot counts the players' chips; and the last leads to the view after the move.
    fn check_waves(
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
        Ok(())
    }

    /// The reaction of a game that is over, as `view` shows it, agrees with the rules: there is one
    /// exactly when the last move never ends; its waves go on from the board the game ended on,
    /// each firing exactly the unstable vertices, at least one, and ending where firing them
    /// literally does; the chips are kept, and every cell that holds chips is the mover's, so
    /// nothing is captured. It does not end: it gives `3n` waves, each checked.
    fn check_reaction(view: &GameView, reaction: Option<Reaction>) -> Result<(), TestCaseError> {
        let mover = match (&view.status, reaction.is_some()) {
            (
                Status::Over {
                    end: End::Endless { mover, .. },
                },
                true,
            ) => *mover,
            (
                Status::Over {
                    end: End::Endless { .. },
                },
                false,
            ) => {
                return Err(TestCaseError::fail("no reaction after an endless move"));
            }
            (Status::Over { .. } | Status::ToMove { .. }, has) => {
                prop_assert!(!has, "a reaction in a game that did not end so");
                return Ok(());
            }
        };
        let chips: u32 = view.players.iter().map(|p| p.chips).sum();
        let mut board = contents(view);
        let mut count = 0;
        for wave in reaction.into_iter().flatten().take(3 * view.cells.len()) {
            count += 1;
            let unstable = unstable(view, &board);
            prop_assert!(!unstable.is_empty(), "a wave fires no vertex");
            prop_assert_eq!(&wave.fired, &unstable);
            let next = fire(view, &board, &wave.fired);
            prop_assert_eq!(&wave.after.contents, &next);
            prop_assert_eq!(&wave.after.players, &chip_counts(view, &next));
            prop_assert_eq!(
                wave.after.players.iter().map(|p| p.chips).sum::<u32>(),
                chips
            );
            prop_assert!(
                next.iter()
                    .all(|&content| stack(content).is_none_or(|(owner, _)| owner == mover)),
                "a cell holds another player's chips"
            );
            prop_assert!(wave.captured.is_empty());
            board = next;
        }
        prop_assert_eq!(count, 3 * view.cells.len(), "the reaction ended");
        Ok(())
    }

    /// How the game ends after a move whose stabilization settles as `settling`, by `rule` alone,
    /// if it does: `after` is the view after the move, `have_moved` the players who have moved,
    /// the mover included, and `out` the players out.
    fn rule_end(
        rule: EndRule,
        settling: Settling,
        after: &GameView,
        mover: Player,
        have_moved: &BTreeSet<Player>,
        out: &[Player],
    ) -> Option<End> {
        let players: Vec<Player> = after.players.iter().map(|p| p.player).collect();
        let owners: Vec<Player> = after
            .players
            .iter()
            .filter(|p| p.chips > 0)
            .map(|p| p.player)
            .collect();
        let left: Vec<Player> = players
            .iter()
            .copied()
            .filter(|p| !out.contains(p))
            .collect();
        match (settling, rule) {
            (Settling::Endless, EndRule::Misere) => Some(End::Endless {
                winner: *players.iter().find(|&&p| p != mover).unwrap(),
                mover,
            }),
            (
                Settling::Endless,
                EndRule::Elimination
                | EndRule::MostChips
                | EndRule::OneOwner
                | EndRule::FixedHorizon { .. },
            ) => Some(End::Endless {
                winner: mover,
                mover,
            }),
            (Settling::Stable, EndRule::Elimination) => {
                (left.len() == 1).then(|| End::Eliminated { winner: left[0] })
            }
            (Settling::Stable, EndRule::OneOwner) => (have_moved.len() == players.len()
                && owners.len() == 1)
                .then(|| End::OneOwner { winner: owners[0] }),
            (Settling::Stable, EndRule::FixedHorizon { moves }) => {
                (after.moves == moves).then(|| End::Horizon {
                    outcome: most_chips(&after.players),
                })
            }
            (Settling::Stable, EndRule::MostChips | EndRule::Misere) => None,
        }
    }

    /// The report of a move by `mover` from `before`, in a game ending by `rule` in which the
    /// players `played` have moved before, agrees with the rules, as far as the players go:
    ///
    /// - under Elimination, after a move that ends, the players out are those who have moved
    ///   and own no chips (and those out before), and the move put out the new ones; under the
    ///   other rules nobody is out;
    /// - the game is over exactly when the rule says (an endless stabilization, won by its mover
    ///   or under Misère by the other player; the last player left; one owner of every chip once
    ///   all have moved; the horizon reached, by the most chips; nobody able to add a chip);
    /// - otherwise the players skipped are those after the mover, passing over the players who
    ///   are out, who may not add a chip, up to the next player.
    fn check_turn(
        before: &GameView,
        rule: EndRule,
        played: &BTreeSet<Player>,
        mover: Player,
        report: &MoveReport,
    ) -> Result<(), TestCaseError> {
        let after = &report.view;
        let board = contents(after);
        let players: Vec<Player> = before.players.iter().map(|p| p.player).collect();
        let have_moved: BTreeSet<Player> = played.iter().copied().chain([mover]).collect();
        let owns_none = |player: Player| {
            after
                .players
                .iter()
                .any(|p| p.player == player && p.chips == 0)
        };
        let out: Vec<Player> = match (rule, report.settling) {
            (EndRule::Elimination, Settling::Stable) => players
                .iter()
                .copied()
                .filter(|p| before.out.contains(p) || (have_moved.contains(p) && owns_none(*p)))
                .collect(),
            (EndRule::Elimination, Settling::Endless) => before.out.clone(),
            (
                EndRule::MostChips
                | EndRule::OneOwner
                | EndRule::FixedHorizon { .. }
                | EndRule::Misere,
                Settling::Stable | Settling::Endless,
            ) => Vec::new(),
        };
        prop_assert_eq!(&report.view.out, &out);
        let eliminated: Vec<Player> = out
            .iter()
            .copied()
            .filter(|p| !before.out.contains(p))
            .collect();
        prop_assert_eq!(&report.eliminated, &eliminated);

        let expected = rule_end(rule, report.settling, after, mover, &have_moved, &out);

        let order: Vec<Player> = players
            .iter()
            .copied()
            .cycle()
            .skip_while(|&p| p != mover)
            .skip(1)
            .take(players.len())
            .filter(|p| !out.contains(p))
            .collect();
        match (expected, &report.view.status) {
            (Some(expected), Status::Over { end }) => {
                prop_assert_eq!(*end, expected);
                prop_assert!(report.skipped.is_empty());
            }
            (Some(expected), Status::ToMove { .. }) => {
                return Err(TestCaseError::fail(format!(
                    "the game goes on after {expected:?}"
                )));
            }
            (None, Status::ToMove { player, .. }) => {
                let skipped = report.skipped.len();
                prop_assert_eq!(&order[..skipped], &report.skipped[..]);
                prop_assert_eq!(order[skipped], *player);
                prop_assert!(may_add(&board, *player));
                for &p in &report.skipped {
                    prop_assert!(!may_add(&board, p));
                }
            }
            (None, Status::Over { end }) => {
                for &p in &order {
                    prop_assert!(!may_add(&board, p));
                }
                prop_assert_eq!(
                    *end,
                    End::NoOneCanPlace {
                        outcome: most_chips(&after.players)
                    }
                );
            }
        }
        Ok(())
    }

    /// The holes of a board, as positions in the full grid.
    fn holes(board: &Board) -> Vec<u32> {
        match board {
            Board::Classic | Board::Hexagon => Vec::new(),
            Board::Holes { cells } => cells.iter().map(|&Hole(v)| v).collect(),
        }
    }

    /// The boards of a size: classic, hexagonal, or random.
    pub(crate) fn boards(rows: u32, cols: u32) -> impl Strategy<Value = Board> {
        prop_oneof![
            Just(Board::Classic),
            Just(Board::Hexagon),
            any::<u32>().prop_map(move |seed| match random_board(rows, cols, seed) {
                BoardResult::Board { board } => board,
                BoardResult::Rejected { error } => panic!("no random board: {error:?}"),
            }),
        ]
    }

    #[test]
    fn the_default_setup_starts_a_game() {
        let game = Game::new().unwrap();
        assert_eq!(game.setup(), DEFAULT_SETUP);
    }

    /// One setup for each reason a setup can be rejected, with the error the interface gives:
    /// the protocol's reason, and for a bound, the values allowed. `check_rejection` checks the
    /// errors of any setup; this makes sure that each is met. `TooFewPlayers` cannot be: the
    /// limits allow two players or more.
    #[test]
    fn each_rejection_is_converted() {
        let setup = |rows, cols, players, board, end_rule| Setup {
            rows,
            cols,
            players,
            board,
            end_rule,
        };
        let holes = |cells: &[u32]| Board::Holes {
            cells: cells.iter().copied().map(Hole).collect(),
        };
        let horizon = |moves| EndRule::FixedHorizon { moves };
        let (classic, elimination) = (Board::Classic, EndRule::Elimination);
        let cases = [
            (
                setup(1, 6, 2, classic.clone(), elimination),
                SetupError::RowsOutOfRange {
                    allowed: Bounds { min: 2, max: 12 },
                },
            ),
            (
                setup(6, 13, 2, classic.clone(), elimination),
                SetupError::ColsOutOfRange {
                    allowed: Bounds { min: 2, max: 12 },
                },
            ),
            (
                setup(6, 6, 7, classic.clone(), elimination),
                SetupError::PlayersOutOfRange {
                    allowed: Bounds { min: 2, max: 6 },
                },
            ),
            (
                setup(2, 2, 2, holes(&[0, 1, 2]), elimination),
                SetupError::TooFewVertices,
            ),
            // Cells 0 and 3 are adjacent, and so are 2 and 5, but neither pair touches the other.
            (
                setup(2, 3, 2, holes(&[1, 4]), elimination),
                SetupError::Disconnected,
            ),
            (
                setup(2, 2, 2, holes(&[4]), elimination),
                SetupError::HoleOutOfRange,
            ),
            (
                setup(2, 2, 2, holes(&[1, 0]), elimination),
                SetupError::HolesOutOfOrder,
            ),
            (
                setup(2, 2, 2, holes(&[1, 1]), elimination),
                SetupError::HolesOutOfOrder,
            ),
            (
                setup(6, 6, 3, classic.clone(), EndRule::Misere),
                SetupError::MisereNeedsTwoPlayers,
            ),
            (
                setup(6, 6, 2, classic.clone(), EndRule::OneOwner),
                SetupError::OneOwnerNeedsThreePlayers,
            ),
            // The 2 × 2 grid has 4 cells with 2 neighbours each: its longest game has
            // 8 − 4 + 1 = 5 moves.
            (
                setup(2, 2, 2, classic.clone(), horizon(0)),
                SetupError::HorizonOutOfRange {
                    allowed: Bounds { min: 1, max: 5 },
                },
            ),
            (
                setup(2, 2, 2, classic, horizon(6)),
                SetupError::HorizonOutOfRange {
                    allowed: Bounds { min: 1, max: 5 },
                },
            ),
        ];
        for (setup, error) in cases {
            let mut game = Game::new().unwrap();
            assert_eq!(
                game.restart(setup.clone()),
                RestartResult::Rejected { error },
                "{setup:?}"
            );
        }
    }

    /// Every end rule, with horizons from 0 to past the longest game on the largest board.
    fn end_rules() -> impl Strategy<Value = EndRule> {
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
    pub(crate) fn any_setups() -> impl Strategy<Value = Setup> {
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
                    any::<u32>().prop_map(move |seed| match random_board(rows, cols, seed) {
                        BoardResult::Board { board } => board,
                        BoardResult::Rejected { .. } => Board::Classic,
                    }),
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

    /// Why the rules reject `setup`, as far as the interface's error says: each error holds only
    /// for the setups it names, and the bounds it carries are the values allowed (for a horizon,
    /// those `horizon_limits` gives). Which reason comes first is the protocol's to decide.
    fn check_rejection(setup: &Setup, error: SetupError) -> Result<(), TestCaseError> {
        let within = |Bounds { min, max }: Bounds, n: u32| (min..=max).contains(&n);
        let holes = holes(&setup.board);
        let with_holes = matches!(setup.board, Board::Holes { .. });
        match error {
            SetupError::RowsOutOfRange { allowed } => {
                prop_assert_eq!(allowed, SETUP_LIMITS.rows);
                prop_assert!(!within(allowed, setup.rows));
            }
            SetupError::ColsOutOfRange { allowed } => {
                prop_assert_eq!(allowed, SETUP_LIMITS.cols);
                prop_assert!(!within(allowed, setup.cols));
            }
            SetupError::PlayersOutOfRange { allowed } => {
                prop_assert_eq!(allowed, SETUP_LIMITS.players);
                prop_assert!(!within(allowed, setup.players));
            }
            SetupError::HolesOutOfOrder => {
                prop_assert!(holes.windows(2).any(|pair| pair[0] >= pair[1]));
            }
            SetupError::HoleOutOfRange => {
                prop_assert!(holes.iter().any(|&hole| hole >= setup.rows * setup.cols));
            }
            // A classic or hexagonal board within the limits has four cells or more, connected.
            SetupError::TooFewVertices | SetupError::Disconnected => prop_assert!(with_holes),
            // The limits allow two players or more.
            SetupError::TooFewPlayers => {
                return Err(TestCaseError::fail("too few players within the limits"));
            }
            SetupError::MisereNeedsTwoPlayers => {
                prop_assert_eq!(setup.end_rule, EndRule::Misere);
                prop_assert!(setup.players > 2);
            }
            SetupError::OneOwnerNeedsThreePlayers => {
                prop_assert_eq!(setup.end_rule, EndRule::OneOwner);
                prop_assert!(setup.players < 3);
            }
            SetupError::HorizonOutOfRange { allowed } => {
                let EndRule::FixedHorizon { moves } = setup.end_rule else {
                    return Err(TestCaseError::fail("a horizon error without a horizon"));
                };
                prop_assert!(!within(allowed, moves));
                let HorizonResult::Allowed {
                    moves: expected, ..
                } = horizon_limits(setup.rows, setup.cols, setup.board.clone())
                else {
                    return Err(TestCaseError::fail("a horizon error on a rejected board"));
                };
                prop_assert_eq!(allowed, expected);
                for moves in [allowed.min, allowed.max] {
                    let setup = Setup {
                        end_rule: EndRule::FixedHorizon { moves },
                        ..setup.clone()
                    };
                    prop_assert!(
                        matches!(
                            Game::new().unwrap().restart(setup),
                            RestartResult::Started { .. }
                        ),
                        "an allowed horizon is rejected"
                    );
                }
            }
        }
        Ok(())
    }

    proptest! {
        /// A setup is accepted exactly when the protocol accepts it, and otherwise rejected for the
        /// protocol's reason; each error holds for the setup it is given for, with the allowed
        /// values (`check_rejection`). An accepted setup is within the limits, with a rule its
        /// players allow; and a rejected setup leaves the game in progress alone.
        #[test]
        fn setups_are_accepted_within_the_limits(setup in any_setups()) {
            let mut game = Game::new().unwrap();
            let before = game.view();
            let protocol = chain_reaction_protocol::grid::Rules::new(setup.clone().into());
            match game.restart(setup.clone()) {
                RestartResult::Started { view } => {
                    prop_assert!(protocol.is_ok());
                    let within = |Bounds { min, max }: Bounds, n: u32| (min..=max).contains(&n);
                    prop_assert!(within(SETUP_LIMITS.rows, setup.rows));
                    prop_assert!(within(SETUP_LIMITS.cols, setup.cols));
                    prop_assert!(within(SETUP_LIMITS.players, setup.players));
                    prop_assert!(setup.end_rule != EndRule::Misere || setup.players == 2);
                    prop_assert!(setup.end_rule != EndRule::OneOwner || setup.players >= 3);
                    prop_assert_eq!(game.setup(), setup);
                    prop_assert_eq!(view, game.view());
                }
                RestartResult::Rejected { error } => {
                    prop_assert_eq!(Some(error), protocol.err().map(SetupError::from));
                    check_rejection(&setup, error)?;
                    prop_assert_eq!(game.view(), before);
                }
            }
        }

        /// A preview is the move it previews, and changes nothing: in random games on every kind
        /// of board, at every turn and once the game is over, previewing a vertex (on the board
        /// or not, legal or not) leaves the game's view as it was, and returns exactly what
        /// playing that vertex returns in the same game, replayed from its setup and moves.
        #[test]
        fn a_preview_is_the_move_it_previews(
            (rows, cols, board) in (2u32..=4, 2u32..=4).prop_flat_map(|(rows, cols)| {
                (Just(rows), Just(cols), boards(rows, cols))
            }),
            players in 2u32..=3,
            elimination in any::<bool>(),
            turns in proptest::collection::vec((any::<Index>(), any::<Index>()), 1..24),
        ) {
            let end_rule = if elimination { EndRule::Elimination } else { EndRule::MostChips };
            let setup = Setup { rows, cols, players, board, end_rule };
            let mut game = Game::new().unwrap();
            let RestartResult::Started { view } = game.restart(setup.clone()) else {
                return Err(TestCaseError::fail("a setup within the limits is rejected"));
            };
            let cells = view.cells.len();
            let mut history = Vec::new();
            for (probe, choice) in &turns {
                let before = game.view();
                // One more than the cells: a vertex off the board.
                let probed = Vertex(u32::try_from(probe.index(cells + 1)).unwrap());
                let previewed = game.preview(probed);
                prop_assert_eq!(&game.view(), &before);
                let mut twin = Game::new().unwrap();
                let restarted = matches!(twin.restart(setup.clone()), RestartResult::Started { .. });
                prop_assert!(restarted, "the setup is rejected again");
                for &vertex in &history {
                    let replayed = matches!(twin.play(vertex), PlayResult::Played { .. });
                    prop_assert!(replayed, "a move of the history is rejected");
                }
                prop_assert_eq!(&previewed, &twin.play(probed));

                let Status::ToMove { legal, .. } = before.status else {
                    break;
                };
                let vertex = legal[choice.index(legal.len())];
                let previewed = game.preview(vertex);
                prop_assert_eq!(previewed, game.play(vertex));
                history.push(vertex);
            }
        }

        /// Through the interface, in random games on every kind of board and under every end
        /// rule: the cells are the cells of the rectangle that are not holes, laid out in
        /// row-major order, with their number of neighbours as threshold; the horizons allowed
        /// run up to `2m − n + 1`; the view counts the players' chips and the moves made (one
        /// more after each move, none after a rejected one); a vertex is legal exactly when it is
        /// empty or the mover's, and every other vertex is rejected as another player's; every
        /// report agrees with the rules (`check_waves`, `check_turn`) and leads to the game's view;
        /// there is a reaction only once the game is over, which agrees with the rules
        /// (`check_reaction`); and once the game is over, every move is rejected as such.
        #[test]
        fn random_games_through_the_interface(
            (rows, cols, board) in (2u32..=5, 2u32..=5).prop_flat_map(|(rows, cols)| {
                (Just(rows), Just(cols), boards(rows, cols))
            }),
            players in 2u32..=4,
            rule in 0usize..5,
            horizon in any::<Index>(),
            choices in proptest::collection::vec(any::<Index>(), 1..32),
        ) {
            let mut game = Game::new().unwrap();
            let setup = |end_rule| Setup { rows, cols, players, board: board.clone(), end_rule };
            let RestartResult::Started { view } = game.restart(setup(EndRule::MostChips)) else {
                return Err(TestCaseError::fail("a setup within the limits is rejected"));
            };
            prop_assert_eq!(
                view.tiling,
                if board == Board::Hexagon { Tiling::Hexagonal } else { Tiling::Square }
            );
            let holes = holes(&board);
            let expected: Vec<(u32, u32)> = (0..rows)
                .flat_map(|row| (0..cols).map(move |col| (row, col)))
                .filter(|&(row, col)| !holes.contains(&(row * cols + col)))
                .collect();
            let laid_out: Vec<(u32, u32)> = view.cells.iter().map(|cell| (cell.row, cell.col)).collect();
            prop_assert_eq!(laid_out, expected);
            let cells = u32::try_from(view.cells.len()).unwrap();
            let degrees: u32 = view.cells.iter().map(|cell| cell.threshold).sum();
            let longest = degrees - cells + 1;
            prop_assert_eq!(
                horizon_limits(rows, cols, board.clone()),
                HorizonResult::Allowed {
                    moves: Bounds { min: 1, max: longest },
                    suggested: cells.min(longest),
                }
            );

            let end_rule = match rule {
                0 => EndRule::Elimination,
                1 => EndRule::MostChips,
                2 if players == 2 => EndRule::Misere,
                2 => EndRule::OneOwner,
                _ => EndRule::FixedHorizon {
                    moves: 1 + u32::try_from(horizon.index(usize::try_from(longest).unwrap())).unwrap(),
                },
            };
            let RestartResult::Started { view } = game.restart(setup(end_rule)) else {
                return Err(TestCaseError::fail("an allowed end rule is rejected"));
            };
            prop_assert_eq!(
                view.players.iter().map(|p| p.player).collect::<Vec<_>>(),
                (0..players).map(Player).collect::<Vec<_>>()
            );
            prop_assert_eq!(view.moves, 0);
            prop_assert!(view.out.is_empty());
            let mut view = view;
            let mut moved = BTreeSet::new();
            for choice in choices.iter().cycle() {
                for (index, cell) in (0u32..).zip(&view.cells) {
                    prop_assert_eq!(cell.vertex, Vertex(index));
                    prop_assert_eq!(cell.threshold, u32::try_from(neighbours(&view, cell).len()).unwrap());
                }
                prop_assert_eq!(&view.players, &chip_counts(&view, &contents(&view)));

                let Status::ToMove { player, legal } = view.status.clone() else {
                    check_reaction(&view, game.reaction())?;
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
                prop_assert!(game.reaction().is_none(), "a reaction in a game in progress");

                let vertex = legal[choice.index(legal.len())];
                let PlayResult::Played { report } = game.play(vertex) else {
                    return Err(TestCaseError::fail("a legal vertex is rejected"));
                };
                check_waves(&view, player, vertex, &report)?;
                check_turn(&view, end_rule, &moved, player, &report)?;
                moved.insert(player);
                prop_assert_eq!(&report.view, &game.view());
                prop_assert_eq!(report.view.moves, view.moves + 1);
                view = report.view;
            }
        }

        /// A random board is what the protocol's generator gives, and there is none outside the
        /// limits; a board the protocol rejects allows no horizon, for the same reason.
        #[test]
        fn random_boards_and_horizons_follow_the_protocol(
            rows in 0u32..16,
            cols in 0u32..16,
            seed in any::<u32>(),
        ) {
            let expected = chain_reaction_protocol::random::random_board(rows, cols, seed);
            match (random_board(rows, cols, seed), expected) {
                (BoardResult::Board { board }, Ok(expected)) => {
                    prop_assert_eq!(chain_reaction_protocol::grid::Board::from(board), expected);
                }
                (BoardResult::Rejected { error }, Err(expected)) => {
                    prop_assert_eq!(error, expected.into());
                    prop_assert_eq!(
                        horizon_limits(rows, cols, Board::Classic),
                        HorizonResult::Rejected { error }
                    );
                }
                (got, expected) => {
                    return Err(TestCaseError::fail(format!("{got:?} for {expected:?}")));
                }
            }
        }
    }
}
