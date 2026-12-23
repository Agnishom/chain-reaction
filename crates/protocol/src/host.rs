//! The host's state machine: the hub of a game played over the network.
//!
//! The host holds the game ([`Replica`]) and one [`HostSeat`] per player. Guests connect to the
//! host only. The host takes them into open seats, orders the moves (its own and its guests'),
//! and after every change sends each connected guest the whole record and the seats as that guest
//! sees them. See `docs/design/online.md`.
//!
//! [`Host`] is sans-IO and pure: each event ([`Host::receive`], [`Host::leave`], [`Host::play`])
//! returns the new host and the [`Effect`]s for the transport to carry out, and leaves the old
//! host as it was. It is generic over the identity `P` of a peer: an endpoint id in the transport,
//! small integers in tests.
//!
//! Invariants, kept by every event:
//!
//! - There is one seat per player, in turn order.
//! - A peer holds at most one seat.
//! - The game has *started* iff no seat is open ([`Host::started`]).
//! - Before the start there are no moves; once the game has started, no seat opens again.
//! - A guest's seat is disconnected only after the start. Once the game has started, every seat
//!   keeps its holder: only a guest's connection changes.

use crate::grid::{Rules, Vertex};
use crate::message::{Rejection, SeatView, ToGuest, ToHost};
use crate::record::Replica;

/// How the host sets up a seat in its lobby.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SeatChoice {
    /// The player sits at the host's computer.
    Here,
    /// The seat waits for a guest.
    Open,
}

/// A seat of the game, as the host knows it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum HostSeat<P> {
    /// The player sits at the host's computer.
    Here,
    /// No guest has taken the seat yet. Only before the game starts.
    Open,
    /// A guest holds the seat.
    Guest {
        /// The guest.
        peer: P,
        /// Whether the guest is connected. A guest is disconnected only after the start: before
        /// it, a guest who leaves gives up the seat.
        connected: bool,
    },
}

impl<P: PartialEq> HostSeat<P> {
    /// Whether `peer` holds this seat.
    fn held_by(&self, peer: &P) -> bool {
        match self {
            Self::Guest { peer: holder, .. } => holder == peer,
            Self::Here | Self::Open => false,
        }
    }

    /// The seat as `recipient` sees it.
    fn view_for(&self, recipient: &P) -> SeatView {
        match self {
            Self::Here => SeatView::Host,
            Self::Open => SeatView::Open,
            Self::Guest { peer, .. } if peer == recipient => SeatView::You,
            Self::Guest { connected, .. } => SeatView::Guest {
                connected: *connected,
            },
        }
    }
}

/// What the transport is to do after an event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect<P> {
    /// Send `message` to the peer `to`.
    Send {
        /// The recipient.
        to: P,
        /// The message.
        message: ToGuest,
    },
    /// Close the connection to `peer`, once the messages sent to it before are delivered.
    Close {
        /// The peer.
        peer: P,
    },
}

/// Why a host cannot be set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostError {
    /// There must be one seat choice per player.
    SeatCount {
        /// The number of players.
        players: usize,
        /// The number of choices given.
        choices: usize,
    },
}

/// The host of a game: the game and its seats. See the [module](self) for its invariants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Host<P> {
    replica: Replica,
    /// One per player, in turn order.
    seats: Vec<HostSeat<P>>,
}

impl<P: Clone + PartialEq> Host<P> {
    /// A host in its lobby, with no moves made, and the seats as chosen: one choice per player,
    /// in turn order. If no seat is open, the game has started.
    ///
    /// # Errors
    ///
    /// If the number of choices is not the number of players.
    pub fn new(rules: Rules, seats: &[SeatChoice]) -> Result<Self, HostError> {
        let players = rules.player_count();
        if seats.len() == players {
            Ok(Self {
                replica: Replica::new(rules),
                seats: seats
                    .iter()
                    .map(|choice| match choice {
                        SeatChoice::Here => HostSeat::Here,
                        SeatChoice::Open => HostSeat::Open,
                    })
                    .collect(),
            })
        } else {
            Err(HostError::SeatCount {
                players,
                choices: seats.len(),
            })
        }
    }

    /// The seats, one per player in turn order.
    #[must_use]
    pub fn seats(&self) -> &[HostSeat<P>] {
        &self.seats
    }

    /// The game.
    #[must_use]
    pub fn replica(&self) -> &Replica {
        &self.replica
    }

    /// Whether the game has started: no seat is open.
    #[must_use]
    pub fn started(&self) -> bool {
        !self.seats.iter().any(|seat| matches!(seat, HostSeat::Open))
    }

    /// The host after a message from the peer `from`, and what to do.
    ///
    /// - [`ToHost::Join`]: a peer that holds a seat is marked connected; any other peer takes the
    ///   first open seat. If there is none, the peer is sent [`ToGuest::Full`] and its connection
    ///   is closed. Otherwise every connected guest is sent its state, if the seats changed; if
    ///   they did not (the peer was connected already, as when it reconnects before the host
    ///   noticed it had gone), only the peer is. A join never changes another peer's seat.
    /// - [`ToHost::Move`]: the move is played if the game has started, the player to move is
    ///   `from`'s, `ply` is the number of moves made, and the move is allowed, and then every
    ///   connected guest is sent its state. Otherwise `from` is sent [`ToGuest::Rejected`] with
    ///   the first reason, in the order of [`Rejection`]'s variants, and nothing changes. Once
    ///   the game is over, a move from anyone is rejected as not allowed, or as stale.
    #[must_use]
    pub fn receive(&self, from: &P, message: ToHost) -> (Self, Vec<Effect<P>>) {
        match message {
            ToHost::Join => self.join(from),
            ToHost::Move { ply, vertex } => self
                .accept(from, ply)
                .and_then(|()| self.played(vertex))
                .unwrap_or_else(|reason| {
                    (
                        self.clone(),
                        vec![Effect::Send {
                            to: from.clone(),
                            message: ToGuest::Rejected {
                                ply,
                                vertex,
                                reason,
                            },
                        }],
                    )
                }),
        }
    }

    /// The host after the connection to `peer` ended, and what to do. Before the start, the
    /// peer's seat opens again. After the start, it stays the peer's, marked disconnected, and
    /// the game waits for the peer to join again. Either way the other guests are sent their
    /// state. A peer that holds no seat changes nothing.
    #[must_use]
    pub fn leave(&self, peer: &P) -> (Self, Vec<Effect<P>>) {
        let started = self.started();
        let seats: Vec<HostSeat<P>> = self
            .seats
            .iter()
            .map(|seat| match seat {
                HostSeat::Guest { peer: holder, .. } if holder == peer => {
                    if started {
                        HostSeat::Guest {
                            peer: holder.clone(),
                            connected: false,
                        }
                    } else {
                        HostSeat::Open
                    }
                }
                HostSeat::Here | HostSeat::Open | HostSeat::Guest { .. } => seat.clone(),
            })
            .collect();
        if seats == self.seats {
            (self.clone(), Vec::new())
        } else {
            self.with_seats(seats)
        }
    }

    /// The host after a move from a seat at the host's computer, and what to do: every connected
    /// guest is sent its state.
    ///
    /// # Errors
    ///
    /// If the game has not started, the player to move is not here, or the move is not allowed:
    /// the first reason, in the order of [`Rejection`]'s variants. A move here is never
    /// [`Rejection::Stale`].
    pub fn play(&self, vertex: Vertex) -> Result<(Self, Vec<Effect<P>>), Rejection> {
        self.check_started()?;
        self.check_turn(|seat| matches!(seat, HostSeat::Here))?;
        self.played(vertex)
    }

    /// Takes `from` into its own seat, or the first open one; or refuses it.
    fn join(&self, from: &P) -> (Self, Vec<Effect<P>>) {
        let target = self
            .seats
            .iter()
            .position(|seat| seat.held_by(from))
            .or_else(|| {
                self.seats
                    .iter()
                    .position(|seat| matches!(seat, HostSeat::Open))
            });
        match target {
            Some(index) => {
                let seats: Vec<HostSeat<P>> = self
                    .seats
                    .iter()
                    .enumerate()
                    .map(|(position, seat)| {
                        if position == index {
                            HostSeat::Guest {
                                peer: from.clone(),
                                connected: true,
                            }
                        } else {
                            seat.clone()
                        }
                    })
                    .collect();
                if seats == self.seats {
                    // Nothing changed, so the other guests have their state already; repeating
                    // it to all of them would let one peer's joins flood the others.
                    (self.clone(), vec![self.state_for(from)])
                } else {
                    self.with_seats(seats)
                }
            }
            None => (
                self.clone(),
                vec![
                    Effect::Send {
                        to: from.clone(),
                        message: ToGuest::Full,
                    },
                    Effect::Close { peer: from.clone() },
                ],
            ),
        }
    }

    /// Checks a guest's move at `ply`, up to whether it is allowed.
    fn accept(&self, from: &P, ply: u32) -> Result<(), Rejection> {
        self.check_started()?;
        self.check_turn(|seat| seat.held_by(from))?;
        if ply == self.replica.ply() {
            Ok(())
        } else {
            Err(Rejection::Stale)
        }
    }

    /// Checks that the game has started.
    fn check_started(&self) -> Result<(), Rejection> {
        if self.started() {
            Ok(())
        } else {
            Err(Rejection::NotStarted)
        }
    }

    /// Checks that the seat of the player to move is `mine`, if anyone is to move. Once the game
    /// is over nobody is, and the move is left for the engine to reject.
    fn check_turn(&self, mine: impl Fn(&HostSeat<P>) -> bool) -> Result<(), Rejection> {
        let to_move = self.replica.to_move().map(|player| {
            self.seats
                .get(usize::from(player.index()))
                .is_some_and(&mine)
        });
        match to_move {
            Some(false) => Err(Rejection::NotYourTurn),
            Some(true) | None => Ok(()),
        }
    }

    /// Plays a move the host has accepted, and tells the guests.
    fn played(&self, vertex: Vertex) -> Result<(Self, Vec<Effect<P>>), Rejection> {
        let replica = self.replica.play(vertex).map_err(Rejection::Illegal)?;
        let host = Self {
            replica,
            seats: self.seats.clone(),
        };
        let effects = host.broadcast();
        Ok((host, effects))
    }

    /// The host with other seats, and the messages telling the guests.
    fn with_seats(&self, seats: Vec<HostSeat<P>>) -> (Self, Vec<Effect<P>>) {
        let host = Self {
            replica: self.replica.clone(),
            seats,
        };
        let effects = host.broadcast();
        (host, effects)
    }

    /// The state of the game sent to every connected guest, in the order of their seats.
    fn broadcast(&self) -> Vec<Effect<P>> {
        self.seats
            .iter()
            .filter_map(|seat| match seat {
                HostSeat::Guest {
                    peer,
                    connected: true,
                } => Some(self.state_for(peer)),
                HostSeat::Guest {
                    connected: false, ..
                }
                | HostSeat::Here
                | HostSeat::Open => None,
            })
            .collect()
    }

    /// The state of the game, sent to `peer`.
    fn state_for(&self, peer: &P) -> Effect<P> {
        Effect::Send {
            to: peer.clone(),
            message: ToGuest::State {
                seats: self.seats.iter().map(|seat| seat.view_for(peer)).collect(),
                record: self.replica.record(),
            },
        }
    }
}
