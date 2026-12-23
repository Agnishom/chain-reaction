//! The rules of Chain Reaction.
//!
//! This crate is pure and deterministic: it performs no I/O and uses no hidden randomness.
//! The web UI, the algorithm, the network layer and the explainer pages all go through it.
//!
//! - [`graph`]: the graphs a game is played on, and [`graph::ConnectedGraph`], the ones the rules
//!   allow.
//! - [`player`]: the players and their turn order.
//! - [`board`]: chips and owners, with the typestates of a move.
//! - [`stabilization`]: firing in waves, and the exact test for a stabilization that never ends.
//! - [`game`]: a game as its setup and history, and its status.

#![forbid(unsafe_code)]

pub mod board;
pub mod game;
pub mod graph;
pub mod player;
pub mod stabilization;
