//! Agents that play Chain Reaction, and a match runner that measures them against each other.
//!
//! This crate is pure and deterministic, like the engine: an agent sees only the game, chooses
//! among the moves the engine reports as legal, and draws its randomness from a seeded generator
//! passed to it explicitly, so the same seed gives the same game. It reads the end of a game, and
//! who won, from the engine alone, so it plays under every end rule. See `docs/algorithm.md` (how
//! it is built) and `docs/design/algorithm.md` (why).
//!
//! - [`agent`]: the [`Agent`](agent::Agent) trait and its law, and [`Turn`](agent::Turn), a game
//!   in which someone is to move.
//! - [`nonempty`]: nonempty sequences, and uniform choices from them.
//! - [`evaluation`]: the explicit evaluation of a position.
//! - [`random`] and [`greedy`]: the baseline agents.
//! - [`search`]: alpha-beta with iterative deepening, under a [`budget`] of nodes or time.
//! - [`arena`]: games between seats of agents, and tournaments over fixed boards and seeds.
//! - [`roster`]: every agent, by name.

#![forbid(unsafe_code)]

pub mod agent;
pub mod arena;
pub mod budget;
pub mod evaluation;
pub mod greedy;
pub mod nonempty;
pub mod random;
pub mod roster;
pub mod search;
