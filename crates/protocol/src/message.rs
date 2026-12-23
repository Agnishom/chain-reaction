//! The messages peers exchange, and their encoding. [tag:protocol-version]
//!
//! A guest opens one bidirectional stream to the host. Each side first sends its [`Hello`], and
//! the connection goes on only if both speak [`VERSION`]; a peer that does not is told so, and the
//! mismatch is shown to the player. Then the guest sends [`ToHost`] messages and the host
//! [`ToGuest`] messages, each in a frame of at most [`MAX_FRAME`] bytes, encoded with `postcard`.
//!
//! The encoding of [`Hello`] never changes, so that peers of different versions can tell. Any
//! change to the other messages, or to the types they carry, changes [`VERSION`].
//!
//! Messages are redundant on purpose: the host sends the whole record of the game after every
//! change, so that a guest that missed a message, or reconnects, catches up from the next one, and
//! so that a guest can check every move it is told about.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::grid::Vertex;
use crate::record::{IllegalMove, Record};

/// The version of the protocol that this build speaks.
///
/// - 1: games on a square grid, won by the most chips.
/// - 2: the setup carries the kind of board (classic, with holes, or hexagonal) and the end rule.
pub const VERSION: u32 = 2;

/// The application protocol that a guest's connection asks for, in the sense of QUIC's ALPN. It
/// names the game, not the version, so that peers of different versions still connect and can say
/// what differs.
pub const ALPN: &[u8] = b"chain-reaction/game";

/// The greatest size of an encoded message, in bytes. The largest message, a record of the longest
/// game on the largest board, takes a few kilobytes at most.
pub const MAX_FRAME: usize = 64 * 1024;

/// The first message each side sends.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hello {
    /// The version of the protocol that the sender speaks.
    pub version: u32,
}

/// What a guest sends the host.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToHost {
    /// Asks for a seat: the guest's own, if it had one (it is reconnecting), or the next open one.
    Join,
    /// The guest's player adds a chip at `vertex`, as the move after the first `ply` moves.
    Move {
        /// The number of moves made before this one, as the guest knows the game.
        ply: u32,
        /// Where the chip is added.
        vertex: Vertex,
    },
}

/// A seat of the game, as the host tells a guest about it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatView {
    /// A player at the host's computer.
    Host,
    /// The guest's own seat.
    You,
    /// Another guest, connected or not.
    Guest {
        /// Whether the guest is connected.
        connected: bool,
    },
    /// A seat no one has taken yet.
    Open,
}

/// Why the host did not play a guest's move.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    /// The game has not started: a seat is still open.
    NotStarted,
    /// The player to move is not the sender's.
    NotYourTurn,
    /// The move does not follow the game as the host knows it: `ply` is not the number of moves.
    Stale,
    /// The move is not allowed.
    Illegal(IllegalMove),
}

/// What the host sends a guest.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum ToGuest {
    /// The game: its seats in turn order, and its record. Sent when the guest takes its seat, and
    /// after every change of either.
    State {
        /// The seats, one per player in turn order.
        seats: Vec<SeatView>,
        /// The record.
        record: Record,
    },
    /// Every seat is taken; the host closes the connection.
    Full,
    /// The guest's move was not played.
    Rejected {
        /// The move, as sent.
        ply: u32,
        /// The vertex, as sent.
        vertex: Vertex,
        /// Why it was not played.
        reason: Rejection,
    },
}

/// Why a message could not be encoded or decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecError {
    /// The bytes are not a message of the expected type, or have bytes left over.
    Malformed,
    /// The message takes more than [`MAX_FRAME`] bytes.
    TooLarge,
}

/// Encodes a message.
///
/// # Errors
///
/// If the message takes more than [`MAX_FRAME`] bytes, or `serde` fails, which the messages here
/// never make it do.
pub fn encode<T: Serialize>(message: &T) -> Result<Vec<u8>, CodecError> {
    let bytes = postcard::to_allocvec(message).map_err(|_| CodecError::Malformed)?;
    if bytes.len() > MAX_FRAME {
        Err(CodecError::TooLarge)
    } else {
        Ok(bytes)
    }
}

/// Decodes a message, which must take all of `bytes`.
///
/// # Errors
///
/// If `bytes` is longer than [`MAX_FRAME`], is not a message of type `T`, or has bytes left over.
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, CodecError> {
    if bytes.len() > MAX_FRAME {
        return Err(CodecError::TooLarge);
    }
    match postcard::take_from_bytes(bytes) {
        Ok((message, [])) => Ok(message),
        Ok((_, [_, ..])) | Err(_) => Err(CodecError::Malformed),
    }
}
