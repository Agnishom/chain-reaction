//! Property tests of the engine: the laws of graphs and the rules of the game, on random graphs
//! and random games.

// An integration test is always built with `cfg(test)`; the attributes tell Clippy that these
// modules are test code, where unwrapping and indexing are assertions (see `clippy.toml`).
#[cfg(test)]
mod end_rules;
#[cfg(test)]
mod graph;
#[cfg(test)]
mod rules;
#[cfg(test)]
mod support;
