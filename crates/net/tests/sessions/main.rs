//! The sessions over real iroh connections, on 127.0.0.1 with relays disabled, so that no internet
//! is used: a game played to its end, a refused guest, reconnections, peers of another version,
//! peers that break the protocol, and the ways a session ends.

// An integration test is always built with `cfg(test)`; the attributes tell Clippy that these
// modules are test code, where unwrapping and indexing are assertions (see `clippy.toml`).
#[cfg(test)]
mod breaches;
#[cfg(test)]
mod ends;
#[cfg(test)]
mod game;
#[cfg(test)]
mod reconnect;
#[cfg(test)]
mod support;
#[cfg(test)]
mod version;
