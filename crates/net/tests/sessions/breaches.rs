//! A guest that breaks the protocol, met by a real host session: each breach is reported, a
//! malformed frame is borne (a few times) and play goes on, and any other breach (an oversized or
//! truncated frame, silence, a peer that stops reading) closes the connection with
//! [`CloseCode::Violation`].

use chain_reaction_net::frame::{
    self, BACKLOG_LIMIT, CloseCode, HANDSHAKE_TIMEOUT, MALFORMED_LIMIT, Violation,
};
use chain_reaction_net::host::{HostSession, HostUpdate};
use chain_reaction_protocol::grid::Vertex;
use chain_reaction_protocol::host::{Host, SeatChoice};
use chain_reaction_protocol::message::{
    ALPN, Hello, MAX_FRAME, SeatView, ToGuest, ToHost, VERSION,
};
use iroh::endpoint::{Connection, QuicTransportConfig, RecvStream, SendStream, VarInt, presets};
use iroh::{Endpoint, RelayMode};

use crate::support::{endpoint, framed, key, rules, seat_of, until_host, within};

/// A raw guest's connection, after the handshake, to a host session with a seat here and one
/// open; with the guest's endpoint. The endpoint and the connection must be bound for as long as
/// the test uses the streams: dropping them closes the connection.
struct Raw {
    session: HostSession,
    endpoint: Endpoint,
    connection: Connection,
    send: SendStream,
    recv: RecvStream,
}

/// A host session and a raw guest connected to it.
async fn raw_guest() -> Raw {
    let host = Host::new(rules(2), &[SeatChoice::Here, SeatChoice::Open]).unwrap();
    let session = HostSession::start(endpoint(key(1)).await, host);
    let guest = endpoint(key(2)).await;
    let connection = guest
        .connect(session.ticket().endpoint_addr().clone(), ALPN)
        .await
        .unwrap();
    let (mut send, mut recv) = connection.open_bi().await.unwrap();
    frame::handshake(&mut send, &mut recv, Hello { version: VERSION })
        .await
        .unwrap();
    Raw {
        session,
        endpoint: guest,
        connection,
        send,
        recv,
    }
}

/// The next problem the host reports.
async fn problem(session: &mut HostSession) -> Violation {
    until_host(session, |update| match update {
        HostUpdate::Problem { peer, problem } => {
            assert_eq!(peer, key(2).public());
            Some(problem)
        }
        HostUpdate::Changed { .. } => None,
    })
    .await
}

/// How the host closed the raw guest's connection.
async fn closed(connection: &Connection) -> Option<(CloseCode, Option<u32>)> {
    frame::closed_by_peer(&within(connection.closed()).await)
}

/// A frame that does not hold a message: 0xff is no variant of `ToHost`.
const MALFORMED: [u8; 5] = [0, 0, 0, 1, 0xff];

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_malformed_frame_is_reported_and_play_goes_on() {
    let Raw {
        mut session,
        endpoint: _endpoint,
        connection: _connection,
        mut send,
        mut recv,
    } = raw_guest().await;
    send.write_all(&MALFORMED).await.unwrap();
    frame::write(&mut send, &ToHost::Join).await.unwrap();
    assert_eq!(problem(&mut session).await, Violation::Malformed);
    let state: ToGuest = within(frame::read(&mut recv)).await.unwrap().unwrap();
    assert!(
        matches!(&state, ToGuest::State { seats, .. } if seats == &[SeatView::Host, SeatView::You]),
        "{state:?}"
    );
    session.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn malformed_frames_beyond_the_limit_close_the_connection() {
    let Raw {
        mut session,
        endpoint: _endpoint,
        connection,
        mut send,
        recv: _recv,
    } = raw_guest().await;
    let frames: Vec<u8> = (0..=MALFORMED_LIMIT).flat_map(|_| MALFORMED).collect();
    send.write_all(&frames).await.unwrap();
    for _ in 0..=MALFORMED_LIMIT {
        assert_eq!(problem(&mut session).await, Violation::Malformed);
    }
    assert_eq!(
        closed(&connection).await,
        Some((CloseCode::Violation, None))
    );
    session.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_oversized_frame_closes_the_connection() {
    let Raw {
        mut session,
        endpoint: _endpoint,
        connection,
        mut send,
        recv: _recv,
    } = raw_guest().await;
    let length = u32::try_from(MAX_FRAME).unwrap() + 1;
    send.write_all(&length.to_be_bytes()).await.unwrap();
    assert_eq!(problem(&mut session).await, Violation::TooLarge { length });
    assert_eq!(
        closed(&connection).await,
        Some((CloseCode::Violation, None))
    );
    session.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_frame_cut_short_closes_the_connection() {
    let Raw {
        mut session,
        endpoint: _endpoint,
        connection,
        mut send,
        recv: _recv,
    } = raw_guest().await;
    let frame = framed(&[0; 10]);
    send.write_all(&frame[..7]).await.unwrap();
    send.finish().unwrap();
    assert_eq!(problem(&mut session).await, Violation::Truncated);
    assert_eq!(
        closed(&connection).await,
        Some((CloseCode::Violation, None))
    );
    session.close().await.unwrap();
}

/// A peer that opens its stream but never says hello is closed once the handshake's time is up.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_silent_peer_is_closed() {
    let host = Host::new(rules(2), &[SeatChoice::Here, SeatChoice::Open]).unwrap();
    let mut session = HostSession::start(endpoint(key(1)).await, host);
    let guest = endpoint(key(2)).await;
    let connection = guest
        .connect(session.ticket().endpoint_addr().clone(), ALPN)
        .await
        .unwrap();
    // A stream reaches the other side only with its first bytes, so the host's wait for it is
    // the one that times out.
    let (_send, _recv) = connection.open_bi().await.unwrap();
    let started = tokio::time::Instant::now();
    assert_eq!(problem(&mut session).await, Violation::Silent);
    assert!(started.elapsed() >= HANDSHAKE_TIMEOUT / 2);
    assert_eq!(
        closed(&connection).await,
        Some((CloseCode::Violation, None))
    );
    session.close().await.unwrap();
}

/// A guest that joins, then stops reading and sends moves out of turn: each is rejected, the
/// rejections pile up behind its small receive window, and the host disconnects it once
/// [`BACKLOG_LIMIT`] of them wait.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_peer_that_stops_reading_is_disconnected() {
    let host = Host::new(rules(2), &[SeatChoice::Here, SeatChoice::Open]).unwrap();
    let mut session = HostSession::start(endpoint(key(1)).await, host);
    let small = QuicTransportConfig::builder()
        .stream_receive_window(VarInt::from_u32(512))
        .build();
    let guest = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .transport_config(small)
        .secret_key(key(2))
        .bind_addr("127.0.0.1:0")
        .unwrap()
        .bind()
        .await
        .unwrap();
    let connection = guest
        .connect(session.ticket().endpoint_addr().clone(), ALPN)
        .await
        .unwrap();
    let (mut send, mut recv) = connection.open_bi().await.unwrap();
    frame::handshake(&mut send, &mut recv, Hello { version: VERSION })
        .await
        .unwrap();
    frame::write(&mut send, &ToHost::Join).await.unwrap();
    // The host's player moves first, so each of these is out of turn.
    let out_of_turn = ToHost::Move {
        ply: 0,
        vertex: Vertex(0),
    };
    for _ in 0..BACKLOG_LIMIT * 8 {
        // The host may close the connection before all of them are written.
        if frame::write(&mut send, &out_of_turn).await.is_err() {
            break;
        }
    }
    assert_eq!(problem(&mut session).await, Violation::Backlog);
    assert_eq!(
        closed(&connection).await,
        Some((CloseCode::Violation, None))
    );
    // The game had started, so the guest keeps its seat, disconnected.
    until_host(&mut session, |update| match update {
        HostUpdate::Changed { seats, .. } => {
            (seat_of(&seats, key(2).public()) == Some((1, false))).then_some(())
        }
        problem @ HostUpdate::Problem { .. } => panic!("the host reports {problem:?}"),
    })
    .await;
    drop(recv);
    session.close().await.unwrap();
}
