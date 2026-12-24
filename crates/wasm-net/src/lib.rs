//! WebAssembly bindings of online play, the module that the page loads only when it plays online
//! (see `docs/design/wasm-split.md`): [`NetHost`] and [`NetGuest`] wrap the sessions of
//! `chain-reaction-net`, [`PeerKey`] is the secret key of a tab's endpoint, and [`qr`] draws the
//! join link that the host shows. See `docs/design/online.md`.
//!
//! The module shares no Rust values with the engine's module (`chain-reaction-wasm`): what it
//! takes and reports is the plain data of [`interface`], serialized, which it validates itself
//! (a lobby's setup by the protocol's rules, with its own copy of the engine).
//!
//! In the browser, endpoints use iroh's public relays and address lookup ([`presets::N0`]), as
//! the owner decided ([entry](../../devlog/entries/2026-12-23-iroh-relays.md)).
//!
//! Untrusted input is parsed here, once: a ticket by [`parse_ticket`], a lobby by [`lobby_host`].
//! A semantic failure (a bad ticket, a rejected setup, an endpoint that cannot be created) is a
//! value of a union ([`OpenError`], [`JoinError`]) with which the promise resolves; a promise
//! rejects only when a value does not convert (JavaScript that ignores the declared types).
//!
//! The asynchronous methods take `&self` and return a promise. The promise owns a shared handle
//! to the session (an [`Rc`]: the browser has one thread), so that a pending `next()` neither
//! blocks a `play` nor keeps the bindings' object borrowed.

#![forbid(unsafe_code)]

pub mod interface;
pub mod qr;

use std::rc::Rc;
use std::str::FromStr;
use std::time::Duration;

use chain_reaction_net::guest::GuestSession;
use chain_reaction_net::host::HostSession;
use chain_reaction_protocol::grid::Rules;
use chain_reaction_protocol::host::{Host, SeatChoice};
use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointAddr, EndpointId, SecretKey};
use iroh_tickets::endpoint::EndpointTicket;
use js_sys::Promise;
use serde::Serialize;
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsError, JsValue};
use wasm_bindgen_futures::future_to_promise;

use crate::interface::{
    GuestPlayResult, GuestUpdate, HostPlayResult, HostUpdate, JoinError, Lobby, OpenError, Vertex,
};

/// How long a host waits for its endpoint to reach a relay before it gives up: without one, no
/// guest in a browser can reach it.
const ONLINE_TIMEOUT: Duration = Duration::from_secs(20);

/// The secret key of an endpoint, which makes its endpoint id. A tab keeps its key (in
/// `sessionStorage`), so that after a reload it comes back as the same peer and takes back its
/// seat. The key never leaves the page: it is not shown, and has no `Debug` or `toString`.
#[wasm_bindgen]
pub struct PeerKey(SecretKey);

impl PeerKey {
    /// The key as text: its 32 bytes in lowercase hexadecimal, 64 characters.
    #[must_use]
    pub fn text(&self) -> String {
        self.0
            .to_bytes()
            .iter()
            .flat_map(|byte| [byte >> 4, byte & 0x0f])
            .filter_map(|digit| char::from_digit(u32::from(digit), 16))
            .collect()
    }

    /// The key that `text` writes, if `text` is one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        SecretKey::from_str(text).ok().map(Self)
    }
}

#[wasm_bindgen]
impl PeerKey {
    /// A fresh key, from the browser's randomness.
    #[must_use]
    pub fn generate() -> PeerKey {
        Self(SecretKey::generate())
    }

    /// The key that `text` (from `toText`) writes, or `undefined` if `text` is not
    /// one.
    #[wasm_bindgen(js_name = fromText)]
    #[must_use]
    pub fn from_text_js(text: &str) -> Option<PeerKey> {
        Self::parse(text)
    }

    /// The key as text, to keep in the tab's storage.
    #[wasm_bindgen(js_name = toText)]
    #[must_use]
    pub fn to_text_js(&self) -> String {
        self.text()
    }
}

/// The host of a lobby: its setup checked, with one seat choice per player.
///
/// # Errors
///
/// If the setup is rejected, or there is not one choice per player.
pub fn lobby_host(lobby: Lobby) -> Result<Host<EndpointId>, OpenError> {
    let rules = Rules::new(lobby.setup.into()).map_err(|error| OpenError::Setup {
        error: error.into(),
    })?;
    let choices: Vec<SeatChoice> = lobby.seats.into_iter().map(SeatChoice::from).collect();
    Ok(Host::new(rules, &choices)?)
}

/// The host's address in a ticket.
///
/// # Errors
///
/// If `text` is not a ticket.
pub fn parse_ticket(text: &str) -> Result<EndpointAddr, JoinError> {
    EndpointTicket::from_str(text)
        .map(|ticket| ticket.endpoint_addr().clone())
        .map_err(|_| JoinError::BadTicket)
}

/// An endpoint with `key`, on iroh's public relays.
///
/// # Errors
///
/// The transport's description of why it could not be created.
async fn bind(key: SecretKey) -> Result<Endpoint, String> {
    Endpoint::builder(presets::N0)
        .secret_key(key)
        .bind()
        .await
        .map_err(|error| error.to_string())
}

/// A value for JavaScript, of its declared type.
fn to_js<T: Tsify + Serialize>(value: &T) -> Result<JsValue, JsValue> {
    value
        .into_ts()
        .map(JsValue::from)
        .map_err(|error| JsError::from(error).into())
}

/// A game hosted from this tab. See the [module](self).
#[wasm_bindgen]
pub struct NetHost {
    session: Rc<HostSession>,
    /// The ticket, as it was once the endpoint reached a relay.
    ticket: String,
}

impl NetHost {
    /// Opens a game: checks the lobby, creates an endpoint with `key`, waits for it to reach a
    /// relay, and starts the session.
    async fn open(lobby: Lobby, key: SecretKey) -> Result<Self, OpenError> {
        let host = lobby_host(lobby)?;
        let endpoint = bind(key)
            .await
            .map_err(|detail| OpenError::Unavailable { detail })?;
        if n0_future::time::timeout(ONLINE_TIMEOUT, endpoint.online())
            .await
            .is_err()
        {
            endpoint.close().await;
            return Err(OpenError::Offline);
        }
        let session = HostSession::start(endpoint, host);
        let ticket = session.ticket().to_string();
        Ok(Self {
            session: Rc::new(session),
            ticket,
        })
    }
}

/// The bindings. Values cross the boundary as [`Ts`], converted here.
#[wasm_bindgen]
impl NetHost {
    /// Opens a game with `lobby`'s setup and seats, on an endpoint with `key`. Resolves with the
    /// host, or with why the game could not be opened.
    ///
    /// # Errors
    ///
    /// If the lobby does not convert.
    #[wasm_bindgen(js_name = open, unchecked_return_type = "Promise<NetHost | OpenError>")]
    pub fn open_js(lobby: &Ts<Lobby>, key: &PeerKey) -> Result<Promise, JsError> {
        let lobby = lobby.to_rust()?;
        let key = key.0.clone();
        Ok(future_to_promise(async move {
            match Self::open(lobby, key).await {
                Ok(host) => Ok(JsValue::from(host)),
                Err(error) => to_js(&error),
            }
        }))
    }

    /// The ticket with which guests join.
    #[must_use]
    pub fn ticket(&self) -> String {
        self.ticket.clone()
    }

    /// Plays a move from a seat at this computer.
    ///
    /// # Errors
    ///
    /// If the vertex does not convert.
    #[wasm_bindgen(js_name = play, unchecked_return_type = "Promise<HostPlayResult>")]
    pub fn play_js(&self, vertex: &Ts<Vertex>) -> Result<Promise, JsError> {
        let vertex = vertex.to_rust()?;
        let session = Rc::clone(&self.session);
        Ok(future_to_promise(async move {
            to_js(&HostPlayResult::from(session.play(vertex.into()).await))
        }))
    }

    /// The next update; [`HostUpdate::Ended`] once the session has ended.
    #[wasm_bindgen(js_name = next, unchecked_return_type = "Promise<HostUpdate>")]
    pub fn next_js(&self) -> Promise {
        let session = Rc::clone(&self.session);
        future_to_promise(async move { to_js(&HostUpdate::from(session.next().await)) })
    }

    /// Ends the game: closes every connection, then the endpoint.
    #[wasm_bindgen(js_name = close, unchecked_return_type = "Promise<void>")]
    pub fn close_js(&self) -> Promise {
        let session = Rc::clone(&self.session);
        future_to_promise(async move {
            session
                .close()
                .await
                .map(|()| JsValue::UNDEFINED)
                .map_err(|error| JsError::new(&error.to_string()).into())
        })
    }
}

/// A guest's connection, from this tab, to a game. See the [module](self).
#[wasm_bindgen]
pub struct NetGuest {
    session: Rc<GuestSession>,
    /// The session's endpoint, which the session leaves to its caller to close.
    endpoint: Endpoint,
}

#[wasm_bindgen]
impl NetGuest {
    /// Joins the game of `ticket`, from an endpoint with `key`. Resolves with the guest, whose
    /// session then reports its connection, or with why it could not join.
    #[wasm_bindgen(unchecked_return_type = "Promise<NetGuest | JoinError>")]
    pub fn join(ticket: &str, key: &PeerKey) -> Promise {
        let host = parse_ticket(ticket);
        let key = key.0.clone();
        future_to_promise(async move {
            let joined = match host {
                Ok(host) => bind(key)
                    .await
                    .map(|endpoint| NetGuest {
                        session: Rc::new(GuestSession::join(endpoint.clone(), host)),
                        endpoint,
                    })
                    .map_err(|detail| JoinError::Unavailable { detail }),
                Err(error) => Err(error),
            };
            match joined {
                Ok(guest) => Ok(JsValue::from(guest)),
                Err(error) => to_js(&error),
            }
        })
    }

    /// Proposes a move of the guest's player and sends it to the host.
    ///
    /// # Errors
    ///
    /// If the vertex does not convert.
    #[wasm_bindgen(js_name = play, unchecked_return_type = "Promise<GuestPlayResult>")]
    pub fn play_js(&self, vertex: &Ts<Vertex>) -> Result<Promise, JsError> {
        let vertex = vertex.to_rust()?;
        let session = Rc::clone(&self.session);
        Ok(future_to_promise(async move {
            to_js(&GuestPlayResult::from(session.play(vertex.into()).await))
        }))
    }

    /// The next update; [`GuestUpdate::Closed`] once the session has ended and reported
    /// everything.
    #[wasm_bindgen(js_name = next, unchecked_return_type = "Promise<GuestUpdate>")]
    pub fn next_js(&self) -> Promise {
        let session = Rc::clone(&self.session);
        future_to_promise(async move { to_js(&GuestUpdate::from(session.next().await)) })
    }

    /// Leaves the game, then closes the endpoint.
    #[wasm_bindgen(js_name = close, unchecked_return_type = "Promise<void>")]
    pub fn close_js(&self) -> Promise {
        let session = Rc::clone(&self.session);
        let endpoint = self.endpoint.clone();
        future_to_promise(async move {
            session.close().await;
            endpoint.close().await;
            Ok(JsValue::UNDEFINED)
        })
    }
}

#[cfg(test)]
mod tests {
    use chain_reaction_protocol::grid;
    use iroh::{EndpointAddr, RelayUrl, SecretKey};
    use iroh_tickets::endpoint::EndpointTicket;
    use proptest::prelude::*;

    use chain_reaction_wasm::Game;
    use chain_reaction_wasm_interface::arbitrary::any_setups;

    use super::{PeerKey, lobby_host, parse_ticket};
    use crate::interface::{JoinError, Lobby, OpenError, RestartResult, SeatChoice};

    proptest! {
        /// A key's text has 64 lowercase hexadecimal digits and reads back as the same key.
        #[test]
        fn a_key_reads_back_from_its_text(bytes in any::<[u8; 32]>()) {
            let key = PeerKey(SecretKey::from_bytes(&bytes));
            let text = key.text();
            prop_assert_eq!(text.len(), 64);
            prop_assert!(text.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
            let back = PeerKey::parse(&text).map(|key| key.0.to_bytes());
            prop_assert_eq!(back, Some(bytes));
        }

        /// Text of another length is not a key.
        #[test]
        fn short_or_long_text_is_not_a_key(text in "[0-9a-f]{0,63}|[0-9a-f]{65,80}") {
            prop_assert!(PeerKey::parse(&text).is_none());
        }

        /// The ticket a host shows reads back, in a guest, as the host's address; and a ticket
        /// with a character changed or cut short is rejected or reads as another address, never
        /// as the host's.
        #[test]
        fn a_ticket_reads_back_as_the_hosts_address(
            bytes in any::<[u8; 32]>(),
            relay in proptest::option::of(0u8..4),
            cut in any::<proptest::sample::Index>(),
        ) {
            let id = SecretKey::from_bytes(&bytes).public();
            let addr = relay.map_or_else(
                || EndpointAddr::new(id),
                |n| {
                    let url: RelayUrl = format!("https://relay-{n}.example/").parse().unwrap();
                    EndpointAddr::new(id).with_relay_url(url)
                },
            );
            let text = EndpointTicket::new(addr.clone()).to_string();
            prop_assert_eq!(parse_ticket(&text), Ok(addr.clone()));
            let short = &text[..cut.index(text.len())];
            prop_assert_ne!(parse_ticket(short), Ok(addr));
        }

        /// A lobby opens exactly when the hot-seat game (of the engine's module, which shares no
        /// values with this one) accepts its setup and it has one seat choice per player;
        /// otherwise the error says which: the setup's error, the same as the hot-seat game's,
        /// or the count of seat choices.
        #[test]
        fn a_lobby_opens_with_an_accepted_setup_and_a_seat_per_player(
            setup in any_setups(),
            seats in proptest::collection::vec(
                prop_oneof![Just(SeatChoice::Here), Just(SeatChoice::Open)],
                0..9,
            ),
        ) {
            let players = setup.players;
            let choices = u32::try_from(seats.len()).unwrap();
            let opened = lobby_host(Lobby { setup: setup.clone(), seats: seats.clone() });
            match (Game::new().unwrap().restart(setup.clone()), opened) {
                (RestartResult::Rejected { error }, opened) => {
                    prop_assert_eq!(opened.err(), Some(OpenError::Setup { error }));
                }
                (RestartResult::Started { .. }, Err(error)) => {
                    prop_assert_ne!(choices, players);
                    prop_assert_eq!(error, OpenError::SeatCount { players, choices });
                }
                (RestartResult::Started { .. }, Ok(host)) => {
                    prop_assert_eq!(choices, players);
                    prop_assert_eq!(host.replica().record().setup, grid::Setup::from(setup));
                    prop_assert_eq!(host.replica().moves(), &[]);
                    prop_assert_eq!(host.started(), !seats.contains(&SeatChoice::Open));
                }
            }
        }
    }

    #[test]
    fn text_that_is_not_a_ticket_is_rejected() {
        for text in ["", "join", "endpoint", "endpointaaaa", "🙂"] {
            assert_eq!(parse_ticket(text), Err(JoinError::BadTicket));
        }
    }
}
