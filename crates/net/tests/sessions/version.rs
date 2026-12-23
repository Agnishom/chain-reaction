//! A peer of another version is met with an explicit mismatch, on both sides.

use chain_reaction_net::frame::{self, CloseCode, HandshakeError, Violation};
use chain_reaction_net::guest::{ConnectionStatus, End, GuestSession, GuestUpdate};
use chain_reaction_net::host::{HostSession, HostUpdate};
use chain_reaction_protocol::host::{Host, SeatChoice};
use chain_reaction_protocol::message::{ALPN, Hello, VERSION};
use iroh::endpoint::Connection;
use iroh::protocol::{AcceptError, ProtocolHandler, Router};

use crate::support::{endpoint, key, rules, until_guest, until_host, within};

/// The other version.
const OTHER: u32 = VERSION + 1;

/// A guest of another version: the host reports it and closes the connection, telling its own.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_host_refuses_a_guest_of_another_version() {
    let host = Host::new(rules(2), &[SeatChoice::Here, SeatChoice::Open]).unwrap();
    let mut session = HostSession::start(endpoint(key(1)).await, host);
    let guest = endpoint(key(2)).await;
    let connection = guest
        .connect(session.ticket().endpoint_addr().clone(), ALPN)
        .await
        .unwrap();
    let (mut send, mut recv) = connection.open_bi().await.unwrap();
    let handshake = frame::handshake(&mut send, &mut recv, Hello { version: OTHER }).await;
    // The host's hello may arrive before its closing, or be discarded by it.
    assert!(
        matches!(
            handshake,
            Err(HandshakeError::Mismatch {
                ours: OTHER,
                theirs: VERSION
            } | HandshakeError::Read(_))
        ),
        "{handshake:?}"
    );
    let closed = within(connection.closed()).await;
    assert_eq!(
        frame::closed_by_peer(&closed),
        Some((CloseCode::VersionMismatch, Some(VERSION)))
    );
    let reported = until_host(&mut session, |update| match update {
        HostUpdate::Problem { peer, problem } => Some((peer, problem)),
        HostUpdate::Changed { .. } => None,
    })
    .await;
    assert_eq!(
        reported,
        (
            key(2).public(),
            Violation::VersionMismatch {
                ours: VERSION,
                theirs: OTHER
            }
        )
    );
    session.close().await.unwrap();
}

/// A host of another version.
#[derive(Debug)]
struct Other;

impl ProtocolHandler for Other {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        let (mut send, mut recv) = connection.accept_bi().await?;
        let handshake = frame::handshake(&mut send, &mut recv, Hello { version: OTHER }).await;
        assert_eq!(
            handshake,
            Err(HandshakeError::Mismatch {
                ours: OTHER,
                theirs: VERSION
            })
        );
        connection.closed().await;
        Ok(())
    }
}

/// A host of another version: the guest's session ends with the mismatch, without retrying.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guest_stops_at_a_host_of_another_version() {
    let router = Router::builder(endpoint(key(1)).await)
        .accept(ALPN, Other)
        .spawn();
    let mut guest = GuestSession::join(endpoint(key(2)).await, router.endpoint().addr());
    let end = until_guest(&mut guest, |update| match update {
        GuestUpdate::Connection(ConnectionStatus::Ended(end)) => Some(end),
        GuestUpdate::Connection(ConnectionStatus::Connecting) => None,
        other @ (GuestUpdate::Connection(
            ConnectionStatus::Connected | ConnectionStatus::Reconnecting { .. },
        )
        | GuestUpdate::State { .. }
        | GuestUpdate::Rejected { .. }
        | GuestUpdate::Problem(_)) => panic!("the guest reports {other:?}"),
    })
    .await;
    assert_eq!(
        end,
        End::VersionMismatch {
            ours: VERSION,
            theirs: Some(OTHER)
        }
    );
    router.shutdown().await.unwrap();
}
