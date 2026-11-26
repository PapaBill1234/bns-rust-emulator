//! Fragment packets: one logical packet in one or more frames.
//!
//! PDB: `FragmentPacket`, `FragmentPacketSplitter`, `RepeatPacketComposer`,
//! `FragmentPacketConcatenater` (`src/Server/Packet/FragmentPacket.cpp`).
//!
//! The C++ format of a fragment packet starts with `"hi"`: the command and a
//! size marker. Each frame has this form:
//!
//! ```text
//! [cmd: u16][marker: i32][payload]
//! ```
//!
//! | Frame | Marker |
//! | --- | --- |
//! | first (also when it is the only frame) | the payload size of all frames |
//! | middle | -1 |
//! | last (when there are two or more frames) | 0 |
//!
//! The payloads, joined in order, are the fields of the format after `"hi"`.
//! A field is never split: when it does not fit, the composer starts a new
//! frame. A `C` in the format is a repeat count (`u16`). The count is in the
//! frame that was current at `start_repeat`. A `;` has no bytes.

use contract::wire::{DecodeError, DecodeErrorKind, EncodeError, Reader, Writer};
use contract::{Outbox, SessionId};

use crate::field::{Field, FieldSink, Fields};

/// The size of a C++ packet buffer: the 2-byte size header, the command, the body.
/// PDB: the literal 4000 in `Packet::ComposeV` (LobbyGate 0x16A50) and `FragmentPacket::FreeSize` (0x38a0).
// LIFT: no PDB name.
pub const PACKET_BUFFER_SIZE: usize = 4000;

/// The largest frame (`[cmd][body]`) that a C++ packet buffer holds.
// LIFT: no PDB name. 4000 less the 2-byte size header.
pub const MAX_FRAME: usize = PACKET_BUFFER_SIZE - 2;

/// The largest plain body (the bytes after the command id) that the C++ `Packet::Compose` accepts.
// LIFT: no PDB name. 4000 less the size header and the command id.
pub const MAX_PLAIN_BODY: usize = MAX_FRAME - 2;

/// The bytes of the command id and the size marker at the start of each frame.
// LIFT: no PDB name. The literal 6 in `FragmentPacketSplitter::AddBuffer` (0x2280).
pub const FRAGMENT_HEADER: usize = 6;

/// The largest payload of one fragment frame.
// LIFT: no PDB name.
pub const MAX_FRAGMENT_PAYLOAD: usize = MAX_FRAME - FRAGMENT_HEADER;

/// The repeat depth limit. PDB: `RepeatPacketComposer::counts` has 3 entries.
// LIFT: no PDB name.
const MAX_REPEAT_DEPTH: usize = 3;

/// Composes one fragment packet. It holds the frames until `send`.
///
/// PDB: `FragmentPacket` with its `Packet`, `FragmentPacketSplitter` and `RepeatPacketComposer`.
///
/// Keep one value and call [`FragmentPacket::reset`] for each packet: the
/// buffers keep their capacity, so a hot path does not allocate.
///
/// The call order is the C++ call order at the send site:
///
/// ```text
/// fp.compose(&head)?;                // C++: fp.Compose(n, ...)
/// fp.start_repeat()?;                // C++: fp.StartRepeat()
/// for item in list {
///     fp.compose(&item)?;            // C++: fp.Compose(n, ...)
///     fp.inc_repeat_count()?;        // C++: fp.IncRepeatCount()
/// }
/// fp.pop_repeat_count()?;            // C++: fp.composer.PopRepeatCount()
/// fp.send(out, session)?;            // C++: Finalize + Session::Send(&fp.packet)
/// ```
#[derive(Debug, Default)]
pub struct FragmentPacket {
    /// PDB: `FragmentPacketSplitter::Command`.
    command: u16,
    /// All frames, back to back. Each frame is `[cmd][marker][payload]`.
    buf: Vec<u8>,
    /// The start offset in `buf` of each frame.
    frames: Vec<usize>,
    /// The offsets in `buf` of the open repeat counts. PDB: `RepeatPacketComposer::counts`.
    counts: [usize; MAX_REPEAT_DEPTH],
    /// The number of open repeat counts. PDB: `RepeatPacketComposer::top` + 1.
    depth: usize,
    /// One encoded field, before it goes to a frame.
    scratch: Vec<u8>,
    /// True after `finalize`.
    finalized: bool,
}

impl FragmentPacket {
    /// Makes an empty fragment packet. PDB: `FragmentPacket::FragmentPacket` (LobbyGate 0x2420).
    #[must_use]
    pub fn new(command: u16) -> Self {
        Self {
            command,
            ..Self::default()
        }
    }

    /// Starts a new packet in the same buffers. PDB: `Packet::Clear` + the constructor.
    pub fn reset(&mut self, command: u16) {
        self.command = command;
        self.buf.clear();
        self.frames.clear();
        self.depth = 0;
        self.finalized = false;
    }

    /// The command id. PDB: `Packet::FragmentPacketCmd`.
    #[must_use]
    pub const fn command(&self) -> u16 {
        self.command
    }

    /// The number of frames.
    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    /// The free bytes in the current frame. PDB: `FragmentPacket::FreeSize` (LobbyGate 0x38a0).
    #[must_use]
    pub fn free_size(&self) -> usize {
        match self.frames.last() {
            Some(&start) => MAX_FRAME.saturating_sub(self.buf.len() - start),
            None => 0,
        }
    }

    /// Starts a new frame. PDB: `Packet::Allocate(PacketComposer*)` (LobbyGate 0x168D0) +
    /// `FragmentPacketSplitter::AddBuffer` (0x2280).
    pub fn allocate(&mut self) {
        self.frames.push(self.buf.len());
        self.buf.extend_from_slice(&self.command.to_le_bytes());
        // `finalize` writes the marker.
        self.buf.extend_from_slice(&0i32.to_le_bytes());
    }

    /// Starts a new frame when the current frame has less than `need` free bytes.
    ///
    /// Some C++ send sites do this before a group of fields, so that the group
    /// stays in one frame. Copy each such call: it changes the frame split.
    // LIFT: no PDB name. Inlined test `4000 - CurHeader->size < need` (lift helper `LobbyDFpReserve`,
    // LobbyGate 0xcd00).
    pub fn reserve(&mut self, need: usize) {
        if self.free_size() < need {
            self.allocate();
        }
    }

    /// Writes one record, field by field. PDB: `FragmentPacket::Compose` (LobbyGate 0x38c0).
    pub fn compose<T: Fields>(&mut self, record: &T) -> Result<(), EncodeError> {
        record.fields(self)
    }

    /// Opens a repeat block: writes a count of 0. PDB: `FragmentPacket::StartRepeat` (LobbyGate 0x37f0).
    ///
    /// Some C++ sites call `composer.PushRepeatCount` with no free-size test. That is equal to
    /// this call when the frame has 2 free bytes. With less, the C++ writes after the buffer limit.
    // BUG(fixed): `RepeatPacketComposer::PushRepeatCount` with a full frame. This port starts a new frame.
    pub fn start_repeat(&mut self) -> Result<(), EncodeError> {
        if self.depth >= MAX_REPEAT_DEPTH {
            return Err(EncodeError::Overflow);
        }
        if self.free_size() < 2 {
            self.allocate();
        }
        if let Some(slot) = self.counts.get_mut(self.depth) {
            *slot = self.buf.len();
        }
        self.depth += 1;
        self.buf.extend_from_slice(&0u16.to_le_bytes());
        Ok(())
    }

    /// Adds 1 to the open repeat count. PDB: `FragmentPacket::IncRepeatCount` (LobbyGate 0x3840).
    pub fn inc_repeat_count(&mut self) -> Result<(), EncodeError> {
        let at = self
            .depth
            .checked_sub(1)
            .and_then(|top| self.counts.get(top).copied())
            .ok_or(EncodeError::Overflow)?;
        let Some([lo, hi]) = self.buf.get_mut(at..at + 2) else {
            return Err(EncodeError::Overflow);
        };
        // The C++ count is 16 bits and wraps. A wrap makes a packet that no peer can read.
        let count = u16::from_le_bytes([*lo, *hi])
            .checked_add(1)
            .ok_or(EncodeError::TooLong)?;
        [*lo, *hi] = count.to_le_bytes();
        Ok(())
    }

    /// Closes the open repeat block (format `;`). PDB: `RepeatPacketComposer::PopRepeatCount`.
    pub fn pop_repeat_count(&mut self) -> Result<(), EncodeError> {
        self.depth = self.depth.checked_sub(1).ok_or(EncodeError::Overflow)?;
        Ok(())
    }

    /// Writes the size markers. PDB: `FragmentPacketSplitter::Finalize` (LobbyGate 0x23a0).
    ///
    /// `send` and `frames` call it. A packet with no frame gets one empty frame.
    pub fn finalize(&mut self) -> Result<(), EncodeError> {
        if self.finalized {
            return Ok(());
        }
        if self.frames.is_empty() {
            self.allocate();
        }
        let total = self.buf.len() - self.frames.len() * FRAGMENT_HEADER;
        let total = i32::try_from(total).map_err(|_| EncodeError::TooLong)?;
        let last = self.frames.len() - 1;
        for (i, &start) in self.frames.iter().enumerate() {
            let marker = if i == 0 {
                total
            } else if i == last {
                0
            } else {
                -1
            };
            if let Some(slot) = self.buf.get_mut(start + 2..start + FRAGMENT_HEADER) {
                slot.copy_from_slice(&marker.to_le_bytes());
            }
        }
        self.finalized = true;
        Ok(())
    }

    /// The frames (`[cmd][marker][payload]`), in send order. It finalizes the packet.
    pub fn frames(&mut self) -> Result<impl Iterator<Item = &[u8]> + '_, EncodeError> {
        self.finalize()?;
        let buf = self.buf.as_slice();
        let frames = self.frames.as_slice();
        Ok(frames.iter().enumerate().map(move |(i, &start)| {
            let end = frames.get(i + 1).copied().unwrap_or(buf.len());
            buf.get(start..end).unwrap_or(&[])
        }))
    }

    /// Finalizes the packet and queues each frame for a session.
    /// PDB: `FragmentPacketSplitter::Finalize` + `Session::Send(Packet const*)`.
    pub fn send<M, J>(&mut self, out: &mut Outbox<M, J>, session: SessionId) -> Result<(), EncodeError> {
        for frame in self.frames()? {
            out.send_frame(session, frame)?;
        }
        Ok(())
    }
}

impl FieldSink for FragmentPacket {
    #[inline]
    fn reserve(&mut self, need: usize) {
        Self::reserve(self, need);
    }

    /// Writes one field. It starts a new frame when the field does not fit.
    /// PDB: one loop turn of `Packet::ComposeV` (LobbyGate 0x16A50).
    fn field<'f, F: Field<'f>>(&mut self, field: &F) -> Result<(), EncodeError> {
        if self.finalized {
            return Err(EncodeError::Overflow);
        }
        self.scratch.clear();
        // BUG(fixed): the C++ loop does not end when one field is larger than an empty frame.
        // This port returns an error.
        field.put(&mut Writer::new(&mut self.scratch, MAX_FRAGMENT_PAYLOAD))?;
        if self.frames.is_empty() || self.free_size() < self.scratch.len() {
            self.allocate();
        }
        self.buf.extend_from_slice(&self.scratch);
        Ok(())
    }
}

/// Reads the count of a repeat block (format `C`) from a joined fragment payload.
/// PDB: `RepeatPacketDecomposer::PushRepeatCount`.
#[inline]
pub fn repeat_count(r: &mut Reader<'_>) -> Result<u16, DecodeError> {
    r.u16()
}

/// The result of [`FragmentPacketConcatenater::add`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FragmentAdd<'a> {
    /// The packet is not complete. Give the next frame.
    More,
    /// The packet is complete. The slice is the joined payload (the fields after `"hi"`).
    Completed(&'a [u8]),
}

/// Joins the frames of one fragment packet. One value for each session and direction.
///
/// PDB: `FragmentPacketConcatenater` + `PacketConcatenateBuffer` (LobbyGate 0x25d0, 0x2810).
///
/// A packet in one frame is a view of the frame (no copy). A packet in two or
/// more frames is copied to the buffer of this value. The buffer keeps its capacity.
/// Call [`FragmentPacketConcatenater::clear`] after each completed packet and after each error.
#[derive(Debug, Default)]
pub struct FragmentPacketConcatenater {
    /// PDB: `FragmentPacketConcatenater::Command`. 0 = not set.
    command: u16,
    /// PDB: `FragmentPacketConcatenater::TotalSize`.
    total_size: i32,
    /// PDB: `PacketConcatenateBuffer::gbuffer` (the bytes) and `size` (the length).
    buffer: Vec<u8>,
}

impl FragmentPacketConcatenater {
    /// Makes an empty value.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets the packet in progress. PDB: `FragmentPacketConcatenater::Clear` (LobbyGate 0x2590).
    pub fn clear(&mut self) {
        self.command = 0;
        self.total_size = 0;
        self.buffer.clear();
    }

    /// The command of the packet in progress. 0 = none.
    #[must_use]
    pub const fn command(&self) -> u16 {
        self.command
    }

    /// Adds one frame: `cmd` and the body after the command id (`[marker][payload]`).
    /// PDB: `FragmentPacketConcatenater::Add` (LobbyGate 0x25d0).
    pub fn add<'a>(&'a mut self, cmd: u16, body: &'a [u8]) -> Result<FragmentAdd<'a>, DecodeError> {
        let mut r = Reader::new(body);
        // BUG(fixed): the C++ reads the marker with no size test.
        let total = r.i32()?;
        let payload = r.rest();
        if total == 0 {
            // END_DATA.
            self.append(cmd, total, payload, &r)?;
            if self.size() != i64::from(self.total_size) {
                return Err(r.error(DecodeErrorKind::BadLength));
            }
            return Ok(FragmentAdd::Completed(&self.buffer));
        }
        if total == -1 {
            // MORE_DATA.
            if self.buffer.is_empty() {
                return Err(r.error(DecodeErrorKind::BadValue));
            }
            self.append(cmd, total, payload, &r)?;
            return Ok(FragmentAdd::More);
        }
        if total < 0 {
            return Err(r.error(DecodeErrorKind::BadValue));
        }
        // FIRST.
        if i64::try_from(payload.len()) != Ok(i64::from(total)) || !self.buffer.is_empty() {
            self.append(cmd, total, payload, &r)?;
            return Ok(FragmentAdd::More);
        }
        self.check(cmd, total, payload.len(), &r)?;
        Ok(FragmentAdd::Completed(payload))
    }

    fn size(&self) -> i64 {
        i64::try_from(self.buffer.len()).unwrap_or(i64::MAX)
    }

    /// PDB: `FragmentPacketConcatenater::check` (LobbyGate 0x2810).
    fn check(&mut self, cmd: u16, total: i32, payload_len: usize, r: &Reader<'_>) -> Result<(), DecodeError> {
        if self.command == 0 {
            self.command = cmd;
            self.total_size = total;
        }
        if self.command != cmd {
            return Err(r.error(DecodeErrorKind::BadCommand));
        }
        let new_size = self
            .size()
            .saturating_add(i64::try_from(payload_len).unwrap_or(i64::MAX));
        if i64::from(self.total_size) < new_size {
            return Err(r.error(DecodeErrorKind::BadLength));
        }
        Ok(())
    }

    /// PDB: `PacketConcatenateBuffer::Add` (LobbyGate 0x1BB00, `PacketUtil.cpp`).
    fn append(&mut self, cmd: u16, total: i32, payload: &[u8], r: &Reader<'_>) -> Result<(), DecodeError> {
        self.check(cmd, total, payload.len(), r)?;
        self.buffer.extend_from_slice(payload);
        Ok(())
    }
}
