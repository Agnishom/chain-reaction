//! A game: its setup and its history, with the status derived from them.
//!
//! The players take turns, in order, to add a chip at a vertex that is empty or their own, and
//! the board is then stabilized (`preamble.md`). The setup's [`EndRule`] decides when the game
//! ends and who wins (`docs/design/end-rules.md`). After a move:
//!
//! 1. If the stabilization never ends, the game ends ([`End::Endless`]). Its mover wins, except
//!    under [`EndRule::Misere`], where the other player wins.
//! 2. Under [`EndRule::Elimination`], every player who owns no chips and has made a move is out
//!    from then on. A player who has not moved yet is never out. If only one player is left, they
//!    win ([`End::Eliminated`]).
//! 3. Under [`EndRule::OneOwner`], once every player has moved, the game ends as soon as one
//!    player owns every chip; that player wins ([`End::OneOwner`]). Nobody is ever out, so a
//!    player with no chips may add one again at an empty vertex.
//! 4. Under [`EndRule::FixedHorizon`], the game ends after its `h`-th move, won by the player
//!    with the most chips, or drawn on a tie ([`End::Horizon`]). The steps apply in order, so if
//!    the `h`-th move itself never ends, the game ends by step 1 ([`End::Endless`], won by its
//!    mover), not by the horizon.
//! 5. Otherwise the next player is the first one in turn order after the mover who is not out
//!    and may add a chip somewhere; the players passed over who are not out are skipped. If
//!    nobody may, the game ends, won by the player with the most chips, or drawn on a tie
//!    ([`End::NoOneCanPlace`]).
//!
//! [`EndRule::MostChips`] has no end of its own: only 1 and 5 apply. [`EndRule::Misere`] is Most
//! chips with the winner of 1 swapped.
//!
//! Only the mover's chips move during a stabilization, so the other players' chip counts can only
//! fall: whether a player is put out during the stabilization or after it makes no difference.
//! The mover of a move whose stabilization ends owns a chip afterwards (the one added, or one sent
//! by the last wave), so the mover is never out after their own move, and the next turn (or the
//! end) is well defined.
//!
//! **The turn bound.** A game ends after at most `2m − n + 1` moves on a graph with `n` vertices
//! and `m` edges ([`longest_game`]): a stable board holds at most `2m − n` chips, a move adds one
//! chip and a stabilization that ends keeps their number, so at most `2m − n` moves end in a
//! stable board (Lean: `Board.Plays.length_add_card_le`), and after them every move never ends
//! (`Board.Plays.diverges_addChip`, both in `theory/ChainReaction/Game.lean`). These theorems are
//! about `Board.Plays`, sequences of legal moves by any players in any order, with no end rule:
//! they were stated for the Most chips rule, but hold under every rule here, since each rule only
//! skips players or ends a game earlier. The Lean theory formalizes no rule's winner yet.

use std::collections::BTreeSet;

use crate::board::{AddChipError, Board, Placed, Stable};
use crate::graph::{ConnectedGraph, Graph};
use crate::player::{Player, Players};
use crate::stabilization::{self, Settling, Stabilization, Waves};

/// When a game ends, and who wins, as in the [module documentation](self).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EndRule {
    /// A player who owns no chips once they have moved is out; the last player left wins.
    #[default]
    Elimination,
    /// Nobody is put out; when nobody can add a chip, the player with the most chips wins.
    MostChips,
    /// Once every player has moved, the game ends as soon as one player owns every chip. For
    /// three or more players: with two it would be [`EndRule::Elimination`].
    OneOwner,
    /// The game ends after a fixed number of moves, `h`, from 1 to [`longest_game`]; the player
    /// with the most chips wins.
    FixedHorizon {
        /// The number of moves, `h`.
        moves: usize,
    },
    /// Most chips, except that the mover of a stabilization that never ends loses. For two
    /// players only.
    Misere,
}

/// The number of moves of the longest game on `graph`: `2m − n + 1`, for `n` vertices and `m`
/// edges (see the [module documentation](self)). At least 1.
#[must_use]
pub fn longest_game<G: Graph>(graph: &ConnectedGraph<G>) -> usize {
    // The degrees sum to `2m`, and each is at least 1 on a connected graph with two or more
    // vertices, so the sum is at least `n`.
    let degrees: usize = graph.vertices().map(|v| graph.degree(v)).sum();
    degrees.saturating_sub(graph.vertices().count()) + 1
}

/// What a game is played on, by whom, and how it ends. Only [`Setup::new`] creates one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup<G> {
    graph: ConnectedGraph<G>,
    players: Players,
    end_rule: EndRule,
}

/// Why an end rule is not allowed for a setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupError {
    /// Misère is for two players only.
    MisereNeedsTwoPlayers,
    /// One owner is for three or more players.
    OneOwnerNeedsThreePlayers,
    /// A fixed horizon is from 1 to `longest` moves.
    HorizonOutOfRange {
        /// The greatest horizon allowed: [`longest_game`] on the graph.
        longest: usize,
    },
}

impl<G: Graph> Setup<G> {
    /// A game on `graph`, by `players`, that ends by `end_rule`.
    ///
    /// # Errors
    ///
    /// If the end rule is Misère and there are more than two players, One owner and there are
    /// only two, or a fixed horizon outside 1 to [`longest_game`] moves.
    pub fn new(
        graph: ConnectedGraph<G>,
        players: Players,
        end_rule: EndRule,
    ) -> Result<Self, SetupError> {
        let count = players.all().count();
        let longest = longest_game(&graph);
        match end_rule {
            EndRule::Misere if count > 2 => Err(SetupError::MisereNeedsTwoPlayers),
            EndRule::OneOwner if count < 3 => Err(SetupError::OneOwnerNeedsThreePlayers),
            EndRule::FixedHorizon { moves } if !(1..=longest).contains(&moves) => {
                Err(SetupError::HorizonOutOfRange { longest })
            }
            EndRule::Elimination
            | EndRule::MostChips
            | EndRule::OneOwner
            | EndRule::FixedHorizon { .. }
            | EndRule::Misere => Ok(Self {
                graph,
                players,
                end_rule,
            }),
        }
    }
}

impl<G> Setup<G> {
    /// The graph.
    #[must_use]
    pub fn graph(&self) -> &ConnectedGraph<G> {
        &self.graph
    }

    /// The players.
    #[must_use]
    pub fn players(&self) -> Players {
        self.players
    }

    /// The end rule.
    #[must_use]
    pub fn end_rule(&self) -> EndRule {
        self.end_rule
    }
}

/// The result of a game that is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The player won.
    Won(Player),
    /// Nobody won.
    Drawn,
}

/// Why a game ended, and its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The last move's stabilization never ends. Its mover wins, except under Misère, where the
    /// other player does.
    Endless {
        /// The winner.
        winner: Player,
        /// The mover of the last move.
        mover: Player,
    },
    /// No player may add a chip anywhere; the player with the most chips wins.
    NoOneCanPlace {
        /// Who won, if anyone.
        outcome: Outcome,
    },
    /// Elimination: every other player is out, and the last player left wins.
    Eliminated {
        /// The last player left.
        winner: Player,
    },
    /// One owner: every player has moved, and one owns every chip, who wins.
    OneOwner {
        /// The owner of every chip.
        winner: Player,
    },
    /// Fixed horizon: the last move was made; the player with the most chips wins.
    Horizon {
        /// Who won, if anyone.
        outcome: Outcome,
    },
}

impl End {
    /// The result of the game, whatever the reason it ended.
    #[must_use]
    pub fn outcome(self) -> Outcome {
        match self {
            Self::Endless { winner, .. }
            | Self::Eliminated { winner }
            | Self::OneOwner { winner } => Outcome::Won(winner),
            Self::NoOneCanPlace { outcome } | Self::Horizon { outcome } => outcome,
        }
    }
}

/// The status of a game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status<V> {
    /// `player` is to add a chip to the stable board `position`.
    ToMove {
        /// The player to move.
        player: Player,
        /// The board.
        position: Stable<V>,
    },
    /// The game is over.
    Over {
        /// Why the game ended, and who won.
        end: End,
        /// The board the game ended on; not stable if the last stabilization never ends.
        board: Board<V>,
    },
}

/// Why a move is not allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveError {
    /// The game is over.
    GameOver,
    /// The vertex is not a vertex of the graph.
    NotAVertex,
    /// The vertex holds chips of another player.
    OccupiedByOther {
        /// The other player.
        owner: Player,
    },
}

impl From<AddChipError> for MoveError {
    fn from(error: AddChipError) -> Self {
        match error {
            AddChipError::NotAVertex => Self::NotAVertex,
            AddChipError::OccupiedByOther { owner } => Self::OccupiedByOther { owner },
        }
    }
}

/// A move of a history that is not allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplayError {
    /// The position of the move in the history, from 0.
    pub index: usize,
    /// Why it is not allowed.
    pub error: MoveError,
}

/// What a move did: the chip added, the stabilization, the players it put out, and the players
/// skipped after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveReport<V> {
    placed: Placed<V>,
    stabilization: Stabilization<V>,
    eliminated: Vec<Player>,
    skipped: Vec<Player>,
}

impl<V> MoveReport<V> {
    /// The player who moved.
    #[must_use]
    pub fn mover(&self) -> Player {
        self.placed.mover()
    }

    /// The vertex at which the chip was added.
    #[must_use]
    pub fn vertex(&self) -> &V {
        self.placed.vertex()
    }

    /// The board just after the chip was added, before any vertex fired.
    #[must_use]
    pub fn placed(&self) -> &Board<V> {
        self.placed.board()
    }

    /// The stabilization that followed.
    #[must_use]
    pub fn stabilization(&self) -> &Stabilization<V> {
        &self.stabilization
    }

    /// The players the move put out, in turn order. Empty except under Elimination.
    #[must_use]
    pub fn eliminated(&self) -> &[Player] {
        &self.eliminated
    }

    /// The players skipped before the next turn, in turn order: those after the mover who are not
    /// out and may not add a chip anywhere, up to the next player who may. Empty if the game is
    /// over.
    #[must_use]
    pub fn skipped(&self) -> &[Player] {
        &self.skipped
    }
}

/// A game of Chain Reaction: a setup and the moves made, with the status they lead to.
///
/// Only [`Game::new`], [`Game::play`] and [`Game::replay`] build one, so the status, and who has
/// moved and who is out, are always what the history leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game<G: Graph> {
    setup: Setup<G>,
    history: Vec<G::Vertex>,
    /// The players who have made a move.
    moved: BTreeSet<Player>,
    /// The players who are out: always empty except under Elimination.
    out: BTreeSet<Player>,
    status: Status<G::Vertex>,
}

/// The state after a move, other than its history.
struct Next<V> {
    out: BTreeSet<Player>,
    eliminated: Vec<Player>,
    skipped: Vec<Player>,
    status: Status<V>,
}

impl<G: Graph + Clone> Game<G> {
    /// A game with no moves yet: the first player is to move on the empty board.
    #[must_use]
    pub fn new(setup: Setup<G>) -> Self {
        let player = setup.players.first();
        Self {
            setup,
            history: Vec::new(),
            moved: BTreeSet::new(),
            out: BTreeSet::new(),
            status: Status::ToMove {
                player,
                position: Stable::empty(),
            },
        }
    }

    /// The game reached by playing `moves` in order from the start.
    ///
    /// # Errors
    ///
    /// If a move is not allowed: the first such move, and why.
    pub fn replay(
        setup: Setup<G>,
        moves: impl IntoIterator<Item = G::Vertex>,
    ) -> Result<Self, ReplayError> {
        moves
            .into_iter()
            .enumerate()
            .try_fold(Self::new(setup), |game, (index, v)| {
                game.play(v)
                    .map(|(game, _)| game)
                    .map_err(|error| ReplayError { index, error })
            })
    }

    /// The player to move adds a chip at `v`; returns the game after the move, and what the move
    /// did.
    ///
    /// # Errors
    ///
    /// If the game is over, `v` is not a vertex of the graph, or `v` holds another player's
    /// chips.
    pub fn play(&self, v: G::Vertex) -> Result<(Self, MoveReport<G::Vertex>), MoveError> {
        let (mover, position) = match &self.status {
            Status::ToMove { player, position } => (*player, position),
            Status::Over { .. } => return Err(MoveError::GameOver),
        };
        let placed = position.add_chip(&self.setup.graph, mover, v)?;
        let stabilization = stabilization::stabilize(&self.setup.graph, &placed);
        let history: Vec<G::Vertex> = self.history.iter().copied().chain([v]).collect();
        let have_moved: BTreeSet<Player> = self.moved.iter().copied().chain([mover]).collect();
        let next = match stabilization.settling() {
            Settling::Stable(stable) => {
                self.settled(mover, stable.clone(), &have_moved, history.len())
            }
            Settling::Endless(board) => Next {
                out: self.out.clone(),
                eliminated: Vec::new(),
                skipped: Vec::new(),
                status: Status::Over {
                    end: End::Endless {
                        winner: self.endless_winner(mover),
                        mover,
                    },
                    board: board.clone(),
                },
            },
        };
        let game = Self {
            setup: self.setup.clone(),
            history,
            moved: have_moved,
            out: next.out,
            status: next.status,
        };
        let report = MoveReport {
            placed,
            stabilization,
            eliminated: next.eliminated,
            skipped: next.skipped,
        };
        Ok((game, report))
    }

    /// The winner of a game whose last move, by `mover`, never ends: the mover, or under Misère
    /// the other player, who is the next in turn order since there are two.
    fn endless_winner(&self, mover: Player) -> Player {
        match self.setup.end_rule {
            EndRule::Misere => self.setup.players.next(mover),
            EndRule::Elimination
            | EndRule::MostChips
            | EndRule::OneOwner
            | EndRule::FixedHorizon { .. } => mover,
        }
    }

    /// The state after the move numbered `length` (from 1), by `mover`, which ends on
    /// `position`, when the players `have_moved` have moved: steps 2 to 5 of the module
    /// documentation.
    fn settled(
        &self,
        mover: Player,
        position: Stable<G::Vertex>,
        have_moved: &BTreeSet<Player>,
        length: usize,
    ) -> Next<G::Vertex> {
        let players = self.setup.players;
        let board = position.board();
        let eliminated: Vec<Player> = match self.setup.end_rule {
            EndRule::Elimination => players
                .all()
                .filter(|p| {
                    !self.out.contains(p) && have_moved.contains(p) && board.chips_of(*p) == 0
                })
                .collect(),
            EndRule::MostChips
            | EndRule::OneOwner
            | EndRule::FixedHorizon { .. }
            | EndRule::Misere => Vec::new(),
        };
        let out: BTreeSet<Player> = self.out.iter().chain(&eliminated).copied().collect();
        let end = match self.setup.end_rule {
            EndRule::Elimination => {
                last_left(players, &out).map(|winner| End::Eliminated { winner })
            }
            EndRule::OneOwner => players
                .all()
                .all(|p| have_moved.contains(&p))
                .then(|| sole_owner(board))
                .flatten()
                .map(|winner| End::OneOwner { winner }),
            EndRule::FixedHorizon { moves: horizon } => (length == horizon).then(|| End::Horizon {
                outcome: most_chips(players, board),
            }),
            EndRule::MostChips | EndRule::Misere => None,
        };
        let (status, skipped) = if let Some(end) = end {
            let board = board.clone();
            (Status::Over { end, board }, Vec::new())
        } else {
            self.next_turn(mover, position, &out)
        };
        Next {
            out,
            eliminated,
            skipped,
            status,
        }
    }

    /// The status after a move of `mover` that ends on `position` with `out` out, and the players
    /// skipped.
    fn next_turn(
        &self,
        mover: Player,
        position: Stable<G::Vertex>,
        out: &BTreeSet<Player>,
    ) -> (Status<G::Vertex>, Vec<Player>) {
        let players = self.setup.players;
        let in_order = || players.after(mover).filter(|p| !out.contains(p));
        let may_add = |p: Player| position.legal_moves(&self.setup.graph, p).next().is_some();
        match in_order().find(|&p| may_add(p)) {
            Some(player) => {
                let skipped = in_order().take_while(|&p| p != player).collect();
                (Status::ToMove { player, position }, skipped)
            }
            None => (
                Status::Over {
                    end: End::NoOneCanPlace {
                        outcome: most_chips(players, position.board()),
                    },
                    board: position.board().clone(),
                },
                Vec::new(),
            ),
        }
    }

    /// The setup.
    #[must_use]
    pub fn setup(&self) -> &Setup<G> {
        &self.setup
    }

    /// The moves made, in order.
    #[must_use]
    pub fn history(&self) -> &[G::Vertex] {
        &self.history
    }

    /// The status.
    #[must_use]
    pub fn status(&self) -> &Status<G::Vertex> {
        &self.status
    }

    /// The players who are out, in turn order. None except under Elimination.
    pub fn out(&self) -> impl Iterator<Item = Player> + '_ {
        self.out.iter().copied()
    }

    /// The current board.
    #[must_use]
    pub fn board(&self) -> &Board<G::Vertex> {
        match &self.status {
            Status::ToMove { position, .. } => position.board(),
            Status::Over { board, .. } => board,
        }
    }

    /// The reaction that goes on after the game ended because its last stabilization never ends:
    /// the waves that follow the board the game ended on, the last reported one, fired lazily
    /// one at a time. `None` unless the game ended so ([`End::Endless`]).
    ///
    /// The iterator never ends: every vertex fired during the stabilization, so it never ends
    /// (Lean: `diverges_iff_exists_legal_forall_mem` in `theory/ChainReaction/Divergence.lean`),
    /// and the board is reached from the chip placed by legal firings, the waves reported, so no
    /// wave from it reaches a stable board. It holds the graph, the mover and one board, so
    /// it runs in constant memory; each call starts it afresh, from the same board.
    #[must_use]
    pub fn reaction(&self) -> Option<Waves<ConnectedGraph<G>>> {
        match &self.status {
            Status::Over {
                end: End::Endless { mover, .. },
                board,
            } => Some(Waves::new(self.setup.graph.clone(), *mover, board.clone())),
            Status::ToMove { .. }
            | Status::Over {
                end:
                    End::NoOneCanPlace { .. }
                    | End::Eliminated { .. }
                    | End::OneOwner { .. }
                    | End::Horizon { .. },
                ..
            } => None,
        }
    }

    /// The vertices at which the player to move may add a chip, in the order of vertices; none if
    /// the game is over.
    pub fn legal_moves(&self) -> impl Iterator<Item = G::Vertex> + '_ {
        let to_move = match &self.status {
            Status::ToMove { player, position } => Some((*player, position)),
            Status::Over { .. } => None,
        };
        to_move
            .into_iter()
            .flat_map(|(player, position)| position.legal_moves(&self.setup.graph, player))
    }
}

/// The only player who is not out, if just one is.
fn last_left(players: Players, out: &BTreeSet<Player>) -> Option<Player> {
    let mut left = players.all().filter(|p| !out.contains(p));
    match (left.next(), left.next()) {
        (Some(player), None) => Some(player),
        (Some(_), Some(_)) | (None, _) => None,
    }
}

/// The owner of every chip on the board, if one player owns them all and there are any.
fn sole_owner<V: Copy + Ord>(board: &Board<V>) -> Option<Player> {
    let mut owners = board.stacks().map(|(_, stack)| stack.owner);
    let first = owners.next()?;
    owners.all(|owner| owner == first).then_some(first)
}

/// The player with the most chips, or a draw if several have the most.
fn most_chips<V: Copy + Ord>(players: Players, board: &Board<V>) -> Outcome {
    let most = players.all().map(|p| board.chips_of(p)).max();
    let mut leaders = players.all().filter(|&p| Some(board.chips_of(p)) == most);
    match (leaders.next(), leaders.next()) {
        (Some(player), None) => Outcome::Won(player),
        (Some(_), Some(_)) | (None, _) => Outcome::Drawn,
    }
}
