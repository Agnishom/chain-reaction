//! The host plays a move only in turn, and seats follow their holders. Random peers join, leave
//! and send moves (in turn or not, fresh or stale, allowed or not), and the host's own players try
//! moves too.
//!
//! - A guest's move is played exactly when the game has started, the player to move is the
//!   sender's, the move follows the moves made, and it is allowed; a move here, exactly when the
//!   game has started, the player to move is here, and the move is allowed. A move that is not
//!   played changes nothing, and the sender is told the first reason, in the order of
//!   `Rejection`'s variants, with the move as sent.
//! - A join or a leave changes the seat of its peer only. A join seats the peer (in its own seat,
//!   or the first open one) and connects it, or, if it holds none and none is open, refuses it.
//!   A leave opens the peer's seat before the start, and after it only marks the peer
//!   disconnected. Once the game has started, every seat keeps its holder.

use chain_reaction_protocol::grid::Vertex;
use chain_reaction_protocol::host::{Effect, Host, HostSeat, SeatChoice};
use chain_reaction_protocol::message::{Rejection, ToGuest, ToHost};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;

use crate::support::{legal, rules, seat_choices, vertex_count};

/// Something that happens to the host.
#[derive(Clone, Debug)]
enum Action {
    Join {
        peer: Index,
    },
    Leave {
        peer: Index,
    },
    /// A move from a peer: a legal vertex or any (`pick`), at the right ply or another.
    Move {
        peer: Index,
        pick: Pick,
        ply: Ply,
    },
    /// A move from a seat here.
    Play {
        pick: Pick,
    },
}

/// How a move's vertex is picked.
#[derive(Clone, Copy, Debug)]
enum Pick {
    /// Among the legal moves, if there are any.
    Legal(Index),
    /// Among every vertex, and a few that are not.
    Any(Index),
}

/// How a move's ply is picked.
#[derive(Clone, Copy, Debug)]
enum Ply {
    /// The number of moves made.
    Current,
    /// Up to three away from it.
    Off(i8),
}

fn picks() -> impl Strategy<Value = Pick> {
    prop_oneof![
        3 => any::<Index>().prop_map(Pick::Legal),
        1 => any::<Index>().prop_map(Pick::Any),
    ]
}

fn actions() -> impl Strategy<Value = Vec<Action>> {
    let ply = prop_oneof![3 => Just(Ply::Current), 1 => (-3i8..=3).prop_map(Ply::Off)];
    let action = prop_oneof![
        2 => any::<Index>().prop_map(|peer| Action::Join { peer }),
        1 => any::<Index>().prop_map(|peer| Action::Leave { peer }),
        5 => (any::<Index>(), picks(), ply).prop_map(|(peer, pick, ply)| Action::Move { peer, pick, ply }),
        3 => picks().prop_map(|pick| Action::Play { pick }),
    ];
    vec(action, 0..120)
}

/// The vertex a pick names in the host's game.
fn vertex(host: &Host<usize>, pick: Pick) -> Vertex {
    let legal = legal(host.replica());
    match pick {
        Pick::Legal(index) if !legal.is_empty() => legal[index.index(legal.len())],
        Pick::Legal(index) | Pick::Any(index) => {
            let count = vertex_count(host.replica().rules()) + 3;
            Vertex(u32::try_from(index.index(usize::try_from(count).unwrap())).unwrap())
        }
    }
}

/// Whether the seat of the player to move is one that `mine` accepts; true once nobody is to
/// move, when the engine decides.
fn to_move_is(host: &Host<usize>, mine: impl Fn(&HostSeat<usize>) -> bool) -> bool {
    host.replica()
        .to_move()
        .is_none_or(|player| mine(&host.seats()[usize::from(player.index())]))
}

/// Why a move should be rejected, as observed from outside: the first failing condition, in the
/// order of `Rejection`'s variants. `ply` is `None` for a move here, which is never stale.
fn expected_rejection(
    host: &Host<usize>,
    mine: impl Fn(&HostSeat<usize>) -> bool,
    ply: Option<u32>,
    vertex: Vertex,
) -> Option<Rejection> {
    if !host.started() {
        Some(Rejection::NotStarted)
    } else if !to_move_is(host, mine) {
        Some(Rejection::NotYourTurn)
    } else if ply.is_some_and(|ply| ply != host.replica().ply()) {
        Some(Rejection::Stale)
    } else {
        host.replica().play(vertex).err().map(Rejection::Illegal)
    }
}

/// The seat `peer` holds, if any.
fn seat_of(host: &Host<usize>, peer: usize) -> Option<usize> {
    host.seats()
        .iter()
        .position(|seat| matches!(seat, HostSeat::Guest { peer: holder, .. } if *holder == peer))
}

/// The seats of `before` and `after` agree, except perhaps the seat at `except`.
fn same_seats_but(
    before: &Host<usize>,
    after: &Host<usize>,
    except: Option<usize>,
) -> Result<(), TestCaseError> {
    for (index, (was, is)) in before.seats().iter().zip(after.seats()).enumerate() {
        if Some(index) != except {
            prop_assert_eq!(was, is, "seat {} changed", index);
        }
    }
    prop_assert_eq!(before.seats().len(), after.seats().len());
    Ok(())
}

/// The holder of each seat that is not open (`None` for a seat here), forgetting connections.
fn holders(host: &Host<usize>) -> Vec<Option<usize>> {
    host.seats()
        .iter()
        .filter_map(|seat| match seat {
            HostSeat::Here => Some(None),
            HostSeat::Open => None,
            HostSeat::Guest { peer, .. } => Some(Some(*peer)),
        })
        .collect()
}

/// Checks a join from `from` that took `before` to `after` with `effects`.
fn check_join(
    before: &Host<usize>,
    from: usize,
    after: &Host<usize>,
    effects: &[Effect<usize>],
) -> Result<(), TestCaseError> {
    prop_assert_eq!(after.replica(), before.replica());
    let target = seat_of(before, from).or_else(|| {
        before
            .seats()
            .iter()
            .position(|seat| *seat == HostSeat::Open)
    });
    same_seats_but(before, after, target)?;
    if let Some(index) = target {
        prop_assert_eq!(
            &after.seats()[index],
            &HostSeat::Guest {
                peer: from,
                connected: true
            }
        );
        let state = |effect: &Effect<usize>| {
            matches!(
                effect,
                Effect::Send {
                    message: ToGuest::State { .. },
                    ..
                }
            )
        };
        prop_assert!(effects.iter().all(state), "{:?}", effects);
        let told: Vec<usize> = effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::Send { to, .. } => Some(*to),
                Effect::Close { .. } => None,
            })
            .collect();
        if after.seats() == before.seats() {
            // Nothing changed: only the joiner is answered.
            prop_assert_eq!(told, vec![from]);
        } else {
            prop_assert!(
                told.contains(&from),
                "the joiner is not told: {:?}",
                effects
            );
        }
    } else {
        prop_assert_eq!(after, before);
        prop_assert_eq!(
            effects,
            &[
                Effect::Send {
                    to: from,
                    message: ToGuest::Full
                },
                Effect::Close { peer: from },
            ][..]
        );
    }
    Ok(())
}

/// Checks a leave of `peer` that took `before` to `after`.
fn check_leave(
    before: &Host<usize>,
    peer: usize,
    after: &Host<usize>,
) -> Result<(), TestCaseError> {
    prop_assert_eq!(after.replica(), before.replica());
    let seat = seat_of(before, peer);
    same_seats_but(before, after, seat)?;
    if let Some(index) = seat {
        let expected = if before.started() {
            HostSeat::Guest {
                peer,
                connected: false,
            }
        } else {
            HostSeat::Open
        };
        prop_assert_eq!(&after.seats()[index], &expected);
    }
    Ok(())
}

proptest! {
    #[test]
    fn moves_are_played_only_in_turn(
        (rules, seats) in rules().prop_flat_map(|rules| {
            let players = rules.player_count();
            (Just(rules), seat_choices(players))
        }),
        peers in 1usize..=5,
        actions in actions(),
    ) {
        let mut host = Host::new(rules, &seats).unwrap();
        // The holders of the seats when the game started.
        let mut started_with = host.started().then(|| holders(&host));
        for action in actions {
            let before = host.replica().moves().to_vec();
            match action {
                Action::Join { peer } => {
                    let from = peer.index(peers);
                    let (after, effects) = host.receive(&from, ToHost::Join);
                    check_join(&host, from, &after, &effects)?;
                    host = after;
                }
                Action::Leave { peer } => {
                    let peer = peer.index(peers);
                    let (after, _) = host.leave(&peer);
                    check_leave(&host, peer, &after)?;
                    host = after;
                }
                Action::Move { peer, pick, ply } => {
                    let from = peer.index(peers);
                    let vertex = vertex(&host, pick);
                    let current = host.replica().ply();
                    let ply = match ply {
                        Ply::Current => current,
                        Ply::Off(off) => current.saturating_add_signed(i32::from(off)),
                    };
                    let expected = expected_rejection(
                        &host,
                        |seat| matches!(seat, HostSeat::Guest { peer, .. } if *peer == from),
                        Some(ply),
                        vertex,
                    );
                    let (after, effects) = host.receive(&from, ToHost::Move { ply, vertex });
                    match expected {
                        None => {
                            prop_assert_eq!(after.replica().moves(), &[&before[..], &[vertex]].concat()[..]);
                            prop_assert_eq!(after.seats(), host.seats());
                        }
                        Some(reason) => {
                            prop_assert_eq!(&after, &host);
                            prop_assert_eq!(
                                effects,
                                vec![Effect::Send {
                                    to: from,
                                    message: ToGuest::Rejected { ply, vertex, reason },
                                }]
                            );
                        }
                    }
                    host = after;
                }
                Action::Play { pick } => {
                    let vertex = vertex(&host, pick);
                    let expected =
                        expected_rejection(&host, |seat| *seat == HostSeat::Here, None, vertex);
                    match (host.play(vertex), expected) {
                        (Ok((after, _)), None) => {
                            prop_assert_eq!(after.replica().moves(), &[&before[..], &[vertex]].concat()[..]);
                            host = after;
                        }
                        (Err(reason), Some(expected)) => prop_assert_eq!(reason, expected),
                        (played, expected) => {
                            prop_assert!(false, "a move here: {:?}, expected {:?}", played.map(|_| ()), expected);
                        }
                    }
                }
            }
            if let Some(holders_then) = &started_with {
                prop_assert!(host.started(), "a started game reopened a seat");
                prop_assert_eq!(&holders(&host), holders_then, "a seat changed hands");
            } else {
                prop_assert!(host.replica().moves().is_empty(), "a move before the start");
                prop_assert!(
                    !host.seats().iter().any(|seat| matches!(seat, HostSeat::Guest { connected: false, .. })),
                    "a guest disconnected before the start kept its seat"
                );
                started_with = host.started().then(|| holders(&host));
            }
        }
    }
}

proptest! {
    /// A host that owns any one seat leaves the others open, and its guests fill them in the
    /// order they join; the game starts once the last has joined.
    #[test]
    fn the_host_owns_any_one_seat_and_guests_fill_the_rest_in_order(
        (rules, own) in rules().prop_flat_map(|rules| {
            let players = rules.player_count();
            (Just(rules), 0..players)
        }),
    ) {
        let players = rules.player_count();
        let seats: Vec<SeatChoice> = (0..players)
            .map(|seat| if seat == own { SeatChoice::Here } else { SeatChoice::Open })
            .collect();
        let mut host: Host<usize> = Host::new(rules, &seats).unwrap();
        prop_assert!(!host.started());
        let others: Vec<usize> = (0..players).filter(|&seat| seat != own).collect();
        for (guest, &seat) in others.iter().enumerate() {
            prop_assert!(!host.started());
            host = host.receive(&guest, ToHost::Join).0;
            prop_assert_eq!(&host.seats()[seat], &HostSeat::Guest { peer: guest, connected: true });
            prop_assert_eq!(&host.seats()[own], &HostSeat::Here);
        }
        prop_assert!(host.started());
    }
}
