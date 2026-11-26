//! LIFT: stand-in for the `FragmentPacket` classes of the proto / bloodlib
//! owner until the step 3 merge. Source: bns-lift
//! `src/Server/Packet/FragmentPacket.{h,cpp}`.
//!
//! Wire form of one fragment frame: `[u16 cmd][i32 size][payload]`. The size
//! field of the first frame is the total payload size of all frames. The
//! size field of each later frame is -1 (`FragmentPacketSplitter::AddBuffer`
//! 0x2280, `Finalize` 0x23a0).

use contract::wire::MAX_BODY;
use contract::{EncodeError, Writer};

/// ❓ The buffer size of one C++ packet. The lift gives 0xF9E as the largest
/// caller buffer (`PacketBuffer.cpp`). The value sets where a long packet
/// splits; the receiver joins the fragments, so the data is the same.
pub const FRAGMENT_BUFFER_SIZE: usize = 0xF9E;

/// PDB: `FragmentPacket` (send side). Collects the payload of the fragments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FragmentPacket {
    cmd: u16,
    fragments: Vec<Vec<u8>>,
}

impl FragmentPacket {
    /// PDB: `FragmentPacket::FragmentPacket` (0x2420) and the first
    /// `Packet::Allocate`.
    #[must_use]
    pub fn new(cmd: u16) -> Self {
        Self {
            cmd,
            fragments: vec![Vec::new()],
        }
    }

    /// PDB: `Packet::Allocate`. Starts the next fragment.
    pub fn allocate(&mut self) {
        self.fragments.push(Vec::new());
    }

    /// PDB: `FragmentPacket::FreeSize` (0x38a0).
    #[must_use]
    pub fn free_size(&self) -> usize {
        let used = self.fragments.last().map_or(0, Vec::len);
        FRAGMENT_BUFFER_SIZE.saturating_sub(used + 6)
    }

    /// PDB: `FragmentPacket::Compose` (0x38c0). Writes fields to the current
    /// fragment. When the fields do not fit, the call starts a new fragment
    /// and writes them there.
    ///
    /// # Errors
    /// The fields do not fit in an empty fragment.
    pub fn compose(
        &mut self,
        f: impl Fn(&mut Writer<'_>) -> Result<(), EncodeError>,
    ) -> Result<(), EncodeError> {
        let limit = FRAGMENT_BUFFER_SIZE.min(MAX_BODY) - 6;
        let Some(last) = self.fragments.last_mut() else {
            return Ok(());
        };
        let mark = last.len();
        // The writer limit counts from the current end of the buffer.
        if f(&mut Writer::new(last, limit.saturating_sub(mark))).is_ok() {
            return Ok(());
        }
        last.truncate(mark);
        let mut next = Vec::new();
        f(&mut Writer::new(&mut next, limit))?;
        self.fragments.push(next);
        Ok(())
    }

    /// PDB: `FragmentPacketSplitter::Finalize` (0x23a0). Gives the frame
    /// bodies (without the command id), in send order.
    pub fn bodies(&self) -> impl Iterator<Item = Vec<u8>> + '_ {
        let total: usize = self.fragments.iter().map(Vec::len).sum();
        let total = i32::try_from(total).unwrap_or(i32::MAX);
        self.fragments.iter().enumerate().map(move |(index, payload)| {
            let size: i32 = if index == 0 { total } else { -1 };
            let mut body = Vec::with_capacity(payload.len() + 4);
            body.extend_from_slice(&size.to_le_bytes());
            body.extend_from_slice(payload);
            body
        })
    }

    /// The command id of the fragments.
    #[must_use]
    pub const fn cmd(&self) -> u16 {
        self.cmd
    }
}

/// PDB: `FragmentPacketConcatenater` (receive side, in the
/// `ThreadFreePacketPump` of the `economy` crate). Joins the fragments of
/// one command of one session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FragmentPacketConcatenater {
    cmd: u16,
    total: usize,
    buffer: Vec<u8>,
}

/// The result of [`FragmentPacketConcatenater::concatenate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Concatenated {
    /// More fragments must come.
    Partial,
    /// The packet is complete. Read it with [`FragmentPacketConcatenater::take`].
    Complete,
    /// The fragment does not fit the stream. The buffer is empty again.
    Invalid,
}

impl FragmentPacketConcatenater {
    /// LIFT: no PDB name. The largest total size the core accepts. A peer
    /// cannot make the core allocate more.
    pub const MAX_TOTAL: usize = 4 * FRAGMENT_BUFFER_SIZE;

    /// Adds one frame body (`[i32 size][payload]`).
    pub fn concatenate(&mut self, cmd: u16, body: &[u8]) -> Concatenated {
        let Some((size, payload)) = body.split_first_chunk::<4>() else {
            self.clear();
            return Concatenated::Invalid;
        };
        let size = i32::from_le_bytes(*size);
        if size >= 0 {
            // The first frame.
            let total = usize::try_from(size).unwrap_or(usize::MAX);
            if total > Self::MAX_TOTAL {
                self.clear();
                return Concatenated::Invalid;
            }
            self.cmd = cmd;
            self.total = total;
            self.buffer.clear();
        } else if self.cmd != cmd || self.cmd == 0 {
            self.clear();
            return Concatenated::Invalid;
        }
        if self.buffer.len() + payload.len() > self.total {
            self.clear();
            return Concatenated::Invalid;
        }
        self.buffer.extend_from_slice(payload);
        if self.buffer.len() == self.total {
            Concatenated::Complete
        } else {
            Concatenated::Partial
        }
    }

    /// Takes the complete payload and empties the buffer.
    pub fn take(&mut self) -> Vec<u8> {
        self.cmd = 0;
        self.total = 0;
        core::mem::take(&mut self.buffer)
    }

    fn clear(&mut self) {
        self.cmd = 0;
        self.total = 0;
        self.buffer.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_and_concatenate_round_trip() {
        let mut packet = FragmentPacket::new(3076);
        packet.compose(|w| w.i64(7).map(|_| ())).unwrap();
        packet.allocate();
        packet.compose(|w| w.i32(9).map(|_| ())).unwrap();
        let bodies: Vec<_> = packet.bodies().collect();
        assert_eq!(bodies.len(), 2);
        assert_eq!(&bodies[0][..4], &12i32.to_le_bytes());
        assert_eq!(&bodies[1][..4], &(-1i32).to_le_bytes());

        let mut cat = FragmentPacketConcatenater::default();
        assert_eq!(cat.concatenate(3076, &bodies[0]), Concatenated::Partial);
        assert_eq!(cat.concatenate(3076, &bodies[1]), Concatenated::Complete);
        let data = cat.take();
        assert_eq!(data.len(), 12);
        assert_eq!(&data[..8], &7i64.to_le_bytes());
    }

    #[test]
    fn concatenate_rejects_bad_streams() {
        let mut cat = FragmentPacketConcatenater::default();
        assert_eq!(cat.concatenate(5, &[1, 2]), Concatenated::Invalid);
        // A later frame with no first frame.
        assert_eq!(cat.concatenate(5, &(-1i32).to_le_bytes()), Concatenated::Invalid);
        // More data than the total.
        let mut first = 2i32.to_le_bytes().to_vec();
        first.extend_from_slice(&[1, 2, 3]);
        assert_eq!(cat.concatenate(5, &first), Concatenated::Invalid);
        // A total above the limit.
        assert_eq!(cat.concatenate(5, &i32::MAX.to_le_bytes()), Concatenated::Invalid);
        // A later frame of an other command.
        let mut first = 8i32.to_le_bytes().to_vec();
        first.extend_from_slice(&[1, 2, 3]);
        assert_eq!(cat.concatenate(5, &first), Concatenated::Partial);
        assert_eq!(cat.concatenate(6, &(-1i32).to_le_bytes()), Concatenated::Invalid);
    }

    #[test]
    fn compose_moves_fields_to_a_new_fragment() {
        let mut packet = FragmentPacket::new(1);
        let big = "x".repeat(1500);
        packet.compose(|w| w.wstr_from_str(&big).map(|_| ())).unwrap();
        packet.compose(|w| w.wstr_from_str(&big).map(|_| ())).unwrap();
        assert_eq!(packet.bodies().count(), 2);
        assert!(
            packet
                .compose(|w| w.wstr_from_str(&"y".repeat(3000)).map(|_| ()))
                .is_err()
        );
    }
}
