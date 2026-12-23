//! The iroh transport of the protocol: drives the sans-IO state machines of
//! `chain-reaction-protocol` over QUIC connections, natively (tests, with tokio) and in the
//! browser.
//!
//! - [`frame`]: messages in length-prefixed frames on a stream, the handshake, and the codes with
//!   which a side closes a connection.
//! - [`host`]: [`host::HostSession`], a game hosted on an endpoint. Guests connect to it only.
//! - [`guest`]: [`guest::GuestSession`], a guest's connection to a host, which reconnects when it
//!   is lost.
//!
//! A guest opens one bidirectional stream on [`ALPN`](chain_reaction_protocol::message::ALPN).
//! Each side sends its hello, then the guest asks for a seat and the host sends it the game after
//! every change. The sessions report every change of the game and of the connections, and every
//! breach of the protocol, as values; none is ignored. See `docs/design/online.md`.
//!
//! The tasks are spawned with `n0_future::task::spawn`, which is tokio's natively and
//! `wasm-bindgen-futures`' in the browser. The sessions talk to them through tokio's channels.

#![forbid(unsafe_code)]

pub mod frame;
pub mod guest;
pub mod host;
