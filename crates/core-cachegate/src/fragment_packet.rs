//! `FragmentPacket.cpp`: the CacheGate parts of the fragment relay.
//!
//! The buffer that keeps the fragments of one relay is
//! `proto::fragment::SendFragmentPacketConcatenater`. The frame list form is
//! `proto::fragment::frame_list`.

use contract::{Command, Decode, DecodeError, Reader};
use proto::cache_gate::{CacheGateFragmentRelay, OuterWorldDdataHeader};
use proto::fragment::SendFragmentPacketConcatenater;

/// Reads the relay header of the joined packet. C++ format: `"hihhqhq"`
/// at offset 6 of the first fragment (`PacketDecomposer`, 0x5880).
pub(crate) fn header(
    concatenater: &SendFragmentPacketConcatenater,
) -> Result<OuterWorldDdataHeader, DecodeError> {
    let first = concatenater.first().unwrap_or(&[]);
    let mut r = Reader::new(first.get(2..).unwrap_or(&[]));
    let fragment = CacheGateFragmentRelay::decode(&mut r)?;
    OuterWorldDdataHeader::decode(&mut Reader::new(fragment.data.0))
}

/// LIFT: no PDB name. Makes a one-frame buffer in `proto::fragment::frame_list` form.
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
    fn header_reads_the_first_fragment() {
        let mut c = SendFragmentPacketConcatenater::new();
        assert!(header(&c).is_err());
        let mut body = 30i32.to_le_bytes().to_vec();
        body.extend_from_slice(&[7, 0, 8, 0]);
        body.extend_from_slice(&[0; 18]);
        c.concatenate(9, &body);
        let h = header(&c).unwrap();
        assert_eq!((h.from_wid, h.to_wid), (7, 8));
    }

    #[test]
    fn one_frame_gives_the_frame_list_form() {
        assert_eq!(&*one_frame(4, &[9]).unwrap(), &[3, 0, 4, 0, 9]);
    }
}
