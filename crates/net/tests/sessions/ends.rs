//! How a guest's session meets a host that fails or misbehaves, and how sessions end: a host that
//! breaks the protocol, sends a state that does not extend the guest's game or repeats one,
//! rejects a move, says nothing, closes for a version it does not name, ends the game, or does not serve the game at
//! all; a guest that leaves while reconnecting, or before the start.

use chain_reaction_net::frame::{self, CloseCode, Violation};
use chain_reaction_net::guest::{
    ConnectionStatus, End, GuestProblem, GuestSession, GuestUpdate, Loss,
};
use chain_reaction_net::host::{HostSession, HostUpdate};
use chain_reaction_protocol::grid::Vertex;
use chain_reaction_protocol::guest::Problem;
use chain_reaction_protocol::host::{Host, HostSeat, SeatChoice};
use chain_reaction_protocol::message::{
    self, ALPN, Hello, MAX_FRAME, Rejection, SeatView, ToGuest, ToHost, VERSION,
};
use chain_reaction_protocol::record::{Divergence, Record};
use iroh::endpoint::{Connection, VarInt};
use iroh::protocol::{AcceptError, ProtocolHandler, Router};

use crate::support::{endpoint, framed, key, rules, seat_of, until_guest, until_host};

/// A host that follows a script on each connection.
#[derive(Debug, Clone)]
enum Scripted {
    /// Says nothing, until the guest closes the connection.
    Silent,
    /// Does the handshake, reads the guest's join, writes these bytes, then waits for the guest
    /// to close the connection.
    Write(Vec<u8>),
    /// Does the handshake, reads the guest's join, then closes the connection with this code and
    /// reason.
    Close(u32, Vec<u8>),
}

impl ProtocolHandler for Scripted {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        let (mut send, mut recv) = connection.accept_bi().await?;
        let then = match self {
            Self::Silent => {
                connection.closed().await;
                return Ok(());
            }
            Self::Write(_) | Self::Close(..) => self,
        };
        frame::handshake(&mut send, &mut recv, Hello { version: VERSION })
            .await
            .unwrap();
        let join: ToHost = frame::read(&mut recv).await.unwrap().unwrap();
        assert_eq!(join, ToHost::Join);
        match then {
            Self::Silent => {}
            Self::Write(bytes) => {
                send.write_all(bytes).await.unwrap();
                connection.closed().await;
            }
            Self::Close(code, reason) => connection.close(VarInt::from_u32(*code), reason),
        }
        Ok(())
    }
}

/// A guest of a scripted host: its session and the host's router.
async fn guest_of(script: Scripted) -> (GuestSession, Router) {
    let router = Router::builder(endpoint(key(1)).await)
        .accept(ALPN, script)
        .spawn();
    let guest = GuestSession::join(endpoint(key(2)).await, router.endpoint().addr());
    (guest, router)
}

/// A frame holding `message`.
fn encoded(message: &ToGuest) -> Vec<u8> {
    framed(&message::encode(message).unwrap())
}

/// A state of a 2-player game on a 3 × 3 grid, in which the guest holds the second seat.
fn state(moves: Vec<Vertex>) -> ToGuest {
    ToGuest::State {
        seats: vec![SeatView::Host, SeatView::You],
        record: Record {
            setup: rules(2).setup().clone(),
            moves,
        },
    }
}

/// The first update other than a connection that is being made or made.
async fn next_news(guest: &mut GuestSession) -> GuestUpdate {
    until_guest(guest, |update| match update {
        GuestUpdate::Connection(ConnectionStatus::Connecting | ConnectionStatus::Connected) => None,
        other @ (GuestUpdate::Connection(
            ConnectionStatus::Reconnecting { .. } | ConnectionStatus::Ended(_),
        )
        | GuestUpdate::State { .. }
        | GuestUpdate::Rejected { .. }
        | GuestUpdate::Problem(_)) => Some(other),
    })
    .await
}

/// A state that drops a move the guest has seen is reported, and not adopted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_state_that_does_not_extend_the_game_is_reported() {
    let bytes = [state(vec![Vertex(0)]), state(Vec::new())]
        .iter()
        .flat_map(encoded)
        .collect();
    let (mut guest, router) = guest_of(Scripted::Write(bytes)).await;
    assert!(matches!(
        next_news(&mut guest).await,
        GuestUpdate::State { .. }
    ));
    assert_eq!(
        next_news(&mut guest).await,
        GuestUpdate::Problem(GuestProblem::State(Problem::Divergence(
            Divergence::Shorter
        )))
    );
    guest.close().await;
    router.shutdown().await.unwrap();
}

/// A rejection from the host reaches the guest as sent.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_rejection_is_reported() {
    let rejected = ToGuest::Rejected {
        ply: 0,
        vertex: Vertex(4),
        reason: Rejection::NotYourTurn,
    };
    let bytes = [state(Vec::new()), rejected]
        .iter()
        .flat_map(encoded)
        .collect();
    let (mut guest, router) = guest_of(Scripted::Write(bytes)).await;
    assert!(matches!(
        next_news(&mut guest).await,
        GuestUpdate::State { .. }
    ));
    assert_eq!(
        next_news(&mut guest).await,
        GuestUpdate::Rejected {
            ply: 0,
            vertex: Vertex(4),
            reason: Rejection::NotYourTurn
        }
    );
    guest.close().await;
    router.shutdown().await.unwrap();
}

/// A state that changes nothing is not reported again: a host cannot flood the guest with them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_repeated_state_is_reported_once() {
    let rejected = ToGuest::Rejected {
        ply: 0,
        vertex: Vertex(4),
        reason: Rejection::NotYourTurn,
    };
    let bytes = [
        state(Vec::new()),
        state(Vec::new()),
        state(Vec::new()),
        rejected,
    ]
    .iter()
    .flat_map(encoded)
    .collect();
    let (mut guest, router) = guest_of(Scripted::Write(bytes)).await;
    assert!(matches!(
        next_news(&mut guest).await,
        GuestUpdate::State { .. }
    ));
    assert!(matches!(
        next_news(&mut guest).await,
        GuestUpdate::Rejected { .. }
    ));
    guest.close().await;
    router.shutdown().await.unwrap();
}

/// A frame too large to read is reported, and the guest gives up the connection and reconnects,
/// saying why.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_oversized_frame_makes_the_guest_reconnect() {
    let length = u32::try_from(MAX_FRAME).unwrap() + 1;
    let (mut guest, router) = guest_of(Scripted::Write(length.to_be_bytes().to_vec())).await;
    assert_eq!(
        next_news(&mut guest).await,
        GuestUpdate::Problem(GuestProblem::Violation(Violation::TooLarge { length }))
    );
    assert_eq!(
        next_news(&mut guest).await,
        GuestUpdate::Connection(ConnectionStatus::Reconnecting {
            attempt: 1,
            cause: Loss::Breach
        })
    );
    guest.close().await;
    router.shutdown().await.unwrap();
}

/// A host that closes the connection for a version mismatch ends the session, even if its reason
/// does not say which version it speaks.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_version_mismatch_ends_the_session_even_unexplained() {
    let mismatch = VarInt::from(CloseCode::VersionMismatch).into_inner();
    let (mut guest, router) = guest_of(Scripted::Close(
        u32::try_from(mismatch).unwrap(),
        b"not a hello".to_vec(),
    ))
    .await;
    assert_eq!(
        next_news(&mut guest).await,
        GuestUpdate::Connection(ConnectionStatus::Ended(End::VersionMismatch {
            ours: VERSION,
            theirs: None
        }))
    );
    router.shutdown().await.unwrap();
}

/// A host that says nothing: the guest's attempt times out, and it says so.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_silent_host_times_out() {
    let (mut guest, router) = guest_of(Scripted::Silent).await;
    assert_eq!(
        next_news(&mut guest).await,
        GuestUpdate::Connection(ConnectionStatus::Reconnecting {
            attempt: 1,
            cause: Loss::TimedOut
        })
    );
    guest.close().await;
    router.shutdown().await.unwrap();
}

/// A guest that leaves while it waits to reconnect ends its session as left.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guest_leaves_while_reconnecting() {
    // Not one of the protocol's codes: to the guest, the connection is lost.
    let (mut guest, router) = guest_of(Scripted::Close(0, Vec::new())).await;
    assert_eq!(
        next_news(&mut guest).await,
        GuestUpdate::Connection(ConnectionStatus::Reconnecting {
            attempt: 1,
            cause: Loss::Dropped
        })
    );
    guest.close().await;
    assert_eq!(
        next_news(&mut guest).await,
        GuestUpdate::Connection(ConnectionStatus::Ended(End::Left))
    );
    router.shutdown().await.unwrap();
}

/// An endpoint that does not serve the game turns the guest down, and the guest stops.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_endpoint_that_does_not_serve_the_game_ends_the_session() {
    let other = Router::builder(endpoint(key(1)).await)
        .accept(b"another/protocol", Scripted::Silent)
        .spawn();
    let mut guest = GuestSession::join(endpoint(key(2)).await, other.endpoint().addr());
    assert_eq!(
        next_news(&mut guest).await,
        GuestUpdate::Connection(ConnectionStatus::Ended(End::Refused))
    );
    other.shutdown().await.unwrap();
}

/// A guest whose own endpoint is closed cannot connect, and stops at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_closed_endpoint_ends_the_session() {
    let host = Host::new(rules(2), &[SeatChoice::Here, SeatChoice::Open]).unwrap();
    let session = HostSession::start(endpoint(key(1)).await, host);
    let closed = endpoint(key(2)).await;
    closed.close().await;
    let mut guest = GuestSession::join(closed, session.ticket().endpoint_addr().clone());
    assert_eq!(
        next_news(&mut guest).await,
        GuestUpdate::Connection(ConnectionStatus::Ended(End::EndpointClosed))
    );
    session.close().await.unwrap();
}

/// The host ends the game while a guest is seated: the guest's session ends, and says why.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closing_the_host_ends_its_guests_sessions() {
    let host = Host::new(rules(2), &[SeatChoice::Here, SeatChoice::Open]).unwrap();
    let session = HostSession::start(endpoint(key(1)).await, host);
    let mut guest = GuestSession::join(
        endpoint(key(2)).await,
        session.ticket().endpoint_addr().clone(),
    );
    assert!(matches!(
        next_news(&mut guest).await,
        GuestUpdate::State { .. }
    ));
    session.close().await.unwrap();
    assert_eq!(
        next_news(&mut guest).await,
        GuestUpdate::Connection(ConnectionStatus::Ended(End::HostLeft))
    );
}

/// A guest who leaves the lobby gives up its seat, which opens again for the next guest.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guest_who_leaves_the_lobby_gives_up_its_seat() {
    let host = Host::new(
        rules(3),
        &[SeatChoice::Here, SeatChoice::Open, SeatChoice::Open],
    )
    .unwrap();
    let mut session = HostSession::start(endpoint(key(1)).await, host);
    let address = session.ticket().endpoint_addr().clone();
    let peer = key(2).public();
    // The endpoint stays the test's, to close once the guest has left, as the bindings do: an
    // endpoint dropped instead may not get to tell the host that the connection is closed.
    let leaving = endpoint(key(2)).await;
    let mut guest = GuestSession::join(leaving.clone(), address.clone());
    assert!(matches!(
        next_news(&mut guest).await,
        GuestUpdate::State { .. }
    ));
    until_host(&mut session, |update| match update {
        HostUpdate::Changed { seats, .. } => {
            (seat_of(&seats, peer) == Some((1, true))).then_some(())
        }
        problem @ HostUpdate::Problem { .. } => panic!("the host reports {problem:?}"),
    })
    .await;
    guest.close().await;
    leaving.close().await;
    let seats = until_host(&mut session, |update| match update {
        HostUpdate::Changed { seats, .. } => seat_of(&seats, peer).is_none().then_some(seats),
        problem @ HostUpdate::Problem { .. } => panic!("the host reports {problem:?}"),
    })
    .await;
    assert_eq!(seats, [HostSeat::Here, HostSeat::Open, HostSeat::Open]);

    let mut next = GuestSession::join(endpoint(key(3)).await, address);
    let you = until_guest(&mut next, |update| match update {
        GuestUpdate::State { seats, .. } => seats.iter().position(|seat| *seat == SeatView::You),
        GuestUpdate::Connection(ConnectionStatus::Connecting | ConnectionStatus::Connected) => None,
        other @ (GuestUpdate::Connection(_)
        | GuestUpdate::Rejected { .. }
        | GuestUpdate::Problem(_)) => panic!("the next guest reports {other:?}"),
    })
    .await;
    assert_eq!(you, 1, "the next guest takes the seat given up");
    next.close().await;
    session.close().await.unwrap();
}
