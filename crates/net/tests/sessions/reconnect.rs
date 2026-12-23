//! A guest who loses its connection, or reloads, takes back its seat.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use chain_reaction_net::frame;
use chain_reaction_net::guest::{ConnectionStatus, End, GuestSession, GuestUpdate, Loss};
use chain_reaction_net::host::{HostSession, HostUpdate};
use chain_reaction_protocol::host::{Effect, Host, HostSeat, SeatChoice};
use chain_reaction_protocol::message::{ALPN, Hello, SeatView, ToHost, VERSION};
use chain_reaction_protocol::record::Replica;
use iroh::endpoint::Connection;
use iroh::protocol::{AcceptError, ProtocolHandler, Router};

use crate::support::{
    State, choose, endpoint, key, play_as_guest, play_as_host, rules, seat_of, until_guest,
    until_host, within,
};

/// Waits until the guest has a state of a started game in which it holds `seat`.
async fn seated(session: &mut GuestSession, seat: usize) -> State {
    until_guest(session, |update| match update {
        GuestUpdate::State { seats, record, .. }
            if !seats.contains(&SeatView::Open) && seats[seat] == SeatView::You =>
        {
            Some((seats, record))
        }
        GuestUpdate::State { .. }
        | GuestUpdate::Connection(ConnectionStatus::Connecting | ConnectionStatus::Connected) => {
            None
        }
        other @ (GuestUpdate::Connection(
            ConnectionStatus::Reconnecting { .. } | ConnectionStatus::Ended(_),
        )
        | GuestUpdate::Rejected { .. }
        | GuestUpdate::Problem(_)) => panic!("the guest reports {other:?}"),
    })
    .await
}

/// Waits until the host's game has `moves` moves, and returns it.
async fn host_at(host: &mut HostSession, moves: usize) -> Replica {
    until_host(host, |update| match update {
        HostUpdate::Changed { record, .. } => {
            let replica = Replica::from_record(&record).unwrap();
            (replica.moves().len() == moves).then_some(replica)
        }
        problem @ HostUpdate::Problem { .. } => panic!("the host reports {problem:?}"),
    })
    .await
}

/// Plays the host's first move once the game has started, and waits until the host and the
/// guest have seen it.
async fn first_move(host: &mut HostSession, guest: &mut GuestSession) {
    let replica = until_host(host, |update| match update {
        HostUpdate::Changed { seats, record } if !seats.contains(&HostSeat::Open) => {
            Some(Replica::from_record(&record).unwrap())
        }
        HostUpdate::Changed { .. } => None,
        problem @ HostUpdate::Problem { .. } => panic!("the host reports {problem:?}"),
    })
    .await;
    host.play(choose(&replica)).await.unwrap();
    host_at(host, 1).await;
    until_guest(guest, |update| match update {
        GuestUpdate::State { new_moves, .. } => (!new_moves.is_empty()).then_some(()),
        other @ (GuestUpdate::Connection(_)
        | GuestUpdate::Rejected { .. }
        | GuestUpdate::Problem(_)) => {
            panic!("the guest reports {other:?}")
        }
    })
    .await;
}

/// The guest's endpoint goes away (a reload, or a lost network); the host keeps the seat,
/// disconnected, and a new endpoint with the same key takes it back and plays on.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reloaded_guest_takes_back_its_seat() {
    let host = Host::new(rules(2), &[SeatChoice::Here, SeatChoice::Open]).unwrap();
    let mut session = HostSession::start(endpoint(key(1)).await, host);
    let address = session.ticket().endpoint_addr().clone();
    let peer = key(2).public();

    let before = endpoint(key(2)).await;
    let mut guest = GuestSession::join(before.clone(), address.clone());
    assert_eq!(seated(&mut guest, 1).await.1.moves, []);
    first_move(&mut session, &mut guest).await;

    before.close().await;
    until_host(&mut session, |update| match update {
        HostUpdate::Changed { seats, .. } => {
            (seat_of(&seats, peer) == Some((1, false))).then_some(())
        }
        problem @ HostUpdate::Problem { .. } => panic!("the host reports {problem:?}"),
    })
    .await;
    guest.close().await;

    let mut again = GuestSession::join(endpoint(key(2)).await, address);
    let seen = seated(&mut again, 1).await;
    assert_eq!(seen.1.moves.len(), 1, "the new session catches up");
    let host_play = play_as_host(&mut session);
    let guest_play = tokio::spawn(play_as_guest(again, Some(seen)));
    let record = host_play.await;
    let (theirs, again) = within(guest_play).await.unwrap();
    assert_eq!(theirs, record);
    again.close().await;
    session.close().await.unwrap();
}

/// A second connection from the same endpoint id (the same player in a duplicated tab) replaces
/// the first, which ends; the host keeps the seat connected, and the game goes on with the
/// second. If the end of the first connection were taken for the guest's, the seat would be
/// disconnected and the second session would hear nothing more.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_newer_connection_replaces_the_older() {
    let host = Host::new(rules(2), &[SeatChoice::Here, SeatChoice::Open]).unwrap();
    let mut session = HostSession::start(endpoint(key(1)).await, host);
    let address = session.ticket().endpoint_addr().clone();

    let mut first = GuestSession::join(endpoint(key(2)).await, address.clone());
    seated(&mut first, 1).await;
    first_move(&mut session, &mut first).await;

    let mut second = GuestSession::join(endpoint(key(2)).await, address);
    let seen = seated(&mut second, 1).await;
    assert_eq!(seen.1.moves.len(), 1);
    let end = until_guest(&mut first, |update| match update {
        GuestUpdate::Connection(ConnectionStatus::Ended(end)) => Some(end),
        GuestUpdate::State { .. } => None,
        other @ (GuestUpdate::Connection(
            ConnectionStatus::Connecting
            | ConnectionStatus::Connected
            | ConnectionStatus::Reconnecting { .. },
        )
        | GuestUpdate::Rejected { .. }
        | GuestUpdate::Problem(_)) => panic!("the first session reports {other:?}"),
    })
    .await;
    assert_eq!(end, End::Replaced);

    let host_play = play_as_host(&mut session);
    let guest_play = tokio::spawn(play_as_guest(second, Some(seen)));
    let record = host_play.await;
    let (theirs, second) = within(guest_play).await.unwrap();
    assert_eq!(theirs, record);
    second.close().await;
    session.close().await.unwrap();
}

/// A host that drops the first connection right after the guest joins, and seats the guest on
/// the second.
#[derive(Debug, Default)]
struct Flaky {
    connections: Arc<AtomicU32>,
}

impl ProtocolHandler for Flaky {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        let (mut send, mut recv) = connection.accept_bi().await?;
        frame::handshake(&mut send, &mut recv, Hello { version: VERSION })
            .await
            .unwrap();
        let join: ToHost = frame::read(&mut recv).await.unwrap().unwrap();
        assert_eq!(join, ToHost::Join);
        if self.connections.fetch_add(1, Ordering::SeqCst) == 0 {
            // Not one of the protocol's codes: to the guest, the connection is lost.
            connection.close(0u32.into(), b"");
        } else {
            let host = Host::new(rules(2), &[SeatChoice::Here, SeatChoice::Open]).unwrap();
            let (_, effects) = host.receive(&connection.remote_id(), join);
            for effect in effects {
                if let Effect::Send { message, .. } = effect {
                    frame::write(&mut send, &message).await.unwrap();
                }
            }
            connection.closed().await;
        }
        Ok(())
    }
}

/// When the connection is lost, the guest says so, waits, reconnects and joins again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lost_connection_is_retried() {
    let router = Router::builder(endpoint(key(1)).await)
        .accept(ALPN, Flaky::default())
        .spawn();
    let mut guest = GuestSession::join(endpoint(key(2)).await, router.endpoint().addr());
    let updates = until_guest(&mut guest, {
        let mut seen = Vec::new();
        move |update| {
            let done = matches!(update, GuestUpdate::State { .. });
            seen.push(update);
            done.then(|| seen.clone())
        }
    })
    .await;
    let statuses: Vec<ConnectionStatus> = updates
        .iter()
        .filter_map(|update| match update {
            GuestUpdate::Connection(status) => Some(*status),
            GuestUpdate::State { .. } | GuestUpdate::Rejected { .. } | GuestUpdate::Problem(_) => {
                None
            }
        })
        .collect();
    assert_eq!(
        statuses,
        [
            ConnectionStatus::Connecting,
            ConnectionStatus::Connected,
            ConnectionStatus::Reconnecting {
                attempt: 1,
                cause: Loss::Dropped,
            },
            ConnectionStatus::Connected,
        ]
    );
    assert!(
        !updates
            .iter()
            .any(|update| matches!(update, GuestUpdate::Problem(_)))
    );
    guest.close().await;
    router.shutdown().await.unwrap();
}
