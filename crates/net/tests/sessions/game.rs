//! A host and two guests play a game to its end and agree on it; a third guest is refused.

use chain_reaction_net::guest::{ConnectionStatus, End, GuestSession, GuestUpdate};
use chain_reaction_net::host::HostSession;
use chain_reaction_protocol::host::{Host, SeatChoice};
use chain_reaction_protocol::record::Replica;

use crate::support::{endpoint, key, play_as_guest, play_as_host, rules, until_guest, within};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_game_is_played_to_its_end_and_a_late_guest_is_refused() {
    let host = Host::new(
        rules(3),
        &[SeatChoice::Open, SeatChoice::Here, SeatChoice::Open],
    )
    .unwrap();
    let mut session = HostSession::start(endpoint(key(1)).await, host);
    let address = session.ticket().endpoint_addr().clone();

    let guests = [key(2), key(3)].map(|key| {
        let address = address.clone();
        tokio::spawn(async move {
            play_as_guest(GuestSession::join(endpoint(key).await, address), None).await
        })
    });
    let record = play_as_host(&mut session).await;
    for guest in guests {
        let (theirs, guest) = within(guest).await.unwrap();
        assert_eq!(theirs, record);
        guest.close().await;
    }
    let replica = Replica::from_record(&record).unwrap();
    assert_eq!(replica.to_move(), None, "the game is over");
    assert_ne!(record.moves, []);

    let mut late = GuestSession::join(endpoint(key(4)).await, address);
    let end = until_guest(&mut late, |update| match update {
        GuestUpdate::Connection(ConnectionStatus::Ended(end)) => Some(end),
        GuestUpdate::Connection(ConnectionStatus::Connecting | ConnectionStatus::Connected) => None,
        other @ (GuestUpdate::Connection(ConnectionStatus::Reconnecting { .. })
        | GuestUpdate::State { .. }
        | GuestUpdate::Rejected { .. }
        | GuestUpdate::Problem(_)) => panic!("the late guest reports {other:?}"),
    })
    .await;
    assert_eq!(end, End::Full);
    session.close().await.unwrap();
}
