//! Games on a board, and the protocol for playing them over the network.
//!
//! This crate is pure and sans-IO: it does no networking, and its state machines take events and
//! return the messages to send, so that they can be tested without a network. The transport
//! (`chain-reaction-net`) drives them over iroh.
//!
//! - [`grid`]: a setup of the board, the players and the end rule within the limits the UI
//!   offers, and the numbering of the vertices.
//! - [`random`]: random boards, a grid with holes, generated from a seed.
//! - [`record`]: a game as its setup and history, and [`record::Replica`], a game whose record was
//!   checked with the engine.
//! - [`message`]: the messages peers exchange, and their encoding.
//! - [`host`] and [`guest`]: the state machines of the two roles. The host is the hub: guests
//!   connect to it, it orders the moves, and it sends every guest the whole record after each
//!   change. Every guest replays the record with the engine and rejects what does not extend its
//!   own. See `docs/design/online.md`.

#![forbid(unsafe_code)]

pub mod grid;
pub mod guest;
pub mod host;
pub mod message;
pub mod random;
pub mod record;
