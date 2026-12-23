//! The data types of online play: what the bindings of [`crate::online`] take and report. They
//! follow the rules of the [parent module](super) [ref:wasm-interface-types], and each mirrors a
//! type of `chain-reaction-protocol` or `chain-reaction-net` by a total conversion that lists
//! every variant, so that a new variant there fails to compile here until the interface says what
//! it becomes.

use chain_reaction_net::{frame, guest, host};
use chain_reaction_protocol::{guest as protocol_guest, host as protocol_host, message, record};
use iroh::EndpointId;
use serde::{Deserialize, Serialize};
use tsify::Tsify;

use super::{MoveError, Player, Setup, SetupError, Vertex, number};

/// How the host sets up a seat in its lobby.
#[derive(Tsify, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SeatChoice {
    /// The player sits at the host's computer.
    Here,
    /// The seat waits for a guest.
    Open,
}

impl From<SeatChoice> for protocol_host::SeatChoice {
    fn from(choice: SeatChoice) -> Self {
        match choice {
            SeatChoice::Here => Self::Here,
            SeatChoice::Open => Self::Open,
        }
    }
}

/// What a host opens a game with: its setup, and one seat choice per player in turn order.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Lobby {
    /// The setup of the game.
    pub setup: Setup,
    /// The seats, one per player in turn order.
    pub seats: Vec<SeatChoice>,
}

/// A game: its setup and the moves made, in order. (Not `Record`, which would hide TypeScript's
/// own `Record` type.)
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GameRecord {
    /// The setup.
    pub setup: Setup,
    /// The vertices at which chips were added, in order.
    pub moves: Vec<Vertex>,
}

impl From<record::Record> for GameRecord {
    fn from(record::Record { setup, moves }: record::Record) -> Self {
        Self {
            setup: setup.into(),
            moves: moves.into_iter().map(Vertex::from).collect(),
        }
    }
}

/// A peer, by the short form of its endpoint id: for telling guests apart, not for addressing
/// them.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Peer(pub String);

impl From<EndpointId> for Peer {
    fn from(id: EndpointId) -> Self {
        Self(id.fmt_short().to_string())
    }
}

/// A seat of the game, as the host knows it.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum HostSeat {
    /// The player sits at the host's computer.
    Here,
    /// No guest has taken the seat yet. Only before the game starts.
    Open,
    /// A guest holds the seat.
    Guest {
        /// The guest.
        peer: Peer,
        /// Whether the guest is connected.
        connected: bool,
    },
}

impl From<protocol_host::HostSeat<EndpointId>> for HostSeat {
    fn from(seat: protocol_host::HostSeat<EndpointId>) -> Self {
        match seat {
            protocol_host::HostSeat::Here => Self::Here,
            protocol_host::HostSeat::Open => Self::Open,
            protocol_host::HostSeat::Guest { peer, connected } => Self::Guest {
                peer: peer.into(),
                connected,
            },
        }
    }
}

/// A seat of the game, as the host tells a guest about it.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SeatView {
    /// A player at the host's computer.
    Host,
    /// The guest's own seat.
    You,
    /// Another guest, connected or not.
    Guest {
        /// Whether the guest is connected.
        connected: bool,
    },
    /// A seat no one has taken yet.
    Open,
}

impl From<message::SeatView> for SeatView {
    fn from(seat: message::SeatView) -> Self {
        match seat {
            message::SeatView::Host => Self::Host,
            message::SeatView::You => Self::You,
            message::SeatView::Guest { connected } => Self::Guest { connected },
            message::SeatView::Open => Self::Open,
        }
    }
}

impl From<record::IllegalMove> for MoveError {
    fn from(error: record::IllegalMove) -> Self {
        match error {
            record::IllegalMove::GameOver => Self::GameOver,
            record::IllegalMove::NotAVertex => Self::NotAVertex,
            record::IllegalMove::OccupiedByOther { owner } => Self::OccupiedByOther {
                owner: Player(owner),
            },
        }
    }
}

/// Why the host did not play a move.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Rejection {
    /// The game has not started: a seat is still open.
    NotStarted,
    /// The player to move is not the sender's (for a move here: not at the host's computer).
    NotYourTurn,
    /// The move does not follow the game as the host knows it.
    Stale,
    /// The move is not allowed.
    Illegal {
        /// Why.
        error: MoveError,
    },
}

impl From<message::Rejection> for Rejection {
    fn from(rejection: message::Rejection) -> Self {
        match rejection {
            message::Rejection::NotStarted => Self::NotStarted,
            message::Rejection::NotYourTurn => Self::NotYourTurn,
            message::Rejection::Stale => Self::Stale,
            message::Rejection::Illegal(error) => Self::Illegal {
                error: error.into(),
            },
        }
    }
}

/// A breach of the protocol by the other side.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Violation {
    /// The other side speaks another version of the protocol.
    VersionMismatch {
        /// The version this build speaks.
        ours: u32,
        /// The version the other side speaks.
        theirs: u32,
    },
    /// A frame announced a length above the protocol's greatest.
    TooLarge {
        /// The announced length.
        length: u32,
    },
    /// The stream ended inside a frame.
    Truncated,
    /// A frame does not hold a message of the expected type.
    Malformed,
    /// The other side sent no hello in time.
    Silent,
    /// The other side stopped reading, so that too much waited to be sent to it.
    Backlog,
}

impl From<frame::Violation> for Violation {
    fn from(violation: frame::Violation) -> Self {
        match violation {
            frame::Violation::VersionMismatch { ours, theirs } => {
                Self::VersionMismatch { ours, theirs }
            }
            frame::Violation::TooLarge { length } => Self::TooLarge { length },
            frame::Violation::Truncated => Self::Truncated,
            frame::Violation::Malformed => Self::Malformed,
            frame::Violation::Silent => Self::Silent,
            frame::Violation::Backlog => Self::Backlog,
        }
    }
}

/// What the host's session reports.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum HostUpdate {
    /// The seats or the record changed (or, first, what they are when the game opens).
    Changed {
        /// The seats, one per player in turn order.
        seats: Vec<HostSeat>,
        /// The record of the game.
        record: GameRecord,
    },
    /// A guest broke the protocol. The guest is then disconnected, except after a few malformed
    /// messages, which are ignored.
    Problem {
        /// The guest.
        peer: Peer,
        /// What it did.
        violation: Violation,
    },
    /// The session has ended, and reports nothing more.
    Ended,
}

impl From<Option<host::HostUpdate>> for HostUpdate {
    fn from(update: Option<host::HostUpdate>) -> Self {
        match update {
            Some(host::HostUpdate::Changed { seats, record }) => Self::Changed {
                seats: seats.into_iter().map(HostSeat::from).collect(),
                record: record.into(),
            },
            Some(host::HostUpdate::Problem { peer, problem }) => Self::Problem {
                peer: peer.into(),
                violation: problem.into(),
            },
            None => Self::Ended,
        }
    }
}

/// The result of a move from a seat at the host's computer.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum HostPlayResult {
    /// The host played the move; the next [`HostUpdate::Changed`] includes it.
    Played,
    /// The host did not play the move.
    Rejected {
        /// Why.
        reason: Rejection,
    },
    /// The session has ended.
    Ended,
}

impl From<Result<(), host::PlayError>> for HostPlayResult {
    fn from(result: Result<(), host::PlayError>) -> Self {
        match result {
            Ok(()) => Self::Played,
            Err(host::PlayError::Rejected(reason)) => Self::Rejected {
                reason: reason.into(),
            },
            Err(host::PlayError::Ended) => Self::Ended,
        }
    }
}

/// Why a game could not be opened.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OpenError {
    /// The setup is rejected.
    Setup {
        /// Why.
        error: SetupError,
    },
    /// There must be one seat choice per player.
    SeatCount {
        /// The number of players.
        players: u32,
        /// The number of choices given.
        choices: u32,
    },
    /// The endpoint could not be created.
    Unavailable {
        /// The transport's own description of the failure, to show as is.
        detail: String,
    },
    /// The endpoint reached no relay in time, so guests could not reach it.
    Offline,
}

impl From<protocol_host::HostError> for OpenError {
    fn from(error: protocol_host::HostError) -> Self {
        match error {
            protocol_host::HostError::SeatCount { players, choices } => Self::SeatCount {
                players: number(players),
                choices: number(choices),
            },
        }
    }
}

/// Why a guest could not join.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum JoinError {
    /// The text is not a ticket of a game.
    BadTicket,
    /// The endpoint could not be created.
    Unavailable {
        /// The transport's own description of the failure, to show as is.
        detail: String,
    },
}

/// Why a guest's session ended.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SessionEnd {
    /// No seat was open.
    Full,
    /// The host speaks another version of the protocol.
    VersionMismatch {
        /// Our version.
        ours: u32,
        /// The host's.
        theirs: u32,
    },
    /// The host speaks another version of the protocol, and did not say which.
    UnnamedVersion {
        /// Our version.
        ours: u32,
    },
    /// The guest left.
    Left,
    /// The host ended the game.
    HostLeft,
    /// Another connection with the same key (the same player in another tab) took the seat.
    Replaced,
    /// The host's endpoint turned the connection down: it does not serve this game, or is not
    /// the endpoint of the ticket.
    Refused,
    /// This device's endpoint is closed, so no connection can be made.
    EndpointClosed,
}

impl From<guest::End> for SessionEnd {
    fn from(end: guest::End) -> Self {
        match end {
            guest::End::Full => Self::Full,
            guest::End::VersionMismatch {
                ours,
                theirs: Some(theirs),
            } => Self::VersionMismatch { ours, theirs },
            guest::End::VersionMismatch { ours, theirs: None } => Self::UnnamedVersion { ours },
            guest::End::Left => Self::Left,
            guest::End::HostLeft => Self::HostLeft,
            guest::End::Replaced => Self::Replaced,
            guest::End::Refused => Self::Refused,
            guest::End::EndpointClosed => Self::EndpointClosed,
        }
    }
}

/// Why a connection to the host was lost, or could not be made. The guest tries again.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Loss {
    /// The host could not be reached.
    Unreachable,
    /// Connecting took too long.
    TimedOut,
    /// The connection failed, or the host closed it without saying why.
    Dropped,
    /// The host broke the protocol, so the guest closed the connection.
    Breach,
    /// The host closed the connection, saying that the guest broke the protocol.
    Expelled,
}

impl From<guest::Loss> for Loss {
    fn from(loss: guest::Loss) -> Self {
        match loss {
            guest::Loss::Unreachable => Self::Unreachable,
            guest::Loss::TimedOut => Self::TimedOut,
            guest::Loss::Dropped => Self::Dropped,
            guest::Loss::Breach => Self::Breach,
            guest::Loss::Expelled => Self::Expelled,
        }
    }
}

/// The state of a guest's connection to the host.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ConnectionStatus {
    /// The first connection is being made.
    Connecting,
    /// The guest is connected and asked for its seat.
    Connected,
    /// The connection was lost; attempt number `attempt` (from 1) to reconnect is waiting or
    /// under way.
    Reconnecting {
        /// The attempt, from 1.
        attempt: u32,
        /// Why the last connection, or attempt at one, failed.
        cause: Loss,
    },
    /// The session is over.
    Ended {
        /// Why.
        end: SessionEnd,
    },
}

impl From<guest::ConnectionStatus> for ConnectionStatus {
    fn from(status: guest::ConnectionStatus) -> Self {
        match status {
            guest::ConnectionStatus::Connecting => Self::Connecting,
            guest::ConnectionStatus::Connected => Self::Connected,
            guest::ConnectionStatus::Reconnecting { attempt, cause } => Self::Reconnecting {
                attempt,
                cause: cause.into(),
            },
            guest::ConnectionStatus::Ended(end) => Self::Ended { end: end.into() },
        }
    }
}

/// Why a record is not a game.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RecordError {
    /// The setup is rejected.
    Setup {
        /// Why.
        error: SetupError,
    },
    /// The move at `index` (from 0) is not allowed.
    Illegal {
        /// The position of the move in the history.
        index: u32,
        /// Why.
        error: MoveError,
    },
}

impl From<record::RecordError> for RecordError {
    fn from(error: record::RecordError) -> Self {
        match error {
            record::RecordError::Setup(error) => Self::Setup {
                error: error.into(),
            },
            record::RecordError::Illegal { index, error } => Self::Illegal {
                index,
                error: error.into(),
            },
        }
    }
}

/// Why a record does not extend the guest's game.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Divergence {
    /// The record has another setup.
    OtherSetup,
    /// The record has fewer moves than the guest's game.
    Shorter,
    /// The record has another move at `index`, which the guest's game already has.
    Rewritten {
        /// The position of the move in the history.
        index: u32,
    },
    /// A new move of the record is not allowed.
    Illegal {
        /// The position of the move in the history.
        index: u32,
        /// Why.
        error: MoveError,
    },
}

impl From<record::Divergence> for Divergence {
    fn from(divergence: record::Divergence) -> Self {
        match divergence {
            record::Divergence::OtherSetup => Self::OtherSetup,
            record::Divergence::Shorter => Self::Shorter,
            record::Divergence::Rewritten { index } => Self::Rewritten { index },
            record::Divergence::Illegal { index, error } => Self::Illegal {
                index,
                error: error.into(),
            },
        }
    }
}

/// Why the seats of a state are rejected.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SeatsError {
    /// There must be one seat per player.
    Count {
        /// The number of players.
        players: u32,
        /// The number of seats.
        seats: u32,
    },
    /// None of the seats is the guest's.
    NoneYours,
    /// More than one seat is the guest's.
    SeveralYours,
    /// A seat is open although a move was made.
    OpenWithMoves,
    /// A seat is open again, although the game had started.
    Reopened,
    /// The guest's seat is another than it was, although the game had started.
    Moved {
        /// The guest's player before.
        was: Player,
        /// The guest's player in the state.
        now: Player,
    },
}

impl From<protocol_guest::SeatsError> for SeatsError {
    fn from(error: protocol_guest::SeatsError) -> Self {
        match error {
            protocol_guest::SeatsError::Count { players, seats } => Self::Count {
                players: number(players),
                seats: number(seats),
            },
            protocol_guest::SeatsError::NoneYours => Self::NoneYours,
            protocol_guest::SeatsError::SeveralYours => Self::SeveralYours,
            protocol_guest::SeatsError::OpenWithMoves => Self::OpenWithMoves,
            protocol_guest::SeatsError::Reopened => Self::Reopened,
            protocol_guest::SeatsError::Moved { was, now } => Self::Moved {
                was: Player(was),
                now: Player(now),
            },
        }
    }
}

/// Why a state from the host was rejected. The guest keeps the state it had.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum StateProblem {
    /// The first state's record is not a game.
    Record {
        /// Why.
        error: RecordError,
    },
    /// A later state's record does not extend the guest's game.
    Divergence {
        /// How.
        divergence: Divergence,
    },
    /// The seats do not fit the game.
    Seats {
        /// Why.
        error: SeatsError,
    },
}

impl From<protocol_guest::Problem> for StateProblem {
    fn from(problem: protocol_guest::Problem) -> Self {
        match problem {
            protocol_guest::Problem::Record(error) => Self::Record {
                error: error.into(),
            },
            protocol_guest::Problem::Divergence(divergence) => Self::Divergence {
                divergence: divergence.into(),
            },
            protocol_guest::Problem::Seats(error) => Self::Seats {
                error: error.into(),
            },
        }
    }
}

/// A problem with what the host sent. It is reported, and the guest keeps the state it had.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GuestProblem {
    /// A state failed the guest's checks.
    State {
        /// Which check.
        problem: StateProblem,
    },
    /// The host broke the protocol.
    Violation {
        /// How.
        violation: Violation,
    },
}

impl From<guest::GuestProblem> for GuestProblem {
    fn from(problem: guest::GuestProblem) -> Self {
        match problem {
            guest::GuestProblem::State(problem) => Self::State {
                problem: problem.into(),
            },
            guest::GuestProblem::Violation(violation) => Self::Violation {
                violation: violation.into(),
            },
        }
    }
}

/// What a guest's session reports.
#[derive(Tsify, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GuestUpdate {
    /// The connection changed.
    Connection {
        /// The new status.
        status: ConnectionStatus,
    },
    /// A state from the host was checked and adopted.
    State {
        /// The seats, one per player in turn order, exactly one of them [`SeatView::You`].
        seats: Vec<SeatView>,
        /// The record of the game, which extends the one of the previous state.
        record: GameRecord,
        /// The moves the guest had not seen, in order.
        #[serde(rename = "newMoves")]
        new_moves: Vec<Vertex>,
    },
    /// The host did not play the guest's move.
    Rejected {
        /// The number of moves before it, as sent.
        ply: u32,
        /// The vertex, as sent.
        vertex: Vertex,
        /// Why.
        reason: Rejection,
    },
    /// What the host sent was rejected.
    Problem {
        /// What was wrong.
        problem: GuestProblem,
    },
    /// The session has ended and reported everything: it reports nothing more.
    Closed,
}

impl From<Option<guest::GuestUpdate>> for GuestUpdate {
    fn from(update: Option<guest::GuestUpdate>) -> Self {
        match update {
            Some(guest::GuestUpdate::Connection(status)) => Self::Connection {
                status: status.into(),
            },
            Some(guest::GuestUpdate::State {
                seats,
                record,
                new_moves,
            }) => Self::State {
                seats: seats.into_iter().map(SeatView::from).collect(),
                record: record.into(),
                new_moves: new_moves.into_iter().map(Vertex::from).collect(),
            },
            Some(guest::GuestUpdate::Rejected {
                ply,
                vertex,
                reason,
            }) => Self::Rejected {
                ply,
                vertex: vertex.into(),
                reason: reason.into(),
            },
            Some(guest::GuestUpdate::Problem(problem)) => Self::Problem {
                problem: problem.into(),
            },
            None => Self::Closed,
        }
    }
}

/// Why the guest cannot propose a move.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProposeError {
    /// No state has been received yet.
    Waiting,
    /// The game has not started: a seat is still open.
    NotStarted,
    /// The player to move is not the guest's.
    NotYourTurn,
    /// The move is not allowed.
    Illegal {
        /// Why.
        error: MoveError,
    },
}

impl From<protocol_guest::ProposeError> for ProposeError {
    fn from(error: protocol_guest::ProposeError) -> Self {
        match error {
            protocol_guest::ProposeError::Waiting => Self::Waiting,
            protocol_guest::ProposeError::NotStarted => Self::NotStarted,
            protocol_guest::ProposeError::NotYourTurn => Self::NotYourTurn,
            protocol_guest::ProposeError::Illegal(error) => Self::Illegal {
                error: error.into(),
            },
        }
    }
}

/// The result of a guest's move.
#[derive(Tsify, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GuestPlayResult {
    /// The move was sent. It is played once a later [`GuestUpdate::State`] includes it, unless a
    /// [`GuestUpdate::Rejected`] answers it.
    Sent,
    /// The guest's own checks refused the move; nothing was sent.
    Refused {
        /// Why.
        error: ProposeError,
    },
    /// There is no connection to the host right now; nothing was sent.
    NotConnected,
    /// The session has ended.
    Ended,
}

impl From<Result<(), guest::PlayError>> for GuestPlayResult {
    fn from(result: Result<(), guest::PlayError>) -> Self {
        match result {
            Ok(()) => Self::Sent,
            Err(guest::PlayError::Propose(error)) => Self::Refused {
                error: error.into(),
            },
            Err(guest::PlayError::NotConnected) => Self::NotConnected,
            Err(guest::PlayError::Ended) => Self::Ended,
        }
    }
}
