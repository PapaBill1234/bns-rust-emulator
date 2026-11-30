//! `Creature.cpp` (lift file `creature_cpp_1.cpp`): the zone enter and leave, the property fetch, the grade
//! tables, the ghost and side tests and the attraction group of `Creature`.
//!
//! LIFT: the functions call `EffectContainer`, `SyncBuffer::Copy`, `Property::set` and `Property::GetPureData`.
//! The crate has no port of them. [`CreatureHost`] is the seam. A test host records each call.

use crate::creature_misc::{CreatureState, creature_check_combat_side_enabled};
use crate::skill_result_context::SkillResult;

/// LIFT: the `EnterReason` values that the lift uses (creature_cpp_1.cpp). The PDB enum is empty in the lift.
pub mod enter_reason {
    /// LIFT: `ENTERREASON_ENTER_WORLD`.
    pub const ENTER_WORLD: i32 = 0;
    /// LIFT: `ENTERREASON_NPC_SPAWN`.
    pub const NPC_SPAWN: i32 = 3;
    /// LIFT: `ENTERREASON_SUMMONED_SPAWN`.
    pub const SUMMONED_SPAWN: i32 = 5;
    /// LIFT: `ENTERREASON_SUMMONED_RESPAWN`.
    pub const SUMMONED_RESPAWN: i32 = 6;
    /// LIFT: `ENTERREASON_MOVE_TO_ARENA`.
    pub const MOVE_TO_ARENA: i32 = 7;
    /// LIFT: `ENTERREASON_RETURN_TO_GAME`.
    pub const RETURN_TO_GAME: i32 = 8;
    /// LIFT: `ENTERREASON_DUEL_BOT_SPAWN`.
    pub const DUEL_BOT_SPAWN: i32 = 9;
}

/// LIFT: the `LeaveReason` values that the lift uses (creature_cpp_1.cpp). The PDB enum is empty in the lift.
pub mod leave_reason {
    /// LIFT: `LEAVEREASON_LEAVE_WORLD`.
    pub const LEAVE_WORLD: i32 = 1;
    /// LIFT: `LEAVEREASON_DECOMPOSE`.
    pub const DECOMPOSE: i32 = 3;
    /// LIFT: `LEAVEREASON_SUMMONED_RESPAWN`.
    pub const SUMMONED_RESPAWN: i32 = 9;
    /// LIFT: `LEAVEREASON_ENTER_ARENA_LOBBY`.
    pub const ENTER_ARENA_LOBBY: i32 = 10;
    /// LIFT: `LEAVEREASON_RETURN_TO_ARENA_LOBBY`.
    pub const RETURN_TO_ARENA_LOBBY: i32 = 11;
    /// LIFT: `LEAVEREASON_RETURN_TO_ARENA_DUNGEON`.
    pub const RETURN_TO_ARENA_DUNGEON: i32 = 19;
}

/// LIFT: `CreatureSide` (creature_cpp_1.cpp). The PDB enum is empty in the lift.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum CreatureSide {
    /// LIFT: `CREATURESIDE_SIDE_FRIEND`.
    Friend = 0,
    /// LIFT: `CREATURESIDE_SIDE_ENEMY`.
    Enemy = 1,
    /// LIFT: `CREATURESIDE_SIDE_NEUTRAL`.
    #[default]
    Neutral = 2,
}

/// LIFT: one sync buffer of a creature (`Prop_buffer[0..3]` and `ExtraCreatureProperty::buffer[0]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropBuffer {
    /// `Prop_buffer[0]`: the db sync property.
    DbSync,
    /// `Prop_buffer[1]`: the broadcast on encounter property.
    BroadcastOnEncounter,
    /// `Prop_buffer[2]`: the broadcast on change property.
    BroadcastOnChange,
    /// `Prop_buffer[3]`: the duel bot diff property.
    DuelBotDiff,
    /// `ExtraCreatureProperty::buffer[0]`: the extra db sync property.
    ExtraDbSync,
}

/// PDB: `EffectContainer` (only the state that the zone functions see).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectContainerState {
    /// The number of calls of `EffectContainer::EnterZone`.
    pub enter_count: u32,
    /// The number of calls of `EffectContainer::LeaveZone`.
    pub leave_count: u32,
}

/// The `Creature` state that the functions of this module use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreatureZoneState {
    /// PDB: `Creature::moveCtx`, the id, the combat side and the property state.
    pub base: CreatureState,
    /// PDB: `Prop.State.z`.
    pub z: i32,
    /// PDB: `Creature::_skillLinkLaserTargetedCount`.
    pub skill_link_laser_targeted_count: i32,
    /// PDB: `Creature::effects`. `None` is a null pointer.
    pub effects: Option<EffectContainerState>,
    /// PDB: `Creature::_extraProp`. `true` when the pointer is not null.
    pub has_extra_prop: bool,
}

/// The fields that the side tests read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreatureSideView {
    /// PDB: `GameObject::Id`.
    pub id: u64,
    /// PDB: `CreatureProperty::__state__::combat_side`.
    pub combat_side: i8,
    /// PDB: `Pc::_partyId`. `None` when the creature is not a pc.
    pub party_id: Option<u64>,
}

/// PDB: `Data::DuelGradeRecord::Key::grade` and `Data::DuelGradeRecord::score`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GradeRecord {
    /// The grade of the record key.
    pub grade: i32,
    /// The lowest score (or reputation) of the grade.
    pub score: i32,
    /// PDB: `Data::BattleFieldGradeRecord::Key::season_type`. `None` for a record without a season type.
    pub season_type: Option<i8>,
}

/// The seam of the `Creature` functions of this module. Each method does the call of the lift and records it.
pub trait CreatureHost {
    /// `GamedConfig::_checkSOLifecycleWithPc`.
    fn check_so_lifecycle_with_pc(&self) -> bool;
    /// `GameDaemon::publisherCode`.
    fn publisher_code(&self) -> i8;
    /// `RuleConfig::_maxStandHeight`.
    fn max_stand_height(&self) -> i32;
    /// `RuleConfig::_battleRoyalFieldPartyModeEnable`.
    fn battle_royal_field_party_mode_enable(&self) -> bool;
    /// `curSize` of the sync buffer. `None` is a null buffer.
    fn sync_cur_size(&self, buffer: PropBuffer) -> Option<i16>;
    /// The `SkillAction` of the current operation: `Some` when the operation is a skill action.
    fn operation_is_skill_action(&self) -> bool;
    /// `SkillAction::ExecuteCounterSkill`.
    fn execute_counter_skill(&mut self, attacker_id: u64, attack_skill: u64) -> bool;
    /// `SkillAction::CheckImmuneSkillResult`.
    fn check_immune_skill_result(&mut self, skill_result: SkillResult) -> bool;
    /// `SyncBuffer::Copy`.
    fn sync_copy(&mut self, buffer: PropBuffer, buffer_size: u16, with_count: bool) -> u16;
    /// `Property::set(110, 0, true, nullptr)`.
    fn reset_money_diff(&mut self) -> bool;
    /// `EffectContainer::FetchList(count, body, size, broadcastTypeFlag)`. The result is the body size.
    fn fetch_effect_list(&mut self, size: u16, broadcast_type_flag: i32) -> u16;
    /// `EffectContainer::GetListSize`.
    fn get_effect_list_size(&mut self) -> u16;
    /// `Property::GetPureData`. The result is (ok, size).
    fn get_pure_data(&mut self, id: u16, room: u16) -> (bool, u16);
    /// `Property::GetPureData` on `_extraProp`. The result is (ok, size).
    fn get_extra_pure_data(&mut self, id: u16, room: u16) -> (bool, u16);
    /// The side view of a creature. `None` is a null pointer.
    fn side_view(&self, who: u64) -> Option<CreatureSideView>;
    /// The master of a summoned (type 2, `Summoned::_master`) or of a duel bot summoned (type 241). `None` is
    /// a null pointer.
    fn master(&self, who: u64) -> Option<u64>;
    /// `Data::<Attraction>Record::group` of the record with the key in the attraction table.
    fn attraction_group(&self, table: i16, key: u64) -> Option<u64>;
    /// `invokeStanceEffects(nullptr, 0)`.
    fn invoke_stance_effects(&mut self);
    /// `EffectContainer::LeaveZone(r, clear)`.
    fn effects_leave_zone(&mut self, reason: i32, clear: bool);
    /// The destructor of `EffectContainer` and the free of the memory.
    fn effects_destroy(&mut self);
    /// `AlertSender::Write`.
    fn alert(&mut self);
}

/// LIFT: `Id >> 48` is the object type (creature_cpp_1.cpp).
fn id_type(id: u64) -> u16 {
    u16::try_from(id >> 48).unwrap_or(u16::MAX)
}

/// PDB: `Creature::EnterZone` (GameDaemon 0x261250).
///
/// With the SO lifecycle flag the effects enter the zone. A pc, an npc, a summoned or a duel bot that enters
/// for a spawn or a return reason gets its stance effects. The move context is reset. `now` is the tick from
/// the daemon start.
pub fn creature_enter_zone(state: &mut CreatureZoneState, host: &mut impl CreatureHost, r: i32, now: i64) {
    if host.check_so_lifecycle_with_pc()
        && let Some(e) = state.effects.as_mut()
    {
        e.enter_count = e.enter_count.wrapping_add(1);
    }
    let stance = match id_type(state.base.id) {
        1 => matches!(
            r,
            enter_reason::ENTER_WORLD | enter_reason::MOVE_TO_ARENA | enter_reason::RETURN_TO_GAME
        ),
        4 => r == enter_reason::NPC_SPAWN,
        2 | 241 => {
            matches!(
                r,
                enter_reason::ENTER_WORLD | enter_reason::SUMMONED_SPAWN | enter_reason::SUMMONED_RESPAWN
            )
        }
        240 => r == enter_reason::DUEL_BOT_SPAWN,
        _ => false,
    };
    if stance {
        host.invoke_stance_effects();
    }
    // The six heights and the run state are set two times in the C++ (here and in `initMoveCtx`).
    state.base.init_move_ctx(now);
}

/// PDB: `Creature::LeaveZone` (GameDaemon 0x261350).
///
/// The effects leave the zone with a clear flag. With the SO lifecycle flag a pc, an npc, a summoned (4
/// reasons) and a duel bot also destroy the effects. The laser target count is 0 at the end.
pub fn creature_leave_zone(state: &mut CreatureZoneState, host: &mut impl CreatureHost, r: i32) {
    let ty = id_type(state.base.id);
    if let Some(e) = state.effects.as_mut() {
        let pc_clear = matches!(
            r,
            leave_reason::LEAVE_WORLD
                | leave_reason::ENTER_ARENA_LOBBY
                | leave_reason::RETURN_TO_ARENA_LOBBY
                | leave_reason::RETURN_TO_ARENA_DUNGEON
        );
        let clear = match ty {
            1 => pc_clear,
            4 | 240 | 241 => true,
            2 => matches!(
                r,
                leave_reason::LEAVE_WORLD
                    | leave_reason::ENTER_ARENA_LOBBY
                    | leave_reason::RETURN_TO_ARENA_LOBBY
                    | leave_reason::DECOMPOSE
                    | leave_reason::SUMMONED_RESPAWN
                    | leave_reason::RETURN_TO_ARENA_DUNGEON
            ),
            _ => false,
        };
        e.leave_count = e.leave_count.wrapping_add(1);
        host.effects_leave_zone(r, clear);
        let destroy = match ty {
            1 => pc_clear,
            4 => true,
            2 => pc_clear,
            240 => true,
            _ => false,
        };
        if host.check_so_lifecycle_with_pc() && destroy {
            host.effects_destroy();
            state.effects = None;
        }
    }
    state.skill_link_laser_targeted_count = 0;
}

/// The shared part of the `Fetch*Property` functions: `curSize > bufferSize` gives `too_big`, else the copy.
fn fetch_sync(
    host: &mut impl CreatureHost,
    buffer: PropBuffer,
    buffer_size: u16,
    too_big: u16,
    with_count: bool,
) -> u16 {
    // The C++ compares a short with an unsigned short. Both go to int.
    let too_big_now = match host.sync_cur_size(buffer) {
        Some(cur) => i32::from(cur) > i32::from(buffer_size),
        None => true,
    };
    if too_big_now {
        return too_big;
    }
    host.sync_copy(buffer, buffer_size, with_count)
}

/// PDB: `Creature::FetchBroadcastOnEncounterProperty` (GameDaemon 0x2614c0).
pub fn creature_fetch_broadcast_on_encounter_property(host: &mut impl CreatureHost, buffer_size: u16) -> u16 {
    fetch_sync(host, PropBuffer::BroadcastOnEncounter, buffer_size, 0, false)
}

/// PDB: `Creature::FetchBroadcastOnChangeProperty` (GameDaemon 0x261520).
pub fn creature_fetch_broadcast_on_change_property(host: &mut impl CreatureHost, buffer_size: u16) -> u16 {
    fetch_sync(host, PropBuffer::BroadcastOnChange, buffer_size, 0, false)
}

/// PDB: `Creature::FetchDbSyncProperty` (GameDaemon 0x261580). It resets the money diff (field 110) after
/// the copy. A failed reset writes the error line.
pub fn creature_fetch_db_sync_property(host: &mut impl CreatureHost, buffer_size: u16) -> u16 {
    let size = fetch_sync(host, PropBuffer::DbSync, buffer_size, 0xFFFF, true);
    if !host.reset_money_diff() {
        tracing::error!("[creature], failed to rest money diff");
    }
    size
}

/// PDB: `Creature::FetchExtraDbSyncProperty` (GameDaemon 0x2616b0).
///
/// Publisher code 1 gives 0. A null extra property gives the crash alert and 0.
pub fn creature_fetch_extra_db_sync_property(
    state: &CreatureZoneState,
    host: &mut impl CreatureHost,
    buffer_size: u16,
) -> u16 {
    if host.publisher_code() == 1 {
        return 0;
    }
    if !state.has_extra_prop {
        tracing::error!("== CRASH == [creature], FetchExtraDbSyncProperty(); _extraProp NULL");
        host.alert();
        return 0;
    }
    fetch_sync(host, PropBuffer::ExtraDbSync, buffer_size, 0xFFFF, true)
}

/// PDB: `Creature::FetchEffectList` (GameDaemon 0x2617a0). The list starts with its count (`short`).
pub fn creature_fetch_effect_list(
    state: &CreatureZoneState,
    host: &mut impl CreatureHost,
    buffer_size: u16,
    broadcast_type_flag: i32,
) -> u16 {
    let Some(_) = state.effects else {
        tracing::error!("== CRASH == [creature], cannot fetch effect list; effects is NULL");
        host.alert();
        return 0;
    };
    // PARITY: `bufferSize - 2` on an unsigned short that is less than 2 wraps in the C++ (0xFFFF).
    let size = host.fetch_effect_list(buffer_size.wrapping_sub(2), broadcast_type_flag);
    // BUG: 0x2617a0: `size == -1` on an unsigned short is never true. The owner-null check is dead. Kept.
    size.wrapping_add(2)
}

/// PDB: `Creature::GetEffectListSize` (GameDaemon 0x2618b0). The size includes the count (`short`).
pub fn creature_get_effect_list_size(state: &CreatureZoneState, host: &mut impl CreatureHost) -> u16 {
    let Some(_) = state.effects else {
        tracing::error!("== CRASH == [creature], cannot fetch effect list size; effects is NULL");
        host.alert();
        return 0;
    };
    host.get_effect_list_size().wrapping_add(2)
}

/// PDB: `Creature::FetchDuelBotDiffProperty` (GameDaemon 0x261a10). The body starts with its size (`short`).
pub fn creature_fetch_duel_bot_diff_property(host: &mut impl CreatureHost, buffer_size: u16) -> u16 {
    let Some(cur) = host.sync_cur_size(PropBuffer::DuelBotDiff) else {
        return 0xFFFF;
    };
    if i32::from(buffer_size) < i32::from(cur) {
        return 0xFFFF;
    }
    if cur == 0 {
        return 0;
    }
    // PARITY: the C++ passes `bufferSize` (not `bufferSize - 2`) to the copy.
    let size = host.sync_copy(PropBuffer::DuelBotDiff, buffer_size, true);
    size.wrapping_add(2)
}

/// LIFT: 10 is the field id end of `ExtraCreatureProperty` for publisher codes 2 to 8.
const EXTRA_CREATURE_PROPERTY_FIELD_END: u16 = 10;

/// PDB: `Creature::FetchAllExtraProperty` (GameDaemon 0x261b30).
///
/// Publisher code 1 gives 0. Publisher codes 2 to 8 read the fields 1 to 9 of the extra property. The other
/// codes read no field. A null extra property gives the crash alert and 0.
pub fn creature_fetch_all_extra_property(
    state: &CreatureZoneState,
    host: &mut impl CreatureHost,
    buffer_size: u16,
) -> u16 {
    let publisher_code = host.publisher_code();
    let max_id;
    if publisher_code != 1 {
        max_id = if publisher_code <= 1 || publisher_code > 8 {
            0
        } else {
            EXTRA_CREATURE_PROPERTY_FIELD_END
        };
        if !state.has_extra_prop {
            tracing::error!("== CRASH == [creature], FetchAllExtraProperty(); _extraProp NULL");
            host.alert();
            return 0;
        }
    } else {
        max_id = 0;
    }
    fetch_all_generic(buffer_size, max_id, |id, room| host.get_extra_pure_data(id, room))
}

/// The loop of `FetchAllExtraProperty`: each field that fits goes into the buffer. A field that does not
/// fit stops the function with 0.
fn fetch_all_generic(buffer_size: u16, max_id: u16, mut get: impl FnMut(u16, u16) -> (bool, u16)) -> u16 {
    let mut offset: u32 = 0;
    for id in 1..max_id {
        // LIFT: a negative difference is a very large number in the C++.
        let room = u16::try_from(u32::from(buffer_size).wrapping_sub(offset)).unwrap_or(u16::MAX);
        let (ok, size) = get(id, room);
        if ok {
            offset = offset.wrapping_add(u32::from(size));
        } else if size > 0 {
            return 0;
        }
    }
    u16::try_from(offset & 0xFFFF).unwrap_or(0)
}

/// PDB: `Creature::IsInTheAir` (GameDaemon 0x261c40).
///
/// `floor` is `moveCtx.cell.floor`. The fall, glide, boost and dive states compare the height with the
/// stand height of the rule config.
pub fn creature_is_in_the_air(state: &CreatureZoneState, host: &mut impl CreatureHost, floor: i32) -> bool {
    match state.base.move_ctx.state {
        0 | 1 | 3 | 4 | 6 | 8 | 13 | 15 | 16 => false,
        2 | 5 | 7 | 9 | 10 | 14 => {
            if state.z - floor < host.max_stand_height() {
                tracing::debug!("[creature], is in floor");
                false
            } else {
                tracing::debug!("[creature], is in air");
                true
            }
        }
        11 | 12 => true,
        _ => {
            tracing::error!("== CRASH == [move], check missing move type");
            host.alert();
            false
        }
    }
}

/// The shared test: the current operation is a `SkillAction`.
fn skill_action_ok(host: &impl CreatureHost) -> bool {
    host.operation_is_skill_action()
}

/// PDB: `Creature::ExecuteCounterSkill` (GameDaemon 0x261fb0).
pub fn creature_execute_counter_skill(
    host: &mut impl CreatureHost,
    attacker_id: u64,
    attack_skill: u64,
) -> bool {
    if !skill_action_ok(host) {
        return false;
    }
    host.execute_counter_skill(attacker_id, attack_skill)
}

/// PDB: `Creature::CheckImmuneSkillResult` (GameDaemon 0x262050).
pub fn creature_check_immune_skill_result(host: &mut impl CreatureHost, skill_result: SkillResult) -> bool {
    if !skill_action_ok(host) {
        return false;
    }
    host.check_immune_skill_result(skill_result)
}

/// PDB: `Creature::GetZoneAttractionGroup` (GameDaemon 0x262e30).
///
/// `attraction` is the attraction table and key of the zone record. The tables 14, 23, 31, 35, 37, 61, 68,
/// 71, 74, 82, 87, 100, 131, 157, 165, 170, 187, 208, 232 and 236 give the group of the record. The other
/// tables and a missing zone give 0.
pub fn creature_get_zone_attraction_group(host: &impl CreatureHost, attraction: Option<(i16, u64)>) -> u64 {
    let Some((table, key)) = attraction else {
        return 0;
    };
    if !matches!(
        table,
        14 | 23
            | 31
            | 35
            | 37
            | 61
            | 68
            | 71
            | 74
            | 82
            | 87
            | 100
            | 131
            | 157
            | 165
            | 170
            | 187
            | 208
            | 232
            | 236
    ) {
        return 0;
    }
    host.attraction_group(table, key).unwrap_or(0)
}

/// PDB: `Creature::GetDuelGrade` (GameDaemon 0x263790). The records are in the order of table 72.
pub fn creature_get_duel_grade(records: &[GradeRecord], duel_rating_score: i32) -> i32 {
    grade_search(records, duel_rating_score, None)
}

/// PDB: `Creature::GetBattleFieldGrade` (GameDaemon 0x263870). The records are in the order of table 13.
pub fn creature_get_battle_field_grade(
    records: &[GradeRecord],
    season_contents_type: i8,
    rating_score: i32,
) -> i32 {
    grade_search(records, rating_score, Some(season_contents_type))
}

/// PDB: `Creature::GetFactionLevel` (GameDaemon 0x263960). The records are in the order of table 84.
pub fn creature_get_faction_level(records: &[GradeRecord], faction_reputation: i32) -> i32 {
    grade_search(records, faction_reputation, None)
}

/// The loop that the three grade functions share. `season` is `None` for the tables without a season type.
fn grade_search(records: &[GradeRecord], value: i32, season: Option<i8>) -> i32 {
    let mut grade = 1;
    for record in records {
        if season.is_some() && record.season_type != season {
            continue;
        }
        grade = record.grade;
        if value < record.score {
            return grade - 1;
        }
    }
    grade
}

/// The ghost test that both `CanSeeGhost` functions share.
fn can_see_ghost(myself: i8, target: i8) -> bool {
    match myself {
        0 => !matches!(target, 1 | 3),
        1 => !matches!(target, 0 | 3),
        3 => !matches!(target, 0 | 1),
        _ => true,
    }
}

/// PDB: `Creature::CanSeeGhost(Creature*, Creature*)` (GameDaemon 0x263dc0).
///
/// The arguments are the `ghost_type` of the two creatures. `None` is a null pointer.
pub fn creature_can_see_ghost(myself: Option<i8>, target: Option<i8>) -> bool {
    let (Some(myself), Some(target)) = (myself, target) else {
        return false;
    };
    can_see_ghost(myself, target)
}

/// PDB: `Creature::CanSeeGhost(Creature*, Data::NpcRecordPtr&)` (GameDaemon 0x263e20).
///
/// `record_ghost_type` is `Data::NpcRecord::ghost_type`. `None` is a null record.
pub fn creature_can_see_ghost_record(myself: Option<i8>, record_ghost_type: Option<i8>) -> bool {
    let (Some(myself), Some(target)) = (myself, record_ghost_type) else {
        return false;
    };
    can_see_ghost(myself, target)
}

/// PDB: `Creature::CheckSideByCombatSide` (GameDaemon 0x264090).
///
/// A null argument gives neutral. Side 5 is neutral. Side 4 on one side is neutral. Two sides 6 give enemy,
/// or friend in the battle royal party mode for two pcs in one party. Else the sides must differ for enemy.
pub fn creature_check_side_by_combat_side(
    host: &impl CreatureHost,
    myself: Option<CreatureSideView>,
    target: Option<CreatureSideView>,
) -> CreatureSide {
    let (Some(myself), Some(target)) = (myself, target) else {
        return CreatureSide::Neutral;
    };
    let my_side = myself.combat_side;
    if my_side == 5 {
        return CreatureSide::Neutral;
    }
    let target_side = target.combat_side;
    if target_side == 5 || my_side == 4 || target_side == 4 {
        return CreatureSide::Neutral;
    }
    if my_side == 6 && target_side == 6 {
        if host.battle_royal_field_party_mode_enable() && id_type(myself.id) == 1 && id_type(target.id) == 1 {
            let party_id = myself.party_id.unwrap_or(0);
            if party_id != 0 && party_id == target.party_id.unwrap_or(0) {
                return CreatureSide::Friend;
            }
        }
        return CreatureSide::Enemy;
    }
    if my_side != target_side {
        CreatureSide::Enemy
    } else {
        CreatureSide::Friend
    }
}

/// PDB: `Creature::IsSamePartyAndCombatSide` (GameDaemon 0x264130).
///
/// The owner of a summoned is its master. Two duel bots are the same when they are one object. Two pcs with
/// no party are the same when they are one object. Two pcs in a party are the same when the party ids are
/// equal and the combat sides are not enemies.
pub fn creature_is_same_party_and_combat_side(
    host: &impl CreatureHost,
    myself: Option<u64>,
    target: Option<u64>,
) -> bool {
    // BUG(fixed): 0x264130: the C++ reads `Id` of a null argument and stops the daemon. Fix: return false.
    // Client sees: same (the C++ gave no result before the fault).
    let (Some(myself), Some(target)) = (myself, target) else {
        return false;
    };
    let (Some(me), Some(other)) = (creature_owner_id(host, myself), creature_owner_id(host, target)) else {
        return false;
    };
    let Some(me_view) = host.side_view(me) else {
        return false;
    };
    let Some(other_view) = host.side_view(other) else {
        return false;
    };
    let (me_ty, other_ty) = (id_type(me_view.id), id_type(other_view.id));
    if me_ty == 240 && other_ty == 240 {
        return me == other;
    }
    if me_ty != 1 || other_ty != 1 {
        return false;
    }
    let party_id = me_view.party_id.unwrap_or(0);
    if party_id == 0 {
        return me == other;
    }
    let enabled = creature_check_combat_side_enabled(
        Some(&view_state(me_view.combat_side)),
        Some(&view_state(other_view.combat_side)),
    );
    let side = creature_check_side_by_combat_side(host, Some(me_view), Some(other_view));
    if enabled && side != CreatureSide::Friend {
        return false;
    }
    party_id == other_view.party_id.unwrap_or(0)
}

/// A `CreatureState` with only the combat side, for `creature_check_combat_side_enabled`.
fn view_state(combat_side: i8) -> CreatureState {
    CreatureState {
        combat_side,
        ..CreatureState::default()
    }
}

/// The inlined `CreatureOwner` helper of the lift (no RVA).
// LIFT: no PDB name. The original inlines this owner look-up.
pub fn creature_owner_id(host: &impl CreatureHost, who: u64) -> Option<u64> {
    match id_type(who) {
        2 | 241 => host.master(who).or(Some(who)),
        _ => Some(who),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const REASON: fn(i32) -> i32 = |r| r;

    /// A map from the pairs.
    fn map<K, V>(pairs: &[(K, V)]) -> HashMap<K, V>
    where
        K: Copy + Eq + std::hash::Hash,
        V: Copy,
    {
        pairs.iter().copied().collect()
    }

    /// A test host with the values that the functions read and the list of the calls.
    #[derive(Default)]
    struct Recorder {
        so_lifecycle: bool,
        publisher_code: i8,
        max_stand_height: i32,
        br_party_mode: bool,
        cur_size: HashMap<PropBuffer, Option<i16>>,
        copy_result: u16,
        reset_ok: bool,
        skill_action: bool,
        fetch_result: u16,
        list_size: u16,
        pure_data: HashMap<u16, (bool, u16)>,
        extra_pure_data: HashMap<u16, (bool, u16)>,
        views: HashMap<u64, CreatureSideView>,
        masters: HashMap<u64, Option<u64>>,
        attraction: HashMap<(i16, u64), u64>,
        calls: Vec<String>,
    }

    impl Recorder {
        fn with_cur(buffer: PropBuffer, cur: i16) -> Self {
            let mut r = Recorder::default();
            r.cur_size.insert(buffer, Some(cur));
            r
        }
    }

    impl CreatureHost for Recorder {
        fn check_so_lifecycle_with_pc(&self) -> bool {
            self.so_lifecycle
        }
        fn publisher_code(&self) -> i8 {
            self.publisher_code
        }
        fn max_stand_height(&self) -> i32 {
            self.max_stand_height
        }
        fn battle_royal_field_party_mode_enable(&self) -> bool {
            self.br_party_mode
        }
        fn sync_cur_size(&self, buffer: PropBuffer) -> Option<i16> {
            self.cur_size.get(&buffer).copied().flatten()
        }
        fn operation_is_skill_action(&self) -> bool {
            self.skill_action
        }
        fn execute_counter_skill(&mut self, attacker_id: u64, attack_skill: u64) -> bool {
            self.calls
                .push(format!("counter {attacker_id:x} {attack_skill:x}"));
            true
        }
        fn check_immune_skill_result(&mut self, skill_result: SkillResult) -> bool {
            self.calls.push(format!("immune {}", skill_result.0));
            true
        }
        fn sync_copy(&mut self, buffer: PropBuffer, buffer_size: u16, with_count: bool) -> u16 {
            self.calls
                .push(format!("copy {buffer:?} {buffer_size} {with_count}"));
            self.copy_result
        }
        fn reset_money_diff(&mut self) -> bool {
            self.calls.push("reset".to_owned());
            self.reset_ok
        }
        fn fetch_effect_list(&mut self, size: u16, broadcast_type_flag: i32) -> u16 {
            self.calls.push(format!("fetch {size} {broadcast_type_flag}"));
            self.fetch_result
        }
        fn get_effect_list_size(&mut self) -> u16 {
            self.calls.push("list_size".to_owned());
            self.list_size
        }
        fn get_pure_data(&mut self, id: u16, room: u16) -> (bool, u16) {
            self.calls.push(format!("pure {id} {room}"));
            self.pure_data.get(&id).copied().unwrap_or((true, 0))
        }
        fn get_extra_pure_data(&mut self, id: u16, room: u16) -> (bool, u16) {
            self.calls.push(format!("extra {id} {room}"));
            self.extra_pure_data.get(&id).copied().unwrap_or((true, 0))
        }
        fn side_view(&self, who: u64) -> Option<CreatureSideView> {
            self.views.get(&who).copied()
        }
        fn master(&self, who: u64) -> Option<u64> {
            self.masters.get(&who).copied().flatten()
        }
        fn attraction_group(&self, table: i16, key: u64) -> Option<u64> {
            self.attraction.get(&(table, key)).copied()
        }
        fn invoke_stance_effects(&mut self) {
            self.calls.push("stance".to_owned());
        }
        fn effects_leave_zone(&mut self, reason: i32, clear: bool) {
            self.calls.push(format!("leave {reason} {clear}"));
        }
        fn effects_destroy(&mut self) {
            self.calls.push("destroy".to_owned());
        }
        fn alert(&mut self) {
            self.calls.push("alert".to_owned());
        }
    }

    fn state(ty: u16) -> CreatureZoneState {
        CreatureZoneState {
            base: CreatureState {
                id: u64::from(ty) << 48 | 1,
                ..Default::default()
            },
            effects: Some(EffectContainerState::default()),
            has_extra_prop: true,
            ..Default::default()
        }
    }

    #[test]
    fn creature_enter_zone_stance_and_effects() {
        // (type, reason, stance effects)
        for (ty, reason, want) in [
            (1u16, REASON(enter_reason::ENTER_WORLD), true),
            (1, enter_reason::MOVE_TO_ARENA, true),
            (1, enter_reason::RETURN_TO_GAME, true),
            (1, enter_reason::NPC_SPAWN, false),
            (4, enter_reason::NPC_SPAWN, true),
            (4, enter_reason::ENTER_WORLD, false),
            (2, enter_reason::ENTER_WORLD, true),
            (2, enter_reason::SUMMONED_SPAWN, true),
            (2, enter_reason::SUMMONED_RESPAWN, true),
            (2, enter_reason::RETURN_TO_GAME, false),
            (240, enter_reason::DUEL_BOT_SPAWN, true),
            (240, enter_reason::ENTER_WORLD, false),
            (241, enter_reason::SUMMONED_RESPAWN, true),
            (241, enter_reason::DUEL_BOT_SPAWN, false),
            (3, enter_reason::ENTER_WORLD, false),
        ] {
            let mut h = Recorder {
                so_lifecycle: true,
                ..Default::default()
            };
            let mut s = state(ty);
            s.base.move_ctx.state = 7;
            s.base.move_ctx.hyper_energy_point = 5;
            creature_enter_zone(&mut s, &mut h, reason, 42);
            assert_eq!(
                h.calls,
                if want { vec!["stance".to_owned()] } else { vec![] },
                "type {ty} reason {reason}"
            );
            assert_eq!(s.effects.map(|e| e.enter_count), Some(1));
            assert_eq!(s.base.move_ctx.state, 0);
            assert_eq!(s.base.move_ctx.fall_start_z, -32_000);
            assert_eq!(s.base.move_ctx.jump_top_z, -32_000);
            assert_eq!(s.base.move_ctx.last_hyper_move_time, 42);
            // A non-pc loses its hyper energy.
            assert_eq!(s.base.move_ctx.hyper_energy_point, if ty == 1 { 5 } else { 0 });
        }
        // No SO lifecycle: the effects do not enter.
        let mut h = Recorder::default();
        let mut s = state(1);
        creature_enter_zone(&mut s, &mut h, enter_reason::ENTER_WORLD, 1);
        assert_eq!(s.effects.map(|e| e.enter_count), Some(0));
        assert_eq!(h.calls, ["stance"]);
        // No effects container.
        let mut h = Recorder {
            so_lifecycle: true,
            ..Default::default()
        };
        let mut s = state(3);
        s.effects = None;
        creature_enter_zone(&mut s, &mut h, enter_reason::ENTER_WORLD, 1);
        assert!(h.calls.is_empty());
    }

    #[test]
    fn creature_leave_zone_clear_and_destroy() {
        // (type, reason, clear, destroy)
        for (ty, reason, clear, destroy) in [
            (1u16, REASON(leave_reason::LEAVE_WORLD), true, true),
            (1, leave_reason::ENTER_ARENA_LOBBY, true, true),
            (1, leave_reason::RETURN_TO_ARENA_LOBBY, true, true),
            (1, leave_reason::RETURN_TO_ARENA_DUNGEON, true, true),
            (1, leave_reason::DECOMPOSE, false, false),
            (4, 0, true, true),
            (2, leave_reason::DECOMPOSE, true, false),
            (2, leave_reason::SUMMONED_RESPAWN, true, false),
            (2, leave_reason::LEAVE_WORLD, true, true),
            (2, 0, false, false),
            (240, 0, true, true),
            (241, 0, true, false),
            (3, 0, false, false),
        ] {
            let mut h = Recorder {
                so_lifecycle: true,
                ..Default::default()
            };
            let mut s = state(ty);
            s.skill_link_laser_targeted_count = 4;
            creature_leave_zone(&mut s, &mut h, reason);
            let mut want = vec![format!("leave {reason} {clear}")];
            if destroy {
                want.push("destroy".to_owned());
            }
            assert_eq!(h.calls, want, "type {ty} reason {reason}");
            assert_eq!(s.effects.is_some(), !destroy);
            assert_eq!(s.skill_link_laser_targeted_count, 0);
        }
        // No SO lifecycle: no destroy.
        let mut h = Recorder::default();
        let mut s = state(4);
        creature_leave_zone(&mut s, &mut h, 0);
        assert_eq!(h.calls, ["leave 0 true"]);
        assert!(s.effects.is_some());
        // No effects: only the count is reset.
        let mut h = Recorder {
            so_lifecycle: true,
            ..Default::default()
        };
        let mut s = state(1);
        s.effects = None;
        s.skill_link_laser_targeted_count = 4;
        creature_leave_zone(&mut s, &mut h, leave_reason::LEAVE_WORLD);
        assert!(h.calls.is_empty());
        assert_eq!(s.skill_link_laser_targeted_count, 0);
    }

    #[test]
    fn fetch_broadcast_properties() {
        for (run, buffer) in [
            (
                creature_fetch_broadcast_on_encounter_property as fn(&mut Recorder, u16) -> u16,
                PropBuffer::BroadcastOnEncounter,
            ),
            (
                creature_fetch_broadcast_on_change_property,
                PropBuffer::BroadcastOnChange,
            ),
        ] {
            let mut h = Recorder {
                copy_result: 40,
                ..Recorder::with_cur(buffer, 40)
            };
            assert_eq!(run(&mut h, 40), 40);
            assert_eq!(h.calls, [format!("copy {buffer:?} 40 false")]);
            let mut h = Recorder::with_cur(buffer, 41);
            assert_eq!(run(&mut h, 40), 0);
            assert!(h.calls.is_empty());
            // No buffer (null pointer in the C++).
            let mut h = Recorder::default();
            assert_eq!(run(&mut h, 40), 0);
        }
    }

    #[test]
    fn creature_fetch_db_sync_property() {
        let mut h = Recorder {
            copy_result: 12,
            reset_ok: true,
            ..Recorder::with_cur(PropBuffer::DbSync, 20)
        };
        assert_eq!(super::creature_fetch_db_sync_property(&mut h, 20), 12);
        assert_eq!(h.calls, ["copy DbSync 20 true", "reset"]);
        let mut h = Recorder {
            reset_ok: false,
            ..Recorder::with_cur(PropBuffer::DbSync, 21)
        };
        assert_eq!(super::creature_fetch_db_sync_property(&mut h, 20), 0xFFFF);
        assert_eq!(h.calls, ["reset"]);
    }

    #[test]
    fn creature_fetch_extra_db_sync_property() {
        let mut h = Recorder {
            publisher_code: 1,
            ..Recorder::with_cur(PropBuffer::ExtraDbSync, 4)
        };
        let s = CreatureZoneState::default();
        assert_eq!(super::creature_fetch_extra_db_sync_property(&s, &mut h, 20), 0);
        assert!(h.calls.is_empty());
        let mut h = Recorder {
            copy_result: 6,
            ..Recorder::with_cur(PropBuffer::ExtraDbSync, 4)
        };
        assert_eq!(
            super::creature_fetch_extra_db_sync_property(&state(1), &mut h, 20),
            6
        );
        assert_eq!(h.calls, ["copy ExtraDbSync 20 true"]);
        let mut h = Recorder::with_cur(PropBuffer::ExtraDbSync, 21);
        assert_eq!(
            super::creature_fetch_extra_db_sync_property(&state(1), &mut h, 20),
            0xFFFF
        );
        assert!(h.calls.is_empty());
        let mut h = Recorder::default();
        let s = CreatureZoneState {
            has_extra_prop: false,
            ..Default::default()
        };
        assert_eq!(super::creature_fetch_extra_db_sync_property(&s, &mut h, 20), 0);
        assert_eq!(h.calls, ["alert"]);
    }

    #[test]
    fn creature_fetch_effect_list_and_size() {
        let mut h = Recorder {
            fetch_result: 30,
            ..Default::default()
        };
        assert_eq!(creature_fetch_effect_list(&state(1), &mut h, 100, 3), 32);
        assert_eq!(h.calls, ["fetch 98 3"]);
        // bufferSize 1 wraps in the C++.
        let mut h = Recorder {
            fetch_result: 1,
            ..Default::default()
        };
        assert_eq!(creature_fetch_effect_list(&state(1), &mut h, 1, 0), 3);
        assert_eq!(h.calls, ["fetch 65535 0"]);
        // No effects.
        let mut h = Recorder::default();
        let s = CreatureZoneState::default();
        assert_eq!(creature_fetch_effect_list(&s, &mut h, 100, 0), 0);
        assert_eq!(h.calls, ["alert"]);

        let mut h = Recorder {
            list_size: 30,
            ..Default::default()
        };
        assert_eq!(creature_get_effect_list_size(&state(1), &mut h), 32);
        assert_eq!(h.calls, ["list_size"]);
        let mut h = Recorder::default();
        assert_eq!(
            creature_get_effect_list_size(&CreatureZoneState::default(), &mut h),
            0
        );
        assert_eq!(h.calls, ["alert"]);
    }

    #[test]
    fn creature_fetch_duel_bot_diff_property() {
        let mut h = Recorder {
            copy_result: 8,
            ..Recorder::with_cur(PropBuffer::DuelBotDiff, 8)
        };
        assert_eq!(super::creature_fetch_duel_bot_diff_property(&mut h, 20), 10);
        assert_eq!(h.calls, ["copy DuelBotDiff 20 true"]);
        let mut h = Recorder::with_cur(PropBuffer::DuelBotDiff, 21);
        assert_eq!(super::creature_fetch_duel_bot_diff_property(&mut h, 20), 0xFFFF);
        let mut h = Recorder::with_cur(PropBuffer::DuelBotDiff, 0);
        assert_eq!(super::creature_fetch_duel_bot_diff_property(&mut h, 20), 0);
        assert!(h.calls.is_empty());
        let mut h = Recorder::default();
        assert_eq!(super::creature_fetch_duel_bot_diff_property(&mut h, 20), 0xFFFF);
    }

    #[test]
    fn creature_fetch_all_extra_property() {
        // Publisher code 1 reads no field.
        let mut h = Recorder {
            publisher_code: 1,
            ..Default::default()
        };
        assert_eq!(
            super::creature_fetch_all_extra_property(&state(1), &mut h, 100),
            0
        );
        assert!(h.calls.is_empty());
        // Codes out of 2 to 8 read no field. The null extra property check stays.
        for code in [-1, 0, 9] {
            let mut h = Recorder {
                publisher_code: code,
                ..Default::default()
            };
            assert_eq!(
                super::creature_fetch_all_extra_property(&state(1), &mut h, 100),
                0
            );
            assert!(h.calls.is_empty());
        }
        // Codes 2 to 8 read the fields 1 to 9.
        for code in [2, 5, 8] {
            let mut h = Recorder {
                publisher_code: code,
                extra_pure_data: map(&[(1, (true, 4)), (2, (true, 6)), (5, (false, 0))]),
                ..Default::default()
            };
            assert_eq!(
                super::creature_fetch_all_extra_property(&state(1), &mut h, 100),
                10
            );
            let want: Vec<String> = (1..10)
                .map(|id| {
                    let room = match id {
                        1 => 100,
                        2 => 96,
                        _ => 90,
                    };
                    format!("extra {id} {room}")
                })
                .collect();
            assert_eq!(h.calls, want);
        }
        // A field that does not fit stops with 0.
        let mut h = Recorder {
            publisher_code: 3,
            extra_pure_data: map(&[(1, (true, 90)), (2, (false, 20))]),
            ..Default::default()
        };
        assert_eq!(
            super::creature_fetch_all_extra_property(&state(1), &mut h, 100),
            0
        );
        assert_eq!(h.calls, ["extra 1 100", "extra 2 10"]);
        // A null extra property alerts.
        let mut h = Recorder {
            publisher_code: 3,
            ..Default::default()
        };
        let s = CreatureZoneState {
            has_extra_prop: false,
            ..Default::default()
        };
        assert_eq!(super::creature_fetch_all_extra_property(&s, &mut h, 100), 0);
        assert_eq!(h.calls, ["alert"]);
    }

    #[test]
    fn creature_is_in_the_air_states() {
        let mut h = Recorder {
            max_stand_height: 100,
            ..Default::default()
        };
        let mut s = state(1);
        s.z = 500;
        for ground in [0, 1, 3, 4, 6, 8, 13, 15, 16] {
            s.base.move_ctx.state = ground;
            assert!(!creature_is_in_the_air(&s, &mut h, 0), "state {ground}");
        }
        for air in [11, 12] {
            s.base.move_ctx.state = air;
            assert!(creature_is_in_the_air(&s, &mut h, 0), "state {air}");
        }
        for fall in [2, 5, 7, 9, 10, 14] {
            s.base.move_ctx.state = fall;
            assert!(!creature_is_in_the_air(&s, &mut h, 401), "state {fall} floor");
            assert!(creature_is_in_the_air(&s, &mut h, 400), "state {fall} air");
        }
        assert!(h.calls.is_empty());
        // An unknown state alerts.
        s.base.move_ctx.state = 99;
        assert!(!creature_is_in_the_air(&s, &mut h, 0));
        assert_eq!(h.calls, ["alert"]);
    }

    #[test]
    fn counter_skill_and_immune_result() {
        let mut h = Recorder::default();
        assert!(!creature_execute_counter_skill(&mut h, 1, 2));
        assert!(!creature_check_immune_skill_result(&mut h, SkillResult(1)));
        assert!(h.calls.is_empty());
        let mut h = Recorder {
            skill_action: true,
            ..Default::default()
        };
        assert!(creature_execute_counter_skill(&mut h, 0x11, 0x22));
        assert!(creature_check_immune_skill_result(&mut h, SkillResult(5)));
        assert_eq!(h.calls, ["counter 11 22", "immune 5"]);
    }

    #[test]
    fn creature_get_zone_attraction_group_tables() {
        let mut h = Recorder {
            attraction: map(&[((14, 7), 99), ((236, 7), 5)]),
            ..Default::default()
        };
        assert_eq!(creature_get_zone_attraction_group(&h, Some((14, 7))), 99);
        assert_eq!(creature_get_zone_attraction_group(&h, Some((236, 7))), 5);
        assert_eq!(creature_get_zone_attraction_group(&h, Some((15, 7))), 0);
        assert_eq!(creature_get_zone_attraction_group(&h, Some((14, 8))), 0);
        assert_eq!(creature_get_zone_attraction_group(&h, None), 0);
        for table in [
            14, 23, 31, 35, 37, 61, 68, 71, 74, 82, 87, 100, 131, 157, 165, 170, 187, 208, 232, 236,
        ] {
            h.attraction.insert((table, 1), 3);
            assert_eq!(creature_get_zone_attraction_group(&h, Some((table, 1))), 3);
        }
    }

    #[test]
    fn grade_tables() {
        let duel = [
            GradeRecord {
                grade: 1,
                score: 0,
                season_type: None,
            },
            GradeRecord {
                grade: 2,
                score: 1100,
                season_type: None,
            },
            GradeRecord {
                grade: 3,
                score: 1300,
                season_type: None,
            },
        ];
        assert_eq!(creature_get_duel_grade(&duel, -5), 0);
        assert_eq!(creature_get_duel_grade(&duel, 0), 1);
        assert_eq!(creature_get_duel_grade(&duel, 1099), 1);
        assert_eq!(creature_get_duel_grade(&duel, 1100), 2);
        assert_eq!(creature_get_duel_grade(&duel, 1299), 2);
        assert_eq!(creature_get_duel_grade(&duel, 1300), 3);
        assert_eq!(creature_get_duel_grade(&duel[1..], 1200), 2);
        assert_eq!(creature_get_duel_grade(&[], 1200), 1);
        assert_eq!(creature_get_faction_level(&duel, 1200), 2);
        let battle = [
            GradeRecord {
                grade: 1,
                score: 0,
                season_type: Some(3),
            },
            GradeRecord {
                grade: 2,
                score: 1000,
                season_type: Some(3),
            },
            GradeRecord {
                grade: 4,
                score: 50,
                season_type: Some(4),
            },
        ];
        assert_eq!(creature_get_battle_field_grade(&battle, 3, 500), 1);
        assert_eq!(creature_get_battle_field_grade(&battle, 3, 1000), 2);
        assert_eq!(creature_get_battle_field_grade(&battle, 4, 10), 3);
        assert_eq!(creature_get_battle_field_grade(&battle, 5, 10), 1);
    }

    #[test]
    fn can_see_ghost_matrix() {
        for (me, want) in [
            (0i8, [true, false, true, false]),
            (1, [false, true, true, false]),
            (3, [false, false, true, true]),
        ] {
            for (target, w) in want.into_iter().enumerate() {
                let target = i8::try_from(target).unwrap();
                assert_eq!(creature_can_see_ghost(Some(me), Some(target)), w, "{me} {target}");
                assert_eq!(creature_can_see_ghost_record(Some(me), Some(target)), w);
            }
        }
        // Ghost type 2 sees all.
        assert!(creature_can_see_ghost(Some(2), Some(0)));
        assert!(creature_can_see_ghost(Some(2), Some(3)));
        assert!(!creature_can_see_ghost(None, Some(0)));
        assert!(!creature_can_see_ghost(Some(0), None));
        assert!(!creature_can_see_ghost_record(None, Some(0)));
        assert!(!creature_can_see_ghost_record(Some(0), None));
    }

    fn view(id: u64, side: i8, party: Option<u64>) -> CreatureSideView {
        CreatureSideView {
            id,
            combat_side: side,
            party_id: party,
        }
    }

    #[test]
    fn creature_check_side_by_combat_side_branches() {
        let h = Recorder::default();
        let v = |side| Some(view(1 << 48, side, None));
        assert_eq!(
            creature_check_side_by_combat_side(&h, None, v(1)),
            CreatureSide::Neutral
        );
        assert_eq!(
            creature_check_side_by_combat_side(&h, v(1), None),
            CreatureSide::Neutral
        );
        assert_eq!(
            creature_check_side_by_combat_side(&h, v(5), v(1)),
            CreatureSide::Neutral
        );
        assert_eq!(
            creature_check_side_by_combat_side(&h, v(1), v(5)),
            CreatureSide::Neutral
        );
        assert_eq!(
            creature_check_side_by_combat_side(&h, v(4), v(1)),
            CreatureSide::Neutral
        );
        assert_eq!(
            creature_check_side_by_combat_side(&h, v(1), v(4)),
            CreatureSide::Neutral
        );
        assert_eq!(
            creature_check_side_by_combat_side(&h, v(1), v(2)),
            CreatureSide::Enemy
        );
        assert_eq!(
            creature_check_side_by_combat_side(&h, v(1), v(1)),
            CreatureSide::Friend
        );
        assert_eq!(
            creature_check_side_by_combat_side(&h, v(6), v(6)),
            CreatureSide::Enemy
        );
        // Side 6 against side 1 is a different side: enemy.
        assert_eq!(
            creature_check_side_by_combat_side(&h, v(6), v(1)),
            CreatureSide::Enemy
        );
    }

    #[test]
    fn creature_check_side_by_combat_side_battle_royal_party() {
        let h = Recorder {
            br_party_mode: true,
            ..Default::default()
        };
        let a = Some(view(1 << 48 | 1, 6, Some(9)));
        let b = Some(view(1 << 48 | 2, 6, Some(9)));
        assert_eq!(creature_check_side_by_combat_side(&h, a, b), CreatureSide::Friend);
        // A different party, no party, or an npc gives enemy.
        assert_eq!(
            creature_check_side_by_combat_side(&h, a, Some(view(1 << 48 | 2, 6, Some(8)))),
            CreatureSide::Enemy
        );
        assert_eq!(
            creature_check_side_by_combat_side(&h, a, Some(view(1 << 48 | 2, 6, None))),
            CreatureSide::Enemy
        );
        assert_eq!(
            creature_check_side_by_combat_side(&h, Some(view(1 << 48 | 1, 6, None)), b),
            CreatureSide::Enemy
        );
        assert_eq!(
            creature_check_side_by_combat_side(&h, a, Some(view(4 << 48 | 2, 6, Some(9)))),
            CreatureSide::Enemy
        );
        // The flag is off.
        let h = Recorder::default();
        assert_eq!(creature_check_side_by_combat_side(&h, a, b), CreatureSide::Enemy);
    }

    #[test]
    fn creature_is_same_party_and_combat_side_branches() {
        let pc = 1 << 48 | 1;
        let pc2 = 1 << 48 | 2;
        let npc = 4 << 48 | 3;
        let bot = 240 << 48 | 4;
        let bot2 = 240 << 48 | 5;
        let summoned = 2 << 48 | 6;
        let mut h = Recorder {
            views: map(&[
                (pc, view(pc, 1, Some(9))),
                (pc2, view(pc2, 1, Some(9))),
                (npc, view(npc, 1, None)),
                (bot, view(bot, 1, None)),
                (bot2, view(bot2, 1, None)),
            ]),
            masters: map(&[(summoned, Some(pc))]),
            ..Default::default()
        };
        let run = |h: &mut Recorder, a: Option<u64>, b: Option<u64>| {
            creature_is_same_party_and_combat_side(h, a, b)
        };
        // Null arguments (the C++ crash).
        assert!(!run(&mut h, None, Some(pc)));
        assert!(!run(&mut h, Some(pc), None));
        // Two duel bots: the same object only.
        assert!(run(&mut h, Some(bot), Some(bot)));
        assert!(!run(&mut h, Some(bot), Some(bot2)));
        assert!(!run(&mut h, Some(bot), Some(pc)));
        // Not two pcs.
        assert!(!run(&mut h, Some(pc), Some(npc)));
        // Two pcs in one party.
        assert!(run(&mut h, Some(pc), Some(pc2)));
        // A summoned is its master.
        assert!(run(&mut h, Some(summoned), Some(pc2)));
        // Different parties.
        h.views.insert(pc2, view(pc2, 1, Some(8)));
        assert!(!run(&mut h, Some(pc), Some(pc2)));
        // Same party, but enemy combat sides.
        h.views.insert(pc2, view(pc2, 2, Some(9)));
        assert!(!run(&mut h, Some(pc), Some(pc2)));
        // Combat side 5 is not enabled: the side test is skipped.
        h.views.insert(pc2, view(pc2, 5, Some(9)));
        assert!(run(&mut h, Some(pc), Some(pc2)));
        // No party: the same object only.
        h.views.insert(pc, view(pc, 1, None));
        h.views.insert(pc2, view(pc2, 1, None));
        assert!(run(&mut h, Some(pc), Some(pc)));
        assert!(!run(&mut h, Some(pc), Some(pc2)));
        // A summoned with a null master is its own owner. Its type is 2, so it is not a pc.
        h.masters.insert(summoned, None);
        h.views.insert(summoned, view(summoned, 1, None));
        assert!(!run(&mut h, Some(summoned), Some(summoned)));
    }

    #[test]
    fn creature_owner_id_types() {
        let mut h = Recorder {
            masters: map(&[(2 << 48 | 1, Some(7))]),
            ..Default::default()
        };
        assert_eq!(creature_owner_id(&h, 2 << 48 | 1), Some(7));
        assert_eq!(creature_owner_id(&h, 241 << 48 | 1), Some(241 << 48 | 1));
        assert_eq!(creature_owner_id(&h, 1 << 48 | 1), Some(1 << 48 | 1));
        h.masters.insert(241 << 48 | 1, Some(8));
        assert_eq!(creature_owner_id(&h, 241 << 48 | 1), Some(8));
    }
}
