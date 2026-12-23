//! The host's session: the state machine [`Host`] driven over iroh.
//!
//! [`HostSession::start`] puts a [`Router`] on the endpoint that accepts guests on [`ALPN`], and
//! spawns a *driver* task that owns the host. Each connection is served by its own task, which
//! does the handshake and then passes the driver what it reads (an `Input`) and writes what the
//! driver sends it. The driver alone changes the host, one input or command at a time, and carries
//! out the host's effects.
//!
//! Every connection has a `ConnectionId`, unique within the session and increasing in the order
//! in which connections arrive. The driver keeps the newest connection of each peer: a newer one
//! replaces the older, which is closed with [`CloseCode::Replaced`], and what the older connection
//! reports afterwards (its messages, its end) is ignored. Newest is by id, not by which handshake
//! finishes first, so an older connection whose handshake was slow is the one closed. So a guest
//! that reconnects before the host noticed it was gone keeps its seat.
//!
//! A peer cannot make the host hold on to it, or pile up work for it, without bound:
//!
//! - a connection whose hello does not arrive within [`frame::HANDSHAKE_TIMEOUT`] is closed;
//! - at most [`frame::BACKLOG_LIMIT`] messages wait to be written to a connection, and one whose
//!   backlog goes past that (its peer stopped reading) is closed;
//! - a connection is closed after [`frame::MALFORMED_LIMIT`] malformed frames.
//!
//! Each change of the seats or the record is reported as a [`HostUpdate::Changed`], and each
//! breach of the protocol by a peer as a [`HostUpdate::Problem`].

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use chain_reaction_protocol::grid::Vertex;
use chain_reaction_protocol::host::{Effect, Host, HostSeat};
use chain_reaction_protocol::message::{ALPN, Hello, Rejection, ToGuest, ToHost, VERSION};
use chain_reaction_protocol::record::Record;
use iroh::endpoint::Connection;
use iroh::protocol::{AcceptError, ProtocolHandler, Router};
use iroh::{Endpoint, EndpointId};
use iroh_tickets::endpoint::EndpointTicket;
use n0_future::task::{self, JoinError};
use n0_future::time;
use tokio::sync::{Mutex, mpsc, oneshot};

use crate::frame::{self, CloseCode, HandshakeError, ReadError, Tolerance, Violation};

/// What the host's session reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostUpdate {
    /// The seats or the record changed (or, first, what they are at the start).
    Changed {
        /// The seats, one per player in turn order.
        seats: Vec<HostSeat<EndpointId>>,
        /// The record of the game.
        record: Record,
    },
    /// A peer broke the protocol. The peer is then disconnected, unless the breach is
    /// [recoverable](Violation::recoverable) and within its connection's
    /// [`Tolerance`](frame::Tolerance): a malformed message is then ignored.
    Problem {
        /// The peer.
        peer: EndpointId,
        /// What it did.
        problem: Violation,
    },
}

/// Why a move here was not played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayError {
    /// The host rejected it.
    Rejected(Rejection),
    /// The session has ended.
    Ended,
}

/// A game hosted on an endpoint. See the [module](self).
///
/// Every method takes `&self`, so that the handle can be shared (in the browser, by the promises
/// of the bindings); [`HostSession::next`] serves concurrent calls one after another.
#[derive(Debug)]
pub struct HostSession {
    commands: mpsc::UnboundedSender<Command>,
    /// Behind an asynchronous lock, so that `next` takes `&self`.
    updates: Mutex<mpsc::UnboundedReceiver<HostUpdate>>,
    router: Router,
}

/// What the session's handle asks of the driver.
#[derive(Debug)]
enum Command {
    /// Play a move from a seat here, and reply whether it was played.
    Play {
        vertex: Vertex,
        reply: oneshot::Sender<Result<(), Rejection>>,
    },
    /// Close every connection and stop.
    Close,
}

/// A connection, unique within a session; a later connection has a greater id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ConnectionId(u64);

/// What a connection's task tells the driver.
#[derive(Debug)]
enum Input {
    /// The handshake succeeded; the driver sends the peer's messages through `outbox`, which
    /// holds at most [`frame::BACKLOG_LIMIT`] of them.
    Connected {
        peer: EndpointId,
        id: ConnectionId,
        connection: Connection,
        outbox: mpsc::Sender<ToGuest>,
    },
    /// The peer sent a message.
    Message {
        peer: EndpointId,
        id: ConnectionId,
        message: ToHost,
    },
    /// The connection ended.
    Disconnected { peer: EndpointId, id: ConnectionId },
    /// The peer broke the protocol.
    Problem {
        peer: EndpointId,
        problem: Violation,
    },
}

impl HostSession {
    /// Hosts `host` on `endpoint`: accepts guests on [`ALPN`] and plays the game with them. The
    /// session reports the seats and the record at once ([`HostSession::next`]). Natively, it must
    /// be started within a tokio runtime.
    ///
    /// The endpoint is the session's: it accepts only this game, and closing the session closes
    /// it.
    #[must_use]
    pub fn start(endpoint: Endpoint, host: Host<EndpointId>) -> Self {
        let (inputs, input_queue) = mpsc::unbounded_channel();
        let (commands, command_queue) = mpsc::unbounded_channel();
        let (updates, update_queue) = mpsc::unbounded_channel();
        let router = Router::builder(endpoint)
            .accept(
                ALPN,
                Acceptor {
                    inputs,
                    next: Arc::new(AtomicU64::new(0)),
                },
            )
            .spawn();
        task::spawn(drive(host, input_queue, command_queue, updates));
        Self {
            commands,
            updates: Mutex::new(update_queue),
            router,
        }
    }

    /// The ticket with which guests join: the endpoint's id and addresses, as they are now. In the
    /// browser, wait for the endpoint to be online first, so that the ticket names its relay.
    #[must_use]
    pub fn ticket(&self) -> EndpointTicket {
        EndpointTicket::new(self.router.endpoint().addr())
    }

    /// Plays a move from a seat here.
    ///
    /// # Errors
    ///
    /// If the host rejects the move ([`Host::play`]), or the session has ended.
    pub async fn play(&self, vertex: Vertex) -> Result<(), PlayError> {
        let (reply, answer) = oneshot::channel();
        self.commands
            .send(Command::Play { vertex, reply })
            .map_err(|_| PlayError::Ended)?;
        answer
            .await
            .map_err(|_| PlayError::Ended)?
            .map_err(PlayError::Rejected)
    }

    /// The next update; `None` once the session has ended. Concurrent calls each get the next
    /// update in turn.
    pub async fn next(&self) -> Option<HostUpdate> {
        self.updates.lock().await.recv().await
    }

    /// Ends the game: closes every connection with [`CloseCode::HostLeft`], then the endpoint.
    ///
    /// # Errors
    ///
    /// If a task of the router panicked.
    pub async fn close(&self) -> Result<(), JoinError> {
        if self.commands.send(Command::Close).is_ok() {
            // The driver drops its queue when it stops.
            self.commands.closed().await;
        }
        self.router.shutdown().await
    }
}

/// The router's handler of connections on [`ALPN`]: serves each one in the task the router
/// spawns for it.
#[derive(Debug)]
struct Acceptor {
    inputs: mpsc::UnboundedSender<Input>,
    /// The id of the next connection.
    next: Arc<AtomicU64>,
}

impl ProtocolHandler for Acceptor {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        let id = ConnectionId(self.next.fetch_add(1, Ordering::Relaxed));
        serve(connection, id, &self.inputs).await;
        Ok(())
    }
}

/// Serves one connection until it ends: the handshake, then the peer's messages to the driver
/// and the driver's to the peer. A peer of another version, one that sends no hello in time, or
/// one whose stream cannot be read further, is reported and disconnected.
async fn serve(connection: Connection, id: ConnectionId, inputs: &mpsc::UnboundedSender<Input>) {
    let peer = connection.remote_id();
    // The driver is gone only once the session is closing, and then the router stops this task;
    // so a failed send to it is not an error.
    let tell = |input: Input| {
        let _ = inputs.send(input);
    };
    let opened = time::timeout(frame::HANDSHAKE_TIMEOUT, async {
        let (mut send, mut recv) = connection.accept_bi().await.ok()?;
        let shaken = frame::handshake(&mut send, &mut recv, Hello { version: VERSION }).await;
        Some((send, recv, shaken))
    })
    .await;
    let (mut send, mut recv, shaken) = match opened {
        Ok(Some(opened)) => opened,
        // The connection ended before the peer opened its stream.
        Ok(None) => return,
        Err(_elapsed) => {
            tell(Input::Problem {
                peer,
                problem: Violation::Silent,
            });
            frame::close(&connection, CloseCode::Violation);
            return;
        }
    };
    match shaken {
        Ok(()) => {}
        Err(HandshakeError::Mismatch { ours, theirs }) => {
            tell(Input::Problem {
                peer,
                problem: Violation::VersionMismatch { ours, theirs },
            });
            frame::close(&connection, CloseCode::VersionMismatch);
            return;
        }
        Err(HandshakeError::Read(ReadError::Violation(problem))) => {
            tell(Input::Problem { peer, problem });
            frame::close(&connection, CloseCode::Violation);
            return;
        }
        Err(HandshakeError::Read(ReadError::Lost(_)) | HandshakeError::Ended) => {
            frame::close(&connection, CloseCode::Violation);
            return;
        }
        Err(HandshakeError::Write(_)) => return,
    }
    let (outbox, mut queue) = mpsc::channel(frame::BACKLOG_LIMIT);
    tell(Input::Connected {
        peer,
        id,
        connection: connection.clone(),
        outbox,
    });
    let reading = async {
        let mut tolerance = Tolerance::new();
        loop {
            match frame::read::<ToHost>(&mut recv).await {
                Ok(Some(message)) => tell(Input::Message { peer, id, message }),
                // A guest leaves by closing the connection, never by ending its stream.
                Ok(None) => {
                    frame::close(&connection, CloseCode::Violation);
                    break;
                }
                Err(ReadError::Violation(problem)) => {
                    tell(Input::Problem { peer, problem });
                    if let Some(left) = tolerance.after(problem) {
                        tolerance = left;
                    } else {
                        frame::close(&connection, CloseCode::Violation);
                        break;
                    }
                }
                Err(ReadError::Lost(_)) => break,
            }
        }
    };
    let writing = async {
        while let Some(message) = queue.recv().await {
            if frame::write(&mut send, &message).await.is_err() {
                return;
            }
        }
        // The driver let the connection go. It closed it already, unless it stopped.
        frame::close(&connection, CloseCode::HostLeft);
    };
    n0_future::future::race(reading, writing).await;
    tell(Input::Disconnected { peer, id });
}

/// The newest connection of a peer.
#[derive(Debug)]
struct Link {
    id: ConnectionId,
    connection: Connection,
    /// Holds at most [`frame::BACKLOG_LIMIT`] messages.
    outbox: mpsc::Sender<ToGuest>,
}

/// The driver's state: the host and the connections of the peers.
#[derive(Debug)]
struct Driver {
    host: Host<EndpointId>,
    links: HashMap<EndpointId, Link>,
    updates: mpsc::UnboundedSender<HostUpdate>,
}

/// What the driver does next.
enum Event {
    Input(Input),
    Command(Command),
    /// The session's handle is gone.
    Stop,
}

/// Runs the host until the session is closed or its handle dropped.
async fn drive(
    host: Host<EndpointId>,
    mut inputs: mpsc::UnboundedReceiver<Input>,
    mut commands: mpsc::UnboundedReceiver<Command>,
    updates: mpsc::UnboundedSender<HostUpdate>,
) {
    let mut driver = Driver {
        host,
        links: HashMap::new(),
        updates,
    };
    driver.report();
    loop {
        // Both branches are cancel-safe: a message stays queued until it is received.
        let event = tokio::select! {
            input = inputs.recv() => input.map_or(Event::Stop, Event::Input),
            command = commands.recv() => command.map_or(Event::Stop, Event::Command),
        };
        match event {
            Event::Input(input) => driver.input(input),
            Event::Command(Command::Play { vertex, reply }) => {
                let result = driver
                    .host
                    .play(vertex)
                    .map(|(host, effects)| driver.adopt(host, effects));
                // The caller may have stopped waiting.
                let _ = reply.send(result);
            }
            Event::Command(Command::Close) | Event::Stop => break,
        }
    }
    driver
        .links
        .values()
        .for_each(|link| frame::close(&link.connection, CloseCode::HostLeft));
}

impl Driver {
    /// Tells the session's handle the seats and the record.
    fn report(&self) {
        // The handle may be gone; the session then stops at its next event.
        let _ = self.updates.send(HostUpdate::Changed {
            seats: self.host.seats().to_vec(),
            record: self.host.replica().record(),
        });
    }

    /// Whether `id` is the newest connection of `peer`.
    fn current(&self, peer: &EndpointId, id: ConnectionId) -> bool {
        self.links.get(peer).is_some_and(|link| link.id == id)
    }

    /// Handles what a connection reported.
    fn input(&mut self, input: Input) {
        match input {
            Input::Connected {
                peer,
                id,
                connection,
                outbox,
            } => {
                let link = Link {
                    id,
                    connection,
                    outbox,
                };
                match self.links.remove(&peer) {
                    // A newer connection's handshake finished first: this one is the older.
                    Some(newer) if newer.id > link.id => {
                        frame::close(&link.connection, CloseCode::Replaced);
                        self.links.insert(peer, newer);
                    }
                    older => {
                        if let Some(older) = older {
                            frame::close(&older.connection, CloseCode::Replaced);
                        }
                        self.links.insert(peer, link);
                    }
                }
            }
            Input::Message { peer, id, message } => {
                if self.current(&peer, id) {
                    let (host, effects) = self.host.receive(&peer, message);
                    self.adopt(host, effects);
                }
            }
            Input::Disconnected { peer, id } => {
                if self.current(&peer, id) {
                    self.links.remove(&peer);
                    let (host, effects) = self.host.leave(&peer);
                    self.adopt(host, effects);
                }
            }
            Input::Problem { peer, problem } => {
                // As in `report`.
                let _ = self.updates.send(HostUpdate::Problem { peer, problem });
            }
        }
    }

    /// Takes on the host after an event, carries out its effects, and reports a change. A peer
    /// whose backlog is full is then disconnected.
    fn adopt(&mut self, host: Host<EndpointId>, effects: Vec<Effect<EndpointId>>) {
        let backlogged: Vec<EndpointId> = effects
            .into_iter()
            .filter_map(|effect| self.carry_out(effect))
            .collect();
        let changed = host != self.host;
        self.host = host;
        if changed {
            self.report();
        }
        for peer in backlogged {
            self.drop_backlogged(peer);
        }
    }

    /// Carries out an effect; the peer, if a message could not be queued for it because its
    /// backlog is full.
    fn carry_out(&mut self, effect: Effect<EndpointId>) -> Option<EndpointId> {
        match effect {
            Effect::Send { to, message } => {
                let link = self.links.get(&to)?;
                match link.outbox.try_send(message) {
                    // A connection that is gone reports its end next.
                    Ok(()) | Err(mpsc::error::TrySendError::Closed(_)) => None,
                    Err(mpsc::error::TrySendError::Full(_)) => Some(to),
                }
            }
            // The host closes a connection only after telling the peer that the game is full.
            Effect::Close { peer } => {
                if let Some(link) = self.links.remove(&peer) {
                    frame::close(&link.connection, CloseCode::Full);
                }
                None
            }
        }
    }

    /// Disconnects `peer`, which stopped reading, at once: what its connection reports from now
    /// on is ignored, so that it is not sent anything more.
    fn drop_backlogged(&mut self, peer: EndpointId) {
        if let Some(link) = self.links.remove(&peer) {
            frame::close(&link.connection, CloseCode::Violation);
            // As in `report`.
            let _ = self.updates.send(HostUpdate::Problem {
                peer,
                problem: Violation::Backlog,
            });
            let (host, effects) = self.host.leave(&peer);
            self.adopt(host, effects);
        }
    }
}
