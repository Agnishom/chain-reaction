//! The guest's state machine.
//!
//! A guest trusts the host about who made each move, but not about whether it is allowed: it
//! never adopts a state because it received it. The first state's record is replayed with the
//! engine ([`Replica::from_record`]); every later one must extend the guest's own game
//! ([`Replica::extend`]); and the seats must fit the game ([`SeatsError`]): one per player, exactly
//! one of them the guest's, none open once a move was made, and, once the game has started, none
//! open again and the guest's where it was. A state that fails a check is a [`Problem`], reported
//! to the player, and the guest keeps the state it had. See `docs/design/online.md`.
//!
//! The guest never plays a move itself. [`Guest::propose`] checks a move and returns the message
//! for the host; the move is played once the host's next state includes it. The host is the only
//! sequencer, so no peer plays a move speculatively.
//!
//! Like the host, [`Guest`] is pure: [`Guest::receive`] returns the new guest and leaves the old
//! one as it was.

use chain_reaction_engine::player::Player;

use crate::grid::Vertex;
use crate::message::{Rejection, SeatView, ToGuest, ToHost};
use crate::record::{Divergence, IllegalMove, RecordError, Replica};

/// A guest: waiting for its first state, or holding a checked game and seats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Guest {
    /// No state has been received yet.
    Waiting,
    /// A state was received and checked. Boxed: a table holds a whole game, and a waiting guest
    /// nothing.
    Joined(Box<Table>),
}

/// The game as a guest knows it: a replica, and seats that were checked against it.
///
/// Invariants: there is one seat per player of the replica, in turn order, and exactly one of
/// them is [`SeatView::You`], the seat of [`Table::you`]. If the replica has a move, no seat is
/// open. Only [`Guest::receive`] makes one, and once a guest's table has started, every later
/// table of that guest has started too, with the same [`Table::you`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    replica: Replica,
    seats: Vec<SeatView>,
    you: Player,
}

impl Table {
    /// The game.
    #[must_use]
    pub fn replica(&self) -> &Replica {
        &self.replica
    }

    /// The seats, one per player in turn order.
    #[must_use]
    pub fn seats(&self) -> &[SeatView] {
        &self.seats
    }

    /// The guest's player.
    #[must_use]
    pub fn you(&self) -> Player {
        self.you
    }

    /// Whether the game has started: no seat is open.
    #[must_use]
    pub fn started(&self) -> bool {
        !self.seats.contains(&SeatView::Open)
    }
}

/// What a message from the host changed, for the UI to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    /// A new state was adopted.
    State {
        /// The moves that the guest had not seen, in order, for the UI to animate. Empty if only
        /// the seats changed.
        new_moves: Vec<Vertex>,
    },
    /// Every seat is taken, and the host closes the connection.
    Full,
    /// The host did not play the guest's move.
    Rejected {
        /// The move, as sent.
        ply: u32,
        /// The vertex, as sent.
        vertex: Vertex,
        /// Why.
        reason: Rejection,
    },
}

/// Why the seats of a state are rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatsError {
    /// There must be one seat per player.
    Count {
        /// The number of players.
        players: usize,
        /// The number of seats.
        seats: usize,
    },
    /// None of the seats is the guest's.
    NoneYours,
    /// More than one seat is the guest's.
    SeveralYours,
    /// A seat is open although a move was made: before the start there are no moves.
    OpenWithMoves,
    /// A seat is open again, although the game had started.
    Reopened,
    /// The guest's seat is another than it was, although the game had started.
    Moved {
        /// The guest's player before, by number in turn order.
        was: u32,
        /// The guest's player in the state.
        now: u32,
    },
}

/// Why a state from the host is rejected. The guest keeps the state it had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The first state's record is not a game.
    Record(RecordError),
    /// A later state's record does not extend the guest's game.
    Divergence(Divergence),
    /// The seats do not fit the game.
    Seats(SeatsError),
}

/// Why the guest cannot propose a move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProposeError {
    /// No state has been received yet.
    Waiting,
    /// The game has not started: a seat is still open.
    NotStarted,
    /// The player to move is not the guest's.
    NotYourTurn,
    /// The move is not allowed.
    Illegal(IllegalMove),
}

impl Guest {
    /// A guest that has received nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::Waiting
    }

    /// The guest's table, once it has received a state.
    #[must_use]
    pub fn table(&self) -> Option<&Table> {
        match self {
            Self::Waiting => None,
            Self::Joined(table) => Some(table.as_ref()),
        }
    }

    /// The guest after a message from the host, and what changed.
    ///
    /// A [`ToGuest::State`] is adopted only if its record is a game (the first state) or extends
    /// the guest's game (a later one), and its seats fit the game: see [`SeatsError`], whose
    /// variants are checked in order. The other messages change nothing.
    ///
    /// # Errors
    ///
    /// If a state is rejected; the guest (`self`) stays as it was.
    pub fn receive(&self, message: ToGuest) -> Result<(Self, Update), Problem> {
        match message {
            ToGuest::State { seats, record } => {
                let (replica, seen) = match self {
                    Self::Waiting => (Replica::from_record(&record).map_err(Problem::Record)?, 0),
                    Self::Joined(table) => (
                        table.replica.extend(&record).map_err(Problem::Divergence)?,
                        table.replica.moves().len(),
                    ),
                };
                let you = seat_of_guest(&replica, &seats, self.table()).map_err(Problem::Seats)?;
                let new_moves = replica.moves().get(seen..).unwrap_or_default().to_vec();
                Ok((
                    Self::Joined(Box::new(Table {
                        replica,
                        seats,
                        you,
                    })),
                    Update::State { new_moves },
                ))
            }
            ToGuest::Full => Ok((self.clone(), Update::Full)),
            ToGuest::Rejected {
                ply,
                vertex,
                reason,
            } => Ok((
                self.clone(),
                Update::Rejected {
                    ply,
                    vertex,
                    reason,
                },
            )),
        }
    }

    /// The message proposing that the guest's player add a chip at `vertex`. The guest does not
    /// play the move: the host's next state includes it, if the host accepts it.
    ///
    /// # Errors
    ///
    /// If the guest has no state yet, the game has not started, the player to move is not the
    /// guest's, or the move is not allowed: the first reason, in the order of
    /// [`ProposeError`]'s variants. Once the game is over, every move is not allowed.
    pub fn propose(&self, vertex: Vertex) -> Result<ToHost, ProposeError> {
        let table = self.table().ok_or(ProposeError::Waiting)?;
        if !table.started() {
            return Err(ProposeError::NotStarted);
        }
        if table
            .replica
            .to_move()
            .is_some_and(|player| player != table.you)
        {
            return Err(ProposeError::NotYourTurn);
        }
        table
            .replica
            .play(vertex)
            .map(|_| ToHost::Move {
                ply: table.replica.ply(),
                vertex,
            })
            .map_err(ProposeError::Illegal)
    }
}

impl Default for Guest {
    fn default() -> Self {
        Self::new()
    }
}

/// The guest's player, if `seats` fit `replica` after the guest's `previous` table, if any: see
/// [`SeatsError`], whose variants are checked in order.
fn seat_of_guest(
    replica: &Replica,
    seats: &[SeatView],
    previous: Option<&Table>,
) -> Result<Player, SeatsError> {
    let rules = replica.rules();
    let players = rules.player_count();
    if seats.len() != players {
        return Err(SeatsError::Count {
            players,
            seats: seats.len(),
        });
    }
    let mut mine = rules
        .engine()
        .players()
        .all()
        .zip(seats)
        .filter(|(_, seat)| matches!(seat, SeatView::You))
        .map(|(player, _)| player);
    let you = match (mine.next(), mine.next()) {
        (Some(player), None) => Ok(player),
        (None, _) => Err(SeatsError::NoneYours),
        (Some(_), Some(_)) => Err(SeatsError::SeveralYours),
    }?;
    let open = seats.contains(&SeatView::Open);
    if open && !replica.moves().is_empty() {
        return Err(SeatsError::OpenWithMoves);
    }
    match previous.filter(|table| table.started()) {
        Some(_) if open => Err(SeatsError::Reopened),
        Some(table) if table.you != you => Err(SeatsError::Moved {
            was: u32::from(table.you.index()),
            now: u32::from(you.index()),
        }),
        Some(_) | None => Ok(you),
    }
}
