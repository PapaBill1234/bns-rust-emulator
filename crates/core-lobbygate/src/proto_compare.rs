//! Byte-compare tests: the old packet types of this core against `proto`.
//!
//! Each test encodes the same values with the two types and compares the
//! bytes. It decodes in the two directions. The file goes away after the swap.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // Test code may stop on a wrong value.
#![allow(elided_lifetimes_in_paths)] // The compare macros name types with and without a lifetime.

use std::sync::Arc;

use contract::wire::MAX_BODY;
use contract::{Command, Decode, Encode, Reader, WStr, Writer};
use proto::lobby_gate as lg;
use proto::lobby_lobby_gate as llg;
use proto::{FragmentAdd, FragmentPacket, FragmentPacketConcatenater as NewConcatenater};

use crate::error::HandlerError;
use crate::fragment_packet::{Added, FragmentPacketConcatenater as OldConcatenater, frames as old_frames};
use crate::frame_list::{frames, push_fragment_packet};
use crate::packets as old;
use crate::relay;
use crate::world_list_manager::repeat_count;

fn enc<P: Encode>(p: &P) -> Vec<u8> {
    let mut v = Vec::new();
    p.encode(&mut Writer::new(&mut v, MAX_BODY)).unwrap();
    v
}

/// Compares one plain packet type: command id, name, bytes, decode old to new and new to old.
macro_rules! same {
    ($m:ident :: $name:ident { $($of:ident : $ov:expr),* $(,)? } = { $($nf:ident : $nv:expr),* $(,)? }) => {{
        let o = old::$name { $($of: $ov),* };
        let n = $m::$name { $($nf: $nv),* };
        assert_eq!(<old::$name as Command>::CMD, <$m::$name as Command>::CMD);
        assert_eq!(<old::$name as Command>::NAME, <$m::$name as Command>::NAME);
        let (ob, nb) = (enc(&o), enc(&n));
        assert_eq!(ob, nb, "{}", <old::$name as Command>::NAME);
        assert_eq!(<old::$name as Decode<'_>>::decode(&mut Reader::new(&nb)).unwrap(), o);
        assert_eq!(<$m::$name as Decode<'_>>::decode(&mut Reader::new(&ob)).unwrap(), n);
    }};
    ($m:ident :: $name:ident { $($f:ident : $v:expr),* $(,)? }) => {
        same!($m::$name { $($f: $v),* } = { $($f: $v),* })
    };
}

/// Compares the command id and the name of a fragment packet.
macro_rules! same_cmd {
    ($m:ident :: $($name:ident),* $(,)?) => {$(
        assert_eq!(<old::$name as Command>::CMD, <$m::$name as Command>::CMD);
        assert_eq!(<old::$name as Command>::NAME, <$m::$name as Command>::NAME);
    )*};
}

const K: i64 = 0x0123_4567_89AB_CDEF;
const KU: u64 = 0x0123_4567_89AB_CDEF;
const NEG: i64 = -2;
const NEGU: u64 = u64::MAX - 1;
const T: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
const A: [u8; 16] = [0xA5; 16];

#[test]
fn lobby_gate_plain_packets_are_the_same() {
    let data = [7u8; 300];
    let units: Vec<u8> = "announce \u{AC00}"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let text = WStr::from_bytes(&units).unwrap();
    same!(lg::LobbyGateHelloReq {
        packet_version: 58,
        handshake_data: &data[..]
    });
    same!(lg::LobbyGateHelloOk {
        handshake_data: &data[..]
    });
    same!(lg::LobbyGateLoginWithNPTokenReq {
        np_game_token: T,
        portal_account_id: A
    });
    same!(lg::LobbyGateLoginWithNPTokenFail { reason: old::LobbyGateFailReason(0xD) }
        = { reason: lg::LobbyGateFailReason(0xD) });
    same!(lg::LobbyGateLoginWithLobbyTokenReq { cli_key: K, lobby_token: 9 } = { cli_key: KU, lobby_token: 9 });
    same!(lg::LobbyGateLoginWithLobbyTokenReq { cli_key: NEG, lobby_token: 9 } = { cli_key: NEGU, lobby_token: 9 });
    same!(lg::LobbyGateLoginWithLobbyTokenFail { reason: old::LobbyGateFailReason(0x10) }
        = { reason: lg::LobbyGateFailReason(0x10) });
    same!(lg::LobbyGatePingReq {});
    same!(lg::LobbyGateKickNotify { reason: 3 });
    same!(lg::LobbyGateAnnounceNotify { message: text });
    same!(lg::LobbyGateGetEnterWorldTokenOk {
        lobby_token: 0xFEDC_BA98_7654_3210
    });
    same!(lg::LobbyGateGetWaitInfoFail { reason: old::LobbyGateFailReason(7) }
        = { reason: lg::LobbyGateFailReason(7) });
    same!(lg::LobbyGateGetWorldInfoListReq {});
    same!(lg::LobbyGateGetPcCafeMileageFeverTimeScheduleListReq {});
    same!(lg::LobbyGateGetPcCafeMileageFeverTimeScheduleListFail { reason: old::LobbyGateFailReason(7) }
        = { reason: lg::LobbyGateFailReason(7) });
    same!(lg::LobbyGateContentsRuleListReq {});
    same!(lg::LobbyGateContentsRuleListFail { reason: old::LobbyGateFailReason(0xEA) }
        = { reason: lg::LobbyGateFailReason(0xEA) });
    same!(lg::LobbyGateContentsRuleReloadNotify { reload_count: -5 } = { config_reload_count: -5 });
    same_cmd!(
        lg::LobbyGateLoginWithNPTokenOk,
        LobbyGateLoginWithLobbyTokenOk,
        LobbyGateGetWorldInfoListOk,
        LobbyGateGetCharacterInfoListOk,
        LobbyGateListGoodsOk,
        LobbyGateTakeGoodsOk,
        LobbyGateListLobbyServiceItemInfoOk,
        LobbyGateGetServiceEntryListOk,
        LobbyGateGetPcCafeMileageFeverTimeScheduleListOk,
        LobbyGateContentsRuleListOk
    );
}

#[test]
fn lobby_gate_fail_reasons_are_the_same() {
    use lg::LobbyGateFailReason as N;
    use old::LobbyGateFailReason as O;
    let pairs = [
        (O::LOBBYGATE_NO_ERROR, N::LOBBYGATE_NO_ERROR),
        (O::LOBBYGATE_UNKNOWN_ERROR, N::LOBBYGATE_UNKNOWN_ERROR),
        (O::LOBBYGATE_SYSTEM_ERROR, N::LOBBYGATE_SYSTEM_ERROR),
        (O::LOBBYGATE_DB_ERROR, N::LOBBYGATE_DB_ERROR),
        (O::LOBBYGATE_NO_SUCH_SESSION, N::LOBBYGATE_NO_SUCH_SESSION),
        (
            O::LOBBYGATE_INVALID_SESSION_STATE,
            N::LOBBYGATE_INVALID_SESSION_STATE,
        ),
        (O::LOBBYGATE_INVALID_PARAMETER, N::LOBBYGATE_INVALID_PARAMETER),
        (
            O::LOBBYGATE_SERVICE_NOT_AVAILABLE,
            N::LOBBYGATE_SERVICE_NOT_AVAILABLE,
        ),
        (O::LOBBYGATE_NOT_AUTHORIZED, N::LOBBYGATE_NOT_AUTHORIZED),
        (O::LOBBYGATE_IN_SERVICE_ENTRY, N::LOBBYGATE_IN_SERVICE_ENTRY),
        (
            O::LOBBYGATE_LOGINWITHNPTOKENFAILREASON_ACCESS_DENIED,
            N::LOBBYGATE_LOGINWITHNPTOKENFAILREASON_ACCESS_DENIED,
        ),
        (
            O::LOBBYGATE_LOGINWITHNPTOKENFAILREASON_DUPLICATED_USER,
            N::LOBBYGATE_LOGINWITHNPTOKENFAILREASON_DUPLICATED_USER,
        ),
        (
            O::LOBBYGATE_LOGINWITHNPTOKENFAILREASON_NO_SUCH_ACCOUNT,
            N::LOBBYGATE_LOGINWITHNPTOKENFAILREASON_NO_SUCH_ACCOUNT,
        ),
        (
            O::LOBBYGATE_LOGINWITHNPTOKENFAILREASON_GAME_TIME_SCHEDULE,
            N::LOBBYGATE_LOGINWITHNPTOKENFAILREASON_GAME_TIME_SCHEDULE,
        ),
        (
            O::LOBBYGATE_LOGINWITHLOBBYTOKENFAILREASON_TOKEN_EXPIRED,
            N::LOBBYGATE_LOGINWITHLOBBYTOKENFAILREASON_TOKEN_EXPIRED,
        ),
        (
            O::LOBBYGATE_LOGINWITHLOBBYTOKENFAILREASON_TOKEN_VERIFICATION_FAIL,
            N::LOBBYGATE_LOGINWITHLOBBYTOKENFAILREASON_TOKEN_VERIFICATION_FAIL,
        ),
        (
            O::LOBBYGATE_LOGINWITHLOBBYTOKENFAILREASON_IP_ADDRESS_MISMATCH,
            N::LOBBYGATE_LOGINWITHLOBBYTOKENFAILREASON_IP_ADDRESS_MISMATCH,
        ),
        (
            O::LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED,
            N::LOBBYGATE_CONTENTSRULELISTFAILREASON_RATE_LIMITED,
        ),
    ];
    for (o, n) in pairs {
        assert_eq!(o.0, n.0);
    }
    use llg::LobbyLobbyGateFailReason as N2;
    use old::LobbyLobbyGateFailReason as O2;
    let pairs = [
        (O2::LOBBYLOBBYGATE_SYSTEM_ERROR, N2::LOBBYLOBBYGATE_SYSTEM_ERROR),
        (
            O2::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
            N2::LOBBYLOBBYGATE_SERVICE_NOT_AVAILABLE,
        ),
        (
            O2::LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_ACCESS_DENIED,
            N2::LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_ACCESS_DENIED,
        ),
        (
            O2::LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_DUPLICATED_USER,
            N2::LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_DUPLICATED_USER,
        ),
        (
            O2::LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_NO_SUCH_ACCOUNT,
            N2::LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_NO_SUCH_ACCOUNT,
        ),
        (
            O2::LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_GAME_TIME_SCHEDULE,
            N2::LOBBYLOBBYGATE_STARTSESSIONWITHNPTOKENFAILREASON_GAME_TIME_SCHEDULE,
        ),
        (
            O2::LOBBYLOBBYGATE_INITSESSIONWITHLOBBYTOKENFAILREASON_TOKEN_EXPIRED,
            N2::LOBBYLOBBYGATE_INITSESSIONWITHLOBBYTOKENFAILREASON_TOKEN_EXPIRED,
        ),
        (
            O2::LOBBYLOBBYGATE_INITSESSIONWITHLOBBYTOKENFAILREASON_TOKEN_VERIFICATION_FAIL,
            N2::LOBBYLOBBYGATE_INITSESSIONWITHLOBBYTOKENFAILREASON_TOKEN_VERIFICATION_FAIL,
        ),
        (
            O2::LOBBYLOBBYGATE_INITSESSIONWITHLOBBYTOKENFAILREASON_IP_ADDRESS_MISMATCH,
            N2::LOBBYLOBBYGATE_INITSESSIONWITHLOBBYTOKENFAILREASON_IP_ADDRESS_MISMATCH,
        ),
    ];
    for (o, n) in pairs {
        assert_eq!(o.0, n.0);
    }
}

#[test]
fn lobby_lobby_gate_plain_packets_are_the_same() {
    let units: Vec<u8> = "notice".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let text = WStr::from_bytes(&units).unwrap();
    let (of, nf) = (
        old::LobbyLobbyGateFailReason(0x14),
        llg::LobbyLobbyGateFailReason(0x14),
    );
    same!(llg::LobbyLobbyGateHelloReq {
        predefined_world_id: 1101,
        packet_version: 58,
        internal_port: 10200
    });
    same!(llg::LobbyLobbyGateHelloFail { reason: of } = { reason: nf });
    same!(llg::LobbyLobbyGateAnnounceNotify { message: text });
    // The C++ value is `static_cast<unsigned int>(session->_connection->_ip)` with format `i`
    // (LobbyGate/LobbyGatePacketHandler.cpp, lines 251 and 294). The bytes are the same.
    same!(llg::LobbyLobbyGateInitSessionWithNPTokenReq
        { gate_key: K, np_token: T, portal_account_id: A, ip_address: 0xFE00_007F }
        = { gate_key: KU, np_token: T, portal_account_id: A, ip_address: 0xFE00_007F_u32.cast_signed() });
    same!(llg::LobbyLobbyGateInitSessionWithNPTokenOk
        { gate_key: K, cli_key: NEG, np_game_token: T, portal_account_id: A }
        = { gate_key: KU, cli_key: NEGU, np_token: T, portal_account_id: A });
    same!(llg::LobbyLobbyGateInitSessionWithNPTokenFail { gate_key: K, fail_reason: of }
        = { gate_key: KU, reason: nf });
    same!(llg::LobbyLobbyGateStartSessionWithNPTokenReq { cli_key: K, np_token: T, portal_account_id: A }
        = { cli_key: KU, np_token: T, portal_account_id: A });
    same!(llg::LobbyLobbyGateStartSessionWithNPTokenFail { cli_key: K, fail_reason: of }
        = { cli_key: KU, reason: nf });
    same!(llg::LobbyLobbyGateInitSessionWithLobbyTokenReq
        { gate_key: K, cli_key: NEG, lobby_token: 77, ip_address: 0x0100_007F }
        = { gate_key: KU, cli_key: NEGU, lobby_token: 77, ip_address: 0x0100_007F });
    same!(llg::LobbyLobbyGateInitSessionWithLobbyTokenOk { gate_key: K, cli_key: NEG }
        = { gate_key: KU, cli_key: NEGU });
    same!(llg::LobbyLobbyGateInitSessionWithLobbyTokenFail { gate_key: K, fail_reason: of }
        = { gate_key: KU, reason: nf });
    same!(llg::LobbyLobbyGateStartSessionWithLobbyTokenReq { cli_key: K } = { cli_key: KU });
    same!(llg::LobbyLobbyGateStartSessionWithLobbyTokenFail { cli_key: K, fail_reason: of }
        = { cli_key: KU, reason: nf });
    same!(llg::LobbyLobbyGateLostAnonymousConnectionNotify { gate_key: K } = { gate_key: KU });
    same!(llg::LobbyLobbyGateLostConnectionNotify { cli_key: K } = { cli_key: KU });
    same!(llg::LobbyLobbyGateCloseAnonymousSessionNotify { gate_key: K } = { gate_key: KU });
    same!(llg::LobbyLobbyGateCloseSessionNotify { cli_key: K } = { cli_key: KU });
    same!(llg::LobbyLobbyGateKickNotify { cli_key: K, reason: 2 } = { cli_key: KU, reason: 2 });
    same!(llg::LobbyLobbyGateGetEnterWorldTokenOk { cli_key: K, lobby_token: 5, world_id: 1101 }
        = { cli_key: KU, token: 5, world_id: 1101 });
    same_cmd!(
        llg::LobbyLobbyGateHelloOk,
        LobbyLobbyGateUpdateWorldInfoListNotify,
        LobbyLobbyGateStartSessionWithNPTokenOk,
        LobbyLobbyGateStartSessionWithLobbyTokenOk,
        LobbyLobbyGateGetCharacterInfoListOk,
        LobbyLobbyGateListGoodsOk,
        LobbyLobbyGateTakeGoodsOk,
        LobbyLobbyGateListLobbyServiceItemInfoOk,
        LobbyLobbyGateGetServiceEntryListOk
    );
}

#[test]
fn string_limits_are_the_same() {
    // HelloReq: 4000 bytes pass, 4001 bytes fail, with the two types.
    for (n, ok) in [(3990, true), (4000, true), (4001, false)] {
        let data = vec![1u8; n];
        let mut b = Vec::new();
        Writer::new(&mut b, 8000).i16(58).unwrap().blob(&data).unwrap();
        assert_eq!(old::LobbyGateHelloReq::decode(&mut Reader::new(&b)).is_ok(), ok);
        assert_eq!(lg::LobbyGateHelloReq::decode(&mut Reader::new(&b)).is_ok(), ok);
    }
    // AnnounceNotify: 1024 units pass, 1025 units fail.
    for (n, ok) in [(1024, true), (1025, false)] {
        let units = [0x41u8, 0].repeat(n);
        let mut b = Vec::new();
        Writer::new(&mut b, 8000)
            .wstr(WStr::from_bytes(&units).unwrap())
            .unwrap();
        assert_eq!(
            old::LobbyLobbyGateAnnounceNotify::decode(&mut Reader::new(&b)).is_ok(),
            ok
        );
        assert_eq!(
            llg::LobbyLobbyGateAnnounceNotify::decode(&mut Reader::new(&b)).is_ok(),
            ok
        );
    }
}

// ---------------------------------------------------------------------------
// Fragment packets: the old writer against `proto::FragmentPacket`.
// ---------------------------------------------------------------------------

/// A byte builder for LobbyD payloads.
#[derive(Default)]
struct B(Vec<u8>);

impl B {
    fn raw(mut self, v: &[u8]) -> Self {
        self.0.extend(v);
        self
    }
    fn i16(self, v: i16) -> Self {
        self.raw(&v.to_le_bytes())
    }
    fn i32(self, v: i32) -> Self {
        self.raw(&v.to_le_bytes())
    }
    fn i64(self, v: i64) -> Self {
        self.raw(&v.to_le_bytes())
    }
    /// `n` bytes that differ from each other.
    fn seq(mut self, seed: u8, n: usize) -> Self {
        for i in 0..n {
            self.0.push(seed.wrapping_add(u8::try_from(i % 251).unwrap()));
        }
        self
    }
    fn wstr(mut self, units: usize) -> Self {
        self = self.i16(i16::try_from(units).unwrap());
        for i in 0..units {
            self.0
                .extend((0x41 + u16::try_from(i % 26).unwrap()).to_le_bytes());
        }
        self
    }
    fn blob(self, seed: u8, n: usize) -> Self {
        self.i16(i16::try_from(n).unwrap()).seq(seed, n)
    }
}

fn new_list(fp: &mut FragmentPacket) -> Vec<u8> {
    let mut list = Vec::new();
    push_fragment_packet(&mut list, fp).unwrap();
    list
}

/// The frames are the same and each frame obeys the size limit.
fn assert_same_frames(old: &[u8], new: &[u8], min_frames: usize) {
    assert!(
        old_frames(old).count() >= min_frames,
        "{} frames",
        old_frames(old).count()
    );
    assert_eq!(old_frames(old).count(), frames(new).count());
    for (o, n) in old_frames(old).zip(frames(new)) {
        assert_eq!(o, n);
    }
    assert_eq!(old, new);
}

/// Joins a frame list with the two concatenaters and compares each step.
fn concat_both(list: &[u8]) -> (u16, Vec<u8>) {
    let mut o = OldConcatenater::default();
    let mut n = NewConcatenater::new();
    let count = frames(list).count();
    for (i, frame) in frames(list).enumerate() {
        let cmd = u16::from_le_bytes([frame[0], frame[1]]);
        let body = &frame[2..];
        let old_res = o.add(cmd, body).expect("old: valid fragment");
        let new_res = n.add(cmd, body).expect("new: valid fragment");
        match (old_res, new_res) {
            (Added::More, FragmentAdd::More) => assert!(i + 1 < count),
            (Added::CompletedInPlace, FragmentAdd::Completed(p)) => {
                assert_eq!(count, 1);
                assert_eq!(p, &body[4..]);
                return (cmd, p.to_vec());
            }
            (Added::Completed, FragmentAdd::Completed(p)) => {
                assert_eq!(i + 1, count);
                assert_eq!(p, &o.buffer[..]);
                return (cmd, p.to_vec());
            }
            (a, b) => panic!("the concatenaters differ: {a:?} and {b:?}"),
        }
    }
    panic!("no complete packet");
}

fn world_payload(count: usize) -> Vec<u8> {
    let mut b = B::default().i16(i16::try_from(count).unwrap());
    for i in 0..count {
        b = b
            .i16(i16::try_from(1000 + i).unwrap())
            .i16(1)
            .wstr(i % 17)
            .seq(3, 2)
            .i32(0x0A00_0001)
            .i32(0x7F00_0001)
            .i16(10100)
            .i16(10300)
            .i32(77)
            .seq(9, 7);
    }
    b.0
}

/// The new `WorldList::Set`. It moves to `world_list_manager.rs` at the swap.
fn new_world_list_set(
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
) -> Result<(usize, Arc<[u8]>), HandlerError> {
    fp.reset(lg::LobbyGateGetWorldInfoListOk::CMD);
    fp.start_repeat()?;
    let world_count = repeat_count(r)?;
    for _ in 0..world_count {
        let w = llg::LobbyLobbyGateWorldInfo::decode(r)?;
        fp.compose(&lg::LobbyGateGetWorldInfoListOkItem {
            world_id: w.world_id,
            world_cluster_id: w.world_cluster_id,
            world_name: w.world_name,
            world_type: w.world_type,
            play_type: w.play_type,
            public_address: w.public_address,
            public_port: w.public_port,
            world_score: w.world_score,
            world_live: w.world_live,
            entrance: w.entrance,
            character_creation: w.character_creation,
            character_creation_limited_on_new_account: w.character_creation_limited_on_new_account,
            recommend: w.recommend,
            brandnew: w.brandnew,
            crowdness: w.crowdness,
        })?;
        fp.inc_repeat_count()?;
    }
    fp.pop_repeat_count()?;
    let mut list = Vec::new();
    push_fragment_packet(&mut list, fp)?;
    Ok((world_count, list.into()))
}

#[test]
fn world_list_set_is_the_same() {
    let mut fp = FragmentPacket::default();
    for (count, min_frames) in [(0, 1), (1, 1), (3, 1), (200, 2), (700, 5)] {
        let payload = world_payload(count);
        let (oc, old) = crate::world_list_manager::world_list_set(&mut Reader::new(&payload)).unwrap();
        let (nc, new) = new_world_list_set(&mut Reader::new(&payload), &mut fp).unwrap();
        assert_eq!((oc, nc), (count, count));
        assert_same_frames(&old, &new, min_frames);
        concat_both(&new);
    }
    // A name of 17 units fails with the two paths (C++ `wchar_t worldName[17]`).
    let bad = B::default().i16(1).i16(1).i16(1).wstr(17).seq(0, 27).0;
    assert!(crate::world_list_manager::world_list_set(&mut Reader::new(&bad)).is_err());
    assert!(new_world_list_set(&mut Reader::new(&bad), &mut fp).is_err());
}

fn schedule_payload(count: usize) -> Vec<u8> {
    let mut b = B::default().seq(0x10, 10).i16(i16::try_from(count).unwrap());
    for i in 0..count {
        b = b.seq(u8::try_from(i % 200).unwrap(), 0x1E);
    }
    b.0
}

/// The new `PcCafeMileageFeverTimeScheduleList::Set`. It moves at the swap.
fn new_schedule_list_set(
    r: &mut Reader<'_>,
    fp: &mut FragmentPacket,
) -> Result<(usize, Arc<[u8]>), HandlerError> {
    fp.reset(lg::LobbyGateGetPcCafeMileageFeverTimeScheduleListOk::CMD);
    let head = llg::LobbyLobbyGateHelloOkPcCafeMileage::decode(r)?;
    fp.compose(&lg::LobbyGateGetPcCafeMileageFeverTimeScheduleListOk {
        enable_pc_cafe_mileage: head.enable_pc_cafe_mileage,
        enable_pc_cafe_mileage_deposit: head.enable_pc_cafe_mileage_deposit,
        season_expire_time: head.pc_cafe_mileage_season_expire_time,
    })?;
    let schedule_count = relay::copy_repeat(r, fp, |s: llg::LobbyLobbyGateHelloOkFeverTimeSchedule| {
        lg::LobbyGateGetPcCafeMileageFeverTimeScheduleListOkItem {
            start_time: s.start_time,
            end_time: s.end_time,
            fever_points: s.fever_points,
            repeat_type: s.repeat_type,
            repeat_start_time: s.repeat_start_time,
            repeat_duration: s.repeat_duration,
            days_of_week: s.days_of_week,
        }
    })?;
    let mut list = Vec::new();
    push_fragment_packet(&mut list, fp)?;
    Ok((schedule_count, list.into()))
}

#[test]
fn pc_cafe_mileage_fever_time_schedule_list_set_is_the_same() {
    use crate::pc_cafe_mileage_fever_time_schedule_list::pc_cafe_mileage_fever_time_schedule_list_set as old_set;
    let mut fp = FragmentPacket::default();
    for (count, min_frames) in [(0, 1), (1, 1), (132, 1), (133, 2), (1000, 8)] {
        let payload = schedule_payload(count);
        let (oc, old) = old_set(&mut Reader::new(&payload)).unwrap();
        let (nc, new) = new_schedule_list_set(&mut Reader::new(&payload), &mut fp).unwrap();
        assert_eq!((oc, nc), (count, count));
        assert_same_frames(&old, &new, min_frames);
        concat_both(&new);
    }
}

/// The LobbyD payload after the client key: 2 grade lists.
fn grades(b: B, levels: usize, grades: usize) -> B {
    let mut b = b.i16(i16::try_from(levels).unwrap());
    for i in 0..levels {
        b = b.seq(u8::try_from(i % 100).unwrap(), 0x14);
    }
    b = b.i16(i16::try_from(grades).unwrap());
    for i in 0..grades {
        b = b.seq(u8::try_from(100 + i % 100).unwrap(), 0x1D);
    }
    b
}

const KEY: [u8; 4] = [0xB0, 0xB1, 0xB2, 0xB3];

#[test]
fn login_with_np_token_ok_is_the_same() {
    use crate::fragment_packet::FragmentPacket as F;
    let mut fp = FragmentPacket::default();
    for (levels, grade_count, min_frames) in [(0, 0, 1), (1, 2, 1), (150, 100, 2), (400, 300, 5)] {
        let payload = grades(B::default().i64(K).seq(1, 23), levels, grade_count)
            .seq(0xC4, 0xD)
            .seq(0xC5, 0x14)
            .0;
        // The old handler body (lobby_d_packet_handler.rs).
        let mut old = Vec::new();
        let mut r = Reader::new(&payload);
        let head = r.take(31).unwrap();
        let mut f = F::new::<old::LobbyGateLoginWithNPTokenOk>(&mut old);
        f.put(head).unwrap();
        for size in [0x14, 0x1D] {
            f.start_repeat().unwrap();
            for _ in 0..repeat_count(&mut r).unwrap() {
                f.put(r.take(size).unwrap()).unwrap().inc_repeat_count().unwrap();
            }
            f.pop_repeat_count();
        }
        f.put(r.take(0xD).unwrap()).unwrap();
        f.put(r.take(0x14).unwrap()).unwrap();
        f.blob(&KEY).unwrap();
        f.finalize().unwrap();
        // The new handler body.
        let mut r = Reader::new(&payload);
        let head = llg::LobbyLobbyGateStartSessionWithNPTokenOk::decode(&mut r).unwrap();
        assert_eq!(head.cli_key, KU);
        relay::login_with_np_token_ok(head, &mut r, &mut fp, &KEY).unwrap();
        assert_eq!(r.remaining(), 0);
        let new = new_list(&mut fp);
        assert_same_frames(&old, &new, min_frames);
        let (cmd, joined) = concat_both(&new);
        assert_eq!(cmd, 4);
        assert_eq!(
            joined,
            B::default().raw(&payload).blob(0, 0).0[..payload.len()]
                .iter()
                .copied()
                .chain([4, 0])
                .chain(KEY)
                .collect::<Vec<u8>>()
        );
    }
}

#[test]
fn login_with_lobby_token_ok_is_the_same() {
    use crate::fragment_packet::FragmentPacket as F;
    let mut fp = FragmentPacket::default();
    for (levels, grade_count, min_frames) in [(0, 0, 1), (0, 1, 1), (199, 0, 2), (400, 300, 5)] {
        let payload = grades(B::default().i64(NEG), levels, grade_count)
            .i32(4)
            .seq(0xD5, 0x14)
            .0;
        let mut old = Vec::new();
        let mut r = Reader::new(&payload);
        let cli_key = r.i64().unwrap();
        let mut f = F::new::<old::LobbyGateLoginWithLobbyTokenOk>(&mut old);
        f.i64(cli_key).unwrap();
        for size in [0x14, 0x1D] {
            f.start_repeat().unwrap();
            for _ in 0..repeat_count(&mut r).unwrap() {
                f.put(r.take(size).unwrap()).unwrap().inc_repeat_count().unwrap();
            }
            f.pop_repeat_count();
        }
        f.i32(r.i32().unwrap()).unwrap();
        f.put(r.take(0x14).unwrap()).unwrap();
        f.blob(&KEY).unwrap();
        f.finalize().unwrap();
        let mut r = Reader::new(&payload);
        let head = llg::LobbyLobbyGateStartSessionWithLobbyTokenOk::decode(&mut r).unwrap();
        assert_eq!(head.cli_key, NEGU);
        relay::login_with_lobby_token_ok(head, &mut r, &mut fp, &KEY).unwrap();
        assert_eq!(r.remaining(), 0);
        let new = new_list(&mut fp);
        assert_same_frames(&old, &new, min_frames);
        assert_eq!(concat_both(&new).0, 7);
    }
}

fn character_payload(count: usize, name: usize, data: usize) -> Vec<u8> {
    let mut b = B::default()
        .i64(K)
        .i64(1_700_000_000)
        .i16(-540)
        .i16(i16::try_from(count).unwrap());
    for i in 0..count {
        b = b
            .seq(u8::try_from(i % 200).unwrap(), 8 + 16 + 2)
            .wstr(name)
            .blob(7, data)
            .seq(0x33, 8 + 1 + 1 + 4);
    }
    b.0
}

fn old_character_list(payload: &[u8]) -> Result<Vec<u8>, HandlerError> {
    use crate::fragment_packet::FragmentPacket as F;
    let mut old = Vec::new();
    let mut r = Reader::new(payload);
    let _cli_key = r.i64()?;
    let mut f = F::new::<old::LobbyGateGetCharacterInfoListOk>(&mut old);
    f.i64(r.i64()?)?.i16(r.i16()?)?;
    f.start_repeat()?;
    for _ in 0..repeat_count(&mut r)? {
        f.put(r.take(8)?)?.put(r.take(16)?)?.put(r.take(2)?)?;
        f.wstr(r.wstr_max(32)?)?;
        f.blob(r.blob_max(1024)?)?;
        f.put(r.take(8)?)?
            .put(r.take(1)?)?
            .put(r.take(1)?)?
            .put(r.take(4)?)?;
        f.inc_repeat_count()?;
    }
    f.pop_repeat_count();
    f.finalize()?;
    Ok(old)
}

fn new_character_list(payload: &[u8], fp: &mut FragmentPacket) -> Result<Vec<u8>, HandlerError> {
    let mut r = Reader::new(payload);
    let head = llg::LobbyLobbyGateGetCharacterInfoListOk::decode(&mut r)?;
    relay::get_character_info_list_ok(head, &mut r, fp)?;
    Ok(new_list(fp))
}

#[test]
fn get_character_info_list_ok_is_the_same() {
    let mut fp = FragmentPacket::default();
    // One frame: the same bytes.
    for (count, name, data) in [(0, 0, 0), (1, 5, 100), (3, 32, 1024), (8, 16, 400)] {
        let payload = character_payload(count, name, data);
        let old = old_character_list(&payload).unwrap();
        let new = new_character_list(&payload, &mut fp).unwrap();
        assert_same_frames(&old, &new, 1);
        concat_both(&new);
    }
    // More than one frame: the logical packet is the same. The frame limits can differ:
    // the C++ reserves 0x44 bytes before `characterName` (`Client::SendGetCharacterInfoListOk`,
    // LobbyGate/Client.cpp, lines 325 to 354). `proto` does this. The old writer used the real size.
    let mut differ = 0;
    for (count, name, data) in [(40, 32, 1024), (64, 1, 300), (300, 3, 77), (500, 0, 0)] {
        let payload = character_payload(count, name, data);
        let old = old_character_list(&payload).unwrap();
        let new = new_character_list(&payload, &mut fp).unwrap();
        assert!(frames(&new).count() > 1);
        let (old_cmd, old_joined) = concat_both(&old);
        let (new_cmd, new_joined) = concat_both(&new);
        assert_eq!((old_cmd, &old_joined), (new_cmd, &new_joined));
        assert_eq!(new_joined, payload[8..]);
        differ += usize::from(old != new);
    }
    println!("GetCharacterInfoListOk: {differ} of 4 long lists have other frame limits (reserve 0x44)");
    // The limits: a name of 33 units and data of 1025 bytes fail with the two paths.
    for (name, data) in [(33, 10), (10, 1025)] {
        let payload = character_payload(1, name, data);
        assert!(old_character_list(&payload).is_err());
        assert!(new_character_list(&payload, &mut fp).is_err());
    }
}

fn goods_payload(count: usize, items: usize, text: usize) -> Vec<u8> {
    let mut b = B::default().i64(K).i16(i16::try_from(count).unwrap());
    for i in 0..count {
        b = b
            .seq(u8::try_from(i % 200).unwrap(), 8 + 4 + 1 + 1 + 8 + 8)
            .wstr(text.min(50))
            .wstr(text.min(80))
            .i32(55)
            .wstr(text.min(80))
            .wstr(text)
            .blob(1, text)
            .blob(2, 3)
            .i16(i16::try_from(items).unwrap());
        for _ in 0..items {
            b = b.i32(1).i32(2).i32(3).blob(4, text / 2).blob(5, 1);
        }
    }
    b.0
}

fn old_goods_list(payload: &[u8]) -> Result<Vec<u8>, HandlerError> {
    use crate::fragment_packet::FragmentPacket as F;
    let mut old = Vec::new();
    let mut r = Reader::new(payload);
    let _cli_key = r.i64()?;
    let mut f = F::new::<old::LobbyGateListGoodsOk>(&mut old);
    f.start_repeat()?;
    for _ in 0..repeat_count(&mut r)? {
        crate::lobby_gate_predefine::goods(&mut r, &mut f)?;
        f.inc_repeat_count()?;
    }
    f.pop_repeat_count();
    f.finalize()?;
    Ok(old)
}

fn new_goods_list(payload: &[u8], fp: &mut FragmentPacket) -> Result<Vec<u8>, HandlerError> {
    let mut r = Reader::new(payload);
    let head = llg::LobbyLobbyGateListGoodsOk::decode(&mut r)?;
    relay::list_goods_ok(head, &mut r, fp)?;
    Ok(new_list(fp))
}

#[test]
fn list_goods_ok_is_the_same() {
    let mut fp = FragmentPacket::default();
    for (count, items, text, min_frames) in [(0, 0, 0, 1), (2, 2, 10, 1), (5, 3, 200, 2), (60, 9, 33, 3)] {
        let payload = goods_payload(count, items, text);
        let old = old_goods_list(&payload).unwrap();
        let new = new_goods_list(&payload, &mut fp).unwrap();
        assert_same_frames(&old, &new, min_frames);
        let (cmd, joined) = concat_both(&new);
        assert_eq!(cmd, 0x3C);
        assert_eq!(joined, payload[8..]);
    }
    // `goodsDesc[201]`: 201 units fail with the two paths.
    let payload = goods_payload(1, 0, 201);
    assert!(old_goods_list(&payload).is_err());
    assert!(new_goods_list(&payload, &mut fp).is_err());
}

fn records(b: B, count: usize, size: usize) -> B {
    let mut b = b.i16(i16::try_from(count).unwrap());
    for i in 0..count {
        b = b.seq(u8::try_from(i % 200).unwrap(), size);
    }
    b
}

#[test]
fn record_lists_are_the_same() {
    use crate::fragment_packet::FragmentPacket as F;
    let mut fp = FragmentPacket::default();
    for (count, min_frames) in [(0, 1), (1, 1), (137, 1), (138, 2), (900, 6)] {
        // TakeGoodsOk: `"qq"` then the items.
        let payload = records(B::default().i64(K).i64(99), count, 29).0;
        let mut old = Vec::new();
        let mut r = Reader::new(&payload[8..]);
        let mut f = F::new::<old::LobbyGateTakeGoodsOk>(&mut old);
        f.i64(r.i64().unwrap()).unwrap();
        f.start_repeat().unwrap();
        for _ in 0..repeat_count(&mut r).unwrap() {
            f.put(r.take(29).unwrap()).unwrap().inc_repeat_count().unwrap();
        }
        f.pop_repeat_count();
        f.finalize().unwrap();
        let mut r = Reader::new(&payload);
        let head = llg::LobbyLobbyGateTakeGoodsOk::decode(&mut r).unwrap();
        relay::take_goods_ok(head, &mut r, &mut fp).unwrap();
        let new = new_list(&mut fp);
        assert_same_frames(&old, &new, min_frames);
        assert_eq!(concat_both(&new), (0x3F, payload[8..].to_vec()));

        // ListLobbyServiceItemInfoOk: `"qQi"` then the items.
        let payload = records(
            B::default().i64(K).raw(&[2]).i32(i32::try_from(count).unwrap()),
            count,
            29,
        )
        .0;
        let mut old = Vec::new();
        let mut r = Reader::new(&payload[8..]);
        let mut f = F::new::<old::LobbyGateListLobbyServiceItemInfoOk>(&mut old);
        f.u8(r.u8().unwrap()).unwrap().i32(r.i32().unwrap()).unwrap();
        f.start_repeat().unwrap();
        for _ in 0..repeat_count(&mut r).unwrap() {
            f.put(r.take(29).unwrap()).unwrap().inc_repeat_count().unwrap();
        }
        f.pop_repeat_count();
        f.finalize().unwrap();
        let mut r = Reader::new(&payload);
        let head = llg::LobbyLobbyGateListLobbyServiceItemInfoOk::decode(&mut r).unwrap();
        relay::list_lobby_service_item_info_ok(head, &mut r, &mut fp).unwrap();
        let new = new_list(&mut fp);
        assert_same_frames(&old, &new, min_frames);
        assert_eq!(concat_both(&new), (0x42, payload[8..].to_vec()));

        // GetServiceEntryListOk: `"q"` then the entries.
        let payload = records(B::default().i64(K), count, 43).0;
        let mut old = Vec::new();
        let mut r = Reader::new(&payload[8..]);
        let mut f = F::new::<old::LobbyGateGetServiceEntryListOk>(&mut old);
        f.start_repeat().unwrap();
        for _ in 0..repeat_count(&mut r).unwrap() {
            f.put(r.take(43).unwrap()).unwrap().inc_repeat_count().unwrap();
        }
        f.pop_repeat_count();
        f.finalize().unwrap();
        let mut r = Reader::new(&payload);
        let head = llg::LobbyLobbyGateGetServiceEntryListOk::decode(&mut r).unwrap();
        relay::get_service_entry_list_ok(head, &mut r, &mut fp).unwrap();
        let new = new_list(&mut fp);
        assert_same_frames(&old, &new, min_frames);
        assert_eq!(concat_both(&new), (0x48, payload[8..].to_vec()));
    }
}

/// The new `ContentsRuleConfig::MakeListPacket` writer part. It moves at the swap.
fn new_contents_rule_list(reload_count: i32, elements: &[&[u8]], fp: &mut FragmentPacket) -> Vec<u8> {
    fp.reset(lg::LobbyGateContentsRuleListOk::CMD);
    fp.compose(&lg::LobbyGateContentsRuleListOk {
        unknown_65: 65,
        unknown_0: 0,
        config_reload_count: reload_count,
    })
    .unwrap();
    fp.start_repeat().unwrap();
    for element_str in elements {
        fp.compose(&lg::LobbyGateContentsRuleListOkItem { element_str })
            .unwrap();
        fp.inc_repeat_count().unwrap();
    }
    fp.pop_repeat_count().unwrap();
    new_list(fp)
}

#[test]
fn contents_rule_list_is_the_same() {
    use crate::contents_rule_config_definition::{ContentsRuleValues, make_list_packet};
    let old = make_list_packet(&ContentsRuleValues::default(), 3).unwrap();
    let (cmd, joined) = concat_both(&old);
    assert_eq!(cmd, 0x6B);
    // Read the old packet with the `proto` types and write it again.
    let mut r = Reader::new(&joined);
    let head = lg::LobbyGateContentsRuleListOk::decode(&mut r).unwrap();
    assert_eq!(
        (head.unknown_65, head.unknown_0, head.config_reload_count),
        (65, 0, 3)
    );
    let mut elements = Vec::new();
    for _ in 0..proto::fragment::repeat_count(&mut r).unwrap() {
        elements.push(
            lg::LobbyGateContentsRuleListOkItem::decode(&mut r)
                .unwrap()
                .element_str,
        );
    }
    assert_eq!(r.remaining(), 0);
    assert_eq!(elements.len(), 15);
    let mut fp = FragmentPacket::default();
    let new = new_contents_rule_list(3, &elements, &mut fp);
    assert_same_frames(&old, &new, 1);
}

#[test]
fn concatenaters_reject_the_same_bad_fragments() {
    let total = |n: i32, chunk: &[u8]| {
        let mut v = n.to_le_bytes().to_vec();
        v.extend(chunk);
        v
    };
    // (the fragments, each with its command id)
    let cases: [&[(u16, Vec<u8>)]; 6] = [
        // Too short for the marker.
        &[(2, vec![1, 0])],
        // A middle fragment with no first fragment.
        &[(2, total(-1, &[1, 2]))],
        // A last fragment with no first fragment.
        &[(2, total(0, &[1, 2]))],
        // A total less than the first chunk.
        &[(2, total(1, &[1, 2]))],
        // Another command id in the middle.
        &[(2, total(8, &[1, 2])), (4, total(-1, &[3, 4]))],
        // More data than the total.
        &[(2, total(3, &[1, 2])), (2, total(-1, &[3, 4]))],
    ];
    for case in cases {
        let mut o = OldConcatenater::default();
        let mut n = NewConcatenater::new();
        let mut results = Vec::new();
        for (cmd, body) in case {
            let old_ok = o.add(*cmd, body).is_some();
            let new_ok = n.add(*cmd, body).is_ok();
            results.push((old_ok, new_ok));
            if !old_ok || !new_ok {
                break;
            }
        }
        let (old_ok, new_ok) = results.last().copied().unwrap();
        assert_eq!(old_ok, new_ok, "{case:?}");
        assert!(!old_ok, "{case:?}");
    }
}
