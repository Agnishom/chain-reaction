//! Property tests of the agents, the evaluation and the match runner, on random games over random
//! small grids.

// An integration test is always built with `cfg(test)`; the attributes tell Clippy that these
// modules are test code, where unwrapping and indexing are assertions (see `clippy.toml`).
#[cfg(test)]
mod agents;
#[cfg(test)]
mod arena;
#[cfg(test)]
mod ranking;
#[cfg(test)]
mod search;
#[cfg(test)]
mod support;
