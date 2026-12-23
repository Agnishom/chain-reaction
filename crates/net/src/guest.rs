//! The guest's session: the state machine [`Guest`] driven over iroh.
//!
//! [`GuestSession::join`] spawns a task that connects to the host, does the handshake, sends
//! [`ToHost::Join`], and then feeds what the host sends into the guest's state machine. The task
//! keeps the state machine across connections: when a connection is lost, it reconnects with
//! backoff (1, 2, 4, then 8 seconds), joins again, and so reclaims its seat by its endpoint id;
//! the host's next state must then extend the game the guest has. See `docs/design/online.md`.
//!
//! Every change of the connection is reported as a [`ConnectionStatus`]: nothing fails silently.
//! The session ends ([`ConnectionStatus::Ended`]) for a reason ([`End`]) that retrying would not
//! change; any other loss of the connection is retried, and reported with its cause ([`Loss`]).
//!
//! A host cannot flood the guest with reports: a state that changes nothing is reported only as
//! the first of a connection (the one that a reconnection waits for), and a connection is given up
//! after [`frame::MALFORMED_LIMIT`] malformed frames.

use std::pin::pin;
use std::time::Duration;

use chain_reaction_protocol::grid::Vertex;
use chain_reaction_protocol::guest::{Guest, Problem, ProposeError, Update};
use chain_reaction_protocol::message::{
    ALPN, Hello, Rejection, SeatView, ToGuest, ToHost, VERSION,
};
use chain_reaction_protocol::record::Record;
use iroh::endpoint::{
    ConnectError, ConnectingError, Connection, ConnectionClose, ConnectionError, RecvStream,
    SendStream, TransportErrorCode,
};
use iroh::{Endpoint, EndpointAddr};
use n0_future::{StreamExt, stream, task, time};
use tokio::sync::{Mutex, mpsc, oneshot};

use crate::frame::{self, CloseCode, HandshakeError, ReadError, Tolerance, Violation};

/// How long a connection attempt, with its handshake, may take before it is retried.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The state of the guest's connection to the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionStatus {
    /// The first connection is being made.
    Connecting,
    /// The handshake succeeded and the guest asked for its seat.
    Connected,
    /// The connection was lost, and attempt number `attempt` (from 1) to reconnect is waiting
    /// for its backoff or under way.
    Reconnecting {
        /// The attempt, from 1.
        attempt: u32,
        /// Why the last connection, or the last attempt at one, failed.
        cause: Loss,
    },
    /// The session is over.
    Ended(End),
}

/// Why a connection to the host was lost, or could not be made. The session tries again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loss {
    /// The host could not be reached.
    Unreachable,
    /// Connecting, with the handshake, took longer than [`CONNECT_TIMEOUT`].
    TimedOut,
    /// The connection failed, or the host closed it without one of the protocol's reasons.
    Dropped,
    /// The host broke the protocol (as reported just before), and the guest closed the
    /// connection.
    Breach,
    /// The host closed the connection, saying that the guest broke the protocol.
    Expelled,
}

/// Why a guest's session ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// No seat was open.
    Full,
    /// The host speaks another version of the protocol.
    VersionMismatch {
        /// Our version.
        ours: u32,
        /// The host's, if it said: a host that closes the connection for a mismatch says it in
        /// the reason, which a host of another version might not write as this build reads it.
        theirs: Option<u32>,
    },
    /// The guest left ([`GuestSession::close`]).
    Left,
    /// The host ended the game.
    HostLeft,
    /// Another connection with the same endpoint id (the same player in another tab) took the
    /// seat.
    Replaced,
    /// The host's endpoint turned the connection down before the handshake: it does not serve
    /// this game, or is not the endpoint of the ticket.
    Refused,
    /// The guest's own endpoint is closed, so no connection can be made.
    EndpointClosed,
}

/// A problem with what the host sent. It is reported, and the guest keeps the state it had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuestProblem {
    /// A state failed the guest's checks.
    State(Problem),
    /// The host broke the protocol. If the stream cannot be read further, the guest reconnects.
    Violation(Violation),
}

/// What the guest's session reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuestUpdate {
    /// The connection changed.
    Connection(ConnectionStatus),
    /// A state from the host was checked and adopted.
    State {
        /// The seats, one per player in turn order, exactly one of them [`SeatView::You`].
        seats: Vec<SeatView>,
        /// The record of the game, which extends the one of the previous state.
        record: Record,
        /// The moves the guest had not seen, in order, for the UI to animate.
        new_moves: Vec<Vertex>,
    },
    /// The host did not play the guest's move.
    Rejected {
        /// The move, as sent.
        ply: u32,
        /// The vertex, as sent.
        vertex: Vertex,
        /// Why.
        reason: Rejection,
    },
    /// What the host sent was rejected.
    Problem(GuestProblem),
}

/// Why a move could not be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayError {
    /// The guest's state machine refused it ([`Guest::propose`]).
    Propose(ProposeError),
    /// There is no connection to the host right now.
    NotConnected,
    /// The session has ended.
    Ended,
}

/// A guest's session with a host. See the [module](self).
///
/// Every method takes `&self`, so that the handle can be shared (in the browser, by the promises
/// of the bindings); [`GuestSession::next`] serves concurrent calls one after another.
#[derive(Debug)]
pub struct GuestSession {
    commands: mpsc::UnboundedSender<Command>,
    /// Behind an asynchronous lock, so that `next` takes `&self`.
    updates: Mutex<mpsc::UnboundedReceiver<GuestUpdate>>,
}

/// What the session's handle asks of its task.
#[derive(Debug)]
enum Command {
    /// Propose a move and send it, and reply whether it was sent.
    Play {
        vertex: Vertex,
        reply: oneshot::Sender<Result<(), PlayError>>,
    },
    /// Leave the game.
    Close,
}

impl GuestSession {
    /// Joins the game hosted at `host`, from `endpoint`. The session reports
    /// [`ConnectionStatus::Connecting`] at once ([`GuestSession::next`]). Natively, it must be
    /// started within a tokio runtime.
    ///
    /// The endpoint stays the caller's: closing the session closes its connection, not the
    /// endpoint. To take back a seat after a reload, use an endpoint with the same secret key.
    #[must_use]
    pub fn join(endpoint: Endpoint, host: EndpointAddr) -> Self {
        let (commands, command_queue) = mpsc::unbounded_channel();
        let (updates, update_queue) = mpsc::unbounded_channel();
        task::spawn(run(endpoint, host, command_queue, updates));
        Self {
            commands,
            updates: Mutex::new(update_queue),
        }
    }

    /// Proposes that the guest's player add a chip at `vertex`, and sends the move to the host.
    /// The move is played once a later [`GuestUpdate::State`] includes it.
    ///
    /// # Errors
    ///
    /// If the state machine refuses the move, there is no connection, or the session has ended.
    pub async fn play(&self, vertex: Vertex) -> Result<(), PlayError> {
        let (reply, answer) = oneshot::channel();
        self.commands
            .send(Command::Play { vertex, reply })
            .map_err(|_| PlayError::Ended)?;
        answer.await.map_err(|_| PlayError::Ended)?
    }

    /// The next update; `None` once the session has ended and its updates were read. Concurrent
    /// calls each get the next update in turn.
    pub async fn next(&self) -> Option<GuestUpdate> {
        self.updates.lock().await.recv().await
    }

    /// Leaves the game: closes the connection with [`CloseCode::Left`]. The session then reports
    /// [`End::Left`], unless it had ended already.
    pub async fn close(&self) {
        if self.commands.send(Command::Close).is_ok() {
            // The task drops its queue when it stops.
            self.commands.closed().await;
        }
    }
}

/// An open connection to the host, after the handshake and the join.
struct Link {
    connection: Connection,
    send: SendStream,
    recv: RecvStream,
}

/// Why a connection, or an attempt at one, stopped.
enum Failure {
    /// The connection was lost, or could not be made: try again.
    Lost(Loss),
    /// The session is over.
    Ended(End),
}

/// The task's means of reporting.
type Updates = mpsc::UnboundedSender<GuestUpdate>;

/// Reports an update. The handle may be gone; the task then stops at its next command.
fn report(updates: &Updates, update: GuestUpdate) {
    let _ = updates.send(update);
}

/// How long to wait before attempt number `attempt` (from 1) to reconnect: 1, 2, 4, then 8
/// seconds.
fn backoff(attempt: u32) -> Duration {
    Duration::from_secs(2u64.pow(attempt.saturating_sub(1).min(3)))
}

/// Runs the session until it ends.
async fn run(
    endpoint: Endpoint,
    host: EndpointAddr,
    mut commands: mpsc::UnboundedReceiver<Command>,
    updates: Updates,
) {
    let status = |status| report(&updates, GuestUpdate::Connection(status));
    status(ConnectionStatus::Connecting);
    // The guest outlives each connection, so that a reconnection must extend its game.
    let mut guest = Guest::new();
    let mut attempt: u32 = 0;
    let end = loop {
        let connected = serve_while(
            &mut commands,
            time::timeout(CONNECT_TIMEOUT, connect(&endpoint, host.clone(), &updates)),
        )
        .await;
        let failure = match connected {
            Waited::Left => break End::Left,
            Waited::Done(Ok(Ok(link))) => {
                attempt = 0;
                status(ConnectionStatus::Connected);
                let (after, failure) = session(link, guest, &mut commands, &updates).await;
                guest = after;
                failure
            }
            Waited::Done(Ok(Err(failure))) => failure,
            Waited::Done(Err(_elapsed)) => Failure::Lost(Loss::TimedOut),
        };
        let cause = match failure {
            Failure::Ended(end) => break end,
            Failure::Lost(cause) => cause,
        };
        attempt = attempt.saturating_add(1);
        status(ConnectionStatus::Reconnecting { attempt, cause });
        if let Waited::Left = serve_while(&mut commands, time::sleep(backoff(attempt))).await {
            break End::Left;
        }
    };
    status(ConnectionStatus::Ended(end));
}

/// The outcome of waiting for a future while serving commands.
enum Waited<T> {
    /// The future finished.
    Done(T),
    /// The guest left, or its handle is gone.
    Left,
}

/// Waits for `future`, meanwhile refusing moves (there is no connection) and stopping if the
/// guest leaves.
async fn serve_while<F: Future>(
    commands: &mut mpsc::UnboundedReceiver<Command>,
    future: F,
) -> Waited<F::Output> {
    let mut future = pin!(future);
    loop {
        // Receiving is cancel-safe, and the future is kept across iterations.
        tokio::select! {
            output = &mut future => return Waited::Done(output),
            command = commands.recv() => match command {
                Some(Command::Play { reply, .. }) => {
                    // The caller may have stopped waiting.
                    let _ = reply.send(Err(PlayError::NotConnected));
                }
                Some(Command::Close) | None => return Waited::Left,
            },
        }
    }
}

/// Connects to the host, does the handshake and asks for a seat.
async fn connect(
    endpoint: &Endpoint,
    host: EndpointAddr,
    updates: &Updates,
) -> Result<Link, Failure> {
    let connection = endpoint
        .connect(host, ALPN)
        .await
        .map_err(|error| unreachable(endpoint, &error))?;
    let Ok((mut send, mut recv)) = connection.open_bi().await else {
        return Err(lost(&connection));
    };
    match frame::handshake(&mut send, &mut recv, Hello { version: VERSION }).await {
        Ok(()) => {}
        Err(HandshakeError::Mismatch { ours, theirs }) => {
            frame::close(&connection, CloseCode::VersionMismatch);
            return Err(Failure::Ended(End::VersionMismatch {
                ours,
                theirs: Some(theirs),
            }));
        }
        Err(HandshakeError::Read(ReadError::Violation(problem))) => {
            report(
                updates,
                GuestUpdate::Problem(GuestProblem::Violation(problem)),
            );
            frame::close(&connection, CloseCode::Violation);
            return Err(Failure::Lost(Loss::Breach));
        }
        Err(
            HandshakeError::Read(ReadError::Lost(_))
            | HandshakeError::Ended
            | HandshakeError::Write(_),
        ) => return Err(lost(&connection)),
    }
    if frame::write(&mut send, &ToHost::Join).await.is_err() {
        return Err(lost(&connection));
    }
    Ok(Link {
        connection,
        send,
        recv,
    })
}

/// Why a connection to the host could not be made. It is for good if the guest's endpoint is
/// closed, or the host's turned the connection down in the TLS handshake (a QUIC crypto error:
/// it serves no such application protocol, or is not the endpoint asked for).
fn unreachable(endpoint: &Endpoint, error: &ConnectError) -> Failure {
    if endpoint.is_closed() {
        return Failure::Ended(End::EndpointClosed);
    }
    // Both error types are `non_exhaustive`: a wildcard is the only way to match them.
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "iroh's connection errors are non-exhaustive"
    )]
    let closed = match error {
        ConnectError::Connection { source, .. }
        | ConnectError::Connecting {
            source: ConnectingError::ConnectionError { source, .. },
            ..
        } => Some(source),
        _ => None,
    };
    match closed {
        Some(ConnectionError::ConnectionClosed(ConnectionClose { error_code, .. }))
            if is_crypto(*error_code) =>
        {
            Failure::Ended(End::Refused)
        }
        Some(_) | None => Failure::Lost(Loss::Unreachable),
    }
}

/// Whether `code` is one of QUIC's crypto errors: a TLS alert, `0x100` to `0x1ff`.
fn is_crypto(code: TransportErrorCode) -> bool {
    (0x100..=0x1ff).contains(&u64::from(code))
}

/// Why `connection` stopped working: the reason the host closed it with, if it ended the
/// session; otherwise it is lost, and closed if it was still open.
fn lost(connection: &Connection) -> Failure {
    let Some(error) = connection.close_reason() else {
        frame::close(connection, CloseCode::Violation);
        return Failure::Lost(Loss::Dropped);
    };
    match frame::closed_by_peer(&error) {
        Some((CloseCode::Full, _)) => Failure::Ended(End::Full),
        Some((CloseCode::HostLeft, _)) => Failure::Ended(End::HostLeft),
        Some((CloseCode::Replaced, _)) => Failure::Ended(End::Replaced),
        Some((CloseCode::VersionMismatch, theirs)) => Failure::Ended(End::VersionMismatch {
            ours: VERSION,
            theirs,
        }),
        Some((CloseCode::Violation, _)) => Failure::Lost(Loss::Expelled),
        // A host never leaves as a guest does.
        Some((CloseCode::Left, _)) | None => Failure::Lost(Loss::Dropped),
    }
}

/// Plays over one connection until it stops: feeds the host's messages into the guest and sends
/// its moves. Returns the guest as it then is.
async fn session(
    link: Link,
    guest: Guest,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    updates: &Updates,
) -> (Guest, Failure) {
    let Link {
        connection,
        mut send,
        recv,
    } = link;
    // A stream of frames keeps a read in progress across the `select!` below, which a bare
    // `frame::read` future would lose when the other branch is taken.
    let mut frames = pin!(stream::unfold(recv, |mut recv| async move {
        let frame = frame::read::<ToGuest>(&mut recv).await;
        Some((frame, recv))
    }));
    let mut guest = guest;
    // Whether a state arrived on this connection yet: the first is reported even if it changes
    // nothing, since it tells that the guest has caught up.
    let mut fresh = true;
    let mut tolerance = Tolerance::new();
    loop {
        tokio::select! {
            frame = frames.next() => match frame {
                Some(Ok(Some(message))) => match guest.receive(message) {
                    Ok((next, Update::State { new_moves })) => {
                        if let Some(table) = next.table().filter(|_| fresh || next != guest) {
                            report(updates, GuestUpdate::State {
                                seats: table.seats().to_vec(),
                                record: table.replica().record(),
                                new_moves,
                            });
                        }
                        fresh = false;
                        guest = next;
                    }
                    Ok((_, Update::Full)) => {
                        frame::close(&connection, CloseCode::Full);
                        return (guest, Failure::Ended(End::Full));
                    }
                    Ok((_, Update::Rejected { ply, vertex, reason })) => {
                        report(updates, GuestUpdate::Rejected { ply, vertex, reason });
                    }
                    Err(problem) => {
                        report(updates, GuestUpdate::Problem(GuestProblem::State(problem)));
                    }
                },
                Some(Err(ReadError::Violation(problem))) => {
                    report(updates, GuestUpdate::Problem(GuestProblem::Violation(problem)));
                    if let Some(left) = tolerance.after(problem) {
                        tolerance = left;
                    } else {
                        frame::close(&connection, CloseCode::Violation);
                        return (guest, Failure::Lost(Loss::Breach));
                    }
                }
                // The host ended its stream, or the stream failed.
                Some(Ok(None) | Err(ReadError::Lost(_))) | None => {
                    return (guest, lost(&connection));
                }
            },
            command = commands.recv() => match command {
                Some(Command::Play { vertex, reply }) => {
                    let sent = match guest.propose(vertex) {
                        Ok(message) => frame::write(&mut send, &message)
                            .await
                            .map_err(|_| PlayError::NotConnected),
                        Err(error) => Err(PlayError::Propose(error)),
                    };
                    // The caller may have stopped waiting.
                    let _ = reply.send(sent);
                }
                Some(Command::Close) | None => {
                    frame::close(&connection, CloseCode::Left);
                    return (guest, Failure::Ended(End::Left));
                }
            },
        }
    }
}
