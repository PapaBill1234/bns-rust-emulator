//! The CacheGate packets.
//!
//! LIFT: stand-in for `proto` until the step 3 merge. The lead replaces this
//! module with `pub(crate) use proto::...`. The types follow STYLE R1 and R7.
//! Source: bns-lift `src/Server/Packet/CacheGatePacketCommand.h` and the
//! format strings in `src/Server/Economy/CacheGate`.

use contract::wire::DecodeErrorKind;
use contract::{Command, Decode, DecodeError, Encode, EncodeError, Reader, Writer};

/// PDB: `CacheGatePacketCommand` (CacheGate PDB). Command ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheGatePacketCommand(pub u16);

#[allow(non_upper_case_globals)] // The PDB names are kept (STYLE R1).
impl CacheGatePacketCommand {
    /// PDB: `CacheGate_HelloCmd`.
    pub const CacheGate_HelloCmd: Self = Self(0x1);
    /// PDB: `CacheGate_HelloOkCmd`.
    pub const CacheGate_HelloOkCmd: Self = Self(0x2);
    /// PDB: `CacheGate_HelloFailCmd`.
    pub const CacheGate_HelloFailCmd: Self = Self(0x3);
    /// PDB: `CacheGate_RelayCmd`.
    pub const CacheGate_RelayCmd: Self = Self(0x4);
    /// PDB: `CacheGate_RelayFailCmd`.
    pub const CacheGate_RelayFailCmd: Self = Self(0x5);
    /// PDB: `CacheGate_RelayInvalidCmd`.
    pub const CacheGate_RelayInvalidCmd: Self = Self(0x6);
    /// PDB: `CacheGate_TheOtherSideListReqCmd`.
    pub const CacheGate_TheOtherSideListReqCmd: Self = Self(0x7);
    /// PDB: `CacheGate_TheOtherSideListAckCmd`.
    pub const CacheGate_TheOtherSideListAckCmd: Self = Self(0x8);
    /// PDB: `CacheGate_FragmentRelayCmd`.
    pub const CacheGate_FragmentRelayCmd: Self = Self(0x9);
    /// PDB: `CACHEGATE_CMD_MAX`.
    pub const CACHEGATE_CMD_MAX: Self = Self(0xA);
}

/// PDB: `CacheGateFailReason` (CacheGate PDB). A newtype, so that a relay of
/// an unknown value is possible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheGateFailReason(pub u16);

impl CacheGateFailReason {
    /// PDB: `CACHEGATE_NO_ERROR`.
    pub const CACHEGATE_NO_ERROR: Self = Self(0x0);
    /// PDB: `CACHEGATE_UNKNOWN_ERROR`.
    pub const CACHEGATE_UNKNOWN_ERROR: Self = Self(0x1);
    /// PDB: `CACHEGATE_SYSTEM_ERROR`.
    pub const CACHEGATE_SYSTEM_ERROR: Self = Self(0x2);
    /// PDB: `CACHEGATE_SERVICE_NOT_AVAILABLE`.
    pub const CACHEGATE_SERVICE_NOT_AVAILABLE: Self = Self(0x3);
    /// PDB: `CACHEGATE_HELLOFAIL_INVALID_PARAMETER`.
    pub const CACHEGATE_HELLOFAIL_INVALID_PARAMETER: Self = Self(0x4);
    /// PDB: `CACHEGATE_HELLOFAIL_INVALID_PACKET_VERSION`.
    pub const CACHEGATE_HELLOFAIL_INVALID_PACKET_VERSION: Self = Self(0x5);
    /// PDB: `CACHEGATE_HELLOFAIL_INVALID_WORLD_ID`.
    pub const CACHEGATE_HELLOFAIL_INVALID_WORLD_ID: Self = Self(0x6);
    /// PDB: `CACHEGATE_HELLOFAIL_DUPLICATE_SERVER_ID`.
    pub const CACHEGATE_HELLOFAIL_DUPLICATE_SERVER_ID: Self = Self(0x7);
    /// PDB: `CACHEGATE_RELAYFAIL_CAN_NOT_FIND_DESTINATION`.
    pub const CACHEGATE_RELAYFAIL_CAN_NOT_FIND_DESTINATION: Self = Self(0x8);
    /// PDB: `CACHEGATE_RELAYFAIL_INVALID_CONNECTION`.
    pub const CACHEGATE_RELAYFAIL_INVALID_CONNECTION: Self = Self(0x9);
    /// PDB: `CACHEGATE_RELAYINVALID_INCORRECT_TO_WID`.
    pub const CACHEGATE_RELAYINVALID_INCORRECT_TO_WID: Self = Self(0xA);
    /// PDB: `CACHEGATE_RELAYINVALID_INCORRECT_DATA_COMMAND`.
    pub const CACHEGATE_RELAYINVALID_INCORRECT_DATA_COMMAND: Self = Self(0xB);
    /// PDB: `CACHEGATE_GLOBAL_MAX`.
    pub const CACHEGATE_GLOBAL_MAX: Self = Self(0xC);
}

/// PDB: `OuterWorldDdataHeader` (CacheGate type 0x2B25, 22 bytes, pack 2).
/// C++ format: `"hhqhq"`. It is the body head of the relay packets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OuterWorldDdataHeader {
    /// PDB: `fromWid`. The world id of the sender.
    pub from_wid: u16,
    /// PDB: `toWid`. The world id of the target.
    pub to_wid: u16,
    /// PDB: `tid`. The transaction id.
    pub tid: u64,
    /// PDB: `hint`.
    pub hint: u16,
    /// PDB: `reserved`.
    pub reserved: u64,
}

impl OuterWorldDdataHeader {
    /// The size on the wire in bytes. PDB: `sizeof(OuterWorldDdataHeader)`.
    pub const SIZE: usize = 22;
}

impl Encode for OuterWorldDdataHeader {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u16(self.from_wid)?
            .u16(self.to_wid)?
            .u64(self.tid)?
            .u16(self.hint)?
            .u64(self.reserved)?;
        Ok(())
    }
}

impl<'a> Decode<'a> for OuterWorldDdataHeader {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self {
            from_wid: r.u16()?,
            to_wid: r.u16()?,
            tid: r.u64()?,
            hint: r.u16()?,
            reserved: r.u64()?,
        })
    }
}

/// PDB: `CacheGate_HelloCmd`. C++ format: `"hhhh"` (cmd, packetVersion,
/// economyPacketVersion, wid).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheGateHello {
    /// The CacheGate packet version. The C++ accepts only 4.
    pub packet_version: u16,
    /// The economy packet version. The C++ accepts only 10.
    pub economy_packet_version: u16,
    /// The world id of the sender.
    pub wid: u16,
}

impl Command for CacheGateHello {
    const CMD: u16 = CacheGatePacketCommand::CacheGate_HelloCmd.0;
    const NAME: &'static str = "CacheGate_HelloCmd";
}

impl Encode for CacheGateHello {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u16(self.packet_version)?
            .u16(self.economy_packet_version)?
            .u16(self.wid)?;
        Ok(())
    }
}

impl<'a> Decode<'a> for CacheGateHello {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self {
            packet_version: r.u16()?,
            economy_packet_version: r.u16()?,
            wid: r.u16()?,
        })
    }
}

/// PDB: `CacheGate_HelloOkCmd`. C++ format: `"h"` (cmd).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheGateHelloOk;

impl Command for CacheGateHelloOk {
    const CMD: u16 = CacheGatePacketCommand::CacheGate_HelloOkCmd.0;
    const NAME: &'static str = "CacheGate_HelloOkCmd";
}

impl Encode for CacheGateHelloOk {
    fn encode(&self, _w: &mut Writer<'_>) -> Result<(), EncodeError> {
        Ok(())
    }
}

impl<'a> Decode<'a> for CacheGateHelloOk {
    fn decode(_r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self)
    }
}

/// PDB: `CacheGate_HelloFailCmd`. C++ format: `"hE"` (cmd, reason).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheGateHelloFail {
    /// The fail reason.
    pub reason: CacheGateFailReason,
}

impl Command for CacheGateHelloFail {
    const CMD: u16 = CacheGatePacketCommand::CacheGate_HelloFailCmd.0;
    const NAME: &'static str = "CacheGate_HelloFailCmd";
}

impl Encode for CacheGateHelloFail {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u16(self.reason.0)?;
        Ok(())
    }
}

impl<'a> Decode<'a> for CacheGateHelloFail {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self {
            reason: CacheGateFailReason(r.u16()?),
        })
    }
}

/// PDB: `CacheGate_RelayCmd`. C++ format: `"hhhqhq"` (cmd, fromWid, toWid,
/// tid, hint, reserved), then the raw relay data to the end of the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheGateRelay<'a> {
    /// The relay header.
    pub header: OuterWorldDdataHeader,
    /// The relay data: all bytes after the header. A view.
    pub data: &'a [u8],
}

impl Command for CacheGateRelay<'_> {
    const CMD: u16 = CacheGatePacketCommand::CacheGate_RelayCmd.0;
    const NAME: &'static str = "CacheGate_RelayCmd";
}

impl Encode for CacheGateRelay<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        self.header.encode(w)?;
        w.put(self.data)?;
        Ok(())
    }
}

impl<'a> Decode<'a> for CacheGateRelay<'a> {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        let header = OuterWorldDdataHeader::decode(r)?;
        let data = r.take(r.remaining())?;
        Ok(Self { header, data })
    }
}

/// PDB: `CacheGate_RelayFailCmd`. C++ format: `"hhhqhqE"` (cmd, fromWid,
/// toWid, tid, hint, reserved, reason).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheGateRelayFail {
    /// The relay header. `from_wid` is the CacheGate wid.
    pub header: OuterWorldDdataHeader,
    /// The fail reason.
    pub reason: CacheGateFailReason,
}

impl Command for CacheGateRelayFail {
    const CMD: u16 = CacheGatePacketCommand::CacheGate_RelayFailCmd.0;
    const NAME: &'static str = "CacheGate_RelayFailCmd";
}

impl Encode for CacheGateRelayFail {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        self.header.encode(w)?;
        w.u16(self.reason.0)?;
        Ok(())
    }
}

impl<'a> Decode<'a> for CacheGateRelayFail {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self {
            header: OuterWorldDdataHeader::decode(r)?,
            reason: CacheGateFailReason(r.u16()?),
        })
    }
}

/// PDB: `CacheGate_FragmentRelayCmd`. C++ format: `"hi"` (cmd, size mark),
/// then the raw fragment data to the end of the frame.
///
/// The size mark is written by `FragmentPacketSplitter::AddBuffer` and
/// `Finalize` (LobbyGate 0x2280, 0x23a0):
///
/// | Fragment | Size mark |
/// | --- | --- |
/// | first | the total data size of all fragments (above 0) |
/// | middle | -1 |
/// | last (not the first) | 0 |
///
/// The data of the first fragment starts with an [`OuterWorldDdataHeader`]
/// (C++ format of the joined packet: `"hihhqhq"`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheGateFragmentRelay<'a> {
    /// The size mark.
    pub remain: i32,
    /// The fragment data. A view.
    pub data: &'a [u8],
}

impl Command for CacheGateFragmentRelay<'_> {
    const CMD: u16 = CacheGatePacketCommand::CacheGate_FragmentRelayCmd.0;
    const NAME: &'static str = "CacheGate_FragmentRelayCmd";
}

impl Encode for CacheGateFragmentRelay<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.i32(self.remain)?.put(self.data)?;
        Ok(())
    }
}

impl<'a> Decode<'a> for CacheGateFragmentRelay<'a> {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        let remain = r.i32()?;
        let data = r.take(r.remaining())?;
        Ok(Self { remain, data })
    }
}

impl CacheGateFragmentRelay<'_> {
    /// Reads the relay header at the start of the data of the first fragment.
    pub fn header(&self) -> Result<OuterWorldDdataHeader, DecodeError> {
        let mut r = Reader::new(self.data);
        OuterWorldDdataHeader::decode(&mut r).map_err(|e| DecodeError {
            kind: DecodeErrorKind::Truncated,
            at: e.at + 4,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::wire::MAX_BODY;

    fn body<P: Encode>(p: &P) -> Vec<u8> {
        let mut buf = Vec::new();
        p.encode(&mut Writer::new(&mut buf, MAX_BODY)).unwrap();
        buf
    }

    const HEADER: OuterWorldDdataHeader = OuterWorldDdataHeader {
        from_wid: 0x0102,
        to_wid: 0x0304,
        tid: 0x1112_1314_1516_1718,
        hint: 0x2122,
        reserved: 0x3132_3334_3536_3738,
    };
    const HEADER_BYTES: [u8; 22] = [
        0x02, 0x01, 0x04, 0x03, 0x18, 0x17, 0x16, 0x15, 0x14, 0x13, 0x12, 0x11, 0x22, 0x21, 0x38, 0x37, 0x36,
        0x35, 0x34, 0x33, 0x32, 0x31,
    ];

    #[test]
    fn cache_gate_hello_bytes() {
        let p = CacheGateHello {
            packet_version: 4,
            economy_packet_version: 10,
            wid: 0x1234,
        };
        let b = body(&p);
        assert_eq!(b, [4, 0, 10, 0, 0x34, 0x12]);
        assert_eq!(CacheGateHello::decode(&mut Reader::new(&b)).unwrap(), p);
        assert_eq!(CacheGateHello::CMD, 1);
    }

    #[test]
    fn cache_gate_hello_ok_and_fail_bytes() {
        assert!(body(&CacheGateHelloOk).is_empty());
        assert_eq!(CacheGateHelloOk::CMD, 2);
        let p = CacheGateHelloFail {
            reason: CacheGateFailReason::CACHEGATE_HELLOFAIL_DUPLICATE_SERVER_ID,
        };
        let b = body(&p);
        assert_eq!(b, [7, 0]);
        assert_eq!(CacheGateHelloFail::decode(&mut Reader::new(&b)).unwrap(), p);
        assert_eq!(CacheGateHelloFail::CMD, 3);
    }

    #[test]
    fn outer_world_ddata_header_bytes() {
        assert_eq!(body(&HEADER), HEADER_BYTES);
        assert_eq!(HEADER_BYTES.len(), OuterWorldDdataHeader::SIZE);
        assert_eq!(
            OuterWorldDdataHeader::decode(&mut Reader::new(&HEADER_BYTES)).unwrap(),
            HEADER
        );
    }

    #[test]
    fn cache_gate_relay_bytes() {
        let p = CacheGateRelay {
            header: HEADER,
            data: &[0xAA, 0xBB],
        };
        let b = body(&p);
        assert_eq!(&b[..22], &HEADER_BYTES);
        assert_eq!(&b[22..], &[0xAA, 0xBB]);
        assert_eq!(CacheGateRelay::decode(&mut Reader::new(&b)).unwrap(), p);
        assert!(CacheGateRelay::decode(&mut Reader::new(&b[..21])).is_err());
        assert_eq!(CacheGateRelay::CMD, 4);
    }

    #[test]
    fn cache_gate_relay_fail_bytes() {
        let p = CacheGateRelayFail {
            header: HEADER,
            reason: CacheGateFailReason::CACHEGATE_RELAYFAIL_CAN_NOT_FIND_DESTINATION,
        };
        let b = body(&p);
        assert_eq!(&b[..22], &HEADER_BYTES);
        assert_eq!(&b[22..], &[8, 0]);
        assert_eq!(CacheGateRelayFail::decode(&mut Reader::new(&b)).unwrap(), p);
        assert_eq!(CacheGateRelayFail::CMD, 5);
    }

    #[test]
    fn cache_gate_fragment_relay_bytes() {
        let mut data = HEADER_BYTES.to_vec();
        data.push(0xCC);
        let p = CacheGateFragmentRelay {
            remain: 23,
            data: &data,
        };
        let b = body(&p);
        assert_eq!(&b[..4], &[23, 0, 0, 0]);
        let back = CacheGateFragmentRelay::decode(&mut Reader::new(&b)).unwrap();
        assert_eq!(back, p);
        assert_eq!(back.header().unwrap(), HEADER);
        let short = CacheGateFragmentRelay {
            remain: -1,
            data: &[1, 2],
        };
        assert!(short.header().is_err());
        assert_eq!(CacheGateFragmentRelay::CMD, 9);
    }
}
