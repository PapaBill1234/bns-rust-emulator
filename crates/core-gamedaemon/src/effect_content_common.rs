//! `EffectContent.cpp` (lift file `effectcontent_cpp_1.cpp`): `CommonPassiveEffect` and `AttackPassiveEffect`.
//!
//! LIFT: the effect calls `Creature::Handle*`, `Creature::CalcHeal`, `Creature::calcDamage`, the pc action queue,
//! `Effect::broadcast`, `randomValue` and `EffectContainer::DetachByAttributeValue`. Those are not ported.
//! [`CommonEffectHost`] is the seam. A test host records each call.

use crate::skill_result_context::SkillResult;

/// PDB: `CommonPassiveEffect::MAX_ABILITY_COUNT` (value 5).
pub const MAX_ABILITY_COUNT: usize = 5;

/// LIFT: `SKILLRESULT_NONE` (0).
pub const SKILLRESULT_NONE: SkillResult = SkillResult(0);
/// LIFT: `SKILLRESULT_HIT` (1).
pub const SKILLRESULT_HIT: SkillResult = SkillResult(1);
/// LIFT: `ACTIONCLASS_SKILL` (`Action::_actionClass` value 6).
pub const ACTIONCLASS_SKILL: u16 = 6;
/// LIFT: `f_flag8::OP_DEC` and `f_flag8::OP_INC`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagOp {
    /// `f_flag8::OP_DEC`.
    Dec,
    /// `f_flag8::OP_INC`.
    Inc,
}

/// LIFT: `Summoned::SummonedState`.
pub mod summoned_state {
    /// `SUMMONED_STATE_DESPAWNED`.
    pub const DESPAWNED: i32 = 0;
    /// `SUMMONED_STATE_SPAWNING`.
    pub const SPAWNING: i32 = 1;
    /// `SUMMONED_STATE_SPAWNED`.
    pub const SPAWNED: i32 = 2;
}

/// The ability output of `makeAbilityData`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AbilityData {
    /// The field ids (`fieldes`).
    pub fields: Vec<u16>,
    /// The diffs (`diffes`).
    pub diffs: Vec<i64>,
    /// The percents (`percents`).
    pub percents: Vec<i16>,
    /// The effect flag (`flag`).
    pub flag: i16,
}

impl AbilityData {
    /// PDB: `CommonPassiveEffect::addAbility` (GameDaemon 0x5b73a0). Adds one field when the count is below
    /// `MAX_ABILITY_COUNT`. Else the host gets the crash alert.
    pub fn add_ability(&mut self, host: &mut impl CommonEffectHost, field: u16, diff: i16, percent: i16) {
        if self.fields.len() < MAX_ABILITY_COUNT {
            self.fields.push(field);
            self.diffs.push(i64::from(diff));
            self.percents.push(percent);
        } else {
            tracing::error!(
                "== CRASH == [effect], common effect addAbility; fieldCount is greater than MAX_ABILITY_COUNT"
            );
            host.alert(EffectAlert::AddAbilityFull);
        }
    }
}

/// The 48 bytes of the subtype record that come after the `Data::EffectRecord` base (+0x278 to +0x2A8).
/// The C++ reads them through five views that overlap. The port keeps the bytes and reads the same views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubtypeValues(pub [u8; 0x30]);

impl Default for SubtypeValues {
    fn default() -> Self {
        Self([0; 0x30])
    }
}

/// Reads a little-endian signed integer of `N` bytes at `offset` of the bytes.
fn read_i<const N: usize>(b: &[u8], offset: usize) -> Option<i64> {
    let mut bytes = [0u8; 8];
    for (i, slot) in bytes.iter_mut().enumerate().take(N) {
        *slot = *b.get(offset + i)?;
    }
    if N == 8 {
        return Some(i64::from_le_bytes(bytes));
    }
    // The sign bit of the small width is at bit 8 * N - 1.
    let raw = i64::from_le_bytes(bytes);
    let sign = 1i64 << (8 * N);
    Some(match raw & (sign - 1) {
        low if low & (sign >> 1) != 0 => low - sign,
        low => low,
    })
}

impl SubtypeValues {
    /// LIFT: no PDB name. Builds the area from the little-endian values of a view.
    pub fn from_pairs(pairs: &[(usize, i64, usize)]) -> Self {
        let mut b = [0u8; 0x30];
        for &(off, v, w) in pairs {
            for i in 0..w {
                if let Some(slot) = b.get_mut(off + i) {
                    *slot = u8::try_from((v >> (8 * i)) & 0xFF).unwrap_or(0);
                }
            }
        }
        Self(b)
    }
    /// `EffectRecordAbilityView`: three shorts.
    pub fn ability(&self) -> [i16; 3] {
        [0, 2, 4].map(|o| i16::try_from(read_i::<2>(&self.0, o).unwrap_or(0)).unwrap_or(0))
    }
    /// `EffectRecordIntervalIntView`: two ints.
    pub fn interval_int(&self) -> [i32; 2] {
        [0, 4].map(|o| i32::try_from(read_i::<4>(&self.0, o).unwrap_or(0)).unwrap_or(0))
    }
    /// `EffectRecordIntervalView`: one int and one short.
    pub fn interval(&self) -> (i64, i16) {
        (
            read_i::<4>(&self.0, 0).unwrap_or(0),
            i16::try_from(read_i::<2>(&self.0, 4).unwrap_or(0)).unwrap_or(0),
        )
    }
    /// `EffectRecordIntervalShortView`: two shorts.
    pub fn interval_short(&self) -> [i16; 2] {
        [0, 2].map(|o| i16::try_from(read_i::<2>(&self.0, o).unwrap_or(0)).unwrap_or(0))
    }
    /// `EffectRecordDamageView`: four ints at +0x278 and three 64-bit values at +0x290.
    pub fn damage(&self) -> ([i32; 4], [u64; 3]) {
        let ints = [0, 4, 8, 12].map(|o| i32::try_from(read_i::<4>(&self.0, o).unwrap_or(0)).unwrap_or(0));
        let longs =
            [0x18, 0x20, 0x28].map(|o| u64::from_ne_bytes(self.0[o..o + 8].try_into().unwrap_or([0; 8])));
        (ints, longs)
    }
}

/// PDB: `Data::EffectRecord` (the fields that the common effect reads).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommonEffectRecord {
    /// PDB: `DrEl::subtype` (+0x02).
    pub subtype: i16,
    /// PDB: `Data::EffectRecord::Key::id` (+0x08, the low 32 bits of the key).
    pub id: i32,
    /// PDB: `Data::EffectRecord::Key::key` (+0x08).
    pub key: u64,
    /// PDB: `Data::EffectRecord::ignore_guard_gauge` (+0x3A).
    pub ignore_guard_gauge: bool,
    /// PDB: `Data::EffectRecord::attack_attribute_coefficient_percent` (+0xB0).
    pub attack_attribute_coefficient_percent: i16,
    /// The ghost type (+0x278 of the ghost record, subtype 625). ❓ PDB name of the subtype record field.
    pub ghost_type: i8,
    /// The subtype values (+0x278 to +0x2A8).
    pub values: SubtypeValues,
}

/// PDB: `CommonPassiveEffect` (the fields that the ported functions use).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommonPassiveEffect {
    /// PDB: `Effect::target` (the `GameObject::Id` of the target).
    pub target: Option<u64>,
    /// PDB: `Effect::casterId`.
    pub caster_id: u64,
    /// PDB: `Effect::skillKey`.
    pub skill_key: u64,
    /// PDB: `Effect::data`.
    pub data: Option<CommonEffectRecord>,
    /// PDB: `EffectProperty::__default__::stack_count`.
    pub stack_count: i8,
    /// PDB: `EffectProperty::__default__::duration`.
    pub duration: i32,
    /// PDB: `CommonPassiveEffect::_execBurrowScan`.
    pub exec_burrow_scan: bool,
}

/// PDB: `ApplySkillModifyInfo`. The port keeps it as an opaque value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApplySkillModifyInfo(pub i64);

/// PDB: `AttackPassiveEffect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttackPassiveEffect {
    /// PDB: `AttackPassiveEffect::_powerPercent` (int, 0).
    pub power_percent: i32,
    /// PDB: `AttackPassiveEffect::_powerDiff`.
    pub power_diff: i64,
    /// PDB: `AttackPassiveEffect::_skillResult`.
    pub skill_result: SkillResult,
    /// PDB: `AttackPassiveEffect::_skillModify`. `None` is the state before `Initialize3`.
    pub skill_modify: Option<ApplySkillModifyInfo>,
}

/// The creature fields that the common effect reads (`CreaturePointView` and the flags).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommonCreatureView {
    /// PDB: `GameObject::Id`.
    pub id: u64,
    /// PDB: `CreatureProperty::__state__::effect_flag`.
    pub effect_flag: i64,
    /// PDB: `Prop.State.hp`.
    pub hp: i64,
    /// PDB: `Prop.State.guard_gauge`.
    pub guard_gauge: i64,
    /// PDB: `Prop.State.sp`.
    pub sp: i16,
    /// PDB: `Prop.Ability.max_hp.value`.
    pub max_hp: i64,
    /// PDB: `Prop.Ability.max_hp_equip.value`.
    pub max_hp_equip: i32,
    /// PDB: `Pc::_summoned` (the id of the summoned).
    pub summoned: Option<u64>,
    /// PDB: `Summoned::_summonedState`. `None` when the creature is not a summoned.
    pub summoned_state: Option<i32>,
    /// PDB: `Creature::effects` is not null.
    pub has_effects: bool,
    /// `PcActionQueue::GetOperation(false)`: the action class of the current operation.
    pub operation_class: Option<u16>,
    /// `GetOperation(true)`: the sim operation is there.
    pub sim_operation: bool,
}

/// The alerts of the common effect (`AlertSender::Write`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectAlert {
    /// "common effect attachApply, target is null".
    TargetNull,
    /// "makeAbilityData; invalid subtype".
    InvalidSubtype,
    /// "addAbility; fieldCount is greater than MAX_ABILITY_COUNT".
    AddAbilityFull,
    /// The diff overflow line of `intervalApplyData` (the line number is in the tuple).
    OverflowDiff(u16),
    /// The percent overflow line of `intervalApplyData`.
    OverflowPercent(u16),
    /// "AttackPassiveEffect effect initialize, Invalid Object Id".
    InvalidCaster,
}

/// One `Effect::broadcast` call. `args` are the varargs after the format, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectBroadcast {
    /// The first argument (1, 2 or 3).
    pub kind: u8,
    /// The effect id.
    pub effect_id: i32,
    /// The format string.
    pub format: &'static str,
    /// The varargs.
    pub args: [i64; 4],
}

/// The seam of the common effect.
pub trait CommonEffectHost {
    /// The fields of a creature. `None` when the C++ pointer is null or the creature is gone.
    fn creature(&self, id: u64) -> Option<CommonCreatureView>;
    /// `Creature::CalcHeal(value, percent)`.
    fn calc_heal(&mut self, value: i64, percent: i16) -> i64;
    /// `randomValue(a, b)`.
    fn random_value(&mut self, a: i32, b: i32) -> i32;
    /// `Creature::calcDamage` of the caster.
    fn calc_damage(&mut self, caster_id: u64, power: i32, add_power: i32, coefficient: i16) -> i64;
    /// `Creature::HandleAllAbility`. The host records the call.
    fn handle_all_ability(&mut self, who: u64, diff: i64, percent: i16) -> bool;
    /// `Creature::HandleAbility(field, 0, diff, percent)`. The host records the call.
    fn handle_ability(&mut self, who: u64, field: u16, diff: i64, percent: i16) -> bool;
    /// `Creature::HandleEffectFlag`.
    fn handle_effect_flag(&mut self, who: u64, flag: i16, on: bool);
    /// `Creature::HandleFlag(field, op)`.
    fn handle_flag(&mut self, who: u64, field: u16, op: FlagOp);
    /// `Creature::HandleBool`.
    fn handle_bool(&mut self, who: u64, field: u16, value: bool);
    /// `Creature::HandleGhostType`.
    fn handle_ghost_type(&mut self, who: u64, ghost_type: i8);
    /// `Creature::HandleHpHeal(casterId, diff, 0)`.
    fn handle_hp_heal(&mut self, who: u64, caster_id: u64, diff: i64) -> bool;
    /// `Creature::HandleHpDamage(casterId, diff, percent, skillKey, effectId, 1, 0, ignoreGuardGauge)`.
    #[allow(
        clippy::too_many_arguments,
        reason = "the PDB function has 12 parameters; the port keeps the 8 that it reads"
    )]
    fn handle_hp_damage(
        &mut self,
        who: u64,
        caster_id: u64,
        diff: i64,
        percent: i16,
        skill_key: u64,
        effect_id: u64,
        ignore_guard_gauge: bool,
    ) -> bool;
    /// `Creature::HandleSpHeal` or `HandleSpDamage` (`damage` tells which).
    fn handle_sp(&mut self, who: u64, caster_id: u64, diff: i16, percent: i16, damage: bool) -> bool;
    /// `Creature::HandleGuardGaugeHeal`.
    fn handle_guard_gauge_heal(&mut self, who: u64, caster_id: u64, diff: i64, percent: i16) -> bool;
    /// `PcActionQueue::CancelAction(operation, true, 0)`. `sim` is the operation from `GetOperation(true)`.
    /// `skill_only` is the test `_actionClass == 6` on the operation.
    fn cancel_action(&mut self, who: u64, sim: bool, skill_only: bool);
    /// `ClearSimOperations` (pc) or `ClearSimOperation` (summoned).
    fn clear_sim_operations(&mut self, who: u64);
    /// `Creature::Unlink`.
    fn unlink(&mut self, who: u64);
    /// `Creature::AddChangedProperty`.
    fn add_changed_property(&mut self, who: u64);
    /// `EffectContainer::DetachByAttributeValue(slot, v1, v2, v3, 0, 0, false)`.
    fn detach_by_attribute_value(&mut self, who: u64, v1: u64, v2: u64, v3: u64);
    /// `Effect::broadcast`.
    fn broadcast(&mut self, call: EffectBroadcast);
    /// `AlertSender::Write`.
    fn alert(&mut self, alert: EffectAlert);
    /// `removeReferenceCount(Effect.h, 240)`.
    fn remove_reference_count(&mut self);
    /// `PassiveEffect::Initialize1`.
    fn passive_effect_initialize1(
        &mut self,
        source: i32,
        target_id: u64,
        caster_id: u64,
        skill_key: u64,
    ) -> bool;
}

/// LIFT: no PDB name. The subtypes of the big `case` list of `makeAbilityData` (0x5b6d80): no field and no
/// flag. The list is one range 0x8B to 0x243, one range 0x48 to 0x5B and single values.
fn table_subtype(st: i16) -> bool {
    matches!(st, 0x8B..=0x243 | 0x48..=0x5B | 0x43..=0x46 | 0x65..=0x68 | 0x27B..=0x27D)
        || matches!(
            st,
            0x36 | 0x3A
                | 0x3C
                | 0x3D
                | 0x5D
                | 0x6A
                | 0x6B
                | 0x6E
                | 0x6F
                | 0x72
                | 0x76
                | 0x7D
                | 0x87
                | 0x89
                | 0x25D
                | 0x26C
                | 0x271
                | 0x281
        )
}

/// LIFT: no PDB name. `static_cast<unsigned int>(id)` of the C++: the low 32 bits, zero-extended.
fn u32_of(v: i32) -> u64 {
    u64::from(u32::from_ne_bytes(v.to_le_bytes()))
}

/// PDB: `CommonPassiveEffect::makeAbilityData` (GameDaemon 0x5b6d80).
///
/// Gives the ability fields, the diffs and the percents of the subtype, or its effect flag. A subtype that is
/// not in a table gives no field and the crash alert.
pub fn make_ability_data(host: &mut impl CommonEffectHost, record: &CommonEffectRecord) -> AbilityData {
    let v = record.values.ability();
    let mut out = AbilityData::default();
    let st = record.subtype;
    if table_subtype(st) {
        return out;
    }
    match st {
        0x3B | 0x5C | 0x244 => out.add_ability(host, 249, 0, v[0]),
        0x3E => out.add_ability(host, 244, v[0], v[2]),
        0x3F => out.add_ability(host, 248, v[0], v[1]),
        0x41 => out.flag = 1,
        0x5E => {
            out.flag = 7;
            out.add_ability(host, 0, 0, v[0]);
        }
        0x69 => out.flag = 8,
        0x6C | 0x70 => out.add_ability(host, 0, 0, v[0]),
        0x6D => out.flag = 9,
        0x71 => out.flag = 10,
        0x74 => out.flag = 31,
        0x77 => out.flag = 19,
        0x79 => out.flag = 20,
        0x7A => out.flag = 21,
        0x7B => out.flag = 22,
        0x7C => out.flag = 23,
        0x7E => out.flag = 13,
        0x85 => out.flag = 28,
        0x86 => out.flag = 29,
        0x88 | 0x8A => out.flag = 30,
        0x245 => out.add_ability(host, 250, v[0], 0),
        0x246 => {
            out.add_ability(host, 250, v[1], 0);
            out.add_ability(host, 249, 0, v[0]);
        }
        0x256 => out.flag = 33,
        0x257 => out.flag = 34,
        0x258 => out.flag = 35,
        0x259 => out.flag = 36,
        0x25A => out.flag = 37,
        0x25B => out.flag = 38,
        _ => {
            tracing::error!("== CRASH == [effect], common effect makeAbilityData; invalid subtype");
            host.alert(EffectAlert::InvalidSubtype);
        }
    }
    out
}

/// PDB: `CommonPassiveEffect::checkApply` (GameDaemon 0x5b4b30).
///
/// The target must be a pc, a summoned, an npc, a duel bot or a duel bot summoned. The down effect (98) does
/// not attach to a target with the knockback flag. The ghost effect (625) attaches to a pc only.
pub fn common_check_apply(target: Option<u64>, effect_flag: i64, record: &CommonEffectRecord) -> bool {
    let Some(id) = target else { return false };
    let ty = u16::try_from(id >> 48).unwrap_or(u16::MAX);
    if !matches!(ty, 1 | 2 | 4 | 240 | 241) {
        return false;
    }
    match record.subtype {
        98 => effect_flag & 4 == 0,
        625 => ty == 1,
        _ => true,
    }
}

/// PDB: `CommonPassiveEffect::attachApply` (GameDaemon 0x5b4c00). A null target gives the crash alert and
/// no apply.
pub fn common_attach_apply(effect: &mut CommonPassiveEffect, host: &mut impl CommonEffectHost, prop: bool) {
    if effect.target.is_none() {
        tracing::error!("== CRASH == [effect], common effect attachApply, target is null");
        host.alert(EffectAlert::TargetNull);
        return;
    }
    common_attach_apply_data(effect, host, prop);
}

/// PDB: `CommonPassiveEffect::attachDissolve` (GameDaemon 0x5b4c50).
pub fn common_attach_dissolve(
    effect: &mut CommonPassiveEffect,
    host: &mut impl CommonEffectHost,
    prop: bool,
    detach_reason: i32,
) -> bool {
    common_attach_dissolve_data(effect, host, prop, detach_reason)
}

/// PDB: `CommonPassiveEffect::intervalApply` (GameDaemon 0x5b4c60).
pub fn common_interval_apply(effect: &mut CommonPassiveEffect, host: &mut impl CommonEffectHost) -> bool {
    common_interval_apply_data(effect, host)
}

/// The ability loop that `attachApplyData` and `attachDissolveData` share. `negate` inverts the values.
/// Returns `false` when a handler fails.
fn apply_abilities(
    effect: &CommonPassiveEffect,
    host: &mut impl CommonEffectHost,
    ability: &AbilityData,
    negate: bool,
) -> bool {
    let who = effect.target.unwrap_or(0);
    let stack = i64::from(effect.stack_count);
    let subtype = effect.data.map_or(0, |d| d.subtype);
    for i in 0..ability.fields.len() {
        let diff = ability.diffs[i].wrapping_mul(stack);
        // PARITY: `percent[i] *= stackCount` is a short multiply in the C++.
        let percent = ability.percents[i].wrapping_mul(i16::from(effect.stack_count));
        let (diff, percent) = if negate {
            (diff.wrapping_neg(), percent.wrapping_neg())
        } else {
            (diff, percent)
        };
        if subtype != 0 {
            let result = if matches!(subtype, 94 | 108 | 112) {
                host.handle_all_ability(who, diff, percent)
            } else {
                host.handle_ability(who, ability.fields[i], diff, percent)
            };
            if !result {
                return false;
            }
        }
    }
    if ability.flag != 0 {
        host.handle_effect_flag(who, ability.flag, !negate);
    }
    true
}

/// The pc ghost sequence that the apply and the dissolve of subtype 0x271 share. `ghost_type` is the new
/// ghost type. `skill_only_first` is the `_actionClass == 6` test on the first operation (dissolve only).
fn ghost_pc_sequence(host: &mut impl CommonEffectHost, pc: u64, ghost_type: i8, skill_only_first: bool) {
    host.handle_ghost_type(pc, ghost_type);
    let Some(view) = host.creature(pc) else { return };
    if u16::try_from(view.id >> 48).unwrap_or(u16::MAX) != 1 {
        return;
    }
    let skill_only = if skill_only_first {
        view.operation_class == Some(ACTIONCLASS_SKILL)
    } else {
        true
    };
    if view.operation_class.is_some() && skill_only {
        host.cancel_action(pc, false, true);
    }
    if view.sim_operation {
        host.cancel_action(pc, true, false);
    }
    host.clear_sim_operations(pc);
    host.unlink(pc);
    if let Some(summoned) = view.summoned {
        let Some(sview) = host.creature(summoned) else {
            return;
        };
        if matches!(
            sview.summoned_state,
            Some(summoned_state::SPAWNING | summoned_state::SPAWNED)
        ) {
            host.handle_ghost_type(summoned, ghost_type);
            host.add_changed_property(summoned);
            let skill_only = if skill_only_first {
                sview.operation_class == Some(ACTIONCLASS_SKILL)
            } else {
                true
            };
            if sview.operation_class.is_some() && skill_only {
                host.cancel_action(summoned, false, true);
            }
            host.clear_sim_operations(summoned);
            host.unlink(summoned);
        }
    }
}

/// The two damage subtypes (0x7D and 0x258) of `attachDissolveData`: the random power, the damage and the
/// broadcast. Returns the damage.
fn dissolve_damage(effect: &CommonPassiveEffect, host: &mut impl CommonEffectHost) -> i64 {
    let who = effect.target.unwrap_or(0);
    let record = effect.data.unwrap_or_default();
    let (ints, longs) = record.values.damage();
    let power = host.random_value(ints[2], ints[3]);
    let add_power = host.random_value(ints[0], ints[1]);
    let mut damage: i64 = 0;
    if power > 0 || add_power > 0 {
        let present = host.creature(effect.caster_id).is_some();
        if present {
            damage = host.calc_damage(
                effect.caster_id,
                power,
                add_power,
                record.attack_attribute_coefficient_percent,
            );
            if damage > 0 {
                host.handle_hp_damage(
                    who,
                    effect.caster_id,
                    -damage,
                    0,
                    effect.skill_key,
                    u32_of(record.id),
                    false,
                );
            }
        }
    }
    host.broadcast(EffectBroadcast {
        kind: 2,
        effect_id: record.id,
        format: "cQq",
        args: [3, 8, 0, damage.wrapping_neg()],
    });
    let _ = longs;
    damage
}

/// PDB: `CommonPassiveEffect::attachApplyData` (GameDaemon 0x5b4c70).
pub fn common_attach_apply_data(
    effect: &mut CommonPassiveEffect,
    host: &mut impl CommonEffectHost,
    _prop: bool,
) -> bool {
    let who = effect.target.unwrap_or(0);
    let record = effect.data.unwrap_or_default();
    let ability = make_ability_data(host, &record);
    if !apply_abilities(effect, host, &ability, false) {
        return false;
    }
    let view = host.creature(who);
    let effect_flag = view.map_or(0, |v| v.effect_flag);
    match record.subtype {
        0x87 => {
            if effect_flag & 0x1000_0000 != 0 || effect_flag & 0x800_0000 != 0 {
                effect.exec_burrow_scan = true;
                host.handle_flag(who, 0x157, FlagOp::Dec);
            }
        }
        0x89 => host.handle_bool(who, 0xEB, true),
        0x271 => ghost_pc_sequence(host, who, record.ghost_type, false),
        _ => {}
    }
    // PARITY: `duration / 100` cut to a short.
    let remain = i16::try_from(effect.duration / 100).unwrap_or(i16::MAX);
    host.broadcast(EffectBroadcast {
        kind: 1,
        effect_id: record.id,
        format: "ch",
        args: [2, 2, i64::from(remain), 0],
    });
    true
}

/// PDB: `CommonPassiveEffect::attachDissolveData` (GameDaemon 0x5b5030).
pub fn common_attach_dissolve_data(
    effect: &mut CommonPassiveEffect,
    host: &mut impl CommonEffectHost,
    _prop: bool,
    detach_reason: i32,
) -> bool {
    let who = effect.target.unwrap_or(0);
    let record = effect.data.unwrap_or_default();
    let ability = make_ability_data(host, &record);
    if !apply_abilities(effect, host, &ability, true) {
        return false;
    }
    match record.subtype {
        0x7D => {
            dissolve_damage(effect, host);
            return true;
        }
        0x87 => {
            if effect.exec_burrow_scan {
                host.handle_flag(who, 0x157, FlagOp::Inc);
            }
        }
        0x89 => host.handle_bool(who, 0xEB, false),
        0x258 => {
            dissolve_damage(effect, host);
            let (_, longs) = record.values.damage();
            if host.creature(who).is_some_and(|v| v.has_effects)
                && (longs[0] > 0 || longs[1] > 0 || longs[2] > 0)
            {
                // LIFT: the call site of 0x5b5030 passes value_4, value_5, value_6 and 0, 0, false.
                host.detach_by_attribute_value(who, longs[0], longs[1], longs[2]);
            }
            return true;
        }
        0x271 => ghost_pc_sequence(host, who, 0, true),
        _ => {}
    }
    host.broadcast(EffectBroadcast {
        kind: 2,
        effect_id: record.id,
        format: "cQ",
        args: [2, 9, i64::from(detach_reason), 0],
    });
    true
}

/// `INTERVAL_CLAMP_SP`: the sp diff stays in -30000..30000, then is a short.
fn clamp_sp(value: i64) -> i16 {
    i16::try_from(value.clamp(-30_000, 30_000)).unwrap_or(0)
}

/// `INTERVAL_CHECK_DIFF`: the product diff * stackCount must be a 32-bit int.
fn check_diff(host: &mut impl CommonEffectHost, line: u16, diff: i64, stack: i8) {
    let result = diff.wrapping_mul(i64::from(stack));
    if !(-0x8000_0000..=0x7FFF_FFFF).contains(&result) {
        tracing::error!(
            "[integer overflow], CommonPassiveEffect::intervalApplyData; integer overflow occurred"
        );
        host.alert(EffectAlert::OverflowDiff(line));
    }
}

/// `INTERVAL_CHECK_PERCENT`: the product stackCount * percent must be a short.
fn check_percent(host: &mut impl CommonEffectHost, line: u16, percent: i16, stack: i8) {
    let result = i64::from(stack).wrapping_mul(i64::from(percent));
    if !(-32768..=0x7FFF).contains(&result) {
        tracing::error!(
            "[integer overflow], CommonPassiveEffect::intervalApplyData; integer overflow occurred"
        );
        host.alert(EffectAlert::OverflowPercent(line));
    }
}

/// PDB: `CommonPassiveEffect::intervalApplyData` (GameDaemon 0x5b5800).
///
/// One interval step of the subtype. The hp, sp and guard gauge changes go to the target creature. The
/// broadcast has the point type (0 hp, 1 sp, 2 guard gauge) and the difference of the point.
pub fn common_interval_apply_data(
    effect: &mut CommonPassiveEffect,
    host: &mut impl CommonEffectHost,
) -> bool {
    let who = effect.target.unwrap_or(0);
    let record = effect.data.unwrap_or_default();
    let stack = effect.stack_count;
    let view = host.creature(who).unwrap_or_default();
    let mut kind: i64 = 0;
    let before: i64;
    let after: i64;
    match record.subtype {
        0x3D => {
            let ints = record.values.interval_int();
            // PARITY: `value_1 * (max_hp + max_hp_equip) / 100` in 64-bit, cut toward zero.
            let diff = i64::from(ints[0])
                + i64::from(ints[1]).wrapping_mul(view.max_hp.wrapping_add(i64::from(view.max_hp_equip)))
                    / 100;
            check_diff(host, 526, diff, stack);
            before = view.hp;
            if !host.handle_hp_damage(
                who,
                effect.caster_id,
                diff.wrapping_mul(i64::from(stack)),
                0,
                effect.skill_key,
                record.key,
                record.ignore_guard_gauge,
            ) {
                return false;
            }
            after = host.creature(who).unwrap_or_default().hp;
        }
        0x49..=0x4E => {
            let line = match record.subtype {
                0x49 => 540u16,
                0x4A => 543,
                0x4B => 546,
                0x4C => 550,
                0x4D => 553,
                _ => 556,
            };
            let (value, percent) = record.values.interval();
            let diff = host.calc_heal(value, percent);
            check_diff(host, line, diff, stack);
            before = view.hp;
            if !host.handle_hp_heal(who, effect.caster_id, diff.wrapping_mul(i64::from(stack))) {
                return false;
            }
            after = host.creature(who).unwrap_or_default().hp;
        }
        0x4F..=0x51 => {
            let line = match record.subtype {
                0x4F => 560u16,
                0x50 => 563,
                _ => 566,
            };
            let (diff, percent) = record.values.interval();
            check_diff(host, line, diff, stack);
            check_percent(host, line, percent, stack);
            before = view.hp;
            // PARITY: `percent * stackCount` is a short multiply in the C++.
            if !host.handle_hp_damage(
                who,
                effect.caster_id,
                diff.wrapping_mul(i64::from(stack)),
                percent.wrapping_mul(i16::from(stack)),
                effect.skill_key,
                u32_of(record.id),
                record.ignore_guard_gauge,
            ) {
                return false;
            }
            after = host.creature(who).unwrap_or_default().hp;
        }
        0x52..=0x5A => {
            let (line, percent_line, damage) = match record.subtype {
                0x52 => (570u16, 570u16, false),
                0x53 => (573, 573, false),
                0x54 => (576, 576, false),
                0x55 => (579, 579, false),
                0x56 => (583, 583, false),
                0x57 => (586, 586, false),
                0x58 => (589, 589, false),
                0x59 => (592, 592, false),
                _ => (600, 602, true),
            };
            let sp = record.values.interval_short();
            let diff = i64::from(sp[0]);
            let percent = sp[1];
            check_diff(host, line, diff, stack);
            check_percent(host, percent_line, percent, stack);
            before = i64::from(view.sp);
            let total = diff.wrapping_mul(i64::from(stack));
            // PARITY: `stackCount * percent` is an int multiply, then a short.
            let percent = i16::try_from(i32::from(stack).wrapping_mul(i32::from(percent))).unwrap_or(0);
            if !host.handle_sp(who, effect.caster_id, clamp_sp(total), percent, damage) {
                return false;
            }
            after = i64::from(host.creature(who).unwrap_or_default().sp);
            kind = 1;
        }
        0x5B => {
            let (diff, percent) = record.values.interval();
            check_diff(host, 621, diff, stack);
            check_percent(host, 623, percent, stack);
            before = view.guard_gauge;
            if !host.handle_guard_gauge_heal(
                who,
                effect.caster_id,
                diff.wrapping_mul(i64::from(stack)),
                percent.wrapping_mul(i16::from(stack)),
            ) {
                return false;
            }
            after = host.creature(who).unwrap_or_default().guard_gauge;
            kind = 2;
        }
        0x8A => {
            let (diff, percent) = record.values.interval();
            check_diff(host, 640, diff, stack);
            check_percent(host, 642, percent, stack);
            before = view.hp;
            if !host.handle_hp_damage(
                who,
                effect.caster_id,
                diff.wrapping_mul(i64::from(stack)),
                percent.wrapping_mul(i16::from(stack)),
                effect.skill_key,
                record.key,
                false,
            ) {
                return false;
            }
            after = host.creature(who).unwrap_or_default().hp;
        }
        _ => return false,
    }
    host.broadcast(EffectBroadcast {
        kind: 3,
        effect_id: record.id,
        format: "cQq",
        args: [3, 8, kind, after.wrapping_sub(before)],
    });
    true
}

/// PDB: `AttackPassiveEffect::AttackPassiveEffect` (GameDaemon 0x5b7440). The fields are 0 and the counter
/// of the attack passive effects goes up by one.
pub fn attack_passive_effect_new(counter: &mut i64) -> AttackPassiveEffect {
    *counter = counter.wrapping_add(1);
    AttackPassiveEffect {
        skill_result: SKILLRESULT_NONE,
        ..Default::default()
    }
}

/// PDB: `AttackPassiveEffect::Initialize3` (GameDaemon 0x5b7540).
#[allow(
    clippy::too_many_arguments,
    reason = "the PDB function has 15 parameters; the port keeps the 9 that it reads"
)]
///
/// Keeps the skill result and the modify info. A caster that is gone (and no reaction) gives the error
/// line, the release and `false`. Else `PassiveEffect::Initialize1` does the rest.
// LIFT: `source`, `zone`, `skillInstanceId` and the last four arguments have no use in the body.
pub fn attack_passive_effect_initialize3(
    effect: &mut AttackPassiveEffect,
    host: &mut impl CommonEffectHost,
    source: i32,
    target_id: u64,
    caster_id: u64,
    skill_key: u64,
    from_reaction: bool,
    skill_result: SkillResult,
    skill_modify: Option<ApplySkillModifyInfo>,
) -> bool {
    effect.skill_result = skill_result;
    if let Some(m) = skill_modify {
        effect.skill_modify = Some(m);
    }
    if !from_reaction && host.creature(caster_id).is_none() {
        tracing::error!("[effect], AttackPassiveEffect effect initialize, Invalid Object Id");
        host.remove_reference_count();
        host.alert(EffectAlert::InvalidCaster);
        return false;
    }
    host.passive_effect_initialize1(source, target_id, caster_id, skill_key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Recorder {
        creatures: HashMap<u64, CommonCreatureView>,
        heal: i64,
        random: i32,
        damage: i64,
        ok: bool,
        init_ok: bool,
        calls: Vec<String>,
    }

    impl CommonEffectHost for Recorder {
        fn creature(&self, id: u64) -> Option<CommonCreatureView> {
            self.creatures.get(&id).copied()
        }
        fn calc_heal(&mut self, value: i64, percent: i16) -> i64 {
            self.calls.push(format!("calc_heal {value} {percent}"));
            self.heal
        }
        fn random_value(&mut self, a: i32, b: i32) -> i32 {
            self.calls.push(format!("random {a} {b}"));
            self.random
        }
        fn calc_damage(&mut self, caster_id: u64, power: i32, add_power: i32, coefficient: i16) -> i64 {
            self.calls.push(format!(
                "calc_damage {caster_id:x} {power} {add_power} {coefficient}"
            ));
            self.damage
        }
        fn handle_all_ability(&mut self, who: u64, diff: i64, percent: i16) -> bool {
            self.calls.push(format!("all {who:x} {diff} {percent}"));
            self.ok
        }
        fn handle_ability(&mut self, who: u64, field: u16, diff: i64, percent: i16) -> bool {
            self.calls
                .push(format!("ability {who:x} {field} {diff} {percent}"));
            self.ok
        }
        fn handle_effect_flag(&mut self, who: u64, flag: i16, on: bool) {
            self.calls.push(format!("effect_flag {who:x} {flag} {on}"));
        }
        fn handle_flag(&mut self, who: u64, field: u16, op: FlagOp) {
            self.calls.push(format!("flag {who:x} {field} {op:?}"));
        }
        fn handle_bool(&mut self, who: u64, field: u16, value: bool) {
            self.calls.push(format!("bool {who:x} {field} {value}"));
        }
        fn handle_ghost_type(&mut self, who: u64, ghost_type: i8) {
            self.calls.push(format!("ghost {who:x} {ghost_type}"));
        }
        fn handle_hp_heal(&mut self, who: u64, caster_id: u64, diff: i64) -> bool {
            self.calls.push(format!("hp_heal {who:x} {caster_id:x} {diff}"));
            self.ok
        }
        fn handle_hp_damage(
            &mut self,
            who: u64,
            caster_id: u64,
            diff: i64,
            percent: i16,
            skill_key: u64,
            effect_id: u64,
            ignore_guard_gauge: bool,
        ) -> bool {
            self.calls.push(format!("hp_damage {who:x} {caster_id:x} {diff} {percent} {skill_key:x} {effect_id:x} {ignore_guard_gauge}"));
            self.ok
        }
        fn handle_sp(&mut self, who: u64, caster_id: u64, diff: i16, percent: i16, damage: bool) -> bool {
            self.calls
                .push(format!("sp {who:x} {caster_id:x} {diff} {percent} {damage}"));
            self.ok
        }
        fn handle_guard_gauge_heal(&mut self, who: u64, caster_id: u64, diff: i64, percent: i16) -> bool {
            self.calls
                .push(format!("guard {who:x} {caster_id:x} {diff} {percent}"));
            self.ok
        }
        fn cancel_action(&mut self, who: u64, sim: bool, skill_only: bool) {
            self.calls.push(format!("cancel {who:x} {sim} {skill_only}"));
        }
        fn clear_sim_operations(&mut self, who: u64) {
            self.calls.push(format!("clear {who:x}"));
        }
        fn unlink(&mut self, who: u64) {
            self.calls.push(format!("unlink {who:x}"));
        }
        fn add_changed_property(&mut self, who: u64) {
            self.calls.push(format!("changed {who:x}"));
        }
        fn detach_by_attribute_value(&mut self, who: u64, v1: u64, v2: u64, v3: u64) {
            self.calls.push(format!("detach_attr {who:x} {v1} {v2} {v3}"));
        }
        fn broadcast(&mut self, call: EffectBroadcast) {
            self.calls.push(format!(
                "broadcast {} {} {} {:?}",
                call.kind, call.effect_id, call.format, call.args
            ));
        }
        fn alert(&mut self, alert: EffectAlert) {
            self.calls.push(format!("alert {alert:?}"));
        }
        fn remove_reference_count(&mut self) {
            self.calls.push("release".to_owned());
        }
        fn passive_effect_initialize1(
            &mut self,
            _source: i32,
            _target_id: u64,
            _caster_id: u64,
            _skill_key: u64,
        ) -> bool {
            self.calls.push("initialize1".to_owned());
            self.init_ok
        }
    }

    const PC: u64 = 1 << 48 | 1;
    const CASTER: u64 = 1 << 48 | 2;

    fn record(subtype: i16) -> CommonEffectRecord {
        CommonEffectRecord {
            subtype,
            id: 77,
            key: 0x100,
            ..Default::default()
        }
    }

    fn effect(subtype: i16) -> CommonPassiveEffect {
        CommonPassiveEffect {
            target: Some(PC),
            caster_id: CASTER,
            skill_key: 0x55,
            data: Some(record(subtype)),
            stack_count: 1,
            ..Default::default()
        }
    }

    fn pc() -> CommonCreatureView {
        CommonCreatureView {
            id: PC,
            hp: 1000,
            max_hp: 2000,
            max_hp_equip: 500,
            sp: 50,
            guard_gauge: 20,
            ..Default::default()
        }
    }

    fn host() -> Recorder {
        let mut h = Recorder {
            ok: true,
            init_ok: true,
            ..Default::default()
        };
        h.creatures.insert(PC, pc());
        h.creatures.insert(
            CASTER,
            CommonCreatureView {
                id: CASTER,
                ..Default::default()
            },
        );
        h
    }

    fn values(pairs: &[(usize, i64, usize)]) -> SubtypeValues {
        SubtypeValues::from_pairs(pairs)
    }

    #[test]
    fn make_ability_data_table() {
        let mut h = Recorder::default();
        let rec = |st, v: SubtypeValues| CommonEffectRecord {
            subtype: st,
            values: v,
            ..record(st)
        };
        // Fields.
        let v = values(&[(0, 10, 2), (2, 20, 2), (4, 30, 2)]);
        assert_eq!(make_ability_data(&mut h, &rec(0x3B, v)).fields, vec![249]);
        assert_eq!(make_ability_data(&mut h, &rec(0x3B, v)).percents, vec![10]);
        let a = make_ability_data(&mut h, &rec(0x3E, v));
        assert_eq!((a.fields[0], a.diffs[0], a.percents[0]), (244, 10, 30));
        let a = make_ability_data(&mut h, &rec(0x3F, v));
        assert_eq!((a.fields[0], a.diffs[0], a.percents[0]), (248, 10, 20));
        let a = make_ability_data(&mut h, &rec(0x5E, v));
        assert_eq!((a.flag, a.fields[0], a.percents[0]), (7, 0, 10));
        let a = make_ability_data(&mut h, &rec(0x246, v));
        assert_eq!(a.fields, vec![250, 249]);
        assert_eq!(a.diffs, vec![20, 0]);
        assert_eq!(a.percents, vec![0, 10]);
        let a = make_ability_data(&mut h, &rec(0x245, v));
        assert_eq!((a.fields[0], a.diffs[0]), (250, 10));
        // Flags.
        for (st, flag) in [
            (0x41i16, 1i16),
            (0x69, 8),
            (0x6D, 9),
            (0x71, 10),
            (0x74, 31),
            (0x77, 19),
            (0x79, 20),
            (0x7A, 21),
            (0x7B, 22),
            (0x7C, 23),
            (0x7E, 13),
            (0x85, 28),
            (0x86, 29),
            (0x88, 30),
            (0x8A, 30),
            (0x256, 33),
            (0x257, 34),
            (0x258, 35),
            (0x259, 36),
            (0x25A, 37),
            (0x25B, 38),
        ] {
            let a = make_ability_data(&mut h, &rec(st, v));
            assert_eq!((a.flag, a.fields.len()), (flag, 0), "subtype {st:x}");
        }
        // No field, no flag.
        for st in [0x36i16, 0x243, 0x25D, 0x281] {
            let a = make_ability_data(&mut h, &rec(st, v));
            assert_eq!(a, AbilityData::default(), "subtype {st:x}");
        }
        // An unknown subtype alerts.
        let a = make_ability_data(&mut h, &rec(1, v));
        assert_eq!(a, AbilityData::default());
        assert_eq!(h.calls.last(), Some(&"alert InvalidSubtype".to_owned()));
        // 0x6C and 0x70 add field 0.
        assert_eq!(make_ability_data(&mut h, &rec(0x70, v)).fields, vec![0]);
    }

    #[test]
    fn add_ability_limit() {
        let mut h = Recorder::default();
        let mut a = AbilityData::default();
        for i in 0..5 {
            a.add_ability(&mut h, u16::try_from(i).unwrap(), i, 0);
        }
        assert_eq!(a.fields, vec![0, 1, 2, 3, 4]);
        a.add_ability(&mut h, 9, 1, 1);
        assert_eq!(a.fields.len(), 5);
        assert_eq!(h.calls, ["alert AddAbilityFull"]);
    }

    #[test]
    fn common_check_apply_types() {
        let r = record(50);
        for ty in [1u16, 2, 4, 240, 241] {
            assert!(
                common_check_apply(Some(u64::from(ty) << 48 | 1), 0, &r),
                "type {ty}"
            );
        }
        assert!(!common_check_apply(Some(3 << 48 | 1), 0, &r));
        assert!(!common_check_apply(None, 0, &r));
        assert!(common_check_apply(Some(PC), 0, &record(98)));
        assert!(!common_check_apply(Some(PC), 4, &record(98)));
        assert!(common_check_apply(Some(PC), 0, &record(625)));
        assert!(!common_check_apply(Some(2 << 48 | 1), 0, &record(625)));
    }

    #[test]
    fn common_attach_apply_null_target() {
        let mut h = Recorder::default();
        let mut e = effect(0x41);
        e.target = None;
        common_attach_apply(&mut e, &mut h, true);
        assert_eq!(h.calls, ["alert TargetNull"]);
    }

    #[test]
    fn attach_apply_data_ability_and_flag() {
        // Field ability (0x3B): one HandleAbility, then the broadcast.
        let mut h = host();
        let mut e = effect(0x3B);
        e.data.as_mut().unwrap().values = values(&[(0, 10, 2)]);
        assert!(common_attach_apply_data(&mut e, &mut h, true));
        assert_eq!(
            h.calls,
            ["ability 1000000000001 249 0 10", "broadcast 1 77 ch [2, 2, 0, 0]"]
        );
        // The all-ability subtypes.
        for st in [94i16, 108, 112] {
            let mut h = host();
            let mut e = effect(st);
            e.data.as_mut().unwrap().values = values(&[(0, 5, 2), (0, 7, 2)]);
            assert!(common_attach_apply_data(&mut e, &mut h, true));
            assert_eq!(h.calls[0], "all 1000000000001 0 7", "subtype {st}");
        }
        // Two stacks double the diff and the percent.
        let mut h = host();
        let mut e = effect(0x3B);
        e.stack_count = 2;
        e.data.as_mut().unwrap().values = values(&[(0, 10, 2)]);
        assert!(common_attach_apply_data(&mut e, &mut h, true));
        assert_eq!(h.calls[0], "ability 1000000000001 249 0 20");
        // A flag subtype.
        let mut h = host();
        let mut e = effect(0x41);
        assert!(common_attach_apply_data(&mut e, &mut h, true));
        assert_eq!(
            h.calls,
            [
                "effect_flag 1000000000001 1 true",
                "broadcast 1 77 ch [2, 2, 0, 0]"
            ]
        );
        // A handler that fails stops the apply.
        let mut h = host();
        h.ok = false;
        let mut e = effect(0x3B);
        assert!(!common_attach_apply_data(&mut e, &mut h, true));
        assert_eq!(h.calls, ["ability 1000000000001 249 0 0"]);
        // The remain time in the broadcast is duration / 100.
        let mut h = host();
        let mut e = effect(0x41);
        e.duration = 12_345;
        common_attach_apply_data(&mut e, &mut h, true);
        assert_eq!(h.calls[1], "broadcast 1 77 ch [2, 2, 123, 0]");
    }

    #[test]
    fn attach_apply_data_subtypes() {
        // 0x87 with a burrow flag.
        let mut h = host();
        h.creatures.get_mut(&PC).unwrap().effect_flag = 0x1000_0000;
        let mut e = effect(0x87);
        assert!(common_attach_apply_data(&mut e, &mut h, true));
        assert!(e.exec_burrow_scan);
        assert_eq!(h.calls[0], "flag 1000000000001 343 Dec");
        // Without the flag.
        let mut h = host();
        let mut e = effect(0x87);
        common_attach_apply_data(&mut e, &mut h, true);
        assert!(!e.exec_burrow_scan);
        assert_eq!(h.calls.len(), 1);
        // 0x89.
        let mut h = host();
        let mut e = effect(0x89);
        common_attach_apply_data(&mut e, &mut h, true);
        assert_eq!(h.calls[0], "bool 1000000000001 235 true");
        // 0x271 on an npc: the ghost type only.
        let mut h = host();
        let npc = 4 << 48 | 1;
        h.creatures.insert(
            npc,
            CommonCreatureView {
                id: npc,
                ..Default::default()
            },
        );
        let mut e = effect(0x271);
        e.target = Some(npc);
        e.data.as_mut().unwrap().ghost_type = 3;
        common_attach_apply_data(&mut e, &mut h, true);
        assert_eq!(h.calls[0], "ghost 4000000000001 3");
        assert_eq!(h.calls.len(), 2);
    }

    #[test]
    fn attach_apply_data_ghost_pc() {
        // A pc with an operation, a sim operation and a spawned summoned.
        let mut h = host();
        h.creatures.insert(
            PC,
            CommonCreatureView {
                operation_class: Some(6),
                sim_operation: true,
                summoned: Some(9),
                ..pc()
            },
        );
        h.creatures.insert(
            9,
            CommonCreatureView {
                id: 9,
                summoned_state: Some(2),
                operation_class: Some(3),
                ..Default::default()
            },
        );
        let mut e = effect(0x271);
        e.data.as_mut().unwrap().ghost_type = 2;
        assert!(common_attach_apply_data(&mut e, &mut h, true));
        assert_eq!(
            h.calls,
            [
                "ghost 1000000000001 2",
                "cancel 1000000000001 false true",
                "cancel 1000000000001 true false",
                "clear 1000000000001",
                "unlink 1000000000001",
                "ghost 9 2",
                "changed 9",
                "cancel 9 false true",
                "clear 9",
                "unlink 9",
                "broadcast 1 77 ch [2, 2, 0, 0]",
            ]
        );
        // No operation, no sim operation, a despawned summoned.
        let mut h = host();
        h.creatures.insert(
            PC,
            CommonCreatureView {
                summoned: Some(9),
                ..pc()
            },
        );
        h.creatures.insert(
            9,
            CommonCreatureView {
                id: 9,
                summoned_state: Some(0),
                ..Default::default()
            },
        );
        let mut e = effect(0x271);
        common_attach_apply_data(&mut e, &mut h, true);
        assert_eq!(
            h.calls,
            [
                "ghost 1000000000001 0",
                "clear 1000000000001",
                "unlink 1000000000001",
                "broadcast 1 77 ch [2, 2, 0, 0]"
            ]
        );
    }

    #[test]
    fn attach_dissolve_data_subtypes() {
        // The abilities are negated and the flag is off.
        let mut h = host();
        let mut e = effect(0x3B);
        e.data.as_mut().unwrap().values = values(&[(0, 10, 2)]);
        assert!(common_attach_dissolve_data(&mut e, &mut h, true, 4));
        assert_eq!(
            h.calls,
            [
                "ability 1000000000001 249 0 -10",
                "broadcast 2 77 cQ [2, 9, 4, 0]"
            ]
        );
        let mut h = host();
        let mut e = effect(0x41);
        common_attach_dissolve_data(&mut e, &mut h, true, 4);
        assert_eq!(h.calls[0], "effect_flag 1000000000001 1 false");
        // 0x87 with and without the burrow scan.
        let mut h = host();
        let mut e = effect(0x87);
        e.exec_burrow_scan = true;
        common_attach_dissolve_data(&mut e, &mut h, true, 4);
        assert_eq!(h.calls[0], "flag 1000000000001 343 Inc");
        let mut h = host();
        let mut e = effect(0x87);
        common_attach_dissolve_data(&mut e, &mut h, true, 4);
        assert_eq!(h.calls.len(), 1);
        // 0x89.
        let mut h = host();
        let mut e = effect(0x89);
        common_attach_dissolve_data(&mut e, &mut h, true, 4);
        assert_eq!(h.calls[0], "bool 1000000000001 235 false");
        // 0x271 on an npc.
        let mut h = host();
        let mut e = effect(0x271);
        common_attach_dissolve_data(&mut e, &mut h, true, 4);
        assert_eq!(h.calls[0], "ghost 1000000000001 0");
        // A failing handler gives false and no broadcast.
        let mut h = host();
        h.ok = false;
        let mut e = effect(0x3B);
        assert!(!common_attach_dissolve_data(&mut e, &mut h, true, 4));
        assert_eq!(h.calls, ["ability 1000000000001 249 0 0"]);
    }

    #[test]
    fn attach_dissolve_data_damage_subtypes() {
        for st in [0x7Di16, 0x258] {
            // No power: no damage.
            let mut h = host();
            h.random = 0;
            let mut e = effect(st);
            e.data.as_mut().unwrap().values = values(&[(0, 10, 4), (4, 20, 4), (8, 5, 4), (12, 6, 4)]);
            assert!(common_attach_dissolve_data(&mut e, &mut h, true, 4));
            // 0x258 is in the ability table with flag 35: the dissolve clears the flag first.
            let want = if st == 0x258 {
                vec![
                    "effect_flag 1000000000001 35 false",
                    "random 5 6",
                    "random 10 20",
                    "broadcast 2 77 cQq [3, 8, 0, 0]",
                ]
            } else {
                vec!["random 5 6", "random 10 20", "broadcast 2 77 cQq [3, 8, 0, 0]"]
            };
            assert_eq!(h.calls, want, "subtype {st:x}");
            // Power and a caster: the damage.
            let mut h = host();
            h.random = 3;
            h.damage = 40;
            let mut e = effect(st);
            assert!(common_attach_dissolve_data(&mut e, &mut h, true, 4));
            let base = usize::from(st == 0x258);
            assert_eq!(h.calls[base + 2], "calc_damage 1000000000002 3 3 0");
            assert_eq!(
                h.calls[base + 3],
                "hp_damage 1000000000001 1000000000002 -40 0 55 4d false"
            );
            assert_eq!(h.calls[base + 4], "broadcast 2 77 cQq [3, 8, 0, -40]");
            assert_eq!(h.calls.len(), 5 + base);
            // A gone caster gives no damage.
            let mut h = host();
            h.random = 3;
            let mut e = effect(st);
            e.caster_id = 0xDEAD;
            assert!(common_attach_dissolve_data(&mut e, &mut h, true, 4));
            assert!(h.calls.iter().all(|c| !c.starts_with("calc_damage")));
        }
        // 0x258 detaches the attribute values after the damage.
        let mut h = host();
        let mut e = effect(0x258);
        e.data.as_mut().unwrap().values = values(&[(0x18, 1, 8), (0x20, 0, 8), (0x28, 2, 8)]);
        h.creatures.get_mut(&PC).unwrap().has_effects = true;
        assert!(common_attach_dissolve_data(&mut e, &mut h, true, 4));
        assert_eq!(
            h.calls.last(),
            Some(&"detach_attr 1000000000001 1 0 2".to_owned())
        );
        // No effects container: no detach.
        let mut h = host();
        let mut e = effect(0x258);
        e.data.as_mut().unwrap().values = values(&[(0x18, 1, 8)]);
        common_attach_dissolve_data(&mut e, &mut h, true, 4);
        assert_eq!(
            h.calls.last(),
            Some(&"broadcast 2 77 cQq [3, 8, 0, 0]".to_owned())
        );
    }

    #[test]
    fn attach_dissolve_data_ghost_pc() {
        let mut h = host();
        h.creatures.insert(
            PC,
            CommonCreatureView {
                operation_class: Some(6),
                sim_operation: true,
                summoned: Some(9),
                ..pc()
            },
        );
        h.creatures.insert(
            9,
            CommonCreatureView {
                id: 9,
                summoned_state: Some(1),
                operation_class: Some(6),
                ..Default::default()
            },
        );
        let mut e = effect(0x271);
        assert!(common_attach_dissolve_data(&mut e, &mut h, true, 9));
        assert_eq!(
            h.calls,
            [
                "ghost 1000000000001 0",
                "cancel 1000000000001 false true",
                "cancel 1000000000001 true false",
                "clear 1000000000001",
                "unlink 1000000000001",
                "ghost 9 0",
                "changed 9",
                "cancel 9 false true",
                "clear 9",
                "unlink 9",
                "broadcast 2 77 cQ [2, 9, 9, 0]",
            ]
        );
        // A non-skill operation is not cancelled in the dissolve.
        let mut h = host();
        h.creatures.insert(
            PC,
            CommonCreatureView {
                operation_class: Some(3),
                ..pc()
            },
        );
        let mut e = effect(0x271);
        common_attach_dissolve_data(&mut e, &mut h, true, 9);
        assert_eq!(h.calls[0], "ghost 1000000000001 0");
        assert_eq!(h.calls[1], "clear 1000000000001");
    }

    #[test]
    fn interval_apply_data_cases() {
        // 0x3D: the max hp percent damage.
        let mut h = host();
        h.heal = 0;
        let mut e = effect(0x3D);
        e.data.as_mut().unwrap().values = values(&[(0, 100, 4), (4, 10, 4)]);
        assert!(common_interval_apply_data(&mut e, &mut h));
        // diff = 100 + 10 * 2500 / 100 = 350
        assert_eq!(
            h.calls[0],
            "hp_damage 1000000000001 1000000000002 350 0 55 100 false"
        );
        assert_eq!(h.calls[1], "broadcast 3 77 cQq [3, 8, 0, 0]");
        // 0x49: heal.
        let mut h = host();
        h.heal = 25;
        let mut e = effect(0x49);
        assert!(common_interval_apply_data(&mut e, &mut h));
        assert_eq!(
            h.calls,
            [
                "calc_heal 0 0",
                "hp_heal 1000000000001 1000000000002 25",
                "broadcast 3 77 cQq [3, 8, 0, 0]"
            ]
        );
        // 0x4F: hp damage with a percent and the record id.
        let mut h = host();
        let mut e = effect(0x4F);
        e.data.as_mut().unwrap().values = values(&[(0, 30, 4), (4, 5, 2)]);
        assert!(common_interval_apply_data(&mut e, &mut h));
        assert_eq!(
            h.calls[0],
            "hp_damage 1000000000001 1000000000002 30 5 55 4d false"
        );
        // 0x5A: sp damage. 0x52: sp heal.
        for (st, damage) in [(0x52i16, false), (0x5A, true)] {
            let mut h = host();
            let mut e = effect(st);
            e.data.as_mut().unwrap().values = values(&[(0, 7, 2), (2, 3, 2)]);
            assert!(common_interval_apply_data(&mut e, &mut h));
            assert_eq!(
                h.calls[0],
                format!("sp 1000000000001 1000000000002 7 3 {damage}"),
                "subtype {st:x}"
            );
            assert_eq!(h.calls[1], "broadcast 3 77 cQq [3, 8, 1, 0]");
        }
        // 0x5B: the guard gauge.
        let mut h = host();
        let mut e = effect(0x5B);
        e.data.as_mut().unwrap().values = values(&[(0, 4, 4), (4, 2, 2)]);
        assert!(common_interval_apply_data(&mut e, &mut h));
        assert_eq!(h.calls[0], "guard 1000000000001 1000000000002 4 2");
        assert_eq!(h.calls[1], "broadcast 3 77 cQq [3, 8, 2, 0]");
        // 0x8A: hp damage with the key.
        let mut h = host();
        let mut e = effect(0x8A);
        e.data.as_mut().unwrap().values = values(&[(0, 30, 4), (4, 5, 2)]);
        common_interval_apply_data(&mut e, &mut h);
        assert_eq!(
            h.calls[0],
            "hp_damage 1000000000001 1000000000002 30 5 55 100 false"
        );
        // An unknown subtype gives false.
        let mut h = host();
        let mut e = effect(1);
        assert!(!common_interval_apply_data(&mut e, &mut h));
        assert!(h.calls.is_empty());
        // A failing handler gives false.
        let mut h = host();
        h.ok = false;
        let mut e = effect(0x49);
        assert!(!common_interval_apply_data(&mut e, &mut h));
    }

    #[test]
    fn interval_apply_data_overflow_and_clamp() {
        // The diff product is above INT32_MAX: an alert, and the step goes on.
        let mut h = host();
        let mut e = effect(0x49);
        e.stack_count = 100;
        h.heal = 0x1000_0000;
        assert!(common_interval_apply_data(&mut e, &mut h));
        assert_eq!(h.calls[0], "calc_heal 0 0");
        assert_eq!(h.calls[1], "alert OverflowDiff(540)");
        // The percent product is above a short.
        let mut h = host();
        let mut e = effect(0x4F);
        e.stack_count = 100;
        e.data.as_mut().unwrap().values = values(&[(0, 1, 4), (4, 1000, 2)]);
        assert!(common_interval_apply_data(&mut e, &mut h));
        assert_eq!(h.calls[0], "alert OverflowPercent(560)");
        // The sp diff is clamped to 30000.
        let mut h = host();
        let mut e = effect(0x52);
        e.stack_count = 5;
        e.data.as_mut().unwrap().values = values(&[(0, 30_000, 2), (2, 1, 2)]);
        assert!(common_interval_apply_data(&mut e, &mut h));
        assert_eq!(h.calls[0], "sp 1000000000001 1000000000002 30000 5 false");
        // The host does not change the point: the difference in the broadcast is 0.
        let mut h = host();
        let mut e = effect(0x3D);
        e.data.as_mut().unwrap().values = values(&[(0, 100, 4), (4, 0, 4)]);
        h.creatures.get_mut(&PC).unwrap().hp = 900;
        common_interval_apply_data(&mut e, &mut h);
        assert_eq!(h.calls[1], "broadcast 3 77 cQq [3, 8, 0, 0]");
    }

    #[test]
    fn attack_passive_effect_ctor_and_initialize3() {
        let mut counter = 0i64;
        let e = attack_passive_effect_new(&mut counter);
        assert_eq!(
            e,
            AttackPassiveEffect {
                skill_result: SKILLRESULT_NONE,
                ..Default::default()
            }
        );
        assert_eq!(counter, 1);
        attack_passive_effect_new(&mut counter);
        assert_eq!(counter, 2);

        // A gone caster and no reaction: the release and false.
        let mut h = Recorder::default();
        let mut e = AttackPassiveEffect::default();
        assert!(!attack_passive_effect_initialize3(
            &mut e,
            &mut h,
            1,
            PC,
            CASTER,
            5,
            false,
            SKILLRESULT_HIT,
            None
        ));
        assert_eq!(h.calls, ["release", "alert InvalidCaster"]);
        assert_eq!(e.skill_result, SKILLRESULT_HIT);
        assert_eq!(e.skill_modify, None);
        // A reaction lets a gone caster through.
        let mut h = Recorder {
            init_ok: true,
            ..Default::default()
        };
        assert!(attack_passive_effect_initialize3(
            &mut e,
            &mut h,
            1,
            PC,
            CASTER,
            5,
            true,
            SKILLRESULT_HIT,
            Some(ApplySkillModifyInfo(9))
        ));
        assert_eq!(h.calls, ["initialize1"]);
        assert_eq!(e.skill_modify, Some(ApplySkillModifyInfo(9)));
        // A present caster.
        let mut h = Recorder {
            init_ok: false,
            ..Default::default()
        };
        h.creatures.insert(
            CASTER,
            CommonCreatureView {
                id: CASTER,
                ..Default::default()
            },
        );
        assert!(!attack_passive_effect_initialize3(
            &mut e,
            &mut h,
            1,
            PC,
            CASTER,
            5,
            false,
            SKILLRESULT_NONE,
            None
        ));
        assert_eq!(h.calls, ["initialize1"]);
    }

    #[test]
    fn subtype_values_views() {
        let v = values(&[
            (0, -2, 2),
            (2, 0x0102, 2),
            (4, 0x0304, 2),
            (0x18, 0x1_0000_0002, 8),
        ]);
        assert_eq!(v.ability(), [-2, 0x0102, 0x0304]);
        assert_eq!(v.interval_int(), [0x0102FFFE, 0x0304]);
        assert_eq!(v.interval(), (0x0102_FFFE, 0x0304));
        assert_eq!(v.interval_short(), [-2, 0x0102]);
        let (ints, longs) = v.damage();
        assert_eq!(ints, [0x0102FFFE, 0x0304, 0, 0]);
        assert_eq!(longs, [0x1_0000_0002, 0, 0]);
    }
}
