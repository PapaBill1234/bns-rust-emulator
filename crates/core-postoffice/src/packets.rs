//! Packets of PostOfficeDaemon.
//!
//! C++ source: `PostOfficePacketCommand.h`, `PostOfficeServicePacketCommand.h`,
//! the CacheGate and CacheEconomy command lists, and the format strings of
//! the handlers.
//!
//! | Family | Peer | Listener or link |
//! | --- | --- | --- |
//! | `PostOffice*` | agent | listener 2 |
//! | `PostOfficeService*` | world (GameDaemon) | listener 3 |
//! | `CacheGate*` | CacheGate | link 1 |
//! | `CacheEconomy*` | cache daemon, inside a CacheGate relay | link 1 |

use contract::{Command, Decode, DecodeError, Encode, EncodeError, Reader, WStr, Writer};
use economy::EconomyHeader;

/// PDB: `POSTOFFICE_PACKET_VERSION`.
pub const POSTOFFICE_PACKET_VERSION: i16 = 15;
/// PDB: `POSTOFFICE_SERVICE_PACKET_VERSION`.
pub const POSTOFFICE_SERVICE_PACKET_VERSION: i16 = 16;
/// PDB: `ECONOMY_COMMON_PACKET_VERSION`.
pub const ECONOMY_COMMON_PACKET_VERSION: i16 = 10;
/// PDB: `CACHEGATE_PACKET_VERSION`.
pub const CACHEGATE_PACKET_VERSION: i16 = 4;

/// PDB: enum `PostOfficeFailReason`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostOfficeFailReason(pub u16);

#[allow(missing_docs)] // The names are the PDB names.
impl PostOfficeFailReason {
    pub const POSTOFFICE_NO_ERROR: Self = Self(0);
    pub const POSTOFFICE_UNKNOWN_ERROR: Self = Self(1);
    pub const POSTOFFICE_SYSTEM_ERROR: Self = Self(2);
    pub const POSTOFFICE_DB_ERROR: Self = Self(3);
    pub const POSTOFFICE_HELLOFAIL_INVALID_CONNECTION_TYPE: Self = Self(4);
    pub const POSTOFFICE_HELLOFAIL_INVALID_PACKET_VERSION: Self = Self(5);
    pub const POSTOFFICE_REGISTERPOSTFAIL_INVALID_POST_DATA: Self = Self(6);
    pub const POSTOFFICE_REGISTERPOSTFAIL_INVALID_ITEM_DATA: Self = Self(7);
    pub const POSTOFFICE_REGISTERPOSTFAIL_INVALID_MONEY_ITEM_DATA: Self = Self(8);
    pub const POSTOFFICE_REGISTERPOSTFAIL_INVALID_DEFAULT_ITEM_DATA: Self = Self(9);
    pub const POSTOFFICE_REGISTERPOSTFAIL_INVALID_CUSTOM_ITEM_DATA: Self = Self(0xA);
    pub const POSTOFFICE_REGISTERPOSTFAIL_NO_SUCH_ITEM_TYPE: Self = Self(0xB);
    pub const POSTOFFICE_REGISTERPOSTFAIL_DUPLICATED_INVOICE_ID: Self = Self(0xC);
}

/// PDB: enum `PostOfficeServiceFailReason`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostOfficeServiceFailReason(pub u16);

#[allow(missing_docs)] // The names are the PDB names.
impl PostOfficeServiceFailReason {
    pub const POSTOFFICE_SERVICE_NO_ERROR: Self = Self(0);
    pub const POSTOFFICE_SERVICE_UNKNOWN_ERROR: Self = Self(1);
    pub const POSTOFFICE_SERVICE_SYSTEM_ERROR: Self = Self(2);
    pub const POSTOFFICE_SERVICE_DB_ERROR: Self = Self(3);
    pub const POSTOFFICE_SERVICE_SERVICE_NOT_AVAILABLE: Self = Self(4);
    pub const POSTOFFICE_SERVICE_HELLOFAIL_INVALID_PARAMETER: Self = Self(5);
    pub const POSTOFFICE_SERVICE_HELLOFAIL_POSTOFFICE_SERVICE_PACKET_VERSION_MISMATCH: Self = Self(6);
    pub const POSTOFFICE_SERVICE_HELLOFAIL_ECONOMY_COMMON_PACKET_VERSION_MISMATCH: Self = Self(7);
    pub const POSTOFFICE_SERVICE_HELLOFAIL_WORLD_CONFIG_MISMATCH: Self = Self(8);
    pub const POSTOFFICE_SERVICE_HELLOFAIL_DUPLICATED_CONNECTION: Self = Self(9);
    pub const POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_INVALID_PARAMETER: Self = Self(0xA);
    pub const POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_NO_SUCH_PC: Self = Self(0xB);
    pub const POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_SAME_WORLD: Self = Self(0xC);
    pub const POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_TIMEOUT: Self = Self(0xD);
    pub const POSTOFFICE_SERVICE_RETRIEVECHARACTERINFOFAILREASON_NO_SUCH_WORLD: Self = Self(0xE);
    pub const POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_INVALID_PARAMETER: Self = Self(0xF);
    pub const POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_NO_SUCH_PC: Self = Self(0x10);
    pub const POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_MAX_POST_LIMIT_EXCESS: Self = Self(0x11);
    pub const POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_SAME_WORLD: Self = Self(0x12);
    pub const POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_TIMEOUT: Self = Self(0x13);
    pub const POSTOFFICE_SERVICE_CHECKPOSTCAPACITYFAILREASON_NO_SUCH_WORLD: Self = Self(0x14);
    pub const POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_SAME_WORLD: Self = Self(0x15);
    pub const POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_TIMEOUT: Self = Self(0x16);
    pub const POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_POST_DATA: Self = Self(0x17);
    pub const POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_ITEM_DATA: Self = Self(0x18);
    pub const POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_MONEY_ITEM_DATA: Self = Self(0x19);
    pub const POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_DEFAULT_ITEM_DATA: Self = Self(0x1A);
    pub const POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_INVALID_CUSTOM_ITEM_DATA: Self = Self(0x1B);
    pub const POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_NO_SUCH_ITEM_TYPE: Self = Self(0x1C);
    pub const POSTOFFICE_SERVICE_REGISTERPOSTFAILREASON_DUPLICATED_INVOICE_ID: Self = Self(0x1D);
}

/// Command ids that have no packet type: fragment commands and commands with
/// no handler.
pub mod cmd {
    /// PDB: `PostOffice_RegisterPostReqCmd`. A fragment packet.
    pub const POSTOFFICE_REGISTER_POST_REQ: u16 = 4;
    /// PDB: `PostOfficeService_RegisterPostReqCmd`. A fragment packet.
    pub const POSTOFFICE_SERVICE_REGISTER_POST_REQ: u16 = 0xA;
    /// PDB: `CacheGate_HelloOkCmd`. No body.
    pub const CACHEGATE_HELLO_OK: u16 = 2;
    /// PDB: `CacheGate_RelayCmd`. Body: relay header, then one CacheEconomy packet.
    pub const CACHEGATE_RELAY: u16 = 4;
    /// PDB: `CacheGate_RelayFailCmd`. Format `"hhhqhqE"`.
    pub const CACHEGATE_RELAY_FAIL: u16 = 5;
    /// PDB: `CacheGate_RelayInvalidCmd`. Format `"hhhqhqhh"`.
    pub const CACHEGATE_RELAY_INVALID: u16 = 6;
    /// PDB: `CacheGate_TheOtherSideListReqCmd`. Not supported.
    pub const CACHEGATE_THE_OTHER_SIDE_LIST_REQ: u16 = 7;
    /// PDB: `CacheGate_TheOtherSideListAckCmd`. Not supported.
    pub const CACHEGATE_THE_OTHER_SIDE_LIST_ACK: u16 = 8;
    /// PDB: `CacheGate_FragmentRelayCmd`. A fragment packet with the relay body.
    pub const CACHEGATE_FRAGMENT_RELAY: u16 = 9;
    /// The first CacheEconomy command. The C++ handler table index is `cmd - 1024`.
    pub const CACHEECONOMY_FIRST: u16 = 1024;
    /// The count of entries in the C++ CacheEconomy handler table.
    pub const CACHEECONOMY_COUNT: u16 = 22;
    /// PDB: `CacheEconomy_DeliverPostCmd`. Sent as a fragment relay.
    pub const CACHEECONOMY_DELIVER_POST: u16 = 1043;
}

/// Makes a packet type with fixed-size fields.
///
/// Each field is `name: Type => method`; `method` is the `Reader` and
/// `Writer` method of the format letter. `economy` adds the `EconomyHeader`
/// (`"hhq"`) as the first field.
macro_rules! packet {
    ($(#[$meta:meta])* $name:ident = $cmd:expr, $pdb:literal { $($(#[$fm:meta])* $f:ident : $t:ty => $m:ident),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name { $($(#[$fm])* pub $f: $t),* }
        impl Command for $name {
            const CMD: u16 = $cmd;
            const NAME: &'static str = $pdb;
        }
        impl Encode for $name {
            #[allow(unused_variables)]
            fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
                $(w.$m(self.$f)?;)*
                Ok(())
            }
        }
        impl<'a> Decode<'a> for $name {
            #[allow(unused_variables)]
            fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
                Ok(Self { $($f: r.$m()?),* })
            }
        }
    };
    ($(#[$meta:meta])* economy $name:ident = $cmd:expr, $pdb:literal { $($(#[$fm:meta])* $f:ident : $t:ty => $m:ident),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name {
            /// The economy header: fromWid, toWid, relayTid.
            pub header: EconomyHeader,
            $($(#[$fm])* pub $f: $t),*
        }
        impl Command for $name {
            const CMD: u16 = $cmd;
            const NAME: &'static str = $pdb;
        }
        impl Encode for $name {
            fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
                self.header.encode(w)?;
                $(w.$m(self.$f)?;)*
                Ok(())
            }
        }
        impl<'a> Decode<'a> for $name {
            fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
                Ok(Self { header: EconomyHeader::decode(r)?, $($f: r.$m()?),* })
            }
        }
    };
}

// ---- PostOffice (agent) ----

packet! {
    /// PDB: `PostOffice_HelloReqCmd`. C++ format: `"hhhhhQ"`.
    PostOfficeHelloReq = 1, "PostOffice_HelloReqCmd" {
        /// The PostOffice packet version. Must be 15.
        postoffice_packet_version: i16 => i16,
        /// The agent packet version. The C++ does not test it.
        postoffice_agent_packet_version: i16 => i16,
        /// The economy common packet version. Must be 10.
        economy_common_packet_version: i16 => i16,
        /// The world id of the agent.
        agent_wid: u16 => u16,
        /// The connection type. Must be 0.
        connection_type: u8 => u8,
    }
}
packet! {
    /// PDB: `PostOffice_HelloOkCmd`. C++ format: `"h"`.
    PostOfficeHelloOk = 2, "PostOffice_HelloOkCmd" {}
}
packet! {
    /// PDB: `PostOffice_HelloFailCmd`. C++ format: `"hh"`.
    PostOfficeHelloFail = 3, "PostOffice_HelloFailCmd" {
        /// A `PostOfficeFailReason` value.
        fail_reason: u16 => u16,
    }
}
packet! {
    /// PDB: `PostOffice_RegisterPostOkCmd`. C++ format: `"hqq"`.
    PostOfficeRegisterPostOk = 5, "PostOffice_RegisterPostOkCmd" {
        /// The transaction id of the request.
        tid: u64 => u64,
        /// The id of the new post.
        post_id: i64 => i64,
    }
}
packet! {
    /// PDB: `PostOffice_RegisterPostFailCmd`. C++ format: `"hqqE"`.
    PostOfficeRegisterPostFail = 6, "PostOffice_RegisterPostFailCmd" {
        /// The transaction id of the request.
        tid: u64 => u64,
        /// The post id. 0 when the post was not made.
        post_id: i64 => i64,
        /// A `PostOfficeFailReason` value.
        fail_reason: u16 => u16,
    }
}

// ---- PostOfficeService (world) ----

packet! {
    /// PDB: `PostOfficeService_HelloReqCmd`. C++ format: `"hhhhih"`.
    PostOfficeServiceHelloReq = 1, "PostOfficeService_HelloReqCmd" {
        /// Must be 16.
        postoffice_service_packet_version: i16 => i16,
        /// Must be 10.
        economy_common_packet_version: i16 => i16,
        /// The world id.
        wid: u16 => u16,
        /// The IPv4 address as `inet_addr` gives it.
        ip_address: u32 => u32,
        /// The internal port of the world.
        port_no: u16 => u16,
    }
}
packet! {
    /// PDB: `PostOfficeService_HelloOkCmd`. C++ format: `"h"`.
    PostOfficeServiceHelloOk = 2, "PostOfficeService_HelloOkCmd" {}
}
packet! {
    /// PDB: `PostOfficeService_HelloFailCmd`. C++ format: `"hh"`.
    PostOfficeServiceHelloFail = 3, "PostOfficeService_HelloFailCmd" {
        /// A `PostOfficeServiceFailReason` value.
        fail_reason: u16 => u16,
    }
}

/// PDB: `PostOfficeService_RetrieveCharacterInfoReqCmd`. C++ format: `"hqhs"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostOfficeServiceRetrieveCharacterInfoReq<'a> {
    /// The transaction id of the world.
    pub game_tid: u64,
    /// The world of the character.
    pub target_wid: u16,
    /// The character name. At most 32 units.
    pub target_character_name: WStr<'a>,
}
impl Command for PostOfficeServiceRetrieveCharacterInfoReq<'_> {
    const CMD: u16 = 4;
    const NAME: &'static str = "PostOfficeService_RetrieveCharacterInfoReqCmd";
}
impl Encode for PostOfficeServiceRetrieveCharacterInfoReq<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        w.u64(self.game_tid)?
            .u16(self.target_wid)?
            .wstr(self.target_character_name)?;
        Ok(())
    }
}
impl<'a> Decode<'a> for PostOfficeServiceRetrieveCharacterInfoReq<'a> {
    fn decode(r: &mut Reader<'a>) -> Result<Self, DecodeError> {
        Ok(Self {
            game_tid: r.u64()?,
            target_wid: r.u16()?,
            target_character_name: r.wstr_max(crate::post_context::MAX_NAME_UNITS)?,
        })
    }
}

packet! {
    /// PDB: `PostOfficeService_RetrieveCharacterInfoOkCmd`. C++ format: `"hqq"`.
    PostOfficeServiceRetrieveCharacterInfoOk = 5, "PostOfficeService_RetrieveCharacterInfoOkCmd" {
        /// The transaction id of the world.
        game_tid: u64 => u64,
        /// The character id.
        result_pc_id: u64 => u64,
    }
}
packet! {
    /// PDB: `PostOfficeService_RetrieveCharacterInfoFailCmd`. C++ format: `"hqE"`.
    PostOfficeServiceRetrieveCharacterInfoFail = 6, "PostOfficeService_RetrieveCharacterInfoFailCmd" {
        /// The transaction id of the world.
        game_tid: u64 => u64,
        /// A `PostOfficeServiceFailReason` value.
        fail_reason: u16 => u16,
    }
}
packet! {
    /// PDB: `PostOfficeService_CheckPostCapacityReqCmd`. C++ format: `"hqhq"`.
    PostOfficeServiceCheckPostCapacityReq = 7, "PostOfficeService_CheckPostCapacityReqCmd" {
        /// The transaction id of the world.
        game_tid: u64 => u64,
        /// The world of the character.
        target_wid: u16 => u16,
        /// The character id.
        target_pc_id: u64 => u64,
    }
}
packet! {
    /// PDB: `PostOfficeService_CheckPostCapacityOkCmd`. C++ format: `"hq"`.
    PostOfficeServiceCheckPostCapacityOk = 8, "PostOfficeService_CheckPostCapacityOkCmd" {
        /// The transaction id of the world.
        game_tid: u64 => u64,
    }
}
packet! {
    /// PDB: `PostOfficeService_CheckPostCapacityFailCmd`. C++ format: `"hqE"`.
    PostOfficeServiceCheckPostCapacityFail = 9, "PostOfficeService_CheckPostCapacityFailCmd" {
        /// The transaction id of the world.
        game_tid: u64 => u64,
        /// A `PostOfficeServiceFailReason` value.
        fail_reason: u16 => u16,
    }
}
packet! {
    /// PDB: `PostOfficeService_RegisterPostOkCmd`. C++ format: `"hqq"`.
    PostOfficeServiceRegisterPostOk = 0xB, "PostOfficeService_RegisterPostOkCmd" {
        /// The transaction id of the request.
        tid: u64 => u64,
        /// The id of the new post.
        post_id: i64 => i64,
    }
}
packet! {
    /// PDB: `PostOfficeService_RegisterPostFailCmd`. C++ format: `"hqE"`.
    PostOfficeServiceRegisterPostFail = 0xC, "PostOfficeService_RegisterPostFailCmd" {
        /// The transaction id of the request.
        tid: u64 => u64,
        /// A `PostOfficeServiceFailReason` value.
        fail_reason: u16 => u16,
    }
}

// ---- CacheGate (link) ----

packet! {
    /// PDB: `CacheGate_HelloCmd`. C++ format: `"hhhh"`.
    CacheGateHello = 1, "CacheGate_HelloCmd" {
        /// The CacheGate packet version (4).
        cachegate_packet_version: i16 => i16,
        /// The economy common packet version (10).
        economy_common_packet_version: i16 => i16,
        /// The world id of this service.
        service_wid: u16 => u16,
    }
}
packet! {
    /// PDB: `CacheGate_HelloFailCmd`. C++ format: `"hE"`.
    CacheGateHelloFail = 3, "CacheGate_HelloFailCmd" {
        /// The fail reason of CacheGate.
        fail_reason: u16 => u16,
    }
}

// ---- CacheEconomy (inside a CacheGate relay) ----

packet! {
    /// PDB: `CacheEconomy_PingCmd`. C++ format: `"hhhqq"`.
    economy CacheEconomyPing = 1031, "CacheEconomy_PingCmd" {
        /// The ping sequence number.
        ping_seq: u64 => u64,
    }
}
packet! {
    /// PDB: `CacheEconomy_PingOkCmd`. C++ format: `"hhhqq"`.
    economy CacheEconomyPingOk = 1032, "CacheEconomy_PingOkCmd" {
        /// The ping sequence number.
        ping_seq: u64 => u64,
    }
}
packet! {
    /// PDB: `CacheEconomy_PingFailCmd`. C++ format: `"hhhqqE"`.
    economy CacheEconomyPingFail = 1033, "CacheEconomy_PingFailCmd" {
        /// The ping sequence number.
        ping_seq: u64 => u64,
        /// The fail reason of the cache daemon.
        fail_reason: u16 => u16,
    }
}

/// PDB: `CacheEconomy_RetrieveCharacterInfoCmd`. C++ format: `"hhhqqs"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheEconomyRetrieveCharacterInfo<'a> {
    /// The economy header.
    pub header: EconomyHeader,
    /// The transaction id of the world.
    pub game_tid: u64,
    /// The character name, UTF-16 units.
    pub target_character_name: &'a [u16],
}
impl Command for CacheEconomyRetrieveCharacterInfo<'_> {
    const CMD: u16 = 1037;
    const NAME: &'static str = "CacheEconomy_RetrieveCharacterInfoCmd";
}
impl Encode for CacheEconomyRetrieveCharacterInfo<'_> {
    fn encode(&self, w: &mut Writer<'_>) -> Result<(), EncodeError> {
        self.header.encode(w)?;
        w.u64(self.game_tid)?.wstr_units(self.target_character_name)?;
        Ok(())
    }
}

packet! {
    /// PDB: `CacheEconomy_RetrieveCharacterInfoOkCmd`. C++ format: `"hhhqqq"`.
    economy CacheEconomyRetrieveCharacterInfoOk = 1038, "CacheEconomy_RetrieveCharacterInfoOkCmd" {
        /// The transaction id of the world.
        game_tid: u64 => u64,
        /// The character id.
        result_pc_id: u64 => u64,
    }
}
packet! {
    /// PDB: `CacheEconomy_RetrieveCharacterInfoFailCmd`. C++ format: `"hhhqqE"`.
    economy CacheEconomyRetrieveCharacterInfoFail = 1039, "CacheEconomy_RetrieveCharacterInfoFailCmd" {
        /// The transaction id of the world.
        game_tid: u64 => u64,
        /// The fail reason of the cache daemon.
        fail_reason: u16 => u16,
    }
}
packet! {
    /// PDB: `CacheEconomy_CheckPostCapacityCmd`. C++ format: `"hhhqqq"`.
    economy CacheEconomyCheckPostCapacity = 1040, "CacheEconomy_CheckPostCapacityCmd" {
        /// The transaction id of the world.
        game_tid: u64 => u64,
        /// The character id.
        target_pc_id: u64 => u64,
    }
}
packet! {
    /// PDB: `CacheEconomy_CheckPostCapacityOkCmd`. C++ format: `"hhhqq"`.
    economy CacheEconomyCheckPostCapacityOk = 1041, "CacheEconomy_CheckPostCapacityOkCmd" {
        /// The transaction id of the world.
        game_tid: u64 => u64,
    }
}
packet! {
    /// PDB: `CacheEconomy_CheckPostCapacityFailCmd`. C++ format: `"hhhqqE"`.
    economy CacheEconomyCheckPostCapacityFail = 1042, "CacheEconomy_CheckPostCapacityFailCmd" {
        /// The transaction id of the world.
        game_tid: u64 => u64,
        /// The fail reason of the cache daemon.
        fail_reason: u16 => u16,
    }
}
packet! {
    /// PDB: `CacheEconomy_DeliverPostOkCmd`. C++ format: `"hhhq"`.
    economy CacheEconomyDeliverPostOk = 1044, "CacheEconomy_DeliverPostOkCmd" {}
}
packet! {
    /// PDB: `CacheEconomy_DeliverPostFailCmd`. C++ format: `"hhhqE"`.
    economy CacheEconomyDeliverPostFail = 1045, "CacheEconomy_DeliverPostFailCmd" {
        /// The fail reason of the cache daemon.
        fail_reason: u16 => u16,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round<'a, P: Encode + Decode<'a> + PartialEq + std::fmt::Debug>(
        p: &P,
        buf: &'a mut Vec<u8>,
        len: usize,
    ) {
        p.encode(&mut Writer::new(buf, 4096)).unwrap();
        assert_eq!(buf.len(), len);
        assert_eq!(&P::decode(&mut Reader::new(buf)).unwrap(), p);
    }

    #[test]
    fn packets_round_trip_with_format_sizes() {
        let h = EconomyHeader {
            from_wid: 1010,
            to_wid: 1020,
            relay_tid: 9,
        };
        round(
            &PostOfficeHelloReq {
                postoffice_packet_version: 15,
                postoffice_agent_packet_version: 1,
                economy_common_packet_version: 10,
                agent_wid: 1010,
                connection_type: 0,
            },
            &mut Vec::new(),
            9,
        );
        round(
            &PostOfficeRegisterPostFail {
                tid: 1,
                post_id: 2,
                fail_reason: 3,
            },
            &mut Vec::new(),
            18,
        );
        round(
            &PostOfficeServiceHelloReq {
                postoffice_service_packet_version: 16,
                economy_common_packet_version: 10,
                wid: 1,
                ip_address: 2,
                port_no: 3,
            },
            &mut Vec::new(),
            12,
        );
        round(
            &PostOfficeServiceCheckPostCapacityReq {
                game_tid: 1,
                target_wid: 2,
                target_pc_id: 3,
            },
            &mut Vec::new(),
            18,
        );
        round(
            &CacheEconomyPingFail {
                header: h,
                ping_seq: 4,
                fail_reason: 5,
            },
            &mut Vec::new(),
            22,
        );
        round(&CacheEconomyDeliverPostOk { header: h }, &mut Vec::new(), 12);
        round(
            &CacheGateHello {
                cachegate_packet_version: 4,
                economy_common_packet_version: 10,
                service_wid: 1,
            },
            &mut Vec::new(),
            6,
        );
    }
}
