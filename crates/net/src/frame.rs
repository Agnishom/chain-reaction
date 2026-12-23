//! Frames on a QUIC stream, the handshake, and the codes with which connections are closed.
//!
//! Every message travels in a *frame*: its length in 4 bytes, big-endian, then its encoding by
//! [`message::encode`], of at most [`MAX_FRAME`] bytes. The first frame each side sends is its
//! [`Hello`] ([`handshake`]). See `docs/design/online.md`.
//!
//! When a side closes a connection, it says why in QUIC's application error code, as a
//! [`CloseCode`]. Closing discards what the other side has not read yet, so the code, and not a
//! last message, is what the other side can rely on.

use std::time::Duration;

use chain_reaction_protocol::message::{self, CodecError, Hello, MAX_FRAME, VERSION};
use iroh::endpoint::{ApplicationClose, Connection};
use iroh::endpoint::{
    ConnectionError, ReadError as StreamReadError, ReadExactError, RecvStream, SendStream, VarInt,
    WriteError as StreamWriteError,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// How long a side waits, once a connection is made, for the other side's hello. Over the relays a
/// handshake takes a second or two.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// How many malformed frames a side bears on one connection: it closes the connection at the
/// next one. Each is reported, and an endless stream of them would flood the player with reports.
pub const MALFORMED_LIMIT: u32 = 8;

/// The most messages that may wait to be written to one connection. They pile up only if the
/// other side stops reading, since a side writes far less than a stream's flow-control window
/// holds; a side whose backlog goes past it is disconnected ([`Violation::Backlog`]).
pub const BACKLOG_LIMIT: usize = 32;

/// A breach of the protocol by the other side. It is reported to the player, never obeyed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Violation {
    /// The other side speaks another version of the protocol.
    VersionMismatch {
        /// The version this build speaks, [`VERSION`].
        ours: u32,
        /// The version the other side speaks.
        theirs: u32,
    },
    /// A frame announced a length above [`MAX_FRAME`]. The stream cannot be read further.
    TooLarge {
        /// The announced length.
        length: u32,
    },
    /// The stream ended inside a frame.
    Truncated,
    /// A frame does not hold a message of the expected type. The frames after it can still be
    /// read, up to [`MALFORMED_LIMIT`] of them on one connection.
    Malformed,
    /// The other side sent no hello within [`HANDSHAKE_TIMEOUT`].
    Silent,
    /// The other side stopped reading: more than [`BACKLOG_LIMIT`] messages waited for it.
    Backlog,
}

impl Violation {
    /// Whether the stream can still be read after this violation: only after a malformed frame,
    /// whose length was read.
    #[must_use]
    pub fn recoverable(self) -> bool {
        match self {
            Self::Malformed => true,
            Self::VersionMismatch { .. }
            | Self::TooLarge { .. }
            | Self::Truncated
            | Self::Silent
            | Self::Backlog => false,
        }
    }
}

/// What a side still bears of the other side's breaches on one connection: [`MALFORMED_LIMIT`]
/// more malformed frames, and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tolerance {
    /// The malformed frames still borne.
    malformed: u32,
}

impl Tolerance {
    /// The tolerance of a new connection.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            malformed: MALFORMED_LIMIT,
        }
    }

    /// The tolerance left after `violation`, if the side goes on reading: only after a
    /// [recoverable](Violation::recoverable) one, while any is left.
    #[must_use]
    pub fn after(self, violation: Violation) -> Option<Self> {
        violation
            .recoverable()
            .then(|| self.malformed.checked_sub(1))
            .flatten()
            .map(|malformed| Self { malformed })
    }
}

impl Default for Tolerance {
    fn default() -> Self {
        Self::new()
    }
}

/// Why a frame could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// The stream or the connection failed.
    Lost(StreamReadError),
    /// The other side broke the protocol.
    Violation(Violation),
}

/// Why a frame could not be written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteError {
    /// The message could not be encoded within [`MAX_FRAME`] bytes.
    Codec(CodecError),
    /// The stream or the connection failed.
    Lost(StreamWriteError),
}

/// Why a handshake failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandshakeError {
    /// The other side speaks another version.
    Mismatch {
        /// The version sent.
        ours: u32,
        /// The version received.
        theirs: u32,
    },
    /// The other side's hello could not be read.
    Read(ReadError),
    /// The stream ended before the other side's hello.
    Ended,
    /// Our hello could not be written.
    Write(WriteError),
}

/// Writes `message` in one frame.
///
/// # Errors
///
/// If the message takes more than [`MAX_FRAME`] bytes, or the stream fails.
pub async fn write<T: Serialize>(send: &mut SendStream, message: &T) -> Result<(), WriteError> {
    let body = message::encode(message).map_err(WriteError::Codec)?;
    let length = u32::try_from(body.len()).map_err(|_| WriteError::Codec(CodecError::TooLarge))?;
    let frame: Vec<u8> = length.to_be_bytes().into_iter().chain(body).collect();
    send.write_all(&frame).await.map_err(WriteError::Lost)
}

/// Reads one frame and decodes its message; `None` if the stream ended cleanly before it.
///
/// # Errors
///
/// If the stream fails, ends inside the frame, or the frame is too large or not a `T`.
pub async fn read<T: DeserializeOwned>(recv: &mut RecvStream) -> Result<Option<T>, ReadError> {
    let mut header = [0; 4];
    match recv.read_exact(&mut header).await {
        Ok(()) => {}
        Err(ReadExactError::FinishedEarly(0)) => return Ok(None),
        Err(error) => return Err(lost_or_truncated(error)),
    }
    let length = u32::from_be_bytes(header);
    let size = usize::try_from(length)
        .ok()
        .filter(|&size| size <= MAX_FRAME)
        .ok_or(ReadError::Violation(Violation::TooLarge { length }))?;
    let mut body = vec![0; size];
    recv.read_exact(&mut body)
        .await
        .map_err(lost_or_truncated)?;
    message::decode(&body).map(Some).map_err(|error| {
        ReadError::Violation(match error {
            CodecError::Malformed => Violation::Malformed,
            CodecError::TooLarge => Violation::TooLarge { length },
        })
    })
}

/// A failed read of a frame's bytes: the stream ended inside the frame, or it failed.
fn lost_or_truncated(error: ReadExactError) -> ReadError {
    match error {
        ReadExactError::FinishedEarly(_) => ReadError::Violation(Violation::Truncated),
        ReadExactError::ReadError(error) => ReadError::Lost(error),
    }
}

/// Sends `ours` and reads the other side's hello. Each side sends before it reads, so neither
/// waits for the other. Sessions send `Hello { version: VERSION }`; another hello is for testing
/// how a peer of another version is met.
///
/// # Errors
///
/// If the versions differ, or a hello cannot be written or read.
pub async fn handshake(
    send: &mut SendStream,
    recv: &mut RecvStream,
    ours: Hello,
) -> Result<(), HandshakeError> {
    write(send, &ours).await.map_err(HandshakeError::Write)?;
    let theirs: Hello = read(recv)
        .await
        .map_err(HandshakeError::Read)?
        .ok_or(HandshakeError::Ended)?;
    if theirs.version == ours.version {
        Ok(())
    } else {
        Err(HandshakeError::Mismatch {
            ours: ours.version,
            theirs: theirs.version,
        })
    }
}

/// Why a side closed a connection, sent as QUIC's application error code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseCode {
    /// The guest left the game.
    Left,
    /// The host ended the game.
    HostLeft,
    /// No seat was open for the guest.
    Full,
    /// The versions differ. The reason holds the closing side's [`Hello`], so that the other side
    /// learns its version even if it had not read the hello yet.
    VersionMismatch,
    /// A newer connection from the same endpoint took this one's place.
    Replaced,
    /// The other side broke the protocol.
    Violation,
}

impl CloseCode {
    /// The code on the wire.
    const fn code(self) -> u32 {
        match self {
            Self::Left => 1,
            Self::HostLeft => 2,
            Self::Full => 3,
            Self::VersionMismatch => 4,
            Self::Replaced => 5,
            Self::Violation => 6,
        }
    }

    /// The close code a code on the wire stands for, if it is one of ours.
    #[must_use]
    pub fn of(code: VarInt) -> Option<Self> {
        match code.into_inner() {
            1 => Some(Self::Left),
            2 => Some(Self::HostLeft),
            3 => Some(Self::Full),
            4 => Some(Self::VersionMismatch),
            5 => Some(Self::Replaced),
            6 => Some(Self::Violation),
            _ => None,
        }
    }
}

impl From<CloseCode> for VarInt {
    fn from(code: CloseCode) -> Self {
        Self::from_u32(code.code())
    }
}

/// Closes `connection` with `code`, and for [`CloseCode::VersionMismatch`] our hello as the
/// reason. Closing a closed connection does nothing.
pub fn close(connection: &Connection, code: CloseCode) {
    let reason = match code {
        CloseCode::VersionMismatch => {
            message::encode(&Hello { version: VERSION }).unwrap_or_default()
        }
        CloseCode::Left
        | CloseCode::HostLeft
        | CloseCode::Full
        | CloseCode::Replaced
        | CloseCode::Violation => Vec::new(),
    };
    connection.close(code.into(), &reason);
}

/// How the other side closed a connection, if it closed it with one of our codes: the code, and
/// the version in its hello for [`CloseCode::VersionMismatch`] (`None` for the other codes, or a
/// reason that is not a hello).
#[must_use]
pub fn closed_by_peer(error: &ConnectionError) -> Option<(CloseCode, Option<u32>)> {
    let ConnectionError::ApplicationClosed(ApplicationClose { error_code, reason }) = error else {
        return None;
    };
    let code = CloseCode::of(*error_code)?;
    let version = match code {
        CloseCode::VersionMismatch => message::decode::<Hello>(reason)
            .ok()
            .map(|hello| hello.version),
        CloseCode::Left
        | CloseCode::HostLeft
        | CloseCode::Full
        | CloseCode::Replaced
        | CloseCode::Violation => None,
    };
    Some((code, version))
}
