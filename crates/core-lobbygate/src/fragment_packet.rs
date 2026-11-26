//! Fragment packets: one logical packet in more than one frame.
//!
// LIFT: stand-in for `bloodlib::FragmentPacket` and
// `bloodlib::FragmentPacketConcatenater` until the step 3 merge
// (bns-lift `src/Server/BloodLib/Packet/FragmentPacket.cpp`).
//!
//! Wire form of one fragment (a plain frame): `[cmd: u16][total: i32][chunk]`.
//!
//! | Fragment | `total` |
//! | --- | --- |
//! | The only one | The chunk size. |
//! | First of many | The sum of all chunk sizes. |
//! | Middle | -1 |
//! | Last of many | 0 |
//!
//! The logical packet is the chunks in sequence. A field is never split
//! between two fragments.
//!
//! A *frame list* is the memory form of a finished fragment packet:
//! `[len: u16][plain frame]` for each frame. One buffer holds all frames, so a
//! cached list is one allocation and a send makes no allocation.

use contract::wire::MAX_BODY;
use contract::{Command, Encode, EncodeError, Outbox, SessionId, WStr, Writer};

// LIFT: no PDB name. The C++ wire header is `[size: u16]` and `size` is not
// more than 4000 (`FragmentPacket::FreeSize` = 4000 - size). The plain frame
// has no size field, thus 3998.
pub(crate) const FRAGMENT_PLAIN_MAX: usize = 3998;

// LIFT: no PDB name. The bytes of `[cmd: u16][total: i32]`.
const FRAGMENT_HEAD: usize = 6;

// LIFT: no PDB name. PDB: `RepeatPacketComposer` keeps a stack of repeat counts.
// The deepest format in LobbyGate has 2 levels (`ListGoodsOk`).
const MAX_REPEAT_DEPTH: usize = 4;

fn put_at(buf: &mut [u8], at: usize, bytes: &[u8]) -> Result<(), EncodeError> {
    let dst = buf.get_mut(at..at + bytes.len()).ok_or(EncodeError::Overflow)?;
    dst.copy_from_slice(bytes);
    Ok(())
}

fn u16_at(buf: &[u8], at: usize) -> Option<u16> {
    let b = buf.get(at..at + 2)?;
    Some(u16::from_le_bytes([*b.first()?, *b.get(1)?]))
}

/// Gives each plain frame of a frame list.
pub(crate) fn frames(mut list: &[u8]) -> impl Iterator<Item = &[u8]> {
    core::iter::from_fn(move || {
        let len = usize::from(u16_at(list, 0)?);
        let frame = list.get(2..2 + len)?;
        list = list.get(2 + len..)?;
        Some(frame)
    })
}

/// Appends one usual packet to a frame list.
pub(crate) fn push_frame<P: Command + Encode + ?Sized>(
    list: &mut Vec<u8>,
    packet: &P,
) -> Result<(), EncodeError> {
    push_frame_with(list, P::CMD, |w| packet.encode(w))
}

/// Appends one frame to a frame list. On error the list does not change.
pub(crate) fn push_frame_with(
    list: &mut Vec<u8>,
    cmd: u16,
    body: impl FnOnce(&mut Writer<'_>) -> Result<(), EncodeError>,
) -> Result<(), EncodeError> {
    let start = list.len();
    list.extend_from_slice(&[0, 0]);
    list.extend_from_slice(&cmd.to_le_bytes());
    let res = body(&mut Writer::new(list, MAX_BODY));
    let len = u16::try_from(list.len() - start - 2).map_err(|_| EncodeError::Overflow);
    match (res, len) {
        (Ok(()), Ok(len)) => put_at(list, start, &len.to_le_bytes()),
        (Err(e), _) | (_, Err(e)) => {
            list.truncate(start);
            Err(e)
        }
    }
}

/// Queues each frame of a frame list for a session.
pub(crate) fn send_frames<M, J>(
    out: &mut Outbox<M, J>,
    session: SessionId,
    list: &[u8],
) -> Result<(), EncodeError> {
    for frame in frames(list) {
        out.send_frame(session, frame)?;
    }
    Ok(())
}

/// PDB: `FragmentPacket`. It composes a fragment packet into a frame list.
///
/// The buffer is the caller's, so a hot path can use it again.
#[derive(Debug)]
pub(crate) struct FragmentPacket<'b> {
    buf: &'b mut Vec<u8>,
    cmd: u16,
    /// The offset of the length field of the first frame.
    first: usize,
    /// The offset of the length field of the current frame.
    cur: usize,
    /// The offsets of the open repeat counts.
    repeat: [usize; MAX_REPEAT_DEPTH],
    depth: usize,
}

macro_rules! fragment_int {
    ($(#[$m:meta])* $name:ident, $t:ty) => {
        $(#[$m])*
        #[inline]
        pub(crate) fn $name(&mut self, v: $t) -> Result<&mut Self, EncodeError> {
            self.put(&v.to_le_bytes())
        }
    };
}

impl<'b> FragmentPacket<'b> {
    /// PDB: `FragmentPacket::FragmentPacket(command, format)`. It appends to `buf`.
    pub(crate) fn new<P: Command>(buf: &'b mut Vec<u8>) -> Self {
        let first = buf.len();
        let mut fp = Self {
            buf,
            cmd: P::CMD,
            first,
            cur: first,
            repeat: [0; MAX_REPEAT_DEPTH],
            depth: 0,
        };
        fp.push_head();
        fp
    }

    fn push_head(&mut self) {
        self.cur = self.buf.len();
        self.buf.extend_from_slice(&[0, 0]);
        self.buf.extend_from_slice(&self.cmd.to_le_bytes());
        self.buf.extend_from_slice(&[0; 4]);
    }

    fn plain_len(&self) -> usize {
        self.buf.len() - self.cur - 2
    }

    /// PDB: `FragmentPacket::FreeSize`. The free bytes of the current fragment.
    pub(crate) fn free_size(&self) -> usize {
        FRAGMENT_PLAIN_MAX.saturating_sub(self.plain_len())
    }

    /// PDB: `Packet::Allocate`. Starts a new fragment.
    fn allocate(&mut self) {
        // The plain size is at most `FRAGMENT_PLAIN_MAX`, so it fits in the field.
        let len = u16::try_from(self.plain_len()).unwrap_or(u16::MAX);
        if let Some(slot) = self.buf.get_mut(self.cur..self.cur + 2) {
            slot.copy_from_slice(&len.to_le_bytes());
        }
        self.push_head();
    }

    // LIFT: no PDB name. The C++ lift helper `reserveFragment` (Client.cpp) and
    // `Reserve` (LobbyGatePredefine.cpp): inlined code at for example LobbyGate 0x153f5.
    /// Starts a new fragment when the free size is less than `need`.
    pub(crate) fn reserve(&mut self, need: usize) {
        if self.free_size() < need {
            self.allocate();
        }
    }

    /// Appends raw bytes as one field. PDB: `FragmentPacket::Compose`.
    pub(crate) fn put(&mut self, bytes: &[u8]) -> Result<&mut Self, EncodeError> {
        self.reserve(bytes.len());
        if bytes.len() > self.free_size() {
            return Err(EncodeError::Overflow);
        }
        self.buf.extend_from_slice(bytes);
        Ok(self)
    }

    fragment_int!(/// Format `c`, `Q`.
        u8, u8);
    fragment_int!(/// Format `h`.
        i16, i16);
    fragment_int!(/// Format `i`.
        i32, i32);
    fragment_int!(/// Format `q`.
        i64, i64);

    fn sized(&mut self, bytes: &[u8], count: usize) -> Result<&mut Self, EncodeError> {
        let count = i16::try_from(count).map_err(|_| EncodeError::TooLong)?;
        let size = 2 + bytes.len();
        self.reserve(size);
        if size > self.free_size() {
            return Err(EncodeError::Overflow);
        }
        self.buf.extend_from_slice(&count.to_le_bytes());
        self.buf.extend_from_slice(bytes);
        Ok(self)
    }

    /// Format `s`.
    pub(crate) fn wstr(&mut self, s: WStr<'_>) -> Result<&mut Self, EncodeError> {
        self.sized(s.as_bytes(), s.len())
    }

    /// Format `b`, `K`.
    pub(crate) fn blob(&mut self, data: &[u8]) -> Result<&mut Self, EncodeError> {
        self.sized(data, data.len())
    }

    /// PDB: `FragmentPacket::StartRepeat`. Writes a repeat count of 0.
    pub(crate) fn start_repeat(&mut self) -> Result<&mut Self, EncodeError> {
        if self.depth >= MAX_REPEAT_DEPTH {
            return Err(EncodeError::Overflow);
        }
        self.reserve(2);
        if let Some(slot) = self.repeat.get_mut(self.depth) {
            *slot = self.buf.len();
        }
        self.depth += 1;
        self.buf.extend_from_slice(&[0, 0]);
        Ok(self)
    }

    /// PDB: `FragmentPacket::IncRepeatCount`. The count includes the records
    /// in later fragments.
    pub(crate) fn inc_repeat_count(&mut self) -> Result<&mut Self, EncodeError> {
        let at = self
            .depth
            .checked_sub(1)
            .and_then(|d| self.repeat.get(d))
            .copied()
            .ok_or(EncodeError::Overflow)?;
        let count = u16_at(self.buf, at).ok_or(EncodeError::Overflow)?;
        // The count is a C++ `short`.
        let count = count
            .checked_add(1)
            .filter(|c| *c <= 0x7FFF)
            .ok_or(EncodeError::TooLong)?;
        put_at(self.buf, at, &count.to_le_bytes())?;
        Ok(self)
    }

    /// PDB: `RepeatPacketComposer::PopRepeatCount`. Ends the open repeat block.
    pub(crate) fn pop_repeat_count(&mut self) -> &mut Self {
        self.depth = self.depth.saturating_sub(1);
        self
    }

    // LIFT: no PDB name. The C++ lift helper `finalizeFragment` (Client.cpp):
    // inlined `Packet::Finalize` with the fragment splitter.
    /// Writes the length and the `total` field of each fragment.
    pub(crate) fn finalize(self) -> Result<(), EncodeError> {
        let Self { buf, first, cur, .. } = self;
        let last_len = u16::try_from(buf.len() - cur - 2).map_err(|_| EncodeError::Overflow)?;
        put_at(buf, cur, &last_len.to_le_bytes())?;
        // Pass 1: the sum of the chunk sizes.
        let mut sum = 0usize;
        let mut at = first;
        while at < buf.len() {
            let len = usize::from(u16_at(buf, at).ok_or(EncodeError::Overflow)?);
            sum += len.saturating_sub(FRAGMENT_HEAD);
            at += 2 + len;
        }
        let sum = i32::try_from(sum).map_err(|_| EncodeError::TooLong)?;
        // Pass 2: the `total` fields.
        let mut at = first;
        while at < buf.len() {
            let len = usize::from(u16_at(buf, at).ok_or(EncodeError::Overflow)?);
            let total: i32 = if at == first {
                sum
            } else if at == cur {
                0
            } else {
                -1
            };
            put_at(buf, at + 4, &total.to_le_bytes())?;
            at += 2 + len;
        }
        Ok(())
    }
}

/// The result of [`FragmentPacketConcatenater::add`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Added {
    /// More fragments must come.
    More,
    /// The packet has one fragment. The payload is the chunk of this frame.
    CompletedInPlace,
    /// The packet is complete. The payload is in the buffer.
    Completed,
}

/// PDB: `FragmentPacketConcatenater`. It joins the fragments of one link.
#[derive(Debug, Default)]
pub(crate) struct FragmentPacketConcatenater {
    /// PDB: `FragmentPacketConcatenater::buffer`. The chunks so far.
    pub(crate) buffer: Vec<u8>,
    /// PDB: `FragmentPacketConcatenater::Command`. 0 = no packet is open.
    command: u16,
    /// PDB: `FragmentPacketConcatenater::TotalSize`.
    total_size: i32,
}

impl FragmentPacketConcatenater {
    /// Forgets the open packet. The buffer keeps its memory.
    pub(crate) fn clear(&mut self) {
        self.buffer.clear();
        self.command = 0;
        self.total_size = 0;
    }

    /// PDB: `FragmentPacketConcatenater::check` (LobbyGate 0x2810).
    fn check(&mut self, cmd: u16, total: i32, chunk: &[u8]) -> bool {
        if self.command == 0 {
            self.command = cmd;
            self.total_size = total;
        }
        let size = self.buffer.len() + chunk.len();
        self.command == cmd && usize::try_from(self.total_size).is_ok_and(|t| t >= size)
    }

    /// PDB: `FragmentPacketConcatenater::Add` (LobbyGate 0x25d0).
    ///
    /// `body` is the frame body: `[total: i32][chunk]`. `None` = a bad
    /// fragment; the caller closes the link.
    pub(crate) fn add(&mut self, cmd: u16, body: &[u8]) -> Option<Added> {
        let (head, chunk) = body.split_at_checked(4)?;
        let total = i32::from_le_bytes(head.try_into().ok()?);
        match total {
            0 => {
                if !self.check(cmd, total, chunk) {
                    return None;
                }
                self.buffer.extend_from_slice(chunk);
                (usize::try_from(self.total_size) == Ok(self.buffer.len())).then_some(Added::Completed)
            }
            -1 => {
                if self.buffer.is_empty() || !self.check(cmd, total, chunk) {
                    return None;
                }
                self.buffer.extend_from_slice(chunk);
                Some(Added::More)
            }
            t if t < 0 => None,
            t => {
                if self.buffer.is_empty() && usize::try_from(t) == Ok(chunk.len()) {
                    return Some(Added::CompletedInPlace);
                }
                if !self.check(cmd, total, chunk) {
                    return None;
                }
                self.buffer.extend_from_slice(chunk);
                Some(Added::More)
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // Test code may stop on a wrong value.
pub(crate) mod tests {
    use super::*;
    use crate::packets::{LobbyGateGetWorldInfoListOk, LobbyGateKickNotify};

    /// Joins the chunks of a frame list. It checks the `total` fields with a
    /// concatenater, as the client does.
    pub(crate) fn concat(list: &[u8]) -> (u16, Vec<u8>) {
        let mut c = FragmentPacketConcatenater::default();
        let mut cmd = 0;
        let count = frames(list).count();
        for (i, frame) in frames(list).enumerate() {
            cmd = u16::from_le_bytes([frame[0], frame[1]]);
            assert!(frame.len() <= FRAGMENT_PLAIN_MAX);
            match c.add(cmd, &frame[2..]).expect("valid fragment") {
                Added::CompletedInPlace => {
                    assert_eq!(count, 1);
                    return (cmd, frame[6..].to_vec());
                }
                Added::Completed => assert_eq!(i, count - 1),
                Added::More => assert!(i < count - 1),
            }
        }
        (cmd, c.buffer)
    }

    #[test]
    fn fragment_packet_one_fragment() {
        let mut buf = Vec::new();
        let mut fp = FragmentPacket::new::<LobbyGateGetWorldInfoListOk>(&mut buf);
        fp.start_repeat().unwrap();
        fp.i16(7).unwrap().inc_repeat_count().unwrap();
        fp.pop_repeat_count();
        fp.finalize().unwrap();
        // len, cmd, total = chunk size, count, value.
        assert_eq!(buf, [10, 0, 0x19, 0, 4, 0, 0, 0, 1, 0, 7, 0]);
        assert_eq!(concat(&buf), (0x19, vec![1, 0, 7, 0]));
    }

    #[test]
    fn fragment_packet_three_fragments() {
        let mut buf = Vec::new();
        let mut fp = FragmentPacket::new::<LobbyGateGetWorldInfoListOk>(&mut buf);
        fp.start_repeat().unwrap();
        let blob = [0x5A; 1500];
        for _ in 0..6 {
            fp.blob(&blob).unwrap().inc_repeat_count().unwrap();
        }
        fp.finalize().unwrap();
        let totals: Vec<i32> = frames(&buf)
            .map(|f| i32::from_le_bytes(f[2..6].try_into().unwrap()))
            .collect();
        // 2 blobs of 1502 bytes fit in one fragment.
        assert_eq!(totals, [2 + 6 * 1502, -1, 0]);
        let (cmd, payload) = concat(&buf);
        assert_eq!(cmd, 0x19);
        assert_eq!(payload.len(), 2 + 6 * 1502);
        assert_eq!(&payload[..2], &[6, 0]);
    }

    #[test]
    fn fragment_packet_reserve_starts_a_new_fragment() {
        let mut buf = Vec::new();
        let mut fp = FragmentPacket::new::<LobbyGateGetWorldInfoListOk>(&mut buf);
        fp.put(&[0; 3980]).unwrap();
        assert_eq!(fp.free_size(), 12);
        fp.reserve(12);
        fp.u8(1).unwrap();
        fp.reserve(12);
        fp.u8(2).unwrap();
        fp.finalize().unwrap();
        let lens: Vec<usize> = frames(&buf).map(<[u8]>::len).collect();
        assert_eq!(lens, [3987, 7]);
    }

    #[test]
    fn fragment_packet_field_too_long() {
        let mut buf = Vec::new();
        let mut fp = FragmentPacket::new::<LobbyGateGetWorldInfoListOk>(&mut buf);
        assert_eq!(fp.put(&[0; 3993]).err(), Some(EncodeError::Overflow));
    }

    #[test]
    fn fragment_packet_concatenater_add_bad_fragments() {
        let mut c = FragmentPacketConcatenater::default();
        // Too short for the total field.
        assert_eq!(c.add(2, &[0, 0]), None);
        // A middle fragment with no first fragment.
        assert_eq!(c.add(2, &[0xFF, 0xFF, 0xFF, 0xFF, 1]), None);
        // A total below -1.
        assert_eq!(c.add(2, &[0xFE, 0xFF, 0xFF, 0xFF, 1]), None);
        c.clear();
        // First fragment of 4 bytes, then a fragment of a different command.
        assert_eq!(c.add(2, &[4, 0, 0, 0, 1, 2]), Some(Added::More));
        assert_eq!(c.add(3, &[0, 0, 0, 0, 3, 4]), None);
        c.clear();
        // More bytes than the total.
        assert_eq!(c.add(2, &[4, 0, 0, 0, 1, 2]), Some(Added::More));
        assert_eq!(c.add(2, &[0xFF, 0xFF, 0xFF, 0xFF, 3, 4, 5]), None);
        c.clear();
        // The end comes too early.
        assert_eq!(c.add(2, &[4, 0, 0, 0, 1, 2]), Some(Added::More));
        assert_eq!(c.add(2, &[0, 0, 0, 0, 3]), None);
    }

    #[test]
    fn push_frame_and_frames_round_trip() {
        let mut list = Vec::new();
        push_frame(&mut list, &LobbyGateKickNotify { reason: 3 }).unwrap();
        push_frame(&mut list, &LobbyGateKickNotify { reason: 4 }).unwrap();
        let all: Vec<&[u8]> = frames(&list).collect();
        assert_eq!(all, [&[0x0A, 0, 3][..], &[0x0A, 0, 4][..]]);
    }
}
