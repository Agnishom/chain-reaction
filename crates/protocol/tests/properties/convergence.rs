//! Honest peers converge. A simulated network of a host and its would-be guests runs random
//! events: peers connect (fresh, as after a reload, or keeping their game), disconnect and
//! reconnect, messages are delivered in order per peer and direction, the guests propose moves
//! when it is their turn, and the host's own players move. Some peers are refused, because there
//! are more of them than open seats.
//!
//! At every step each guest's game has the host's setup and its moves are a prefix of the host's,
//! no guest ever reports a problem, and the game, once started, stays started, with every seat
//! held by whoever held it at the start. A join never changes another peer's seat; a leave before
//! the start gives up the seat, and after it keeps the seat, disconnected. A peer is refused only
//! when it holds no seat and none is open, and it is told so, with its game left as it was. Once
//! every message is delivered, every connected peer holds a seat, sees the host's game, and is
//! told which seat is theirs; and every other peer left on its own or was refused.

use std::collections::VecDeque;

use chain_reaction_protocol::guest::{Guest, Update};
use chain_reaction_protocol::host::{Effect, Host, HostSeat, SeatChoice};
use chain_reaction_protocol::message::{ToGuest, ToHost};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;

use crate::support::{legal, rules, seat_choices};

/// A peer that may join the host, with its end of the connection.
#[derive(Debug)]
struct Peer {
    guest: Guest,
    connected: bool,
    /// Messages from the host, not yet delivered, oldest first.
    inbox: VecDeque<ToGuest>,
    /// Messages to the host, not yet delivered, oldest first.
    outbox: VecDeque<ToHost>,
    /// Whether the host refused the peer's last connection, because the game was full.
    refused: bool,
}

/// Something that happens in the simulated network.
#[derive(Clone, Debug)]
enum Event {
    /// A peer connects and asks for a seat. A peer that reloads starts again with no game.
    Connect { peer: Index, reload: bool },
    /// A peer's connection ends, and the messages in flight on it are lost.
    Disconnect { peer: Index },
    /// A connected peer's connection ends and it connects again at once, keeping its game.
    Reconnect { peer: Index },
    /// The host receives a peer's oldest message.
    ToHost { peer: Index },
    /// A peer receives the host's oldest message to it.
    ToGuest { peer: Index },
    /// A peer proposes a legal move, picked with `choice`, if it is its turn as far as it knows.
    Propose { peer: Index, choice: Index },
    /// A player at the host's computer moves, picked with `choice`, if it is their turn.
    HostMove { choice: Index },
}

fn events() -> impl Strategy<Value = Vec<Event>> {
    let event = prop_oneof![
        3 => (any::<Index>(), any::<bool>()).prop_map(|(peer, reload)| Event::Connect { peer, reload }),
        2 => any::<Index>().prop_map(|peer| Event::Disconnect { peer }),
        1 => any::<Index>().prop_map(|peer| Event::Reconnect { peer }),
        4 => any::<Index>().prop_map(|peer| Event::ToHost { peer }),
        4 => any::<Index>().prop_map(|peer| Event::ToGuest { peer }),
        3 => (any::<Index>(), any::<Index>()).prop_map(|(peer, choice)| Event::Propose { peer, choice }),
        2 => any::<Index>().prop_map(|choice| Event::HostMove { choice }),
    ];
    vec(event, 0..160)
}

/// The host and the peers.
struct World {
    host: Host<usize>,
    peers: Vec<Peer>,
    /// The holder of each seat when the game started (`None` for a seat here), once it has.
    started_with: Option<Vec<Option<usize>>>,
}

/// The seat `peer` holds in `host`, and whether it is connected.
fn seat_of(host: &Host<usize>, peer: usize) -> Option<(usize, bool)> {
    host.seats()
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

impl World {
    /// Carries out the host's effects.
    fn apply(&mut self, effects: Vec<Effect<usize>>) {
        for effect in effects {
            match effect {
                Effect::Send { to, message } => {
                    let peer = &mut self.peers[to];
                    assert!(peer.connected, "a message to a disconnected peer");
                    peer.inbox.push_back(message);
                }
                Effect::Close { peer } => {
                    // The host closes a connection only to refuse a peer: one with no seat, when
                    // none is open.
                    assert_eq!(seat_of(&self.host, peer), None, "a seated peer is refused");
                    assert!(
                        !self.host.seats().contains(&HostSeat::Open),
                        "a peer is refused while a seat is open"
                    );
                    // The messages sent before still arrive; none are sent after.
                    let closed = &mut self.peers[peer];
                    closed.connected = false;
                    closed.refused = true;
                    closed.outbox.clear();
                    self.leave(peer);
                }
            }
        }
    }

    /// The host hears that `peer`'s connection ended: before the start, the peer gives up its
    /// seat; after it, the peer keeps its seat, disconnected; nothing else changes.
    fn leave(&mut self, peer: usize) {
        let before = self.host.clone();
        let (host, effects) = self.host.leave(&peer);
        self.host = host;
        let seat = seat_of(&before, peer);
        let expected = seat
            .map(|(index, _)| (index, false))
            .filter(|_| before.started());
        assert_eq!(seat_of(&self.host, peer), expected, "the leaver's seat");
        assert_others_kept(&before, &self.host, seat.map(|(index, _)| index));
        self.apply(effects);
    }

    fn step(&mut self, event: &Event) -> Result<(), TestCaseError> {
        let count = self.peers.len();
        match *event {
            Event::Connect { peer, reload } => self.connect(peer.index(count), reload),
            Event::Disconnect { peer } => self.disconnect(peer.index(count)),
            Event::Reconnect { peer } => {
                let index = peer.index(count);
                if self.peers[index].connected {
                    self.disconnect(index);
                    self.connect(index, false);
                }
            }
            Event::ToHost { peer } => self.deliver_to_host(peer.index(count)),
            Event::ToGuest { peer } => self.deliver_to_guest(peer.index(count))?,
            Event::Propose { peer, choice } => {
                let p = &mut self.peers[peer.index(count)];
                let Some(table) = p.guest.table() else {
                    return Ok(());
                };
                let ours = table.started() && table.replica().to_move() == Some(table.you());
                let legal = legal(table.replica());
                if p.connected && ours && !legal.is_empty() {
                    let vertex = legal[choice.index(legal.len())];
                    let message = p.guest.propose(vertex);
                    prop_assert!(message.is_ok(), "a legal move in turn: {message:?}");
                    p.outbox.extend(message.ok());
                }
            }
            Event::HostMove { choice } => {
                let replica = self.host.replica();
                let here = replica.to_move().is_some_and(|player| {
                    self.host.seats()[usize::from(player.index())] == HostSeat::Here
                });
                let legal = legal(replica);
                if self.host.started() && here && !legal.is_empty() {
                    let played = self.host.play(legal[choice.index(legal.len())]);
                    prop_assert!(played.is_ok(), "a legal move here: {played:?}");
                    if let Ok((host, effects)) = played {
                        self.host = host;
                        self.apply(effects);
                    }
                }
            }
        }
        Ok(())
    }

    /// A peer that is not connected connects and asks for a seat, with no game if it reloads.
    fn connect(&mut self, index: usize, reload: bool) {
        let p = &mut self.peers[index];
        if !p.connected {
            p.connected = true;
            p.refused = false;
            p.inbox.clear();
            p.outbox.push_back(ToHost::Join);
            if reload {
                p.guest = Guest::new();
            }
        }
    }

    /// A connected peer's connection ends, with the messages in flight on it.
    fn disconnect(&mut self, index: usize) {
        let p = &mut self.peers[index];
        if p.connected {
            p.connected = false;
            p.inbox.clear();
            p.outbox.clear();
            self.leave(index);
        }
    }

    fn deliver_to_host(&mut self, index: usize) {
        if let Some(message) = self.peers[index].outbox.pop_front() {
            let before = self.host.clone();
            let (host, effects) = self.host.receive(&index, message);
            self.host = host;
            if message == ToHost::Join {
                // A join changes the joiner's seat at most.
                let mine = seat_of(&self.host, index).or(seat_of(&before, index));
                assert_others_kept(&before, &self.host, mine.map(|(seat, _)| seat));
            }
            self.apply(effects);
        }
    }

    fn deliver_to_guest(&mut self, index: usize) -> Result<(), TestCaseError> {
        let peer = &mut self.peers[index];
        if let Some(message) = peer.inbox.pop_front() {
            let received = peer.guest.receive(message);
            prop_assert!(
                received.is_ok(),
                "an honest state is rejected: {received:?}"
            );
            if let Ok((guest, update)) = received {
                match (&update, guest.table()) {
                    (Update::State { new_moves }, Some(table)) => {
                        let moves = table.replica().moves();
                        prop_assert_eq!(&moves[moves.len() - new_moves.len()..], &new_moves[..]);
                    }
                    (Update::Full, _) => {
                        prop_assert!(
                            peer.refused && !peer.connected,
                            "told the game is full, but not refused"
                        );
                        prop_assert_eq!(&guest, &peer.guest, "a refusal changed the game");
                    }
                    (Update::State { .. }, None) | (Update::Rejected { .. }, _) => {}
                }
                peer.guest = guest;
            }
        }
        Ok(())
    }

    fn quiet(&self) -> bool {
        self.peers
            .iter()
            .all(|peer| peer.inbox.is_empty() && peer.outbox.is_empty())
    }

    /// Delivers every message in flight, and those they cause.
    fn settle(&mut self) -> Result<(), TestCaseError> {
        while !self.quiet() {
            for index in 0..self.peers.len() {
                self.deliver_to_host(index);
                self.deliver_to_guest(index)?;
            }
            self.check()?;
            self.note_start();
        }
        Ok(())
    }

    /// The invariants of every step.
    fn check(&self) -> Result<(), TestCaseError> {
        let host = self.host.replica();
        for peer in &self.peers {
            if let Some(table) = peer.guest.table() {
                let replica = table.replica();
                prop_assert_eq!(replica.rules().setup(), host.rules().setup());
                prop_assert!(host.moves().starts_with(replica.moves()));
            }
        }
        prop_assert!(host.moves().is_empty() || self.host.started());
        let disconnected = self.host.seats().iter().any(|seat| {
            matches!(
                seat,
                HostSeat::Guest {
                    connected: false,
                    ..
                }
            )
        });
        prop_assert!(
            self.started_with.is_some() || !disconnected,
            "a guest left the lobby but kept its seat"
        );
        if let Some(holders) = &self.started_with {
            prop_assert!(self.host.started(), "a started game reopened a seat");
            prop_assert_eq!(
                &self.holders(),
                holders,
                "a seat changed hands after the start"
            );
        }
        for (index, peer) in self.peers.iter().enumerate() {
            let held: Vec<bool> = self
                .host
                .seats()
                .iter()
                .filter_map(|seat| match seat {
                    HostSeat::Guest { peer, connected } if *peer == index => Some(*connected),
                    HostSeat::Guest { .. } | HostSeat::Here | HostSeat::Open => None,
                })
                .collect();
            prop_assert!(held.len() <= 1, "peer {} holds {} seats", index, held.len());
            prop_assert!(!held.contains(&true) || peer.connected);
            prop_assert!(
                !peer.refused || held.is_empty(),
                "refused peer {} holds a seat",
                index
            );
        }
        Ok(())
    }

    /// The holder of each seat, `None` for a seat here; only once no seat is open.
    fn holders(&self) -> Vec<Option<usize>> {
        self.host
            .seats()
            .iter()
            .filter_map(|seat| match seat {
                HostSeat::Here => Some(None),
                HostSeat::Guest { peer, .. } => Some(Some(*peer)),
                HostSeat::Open => None,
            })
            .collect()
    }

    /// Notes the holders of the seats, once the game has started.
    fn note_start(&mut self) {
        if self.started_with.is_none() && self.host.started() {
            self.started_with = Some(self.holders());
        }
    }
}

/// Every seat of `before` but the one at `except` is the same in `after`.
fn assert_others_kept(before: &Host<usize>, after: &Host<usize>, except: Option<usize>) {
    for (index, (was, is)) in before.seats().iter().zip(after.seats()).enumerate() {
        if Some(index) != except {
            assert_eq!(was, is, "seat {index} changed for another peer");
        }
    }
}

proptest! {
    #[test]
    fn honest_peers_converge(
        (rules, seats) in rules().prop_flat_map(|rules| {
            let players = rules.player_count();
            (Just(rules), seat_choices(players))
        }),
        extra in 1usize..=2,
        events in events(),
    ) {
        let open = seats.iter().filter(|&&seat| seat == SeatChoice::Open).count();
        let mut world = World {
            host: Host::new(rules, &seats).unwrap(),
            peers: (0..open + extra)
                .map(|_| Peer {
                    guest: Guest::new(),
                    connected: false,
                    inbox: VecDeque::new(),
                    outbox: VecDeque::new(),
                    refused: false,
                })
                .collect(),
            started_with: None,
        };
        world.note_start();
        for event in &events {
            world.step(event)?;
            world.check()?;
            world.note_start();
        }
        world.settle()?;

        let host = world.host.replica();
        for (index, peer) in world.peers.iter().enumerate().filter(|(_, peer)| !peer.connected) {
            // A peer that left on its own keeps its seat only after the start; a refused one has
            // none.
            let seat = seat_of(&world.host, index);
            prop_assert!(seat.is_none() || (world.host.started() && !peer.refused), "peer {} holds {:?}", index, seat);
        }
        for (index, peer) in world.peers.iter().enumerate().filter(|(_, peer)| peer.connected) {
            let seat = world
                .host
                .seats()
                .iter()
                .position(|seat| matches!(seat, HostSeat::Guest { peer, connected: true } if *peer == index));
            prop_assert!(seat.is_some(), "connected peer {} holds no seat", index);
            let table = peer.guest.table();
            prop_assert!(table.is_some(), "connected peer {} has no game", index);
            if let (Some(seat), Some(table)) = (seat, table) {
                prop_assert_eq!(table.replica().moves(), host.moves());
                prop_assert_eq!(usize::from(table.you().index()), seat);
                prop_assert_eq!(table.started(), world.host.started());
            }
        }
    }
}
