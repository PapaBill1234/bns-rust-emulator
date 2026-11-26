//! `FragmentPacket.cpp`: the buffer that joins the fragments of one relay.
//!
//! The compose side and the receive side are in `proto::fragment`. That
//! module does not have `SendFragmentPacketConcatenater`: the class keeps the
//! fragments as they came, so a relay sends them again with no new split.

use contract::wire::MAX_BODY;
use contract::{Command, Decode, DecodeError, Reader};
use proto::cache_gate::{CacheGateFragmentRelay, OuterWorldDdataHeader};

/// PDB: `SendFragmentPacketConcatenater` (CacheGate PDB,
/// `BloodLib/include/PacketUtil.h`; used at `CacheGateSessionHandler.cpp`,
/// `HandleCacheGateFragmentRelay` 0x5880).
///
// LIFT: move to proto::fragment. The class is in the shared packet library
// of the C++ (CacheGate 0x6f10, 0x7300), but `proto::fragment` does not have it.
///
/// PDB: `_packet` (`PacketConcatenateBuffer`) is a chain of packet buffers.
/// Here it is one byte buffer. Each fragment is stored as
/// `[u16 frame size][u16 cmd][body]`, so the relay sends each fragment again
/// as it came. `clear` keeps the capacity: after the first relay, a session
/// does not allocate for fragments.
#[derive(Debug, Default)]
pub(crate) struct SendFragmentPacketConcatenater {
    packet: Vec<u8>,
}

impl SendFragmentPacketConcatenater {
    /// PDB: `SendFragmentPacketConcatenater::Clear` (CacheGate 0x6f10).
    pub(crate) fn clear(&mut self) {
        self.packet.clear();
    }

    /// True when no fragment is stored (`_packet.CurHeader == nullptr`).
    pub(crate) fn is_empty(&self) -> bool {
        self.packet.is_empty()
    }

    /// The stored bytes of all fragments.
    pub(crate) fn len(&self) -> usize {
        self.packet.len()
    }

    /// PDB: `PacketConcatenateBuffer::Concatenate` (CacheGate 0x7300).
    /// Returns `false` when the body is too large for a frame.
    pub(crate) fn concatenate(&mut self, cmd: u16, body: &[u8]) -> bool {
        if body.len() > MAX_BODY {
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

    /// The stored fragments in [`frames`] form.
    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.packet
    }

    /// Reads the relay header of the joined packet. C++ format: `"hihhqhq"`
    /// at offset 6 of the first fragment (`PacketDecomposer`, 0x5880).
    pub(crate) fn header(&self) -> Result<OuterWorldDdataHeader, DecodeError> {
        let first = frames(&self.packet).next().unwrap_or(&[]);
        let mut r = Reader::new(first.get(2..).unwrap_or(&[]));
        let fragment = CacheGateFragmentRelay::decode(&mut r)?;
        OuterWorldDdataHeader::decode(&mut Reader::new(fragment.data.0))
    }
}

/// LIFT: no PDB name. Walks a buffer of `[u16 frame size][frame]` records.
/// A frame is `[u16 cmd][body]`. A damaged record ends the walk.
pub(crate) fn frames(mut bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    core::iter::from_fn(move || {
        let (size, rest) = bytes.split_first_chunk::<2>()?;
        let size = usize::from(u16::from_le_bytes(*size));
        let (frame, rest) = rest.split_at_checked(size)?;
        bytes = rest;
        Some(frame)
    })
}

/// LIFT: no PDB name. Makes a one-frame buffer in [`frames`] form.
pub(crate) fn one_frame(cmd: u16, body: &[u8]) -> Option<Box<[u8]>> {
    let size = u16::try_from(body.len() + 2).ok()?;
    let mut buf = Vec::with_capacity(body.len() + 4);
    buf.extend_from_slice(&size.to_le_bytes());
    buf.extend_from_slice(&cmd.to_le_bytes());
    buf.extend_from_slice(body);
    Some(buf.into_boxed_slice())
}

/// The command id of the stored fragments.
pub(crate) const FRAGMENT_CMD: u16 = CacheGateFragmentRelay::CMD;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concatenate_keeps_each_fragment() {
        let mut c = SendFragmentPacketConcatenater::default();
        assert!(c.is_empty());
        assert!(c.concatenate(9, &[1, 2, 3]));
        assert!(c.concatenate(9, &[]));
        assert_eq!(c.len(), 4 + 3 + 4);
        let all: Vec<&[u8]> = frames(c.as_bytes()).collect();
        assert_eq!(all, vec![&[9u8, 0, 1, 2, 3][..], &[9u8, 0][..]]);
        c.clear();
        assert!(c.is_empty());
    }

    #[test]
    fn concatenate_refuses_a_body_above_the_frame_limit() {
        let mut c = SendFragmentPacketConcatenater::default();
        assert!(!c.concatenate(9, &vec![0; MAX_BODY + 1]));
        assert!(c.is_empty());
    }

    #[test]
    fn header_reads_the_first_fragment() {
        let mut c = SendFragmentPacketConcatenater::default();
        assert!(c.header().is_err());
        let mut body = 30i32.to_le_bytes().to_vec();
        body.extend_from_slice(&[7, 0, 8, 0]);
        body.extend_from_slice(&[0; 18]);
        c.concatenate(9, &body);
        let h = c.header().unwrap();
        assert_eq!((h.from_wid, h.to_wid), (7, 8));
    }

    #[test]
    fn frames_stops_at_a_damaged_record() {
        assert_eq!(frames(&[5, 0, 1]).count(), 0);
        assert_eq!(frames(&[1]).count(), 0);
        assert_eq!(&*one_frame(4, &[9]).unwrap(), &[3, 0, 4, 0, 9]);
    }
}
