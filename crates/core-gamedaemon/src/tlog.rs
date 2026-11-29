//! `TencentLog` (lift file `tlog.cpp`, header `tlog.h`): the Tencent log writers of card gd-8.
//!
//! Each C++ writer reads the time with `_time32` and calls the function pointer `TencentLog::logWrite` with the
//! log type, the format `TLOG_TYPE_FORMAT[type]`, the name `TLOG_TYPE_NAME[type]` and the fields.
//!
//! | C++ | Rust |
//! | --- | --- |
//! | `_time32(nullptr)` | [`TlogSink::time32`] (R5: no clock in a core). |
//! | `TencentLog::logWrite` (data, a function pointer) | [`TlogSink::log_write`]. The host owns the log lib. |
//! | `TLOG_TYPE_FORMAT`, `TLOG_TYPE_NAME` (data tables, rva 0xE78CC0 and 0xE78930) | The host sink. It maps the type id to the format and the name. |
//! | the C++ varargs | A slice of [`TlogArg`]. [`TlogSpec::signature`] checks the count and the kinds. |
//!
//! A writer gives the record `[time, field 1, field 2, ...]` to the sink. The `short` fields and the `int`
//! fields are `int` varargs (`TlogArg::I32`). The `__int64` fields are `TlogArg::I64`. The `wchar_t const *`
//! fields are `TlogArg::Wide`. The time is `TlogArg::U32`.
//!
//! The signature letters: `J` = `__int64`, `W` = `wchar_t const *`, `F` = `short`, `H` = `int`.
//!
//! ❓ The lift writers (except `PartyAuctionFail`) call `logWrite` with the type, the format and the name only.
//! They do not pass the time and the fields (the lift is a stub for the arguments). The port follows
//! `PartyAuctionFail`, the one full lift: the time first, then the fields in the order of the PDB signature.
//! ❓ `TLOG_TYPE_FORMAT` and `TLOG_TYPE_NAME` are zero tables in the lift. The text of a log line is not known. The
//! tests check the records, not the text.

/// LIFT: the size of `TLOG_TYPE_NAME` and `TLOG_TYPE_FORMAT` (`tlog.h`).
pub const TLOG_TYPE_COUNT: usize = 109;

/// One field of a log record (one vararg of `TencentLog::logWrite`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TlogArg {
    /// An `int` (also a `short` that the C++ widens to `int`).
    I32(i32),
    /// An `unsigned int` (the `_time32` value).
    U32(u32),
    /// An `__int64`.
    I64(i64),
    /// A `wchar_t const *`.
    Wide(String),
}

impl TlogArg {
    /// A `short` field. The C++ casts it to `int`.
    pub fn short(value: i16) -> Self {
        Self::I32(i32::from(value))
    }
}

/// The seam of the clock and of the log lib (`_time32` and `TencentLog::logWrite`).
pub trait TlogSink {
    /// PDB: `_time32` (CRT). The seconds since 1970.
    fn time32(&mut self) -> u32;

    /// PDB: `TencentLog::logWrite`. `type_id` is the index in `TLOG_TYPE_FORMAT` and `TLOG_TYPE_NAME`. `record`
    /// is the time and the fields. The result is the lib result. The writers ignore it.
    fn log_write(&mut self, type_id: i32, record: &[TlogArg]) -> bool;
}

/// A writer got fields that do not fit its PDB signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TlogError {
    /// The writer name.
    pub name: &'static str,
    /// The signature that the writer expects.
    pub signature: &'static str,
}

/// LIFT: the log type and the PDB signature of one writer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TlogSpec {
    /// The writer name (`TencentLog::<name>`).
    pub name: &'static str,
    /// The index in `TLOG_TYPE_FORMAT` and `TLOG_TYPE_NAME`.
    pub type_id: i32,
    /// The PDB parameter kinds: `J` `__int64`, `W` `wchar_t const *`, `F` `short`, `H` `int`.
    pub signature: &'static str,
}

impl TlogSpec {
    /// True when `args` has the count and the kinds of the signature.
    pub fn accepts(&self, args: &[TlogArg]) -> bool {
        args.len() == self.signature.len()
            && self.signature.bytes().zip(args).all(|(letter, arg)| {
                matches!(
                    (letter, arg),
                    (b'J', TlogArg::I64(_)) | (b'W', TlogArg::Wide(_)) | (b'F' | b'H', TlogArg::I32(_))
                )
            })
    }
}

/// LIFT: the shared body of the writers. It reads the time, checks the fields and calls `logWrite`.
fn write_record<S: TlogSink + ?Sized>(
    sink: &mut S,
    spec: &TlogSpec,
    args: &[TlogArg],
) -> Result<(), TlogError> {
    if !spec.accepts(args) {
        return Err(TlogError {
            name: spec.name,
            signature: spec.signature,
        });
    }
    let time = sink.time32();
    let mut record = Vec::with_capacity(args.len() + 1);
    record.push(TlogArg::U32(time));
    record.extend_from_slice(args);
    sink.log_write(spec.type_id, &record);
    Ok(())
}

const CALL_BACK: TlogSpec = TlogSpec {
    name: "CallBack",
    type_id: 17,
    signature: "JWJWFFFJJJWJFFJHFFJJJFJFF",
};
const CANCEL_TASK: TlogSpec = TlogSpec {
    name: "CancelTask",
    type_id: 13,
    signature: "JWHJWFFFJJFWJWJHFFJHFFJJJJFFFJFFF",
};
const COMPLETE_MISSION_STEP: TlogSpec = TlogSpec {
    name: "CompleteMissionStep",
    type_id: 12,
    signature: "JWHJWFFFJJFWJWJHFFJHFFJJJJFFFJFFF",
};
const COMPOUND_ITEM: TlogSpec = TlogSpec {
    name: "CompoundItem",
    type_id: 34,
    signature: "JWJWFFFHFFJHFFJHFFJJJJFFFJFFFFFFFFFF",
};
const DESTROY_ITEM: TlogSpec = TlogSpec {
    name: "DestroyItem",
    type_id: 32,
    signature: "JWJWFFFHFFJJJJFFFJFFF",
};
const ENCHASE_EQUIP: TlogSpec = TlogSpec {
    name: "EnchaseEquip",
    type_id: 36,
    signature: "JWJWFFFHJJHFJJJFFFJFFHJFFF",
};
const EQUIP_ITEM: TlogSpec = TlogSpec {
    name: "EquipItem",
    type_id: 39,
    signature: "JWJWFFFHHFJJJFFFJFFJFF",
};
const FAIL_MISSION_STEP: TlogSpec = TlogSpec {
    name: "FailMissionStep",
    type_id: 14,
    signature: "JWHJWFFFJJFWJWJHFFJHFFJJJJFFFJFFFF",
};
const JOIN_TEAM: TlogSpec = TlogSpec {
    name: "JoinTeam",
    type_id: 27,
    signature: "JWJWFFFJWFJJJFFFFFF",
};
const KILL_MON: TlogSpec = TlogSpec {
    name: "KillMon",
    type_id: 21,
    signature: "JWJWFFFFFJJFFHHHJFFFFJFHFHJJFJFFJJJFW",
};
const LEARN_SKILL: TlogSpec = TlogSpec {
    name: "LearnSkill",
    type_id: 23,
    signature: "JWJWFFFJFFJFFJFFJJFJFFFFFFFFFFF",
};
const MONSTER_KILL: TlogSpec = TlogSpec {
    name: "MonsterKill",
    type_id: 7,
    signature: "JWJWFFFJFFHJFFJJJFF",
};
const MONSTER_KILLED: TlogSpec = TlogSpec {
    name: "MonsterKilled",
    type_id: 22,
    signature: "JJJFFHJHFFJFJJFFFW",
};
const NPC_TRADE: TlogSpec = TlogSpec {
    name: "NpcTrade",
    type_id: 18,
    signature: "JWJWFFFJJJWJFFJHFFJFJJFJFF",
};
const OFFLINE: TlogSpec = TlogSpec {
    name: "Offline",
    type_id: 4,
    signature: "JWWFH",
};
const P2P: TlogSpec = TlogSpec {
    name: "P2P",
    type_id: 16,
    signature: "JWJWFFFJJFHFFJWJWFFFJJFHFFJHFJJJJFFFJFFJJJFFFJFF",
};
const PICKUP_ITEM: TlogSpec = TlogSpec {
    name: "PickupItem",
    type_id: 33,
    signature: "JWJWFJFFFHFFJJJJFFJJ",
};
const PLAYER_KILL: TlogSpec = TlogSpec {
    name: "PlayerKill",
    type_id: 8,
    signature: "JWJWFFFWJWFFFJFFHHFHFFJJJFF",
};
const PROGRESS_MISSION: TlogSpec = TlogSpec {
    name: "ProgressMission",
    type_id: 10,
    signature: "JWJWFFFJJFWJWJHFFJHFFJJJJFFFJFFFFJJHH",
};
const RCV_MAIL: TlogSpec = TlogSpec {
    name: "RcvMail",
    type_id: 29,
    signature: "JWHWFWFWWWJFFJHFFJJJJJFFFJFF",
};
const REPAIR_EQUIP: TlogSpec = TlogSpec {
    name: "RepairEquip",
    type_id: 37,
    signature: "JWJWFFFHJFJJWHFFJJJJFFFJFFFFF",
};
const ROLE_LEVEL_UP: TlogSpec = TlogSpec {
    name: "RoleLevelUp",
    type_id: 6,
    signature: "JWWJWFFFHHFJJJFFFJFF",
};
const ROLE_LOGIN: TlogSpec = TlogSpec {
    name: "RoleLogin",
    type_id: 2,
    signature: "JWWHJWFHHHJHHHFFFF",
};
const ROLE_LOGOUT: TlogSpec = TlogSpec {
    name: "RoleLogout",
    type_id: 3,
    signature: "JWHWHJWFHHHJHHJJJFFFJFFFF",
};
const SEND_MAIL: TlogSpec = TlogSpec {
    name: "SendMail",
    type_id: 28,
    signature: "JWWFFWWWJFFJHFFJJJJJJFFFJFF",
};
const STORE: TlogSpec = TlogSpec {
    name: "Store",
    type_id: 19,
    signature: "JWJWFFFJJFJHFFJJJJFFFJFF",
};
const TAKE_OUT: TlogSpec = TlogSpec {
    name: "TakeOut",
    type_id: 20,
    signature: "JWJWFFFJJFJHFFJJJJFFFJFF",
};
const TASK_FINISHED: TlogSpec = TlogSpec {
    name: "TaskFinished",
    type_id: 11,
    signature: "JWHJWFFFJJFWJWJHFFJHFFJJJJFFFJFF",
};
const TASK_START: TlogSpec = TlogSpec {
    name: "TaskStart",
    type_id: 9,
    signature: "JWJWFFFJJFWJWJHFFJHFFJJJJFFFJFFHH",
};
const UN_EQUIP_ITEM: TlogSpec = TlogSpec {
    name: "UnEquipItem",
    type_id: 40,
    signature: "JWJWFFFHHFJJJFFFJFFJFF",
};
const USE_ITEM: TlogSpec = TlogSpec {
    name: "UseItem",
    type_id: 31,
    signature: "JWJWFFFHFFJJJJFFFJFFF",
};

const PARTY_AUCTION_FAIL_TYPE: i32 = 69;

/// PDB: `TencentLog`. The writers are associated functions (no members).
pub struct TencentLog;

impl TencentLog {
    /// PDB: `TencentLog::PartyAuctionFail` (GameDaemon 0x139d10). Log type 69. The record is the time, the reason,
    /// the item id, the initial item price, the item count and the bid number.
    pub fn party_auction_fail<S: TlogSink + ?Sized>(
        sink: &mut S,
        reason: i16,
        item_id: i32,
        initial_item_price: i64,
        item_num: i16,
        auction_bid_number: i16,
    ) {
        let time = sink.time32();
        sink.log_write(
            PARTY_AUCTION_FAIL_TYPE,
            &[
                TlogArg::U32(time),
                TlogArg::short(reason),
                TlogArg::I32(item_id),
                TlogArg::I64(initial_item_price),
                TlogArg::short(item_num),
                TlogArg::short(auction_bid_number),
            ],
        );
    }

    /// PDB: `TencentLog::CallBack` (GameDaemon 0x470850). Log type 17. Signature `JWJWFFFJJJWJFFJHFFJJJFJFF`.
    pub fn call_back<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &CALL_BACK, args)
    }

    /// PDB: `TencentLog::CancelTask` (GameDaemon 0x470440). Log type 13. Signature `JWHJWFFFJJFWJWJHFFJHFFJJJJFFFJFFF`.
    pub fn cancel_task<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &CANCEL_TASK, args)
    }

    /// PDB: `TencentLog::CompleteMissionStep` (GameDaemon 0x470240). Log type 12. Signature `JWHJWFFFJJFWJWJHFFJHFFJJJJFFFJFFF`.
    pub fn complete_mission_step<S: TlogSink + ?Sized>(
        sink: &mut S,
        args: &[TlogArg],
    ) -> Result<(), TlogError> {
        write_record(sink, &COMPLETE_MISSION_STEP, args)
    }

    /// PDB: `TencentLog::CompoundItem` (GameDaemon 0x471890). Log type 34. Signature `JWJWFFFHFFJHFFJHFFJJJJFFFJFFFFFFFFFF`.
    pub fn compound_item<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &COMPOUND_ITEM, args)
    }

    /// PDB: `TencentLog::DestroyItem` (GameDaemon 0x471700). Log type 32. Signature `JWJWFFFHFFJJJJFFFJFFF`.
    pub fn destroy_item<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &DESTROY_ITEM, args)
    }

    /// PDB: `TencentLog::EnchaseEquip` (GameDaemon 0x471b00). Log type 36. Signature `JWJWFFFHJJHFJJJFFFJFFHJFFF`.
    pub fn enchase_equip<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &ENCHASE_EQUIP, args)
    }

    /// PDB: `TencentLog::EquipItem` (GameDaemon 0x471ef0). Log type 39. Signature `JWJWFFFHHFJJJFFFJFFJFF`.
    pub fn equip_item<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &EQUIP_ITEM, args)
    }

    /// PDB: `TencentLog::FailMissionStep` (GameDaemon 0x470650). Log type 14. Signature `JWHJWFFFJJFWJWJHFFJHFFJJJJFFFJFFFF`.
    pub fn fail_mission_step<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &FAIL_MISSION_STEP, args)
    }

    /// PDB: `TencentLog::JoinTeam` (GameDaemon 0x1ee920). Log type 27. Signature `JWJWFFFJWFJJJFFFFFF`.
    pub fn join_team<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &JOIN_TEAM, args)
    }

    /// PDB: `TencentLog::KillMon` (GameDaemon 0x3d7c20). Log type 21. Signature `JWJWFFFFFJJFFHHHJFFFFJFHFHJJFJFFJJJFW`.
    pub fn kill_mon<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &KILL_MON, args)
    }

    /// PDB: `TencentLog::LearnSkill` (GameDaemon 0x470f60). Log type 23. Signature `JWJWFFFJFFJFFJFFJJFJFFFFFFFFFFF`.
    pub fn learn_skill<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &LEARN_SKILL, args)
    }

    /// PDB: `TencentLog::MonsterKill` (GameDaemon 0x46f850). Log type 7. Signature `JWJWFFFJFFHJFFJJJFF`.
    pub fn monster_kill<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &MONSTER_KILL, args)
    }

    /// PDB: `TencentLog::MonsterKilled` (GameDaemon 0x3d7e70). Log type 22. Signature `JJJFFHJHFFJFJJFFFW`.
    pub fn monster_killed<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &MONSTER_KILLED, args)
    }

    /// PDB: `TencentLog::NpcTrade` (GameDaemon 0x470a20). Log type 18. Signature `JWJWFFFJJJWJFFJHFFJFJJFJFF`.
    pub fn npc_trade<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &NPC_TRADE, args)
    }

    /// PDB: `TencentLog::Offline` (GameDaemon 0x1397f0). Log type 4. Signature `JWWFH`.
    pub fn offline<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &OFFLINE, args)
    }

    /// PDB: `TencentLog::P2P` (GameDaemon 0x3d7930). Log type 16. Signature `JWJWFFFJJFHFFJWJWFFFJJFHFFJHFJJJJFFFJFFJJJFFFJFF`.
    pub fn p2p<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &P2P, args)
    }

    /// PDB: `TencentLog::PickupItem` (GameDaemon 0x3d7fb0). Log type 33. Signature `JWJWFJFFFHFFJJJJFFJJ`.
    pub fn pickup_item<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &PICKUP_ITEM, args)
    }

    /// PDB: `TencentLog::PlayerKill` (GameDaemon 0x46f9c0). Log type 8. Signature `JWJWFFFWJWFFFJFFHHFHFFJJJFF`.
    pub fn player_kill<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &PLAYER_KILL, args)
    }

    /// PDB: `TencentLog::ProgressMission` (GameDaemon 0x46fde0). Log type 10. Signature `JWJWFFFJJFWJWJHFFJHFFJJJJFFFJFFFFJJHH`.
    pub fn progress_mission<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &PROGRESS_MISSION, args)
    }

    /// PDB: `TencentLog::RcvMail` (GameDaemon 0x191cb0). Log type 29. Signature `JWHWFWFWWWJFFJHFFJJJJJFFFJFF`.
    pub fn rcv_mail<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &RCV_MAIL, args)
    }

    /// PDB: `TencentLog::RepairEquip` (GameDaemon 0x471ce0). Log type 37. Signature `JWJWFFFHJFJJWHFFJJJJFFFJFFFFF`.
    pub fn repair_equip<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &REPAIR_EQUIP, args)
    }

    /// PDB: `TencentLog::RoleLevelUp` (GameDaemon 0x46f6e0). Log type 6. Signature `JWWJWFFFHHFJJJFFFJFF`.
    pub fn role_level_up<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &ROLE_LEVEL_UP, args)
    }

    /// PDB: `TencentLog::RoleLogin` (GameDaemon 0x46f430). Log type 2. Signature `JWWHJWFHHHJHHHFFFF`.
    pub fn role_login<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &ROLE_LOGIN, args)
    }

    /// PDB: `TencentLog::RoleLogout` (GameDaemon 0x46f550). Log type 3. Signature `JWHWHJWFHHHJHHJJJFFFJFFFF`.
    pub fn role_logout<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &ROLE_LOGOUT, args)
    }

    /// PDB: `TencentLog::SendMail` (GameDaemon 0x191ac0). Log type 28. Signature `JWWFFWWWJFFJHFFJJJJJJFFFJFF`.
    pub fn send_mail<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &SEND_MAIL, args)
    }

    /// PDB: `TencentLog::Store` (GameDaemon 0x470c00). Log type 19. Signature `JWJWFFFJJFJHFFJJJJFFFJFF`.
    pub fn store<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &STORE, args)
    }

    /// PDB: `TencentLog::TakeOut` (GameDaemon 0x470db0). Log type 20. Signature `JWJWFFFJJFJHFFJJJJFFFJFF`.
    pub fn take_out<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &TAKE_OUT, args)
    }

    /// PDB: `TencentLog::TaskFinished` (GameDaemon 0x470050). Log type 11. Signature `JWHJWFFFJJFWJWJHFFJHFFJJJJFFFJFF`.
    pub fn task_finished<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &TASK_FINISHED, args)
    }

    /// PDB: `TencentLog::TaskStart` (GameDaemon 0x46fba0). Log type 9. Signature `JWJWFFFJJFWJWJHFFJHFFJJJJFFFJFFHH`.
    pub fn task_start<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &TASK_START, args)
    }

    /// PDB: `TencentLog::UnEquipItem` (GameDaemon 0x472090). Log type 40. Signature `JWJWFFFHHFJJJFFFJFFJFF`.
    pub fn un_equip_item<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &UN_EQUIP_ITEM, args)
    }

    /// PDB: `TencentLog::UseItem` (GameDaemon 0x471570). Log type 31. Signature `JWJWFFFHFFJJJJFFFJFFF`.
    pub fn use_item<S: TlogSink + ?Sized>(sink: &mut S, args: &[TlogArg]) -> Result<(), TlogError> {
        write_record(sink, &USE_ITEM, args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Probe {
        now: u32,
        logged: Vec<(i32, Vec<TlogArg>)>,
    }

    impl TlogSink for Probe {
        fn time32(&mut self) -> u32 {
            self.now
        }

        fn log_write(&mut self, type_id: i32, record: &[TlogArg]) -> bool {
            self.logged.push((type_id, record.to_vec()));
            true
        }
    }

    fn sample(letter: u8, index: usize) -> TlogArg {
        let n = i32::try_from(index).unwrap_or(0);
        match letter {
            b'J' => TlogArg::I64(i64::from(n) + 0x1_0000_0000),
            b'W' => TlogArg::Wide(format!("w{n}")),
            _ => TlogArg::I32(n),
        }
    }

    /// One writer: it writes one record of its type with the time first and the fields in order. A wrong field
    /// list gives an error and no record.
    fn check_function(
        writer: fn(&mut Probe, &[TlogArg]) -> Result<(), TlogError>,
        name: &str,
        type_id: i32,
        signature: &str,
    ) {
        let args: Vec<TlogArg> = signature.bytes().enumerate().map(|(i, l)| sample(l, i)).collect();
        let mut probe = Probe {
            now: 1_700_000_000,
            ..Probe::default()
        };
        assert_eq!(writer(&mut probe, &args), Ok(()), "{name}");
        assert_eq!(probe.logged.len(), 1, "{name}");
        let (id, record) = &probe.logged[0];
        assert_eq!(*id, type_id, "{name}");
        assert_eq!(record[0], TlogArg::U32(1_700_000_000), "{name}");
        assert_eq!(&record[1..], args.as_slice(), "{name}");
        assert!(usize::try_from(*id).is_ok_and(|i| i < TLOG_TYPE_COUNT), "{name}");

        let mut bad = args.clone();
        bad.pop();
        let mut probe = Probe::default();
        let err = writer(&mut probe, &bad).unwrap_err();
        assert_eq!(err.name, name);
        assert_eq!(err.signature, signature);
        assert!(probe.logged.is_empty(), "{name}");
    }

    #[test]
    fn party_auction_fail_writes_type_69_with_the_lift_fields() {
        let mut probe = Probe {
            now: 77,
            ..Probe::default()
        };
        TencentLog::party_auction_fail(&mut probe, -2, 1234, 5_000_000_000, 3, 4);
        assert_eq!(
            probe.logged,
            vec![(
                69,
                vec![
                    TlogArg::U32(77),
                    TlogArg::I32(-2),
                    TlogArg::I32(1234),
                    TlogArg::I64(5_000_000_000),
                    TlogArg::I32(3),
                    TlogArg::I32(4),
                ]
            )]
        );
    }

    #[test]
    fn wrong_field_kind_is_refused() {
        let mut probe = Probe::default();
        // Offline is `JWWFH`: a wide string in place of the `__int64` is wrong.
        let args = [
            TlogArg::Wide("x".into()),
            TlogArg::Wide("a".into()),
            TlogArg::Wide("b".into()),
            TlogArg::I32(1),
            TlogArg::I32(2),
        ];
        assert!(TencentLog::offline(&mut probe, &args).is_err());
        assert!(probe.logged.is_empty());
    }

    #[test]
    fn call_back_writes_type_17() {
        check_function(TencentLog::call_back, "CallBack", 17, "JWJWFFFJJJWJFFJHFFJJJFJFF");
    }

    #[test]
    fn cancel_task_writes_type_13() {
        check_function(
            TencentLog::cancel_task,
            "CancelTask",
            13,
            "JWHJWFFFJJFWJWJHFFJHFFJJJJFFFJFFF",
        );
    }

    #[test]
    fn complete_mission_step_writes_type_12() {
        check_function(
            TencentLog::complete_mission_step,
            "CompleteMissionStep",
            12,
            "JWHJWFFFJJFWJWJHFFJHFFJJJJFFFJFFF",
        );
    }

    #[test]
    fn compound_item_writes_type_34() {
        check_function(
            TencentLog::compound_item,
            "CompoundItem",
            34,
            "JWJWFFFHFFJHFFJHFFJJJJFFFJFFFFFFFFFF",
        );
    }

    #[test]
    fn destroy_item_writes_type_32() {
        check_function(
            TencentLog::destroy_item,
            "DestroyItem",
            32,
            "JWJWFFFHFFJJJJFFFJFFF",
        );
    }

    #[test]
    fn enchase_equip_writes_type_36() {
        check_function(
            TencentLog::enchase_equip,
            "EnchaseEquip",
            36,
            "JWJWFFFHJJHFJJJFFFJFFHJFFF",
        );
    }

    #[test]
    fn equip_item_writes_type_39() {
        check_function(TencentLog::equip_item, "EquipItem", 39, "JWJWFFFHHFJJJFFFJFFJFF");
    }

    #[test]
    fn fail_mission_step_writes_type_14() {
        check_function(
            TencentLog::fail_mission_step,
            "FailMissionStep",
            14,
            "JWHJWFFFJJFWJWJHFFJHFFJJJJFFFJFFFF",
        );
    }

    #[test]
    fn join_team_writes_type_27() {
        check_function(TencentLog::join_team, "JoinTeam", 27, "JWJWFFFJWFJJJFFFFFF");
    }

    #[test]
    fn kill_mon_writes_type_21() {
        check_function(
            TencentLog::kill_mon,
            "KillMon",
            21,
            "JWJWFFFFFJJFFHHHJFFFFJFHFHJJFJFFJJJFW",
        );
    }

    #[test]
    fn learn_skill_writes_type_23() {
        check_function(
            TencentLog::learn_skill,
            "LearnSkill",
            23,
            "JWJWFFFJFFJFFJFFJJFJFFFFFFFFFFF",
        );
    }

    #[test]
    fn monster_kill_writes_type_7() {
        check_function(TencentLog::monster_kill, "MonsterKill", 7, "JWJWFFFJFFHJFFJJJFF");
    }

    #[test]
    fn monster_killed_writes_type_22() {
        check_function(
            TencentLog::monster_killed,
            "MonsterKilled",
            22,
            "JJJFFHJHFFJFJJFFFW",
        );
    }

    #[test]
    fn npc_trade_writes_type_18() {
        check_function(
            TencentLog::npc_trade,
            "NpcTrade",
            18,
            "JWJWFFFJJJWJFFJHFFJFJJFJFF",
        );
    }

    #[test]
    fn offline_writes_type_4() {
        check_function(TencentLog::offline, "Offline", 4, "JWWFH");
    }

    #[test]
    fn p2p_writes_type_16() {
        check_function(
            TencentLog::p2p,
            "P2P",
            16,
            "JWJWFFFJJFHFFJWJWFFFJJFHFFJHFJJJJFFFJFFJJJFFFJFF",
        );
    }

    #[test]
    fn pickup_item_writes_type_33() {
        check_function(TencentLog::pickup_item, "PickupItem", 33, "JWJWFJFFFHFFJJJJFFJJ");
    }

    #[test]
    fn player_kill_writes_type_8() {
        check_function(
            TencentLog::player_kill,
            "PlayerKill",
            8,
            "JWJWFFFWJWFFFJFFHHFHFFJJJFF",
        );
    }

    #[test]
    fn progress_mission_writes_type_10() {
        check_function(
            TencentLog::progress_mission,
            "ProgressMission",
            10,
            "JWJWFFFJJFWJWJHFFJHFFJJJJFFFJFFFFJJHH",
        );
    }

    #[test]
    fn rcv_mail_writes_type_29() {
        check_function(
            TencentLog::rcv_mail,
            "RcvMail",
            29,
            "JWHWFWFWWWJFFJHFFJJJJJFFFJFF",
        );
    }

    #[test]
    fn repair_equip_writes_type_37() {
        check_function(
            TencentLog::repair_equip,
            "RepairEquip",
            37,
            "JWJWFFFHJFJJWHFFJJJJFFFJFFFFF",
        );
    }

    #[test]
    fn role_level_up_writes_type_6() {
        check_function(
            TencentLog::role_level_up,
            "RoleLevelUp",
            6,
            "JWWJWFFFHHFJJJFFFJFF",
        );
    }

    #[test]
    fn role_login_writes_type_2() {
        check_function(TencentLog::role_login, "RoleLogin", 2, "JWWHJWFHHHJHHHFFFF");
    }

    #[test]
    fn role_logout_writes_type_3() {
        check_function(
            TencentLog::role_logout,
            "RoleLogout",
            3,
            "JWHWHJWFHHHJHHJJJFFFJFFFF",
        );
    }

    #[test]
    fn send_mail_writes_type_28() {
        check_function(
            TencentLog::send_mail,
            "SendMail",
            28,
            "JWWFFWWWJFFJHFFJJJJJJFFFJFF",
        );
    }

    #[test]
    fn store_writes_type_19() {
        check_function(TencentLog::store, "Store", 19, "JWJWFFFJJFJHFFJJJJFFFJFF");
    }

    #[test]
    fn take_out_writes_type_20() {
        check_function(TencentLog::take_out, "TakeOut", 20, "JWJWFFFJJFJHFFJJJJFFFJFF");
    }

    #[test]
    fn task_finished_writes_type_11() {
        check_function(
            TencentLog::task_finished,
            "TaskFinished",
            11,
            "JWHJWFFFJJFWJWJHFFJHFFJJJJFFFJFF",
        );
    }

    #[test]
    fn task_start_writes_type_9() {
        check_function(
            TencentLog::task_start,
            "TaskStart",
            9,
            "JWJWFFFJJFWJWJHFFJHFFJJJJFFFJFFHH",
        );
    }

    #[test]
    fn un_equip_item_writes_type_40() {
        check_function(
            TencentLog::un_equip_item,
            "UnEquipItem",
            40,
            "JWJWFFFHHFJJJFFFJFFJFF",
        );
    }

    #[test]
    fn use_item_writes_type_31() {
        check_function(TencentLog::use_item, "UseItem", 31, "JWJWFFFHFFJJJJFFFJFFF");
    }
}
