//! Fragment packets: one logical packet in one or more frames.
//!
//! PDB: `FragmentPacket`, `FragmentPacketSplitter`, `RepeatPacketComposer`,
//! `FragmentPacketConcatenater` (`src/Server/Packet/FragmentPacket.cpp`),
//! `SendFragmentPacketConcatenater` (`BloodLib/include/PacketUtil.h`).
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

use contract::wire::{Command, DecodeError, DecodeErrorKind, Encode, EncodeError, Reader, Writer};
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

const _: () = assert!(
    MAX_PLAIN_BODY == contract::wire::MAX_BODY,
    "proto and contract disagree on the body limit"
);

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

/// The largest joined size that a receiver accepts from a peer.
///
/// The C++ has no limit: `PacketConcatenateBuffer::Add` (`BloodLib/source/PacketUtil.cpp`, LobbyGate 0x1BB00)
/// makes its buffer two times larger until the data fits.
// LIFT: no PDB name. Safety limit of the Rust port; a peer can not make a shard allocate 2 GB.
pub const FRAGMENT_TOTAL_LIMIT: i32 = 1 << 20;

/// True when the size marker of a fragment frame is above [`FRAGMENT_TOTAL_LIMIT`].
///
/// `body` is the frame body after the command id (`[marker][payload]`). Call this before
/// [`FragmentPacketConcatenater::add`] on a port where the peer is not trusted.
// LIFT: no PDB name. No C++ code; see `FRAGMENT_TOTAL_LIMIT`.
#[must_use]
pub fn total_over_limit(body: &[u8]) -> bool {
    body.first_chunk::<4>()
        .is_some_and(|marker| i32::from_le_bytes(*marker) > FRAGMENT_TOTAL_LIMIT)
}

/// Keeps the fragments of one relay as they came, for a send with no new split.
///
/// PDB: `SendFragmentPacketConcatenater` (`BloodLib/include/PacketUtil.h`; CacheGate 0x6f10,
/// used in `HandleCacheGateFragmentRelay` 0x5880).
///
/// PDB: `_packet` (`PacketConcatenateBuffer`) is a chain of packet buffers. Here it is one
/// frame list (see [`frame_list`]): each fragment is stored as `[u16 frame size][u16 cmd][body]`.
/// `clear` keeps the capacity: after the first relay, a session does not allocate for fragments.
#[derive(Debug, Default)]
pub struct SendFragmentPacketConcatenater {
    packet: Vec<u8>,
}

impl SendFragmentPacketConcatenater {
    /// Makes an empty value.
    #[must_use]
    pub const fn new() -> Self {
        Self { packet: Vec::new() }
    }

    /// PDB: `SendFragmentPacketConcatenater::Clear` (CacheGate 0x6f10).
    pub fn clear(&mut self) {
        self.packet.clear();
    }

    /// True when no fragment is stored (`_packet.CurHeader == nullptr`).
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.packet.is_empty()
    }

    /// The stored bytes of all fragments.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.packet.len()
    }

    /// PDB: `PacketConcatenateBuffer::Concatenate` (CacheGate 0x7300).
    /// Returns `false` when the body is too large for a frame.
    pub fn concatenate(&mut self, cmd: u16, body: &[u8]) -> bool {
        if body.len() > MAX_PLAIN_BODY {
            return false;
        }
        let Ok(size) = u16::try_from(body.len() + 2) else {
            return false;
        };
        self.packet.extend_from_slice(&size.to_le_bytes());
        self.packet.extend_from_slice(&cmd.to_le_bytes());
        self.packet.extend_from_slice(body);
        true
    }

    /// The stored fragments as a frame list (see [`frame_list`]).
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.packet
    }

    /// The first stored fragment: `[cmd: u16][body]`. `None` = no fragment is stored.
    #[must_use]
    pub fn first(&self) -> Option<&[u8]> {
        frame_list(&self.packet).next()
    }
}

/// Gives each plain frame of a frame list.
///
/// A frame list is `[len: u16][plain frame]` for each frame. A plain frame is `[cmd: u16][body]`.
/// A damaged record ends the walk.
// LIFT: no PDB name. The C++ keeps finished packet buffers in a chain and sends the chain. The
// port keeps the frames as plain bytes, so a list can go to another shard in a message.
pub fn frame_list(mut list: &[u8]) -> impl Iterator<Item = &[u8]> {
    core::iter::from_fn(move || {
        let (len, rest) = list.split_first_chunk::<2>()?;
        let len = usize::from(u16::from_le_bytes(*len));
        let (frame, rest) = rest.split_at_checked(len)?;
        list = rest;
        Some(frame)
    })
}

/// Queues each frame of a frame list (see [`frame_list`]) for a session.
// LIFT: no PDB name. The C++ sends a cached `FragmentPacket` object with `Session::Send(Packet const*)`.
pub fn send_frames<M, J>(out: &mut Outbox<M, J>, session: SessionId, list: &[u8]) -> Result<(), EncodeError> {
    for frame in frame_list(list) {
        out.send_frame(session, frame)?;
    }
    Ok(())
}

// LIFT: no PDB name for the 4 functions below. The C++ composes a packet in a `Packet` buffer and
// keeps finished buffers in a chain. The port writes the frames to a frame list (see
// [`frame_list`]), so a list can go to another shard in a message and a cached list is one
// allocation. They came from the LobbyGate core (`frame_list.rs`).

fn push_plain_frame(list: &mut Vec<u8>, frame: &[u8]) -> Result<(), EncodeError> {
    let len = u16::try_from(frame.len()).map_err(|_| EncodeError::Overflow)?;
    list.extend_from_slice(&len.to_le_bytes());
    list.extend_from_slice(frame);
    Ok(())
}

/// Appends one usual packet to a frame list. On error the list does not change.
pub fn push_frame<P: Command + Encode + ?Sized>(list: &mut Vec<u8>, packet: &P) -> Result<(), EncodeError> {
    push_frame_with(list, P::CMD, packet)
}

/// The body of a bypass packet: the bytes go to the frame with no change.
struct BypassBody<'a>(&'a [u8]);

impl Encode for BypassBody<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.put(self.0)?;
        Ok(())
    }
}

/// Appends one bypass packet: a command id and a body with no change. On error the list does not change.
pub fn push_bypass_frame(list: &mut Vec<u8>, cmd: u16, body: &[u8]) -> Result<(), EncodeError> {
    push_frame_with(list, cmd, &BypassBody(body))
}

/// Appends one usual packet with a given command id. On error the list does not change.
fn push_frame_with<P: Encode + ?Sized>(list: &mut Vec<u8>, cmd: u16, packet: &P) -> Result<(), EncodeError> {
    let start = list.len();
    list.extend_from_slice(&[0, 0]);
    list.extend_from_slice(&cmd.to_le_bytes());
    let res = packet.encode(&mut Writer::new(list, MAX_PLAIN_BODY));
    let len = u16::try_from(list.len() - start - 2).map_err(|_| EncodeError::Overflow);
    match (res, len, list.get_mut(start..start + 2)) {
        (Ok(()), Ok(len), Some(slot)) => {
            slot.copy_from_slice(&len.to_le_bytes());
            Ok(())
        }
        (Err(e), ..) | (_, Err(e), _) => {
            list.truncate(start);
            Err(e)
        }
        (.., None) => Err(EncodeError::Overflow),
    }
}

/// PDB: `FragmentPacket::Finalize`, then the frames go to the end of a frame
/// list. On error the list does not change.
pub fn push_fragment_packet(list: &mut Vec<u8>, fp: &mut FragmentPacket) -> Result<(), EncodeError> {
    let start = list.len();
    let res = fp
        .frames()
        .and_then(|mut frames| frames.try_for_each(|frame| push_plain_frame(list, frame)));
    if res.is_err() {
        list.truncate(start);
    }
    res
}

#[cfg(test)]
#[allow(unreachable_pub)] // The `record!` macro writes `pub` items. These test records are private.
mod tests {
    use contract::testing::session;
    use contract::wire::DecodeErrorKind;

    use super::*;

    record! {
        pub struct Item<'a>: "qb" {
            pub id: u64 [reserve 0x10],
            pub data: &'a [u8],
        }
    }

    record! {
        pub struct Head: "hiq" {
            pub key: u64,
        }
    }

    fn frames(fp: &mut FragmentPacket) -> Vec<Vec<u8>> {
        fp.frames().unwrap().map(<[u8]>::to_vec).collect()
    }

    fn join(cmd: u16, frames: &[Vec<u8>]) -> Vec<u8> {
        let mut joiner = FragmentPacketConcatenater::new();
        for (i, frame) in frames.iter().enumerate() {
            assert_eq!(frame[..2], cmd.to_le_bytes());
            match joiner.add(cmd, &frame[2..]).unwrap() {
                FragmentAdd::Completed(payload) => {
                    assert_eq!(i, frames.len() - 1);
                    return payload.to_vec();
                }
                FragmentAdd::More => assert!(i < frames.len() - 1),
            }
        }
        panic!("not complete");
    }

    #[test]
    fn finalize_no_field_gives_one_empty_frame() {
        let mut fp = FragmentPacket::new(0x19);
        assert_eq!(frames(&mut fp), [vec![0x19, 0, 0, 0, 0, 0]]);
    }

    #[test]
    fn compose_one_frame_marker_is_total_size() {
        let mut fp = FragmentPacket::new(7);
        fp.compose(&Head { key: 1 }).unwrap();
        fp.start_repeat().unwrap();
        for id in 0..3u64 {
            fp.compose(&Item { id, data: &[9] }).unwrap();
            fp.inc_repeat_count().unwrap();
        }
        fp.pop_repeat_count().unwrap();
        let all = frames(&mut fp);
        assert_eq!(all.len(), 1);
        let payload = 8 + 2 + 3 * 11;
        assert_eq!(all[0][2..6], i32::to_le_bytes(payload));
        assert_eq!(all[0][14..16], [3, 0]);
        assert_eq!(join(7, &all), all[0][6..]);
    }

    #[test]
    fn compose_splits_between_fields_and_keeps_the_count_in_the_first_frame() {
        let blob = [0x5A; 1000];
        let mut fp = FragmentPacket::new(0x24);
        fp.compose(&Head { key: 0x0102 }).unwrap();
        fp.start_repeat().unwrap();
        for id in 0..10u64 {
            fp.compose(&Item { id, data: &blob }).unwrap();
            fp.inc_repeat_count().unwrap();
        }
        fp.pop_repeat_count().unwrap();
        let all = frames(&mut fp);
        // One item = 8 + 2 + 1000 bytes. Frame 0: 6 + 8 + 2 + 3 items = 3046. The next id fits
        // (3054), its blob does not (4056 > 3998): the blob starts frame 1. Frames 1 and 2 have
        // one blob, two items and one id. Frame 3 has the last blob.
        assert_eq!(all.len(), 4);
        assert_eq!(all[0].len(), 6 + 8 + 2 + 3 * 1010 + 8);
        assert_eq!(all[1].len(), 6 + 1002 + 2 * 1010 + 8);
        assert_eq!(all[3].len(), 6 + 1002);
        assert!(all.iter().all(|f| f.len() <= MAX_FRAME));
        let total = 8 + 2 + 10 * 1010;
        assert_eq!(all[0][2..6], i32::to_le_bytes(total));
        assert_eq!(all[1][2..6], (-1i32).to_le_bytes());
        assert_eq!(all[2][2..6], (-1i32).to_le_bytes());
        assert_eq!(all[3][2..6], 0i32.to_le_bytes());
        assert_eq!(all[0][14..16], [10, 0]);
        // The joined payload is the same as one large encode.
        let mut want = Vec::new();
        let mut w = Writer::new(&mut want, 100_000);
        w.u64(0x0102).unwrap().u16(10).unwrap();
        for id in 0..10u64 {
            w.u64(id).unwrap().blob(&blob).unwrap();
        }
        assert_eq!(join(0x24, &all), want);
    }

    #[test]
    fn reserve_starts_a_new_frame_before_the_group() {
        let mut fp = FragmentPacket::new(1);
        // Fill the frame so that 12 bytes are free: the id (8 bytes) fits, but `[reserve 0x10]` does not.
        fp.compose(&Item {
            id: 0,
            data: &[0; MAX_FRAME - 6 - 10 - 12],
        })
        .unwrap();
        assert_eq!(fp.free_size(), 12);
        fp.compose(&Item { id: 1, data: &[] }).unwrap();
        let all = frames(&mut fp);
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].len(), 6 + 10);
        // Without the reserve, the id stays in frame 0.
        let mut fp = FragmentPacket::new(1);
        fp.compose(&Item {
            id: 0,
            data: &[0; MAX_FRAME - 6 - 10 - 12],
        })
        .unwrap();
        fp.field(&1u64).unwrap();
        assert_eq!(fp.frame_count(), 1);
    }

    #[test]
    fn start_repeat_full_frame_starts_a_new_frame() {
        let mut fp = FragmentPacket::new(1);
        fp.field(&[0u8; MAX_FRAME - 6 - 2 - 1].as_slice()).unwrap();
        assert_eq!(fp.free_size(), 1);
        fp.start_repeat().unwrap();
        fp.inc_repeat_count().unwrap();
        fp.pop_repeat_count().unwrap();
        let all = frames(&mut fp);
        assert_eq!(all.len(), 2);
        assert_eq!(all[1][6..], [1, 0]);
    }

    #[test]
    fn repeat_errors() {
        let mut fp = FragmentPacket::new(1);
        assert_eq!(fp.inc_repeat_count(), Err(EncodeError::Overflow));
        assert_eq!(fp.pop_repeat_count(), Err(EncodeError::Overflow));
        for _ in 0..MAX_REPEAT_DEPTH {
            fp.start_repeat().unwrap();
        }
        assert_eq!(fp.start_repeat(), Err(EncodeError::Overflow));
        // A field that is larger than one frame is an error.
        let big = vec![0u8; MAX_FRAGMENT_PAYLOAD];
        assert!(fp.field(&big.as_slice()).is_err());
    }

    #[test]
    fn reset_keeps_no_data() {
        let mut fp = FragmentPacket::new(1);
        fp.compose(&Head { key: 1 }).unwrap();
        let _ = frames(&mut fp);
        assert!(fp.compose(&Head { key: 1 }).is_err());
        fp.reset(2);
        fp.compose(&Head { key: 3 }).unwrap();
        assert_eq!(frames(&mut fp), [vec![2, 0, 8, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0]]);
    }

    #[test]
    fn send_queues_each_frame() {
        let mut out = Outbox::<(), ()>::new();
        let mut fp = FragmentPacket::new(5);
        for _ in 0..3 {
            fp.field(&[1u8; 3000].as_slice()).unwrap();
        }
        fp.send(&mut out, session(1)).unwrap();
        assert_eq!(fp.frame_count(), 3);
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn add_rejects_bad_frames() {
        let mut j = FragmentPacketConcatenater::new();
        // A short marker.
        assert_eq!(j.add(1, &[0, 0]).unwrap_err().kind, DecodeErrorKind::Truncated);
        // MORE_DATA with no first frame.
        assert_eq!(
            j.add(1, &(-1i32).to_le_bytes()).unwrap_err().kind,
            DecodeErrorKind::BadValue
        );
        // A negative size.
        assert_eq!(
            j.add(1, &(-2i32).to_le_bytes()).unwrap_err().kind,
            DecodeErrorKind::BadValue
        );
        // First frame of 4 bytes, 2 bytes come.
        let mut first = 4i32.to_le_bytes().to_vec();
        first.extend_from_slice(&[1, 2]);
        assert_eq!(j.add(1, &first).unwrap(), FragmentAdd::More);
        assert_eq!(j.command(), 1);
        // Another command.
        let mut last = 0i32.to_le_bytes().to_vec();
        last.extend_from_slice(&[3, 4]);
        assert_eq!(j.add(2, &last).unwrap_err().kind, DecodeErrorKind::BadCommand);
        // Too many bytes.
        let mut long = (-1i32).to_le_bytes().to_vec();
        long.extend_from_slice(&[3, 4, 5]);
        assert_eq!(j.add(1, &long).unwrap_err().kind, DecodeErrorKind::BadLength);
        // The good last frame.
        assert_eq!(j.add(1, &last).unwrap(), FragmentAdd::Completed(&[1, 2, 3, 4]));
        j.clear();
        assert_eq!(j.command(), 0);
        // A last frame that leaves the packet short.
        assert_eq!(j.add(1, &first).unwrap(), FragmentAdd::More);
        assert_eq!(
            j.add(1, &0i32.to_le_bytes()).unwrap_err().kind,
            DecodeErrorKind::BadLength
        );
    }

    #[test]
    fn send_concatenater_keeps_each_fragment() {
        let mut c = SendFragmentPacketConcatenater::new();
        assert!(c.is_empty());
        assert_eq!(c.first(), None);
        assert!(c.concatenate(9, &[1, 2, 3]));
        assert!(c.concatenate(9, &[]));
        assert_eq!(c.len(), 4 + 3 + 4);
        let all: Vec<&[u8]> = frame_list(c.as_bytes()).collect();
        assert_eq!(all, vec![&[9u8, 0, 1, 2, 3][..], &[9u8, 0][..]]);
        assert_eq!(c.first(), Some(&[9u8, 0, 1, 2, 3][..]));
        c.clear();
        assert!(c.is_empty());
    }

    #[test]
    fn send_concatenater_refuses_a_body_above_the_frame_limit() {
        let mut c = SendFragmentPacketConcatenater::new();
        assert!(!c.concatenate(9, &vec![0; MAX_PLAIN_BODY + 1]));
        assert!(c.concatenate(9, &vec![0; MAX_PLAIN_BODY]));
    }

    #[test]
    fn frame_list_stops_at_a_damaged_record() {
        assert_eq!(frame_list(&[5, 0, 1]).count(), 0);
        assert_eq!(frame_list(&[1]).count(), 0);
        assert_eq!(frame_list(&[2, 0, 7, 0, 9]).count(), 1);
    }

    #[test]
    fn send_frames_queues_each_frame() {
        let mut out = Outbox::<(), ()>::new();
        send_frames(&mut out, session(1), &[2, 0, 7, 0, 3, 0, 8, 0, 1]).unwrap();
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn total_over_limit_reads_the_marker() {
        assert!(!total_over_limit(&FRAGMENT_TOTAL_LIMIT.to_le_bytes()));
        assert!(total_over_limit(&(FRAGMENT_TOTAL_LIMIT + 1).to_le_bytes()));
        assert!(!total_over_limit(&[0xFF, 0xFF, 0xFF]));
        assert!(!total_over_limit(&(-1i32).to_le_bytes()));
    }

    #[test]
    fn push_frame_and_frames_round_trip() {
        let mut list = Vec::new();
        push_frame(&mut list, &crate::lobby_gate::LobbyGateKickNotify { reason: 3 }).unwrap();
        push_frame(&mut list, &crate::lobby_gate::LobbyGateKickNotify { reason: 4 }).unwrap();
        let got: Vec<&[u8]> = frame_list(&list).collect();
        assert_eq!(got, [&[0x0A, 0, 3][..], &[0x0A, 0, 4][..]]);
    }

    #[test]
    fn push_fragment_packet_one_fragment() {
        let mut list = Vec::new();
        let mut fp = FragmentPacket::new(0x19);
        fp.start_repeat().unwrap();
        fp.pop_repeat_count().unwrap();
        push_fragment_packet(&mut list, &mut fp).unwrap();
        assert_eq!(list, [8, 0, 0x19, 0, 2, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn push_bypass_frame_keeps_the_list_on_error() {
        let mut list = vec![1, 0, 9];
        push_bypass_frame(&mut list, 7, &[5, 6]).unwrap();
        assert_eq!(list, [1, 0, 9, 4, 0, 7, 0, 5, 6]);
        assert_eq!(
            push_bypass_frame(&mut list, 7, &vec![0; MAX_PLAIN_BODY + 1]),
            Err(EncodeError::Overflow)
        );
        assert_eq!(list, [1, 0, 9, 4, 0, 7, 0, 5, 6]);
    }
}
