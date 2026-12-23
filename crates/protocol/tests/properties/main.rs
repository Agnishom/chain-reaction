//! Property tests of the protocol: setups are checked, random boards keep their promises, honest
//! peers converge, tampered states are rejected, moves out of turn are never played, and the
//! codec is total and faithful.

// An integration test is always built with `cfg(test)`; the attributes tell Clippy that these
// modules are test code, where unwrapping and indexing are assertions (see `clippy.toml`).
#[cfg(test)]
mod boards;
#[cfg(test)]
mod codec;
#[cfg(test)]
mod convergence;
#[cfg(test)]
mod support;
#[cfg(test)]
mod tampering;
#[cfg(test)]
mod turns;
