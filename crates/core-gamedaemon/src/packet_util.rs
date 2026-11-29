//! `Packet.cpp`, `PacketUtil.cpp` and `FragmentPacket.cpp` (lift files `source_packet.cpp`, `include_packet.cpp`,
//! `source_packetutil.cpp`, `fragmentpacket_h.cpp`, `fragmentpacket_cpp.cpp`): the frame primitives of the
//! GameDaemon packet code that the shared `proto` crate does not have. These are the reserve of a `b` field, the
//! inner packet (a sub packet with a 1-byte size) and the command word of the simple splitter.
//!
//! LIFT: the C++ code keeps raw pointers into the frames. The port keeps a [`PacketPos`] (frame index and byte
//! offset) for each pointer.
//!
//! | Frame offset | Size | Field |
//! | --- | --- | --- |
//! | 0 | 2 | `Packet::Header::size`: the frame size in bytes, the header included |
//! | 2 | size - 2 | the body |
//!
//! PARITY: `PACKET_ASSERT_CRASH` and `PACKETUTIL_ASSERT_CRASH` log "== CRASH == ASSERT CRASH" and the C++ stops
//! the daemon (`MakeCrash`). The port logs the line and stops the function (it gives `false` or 0).

/// LIFT: the size of one frame buffer (the C++ constant 4000 in each function).
pub const PACKET_BUFFER_SIZE: u16 = 4000;
/// LIFT: the size of `Packet::Header` (the C++ `HEADER_SIZE`).
pub const HEADER_SIZE: u16 = 2;

/// LIFT: the log line of `PACKET_ASSERT_CRASH` and `PACKETUTIL_ASSERT_CRASH`.
fn assert_crash() {
    tracing::error!("== CRASH == ASSERT CRASH");
}

/// LIFT: the C++ `static_cast<short>` of an `int`.
fn low_i16(value: i32) -> i16 {
    let b = value.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}

/// LIFT: a pointer into a frame of a [`Packet`]: the frame index and the byte offset from the frame start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PacketPos {
    /// The index in [`Packet::frames`].
    pub frame: usize,
    /// The byte offset from the start of the frame (the header included).
    pub offset: usize,
}

/// PDB: `Packet` (the frames and `CurHeader`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Packet {
    /// LIFT: the frame buffers that `Packet::Allocate` gets (each 4000 bytes).
    pub frames: Vec<Vec<u8>>,
    /// PDB: `Packet::CurHeader`. The index of the current frame. `None` is the null pointer.
    pub cur_header: Option<usize>,
}

/// PDB: `Packet::VarData`. The pointers that `Packet::Reserve` gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VarData {
    /// PDB: `Packet::VarData::size`. The position of the `short` size. `None` is the null pointer.
    pub size: Option<PacketPos>,
    /// PDB: `Packet::VarData::buffer`. The position of the bytes after the size. `None` is the null pointer.
    pub buffer: Option<PacketPos>,
}

/// PDB: `PacketDecomposer` (the fields that `Packet::DecomposeV` uses).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PacketDecomposer {
    /// PDB: `PacketFormatIterator::len`. The length of the format.
    pub len: i32,
    /// PDB: `PacketFormatIterator::index`. The current format index.
    pub index: i32,
    /// PDB: `PacketDecomposer::offset`. The read offset in the body.
    pub offset: u32,
}

impl Packet {
    /// LIFT: add a zero frame of 4000 bytes with the header size `size` and make it the current frame. This is the
    /// frame part of `Packet::Allocate` (not in this port).
    pub fn push_frame(&mut self, size: u16) {
        let mut frame = vec![0u8; usize::from(PACKET_BUFFER_SIZE)];
        frame[..2].copy_from_slice(&size.to_le_bytes());
        self.frames.push(frame);
        self.cur_header = Some(self.frames.len() - 1);
    }

    /// LIFT: `CurHeader->size`. `None` when `CurHeader` is null.
    pub fn header_size(&self) -> Option<u16> {
        let frame = self.frames.get(self.cur_header?)?;
        frame.first_chunk::<2>().map(|b| u16::from_le_bytes(*b))
    }

    /// LIFT: the job of the inline `Packet::AddSize`: `CurHeader->size += n`. A null `CurHeader` changes nothing.
    pub fn add_size(&mut self, n: u16) {
        let Some(size) = self.header_size() else {
            return;
        };
        self.write(self.header_pos(), &size.wrapping_add(n).to_le_bytes());
    }

    /// LIFT: `(char *)CurHeader + CurHeader->size`, the first free byte of the current frame.
    pub fn end(&self) -> Option<PacketPos> {
        Some(PacketPos {
            frame: self.cur_header?,
            offset: usize::from(self.header_size()?),
        })
    }

    /// LIFT: the frame start of the current frame (the position of the header size).
    fn header_pos(&self) -> Option<PacketPos> {
        Some(PacketPos {
            frame: self.cur_header?,
            offset: 0,
        })
    }

    /// LIFT: write `bytes` at `pos`. A write past the frame end writes nothing (the C++ writes with no check).
    fn write(&mut self, pos: Option<PacketPos>, bytes: &[u8]) {
        let Some(pos) = pos else {
            return;
        };
        let end = pos.offset.saturating_add(bytes.len());
        if let Some(dst) = self
            .frames
            .get_mut(pos.frame)
            .and_then(|f| f.get_mut(pos.offset..end))
        {
            dst.copy_from_slice(bytes);
        }
    }

    /// LIFT: read the byte at `pos`. `None` when `pos` is not in a frame.
    pub fn byte(&self, pos: PacketPos) -> Option<u8> {
        self.frames.get(pos.frame)?.get(pos.offset).copied()
    }

    /// LIFT: read the `short` at `pos`. `None` when `pos` is not in a frame.
    pub fn short(&self, pos: PacketPos) -> Option<i16> {
        let frame = self.frames.get(pos.frame)?;
        frame
            .get(pos.offset..)?
            .first_chunk::<2>()
            .map(|b| i16::from_le_bytes(*b))
    }

    /// PDB: `Packet::Reserve` (GameDaemon 0x6910a0). It writes the free size (minus the 2-byte size) as a `short`
    /// at the frame end and gives the position of that size and of the bytes after it. `pcr_format` is the
    /// current format character of the composer (`None` is a null composer).
    pub fn reserve(&mut self, pcr_format: Option<u8>, data: Option<&mut VarData>) -> bool {
        let (Some(size), Some(data)) = (self.header_size(), data) else {
            assert_crash();
            return false;
        };
        if pcr_format.is_some_and(|f| f != b'b') {
            assert_crash();
            return false;
        }
        let free = low_i16(i32::from(PACKET_BUFFER_SIZE) - i32::from(size));
        let avail = low_i16(i32::from(free) - 2);
        data.size = None;
        data.buffer = None;
        if avail <= 0 {
            return false;
        }
        let pos = self.end();
        self.write(pos, &avail.to_le_bytes());
        data.size = pos;
        data.buffer = pos.map(|p| PacketPos {
            offset: p.offset + 2,
            ..p
        });
        true
    }

    /// PDB: `Packet::DecomposeV` (GameDaemon 0x691ef0). `decompose` is `PacketBuffer::Decompose` with the current
    /// format and the arguments: it gets the body from the decomposer offset and the field count, and gives the
    /// bytes that it used.
    pub fn decompose_v(
        &self,
        pdr: Option<&mut PacketDecomposer>,
        n: i32,
        decompose: impl FnOnce(&[u8], i32) -> u16,
    ) -> u16 {
        let Some(pdr) = pdr else {
            tracing::error!("== CRASH == [packet], invalid pdr");
            return 0;
        };
        let Some(size) = self.header_size() else {
            tracing::error!("== CRASH == [packet], invalid CurHeader");
            return 0;
        };
        let offset = pdr.offset.cast_signed();
        if offset >= i32::from(size) - i32::from(HEADER_SIZE) {
            tracing::error!(
                "[packet], pdr->offset {} >= CurHeader->size {} - HEADER_SIZE {}",
                offset,
                size,
                HEADER_SIZE
            );
            return 0;
        }
        let count = if n >= 0 { n } else { pdr.len - pdr.index };
        // LIFT: a negative `offset` (an offset above 0x7FFFFFFF) passes the test. The C++ then reads far past the
        // frame. The port gives an empty body.
        let start =
            usize::from(HEADER_SIZE).saturating_add(usize::try_from(pdr.offset).unwrap_or(usize::MAX));
        let body = self
            .cur_header
            .and_then(|f| self.frames.get(f))
            .and_then(|frame| frame.get(start..usize::from(size)))
            .unwrap_or(&[]);
        let result = decompose(body, count);
        // ❓ With a negative `n` the C++ adds `n` (not `count`) to the index. No lifted caller gives a negative `n`.
        pdr.index = pdr.index.wrapping_add(n);
        pdr.offset = pdr.offset.wrapping_add(u32::from(result));
        result
    }

    /// PDB: `Packet::IncRepeatCount` (GameDaemon 0xac70). It sets the index after the repeat start and adds 1 to
    /// the count of the top repeat group.
    // LIFT: the bytes are the out-of-line form of the inline `RepeatPacketComposer::IncRepeatCount`. The C++ reads
    // the composer from `this`. The port takes the packet as `self` because the count is in its frames.
    pub fn inc_repeat_count(&mut self, rpc: &mut RepeatPacketComposer) {
        // LIFT: a `top` out of 0..3 reads past the arrays in the C++. The port changes nothing.
        let Some(top) = usize::try_from(rpc.top).ok().filter(|&t| t < 3) else {
            return;
        };
        let next = rpc.start[top].wrapping_add(1);
        match usize::try_from(rpc.sub_top).ok() {
            Some(s) if s < 3 => rpc.sub[s].index = next,
            Some(_) => return,
            None => rpc.index = next,
        }
        if let Some(pos) = rpc.counts[top]
            && let Some(count) = self.short(pos)
        {
            self.write(Some(pos), &count.wrapping_add(1).to_le_bytes());
        }
    }
}

/// PDB: `RepeatPacketComposer::SubPacketInfo`. One open inner packet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubPacketInfo {
    /// PDB: `RepeatPacketComposer::SubPacketInfo::size`. The position of the 1-byte size.
    pub size: Option<PacketPos>,
    /// PDB: `RepeatPacketComposer::SubPacketInfo::startPos`. The position of the inner packet start.
    pub start_pos: Option<PacketPos>,
    /// PDB: `RepeatPacketComposer::SubPacketInfo::format`. The format of the inner packet.
    pub format: Vec<u8>,
    /// PDB: `RepeatPacketComposer::SubPacketInfo::index`. The format index in the inner packet.
    pub index: i32,
}

/// PDB: `RepeatPacketComposer` (the repeat and inner packet state).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepeatPacketComposer {
    /// PDB: `PacketFormatIterator::index`. The current format index.
    pub index: i32,
    /// PDB: `RepeatPacketComposer::counts`. The positions of the `short` counts of the open repeat groups.
    pub counts: [Option<PacketPos>; 3],
    /// PDB: `RepeatPacketComposer::start`. The format index of each repeat group start.
    pub start: [i32; 3],
    /// PDB: `RepeatPacketComposer::top`. The top repeat group (-1: none).
    pub top: i32,
    /// PDB: `RepeatPacketComposer::sub`. The open inner packets.
    pub sub: [SubPacketInfo; 3],
    /// PDB: `RepeatPacketComposer::subTop`. The top inner packet (-1: none).
    pub sub_top: i32,
}

impl Default for RepeatPacketComposer {
    fn default() -> Self {
        Self {
            index: 0,
            counts: [None; 3],
            start: [0; 3],
            top: -1,
            sub: Default::default(),
            sub_top: -1,
        }
    }
}

impl RepeatPacketComposer {
    /// PDB: `RepeatPacketComposer::PushInnerPacket` (GameDaemon 0x692840). It opens an inner packet at the frame
    /// end: a 1-byte size (0), then the fields.
    pub fn push_inner_packet(&mut self, packet: &mut Packet, format: &[u8]) {
        // BUG(fixed): the C++ test is `subTop >= 3`, thus the 4th push writes `sub[3]` past the array (over
        // `subTop`). Fix: the 4th push logs the crash line and stops. Client sees: same for 3 or fewer open inner
        // packets.
        let Some(slot) = usize::try_from(self.sub_top + 1).ok().filter(|&s| s < 3) else {
            assert_crash();
            return;
        };
        let Some(pos) = packet.end() else {
            // LIFT: a null `CurHeader` is a write to the null pointer in the C++ (access violation).
            assert_crash();
            return;
        };
        self.sub_top += 1;
        let sub = &mut self.sub[slot];
        sub.size = Some(pos);
        sub.start_pos = Some(pos);
        packet.write(Some(pos), &[0]);
        packet.add_size(1);
        sub.format = format.to_vec();
        sub.index = 0;
    }

    /// PDB: `RepeatPacketComposer::PopInnerPacket` (GameDaemon 0x692960). It adds the inner packet length to its
    /// 1-byte size and closes it.
    pub fn pop_inner_packet(&mut self, packet: &mut Packet) {
        let Some(sub) = usize::try_from(self.sub_top).ok().and_then(|s| self.sub.get(s)) else {
            assert_crash();
            return;
        };
        // LIFT: the C++ subtracts 2 raw pointers. When `Packet::Allocate` gave a new frame after the push, the
        // pointers are in 2 buffers and the result has no meaning. The port takes that as a bad length.
        let diff = match (packet.end(), sub.start_pos) {
            (Some(end), Some(start)) if end.frame == start.frame => {
                i64::try_from(end.offset).unwrap_or(i64::MAX) - i64::try_from(start.offset).unwrap_or(0)
            }
            _ => 0,
        };
        if diff <= 0 || diff >= 255 {
            assert_crash();
            return;
        }
        let add = u8::try_from(diff).unwrap_or(0);
        if let Some(pos) = sub.size
            && let Some(size) = packet.byte(pos)
        {
            packet.write(Some(pos), &[size.wrapping_add(add)]);
        }
        self.sub_top -= 1;
    }
}

/// PDB: `FragmentPacket` (the packet and the composer).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FragmentPacket {
    /// PDB: `FragmentPacket::packet`.
    pub packet: Packet,
    /// PDB: `FragmentPacket::composer`.
    pub composer: RepeatPacketComposer,
}

impl FragmentPacket {
    /// PDB: `FragmentPacket::StartInnerPacket` (GameDaemon 0x271c0). When no frame is open or the frame has less
    /// than 255 free bytes, it calls `allocate` (`Packet::Allocate`) first. Then it opens the inner packet.
    pub fn start_inner_packet(
        &mut self,
        format: &[u8],
        allocate: impl FnOnce(&mut Packet, &mut RepeatPacketComposer),
    ) {
        let small = self
            .packet
            .header_size()
            .is_none_or(|size| PACKET_BUFFER_SIZE.wrapping_sub(size) < 0xFF);
        if small {
            allocate(&mut self.packet, &mut self.composer);
        }
        self.composer.push_inner_packet(&mut self.packet, format);
    }
}

/// PDB: `SimplePacketSplitter`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SimplePacketSplitter {
    /// PDB: `SimplePacketSplitter::Command` (+8).
    pub command: i16,
}

impl SimplePacketSplitter {
    /// PDB: `SimplePacketSplitter::AddBuffer` (GameDaemon 0xdf700). It writes the command word at the end of the
    /// new frame and adds 2 to the frame size. The previous frame is not used.
    pub fn add_buffer(&self, new_header: Option<&mut [u8]>) -> bool {
        if self.command == 0 {
            tracing::error!("== CRASH == [simple-packet-splitter], add buffer; command is null");
            return false;
        }
        let Some(frame) = new_header else {
            tracing::error!("== CRASH == [simple-packet-splitter], add buffer; newHeader is null");
            return false;
        };
        let Some(size) = frame.first_chunk::<2>().map(|b| u16::from_le_bytes(*b)) else {
            return false;
        };
        let at = usize::from(size);
        // LIFT: a frame with no room for 2 more bytes gives `false`. The C++ writes past the frame.
        let Some(dst) = frame.get_mut(at..at + 2) else {
            return false;
        };
        dst.copy_from_slice(&self.command.to_le_bytes());
        frame[..2].copy_from_slice(&size.wrapping_add(2).to_le_bytes());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(size: u16) -> Packet {
        let mut p = Packet::default();
        p.push_frame(size);
        p
    }

    #[test]
    fn reserve_writes_free_size() {
        let mut p = packet(10);
        let mut data = VarData::default();
        assert!(p.reserve(Some(b'b'), Some(&mut data)));
        let size_pos = PacketPos { frame: 0, offset: 10 };
        assert_eq!(data.size, Some(size_pos));
        assert_eq!(data.buffer, Some(PacketPos { frame: 0, offset: 12 }));
        assert_eq!(p.short(size_pos), Some(4000 - 10 - 2));
        // The header size does not change.
        assert_eq!(p.header_size(), Some(10));
    }

    #[test]
    fn reserve_fails() {
        let mut data = VarData {
            size: Some(PacketPos::default()),
            buffer: Some(PacketPos::default()),
        };
        let mut full = packet(3998);
        assert!(!full.reserve(None, Some(&mut data)));
        assert_eq!(data, VarData::default());
        assert!(!full.reserve(Some(b'd'), Some(&mut data)));
        assert!(!Packet::default().reserve(None, Some(&mut data)));
        assert!(!packet(10).reserve(None, None));
    }

    #[test]
    fn decompose_v_moves_offset() {
        let mut p = packet(8);
        p.frames[0][2..8].copy_from_slice(&[1, 2, 3, 4, 5, 6]);
        let mut pdr = PacketDecomposer {
            len: 5,
            index: 1,
            offset: 2,
        };
        let r = p.decompose_v(Some(&mut pdr), -1, |body, count| {
            assert_eq!((body, count), (&[3u8, 4, 5, 6][..], 4));
            3
        });
        assert_eq!((r, pdr.index, pdr.offset), (3, 0, 5));
        let r = p.decompose_v(Some(&mut pdr), 2, |body, count| {
            assert_eq!((body, count), (&[6u8][..], 2));
            1
        });
        assert_eq!((r, pdr.index, pdr.offset), (1, 2, 6));
        // The offset is at the end: no call.
        assert_eq!(p.decompose_v(Some(&mut pdr), 1, |_, _| 9), 0);
        assert_eq!(p.decompose_v(None, 1, |_, _| 9), 0);
        assert_eq!(Packet::default().decompose_v(Some(&mut pdr), 1, |_, _| 9), 0);
    }

    #[test]
    fn inc_repeat_count() {
        let mut p = packet(10);
        let mut c = RepeatPacketComposer {
            top: 0,
            start: [4, 0, 0],
            counts: [Some(PacketPos { frame: 0, offset: 6 }), None, None],
            ..RepeatPacketComposer::default()
        };
        p.inc_repeat_count(&mut c);
        p.inc_repeat_count(&mut c);
        assert_eq!(
            (c.index, p.short(PacketPos { frame: 0, offset: 6 })),
            (5, Some(2))
        );
        c.sub_top = 1;
        p.inc_repeat_count(&mut c);
        assert_eq!((c.sub[1].index, c.index), (5, 5));
        assert_eq!(p.short(PacketPos { frame: 0, offset: 6 }), Some(3));
    }

    #[test]
    fn inner_packet_size_byte() {
        let mut f = FragmentPacket::default();
        let mut allocs = 0;
        f.start_inner_packet(b"dd", |p, _| {
            allocs += 1;
            p.push_frame(4);
        });
        assert_eq!((allocs, f.composer.sub_top), (1, 0));
        assert_eq!(f.packet.header_size(), Some(5));
        assert_eq!(f.composer.sub[0].format, b"dd");
        f.packet.add_size(8);
        f.composer.pop_inner_packet(&mut f.packet);
        assert_eq!(f.composer.sub_top, -1);
        assert_eq!(f.packet.byte(PacketPos { frame: 0, offset: 4 }), Some(9));
        // No open inner packet: crash line, no change.
        f.composer.pop_inner_packet(&mut f.packet);
        assert_eq!(f.composer.sub_top, -1);
    }

    #[test]
    fn inner_packet_limits() {
        let mut p = packet(3800);
        let mut c = RepeatPacketComposer::default();
        for _ in 0..4 {
            c.push_inner_packet(&mut p, b"c");
        }
        assert_eq!((c.sub_top, p.header_size()), (2, Some(3803)));
        // A null `CurHeader` is a crash line. Nothing changes.
        let mut e = RepeatPacketComposer::default();
        e.push_inner_packet(&mut Packet::default(), b"c");
        assert_eq!(e.sub_top, -1);
        let mut q = packet(10);
        let mut d = RepeatPacketComposer::default();
        d.push_inner_packet(&mut q, b"c");
        q.add_size(300);
        d.pop_inner_packet(&mut q);
        assert_eq!(d.sub_top, 0);
        // A frame with 255 free bytes or more needs no new frame.
        let mut f = FragmentPacket {
            packet: packet(4000 - 255),
            ..FragmentPacket::default()
        };
        let mut called = false;
        f.start_inner_packet(b"c", |_, _| called = true);
        assert_eq!((called, f.composer.sub_top), (false, 0));
    }

    #[test]
    fn simple_splitter_add_buffer() {
        let s = SimplePacketSplitter { command: 0x1234 };
        let mut frame = [6u8, 0, 0, 0, 0, 0, 0, 0, 0];
        assert!(s.add_buffer(Some(&mut frame)));
        assert_eq!(frame, [8, 0, 0, 0, 0, 0, 0x34, 0x12, 0]);
        assert!(!s.add_buffer(None));
        assert!(!SimplePacketSplitter::default().add_buffer(Some(&mut frame)));
        let mut full = [8u8, 0, 0, 0, 0, 0, 0, 0, 0];
        assert!(!s.add_buffer(Some(&mut full)));
    }
}
