//! Local endpoints, and players that pick their moves deterministically.

use std::future::Future;
use std::time::Duration;

use chain_reaction_net::guest::{ConnectionStatus, GuestSession, GuestUpdate};
use chain_reaction_net::host::{HostSession, HostUpdate};
use chain_reaction_protocol::grid::{Board, EndRule, Rules, Setup, Vertex};
use chain_reaction_protocol::host::HostSeat;
use chain_reaction_protocol::message::{ALPN, SeatView};
use chain_reaction_protocol::record::{Record, Replica};
use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointId, RelayMode, SecretKey};

/// How long any step may take. Generous: on 127.0.0.1 every step takes milliseconds, and a
/// reconnection waits a second.
const PATIENCE: Duration = Duration::from_secs(30);

/// `future`'s output, or a failure if it takes longer than [`PATIENCE`].
pub async fn within<T>(future: impl Future<Output = T>) -> T {
    tokio::time::timeout(PATIENCE, future)
        .await
        .expect("timed out")
}

/// The secret key numbered `seed`: tests name their peers.
pub fn key(seed: u8) -> SecretKey {
    SecretKey::from_bytes(&[seed; 32])
}

/// An endpoint with `key` on 127.0.0.1, with no relay and no address lookup.
pub async fn endpoint(key: SecretKey) -> Endpoint {
    Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .alpns(vec![ALPN.to_vec()])
        .secret_key(key)
        .bind_addr("127.0.0.1:0")
        .unwrap()
        .bind()
        .await
        .unwrap()
}

/// Rules of a game with `players` players on a 3 × 3 classic grid, won by the most chips.
pub fn rules(players: u32) -> Rules {
    Rules::new(Setup {
        rows: 3,
        cols: 3,
        players,
        board: Board::Classic,
        end_rule: EndRule::MostChips,
    })
    .unwrap()
}

/// The move every player makes: one of the legal moves, picked by the number of moves made.
pub fn choose(replica: &Replica) -> Vertex {
    let rules = replica.rules();
    let legal: Vec<Vertex> = replica
        .game()
        .legal_moves()
        .map(|cell| rules.vertex(cell).unwrap())
        .collect();
    legal[usize::try_from(replica.ply()).unwrap() * 7 % legal.len()]
}

/// Plays the seats here until the game is over, and returns its record. Every update must be a
/// change: no peer breaks the protocol. A change of the seats alone repeats a record, which is
/// answered once.
pub async fn play_as_host(session: &mut HostSession) -> Record {
    let mut answered = None;
    loop {
        match within(session.next()).await.unwrap() {
            HostUpdate::Changed { seats, record } => {
                let replica = Replica::from_record(&record).unwrap();
                let Some(player) = replica.to_move() else {
                    return record;
                };
                let started = !seats.contains(&HostSeat::Open);
                if started
                    && seats[usize::from(player.index())] == HostSeat::Here
                    && answered != Some(replica.ply())
                {
                    answered = Some(replica.ply());
                    session.play(choose(&replica)).await.unwrap();
                }
            }
            problem @ HostUpdate::Problem { .. } => panic!("the host reports {problem:?}"),
        }
    }
}

/// A state the guest was told: the seats and the record.
pub type State = (Vec<SeatView>, Record);

/// Plays the guest's seat until the game is over, from `seen`, the last state the guest was told
/// if it was read already, and returns the record and the session. The connection must stay up.
/// Like [`play_as_host`], it answers each record once.
pub async fn play_as_guest(session: GuestSession, seen: Option<State>) -> (Record, GuestSession) {
    let mut state = seen;
    let mut answered = None;
    loop {
        if let Some((seats, record)) = state.take() {
            let replica = Replica::from_record(&record).unwrap();
            let Some(player) = replica.to_move() else {
                return (record, session);
            };
            let started = !seats.contains(&SeatView::Open);
            if started
                && seats[usize::from(player.index())] == SeatView::You
                && answered != Some(replica.ply())
            {
                answered = Some(replica.ply());
                session.play(choose(&replica)).await.unwrap();
            }
        }
        match within(session.next()).await.unwrap() {
            GuestUpdate::State { seats, record, .. } => state = Some((seats, record)),
            GuestUpdate::Connection(ConnectionStatus::Connecting | ConnectionStatus::Connected) => {
            }
            other @ (GuestUpdate::Connection(
                ConnectionStatus::Reconnecting { .. } | ConnectionStatus::Ended(_),
            )
            | GuestUpdate::Rejected { .. }
            | GuestUpdate::Problem(_)) => panic!("the guest reports {other:?}"),
        }
    }
}

/// Reads the session's updates until `wanted` picks one.
pub async fn until_guest<T>(
    session: &mut GuestSession,
    mut wanted: impl FnMut(GuestUpdate) -> Option<T>,
) -> T {
    within(async {
        loop {
            if let Some(found) = wanted(session.next().await.unwrap()) {
                return found;
            }
        }
    })
    .await
}

/// Reads the host's updates until `wanted` picks one.
pub async fn until_host<T>(
    session: &mut HostSession,
    mut wanted: impl FnMut(HostUpdate) -> Option<T>,
) -> T {
    within(async {
        loop {
            if let Some(found) = wanted(session.next().await.unwrap()) {
                return found;
            }
        }
    })
    .await
}

/// A frame holding `body`: its length in 4 bytes, big-endian, then the body.
pub fn framed(body: &[u8]) -> Vec<u8> {
    let length = u32::try_from(body.len()).unwrap();
    length
        .to_be_bytes()
        .into_iter()
        .chain(body.iter().copied())
        .collect()
}

/// The seat `peer` holds, as the host knows it, connected or not.
pub fn seat_of(seats: &[HostSeat<EndpointId>], peer: EndpointId) -> Option<(usize, bool)> {
    seats
        .iter()
        .enumerate()
        .find_map(|(index, seat)| match seat {
            HostSeat::Guest {
                peer: holder,
                connected,
            } if *holder == peer => Some((index, *connected)),
            HostSeat::Guest { .. } | HostSeat::Here | HostSeat::Open => None,
        })
}
